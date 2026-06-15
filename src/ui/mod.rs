use std::io;
use std::path::PathBuf;
use std::time::Duration;

use crate::{
    Agent, AgentConfig, Config, DeepSeekProvider, InMemorySession, MockProvider, PermissionPolicy,
    PromptCatalog, Provider, SlashCommand, SlashCommandParse, ToolRegistry,
    tools::{ReadFileTool, ShellTool, WriteFileTool},
};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

type DynAgent = Agent<Box<dyn Provider>, InMemorySession>;

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cwd = std::env::current_dir()?;
    let config = Config::load()?;
    let allow_elevated = std::env::var_os("MXAGENT_ALLOW_ELEVATED").is_some();
    let policy = PermissionPolicy::workspace(cwd.clone()).with_elevated_permissions(allow_elevated);

    let mut tools = ToolRegistry::new();
    tools.register(ReadFileTool::new(policy.clone()));
    tools.register(WriteFileTool::new(policy.clone()));
    tools.register(ShellTool::new(policy));

    let provider = build_provider(&config)?;
    let agent = Agent::new(
        provider,
        tools,
        InMemorySession::with_system_prompt(AgentConfig::default().system_prompt),
    );

    run_tui(agent, TuiInfo::new(cwd, config, allow_elevated))
}

fn build_provider(config: &Config) -> Result<Box<dyn Provider>, Box<dyn std::error::Error>> {
    let provider: Box<dyn Provider> = match config.model.provider.as_str() {
        "deepseek" => Box::new(DeepSeekProvider::new(config.model.clone())),
        "mock" => Box::new(MockProvider::default()),
        other => return Err(format!("unsupported model provider: {other}").into()),
    };
    Ok(provider)
}

fn run_tui(mut agent: DynAgent, info: TuiInfo) -> Result<(), Box<dyn std::error::Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_app(&mut terminal, &mut agent, info);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    result
}

fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    agent: &mut DynAgent,
    info: TuiInfo,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::new(info);
    let prompts = PromptCatalog::builtin();

    loop {
        terminal.draw(|frame| app.render(frame))?;

        if !event::poll(Duration::from_millis(100))? {
            continue;
        }

        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
            KeyCode::Esc => break,
            KeyCode::Char(ch) => app.input.push(ch),
            KeyCode::Backspace => {
                app.input.pop();
            }
            KeyCode::Enter => {
                let input = app.input.trim().to_string();
                app.input.clear();
                if input.is_empty() {
                    continue;
                }
                if input == "/exit" || input == "/quit" {
                    break;
                }

                app.push("You", input.clone());

                match SlashCommand::parse(&input) {
                    SlashCommandParse::Command(SlashCommand::Compact) => {
                        let stats = agent.compact_context(4);
                        app.push(
                            "System",
                            prompts.compact_success(stats.before, stats.after, stats.removed()),
                        );
                        app.status = "context compacted".to_string();
                        continue;
                    }
                    SlashCommandParse::Command(SlashCommand::Help) => {
                        app.push("System", prompts.command_help());
                        app.status = "ready".to_string();
                        continue;
                    }
                    SlashCommandParse::Unknown(command) => {
                        app.push(
                            "System",
                            format!(
                                "{}\n{}",
                                prompts.unknown_command(&command),
                                prompts.command_help()
                            ),
                        );
                        app.status = "unknown command".to_string();
                        continue;
                    }
                    SlashCommandParse::NotCommand => {}
                }

                app.status = "waiting for model...".to_string();
                terminal.draw(|frame| app.render(frame))?;

                match agent.user_turn(input) {
                    Ok(answer) => {
                        app.push("Agent", answer);
                        app.status = "ready".to_string();
                    }
                    Err(crate::AgentError::PermissionRequired(request)) => {
                        app.push(
                            "Permission",
                            format!(
                                "{}\n\nApprove this only if you trust the action, then rerun mxagent with MXAGENT_ALLOW_ELEVATED=1.",
                                request
                            ),
                        );
                        app.status = "waiting for permission".to_string();
                    }
                    Err(err) => {
                        app.push("Error", err.to_string());
                        app.status = "error".to_string();
                    }
                }
            }
            _ => {}
        }
    }

    Ok(())
}

struct TuiInfo {
    workspace: PathBuf,
    model_label: String,
    permission_label: &'static str,
}

impl TuiInfo {
    fn new(workspace: PathBuf, config: Config, allow_elevated: bool) -> Self {
        let endpoint = config
            .model
            .base_url
            .as_deref()
            .unwrap_or("default endpoint")
            .to_string();
        Self {
            workspace,
            model_label: format!(
                "{}/{} ({endpoint})",
                config.model.provider, config.model.model
            ),
            permission_label: if allow_elevated {
                "elevated"
            } else {
                "sandbox"
            },
        }
    }
}

struct TuiApp {
    info: TuiInfo,
    input: String,
    transcript: Vec<(String, String)>,
    status: String,
}

impl TuiApp {
    fn new(info: TuiInfo) -> Self {
        Self {
            info,
            input: String::new(),
            transcript: Vec::new(),
            status: "ready".to_string(),
        }
    }

    fn push(&mut self, role: impl Into<String>, content: impl Into<String>) {
        self.transcript.push((role.into(), content.into()));
    }

    fn render(&self, frame: &mut Frame<'_>) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(4),
                Constraint::Min(5),
                Constraint::Length(3),
                Constraint::Length(1),
            ])
            .split(frame.area());

        let header = Paragraph::new(vec![
            Line::from(vec![
                Span::styled("mxagent", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw("  "),
                Span::raw(&self.info.model_label),
            ]),
            Line::from(format!(
                "workspace: {}",
                self.info.workspace.to_string_lossy()
            )),
            Line::from(format!("permissions: {}", self.info.permission_label)),
        ])
        .block(Block::default().borders(Borders::ALL).title("Config"));
        frame.render_widget(header, chunks[0]);

        let transcript = if self.transcript.is_empty() {
            vec![Line::from("Start typing below. Use Esc or Ctrl-C to quit.")]
        } else {
            self.transcript
                .iter()
                .flat_map(|(role, content)| transcript_lines(role, content))
                .collect()
        };
        let transcript = Paragraph::new(transcript)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title("Conversation"));
        frame.render_widget(transcript, chunks[1]);

        let input = Paragraph::new(self.input.as_str())
            .block(Block::default().borders(Borders::ALL).title("Message"));
        frame.render_widget(input, chunks[2]);
        frame.set_cursor_position(input_cursor_position(chunks[2], &self.input));

        let footer = Paragraph::new(format!("status: {}", self.status));
        frame.render_widget(footer, chunks[3]);
    }
}

fn transcript_lines(role: &str, content: &str) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(Span::styled(
        role.to_string(),
        Style::default()
            .fg(role_color(role))
            .add_modifier(Modifier::BOLD),
    ))];

    if content.is_empty() {
        lines.push(Line::from(""));
    } else {
        lines.extend(content.lines().map(|line| Line::from(line.to_string())));
    }
    lines.push(Line::from(""));

    lines
}

fn input_cursor_position(area: ratatui::layout::Rect, input: &str) -> (u16, u16) {
    let inner_width = area.width.saturating_sub(2);
    let input_width = UnicodeWidthStr::width(input) as u16;
    let column = input_width.min(inner_width.saturating_sub(1));

    (area.x + 1 + column, area.y + 1)
}

fn role_color(role: &str) -> Color {
    match role {
        "You" => Color::Cyan,
        "Agent" => Color::Green,
        "System" => Color::Yellow,
        "Permission" => Color::Magenta,
        "Error" => Color::Red,
        _ => Color::White,
    }
}

#[cfg(test)]
mod tests {
    use ratatui::layout::Rect;

    use super::{input_cursor_position, transcript_lines};

    #[test]
    fn cursor_uses_terminal_width_instead_of_utf8_bytes() {
        let area = Rect::new(10, 5, 80, 3);

        assert_eq!(input_cursor_position(area, "你好,你是谁?"), (23, 6));
    }

    #[test]
    fn transcript_preserves_content_line_breaks() {
        let lines = transcript_lines("System", "/compact\n/help\n/exit");

        assert_eq!(lines.len(), 5);
        assert_eq!(lines[1].to_string(), "/compact");
        assert_eq!(lines[2].to_string(), "/help");
        assert_eq!(lines[3].to_string(), "/exit");
    }
}
