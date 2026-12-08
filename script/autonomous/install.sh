#!/usr/bin/env sh
set -eu

root=$(cd "$(dirname "$0")/../.." && pwd)
unit_dir=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
claude_bin=$(command -v claude)
cargo_bin=$(command -v cargo)

mkdir -p "$unit_dir"

cat > "$unit_dir/rsyncker-agent.service" <<EOF
[Unit]
Description=rsyncker-plus: agente autônomo do roadmap

[Service]
Type=oneshot
WorkingDirectory=$root
Environment=PATH=$(dirname "$claude_bin"):$(dirname "$cargo_bin"):/usr/local/bin:/usr/bin:/bin
ExecStart=$root/script/autonomous/run.sh
TimeoutStartSec=3h
EOF

cat > "$unit_dir/rsyncker-agent.timer" <<EOF
[Unit]
Description=rsyncker-plus: agente autônomo diário

[Timer]
OnCalendar=*-*-* 06:30:00
Persistent=true

[Install]
WantedBy=timers.target
EOF

systemctl --user daemon-reload
systemctl --user enable --now rsyncker-agent.timer
systemctl --user list-timers rsyncker-agent.timer
