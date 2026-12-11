use std::fs;
use std::process::{Command, Stdio};

use serde::Serialize;

use crate::daemon::systemd;
use crate::linger;
use crate::rsync::{self, Version};

pub const MIN_INOTIFY_WATCHES: u64 = 65_536;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Ok,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub name: &'static str,
    pub level: Level,
    pub detail: String,
}

fn check(name: &'static str, level: Level, detail: impl Into<String>) -> Check {
    Check { name, level, detail: detail.into() }
}

pub fn rsync(output: Option<&str>) -> Check {
    let Some(output) = output else {
        return check("rsync", Level::Error, "rsync não encontrado: instale o pacote rsync");
    };
    let version = rsync::parse_version(output);
    match (version, rsync::check_version(version)) {
        (_, Err(error)) => check("rsync", Level::Error, error.to_string()),
        (Version::Rsync(major, minor, patch), Ok(())) => check("rsync", Level::Ok, format!("{major}.{minor}.{patch}")),
        _ => check("rsync", Level::Warning, "versão do rsync não reconhecida"),
    }
}

pub fn parse_systemd_version(output: &str) -> Option<u32> {
    let mut words = output.lines().next()?.split_whitespace();
    (words.next()? == "systemd").then_some(())?;
    words.next()?.parse().ok()
}

pub fn systemd(output: Option<&str>) -> Check {
    let Some(output) = output else {
        return check("systemd", Level::Error, "systemctl não encontrado: os jobs agendados precisam do systemd");
    };
    match parse_systemd_version(output) {
        Some(version) if version < systemd::MIN_VERSION => {
            check("systemd", Level::Error, format!("{version} é antigo demais: precisa de {} ou mais novo", systemd::MIN_VERSION))
        }
        Some(version) => check("systemd", Level::Ok, version.to_string()),
        None => check("systemd", Level::Warning, "versão do systemd não reconhecida"),
    }
}

pub fn linger(output: Option<&str>, user: &str) -> Check {
    match output.and_then(linger::parse) {
        Some(true) => check("linger", Level::Ok, "ativo: timers rodam mesmo sem login"),
        Some(false) => check("linger", Level::Warning, linger::warning("Linger=no", user).unwrap_or_default()),
        None => check("linger", Level::Warning, "não foi possível consultar o linger (loginctl)"),
    }
}

pub fn inotify(value: Option<&str>) -> Check {
    match value.and_then(|text| text.trim().parse::<u64>().ok()) {
        Some(limit) if limit < MIN_INOTIFY_WATCHES => check(
            "inotify",
            Level::Warning,
            format!(
                "limite de {limit} pastas observadas pode faltar para \"ao alterar\". Aumente com: echo fs.inotify.max_user_watches=524288 | sudo tee /etc/sysctl.d/90-inotify.conf && sudo sysctl --system"
            ),
        ),
        Some(limit) => check("inotify", Level::Ok, format!("{limit} pastas observáveis")),
        None => check("inotify", Level::Warning, "não foi possível ler /proc/sys/fs/inotify/max_user_watches"),
    }
}

pub fn ssh(output: Option<&str>) -> Check {
    match output.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => check("ssh", Level::Ok, text.lines().next().unwrap_or(text).to_string()),
        None => check("ssh", Level::Warning, "ssh não encontrado: necessário só para origem ou destino via SSH"),
    }
}

fn capture(program: &str, args: &[&str], stderr: bool) -> Option<String> {
    let output = Command::new(program).args(args).stdin(Stdio::null()).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let bytes = if stderr { output.stderr } else { output.stdout };
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn run() -> Vec<Check> {
    let user = linger::current_user();
    vec![
        rsync(capture("rsync", &["--version"], false).as_deref()),
        systemd(capture("systemctl", &["--version"], false).as_deref()),
        linger(linger::query(&user).as_deref(), &user),
        inotify(fs::read_to_string("/proc/sys/fs/inotify/max_user_watches").ok().as_deref()),
        ssh(capture("ssh", &["-V"], true).as_deref()),
    ]
}

pub fn has_errors(checks: &[Check]) -> bool {
    checks.iter().any(|check| check.level == Level::Error)
}
