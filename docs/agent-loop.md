# Agent Loop

The agent loop turns a conversation plus a tool set into completed work.

## Loop

1. Build a `ChatRequest` from the system prompt, session history, context strategy, and tool
   specifications. The system prompt is prepended and its estimated tokens are reserved from the
   context budget.
2. Call `Provider::stream` and consume `StreamEvent`s.
3. Accumulate text deltas and tool calls.
4. Append the assistant message.
5. If there are no tool calls, return the assistant message.
6. Otherwise, for each tool call:
   - create a tool context and invoke the `Tool`;
   - the command's kernel call authorizes the capability, action, and resource;
   - append a `ToolResult` message.
7. Repeat until a final answer or the step limit.

## Streaming

- `Provider::stream` returns a `Stream` of `StreamEvent`.
- `StreamEvent::TextDelta` is emitted to the `EventSink` and accumulated.
- `StreamEvent::ToolCall` records a call to execute after the stream ends.
- `StreamEvent::Done` marks a normal completion.

## Events

`AgentEvent` is the surface-facing event type emitted through `EventSink`:

| Event | Meaning |
| --- | --- |
| `TurnStarted` | A model turn begins |
| `TextDelta` | Incremental assistant text |
| `ToolCallStarted` | A tool is about to run |
| `ToolCallFinished` | A tool finished, with success flag |
| `TurnFinished` | The turn produced a final answer |

## Guards

- **Step limit** prevents infinite tool loops; it is configured with `[agent] max-steps` and
  defaults to 64.
- **Cancellation** uses a shared `CancelToken`; the loop, provider stream, and `exec` all observe
  it.
- **Loop detection** warns when the same tool call repeats (planned).
- **Context budget** trims history by estimated token budget before each request and prepends a
  local summary of omitted messages. The summary is deterministic; LLM-based summarization is
  future work.

## Failure handling

- Provider failures surface as `AgentError::Provider`.
- Tool failures become error `ToolResult`s so the model can recover.
- An unknown tool name returns an error result that lists the available commands.
- Cancellation returns `AgentError::Cancelled`.
- Exceeding the step limit returns `AgentError::MaxStepsExceeded`.

## Testing

Use a mock `Provider` that replays scripted `StreamEvent`s and a `ToolRegistry` with test tools.
The loop has no network dependency and can be tested deterministically.
