#!/usr/bin/env sh
set -eu

images="docker.io/library/debian:11 docker.io/library/ubuntu:22.04 docker.io/library/ubuntu:24.04 registry.fedoraproject.org/fedora:latest"
exe=/usr/local/bin/rsync-tui

if ! command -v podman >/dev/null 2>&1; then
    printf '%s\n' 'Erro: podman não encontrado.' >&2
    exit 2
fi

root=$(git rev-parse --show-toplevel)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

(
    cd "$root"
    UNITS_DIR="$work" UNITS_EXE="$exe" cargo test --locked --test systemd_verify export_units_for_matrix -- --ignored --quiet >/dev/null
)

check='
set -e
install() {
    apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq systemd
}
if command -v apt-get >/dev/null; then
    if ! install >/dev/null 2>&1; then
        sed -i "s|deb.debian.org|archive.debian.org|g" /etc/apt/sources.list /etc/apt/sources.list.d/* 2>/dev/null || true
        install >/dev/null
    fi
else
    dnf install -y -q systemd >/dev/null
fi
printf "#!/bin/sh\n" > "$EXE" && chmod +x "$EXE"
version=$(systemd-analyze --version | head -n 1 | cut -d " " -f 2)
cd "$WORK/units"
units=$(sed "s|^|$WORK/units/|" "$WORK/units.txt")
if SYSTEMD_UNIT_PATH="$WORK/units:" systemd-analyze verify --man=no $units >/tmp/out 2>&1 && ! grep -q rsync-tui /tmp/out; then
    echo "ok $version"
else
    echo "falhou $version"
    cat /tmp/out >&2
fi
'

printf '%-45s %-8s %s\n' DISTRO SYSTEMD RESULTADO
status=0
for image in $images; do
    result=$(podman run --rm -e WORK="$work" -e EXE="$exe" -v "$work:$work:ro" "$image" sh -c "$check" 2>"$work/err") || result="erro -"
    verdict=${result%% *}
    version=${result#* }
    printf '%-45s %-8s %s\n' "${image##*/}" "$version" "$verdict"
    if [ "$verdict" != ok ]; then
        status=1
        sed 's/^/    /' "$work/err" >&2
    fi
done
exit "$status"
