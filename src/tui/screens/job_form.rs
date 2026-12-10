use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use anyhow::{Context, Result, bail};
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

use crate::connection;
use crate::job::{self, Job, Mode, Schedule};
use crate::paths::{expand_home, shorten_home};
use crate::remote;
use crate::tui::input::TextInput;
use crate::tui::mouse::{Hits, Target};
use crate::tui::view::{centered, key_hints, mode_label, schedule_label};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Source,
    Destination,
    Credential,
    Name,
    Mode,
    Schedule,
    OnChange,
    Excludes,
    Bwlimit,
}

pub const FIELDS: [Field; 9] =
    [Field::Source, Field::Destination, Field::Credential, Field::Name, Field::Mode, Field::Schedule, Field::OnChange, Field::Excludes, Field::Bwlimit];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormEvent {
    None,
    Cancel,
    Submit,
    Discover,
    Test,
}

#[derive(Debug, Clone)]
pub struct JobForm {
    pub original: Option<Job>,
    pub source: TextInput,
    pub destination: TextInput,
    pub credential: TextInput,
    pub name: TextInput,
    pub mode: Mode,
    pub schedule: Schedule,
    pub on_change: bool,
    pub excludes: TextInput,
    pub bwlimit: TextInput,
    pub focus: usize,
    pub error: Option<String>,
    pub notice: Option<String>,
    testing: Option<Rc<Receiver<Result<String, String>>>>,
    name_edited: bool,
}

impl JobForm {
    pub fn new() -> Self {
        Self {
            original: None,
            source: TextInput::default(),
            destination: TextInput::default(),
            credential: TextInput::default(),
            name: TextInput::default(),
            mode: Mode::Copy,
            schedule: Schedule::Daily,
            on_change: false,
            excludes: TextInput::default(),
            bwlimit: TextInput::default(),
            focus: 0,
            error: None,
            notice: None,
            testing: None,
            name_edited: false,
        }
    }

    pub fn edit(job: &Job) -> Self {
        Self {
            original: Some(job.clone()),
            source: TextInput::new(&job.source_label()),
            destination: TextInput::new(&job.destination_label()),
            credential: TextInput::new(&job.remote.as_ref().and_then(|r| r.credential()).map(shorten_home).unwrap_or_default()),
            name: TextInput::new(&job.name),
            mode: job.mode,
            schedule: job.schedule,
            on_change: job.on_change,
            excludes: TextInput::new(&job.excludes.join(", ")),
            bwlimit: TextInput::new(&job.bwlimit_kbps.map(|v| v.to_string()).unwrap_or_default()),
            focus: 0,
            error: None,
            notice: None,
            testing: None,
            name_edited: true,
        }
    }

    pub fn is_new(&self) -> bool {
        self.original.is_none()
    }

    pub fn focused(&self) -> Field {
        FIELDS[self.focus]
    }

    pub fn on_key(&mut self, key: KeyEvent) -> FormEvent {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => return FormEvent::Cancel,
            KeyCode::Char('s') if ctrl => return FormEvent::Submit,
            KeyCode::F(2) if self.picks_endpoint() => return FormEvent::Discover,
            KeyCode::F(3) => return FormEvent::Test,
            KeyCode::Enter if self.focus == FIELDS.len() - 1 => return FormEvent::Submit,
            KeyCode::Enter | KeyCode::Tab | KeyCode::Down => self.move_focus(1),
            KeyCode::BackTab | KeyCode::Up => self.move_focus(-1),
            _ => self.edit_field(key),
        }
        FormEvent::None
    }

    pub fn picks_endpoint(&self) -> bool {
        matches!(self.focused(), Field::Source | Field::Destination)
    }

    pub fn start_test(&mut self) {
        self.clear_test();
        self.error = None;
        let job = match self.to_job() {
            Ok(job) => job,
            Err(error) => {
                self.error = Some(format!("{error:#}"));
                return;
            }
        };
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(connection::test(&job).map_err(|error| format!("{error:#}")));
        });
        self.testing = Some(Rc::new(receiver));
        self.notice = Some("testando conexão…".to_string());
    }

    pub fn update(&mut self) {
        let Some(receiver) = &self.testing else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("teste interrompido".to_string()),
        };
        self.clear_test();
        match result {
            Ok(message) => self.notice = Some(message),
            Err(error) => self.error = Some(error),
        }
    }

    fn clear_test(&mut self) {
        self.testing = None;
        self.notice = None;
    }

    pub fn set_focused(&mut self, value: &str) {
        self.clear_test();
        match self.focused() {
            Field::Source => {
                self.source.set(value);
                self.suggest_name();
            }
            Field::Destination => self.destination.set(value),
            _ => {}
        }
    }

    pub fn click(&mut self, index: usize) {
        if index >= FIELDS.len() {
            return;
        }
        if self.focus == index && matches!(self.focused(), Field::Mode | Field::Schedule | Field::OnChange) {
            self.edit_field(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        }
        self.focus = index;
    }

    pub fn move_focus(&mut self, delta: isize) {
        let len = FIELDS.len() as isize;
        self.focus = (self.focus as isize + delta).rem_euclid(len) as usize;
    }

    fn edit_field(&mut self, key: KeyEvent) {
        let forward = matches!(key.code, KeyCode::Right | KeyCode::Char(' '));
        let backward = key.code == KeyCode::Left;
        let before = (self.source.value().to_string(), self.destination.value().to_string(), self.credential.value().to_string());
        match self.focused() {
            Field::Mode if forward || backward => {
                self.mode = match self.mode {
                    Mode::Copy => Mode::Mirror,
                    Mode::Mirror => Mode::Copy,
                };
            }
            Field::Schedule if forward || backward => {
                let all = [Schedule::None, Schedule::Hourly, Schedule::Daily, Schedule::Weekly];
                let i = all.iter().position(|s| *s == self.schedule).unwrap_or(0);
                let next = if forward { i + 1 } else { i + all.len() - 1 };
                self.schedule = all[next % all.len()];
            }
            Field::OnChange if forward || backward => self.on_change = !self.on_change && !self.source_is_remote(),
            Field::Mode | Field::Schedule | Field::OnChange => {}
            Field::Name if !self.is_new() => {}
            Field::Name => {
                if self.name.handle(key) {
                    self.name_edited = !self.name.value().is_empty();
                }
            }
            Field::Source => {
                if self.source.handle(key) {
                    self.suggest_name();
                }
            }
            Field::Destination => {
                self.destination.handle(key);
            }
            Field::Credential => {
                self.credential.handle(key);
            }
            Field::Excludes => {
                self.excludes.handle(key);
            }
            Field::Bwlimit => {
                self.bwlimit.handle(key);
            }
        }
        if before != (self.source.value().to_string(), self.destination.value().to_string(), self.credential.value().to_string()) {
            self.clear_test();
        }
    }

    fn suggest_name(&mut self) {
        if self.is_new() && !self.name_edited {
            let suggestion = job::name_from_path(&expand_home(self.source.value()));
            self.name.set(&suggestion);
        }
    }

    pub fn source_is_remote(&self) -> bool {
        matches!(remote::parse(self.source.value().trim()), Ok(remote::Endpoint::Remote(_)))
    }

    pub fn to_job(&self) -> Result<Job> {
        let source = self.source.value().trim();
        let destination = self.destination.value().trim();
        if source.is_empty() {
            bail!("informe a origem");
        }
        if destination.is_empty() {
            bail!("informe o destino");
        }
        let name = self.name.value().trim();
        job::validate_name(name)?;

        let source = remote::parse(source).context("origem")?;
        let destination = remote::parse(destination).context("destino")?;
        let credential = self.credential.value().trim();
        let credential = (!credential.is_empty()).then(|| expand_home(credential));
        if let Some(file) = &credential {
            if !file.is_file() {
                bail!("arquivo de chave/senha não existe: {}", file.display());
            }
        }
        let mut job = Job::from_endpoints(name, source, destination, self.mode, credential)?;
        job.schedule = self.schedule;
        job.on_change = self.on_change;
        job.check_on_change()?;
        job.excludes = self.excludes.value().split(',').map(str::trim).filter(|p| !p.is_empty()).map(String::from).collect();
        let bwlimit = self.bwlimit.value().trim();
        job.bwlimit_kbps = if bwlimit.is_empty() { None } else { Some(bwlimit.parse().context("limite de banda deve ser um número (KB/s)")?) };
        if let Some(original) = &self.original {
            job.enabled = original.enabled;
            job.debounce_secs = original.debounce_secs;
            job.max_wait_secs = original.max_wait_secs;
            job.cooldown_secs = original.cooldown_secs;
        }
        Ok(job)
    }

    pub fn credential_warning(&self) -> Option<&'static str> {
        let value = self.credential.value().trim();
        if value.is_empty() || value.starts_with('/') || value.starts_with('~') {
            return None;
        }
        Some("isto não parece um caminho: informe o arquivo da chave ou da senha, não a senha em si")
    }

    pub fn changes_remote(&self, job: &Job) -> bool {
        job.remote.is_some() && self.original.as_ref().is_some_and(|o| o.remote != job.remote || o.source != job.source || o.destination != job.destination)
    }

    pub fn turns_into_mirror(&self) -> bool {
        self.mode == Mode::Mirror && self.original.as_ref().is_none_or(|o| o.mode != Mode::Mirror)
    }
}

impl Default for JobForm {
    fn default() -> Self {
        Self::new()
    }
}

const LABEL_WIDTH: u16 = 14;

pub fn render(frame: &mut Frame, form: &JobForm, hits: &mut Hits) {
    let area = centered(frame.area(), 84, 25);
    let title = if form.is_new() { " Novo job " } else { " Editar job " };
    let block = Block::bordered().title(title).border_style(Style::new().fg(Color::Cyan));
    let inner = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);

    let value_width = inner.width.saturating_sub(LABEL_WIDTH + 1) as usize;
    let mut lines = Vec::new();
    let mut cursor = None;

    for (i, field) in FIELDS.iter().enumerate() {
        let focused = i == form.focus;
        let label_style = if focused { Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD) } else { Style::new().fg(Color::Gray) };
        let label = Span::styled(format!("{:<width$}", label_of(*field), width = LABEL_WIDTH as usize), label_style);
        let value = match field {
            Field::Mode => choice(mode_label(form.mode), focused),
            Field::Schedule => choice(schedule_label(form.schedule), focused),
            Field::OnChange if form.source_is_remote() && !form.on_change => Span::styled("não (travado: origem remota)", Style::new().fg(Color::DarkGray)),
            Field::OnChange => choice(if form.on_change { "sim" } else { "não" }, focused),
            _ => {
                let input = input_of(form, *field);
                let (visible, col) = input.window(value_width);
                let editable = !matches!(field, Field::Name) || form.is_new();
                if focused && editable {
                    cursor = Some(Position::new(inner.x + LABEL_WIDTH + 1 + col as u16, inner.y + lines.len() as u16));
                }
                let style = if editable { Style::new() } else { Style::new().fg(Color::DarkGray) };
                Span::styled(visible, style)
            }
        };
        hits.add(Rect { y: inner.y + lines.len() as u16, height: 1, ..inner }, Target::Field(i));
        lines.push(Line::from(vec![label, " ".into(), value]));
        if let Some(hint) = hint_of(*field) {
            lines.push(Line::from(format!("{:width$} {hint}", "", width = LABEL_WIDTH as usize)).dark_gray());
        }
    }

    lines.push(Line::default());
    if form.mode == Mode::Mirror {
        lines.push(Line::from("⚠ espelho apaga no destino o que não existir na origem").yellow());
    }
    if let Some(warning) = form.credential_warning() {
        lines.push(Line::from(format!("⚠ {warning}")).yellow());
    }
    if let Some(notice) = &form.notice {
        lines.push(Line::from(notice.clone()).green());
    }
    if let Some(error) = &form.error {
        lines.extend(format!("✗ {error}").lines().map(|line| Line::from(line.to_string()).red()));
    }

    let help_area = Rect { y: inner.y + inner.height.saturating_sub(1), height: 1, ..inner };
    frame.render_widget(Paragraph::new(lines), inner);
    let items = [
        ("Tab", "campos", None),
        ("←→", "opções", None),
        ("F2", "rede", Some(Target::Discover)),
        ("F3", "testar", Some(Target::Test)),
        ("Ctrl+S", "salvar", Some(Target::Submit)),
        ("Esc", "cancelar", Some(Target::Cancel)),
    ];
    frame.render_widget(key_hints(help_area, &items, hits), help_area);
    if let Some(position) = cursor {
        frame.set_cursor_position(position);
    }
}

fn label_of(field: Field) -> &'static str {
    match field {
        Field::Source => "Origem",
        Field::Destination => "Destino",
        Field::Credential => "Chave/senha",
        Field::Name => "Nome",
        Field::Mode => "Modo",
        Field::Schedule => "Agenda",
        Field::OnChange => "Ao alterar",
        Field::Excludes => "Ignorar",
        Field::Bwlimit => "Banda (KB/s)",
    }
}

fn hint_of(field: Field) -> Option<&'static str> {
    match field {
        Field::Source => Some("local ou remoto: usuário@host:/caminho, rsync://host/módulo"),
        Field::Destination => Some("a pasta precisa existir · F2 busca dispositivos na rede"),
        Field::Credential => Some("caminho do arquivo: ~/.ssh/id_ed25519 (ssh) ou ~/.rsync.pass (rsync://)"),
        Field::OnChange => Some("roda sozinho quando algo muda na origem"),
        Field::Excludes => Some("separados por vírgula: .cache, *.tmp"),
        Field::Bwlimit => Some("vazio = sem limite"),
        _ => None,
    }
}

fn input_of(form: &JobForm, field: Field) -> &TextInput {
    match field {
        Field::Source => &form.source,
        Field::Destination => &form.destination,
        Field::Credential => &form.credential,
        Field::Name => &form.name,
        Field::Excludes => &form.excludes,
        _ => &form.bwlimit,
    }
}

fn choice(label: &str, focused: bool) -> Span<'static> {
    let text = format!("◀ {label} ▶");
    if focused { Span::styled(text, Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD)) } else { Span::raw(text) }
}
