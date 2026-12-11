use std::path::PathBuf;

use rsync_tui::job::{Job, Mode, Schedule};
use rsync_tui::linger;

#[test]
fn reads_linger_property() {
    assert_eq!(linger::parse("Linger=yes\n"), Some(true));
    assert_eq!(linger::parse("Linger=no\n"), Some(false));
    assert_eq!(linger::parse("Failed to get user: No such user\n"), None);
}

#[test]
fn disabled_linger_warns_with_enable_command() {
    let warning = linger::warning("Linger=no\n", "ana").unwrap();
    assert!(warning.contains("linger desativado"), "{warning}");
    assert!(warning.contains("loginctl enable-linger ana"), "{warning}");
}

#[test]
fn enabled_or_unknown_linger_does_not_warn() {
    assert!(linger::warning("Linger=yes\n", "ana").is_none());
    assert!(linger::warning("", "ana").is_none());
}

#[test]
fn scheduled_and_on_change_jobs_need_linger() {
    let mut job = Job::new("fotos", PathBuf::from("/a"), PathBuf::from("/b"), Mode::Copy);
    assert!(!linger::needed(&job));
    job.on_change = true;
    assert!(linger::needed(&job));
    job.on_change = false;
    job.schedule = Schedule::Daily;
    assert!(linger::needed(&job));
    job.enabled = false;
    assert!(!linger::needed(&job));
}
