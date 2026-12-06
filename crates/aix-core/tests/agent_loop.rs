use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use futures_util::stream;

use aix_core::agent::{AgentLoop, AgentState};
use aix_core::cancel::CancelToken;
use aix_core::context::{Budget, ContextBuilder};
use aix_core::error::{AgentError, ProviderError, ToolError};
use aix_core::event::{AgentEvent, EventSink};
use aix_core::message::{Content, Message, Role};
use aix_core::provider::{ChatRequest, EventStream, Provider, StreamEvent};
use aix_core::tool::{Tool, ToolContext, ToolOutput, ToolRegistry};

struct ScriptedProvider {
    responses: Mutex<VecDeque<Vec<StreamEvent>>>,
    requests: Mutex<Vec<ChatRequest>>,
}

impl ScriptedProvider {
    fn new(responses: Vec<Vec<StreamEvent>>) -> Self {
        Self {
            responses: Mutex::new(responses.into()),
            requests: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl Provider for ScriptedProvider {
    fn name(&self) -> &'static str {
        "scripted"
    }

    async fn stream(&self, request: ChatRequest) -> Result<EventStream, ProviderError> {
        self.requests.lock().unwrap().push(request);
        let events = self
            .responses
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| vec![StreamEvent::Done]);
        Ok(Box::pin(stream::iter(events.into_iter().map(Ok))))
    }
}

struct AlwaysToolProvider;

#[async_trait]
impl Provider for AlwaysToolProvider {
    fn name(&self) -> &'static str {
        "always-tool"
    }

    async fn stream(&self, _request: ChatRequest) -> Result<EventStream, ProviderError> {
        let events = vec![
            StreamEvent::ToolCall {
                id: "call".to_string(),
                name: "echo".to_string(),
                arguments: serde_json::json!({"text": "x"}),
            },
            StreamEvent::Done,
        ];
        Ok(Box::pin(stream::iter(events.into_iter().map(Ok))))
    }
}

struct EchoTool {
    calls: Arc<AtomicUsize>,
    parameters: serde_json::Value,
}

#[async_trait]
impl Tool for EchoTool {
    fn name(&self) -> &'static str {
        "echo"
    }

    fn description(&self) -> &'static str {
        "Echo text."
    }

    fn parameters(&self) -> &serde_json::Value {
        &self.parameters
    }

    async fn invoke(
        &self,
        _ctx: &ToolContext,
        args: serde_json::Value,
    ) -> Result<ToolOutput, ToolError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let text = args
            .get("text")
            .and_then(|text| text.as_str())
            .unwrap_or_default();
        Ok(ToolOutput::ok(text.to_string()))
    }
}

struct FailingTool;

#[async_trait]
impl Tool for FailingTool {
    fn name(&self) -> &'static str {
        "fail"
    }

    fn description(&self) -> &'static str {
        "Always fails."
    }

    fn parameters(&self) -> &serde_json::Value {
        static PARAMS: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
        PARAMS.get_or_init(|| serde_json::json!({"type": "object"}))
    }

    async fn invoke(
        &self,
        _ctx: &ToolContext,
        _args: serde_json::Value,
    ) -> Result<ToolOutput, ToolError> {
        Err(ToolError::Failed("boom".to_string()))
    }
}

#[derive(Default)]
struct RecordingSink {
    events: Mutex<Vec<AgentEvent>>,
}

impl EventSink for RecordingSink {
    fn emit(&self, event: AgentEvent) {
        self.events.lock().unwrap().push(event);
    }
}

fn build_agent(
    provider: Arc<dyn Provider>,
    tools: ToolRegistry,
    events: Arc<dyn EventSink>,
    max_steps: usize,
) -> AgentLoop {
    AgentLoop {
        provider,
        tools: Arc::new(tools),
        events,
        context: Arc::new(ContextBuilder),
        model: "test-model".to_string(),
        max_steps,
        budget: Budget::default(),
        cancel: CancelToken::new(),
        system_prompt: None,
    }
}

fn echo_tool() -> (EchoTool, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    (
        EchoTool {
            calls: calls.clone(),
            parameters: serde_json::json!({"type": "object"}),
        },
        calls,
    )
}

#[tokio::test]
async fn returns_final_text() {
    let provider = Arc::new(ScriptedProvider::new(vec![vec![
        StreamEvent::TextDelta {
            text: "hello".to_string(),
        },
        StreamEvent::Done,
    ]]));
    let sink = Arc::new(RecordingSink::default());
    let events: Arc<dyn EventSink> = sink.clone();
    let agent = build_agent(provider, ToolRegistry::new(), events, 4);

    let mut state = AgentState::default();
    state.messages.push(Message::user("hi"));

    let final_message = agent.run(&mut state).await.unwrap();
    assert_eq!(final_message.text(), "hello");

    let events = sink.events.lock().unwrap();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AgentEvent::TextDelta { .. }))
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AgentEvent::TurnFinished))
    );
}

#[tokio::test]
async fn executes_tool_calls_and_continues() {
    let provider = Arc::new(ScriptedProvider::new(vec![
        vec![
            StreamEvent::ToolCall {
                id: "call_1".to_string(),
                name: "echo".to_string(),
                arguments: serde_json::json!({"text": "tool-output"}),
            },
            StreamEvent::Done,
        ],
        vec![
            StreamEvent::TextDelta {
                text: "final".to_string(),
            },
            StreamEvent::Done,
        ],
    ]));
    let (echo, calls) = echo_tool();
    let mut tools = ToolRegistry::new();
    tools.register(Arc::new(echo));
    let sink = Arc::new(RecordingSink::default());
    let events: Arc<dyn EventSink> = sink.clone();
    let agent = build_agent(provider, tools, events, 4);

    let mut state = AgentState::default();
    state.messages.push(Message::user("go"));

    let final_message = agent.run(&mut state).await.unwrap();
    assert_eq!(final_message.text(), "final");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(state.messages.iter().any(|message| {
        message.content.iter().any(|content| {
            matches!(content, Content::ToolResult(result) if result.ok && result.content == "tool-output")
        })
    }));
}

#[tokio::test]
async fn tool_errors_are_returned_to_the_model() {
    let provider = Arc::new(ScriptedProvider::new(vec![
        vec![
            StreamEvent::ToolCall {
                id: "call_1".to_string(),
                name: "fail".to_string(),
                arguments: serde_json::json!({}),
            },
            StreamEvent::Done,
        ],
        vec![
            StreamEvent::TextDelta {
                text: "recovered".to_string(),
            },
            StreamEvent::Done,
        ],
    ]));
    let mut tools = ToolRegistry::new();
    tools.register(Arc::new(FailingTool));
    let sink = Arc::new(RecordingSink::default());
    let events: Arc<dyn EventSink> = sink.clone();
    let agent = build_agent(provider, tools, events, 4);

    let mut state = AgentState::default();
    state.messages.push(Message::user("go"));

    let final_message = agent.run(&mut state).await.unwrap();
    assert_eq!(final_message.text(), "recovered");
    assert!(state.messages.iter().any(|message| {
        message.content.iter().any(|content| {
            matches!(content, Content::ToolResult(result) if !result.ok && result.content.contains("boom"))
        })
    }));
}

#[tokio::test]
async fn stops_after_max_steps() {
    let provider = Arc::new(AlwaysToolProvider);
    let (echo, calls) = echo_tool();
    let mut tools = ToolRegistry::new();
    tools.register(Arc::new(echo));
    let sink = Arc::new(RecordingSink::default());
    let events: Arc<dyn EventSink> = sink.clone();
    let agent = build_agent(provider, tools, events, 2);

    let mut state = AgentState::default();
    state.messages.push(Message::user("go"));

    let result = agent.run(&mut state).await;
    assert!(matches!(result, Err(AgentError::MaxStepsExceeded)));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn prepends_the_system_prompt() {
    let provider = Arc::new(ScriptedProvider::new(vec![vec![
        StreamEvent::TextDelta {
            text: "ok".to_string(),
        },
        StreamEvent::Done,
    ]]));
    let sink = Arc::new(RecordingSink::default());
    let events: Arc<dyn EventSink> = sink.clone();
    let mut agent = build_agent(provider.clone(), ToolRegistry::new(), events, 4);
    agent.system_prompt = Some("project context".to_string());

    let mut state = AgentState::default();
    state.messages.push(Message::user("hi"));
    agent.run(&mut state).await.unwrap();

    let requests = provider.requests.lock().unwrap();
    assert_eq!(requests[0].messages[0].role, Role::System);
    assert_eq!(requests[0].messages[0].text(), "project context");
}

#[tokio::test]
async fn stops_when_cancelled() {
    let provider = Arc::new(ScriptedProvider::new(vec![]));
    let sink = Arc::new(RecordingSink::default());
    let events: Arc<dyn EventSink> = sink.clone();
    let agent = build_agent(provider, ToolRegistry::new(), events, 4);
    agent.cancel.cancel();

    let mut state = AgentState::default();
    state.messages.push(Message::user("go"));

    let result = agent.run(&mut state).await;
    assert!(matches!(result, Err(AgentError::Cancelled)));
}
