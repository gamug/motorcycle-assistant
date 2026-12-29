#!/usr/bin/env bash
# Enforce the commit convention: Conventional Commits (cocogitto) with the
# [FR-nnn][WI-nnn][TASK-nnn] suffix. FR-001 tasks need only their [FR-001] tag.
set -euo pipefail

file="${1:?usage: check_commit_msg.sh <commit message file>}"
subject="$(grep -v '^#' "$file" | grep -m 1 '[^[:space:]]' | tr -d '\r' || true)"
case "$subject" in "Merge "*|"fixup! "*|"squash! "*|"amend! "*|"Revert "*|"Reapply "*) exit 0 ;; esac

command -v cog >/dev/null || { echo "ERROR: cocogitto is not installed: cargo install --locked cocogitto@7.0.0" >&2; exit 1; }
cog verify "$subject" >/dev/null

full='\[FR-[0-9]{3}\]\[WI-[0-9]{3}\]\[TASK-[0-9]{3}\]$'
init='\[FR-001\](\[WI-[0-9]{3}\])?(\[TASK-[0-9]{3}\])?$'
if ! [[ "$subject" =~ $full || "$subject" =~ $init ]]; then
  echo "ERROR: the subject must end with [FR-nnn][WI-nnn][TASK-nnn]: $subject" >&2
  exit 1
fi
