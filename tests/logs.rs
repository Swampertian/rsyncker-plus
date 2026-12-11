use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::thread;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rsync_tui::job::{Job, Mode};
use rsync_tui::paths::Paths;
use rsync_tui::tui::app::{Action, App, Screen};
use rsync_tui::tui::screens::logs::{self, Logs};

#[test]
fn command_reads_only_this_jobs_units() {
    let args = logs::journal_args("fotos");
    let joined = args.join(" ");
    assert!(joined.starts_with("--user "), "{joined}");
    assert!(joined.contains("-u rsync-tui@fotos.service"), "{joined}");
    assert!(joined.contains("-u rsync-tui-watch@fotos.service"), "{joined}");
    assert!(joined.contains(&format!("-n {}", logs::MAX_LINES)), "{joined}");
    assert!(args.contains(&"--no-pager".to_string()));
    assert!(args.contains(&"--reverse".to_string()));
}

#[test]
fn filter_drops_journal_markers_and_blank_lines() {
    let text = "-- Boot 1a2b --\n2026-12-11T06:30:01-0300 pop-os rsync-tui[42]: concluído\n\n-- No entries --\n";
    assert_eq!(logs::filter(text), vec!["2026-12-11T06:30:01-0300 pop-os rsync-tui[42]: concluído"]);
    assert!(logs::filter("-- No entries --\n").is_empty());
}

fn wait(logs: &mut Logs) {
    let start = Instant::now();
    while logs.is_loading() && start.elapsed() < Duration::from_secs(5) {
        logs.update();
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn screen_loads_lines_from_journalctl() {
    let root = tempfile::tempdir().unwrap();
    let fake = root.path().join("journalctl");
    fs::write(&fake, "#!/bin/sh\necho \"$*\" > \"$(dirname \"$0\")/args\"\necho 'linha nova'\necho 'linha velha'\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let mut view = Logs::start_with(fake, "fotos");
    wait(&mut view);
    assert_eq!(view.lines, vec!["linha nova", "linha velha"]);
    assert!(fs::read_to_string(root.path().join("args")).unwrap().contains("rsync-tui@fotos.service"));
    view.scroll_by(5);
    assert_eq!(view.scroll, 1);
}

#[test]
fn journal_error_is_shown() {
    let root = tempfile::tempdir().unwrap();
    let fake = root.path().join("journalctl");
    fs::write(&fake, "#!/bin/sh\necho 'No journal files were found.' >&2\nexit 1\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let mut view = Logs::start_with(fake, "fotos");
    wait(&mut view);
    assert_eq!(view.error.as_deref(), Some("No journal files were found."));
}

#[test]
fn l_opens_logs_and_esc_returns() {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::under(root.path());
    fs::create_dir_all(root.path().join("src")).unwrap();
    fs::create_dir_all(root.path().join("dst")).unwrap();
    Job::new("fotos", root.path().join("src"), root.path().join("dst"), Mode::Copy).save(&paths.jobs).unwrap();
    let mut app = App::new(paths, "/bin/true".into());
    assert_eq!(Action::from_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE)), Some(Action::Logs));
    app.on_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE));
    assert!(matches!(&app.screen, Screen::Logs(view) if view.name == "fotos"));
    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert!(matches!(app.screen, Screen::Dashboard));
}
