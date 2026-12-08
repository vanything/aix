use std::path::{Path, PathBuf};
use std::sync::Arc;

use aix_config::AppConfig;
use aix_core::agent::AgentLoop;
use aix_core::audit::AuditSink;
use aix_core::cancel::CancelToken;
use aix_core::context::ContextBuilder;
use aix_core::event::{AgentEvent, EventSink};
use aix_core::policy::WorkspacePolicy;
use aix_core::primitive::{Kernel, ReadRouter};
use aix_core::provider::Provider;
use aix_core::session::{SessionStore, project_key};
use aix_core::tool::ToolRegistry;
use aix_primitives::{FsSearch, OsExec, OsRead, OsWrite};
use aix_provider::{ProviderOptions, build_provider};
use aix_sandbox::select_sandbox;
use aix_session::SqliteSessionStore;
use aix_sqlite::Database;
use aix_tools::build_registry;
use anyhow::Context;

pub struct CliApp {
    pub config: AppConfig,
    pub provider: Arc<dyn Provider>,
    pub active_provider: String,
    pub kernel: Arc<Kernel>,
    pub tools: Arc<ToolRegistry>,
    pub session: Arc<dyn SessionStore>,
    pub db: Database,
    pub root: PathBuf,
    pub project: PathBuf,
    pub project_prompt: String,
}

impl CliApp {
    pub fn build(mut config: AppConfig) -> anyhow::Result<Self> {
        config.normalize();
        let (active_provider, options) = config.active_provider()?;
        let provider = build_provider(&options);

        let root = std::env::current_dir()?;
        let project = crate::session::project_root(&root);
        let db_path = config
            .storage
            .path
            .clone()
            .or_else(aix_config::paths::database_path)
            .context("cannot determine the aix data directory")?;
        let db = Database::open(&db_path)
            .with_context(|| format!("cannot open database at {}", db_path.display()))?;

        let permissions = config.permissions.clone();
        let mut policy = WorkspacePolicy::new(root.clone(), permissions.allow_exec);
        if !permissions.allowed_commands.is_empty() {
            policy = policy.with_allowed_commands(permissions.allowed_commands.iter().cloned());
        }
        let policy = Arc::new(policy);

        let audit: Option<Arc<dyn AuditSink>> =
            match crate::audit::SqliteAuditSink::new(db.clone(), project_key(&project)) {
                Ok(sink) => Some(Arc::new(sink)),
                Err(error) => {
                    eprintln!("audit disabled: {error}");
                    None
                }
            };

        let sandbox = select_sandbox(config.sandbox.profile(), root.clone());
        let reader = ReadRouter::new(Arc::new(OsRead::new(root.clone())))
            .with_engine(Arc::new(FsSearch::new(root.clone())));
        let kernel = Arc::new(
            Kernel::new(
                Arc::new(reader),
                Arc::new(OsWrite::new(root.clone())),
                Arc::new(OsExec::with_sandbox(root.clone(), sandbox)),
                policy,
            )
            .with_audit(audit),
        );
        let tools = Arc::new(build_registry(config.tools.profile, kernel.clone()));
        let session = Arc::new(SqliteSessionStore::new(db.clone()));
        let project_prompt = crate::project::system_prompt(&root);

        Ok(Self {
            config,
            provider,
            active_provider,
            kernel,
            tools,
            session,
            db,
            root,
            project,
            project_prompt,
        })
    }

    pub fn active_options(&self) -> Option<&ProviderOptions> {
        self.config.providers.get(&self.active_provider)
    }

    pub fn reload_provider(&mut self) -> anyhow::Result<()> {
        let (name, options) = self.config.active_provider()?;
        self.provider = build_provider(&options);
        self.active_provider = name;
        Ok(())
    }

    pub fn activate_provider(&mut self, name: &str) -> anyhow::Result<()> {
        if !self.config.providers.contains_key(name) {
            anyhow::bail!("provider `{name}` not found");
        }
        self.config.default_provider = Some(name.to_string());
        self.reload_provider()
    }

    pub fn remove_provider(&mut self, name: &str) -> anyhow::Result<()> {
        if !self.config.providers.contains_key(name) {
            anyhow::bail!("provider `{name}` not found");
        }
        if self.config.providers.len() == 1 {
            anyhow::bail!("cannot remove the last provider");
        }
        self.config.providers.remove(name);
        if self.config.default_provider.as_deref() == Some(name) {
            self.config.default_provider = self.config.providers.keys().next().cloned();
        }
        self.reload_provider()
    }
}

pub fn build_agent(app: &CliApp) -> AgentLoop {
    AgentLoop {
        provider: app.provider.clone(),
        tools: app.tools.clone(),
        events: Arc::new(RenderSink),
        context: Arc::new(ContextBuilder),
        model: app
            .active_options()
            .map(|options| options.model.clone())
            .unwrap_or_default(),
        max_steps: app.config.agent.max_steps,
        budget: app.config.context.budget(),
        cancel: CancelToken::new(),
        system_prompt: if app.project_prompt.is_empty() {
            None
        } else {
            Some(app.project_prompt.clone())
        },
    }
}

pub fn run() -> anyhow::Result<()> {
    use clap::Parser;

    let cli = crate::cli::args::Cli::parse();
    let project = Path::new("aix.toml");
    let project = project.exists().then_some(project);
    let config = aix_config::load(project)?;
    let (config, created) = aix_config::ensure_defaults(config)?;
    aix_logging::init(&config.logging).map_err(|error| anyhow::anyhow!(error.to_string()))?;
    if let Some(path) = created {
        eprintln!("created default provider config at {}", path.display());
    }
    let app = CliApp::build(config)?;
    crate::cli::command::run(app, cli)
}

struct RenderSink;

impl EventSink for RenderSink {
    fn emit(&self, event: AgentEvent) {
        match event {
            AgentEvent::TextDelta { text } => crate::render::stream::text_delta(&text),
            AgentEvent::ToolCallStarted(call) => crate::render::tool::started(&call.name),
            AgentEvent::ToolCallFinished { call_id, ok } => {
                crate::render::tool::finished(&call_id, ok);
            }
            _ => {}
        }
    }
}
