use crate::cli::Mode;
use crossterm::{
    event::{self, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Terminal,
};
use std::{io, time::Duration};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Role {
    User,
    Agent,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Message {
    role: Role,
    text: String,
}

#[derive(Debug)]
pub struct App {
    cwd: String,
    mode: Mode,
    input: String,
    messages: Vec<Message>,
    should_quit: bool,
}

impl App {
    pub fn new(cwd: &std::path::Path, mode: Mode) -> Self {
        Self {
            cwd: cwd.display().to_string(),
            mode,
            input: String::new(),
            messages: vec![Message {
                role: Role::System,
                text: "Nirmaan is ready. Provider and tool execution are not configured yet."
                    .into(),
            }],
            should_quit: false,
        }
    }

    pub fn submit(&mut self) {
        let text = self.input.trim();
        if text.is_empty() {
            return;
        }
        self.messages.push(Message {
            role: Role::User,
            text: text.to_string(),
        });
        self.messages.push(Message {
            role: Role::Agent,
            text: "This prompt is retained in the interface. Connect a provider to execute it."
                .into(),
        });
        self.input.clear();
    }

    pub fn cycle_mode(&mut self) {
        self.mode = match self.mode {
            Mode::Plan => Mode::Interactive,
            Mode::Interactive => Mode::Autonomous,
            Mode::Autonomous => Mode::Plan,
        };
    }

    fn handle_key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        if modifiers.contains(KeyModifiers::CONTROL) {
            match code {
                KeyCode::Char('c') | KeyCode::Char('q') => self.should_quit = true,
                KeyCode::Char('m') => self.cycle_mode(),
                _ => {}
            }
            return;
        }

        match code {
            KeyCode::Esc => self.should_quit = true,
            KeyCode::Enter => self.submit(),
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Char(ch) => self.input.push(ch),
            _ => {}
        }
    }
}

pub fn run(cwd: &std::path::Path, mode: Mode) -> anyhow::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = ratatui::backend::CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let mut app = App::new(cwd, mode);
    let result = event_loop(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}

fn event_loop(
    terminal: &mut Terminal<ratatui::backend::CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> anyhow::Result<()> {
    loop {
        terminal.draw(|frame| draw(frame, app))?;
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                app.handle_key(key.code, key.modifiers);
            }
        }
        if app.should_quit {
            return Ok(());
        }
    }
}

fn draw(frame: &mut ratatui::Frame<'_>, app: &App) {
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(frame.area());

    let mode = format!("{:?}", app.mode);
    let header = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(
                " Nirmaan ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("v{}", env!("CARGO_PKG_VERSION"))),
            Span::raw("  "),
            Span::styled(format!("{mode} mode"), Style::default().fg(Color::Yellow)),
        ]),
        Line::from(Span::styled(
            format!(" {}", app.cwd),
            Style::default().fg(Color::DarkGray),
        )),
    ])
    .block(Block::default().borders(Borders::ALL));
    frame.render_widget(header, areas[0]);

    let lines: Vec<Line> = app
        .messages
        .iter()
        .flat_map(|message| {
            let (label, color) = match message.role {
                Role::User => ("You", Color::Green),
                Role::Agent => ("Nirmaan", Color::Cyan),
                Role::System => ("System", Color::DarkGray),
            };
            vec![Line::from(vec![
                Span::styled(
                    format!("{label}: "),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::raw(message.text.clone()),
            ])]
        })
        .collect();
    frame.render_widget(
        Paragraph::new(lines)
            .block(Block::default().borders(Borders::ALL).title("Conversation"))
            .wrap(Wrap { trim: false }),
        areas[1],
    );

    let input = Paragraph::new(app.input.as_str())
        .block(Block::default().borders(Borders::ALL).title("Message"));
    frame.render_widget(input, areas[2]);
    frame.set_cursor_position((
        areas[2].x
            + app
                .input
                .len()
                .min(areas[2].width.saturating_sub(2) as usize) as u16
            + 1,
        areas[2].y + 1,
    ));

    let status =
        Paragraph::new(" Enter send  Ctrl+M mode  Esc/Ctrl+C quit ").style(Style::default());
    frame.render_widget(status, areas[3]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submit_adds_user_and_agent_messages() {
        let mut app = App::new(std::path::Path::new("/tmp/project"), Mode::Interactive);
        app.input = "Review this project".into();
        app.submit();

        assert!(app.input.is_empty());
        assert_eq!(app.messages.len(), 3);
        assert_eq!(app.messages[1].role, Role::User);
        assert_eq!(app.messages[1].text, "Review this project");
        assert_eq!(app.messages[2].role, Role::Agent);
    }

    #[test]
    fn mode_cycles_without_requiring_restart() {
        let mut app = App::new(std::path::Path::new("/tmp"), Mode::Plan);
        app.cycle_mode();
        assert_eq!(app.mode, Mode::Interactive);
        app.cycle_mode();
        assert_eq!(app.mode, Mode::Autonomous);
        app.cycle_mode();
        assert_eq!(app.mode, Mode::Plan);
    }

    #[test]
    fn escape_and_ctrl_c_request_quit() {
        let mut app = App::new(std::path::Path::new("/tmp"), Mode::Interactive);
        app.handle_key(KeyCode::Esc, KeyModifiers::NONE);
        assert!(app.should_quit);

        let mut app = App::new(std::path::Path::new("/tmp"), Mode::Interactive);
        app.handle_key(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert!(app.should_quit);
    }
}
