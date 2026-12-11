use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Block, Clear, Paragraph};

use crate::daemon::systemd;
use crate::tui::mouse::{Hits, Target};
use crate::tui::view::{centered, key_hints};

pub const MAX_LINES: usize = 300;

pub fn journal_args(name: &str) -> Vec<String> {
    vec![
        "--user".to_string(),
        "-u".to_string(),
        systemd::service_name(name),
        "-u".to_string(),
        systemd::watch_name(name),
        "-n".to_string(),
        MAX_LINES.to_string(),
        "--reverse".to_string(),
        "--no-pager".to_string(),
        "-o".to_string(),
        "short-iso".to_string(),
    ]
}

fn is_marker(line: &str) -> bool {
    line.starts_with("-- ") && line.ends_with(" --")
}

pub fn filter(text: &str) -> Vec<String> {
    text.lines().map(str::trim_end).filter(|line| !line.is_empty() && !is_marker(line)).map(String::from).collect()
}

fn read(program: &Path, name: &str) -> Result<Vec<String>, String> {
    let output = Command::new(program)
        .args(journal_args(name))
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("não foi possível executar journalctl: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(stderr.lines().last().unwrap_or("journalctl falhou").to_string());
    }
    Ok(filter(&String::from_utf8_lossy(&output.stdout)))
}

#[derive(Debug)]
pub struct Logs {
    pub name: String,
    pub lines: Vec<String>,
    pub error: Option<String>,
    pub scroll: usize,
    pending: Option<Receiver<Result<Vec<String>, String>>>,
}

impl Logs {
    pub fn start(name: &str) -> Self {
        Self::start_with(PathBuf::from("journalctl"), name)
    }

    pub fn start_with(program: PathBuf, name: &str) -> Self {
        let (sender, receiver) = mpsc::channel();
        let job = name.to_string();
        thread::spawn(move || {
            let _ = sender.send(read(&program, &job));
        });
        Self { name: name.to_string(), lines: Vec::new(), error: None, scroll: 0, pending: Some(receiver) }
    }

    pub fn update(&mut self) {
        let Some(pending) = &self.pending else {
            return;
        };
        match pending.try_recv() {
            Ok(Ok(lines)) => {
                self.lines = lines;
                self.pending = None;
            }
            Ok(Err(error)) => {
                self.error = Some(error);
                self.pending = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.error = Some("leitura dos logs interrompida".to_string());
                self.pending = None;
            }
        }
    }

    pub fn is_loading(&self) -> bool {
        self.pending.is_some()
    }

    pub fn scroll_by(&mut self, delta: isize) {
        let max = self.lines.len().saturating_sub(1) as isize;
        self.scroll = (self.scroll as isize + delta).clamp(0, max.max(0)) as usize;
    }
}

pub fn render(frame: &mut Frame, logs: &Logs, hits: &mut Hits) {
    let screen = frame.area();
    let area = centered(screen, screen.width.saturating_sub(4).min(140), screen.height.saturating_sub(2));
    let block = Block::bordered().title(format!(" Logs: {} (mais recentes primeiro) ", logs.name)).border_style(Style::new().fg(Color::Cyan));
    let inner = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    let [list, keys] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);

    let lines: Vec<Line> = if logs.is_loading() {
        vec![Line::from(" lendo journalctl…").cyan()]
    } else if let Some(error) = &logs.error {
        vec![Line::from(format!(" ! {error}")).yellow()]
    } else if logs.lines.is_empty() {
        vec![Line::from(" nenhum registro deste job no journal").dark_gray()]
    } else {
        logs.lines.iter().skip(logs.scroll).take(list.height as usize).map(|line| Line::from(format!(" {line}"))).collect()
    };
    frame.render_widget(Paragraph::new(lines), list);

    let items = [("↑↓", "rolar", None), ("PgUp/PgDn", "página", None), ("Esc", "voltar", Some(Target::Cancel))];
    frame.render_widget(key_hints(keys, &items, hits), keys);
}
