# Logging

## Stack

- Libraries emit `tracing` spans and events.
- Only `aix-logging` initializes a subscriber.
- The CLI calls `aix_logging::init` once at startup.

## Output rules

- **Logs go to stderr.** User-facing output and streamed model text go to stdout.
- This keeps REPL output clean and makes piping results predictable.
- ANSI colors are enabled only when configured and the terminal supports them.

## Configuration

```toml
[logging]
level = "info"
format = "pretty"
ansi = true
```

| Format | Use |
| --- | --- |
| `pretty` | Interactive development |
| `compact` | Dense terminal output |
| `json` | Machine ingestion and aggregation |

`AIX_LOG` overrides the configured level using standard `EnvFilter` syntax, for example
`AIX_LOG=aix_core=debug,aix_tools=trace`.

## Instrumentation guidance

- Instrument async boundaries and long operations with `#[tracing::instrument]`.
- Skip large or sensitive fields (arguments, file contents, keys).
- Use structured fields for identifiers such as session id and tool call id.
- Do not create a subscriber inside a library.

## Files

File output and rotation are a planned capability. When enabled they will use `tracing-appender`.
Rotation and retention are configuration concerns, not library concerns.
