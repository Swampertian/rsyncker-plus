use std::process::Command;

use rsync_tui::doctor::{self, Level};

#[test]
fn rsync_check() {
    let ok = doctor::rsync(Some("rsync  version 3.2.7  protocol version 31"));
    assert_eq!((ok.level, ok.detail.as_str()), (Level::Ok, "3.2.7"));
    assert_eq!(doctor::rsync(Some("rsync  version 3.0.9  protocol version 30")).level, Level::Error);
    assert_eq!(doctor::rsync(Some("openrsync: protocol version 29")).level, Level::Error);
    assert_eq!(doctor::rsync(None).level, Level::Error);
    assert_eq!(doctor::rsync(Some("???")).level, Level::Warning);
}

#[test]
fn systemd_check() {
    assert_eq!(doctor::parse_systemd_version("systemd 255 (255.4-1ubuntu8)\n+PAM +AUDIT"), Some(255));
    let ok = doctor::systemd(Some("systemd 249 (249.11)"));
    assert_eq!((ok.level, ok.detail.as_str()), (Level::Ok, "249"));
    let old = doctor::systemd(Some("systemd 208"));
    assert_eq!(old.level, Level::Error);
    assert!(old.detail.contains("212"), "{}", old.detail);
    assert_eq!(doctor::systemd(None).level, Level::Error);
}

#[test]
fn linger_check() {
    assert_eq!(doctor::linger(Some("Linger=yes"), "ana").level, Level::Ok);
    let off = doctor::linger(Some("Linger=no"), "ana");
    assert_eq!(off.level, Level::Warning);
    assert!(off.detail.contains("loginctl enable-linger ana"), "{}", off.detail);
    assert_eq!(doctor::linger(None, "ana").level, Level::Warning);
}

#[test]
fn inotify_check() {
    assert_eq!(doctor::inotify(Some("524288\n")).level, Level::Ok);
    let low = doctor::inotify(Some("8192\n"));
    assert_eq!(low.level, Level::Warning);
    assert!(low.detail.contains("max_user_watches"), "{}", low.detail);
    assert_eq!(doctor::inotify(None).level, Level::Warning);
}

#[test]
fn ssh_check() {
    let ok = doctor::ssh(Some("OpenSSH_9.6p1 Ubuntu-3ubuntu13, OpenSSL 3.0.13\n"));
    assert_eq!(ok.level, Level::Ok);
    assert!(ok.detail.starts_with("OpenSSH_9.6p1"));
    assert_eq!(doctor::ssh(None).level, Level::Warning);
}

#[test]
fn doctor_command_prints_every_check_as_json() {
    let output = Command::new(env!("CARGO_BIN_EXE_rsync-tui")).args(["doctor", "--json"]).output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let names: Vec<&str> = report["checks"].as_array().unwrap().iter().map(|check| check["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["rsync", "systemd", "linger", "inotify", "ssh"]);
    assert_eq!(report["ok"].as_bool().unwrap(), output.status.success());
}
