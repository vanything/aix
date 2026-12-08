use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use aix_core::agent::AgentState;
use aix_core::message::Message;
use aix_core::session::{NewSession, SessionMeta, SessionScope, SessionStore};

use crate::render::clock::now_ms;

static LAST_MILLIS: AtomicI64 = AtomicI64::new(0);

pub fn new_id() -> String {
    let mut millis = now_ms().max(1);
    let mut last = LAST_MILLIS.load(Ordering::Relaxed);
    loop {
        millis = millis.max(last + 1);
        match LAST_MILLIS.compare_exchange_weak(last, millis, Ordering::Relaxed, Ordering::Relaxed)
        {
            Ok(_) => break,
            Err(current) => last = current,
        }
    }
    format!("{millis}-{}", std::process::id())
}

pub fn project_root(directory: &Path) -> PathBuf {
    let mut current = Some(directory);
    while let Some(path) = current {
        if path.join(".git").exists() {
            return path.to_path_buf();
        }
        current = path.parent();
    }
    directory.to_path_buf()
}

#[derive(Debug, Clone)]
pub enum Selection {
    Resume(String),
    Continue,
    Fresh,
}

pub async fn resolve_selection(
    store: &dyn SessionStore,
    selection: Selection,
    project: &Path,
) -> anyhow::Result<Option<SessionMeta>> {
    match selection {
        Selection::Resume(id) => resolve(store, &id).await.map(Some),
        Selection::Continue => latest(store, project).await,
        Selection::Fresh => Ok(None),
    }
}

pub async fn resolve(store: &dyn SessionStore, id_or_prefix: &str) -> anyhow::Result<SessionMeta> {
    let metas = store.list(SessionScope::All).await?;
    if let Some(meta) = metas.iter().find(|meta| meta.id == id_or_prefix) {
        return Ok(meta.clone());
    }
    let mut matches = metas
        .iter()
        .filter(|meta| meta.id.starts_with(id_or_prefix));
    let Some(first) = matches.next() else {
        anyhow::bail!("session `{id_or_prefix}` not found");
    };
    if matches.next().is_some() {
        anyhow::bail!("session prefix `{id_or_prefix}` is ambiguous");
    }
    Ok(first.clone())
}

pub async fn latest(
    store: &dyn SessionStore,
    project: &Path,
) -> anyhow::Result<Option<SessionMeta>> {
    Ok(store
        .list(SessionScope::Project(project))
        .await?
        .into_iter()
        .next())
}

pub async fn load_state(store: &dyn SessionStore, id: Option<&str>) -> anyhow::Result<AgentState> {
    match id {
        Some(id) => {
            let session = store.load(id).await?;
            Ok(AgentState {
                messages: session.messages,
                steps: 0,
            })
        }
        None => Ok(AgentState::default()),
    }
}

pub struct Opened {
    pub resumed: Option<SessionMeta>,
    pub state: AgentState,
}

pub async fn open(
    store: &dyn SessionStore,
    selection: Selection,
    project: &Path,
) -> anyhow::Result<Opened> {
    let resumed = resolve_selection(store, selection, project).await?;
    let state = load_state(store, resumed.as_ref().map(|meta| meta.id.as_str())).await?;
    Ok(Opened { resumed, state })
}

pub fn start_recording(
    store: Arc<dyn SessionStore>,
    opened: &Opened,
    directory: PathBuf,
    project: PathBuf,
) -> Recorder {
    let recorder = match &opened.resumed {
        Some(meta) => Recorder::resume(store, meta.id.clone()),
        None => Recorder::start(store, directory, project),
    };
    match &opened.resumed {
        Some(meta) => eprintln!("resuming session: {}", meta.id),
        None => eprintln!("session: {}", recorder.id),
    }
    recorder
}

pub struct Recorder {
    store: Arc<dyn SessionStore>,
    pub id: String,
    pending: Option<NewSession>,
}

impl Recorder {
    pub fn start(store: Arc<dyn SessionStore>, directory: PathBuf, project: PathBuf) -> Self {
        let id = new_id();
        Self {
            store,
            id: id.clone(),
            pending: Some(NewSession {
                id,
                directory,
                project,
            }),
        }
    }

    pub fn resume(store: Arc<dyn SessionStore>, id: String) -> Self {
        Self {
            store,
            id,
            pending: None,
        }
    }

    pub fn restart(&mut self, directory: PathBuf, project: PathBuf) {
        *self = Self::start(self.store.clone(), directory, project);
    }

    pub async fn record(&mut self, messages: &[Message]) -> anyhow::Result<()> {
        if let Some(session) = self.pending.take()
            && let Err(error) = self.store.create(&session).await
        {
            self.pending = Some(session);
            return Err(error.into());
        }
        self.store.append(&self.id, messages).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use aix_core::session::project_key;
    use aix_session::SqliteSessionStore;
    use aix_sqlite::Database;

    fn store(dir: &tempfile::TempDir) -> (Arc<dyn SessionStore>, PathBuf) {
        let store = SqliteSessionStore::new(Database::open(dir.path().join("aix.db")).unwrap());
        (Arc::new(store), dir.path().to_path_buf())
    }

    #[tokio::test]
    async fn persists_and_loads_messages() {
        let dir = tempfile::tempdir().unwrap();
        let (store, root) = store(&dir);
        let mut recorder = Recorder::start(store.clone(), root.clone(), root.clone());

        let mut state = AgentState::default();
        state.messages.push(Message::user("hello"));
        recorder.record(&state.messages).await.unwrap();

        let loaded = load_state(store.as_ref(), Some(&recorder.id))
            .await
            .unwrap();
        assert_eq!(loaded.messages.len(), 1);
        assert_eq!(loaded.messages[0].text(), "hello");
    }

    #[tokio::test]
    async fn creates_the_session_lazily() {
        let dir = tempfile::tempdir().unwrap();
        let (store, root) = store(&dir);
        let mut recorder = Recorder::start(store.clone(), root.clone(), root.clone());
        assert!(store.list(SessionScope::All).await.unwrap().is_empty());

        recorder.record(&[Message::user("hello")]).await.unwrap();
        let metas = store.list(SessionScope::All).await.unwrap();
        assert_eq!(metas.len(), 1);
        assert_eq!(metas[0].id, recorder.id);
        assert_eq!(metas[0].directory, root);
        assert_eq!(project_key(&metas[0].project), project_key(&root));
    }

    #[tokio::test]
    async fn restart_switches_to_a_new_session() {
        let dir = tempfile::tempdir().unwrap();
        let (store, root) = store(&dir);
        let mut recorder = Recorder::start(store.clone(), root.clone(), root.clone());
        recorder.record(&[Message::user("first")]).await.unwrap();
        let first = recorder.id.clone();

        recorder.restart(root.clone(), root.clone());
        recorder.record(&[Message::user("second")]).await.unwrap();

        assert_ne!(recorder.id, first);
        let metas = store.list(SessionScope::All).await.unwrap();
        assert_eq!(metas.len(), 2);
        assert_eq!(
            load_state(store.as_ref(), Some(&recorder.id))
                .await
                .unwrap()
                .messages
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn resolves_exact_ids_and_unique_prefixes() {
        let dir = tempfile::tempdir().unwrap();
        let (store, root) = store(&dir);
        for id in ["1796-a", "1797-b"] {
            store
                .create(&NewSession {
                    id: id.to_string(),
                    directory: root.clone(),
                    project: root.clone(),
                })
                .await
                .unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }

        assert_eq!(
            resolve(store.as_ref(), "1797-b").await.unwrap().id,
            "1797-b"
        );
        assert_eq!(resolve(store.as_ref(), "1797").await.unwrap().id, "1797-b");
        assert!(
            resolve(store.as_ref(), "179")
                .await
                .unwrap_err()
                .to_string()
                .contains("ambiguous")
        );
        assert!(resolve(store.as_ref(), "9999").await.is_err());

        assert_eq!(
            resolve_selection(store.as_ref(), Selection::Continue, &root)
                .await
                .unwrap()
                .map(|meta| meta.id),
            Some("1797-b".to_string())
        );
        assert_eq!(
            resolve_selection(store.as_ref(), Selection::Fresh, &root)
                .await
                .unwrap()
                .map(|meta| meta.id),
            None
        );
    }

    #[test]
    fn session_ids_are_non_empty_and_unique() {
        let ids: Vec<String> = (0..200).map(|_| new_id()).collect();
        let unique: std::collections::BTreeSet<String> = ids.into_iter().collect();
        assert_eq!(unique.len(), 200);
        assert!(unique.iter().all(|id| !id.is_empty()));
    }

    #[test]
    fn project_root_walks_up_to_the_git_root() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        let nested = repo.join("a").join("b");
        std::fs::create_dir_all(&nested).unwrap();

        assert_eq!(project_root(&nested), nested);
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        assert_eq!(project_root(&nested), repo);
    }
}
