use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use anyhow::Result;
use ratatui::Frame;
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Block, Clear, Paragraph};

use crate::browser::{self, Browser};
use crate::discover::Device;
use crate::remote::{Protocol, Remote, Side};
use crate::tui::mouse::Hits;
use crate::tui::screens::job_form::JobForm;
use crate::tui::view::{centered, key_hints};

type Loaded = (PathBuf, PathBuf, Result<Vec<String>, String>);

#[derive(Debug)]
pub struct Browse {
    pub form: Box<JobForm>,
    browser: Browser,
    pub entries: Vec<String>,
    pub selected: usize,
    pub error: Option<String>,
    pending: Option<Receiver<Loaded>>,
}

impl Browse {
    pub fn start(form: Box<JobForm>, device: &Device) -> Self {
        let credential = form.credential.value().trim().to_string();
        let credential = (!credential.is_empty() && credential.starts_with('/')).then(|| PathBuf::from(credential));
        let mut remote = Remote {
            side: Side::Source,
            protocol: device.protocol,
            host: device.host.clone(),
            user: None,
            port: device.port,
            identity: None,
            password_file: None,
        };
        match device.protocol {
            Protocol::Ssh => remote.identity = credential,
            Protocol::Daemon => remote.password_file = credential,
        }
        let mut view = Self { form, browser: Browser::new(remote), entries: Vec::new(), selected: 0, error: None, pending: None };
        view.load();
        view
    }

    fn load(&mut self) {
        self.selected = 0;
        self.error = None;
        if let Some(cached) = self.browser.cached() {
            self.entries = cached.clone();
            self.pending = None;
            return;
        }
        self.entries.clear();
        let (sender, receiver) = mpsc::channel();
        let remote = self.browser.remote.clone();
        let program = self.browser.program().to_path_buf();
        let ssh = self.browser.ssh().to_path_buf();
        let needs_start = self.browser.needs_start();
        let requested = self.browser.path.clone();
        thread::spawn(move || {
            let path = if needs_start { browser::start_path_with(&ssh, &remote) } else { Ok(requested.clone()) };
            let (path, result) = match path {
                Ok(path) => {
                    let result = browser::list_dirs_with(&program, &remote, &path);
                    (path, result)
                }
                Err(error) => (requested.clone(), Err(error)),
            };
            let _ = sender.send((requested, path, result.map_err(|error| format!("{error:#}"))));
        });
        self.pending = Some(receiver);
    }

    pub fn update(&mut self) {
        let Some(pending) = &self.pending else {
            return;
        };
        match pending.try_recv() {
            Ok((requested, path, Ok(names))) => {
                self.browser.store(path.clone(), names.clone());
                if requested == self.browser.path {
                    self.browser.set_path(path);
                    self.entries = names;
                }
                self.pending = None;
            }
            Ok((_, _, Err(error))) => {
                self.error = Some(error);
                self.pending = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.error = Some("listagem interrompida".to_string());
                self.pending = None;
            }
        }
    }

    pub fn is_loading(&self) -> bool {
        self.pending.is_some()
    }

    pub fn move_by(&mut self, delta: isize) {
        let max = self.entries.len().saturating_sub(1) as isize;
        self.selected = (self.selected as isize + delta).clamp(0, max.max(0)) as usize;
    }

    pub fn enter(&mut self) {
        if let Some(name) = self.entries.get(self.selected).cloned() {
            self.browser.enter(&name);
            self.load();
        }
    }

    pub fn back(&mut self) {
        self.browser.back();
        self.load();
    }

    pub fn finish(mut self) -> Box<JobForm> {
        self.form.set_focused(&self.browser.selection());
        self.form
    }
}

pub fn render(frame: &mut Frame, view: &Browse, hits: &mut Hits) {
    let area = centered(frame.area(), 84, 20);
    let title = format!(" {} ", view.browser.selection());
    let block = Block::bordered().title(title).border_style(Style::new().fg(Color::Cyan));
    let inner = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();
    if view.is_loading() {
        lines.push(Line::from(" listando…").cyan());
    } else if let Some(error) = &view.error {
        lines.push(Line::from(format!(" ! {error}")).yellow());
    } else if view.entries.is_empty() {
        lines.push(Line::from(" nenhuma pasta aqui").dark_gray());
    }
    let visible = inner.height.saturating_sub(lines.len() as u16 + 1) as usize;
    let offset = view.selected.saturating_sub(visible.saturating_sub(1));
    for (i, name) in view.entries.iter().enumerate().skip(offset).take(visible) {
        let style = if i == view.selected { Style::new().add_modifier(Modifier::REVERSED) } else { Style::new() };
        lines.push(Line::styled(format!(" {name}/"), style));
    }
    frame.render_widget(Paragraph::new(lines), inner);

    let keys = ratatui::layout::Rect { y: inner.y + inner.height.saturating_sub(1), height: 1, ..inner };
    let items = [("↑↓", "escolher", None), ("Enter", "entrar", None), ("Backspace", "voltar", None), ("s", "usar esta pasta", None), ("Esc", "cancelar", None)];
    frame.render_widget(key_hints(keys, &items, hits), keys);
}
