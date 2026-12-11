use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use rsync_tui::job::{Job, Mode};
use rsync_tui::paths::Paths;
use rsync_tui::remote::{self, Endpoint};
use rsync_tui::report::Status;
use rsync_tui::state::{Outcome, RunState};

#[test]
fn unreachable_remote_source_is_skipped_not_failed() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let config = home.join("config");
    let state = home.join("state");
    let paths = Paths { jobs: config.join("rsync-tui/jobs"), state: state.join("rsync-tui"), systemd: config.join("systemd/user") };
    let dst = root.path().join("dst");
    fs::create_dir_all(&dst).unwrap();
    let bin = root.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let fake = bin.join("rsync");
    fs::write(&fake, "#!/bin/sh\necho 'ssh: connect to host nas port 22: No route to host' >&2\nexit 255\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let source = remote::parse("ana@nas:/dados").unwrap();
    Job::from_endpoints("celular", source, Endpoint::Local(dst), Mode::Copy, None).unwrap().save(&paths.jobs).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rsync-tui"))
        .args(["run", "celular", "--json"])
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &config)
        .env("XDG_STATE_HOME", &state)
        .env("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()))
        .output()
        .unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let saved = RunState::load(&paths.state, "celular").unwrap().unwrap();
    assert_eq!(saved.outcome, Outcome::Skipped);
    assert!(saved.message.clone().unwrap().contains("sem rota"));
    let job = Job::load(&paths.jobs, "celular").unwrap();
    assert_eq!(Status::of(&job, Some(&saved), false).label(), "pulado");
}
