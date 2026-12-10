use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};
use std::thread;
use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rsync_tui::job::{Job, Mode};
use rsync_tui::remote;
use rsync_tui::tui::screens::job_form::{FormEvent, JobForm};

const DENIED: &str = "echo 'ana@nas: Permission denied (publickey,password).' >&2; exit 255";
const LISTS_DIR: &str = "echo 'drwxr-xr-x 4,096 2026/01/01 00:00:00 .'";

fn fake(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn run(ssh: &str, rsync: &str, destination: &str, key: Option<&str>, extra: &[&str]) -> Output {
    let root = tempfile::tempdir().unwrap();
    let bin = root.path().join("bin");
    let source = root.path().join("fotos");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&source).unwrap();
    fake(&bin, "ssh", ssh);
    fake(&bin, "rsync", rsync);
    let config = root.path().join("config");
    let state = root.path().join("state");
    let env = [("XDG_CONFIG_HOME", &config), ("XDG_STATE_HOME", &state)];
    let source = remote::parse(source.to_str().unwrap()).unwrap();
    let job = Job::from_endpoints("fotos", source, remote::parse(destination).unwrap(), Mode::Copy, key.map(Into::into)).unwrap();
    job.save(&config.join("rsync-tui/jobs")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_rsync-tui"))
        .args(["test-connection", "fotos"])
        .args(extra)
        .envs(env)
        .env("HOME", root.path())
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn reports_success() {
    let output = run("exit 0", LISTS_DIR, "ana@nas:/backup", None, &[]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(text(&output.stdout).contains("conexão ok: ana@nas:/backup"));
}

#[test]
fn authentication_failure_suggests_ssh_copy_id() {
    let output = run(DENIED, LISTS_DIR, "ssh://ana@nas:2222/backup", Some("/home/ana/.ssh/id_backup"), &[]);
    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("ssh-copy-id -i '/home/ana/.ssh/id_backup.pub' -p 2222 ana@nas"), "{}", text(&output.stderr));
}

#[test]
fn missing_remote_folder_fails() {
    let rsync = "echo 'rsync: change_dir \"/backup\" failed: No such file or directory (2)' >&2; exit 23";
    let output = run("exit 0", rsync, "ana@nas:/backup", None, &["--json"]);
    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("pasta remota não existe"), "{}", text(&output.stderr));
}

#[test]
fn form_tests_connection_with_f3() {
    let mut form = JobForm::new();
    assert_eq!(form.on_key(KeyEvent::new(KeyCode::F(3), KeyModifiers::NONE)), FormEvent::Test);
    form.source.set("/tmp");
    form.destination.set("/tmp/destino");
    form.name.set("local");
    form.start_test();
    for _ in 0..200 {
        form.update();
        if form.error.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(form.error.unwrap().contains("sem lado remoto"));
}
