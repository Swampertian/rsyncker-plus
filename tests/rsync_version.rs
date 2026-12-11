use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use rsync_tui::job::{Job, Mode};
use rsync_tui::paths::Paths;
use rsync_tui::rsync::{self, Version};
use rsync_tui::state::{Outcome, RunState};

#[test]
fn parses_samba_rsync_versions() {
    assert_eq!(rsync::parse_version("rsync  version 3.2.7  protocol version 31\nCopyright"), Version::Rsync(3, 2, 7));
    assert_eq!(rsync::parse_version("rsync  version v3.2.3  protocol version 31"), Version::Rsync(3, 2, 3));
    assert_eq!(rsync::parse_version("rsync  version 3.0.9  protocol version 30"), Version::Rsync(3, 0, 9));
}

#[test]
fn detects_openrsync() {
    assert_eq!(rsync::parse_version("openrsync: protocol version 29\nrsync version 2.6.9 compatible"), Version::OpenRsync);
}

#[test]
fn unknown_output_is_not_an_error() {
    assert_eq!(rsync::parse_version(""), Version::Unknown);
    assert!(rsync::check_version(Version::Unknown).is_ok());
}

#[test]
fn old_rsync_is_rejected_with_readable_message() {
    let error = rsync::check_version(Version::Rsync(3, 0, 9)).unwrap_err().to_string();
    assert!(error.contains("3.0.9") && error.contains("3.1"), "{error}");
    assert!(rsync::check_version(Version::Rsync(2, 6, 9)).is_err());
    assert!(rsync::check_version(Version::Rsync(3, 1, 0)).is_ok());
}

#[test]
fn openrsync_is_rejected_with_readable_message() {
    let error = rsync::check_version(Version::OpenRsync).unwrap_err().to_string();
    assert!(error.contains("openrsync"), "{error}");
}

#[test]
fn run_with_old_rsync_fails_before_copying() {
    let root = tempfile::tempdir().unwrap();
    let config = root.path().join("config");
    let state = root.path().join("state");
    let paths = Paths { jobs: config.join("rsync-tui/jobs"), state: state.join("rsync-tui"), systemd: config.join("systemd/user") };
    let source = root.path().join("src");
    let destination = root.path().join("dst");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&destination).unwrap();
    let bin = root.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let fake = bin.join("rsync");
    fs::write(
        &fake,
        "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'rsync  version 3.0.9  protocol version 30'; exit 0; fi\ntouch \"$(dirname \"$0\")/copied\"\n",
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    Job::new("fotos", source, destination, Mode::Copy).save(&paths.jobs).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rsync-tui"))
        .args(["run", "fotos"])
        .env("HOME", root.path())
        .env("XDG_CONFIG_HOME", &config)
        .env("XDG_STATE_HOME", &state)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .output()
        .unwrap();

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("3.0.9"));
    assert!(!bin.join("copied").exists());
    let saved = RunState::load(&paths.state, "fotos").unwrap().unwrap();
    assert_eq!(saved.outcome, Outcome::Failed);
}
