# mxagent Progress Summary

## Scope

mxagent is being built as a small but capable Rust agent framework. The current target is the core agent loop: conversation, model calls, tool calls, terminal interaction, configuration, and permission boundaries. MCP and skill systems are intentionally left as prepared extension points, not implemented systems.

## Completed Work

### Core Agent

- Added a minimal `Agent` abstraction with a provider, session, tool registry, and configurable system prompt.
- Added message types for system, user, assistant, tool calls, and tool results.
- Added in-memory session storage and local context compaction.
- Added extension placeholders so MCP, skills, or other future systems can be integrated without reshaping the current core.

### Model Layer

- Added TOML configuration loading through `mxagent.toml` or `MXAGENT_CONFIG`.
- Added model configuration for provider, model name, base URL, and API key.
- Added a provider abstraction plus a mock provider for tests.
- Added a DeepSeek provider using an OpenAI-compatible chat completions shape, including tool schema serialization and tool call parsing.
- Added `mxagent.toml` with DeepSeek selected and API key set to `SKIP` for user-side completion.

### Tool System

- Added a tool registry with tool specifications, required arguments, execution, and errors.
- Added workspace-scoped file read/write tools.
- Added shell command execution as a tool.
- Added permission policy checks around file paths and shell execution.

### Terminal UI

- Added a Ratatui/Crossterm terminal interface.
- Added config header, conversation transcript, message input, and status footer.
- Fixed CJK cursor placement by using terminal display width instead of UTF-8 byte length.
- Fixed transcript rendering so multi-line system output, such as command help, is shown on separate lines.
- Changed slash command handling so user-entered slash commands are also echoed into the UI.

### Slash Commands

- Added slash command parsing.
- Added `/compact` to compress older conversation context.
- Added `/help` and command help display.
- Added `/exit` and `/quit` handling in the TUI.

### Prompt Catalog

- Added a `prompts/` directory with TOML prompt files.
- Added built-in prompt loading through `PromptCatalog`.
- Added prompt categories for system identity, command text, and context compaction text.
- Updated the system identity so mxagent presents itself as a general-purpose agent assistant, not only a Rust assistant.

### Permissions

- Changed permissions from a simple shell on/off switch to a sandbox-oriented model.
- Default behavior is sandbox mode:
  - file tools are limited to the workspace;
  - shell commands run from the workspace directory;
  - ordinary commands can run without global shell enablement.
- Added `PermissionRequest` so tools can report actions that need user approval.
- Added `AgentError::PermissionRequired` so the agent stops the current tool loop when approval is needed.
- Added TUI rendering for permission requests.
- Added `MXAGENT_ALLOW_ELEVATED=1` as the current coarse-grained override for elevated actions.

## Important Note

The current sandbox is mxagent's own workspace and command policy layer. It is not yet an OS-level sandbox such as seccomp, namespaces, Bubblewrap, a container, or a platform-specific jail. It prevents mxagent tools from intentionally crossing the workspace policy unless elevated mode is enabled, and it asks the user for approval when the model requests an elevated action.

For stronger isolation, the next design step should place shell execution behind a real process sandbox and then keep the current `PermissionRequest` interface as the user-facing approval boundary.

## Verification

The latest completed checks were:

```text
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

All tests passed at that point.
