#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
state_dir=${XDG_STATE_HOME:-$HOME/.local/state}/rsyncker-agent
budget=${RSYNCKER_AGENT_BUDGET_USD:-2}
model=${RSYNCKER_AGENT_MODEL:-claude-sonnet-5-5}
effort=${RSYNCKER_AGENT_EFFORT:-low}
time_limit_min=${RSYNCKER_AGENT_TIME_LIMIT_MIN:-25}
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

last_subject() {
    git log -1 --format=%s "$integration_branch..feat/$1" 2>/dev/null || true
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

if [ -z "${RSYNCKER_AGENT_DRY_RUN:-}" ]; then
    script/autonomous/rebase.sh >>"$state_dir/agent.log" 2>&1 || log "Aviso: alguma branch não foi rebaseada; veja agent.log."
fi

mapfile -t open_items < <(grep -E '^- \[ \] `[a-z0-9-]+`' ROADMAP.md)

slug=
item=
mode=
for line in "${open_items[@]}"; do
    candidate=$(printf '%s\n' "$line" | sed -E 's/^- \[ \] `([a-z0-9-]+)`.*/\1/')
    if git show-ref --verify --quiet "refs/heads/feat/$candidate"; then
        case "$(last_subject "$candidate")" in
            "wip: progress:"*)
                slug=$candidate
                item=$line
                mode=resume
                break
                ;;
        esac
    fi
done

if [ -z "$slug" ]; then
    for line in "${open_items[@]}"; do
        candidate=$(printf '%s\n' "$line" | sed -E 's/^- \[ \] `([a-z0-9-]+)`.*/\1/')
        if ! git show-ref --verify --quiet "refs/heads/feat/$candidate"; then
            slug=$candidate
            item=$line
            mode=new
            break
        fi
    done
fi

if [ -z "$slug" ]; then
    log "Nada a fazer: todos os itens estão feitos, aguardando revisão ou bloqueados."
    exit 0
fi

log "Tarefa escolhida: $slug ($mode)"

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

worktree="$root/.worktrees/$agent-$slug"
if [ "$mode" = new ]; then
    script/workflow/worktree.sh create "$agent" "$slug"
elif [ ! -d "$worktree" ]; then
    git worktree add "$worktree" "feat/$slug"
fi

if [ "$mode" = resume ]; then
    history=$(git log --reverse --format='### %h %s%n%n%b' "$integration_branch..feat/$slug")
else
    history="Nenhum: tarefa nova."
fi

margin_min=$(( time_limit_min / 5 > 2 ? time_limit_min / 5 : 2 ))
deadline=$(date -d "+$((time_limit_min - margin_min)) minutes" '+%H:%M')

prompt=$(cat "$root/script/autonomous/prompt.md")
prompt=${prompt//'{{SLUG}}'/$slug}
prompt=${prompt//'{{ITEM}}'/$item}
prompt=${prompt//'{{WORKTREE}}'/$worktree}
prompt=${prompt//'{{TARGET_DIR}}'/$target_dir}
prompt=${prompt//'{{BASELINE_BIN}}'/$baseline_bin}
prompt=${prompt//'{{BUDGET}}'/$budget}
prompt=${prompt//'{{DEADLINE}}'/$deadline}
prompt=${prompt//'{{MARGIN}}'/$margin_min}
prompt=${prompt//'{{HISTORY}}'/$history}

report="$state_dir/$(date +%F-%H%M)-$slug.md"

set +e
(
    cd "$worktree"
    printf '%s\n' "$prompt" | CARGO_TARGET_DIR="$target_dir" timeout --signal=INT --kill-after=2m "${time_limit_min}m" claude -p \
        --permission-mode auto \
        --model "$model" \
        --effort "$effort" \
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

if [ -n "$(git -C "$worktree" status --porcelain)" ]; then
    git -C "$worktree" add -A
    git -C "$worktree" commit -q -m "wip: progress: $slug saved by runner" \
        -m "Run stopped by time or budget limit (claude exit $status) with uncommitted changes. Review the diff of this commit and continue from it."
    printf '\nRunner salvou alterações não commitadas como wip: progress.\n' >> "$report"
fi

commits=$(git rev-list --count "$integration_branch..feat/$slug")
last=$(git log -1 --format=%s "feat/$slug")

{
    printf '\n---\n'
    printf 'Modo: %s\n' "$mode"
    printf 'Modelo: %s (effort %s)\n' "$model" "$effort"
    printf 'Saída do claude: %s\n' "$status"
    printf 'Commits na branch feat/%s: %s\n' "$slug" "$commits"
    printf 'Último commit: %s\n' "$last"
} >> "$report"

if [ "$commits" -gt 0 ] && [ "${last#wip:}" = "$last" ]; then
    sed -i "s/^- \[ \] \`$slug\`/- [x] \`$slug\`/" ROADMAP.md
    printf 'ROADMAP.md: %s marcado como feito (aguardando sua revisão)\n' "$slug" >> "$report"
fi

ln -sf "$report" "$state_dir/latest.md"
log "Fim de $slug: saída $status, $commits commit(s), último: $last. Relatório: $report"
