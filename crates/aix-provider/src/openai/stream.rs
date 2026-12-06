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
    serde_json::json!({
        "model": model,
        "messages": messages,
        "tools": tools,
        "stream": true,
    })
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
