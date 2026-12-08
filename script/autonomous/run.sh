#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
state_dir=${XDG_STATE_HOME:-$HOME/.local/state}/rsyncker-agent
budget=${RSYNCKER_AGENT_BUDGET_USD:-10}
integration_branch=${RSYNC_TUI_INTEGRATION_BRANCH:-main}
agent=auto
target_dir="$root/target/agent-$agent"

mkdir -p "$state_dir"
exec 9>"$state_dir/lock"
if ! flock -n 9; then
    echo "Outra execução em andamento." >&2
    exit 0
fi

log() {
    printf '%s %s\n' "$(date '+%F %T')" "$*" | tee -a "$state_dir/agent.log"
}

cd "$root"

if [ ! -f ROADMAP.md ]; then
    log "Abortado: ROADMAP.md não encontrado em $root."
    exit 1
fi

if [ "$(git branch --show-current)" != "$integration_branch" ]; then
    log "Abortado: checkout principal não está em $integration_branch."
    exit 1
fi

slug=
item=
while IFS= read -r line; do
    candidate=$(printf '%s\n' "$line" | sed -E 's/^- \[ \] `([a-z0-9-]+)`.*/\1/')
    if git show-ref --verify --quiet "refs/heads/feat/$candidate"; then
        continue
    fi
    slug=$candidate
    item=$line
    break
done < <(grep -E '^- \[ \] `[a-z0-9-]+`' ROADMAP.md)

if [ -z "$slug" ]; then
    log "Nada a fazer: todos os itens estão feitos ou aguardando revisão."
    exit 0
fi

log "Tarefa escolhida: $slug"

if [ -n "${RSYNCKER_AGENT_DRY_RUN:-}" ]; then
    printf '%s\n' "$item"
    exit 0
fi

baseline_bin="$state_dir/baseline/rsync-tui"
mkdir -p "$state_dir/baseline"
if CARGO_TARGET_DIR="$target_dir" cargo build --release --locked >>"$state_dir/agent.log" 2>&1; then
    cp "$target_dir/release/rsync-tui" "$baseline_bin"
else
    log "Aviso: build release da $integration_branch falhou; profiling sem baseline."
    rm -f "$baseline_bin"
fi

script/workflow/worktree.sh create "$agent" "$slug"
worktree="$root/.worktrees/$agent-$slug"

prompt=$(cat "$root/script/autonomous/prompt.md")
prompt=${prompt//'{{SLUG}}'/$slug}
prompt=${prompt//'{{ITEM}}'/$item}
prompt=${prompt//'{{WORKTREE}}'/$worktree}
prompt=${prompt//'{{TARGET_DIR}}'/$target_dir}
prompt=${prompt//'{{BASELINE_BIN}}'/$baseline_bin}

report="$state_dir/$(date +%F)-$slug.md"

set +e
(
    cd "$worktree"
    printf '%s\n' "$prompt" | CARGO_TARGET_DIR="$target_dir" claude -p \
        --permission-mode auto \
        --max-budget-usd "$budget" \
        --disallowedTools \
            "Bash(git push:*)" \
            "Bash(git merge:*)" \
            "Bash(git rebase:*)" \
            "Bash(git reset:*)" \
            "Bash(git checkout:*)" \
            "Bash(git switch:*)" \
            "Bash(git worktree:*)" \
            "Bash(script/workflow/worktree.sh:*)"
) > "$report" 2>&1
status=$?
set -e

commits=$(git rev-list --count "$integration_branch..feat/$slug")
last=$(git log -1 --format=%s "feat/$slug")

{
    printf '\n---\n'
    printf 'Saída do claude: %s\n' "$status"
    printf 'Commits na branch feat/%s: %s\n' "$slug" "$commits"
    printf 'Último commit: %s\n' "$last"
} >> "$report"

if [ "$commits" -gt 0 ] && [ "${last#wip: blocked:}" = "$last" ]; then
    sed -i "s/^- \[ \] \`$slug\`/- [x] \`$slug\`/" ROADMAP.md
    printf 'ROADMAP.md: %s marcado como feito (aguardando sua revisão)\n' "$slug" >> "$report"
fi

ln -sf "$report" "$state_dir/latest.md"
log "Fim de $slug: saída $status, $commits commit(s). Relatório: $report"
