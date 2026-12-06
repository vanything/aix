use std::collections::{BTreeMap, VecDeque};
use std::pin::Pin;

use aix_core::error::ProviderError;
use aix_core::provider::{EventStream, StreamEvent};
use eventsource_stream::{Event, Eventsource};
use futures_util::{Stream, StreamExt};

type Upstream = Pin<
    Box<
        dyn Stream<Item = Result<Event, eventsource_stream::EventStreamError<reqwest::Error>>>
            + Send,
    >,
>;

#[derive(Debug, Default)]
struct PartialCall {
    id: String,
    name: String,
    arguments: String,
}

struct State {
    upstream: Upstream,
    calls: BTreeMap<usize, PartialCall>,
    pending: VecDeque<Result<StreamEvent, ProviderError>>,
    finished: bool,
}

pub fn parse_stream(response: reqwest::Response) -> EventStream {
    let upstream: Upstream = Box::pin(response.bytes_stream().eventsource());
    let state = State {
        upstream,
        calls: BTreeMap::new(),
        pending: VecDeque::new(),
        finished: false,
    };
    Box::pin(futures_util::stream::unfold(state, next))
}

async fn next(mut state: State) -> Option<(Result<StreamEvent, ProviderError>, State)> {
    loop {
        if let Some(item) = state.pending.pop_front() {
            return Some((item, state));
        }
        if state.finished {
            return None;
        }
        match state.upstream.next().await {
            Some(Ok(event)) => {
                if handle_data(&mut state.calls, &event.data, &mut state.pending) {
                    state.finished = true;
                }
            }
            Some(Err(error)) => {
                state
                    .pending
                    .push_back(Err(ProviderError::Stream(error.to_string())));
                state.finished = true;
            }
            None => {
                flush_calls(&mut state.calls, &mut state.pending);
                state.pending.push_back(Ok(StreamEvent::Done));
                state.finished = true;
            }
        }
    }
}

fn handle_data(
    calls: &mut BTreeMap<usize, PartialCall>,
    data: &str,
    pending: &mut VecDeque<Result<StreamEvent, ProviderError>>,
) -> bool {
    if data.trim().is_empty() {
        return false;
    }
    if data.trim() == "[DONE]" {
        flush_calls(calls, pending);
        pending.push_back(Ok(StreamEvent::Done));
        return true;
    }

    let value: serde_json::Value = match serde_json::from_str(data) {
        Ok(value) => value,
        Err(error) => {
            pending.push_back(Err(ProviderError::Stream(error.to_string())));
            return false;
        }
    };
    let Some(choice) = value.get("choices").and_then(|choices| choices.get(0)) else {
        return false;
    };

    if let Some(delta) = choice.get("delta") {
        if let Some(text) = delta.get("content").and_then(|content| content.as_str())
            && !text.is_empty()
        {
            pending.push_back(Ok(StreamEvent::TextDelta {
                text: text.to_string(),
            }));
        }
        if let Some(tool_calls) = delta.get("tool_calls").and_then(|calls| calls.as_array()) {
            for call in tool_calls {
                let index = call
                    .get("index")
                    .and_then(|index| index.as_u64())
                    .unwrap_or(0) as usize;
                let entry = calls.entry(index).or_default();
                if entry.id.is_empty()
                    && let Some(id) = call.get("id").and_then(|id| id.as_str())
                {
                    entry.id = id.to_string();
                }
                if let Some(function) = call.get("function") {
                    if entry.name.is_empty()
                        && let Some(name) = function.get("name").and_then(|name| name.as_str())
                    {
                        entry.name = name.to_string();
                    }
                    if let Some(arguments) = function
                        .get("arguments")
                        .and_then(|arguments| arguments.as_str())
                    {
                        entry.arguments.push_str(arguments);
                    }
                }
            }
        }
    }

    if choice
        .get("finish_reason")
        .and_then(|reason| reason.as_str())
        == Some("tool_calls")
    {
        flush_calls(calls, pending);
    }

    false
}

fn flush_calls(
    calls: &mut BTreeMap<usize, PartialCall>,
    pending: &mut VecDeque<Result<StreamEvent, ProviderError>>,
) {
    for (_, call) in std::mem::take(calls) {
        let arguments = if call.arguments.trim().is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_str(&call.arguments).unwrap_or(serde_json::Value::Null)
        };
        pending.push_back(Ok(StreamEvent::ToolCall {
            id: call.id,
            name: call.name,
            arguments,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_text_delta() {
        let mut calls = BTreeMap::new();
        let mut pending = VecDeque::new();
        let finished = handle_data(
            &mut calls,
            r#"{"choices":[{"delta":{"content":"hello"}}]}"#,
            &mut pending,
        );
        assert!(!finished);
        match pending.pop_front() {
            Some(Ok(StreamEvent::TextDelta { text })) => assert_eq!(text, "hello"),
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn accumulates_fragmented_tool_calls() {
        let mut calls = BTreeMap::new();
        let mut pending = VecDeque::new();

        handle_data(
            &mut calls,
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_1","function":{"name":"read","arguments":"{\"pa"}}]}}]}"#,
            &mut pending,
        );
        assert!(pending.is_empty());

        handle_data(
            &mut calls,
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"th\":\"x\"}"}}]}}]}"#,
            &mut pending,
        );
        assert!(pending.is_empty());

        handle_data(
            &mut calls,
            r#"{"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#,
            &mut pending,
        );

        match pending.pop_front() {
            Some(Ok(StreamEvent::ToolCall {
                id,
                name,
                arguments,
            })) => {
                assert_eq!(id, "call_1");
                assert_eq!(name, "read");
                assert_eq!(arguments["path"], "x");
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn done_flushes_pending_tool_calls() {
        let mut calls = BTreeMap::new();
        let mut pending = VecDeque::new();

        handle_data(
            &mut calls,
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_1","function":{"name":"exec","arguments":"{}"}}]}}]}"#,
            &mut pending,
        );
        let finished = handle_data(&mut calls, "[DONE]", &mut pending);
        assert!(finished);

        assert!(matches!(
            pending.pop_front(),
            Some(Ok(StreamEvent::ToolCall { .. }))
        ));
        assert!(matches!(pending.pop_front(), Some(Ok(StreamEvent::Done))));
    }
}
