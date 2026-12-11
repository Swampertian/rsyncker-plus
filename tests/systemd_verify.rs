use std::fs;
use std::path::Path;
use std::process::Command;

use rsync_tui::daemon::systemd;
use rsync_tui::job::{Job, Mode, Schedule};
use rsync_tui::paths::Paths;
use rsync_tui::remote;

fn has_systemd_analyze() -> bool {
    Command::new("systemd-analyze").arg("--version").output().is_ok_and(|out| out.status.success())
}

fn jobs(root: &Path) -> Vec<Job> {
    let source = root.join("fotos");
    let destination = root.join("backup");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&destination).unwrap();

    let mut local = Job::new("local", source.clone(), destination.clone(), Mode::Mirror);
    local.schedule = Schedule::Daily;

    let target = remote::parse("ana@nas:/srv/backup").unwrap();
    let mut remote = Job::from_endpoints("remoto", remote::Endpoint::Local(source.clone()), target, Mode::Copy, None).unwrap();
    remote.schedule = Schedule::Hourly;

    let mut watch = Job::new("watch", source, destination, Mode::Copy);
    watch.schedule = Schedule::Weekly;
    watch.on_change = true;

    vec![local, remote, watch]
}

#[test]
fn generated_units_pass_systemd_analyze_verify() {
    if !has_systemd_analyze() {
        eprintln!("aviso: systemd-analyze não encontrado; teste de units pulado");
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::under(root.path());
    let exe = Path::new(env!("CARGO_BIN_EXE_rsync-tui"));
    let mut units = Vec::new();
    for job in jobs(root.path()) {
        systemd::write_units(&paths, &job, exe).unwrap();
        units.push(paths.systemd.join(systemd::service_name(&job.name)));
        units.push(paths.systemd.join(systemd::timer_name(&job.name)));
        if job.on_change {
            units.push(paths.systemd.join(systemd::watch_name(&job.name)));
        }
    }

    let output = Command::new("systemd-analyze")
        .args(["--user", "verify", "--man=no"])
        .args(&units)
        .env("SYSTEMD_UNIT_PATH", format!("{}:", paths.systemd.display()))
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    let ours: Vec<&str> = stderr.lines().filter(|line| line.contains("rsync-tui")).collect();
    assert!(output.status.success(), "{stderr}");
    assert!(ours.is_empty(), "{}", ours.join("\n"));
}

#[test]
fn minimum_systemd_version_covers_persistent_timers() {
    let doc = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/systemd.md")).unwrap();
    assert!(doc.contains(&format!("systemd {}", systemd::MIN_VERSION)));
    let timer = systemd::timer_unit(&jobs(tempfile::tempdir().unwrap().path())[0]).unwrap();
    assert!(timer.contains("Persistent=true"));
}
