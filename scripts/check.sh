#!/usr/bin/env bash
# The project's quality gates, shared by the Git hooks and CI.
#   bash scripts/check.sh        fast local checks (pre-commit, pre-push)
# Work Item tracking runs only with --ci: the commit that closes a Work Item
# has no pull request number yet, so it must be allowed locally.
#   bash scripts/check.sh --ci   every gate, in the order of config.yaml quality.ci_gate_order
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

mode="${1:-fast}"
case "$mode" in fast|--ci) ;; *) echo "usage: bash scripts/check.sh [--ci]" >&2; exit 2 ;; esac

gate() { echo "==> $*"; "$@"; }

# A frontend gate is skipped only while its manifest does not exist (until WI-008).
web() { if [ -f app/package.json ]; then gate "$@"; else echo "SKIPPED (no app/package.json yet): $*"; fi; }

PYTHON=""
for candidate in python python3; do
  if "$candidate" -c 'import sys; sys.exit(sys.version_info < (3, 10))' >/dev/null 2>&1; then PYTHON="$candidate"; break; fi
done
[ -n "$PYTHON" ] || { echo "ERROR: Python 3.10 or later is required. See docs/DEVELOPMENT.md." >&2; exit 1; }
command -v gitleaks >/dev/null || { echo "ERROR: gitleaks is not installed. See docs/DEVELOPMENT.md." >&2; exit 1; }

gate cargo fmt --check
gate cargo clippy --all-targets -- -D warnings
# A gate beyond config.yaml quality.ci_gate_order, which does not change: plain clippy lints only
# the default members, and this one lints every crate of the workspace.
gate cargo clippy --workspace --all-targets -- -D warnings
if [ "$mode" = "--ci" ]; then
  gate cargo test --workspace --locked
  gate cargo audit
else
  gate cargo check --workspace --all-targets
fi
web npm --prefix app run format:check
web npm --prefix app run lint
web npm --prefix app run check
if [ "$mode" = "--ci" ]; then
  web npm --prefix app test
else
  gate gitleaks git --staged --no-banner --verbose --redact
fi
gate gitleaks detect --no-banner --verbose --redact
if [ "$mode" = "--ci" ]; then gate "$PYTHON" scripts/validate_sdd.py tracking; fi
gate "$PYTHON" scripts/validate_sdd.py design
