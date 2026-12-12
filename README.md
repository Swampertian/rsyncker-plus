# Rsyncker

Folder sync for Linux desktops: a terminal UI on top of `rsync`, with
schedules and "on change" triggers handled by systemd user units.

What this do?

Rsyncker turns folder pairs into **jobs**. Each job copies or mirrors a
source folder to a destination, which can be local, an SSH host
(`user@host:/path`) or an rsync daemon (`rsync://host/module`). Jobs run
on demand, on a timer (hourly, daily, weekly) or whenever something
changes in the source folder. You manage everything from a TUI or from
the `rsync-tui` command line.

Why i should use it?

- **No daemon of its own.** Schedules and watchers are plain systemd user
  units (`rsync-tui@<job>.timer`, `rsync-tui-watch@<job>.service`); logs
  go to the journal.
- **Safe by default.** Mirror mode, which deletes files at the
  destination, asks for confirmation and can be previewed with a dry run.
  A job refuses to run if its external disk is not mounted, so an empty
  mount point never gets mirrored.
- **Remote friendly.** Finds devices on the network (mDNS and
  `~/.ssh/config`), browses remote folders, checks SSH host keys and
  skips a run when the host is offline instead of failing.
- **Scriptable.** Every command accepts `--json`; destructive actions
  need `--yes`.

## Quick start

Requirements: Linux with systemd 212+, rsync 3.1+, and OpenSSH for
remote jobs.

```sh
rsync-tui doctor
rsync-tui
```

`doctor` checks rsync, systemd, linger, the inotify limit and ssh.
Running `rsync-tui` with no command opens the TUI: `n` new job, `e` edit,
`space` enable/disable, `r` run now, `d` preview, `l` logs, `x` remove,
`q` quit.

The same from the command line:

```sh
rsync-tui add ~/Pictures --to /media/disk/backup --mode mirror --schedule daily --yes
rsync-tui add ~/Documents --to nas:/srv/backup/docs --on-change
rsync-tui list
rsync-tui run Pictures
rsync-tui preview Documents
```

Timers keep running after you log out only with linger enabled:

```sh
loginctl enable-linger "$USER"
```

Jobs live in `~/.config/rsync-tui/jobs/`. To remove every unit and the
run state, use `rsync-tui uninstall --yes` (add `--config` to also
delete the jobs).

## Build

Rust 1.85 or newer (pinned in `rust-toolchain.toml`).

```sh
git clone https://github.com/Swampertian/rsyncker-plus.git
cd rsyncker-plus
cargo install --locked --path .
```

Run the checks (format, clippy and tests):

```sh
script/check.sh
```

## License

APACHE 2.0. See [LICENSE](LICENSE).
