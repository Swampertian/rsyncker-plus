#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
integration_branch=${RSYNC_TUI_INTEGRATION_BRANCH:-main}
agent=${RSYNCKER_AGENT_NAME:-auto}

cd "$root"

failed=0
while IFS= read -r branch; do
    slug=${branch#feat/}
    worktree="$root/.worktrees/$agent-$slug"
    if [ ! -d "$worktree" ]; then
        continue
    fi
    if git merge-base --is-ancestor "$integration_branch" "$branch"; then
        printf 'ok        %s\n' "$branch"
        continue
    fi
    if [ -n "$(git -C "$worktree" status --porcelain)" ]; then
        printf 'sujo      %s (alterações não commitadas, pulado)\n' "$branch"
        failed=1
        continue
    fi
    if git -C "$worktree" rebase -q "$integration_branch" >/dev/null 2>&1; then
        printf 'rebase    %s\n' "$branch"
    else
        git -C "$worktree" rebase --abort >/dev/null 2>&1 || true
        printf 'conflito  %s (rebase abortado, resolva à mão)\n' "$branch"
        failed=1
    fi
done < <(git for-each-ref --format='%(refname:short)' 'refs/heads/feat/*')

exit "$failed"
