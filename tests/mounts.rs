use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use rsync_tui::job::{Job, Mode};
use rsync_tui::mounts;
use rsync_tui::paths::Paths;
use rsync_tui::state::{Outcome, RunState};

#[test]
fn root_and_real_mounts_count_as_mounted() {
    assert!(mounts::is_mounted(Path::new("/")).unwrap());
    assert!(mounts::is_mounted(Path::new("/proc")).unwrap());
    assert_eq!(mounts::mount_point(Path::new("/proc/self")).unwrap(), Path::new("/proc"));
}

#[test]
fn plain_folder_is_not_a_mount_point() {
    let root = tempfile::tempdir().unwrap();
    let disk = root.path().join("disk");
    fs::create_dir(&disk).unwrap();
    assert!(!mounts::is_mounted(&disk).unwrap());
    assert_ne!(mounts::mount_point(&disk).unwrap(), disk);
}

#[test]
fn record_skips_root_and_remote_sides() {
    let root = tempfile::tempdir().unwrap();
    let mut job = Job::new("fotos", root.path().to_path_buf(), root.path().join("b"), Mode::Copy);
    fs::create_dir(root.path().join("b")).unwrap();
    mounts::record(&mut job).unwrap();
    assert!(job.mount_points.iter().all(|point| point != Path::new("/")));
    assert!(job.mount_points.len() <= 1);
}

#[test]
fn run_aborts_when_destination_mount_is_empty() {
    let root = tempfile::tempdir().unwrap();
    let config = root.path().join("config");
    let state = root.path().join("state");
    let paths = Paths { jobs: config.join("rsync-tui/jobs"), state: state.join("rsync-tui"), systemd: config.join("systemd/user") };
    let source = root.path().join("src");
    let disk = root.path().join("disk");
    let destination = disk.join("backup");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&destination).unwrap();
    let bin = root.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let fake = bin.join("rsync");
    fs::write(&fake, "#!/bin/sh\n[ \"$1\" = --version ] && exit 1\ntouch \"$(dirname \"$0\")/copied\"\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let mut job = Job::new("fotos", source, destination, Mode::Mirror);
    job.mount_points = vec![disk.clone()];
    job.save(&paths.jobs).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rsync-tui"))
        .args(["run", "fotos"])
        .env("HOME", root.path())
        .env("XDG_CONFIG_HOME", &config)
        .env("XDG_STATE_HOME", &state)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("ponto de montagem vazio"), "{stderr}");
    assert!(stderr.contains(disk.to_str().unwrap()), "{stderr}");
    assert!(!bin.join("copied").exists());
    assert_eq!(RunState::load(&paths.state, "fotos").unwrap().unwrap().outcome, Outcome::Failed);
}

#[test]
fn edit_with_unmounted_disk_keeps_protection() {
    let root = tempfile::tempdir().unwrap();
    let disk = root.path().join("disk");
    fs::create_dir(&disk).unwrap();
    let job = Job::new("fotos", root.path().join("src"), disk.clone(), Mode::Mirror);
    let error = mounts::ensure_previous_mounted(&job, std::slice::from_ref(&disk)).unwrap_err().to_string();
    assert!(error.contains("não está montado"), "{error}");
    assert!(error.contains(disk.to_str().unwrap()), "{error}");
}

#[test]
fn edit_ignores_points_the_job_no_longer_uses() {
    let root = tempfile::tempdir().unwrap();
    let disk = root.path().join("disk");
    let other = root.path().join("other");
    fs::create_dir(&disk).unwrap();
    fs::create_dir(&other).unwrap();
    let job = Job::new("fotos", root.path().join("src"), other, Mode::Mirror);
    assert!(mounts::ensure_previous_mounted(&job, &[disk]).is_ok());
}
