use std::io::{self, Write};
use std::path::PathBuf;

use mxagent::{
    Agent, AgentConfig, InMemorySession, MockProvider, PermissionPolicy, ToolRegistry,
    tools::{ReadFileTool, ShellTool, WriteFileTool},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cwd = std::env::current_dir()?;
    let allow_shell = std::env::var_os("MXAGENT_ALLOW_SHELL").is_some();
    let policy = PermissionPolicy::workspace(cwd.clone()).with_shell(allow_shell);
    let mut tools = ToolRegistry::new();
    tools.register(ReadFileTool::new(policy.clone()));
    tools.register(WriteFileTool::new(policy.clone()));
    tools.register(ShellTool::new(policy));

    let provider = MockProvider::default();
    let mut agent = Agent::new(
        provider,
        tools,
        InMemorySession::with_system_prompt(AgentConfig::default().system_prompt),
    );

    println!("mxagent minimal shell. Type a message, or /exit.");
    println!("Workspace: {}", display_path(cwd));
    println!(
        "Shell tool: {}",
        if allow_shell { "enabled" } else { "disabled" }
    );

    let stdin = io::stdin();
    loop {
        print!("> ");
        io::stdout().flush()?;

        let mut input = String::new();
        if stdin.read_line(&mut input)? == 0 {
            break;
        }

        let input = input.trim();
        if input.is_empty() {
            continue;
        }
        if input == "/exit" || input == "/quit" {
            break;
        }

        let answer = agent.user_turn(input)?;
        println!("{answer}");
    }

    Ok(())
}

fn display_path(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}
