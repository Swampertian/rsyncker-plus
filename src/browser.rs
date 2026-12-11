use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use crate::remote::{self, Remote};

const TIMEOUT: Duration = Duration::from_secs(20);

pub fn parse_list(text: &str) -> Vec<String> {
    let mut names: Vec<String> = text.lines().filter_map(parse_line).collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    names
}

fn parse_line(line: &str) -> Option<String> {
    let first = line.split_whitespace().next()?;
    let is_entry = first.len() == 10 && first.chars().all(|c| c.is_ascii_alphabetic() || c == '-');
    if !is_entry {
        return Some(first.to_string());
    }
    if !first.starts_with('d') {
        return None;
    }
    let mut rest = line;
    for _ in 0..4 {
        rest = rest.trim_start();
        rest = &rest[rest.find(char::is_whitespace)?..];
    }
    let name = rest.trim_start();
    if name.is_empty() || name == "." || name == ".." {
        return None;
    }
    Some(name.to_string())
}

pub fn list_dirs(remote: &Remote, path: &Path) -> Result<Vec<String>> {
    list_dirs_with(Path::new("rsync"), remote, path)
}

pub fn list_dirs_with(program: &Path, remote: &Remote, path: &Path) -> Result<Vec<String>> {
    let mut child = remote::rsync_command_with(program)
        .args(remote.rsync_options())
        .args(["--list-only", "--dirs"])
        .arg(remote.spec(path))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("não foi possível executar rsync (está instalado?)")?;
    let mut stdout = child.stdout.take().context("sem saída do rsync")?;
    let mut stderr = child.stderr.take().context("sem erro do rsync")?;
    let out = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let err = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            bail!("tempo esgotado ao listar {}", remote.label(path));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let stdout = out.join().unwrap_or_default();
    let stderr = err.join().unwrap_or_default();
    if !status.success() {
        bail!("{}", remote::explain(&stderr).unwrap_or_else(|| remote::last_line(&stderr)));
    }
    Ok(parse_list(&stdout))
}

#[derive(Debug)]
pub struct Browser {
    pub remote: Remote,
    pub path: PathBuf,
    program: PathBuf,
    cache: HashMap<PathBuf, Vec<String>>,
}

impl Browser {
    pub fn new(remote: Remote) -> Self {
        Browser { remote, path: PathBuf::new(), program: PathBuf::from("rsync"), cache: HashMap::new() }
    }

    pub fn with_program(mut self, program: PathBuf) -> Self {
        self.program = program;
        self
    }

    pub fn entries(&mut self) -> Result<Vec<String>> {
        if let Some(cached) = self.cache.get(&self.path) {
            return Ok(cached.clone());
        }
        let names = list_dirs_with(&self.program, &self.remote, &self.path)?;
        self.cache.insert(self.path.clone(), names.clone());
        Ok(names)
    }

    pub fn cached(&self) -> Option<&Vec<String>> {
        self.cache.get(&self.path)
    }

    pub fn store(&mut self, path: PathBuf, names: Vec<String>) {
        self.cache.insert(path, names);
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn enter(&mut self, name: &str) {
        self.path = self.path.join(name);
    }

    pub fn back(&mut self) {
        self.path.pop();
    }

    pub fn selection(&self) -> String {
        self.remote.label(&self.path)
    }
}
