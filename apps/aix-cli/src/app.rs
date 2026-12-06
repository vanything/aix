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
use aix_provider::build_provider;
use aix_session::JsonlSessionStore;
use aix_tools::build_registry;

pub struct CliApp {
    pub config: AppConfig,
    pub provider: Arc<dyn Provider>,
    pub tools: Arc<ToolRegistry>,
    pub session: Arc<dyn SessionStore>,
}

impl CliApp {
    pub fn build(config: AppConfig) -> Self {
        let provider = build_provider(&config.provider);
        let tools = Arc::new(build_registry(config.tools.profile));
        let session = Arc::new(JsonlSessionStore::new(&config.session));
        Self {
            config,
            provider,
            tools,
            session,
        }
    }
}

pub fn build_agent(app: &CliApp) -> AgentLoop {
    AgentLoop {
        provider: app.provider.clone(),
        tools: app.tools.clone(),
        policy: Arc::new(AllowAll),
        events: Arc::new(RenderSink),
        context: Arc::new(ContextBuilder),
        model: app.config.provider.model.clone(),
        max_steps: 32,
    }
}

pub fn run() -> anyhow::Result<()> {
    let project = Path::new("aix.toml");
    let project = project.exists().then_some(project);
    let config = aix_config::load(project)?;
    aix_logging::init(&config.logging).map_err(|error| anyhow::anyhow!(error.to_string()))?;
    let app = CliApp::build(config);
    crate::cli::run(app)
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
