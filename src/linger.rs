use std::env;
use std::process::Command;

use crate::job::Job;

pub fn parse(output: &str) -> Option<bool> {
    output.lines().find_map(|line| match line.trim().strip_prefix("Linger=")? {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    })
}

pub fn warning(output: &str, user: &str) -> Option<String> {
    (parse(output) == Some(false))
        .then(|| format!("linger desativado: os timers só rodam enquanto você estiver logado. Ative com: loginctl enable-linger {user}"))
}

pub fn current_user() -> String {
    env::var("USER").ok().filter(|user| !user.is_empty()).unwrap_or_else(|| "$USER".to_string())
}

pub fn query(user: &str) -> Option<String> {
    let output = Command::new("loginctl").args(["show-user", user, "--property=Linger"]).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn check() -> Option<String> {
    let user = current_user();
    warning(&query(&user)?, &user)
}

pub fn needed(job: &Job) -> bool {
    job.enabled && (job.schedule.on_calendar().is_some() || job.on_change)
}
