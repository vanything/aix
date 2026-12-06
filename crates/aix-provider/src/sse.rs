use aix_core::error::ProviderError;
use aix_core::provider::{EventStream, StreamEvent};
use eventsource_stream::Eventsource;
use futures_util::StreamExt;

pub fn parse_stream(response: reqwest::Response) -> EventStream {
    let stream = response
        .bytes_stream()
        .eventsource()
        .filter_map(|event| async move {
            match event {
                Ok(event) => {
                    if event.data == "[DONE]" {
                        Some(Ok(StreamEvent::Done))
                    } else {
                        parse_chunk(&event.data).transpose()
                    }
                }
                Err(error) => Some(Err(ProviderError::Stream(error.to_string()))),
            }
        });
    Box::pin(stream)
}

fn parse_chunk(data: &str) -> Result<Option<StreamEvent>, ProviderError> {
    if data.trim().is_empty() {
        return Ok(None);
    }
    let value: serde_json::Value =
        serde_json::from_str(data).map_err(|error| ProviderError::Stream(error.to_string()))?;
    let Some(choice) = value.get("choices").and_then(|choices| choices.get(0)) else {
        return Ok(None);
    };
    let Some(delta) = choice.get("delta") else {
        return Ok(None);
    };

    if let Some(text) = delta.get("content").and_then(|content| content.as_str()) {
        if !text.is_empty() {
            return Ok(Some(StreamEvent::TextDelta {
                text: text.to_string(),
            }));
        }
    }

    if let Some(calls) = delta.get("tool_calls").and_then(|calls| calls.as_array()) {
        if let Some(call) = calls.first() {
            let id = call
                .get("id")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_string();
            let name = call
                .get("function")
                .and_then(|function| function.get("name"))
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_string();
            let arguments = call
                .get("function")
                .and_then(|function| function.get("arguments"))
                .and_then(|value| value.as_str())
                .unwrap_or("{}");
            let arguments = serde_json::from_str(arguments).unwrap_or(serde_json::Value::Null);
            return Ok(Some(StreamEvent::ToolCall {
                id,
                name,
                arguments,
            }));
        }
    }

    Ok(None)
}
