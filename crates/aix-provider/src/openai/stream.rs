use aix_core::message::{Content, Message};
use aix_core::provider::ChatRequest;

use crate::ProviderOptions;

pub fn wire_request(options: &ProviderOptions, request: &ChatRequest) -> serde_json::Value {
    let messages: Vec<serde_json::Value> =
        request.messages.iter().flat_map(wire_messages).collect();
    let tools: Vec<serde_json::Value> = request
        .tools
        .iter()
        .map(|tool| {
            serde_json::json!({
                "type": "function",
                "function": {
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.parameters,
                }
            })
        })
        .collect();
    let model = if request.model.is_empty() {
        options.model.clone()
    } else {
        request.model.clone()
    };

    let mut body = serde_json::json!({
        "model": model,
        "messages": messages,
        "stream": true,
    });
    if !tools.is_empty() {
        body["tools"] = serde_json::Value::Array(tools);
    }
    body
}

fn wire_messages(message: &Message) -> Vec<serde_json::Value> {
    let mut text = String::new();
    let mut tool_calls = Vec::new();
    let mut tool_results = Vec::new();

    for content in &message.content {
        match content {
            Content::Text { text: chunk } => text.push_str(chunk),
            Content::ToolCall(call) => tool_calls.push(serde_json::json!({
                "id": call.id,
                "type": "function",
                "function": {
                    "name": call.name,
                    "arguments": call.arguments.to_string(),
                }
            })),
            Content::ToolResult(result) => tool_results.push(serde_json::json!({
                "role": "tool",
                "tool_call_id": result.call_id,
                "content": result.content,
            })),
            _ => {}
        }
    }

    if !tool_results.is_empty() {
        return tool_results;
    }

    let mut value = serde_json::json!({
        "role": message.role,
        "content": text,
    });
    if !tool_calls.is_empty() {
        value["tool_calls"] = serde_json::Value::Array(tool_calls);
        value["content"] = serde_json::Value::Null;
    }
    vec![value]
}

#[cfg(test)]
mod tests {
    use super::*;

    use aix_core::provider::ToolSpec;

    fn options() -> ProviderOptions {
        ProviderOptions {
            base_url: "http://localhost".to_string(),
            model: "default-model".to_string(),
            ..ProviderOptions::default()
        }
    }

    #[test]
    fn uses_request_model_and_omits_empty_tools() {
        let request = ChatRequest {
            model: "custom-model".to_string(),
            messages: vec![],
            tools: vec![],
        };
        let body = wire_request(&options(), &request);
        assert_eq!(body["model"], "custom-model");
        assert_eq!(body["stream"].as_bool(), Some(true));
        assert!(body.get("tools").is_none());
    }

    #[test]
    fn falls_back_to_options_model_and_maps_tools() {
        let request = ChatRequest {
            model: String::new(),
            messages: vec![Message::user("hi")],
            tools: vec![ToolSpec {
                name: "read".to_string(),
                description: "Read a file.".to_string(),
                parameters: serde_json::json!({"type": "object"}),
            }],
        };
        let body = wire_request(&options(), &request);
        assert_eq!(body["model"], "default-model");
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["messages"][0]["content"], "hi");
        assert_eq!(body["tools"][0]["function"]["name"], "read");
    }

    #[test]
    fn maps_tool_results_to_tool_messages() {
        let request = ChatRequest {
            model: "m".to_string(),
            messages: vec![Message {
                role: aix_core::message::Role::Tool,
                content: vec![Content::ToolResult(aix_core::message::ToolResult {
                    call_id: "call_1".to_string(),
                    ok: true,
                    content: "done".to_string(),
                    metadata: Default::default(),
                })],
            }],
            tools: vec![],
        };
        let body = wire_request(&options(), &request);
        assert_eq!(body["messages"][0]["role"], "tool");
        assert_eq!(body["messages"][0]["tool_call_id"], "call_1");
        assert_eq!(body["messages"][0]["content"], "done");
    }
}
