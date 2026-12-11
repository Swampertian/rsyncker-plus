use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Mutex;

use rsync_tui::browser::{self, Browser};
use rsync_tui::remote::{Protocol, Remote, Side};

static LOCK: Mutex<()> = Mutex::new(());

fn browser(dir: &tempfile_dir::Dir) -> Browser {
    Browser::new(remote(Protocol::Ssh)).with_program(dir.path.join("rsync"))
}

fn remote(protocol: Protocol) -> Remote {
    Remote { side: Side::Source, protocol, host: "nas".into(), user: None, port: None, identity: None, password_file: None }
}

fn fake_rsync(script: &str) -> tempfile_dir::Dir {
    let dir = tempfile_dir::Dir::new();
    let bin = dir.path.join("rsync");
    fs::write(&bin, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    dir
}

mod tempfile_dir {
    use std::path::PathBuf;
    pub struct Dir {
        pub path: PathBuf,
    }
    impl Dir {
        pub fn new() -> Dir {
            let path = std::env::temp_dir().join(format!("browser-test-{}-{:?}", std::process::id(), std::thread::current().id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Dir { path }
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

#[test]
fn parses_only_dirs_sorted() {
    let text = "drwxr-xr-x          4,096 2024/01/02 10:00:00 .\n\
                drwxr-xr-x          4,096 2024/01/02 10:00:00 zeta\n\
                -rw-r--r--            120 2024/01/02 10:00:00 file.txt\n\
                drwxr-xr-x          4,096 2024/01/02 10:00:00 Alpha dir\n\
                lrwxrwxrwx              5 2024/01/02 10:00:00 link\n";
    assert_eq!(browser::parse_list(text), vec!["Alpha dir", "zeta"]);
}

#[test]
fn parses_daemon_modules() {
    let text = "fotos           \tFotos da familia\nbackup          \tBackups\n";
    assert_eq!(browser::parse_list(text), vec!["backup", "fotos"]);
}

#[test]
fn navigates_with_cache() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = fake_rsync(
        "echo x >> \"$(dirname \"$0\")/calls\"\n\
         case \"$*\" in\n\
         *nas:sub*) echo 'drwxr-xr-x 4,096 2024/01/02 10:00:00 inner';;\n\
         *) echo 'drwxr-xr-x 4,096 2024/01/02 10:00:00 sub'; echo '-rw-r--r-- 1 2024/01/02 10:00:00 a.txt';;\n\
         esac",
    );
    let mut browser = browser(&dir);
    assert_eq!(browser.entries().unwrap(), vec!["sub"]);
    browser.enter("sub");
    assert_eq!(browser.entries().unwrap(), vec!["inner"]);
    assert_eq!(browser.selection(), "nas:sub");
    browser.back();
    assert_eq!(browser.path, PathBuf::new());
    assert_eq!(browser.entries().unwrap(), vec!["sub"]);
    let calls = fs::read_to_string(dir.path.join("calls")).unwrap();
    assert_eq!(calls.lines().count(), 2);
}

#[test]
fn auth_error_is_explained() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = fake_rsync("echo 'user@nas: Permission denied (publickey).' >&2; exit 255");
    let error = browser(&dir).entries().unwrap_err().to_string();
    assert!(error.contains("acesso negado pelo SSH"), "{error}");
}

fn fake_ssh(dir: &tempfile_dir::Dir, script: &str) -> PathBuf {
    let bin = dir.path.join("ssh");
    fs::write(&bin, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

#[test]
fn ssh_starts_at_absolute_home() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = fake_rsync("case \"$*\" in\n*nas:/home/ana) echo 'drwxr-xr-x 4,096 2024/01/02 10:00:00 Fotos';;\nesac");
    let ssh = fake_ssh(&dir, "echo /home/ana");
    let mut browser = browser(&dir).with_ssh(ssh);
    browser.open().unwrap();
    assert_eq!(browser.path, PathBuf::from("/home/ana"));
    assert_eq!(browser.entries().unwrap(), vec!["Fotos"]);
    browser.enter("Fotos");
    let selection = browser.selection();
    assert_eq!(selection, "nas:/home/ana/Fotos");
    assert!(rsync_tui::remote::parse(&selection).is_ok());
}

#[test]
fn daemon_starts_at_module_list() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = fake_rsync("true");
    let ssh = fake_ssh(&dir, "exit 1");
    let mut browser = Browser::new(remote(Protocol::Daemon)).with_program(dir.path.join("rsync")).with_ssh(ssh);
    browser.open().unwrap();
    assert_eq!(browser.path, PathBuf::new());
}

#[test]
fn home_lookup_error_is_explained() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = fake_rsync("true");
    let ssh = fake_ssh(&dir, "echo 'ana@nas: Permission denied (publickey).' >&2; exit 255");
    let error = browser(&dir).with_ssh(ssh).open().unwrap_err().to_string();
    assert!(error.contains("acesso negado pelo SSH"), "{error}");
}
