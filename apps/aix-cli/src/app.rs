use std::path::Path;
use std::sync::Arc;

use aix_config::AppConfig;
use aix_core::agent::AgentLoop;
use aix_core::context::ContextBuilder;
use aix_core::event::{AgentEvent, EventSink};
use aix_core::policy::{PermissionDecision, PermissionPolicy, PermissionRequest};
use aix_core::provider::Provider;
use aix_core::session::SessionStore;
use aix_core::tool::ToolRegistry;
use aix_provider::{ProviderOptions, build_provider};
use aix_session::JsonlSessionStore;
use aix_tools::build_registry;

pub struct CliApp {
    pub config: AppConfig,
    pub provider: Arc<dyn Provider>,
    pub active_provider: String,
    pub tools: Arc<ToolRegistry>,
    pub session: Arc<dyn SessionStore>,
}

impl CliApp {
    pub fn build(mut config: AppConfig) -> anyhow::Result<Self> {
        config.normalize();
        let (active_provider, options) = config.active_provider()?;
        let provider = build_provider(&options);
        let tools = Arc::new(build_registry(config.tools.profile));
        let session = Arc::new(JsonlSessionStore::new(&config.session));
        Ok(Self {
            config,
            provider,
            active_provider,
            tools,
            session,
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
        policy: Arc::new(AllowAll),
        events: Arc::new(RenderSink),
        context: Arc::new(ContextBuilder),
        model: app
            .active_options()
            .map(|options| options.model.clone())
            .unwrap_or_default(),
        max_steps: 32,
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

struct AllowAll;

impl PermissionPolicy for AllowAll {
    fn check(&self, _request: &PermissionRequest) -> PermissionDecision {
        PermissionDecision::Allow
    }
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
