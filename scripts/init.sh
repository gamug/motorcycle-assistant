#!/usr/bin/env bash
# Reproduce the development environment from a clean checkout. Safe to run again.
# Run from Git Bash. Prerequisites are listed in docs/DEVELOPMENT.md.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

problems=()
need() { command -v "$1" >/dev/null || problems+=("$1 not found: $2"); }
need rustup "install from https://rustup.rs"
need cargo "install from https://rustup.rs"
need node "install the version in .nvmrc"
need npm "installed with Node"
# Run it: the Microsoft Store alias resolves as "python" but is not an interpreter.
python -c 'import sys; sys.exit(sys.version_info < (3, 10))' >/dev/null 2>&1 ||
  problems+=("No working Python 3.10 or later: install it (for example from python.org) so that 'python --version' works")
need gitleaks "winget install Gitleaks.Gitleaks"
if command -v gitleaks >/dev/null && ! gitleaks git --help >/dev/null 2>&1; then
  problems+=("gitleaks is too old (no 'git' command): winget upgrade Gitleaks.Gitleaks")
fi

if [ -z "${TESSERACT_PATH:-}" ] && [ -f .env ]; then
  TESSERACT_PATH="$(sed -n 's/^TESSERACT_PATH=//p' .env | tr -d '\r"')"
fi
tesseract="${TESSERACT_PATH:-/c/Program Files/Tesseract-OCR/tesseract.exe}"
if [ ! -x "$tesseract" ]; then
  problems+=("Tesseract not found at $tesseract: see docs/DEVELOPMENT.md, or set TESSERACT_PATH")
elif ! langs="$("$tesseract" --list-langs 2>&1 | tr -d '\r')"; then
  problems+=("Tesseract at $tesseract does not run: $langs")
else
  for lang in spa eng; do
    grep -qx "$lang" <<<"$langs" || problems+=("Tesseract has no '$lang' data: see docs/DEVELOPMENT.md")
  done
fi

if command -v node >/dev/null && [ "$(node --version)" != "v$(tr -d '\r\n' < .nvmrc)" ]; then
  problems+=("Node $(node --version) found, .nvmrc asks for $(tr -d '\r\n' < .nvmrc)")
fi

if command -v rustc >/dev/null; then
  tmp="$(mktemp -d)"
  output="$(printf 'fn main(){}' | rustc - -o "$tmp/linkcheck.exe" 2>&1)" ||
    problems+=("Rust cannot build a program (for a linker error, install Visual Studio Build Tools with 'Desktop development with C++'): $output")
  rm -rf "$tmp"
fi

hooks="$(git config --get core.hooksPath || true)"
if [ -n "$hooks" ] && [ "$hooks" != "scripts/hooks" ]; then
  problems+=("core.hooksPath is already '$hooks'. Run 'git config --local core.hooksPath scripts/hooks' (hooks in '$hooks' then stop running in this repository)")
fi

if [ "${#problems[@]}" -gt 0 ]; then
  echo "Environment not ready. Fix these and run again:" >&2
  printf '  - %s\n' "${problems[@]}" >&2
  exit 1
fi

grep -qF "7.0.0" <<<"$(cog --version 2>/dev/null || true)" || cargo install --locked cocogitto@7.0.0
grep -qF "0.23.0" <<<"$(cargo audit --version 2>/dev/null || true)" || cargo install --locked cargo-audit@0.23.0
bash scripts/fetch_pdfium.sh
[ -f .env ] || { cp .env.example .env; echo "Created .env from .env.example: fill it in."; }
git config core.hooksPath scripts/hooks
if [ -f Cargo.toml ]; then cargo fetch --locked; else echo "SKIPPED (no Cargo.toml yet): cargo fetch"; fi
if [ -f app/package.json ]; then npm --prefix app ci; else echo "SKIPPED (no app/package.json yet): npm ci"; fi
echo "Environment ready."
