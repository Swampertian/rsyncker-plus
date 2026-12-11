use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

use rsync_tui::daemon::systemd;
use rsync_tui::job::{Job, Mode, Schedule};
use rsync_tui::paths::Paths;
use rsync_tui::state::{Outcome, RunState};

struct Setup {
    root: tempfile::TempDir,
    paths: Paths,
}

fn setup() -> Setup {
    let root = tempfile::tempdir().unwrap();
    let config = root.path().join("config");
    let state = root.path().join("state");
    let paths = Paths { jobs: config.join("rsync-tui/jobs"), state: state.join("rsync-tui"), systemd: config.join("systemd/user") };
    let bin = root.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let fake = bin.join("systemctl");
    fs::write(&fake, "#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/calls\"\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    for name in ["fotos", "docs"] {
        let mut job = Job::new(name, root.path().join("src"), root.path().join("dst"), Mode::Copy);
        job.schedule = Schedule::Daily;
        job.on_change = true;
        job.save(&paths.jobs).unwrap();
        systemd::write_units(&paths, &job, Path::new("/usr/bin/rsync-tui")).unwrap();
        RunState {
            started_at: 1,
            finished_at: 2,
            exit_code: 0,
            outcome: Outcome::Success,
            files_transferred: 0,
            files_deleted: 0,
            bytes_transferred: 0,
            message: None,
        }
        .save(&paths.state, name)
        .unwrap();
    }
    Setup { root, paths }
}

fn uninstall(setup: &Setup, args: &[&str]) -> Output {
    let root = setup.root.path();
    Command::new(env!("CARGO_BIN_EXE_rsync-tui"))
        .arg("uninstall")
        .args(args)
        .env("HOME", root)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("PATH", format!("{}:/usr/bin:/bin", root.join("bin").display()))
        .output()
        .unwrap()
}

fn unit_files(paths: &Paths) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(&paths.systemd).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn needs_explicit_yes() {
    let setup = setup();
    let output = uninstall(&setup, &[]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--yes"));
    assert!(setup.paths.systemd.join(systemd::SERVICE_TEMPLATE).exists());
    assert!(setup.paths.state.exists());
}

#[test]
fn removes_units_and_state_but_keeps_config() {
    let setup = setup();
    let output = uninstall(&setup, &["--yes"]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(unit_files(&setup.paths).is_empty(), "{:?}", unit_files(&setup.paths));
    assert!(!setup.paths.state.exists());
    assert!(Job::load(&setup.paths.jobs, "fotos").is_ok());
    let calls = fs::read_to_string(setup.root.path().join("bin/calls")).unwrap();
    assert!(calls.contains("disable --now rsync-tui@fotos.timer"), "{calls}");
    assert!(calls.contains("disable --now rsync-tui-watch@docs.service"), "{calls}");
}

#[test]
fn config_flag_also_removes_jobs() {
    let setup = setup();
    let output = uninstall(&setup, &["--yes", "--config", "--json"]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["jobs"], serde_json::json!(["docs", "fotos"]));
    assert_eq!(report["config_removed"], true);
    assert!(!setup.paths.jobs.exists());
    assert!(!setup.paths.jobs.parent().unwrap().exists());
    assert!(setup.paths.systemd.exists());
}

#[test]
fn stops_running_copies_and_removes_orphan_timers() {
    let setup = setup();
    fs::write(setup.paths.systemd.join("rsync-tui@velho.timer"), "[Timer]\n").unwrap();
    fs::create_dir_all(setup.paths.systemd.join("rsync-tui-watch@sumido.service.d")).unwrap();
    let output = uninstall(&setup, &["--yes", "--json"]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["jobs"], serde_json::json!(["docs", "fotos", "sumido", "velho"]));
    assert!(unit_files(&setup.paths).is_empty(), "{:?}", unit_files(&setup.paths));
    let calls = fs::read_to_string(setup.root.path().join("bin/calls")).unwrap();
    assert!(calls.contains("stop rsync-tui@fotos.service"), "{calls}");
    assert!(calls.contains("disable --now rsync-tui@velho.timer"), "{calls}");
}
