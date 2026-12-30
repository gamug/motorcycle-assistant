#!/usr/bin/env bash
# Tests of scripts/check_env_key.sh, in temporary repositories with invented keys.
# The project's own .env is never read.
#   bash scripts/test_check_env_key.sh
set -euo pipefail
script="$(cd "$(dirname "$0")" && pwd)/check_env_key.sh"
work="$(mktemp -d)"
trap 'cd / && rm -rf "$work"' EXIT
# Git sets these for its hooks: with them the temporary repositories would not be used.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE

key='invented-zebrawood.*[key]'
failures=0

# A new temporary repository, as the current folder.
repo() {
  cd "$work"
  rm -rf repo
  git init -q repo
  cd repo
  git config core.autocrlf false
}

# expect <name> <exit status> [<file that must be named>...]
expect() {
  local name="$1" wanted="$2" status=0 output file problem=""
  shift 2
  output="$(bash "$script" 2>&1)" || status=$?
  [ "$status" = "$wanted" ] || problem="exit status $status, not $wanted"
  for file in "$@"; do
    grep -qxF "  $file" <<<"$output" || problem="$problem; $file not named"
  done
  if grep -qF 'zebrawood' <<<"$output"; then problem="$problem; the key was printed"; fi
  if [ -n "$problem" ]; then
    echo "FAILED: $name: $problem" >&2
    failures=$((failures + 1))
  else
    echo "ok: $name"
  fi
}

holding() { printf 'first line\nbefore %s after\n' "$key" >"$1"; }

repo
holding staged.txt
git add staged.txt
expect "passes without .env" 0

printf 'LLM_API_KEY=\n' >.env
expect "passes with an empty key" 0
printf 'LLM_API_KEY=""\r\n' >.env
expect "passes with an empty quoted key" 0
printf 'OTHER=1\n' >.env
expect "passes without the name" 0

printf 'OTHER=1\nLLM_API_KEY=%s\n' "$key" >.env
expect "names a staged file that holds the key" 1 staged.txt
printf 'LLM_API_KEY="%s"\n' "$key" >.env
expect "finds a double-quoted key" 1 staged.txt
printf "LLM_API_KEY='%s'\n" "$key" >.env
expect "finds a single-quoted key" 1 staged.txt
printf 'LLM_API_KEY=%s\r\n' "$key" >.env
expect "finds a key in a CRLF file" 1 staged.txt
printf 'LLM_API_KEY="%s"\r\n' "$key" >.env
expect "finds a quoted key in a CRLF file" 1 staged.txt
printf '\xef\xbb\xbfLLM_API_KEY=%s # a comment' "$key" >.env
expect "finds a key behind a byte order mark, before a comment, without a last newline" 1 staged.txt
printf 'export LLM_API_KEY = %s  \n' "$key" >.env
expect "finds a key written with export and spaces" 1 staged.txt

printf 'LLM_API_KEY=\r\n' >.env
expect "passes with an empty key in a CRLF file" 0
printf "LLM_API_KEY='%s' # a comment\r\n" "$key" >.env
expect "finds a single-quoted key before a comment in a CRLF file" 1 staged.txt

# Inside single quotes nothing is special.
literal='invented-zebrawood\a$b"c'
printf '%s\n' "$literal" >literal.txt
git add literal.txt
printf "LLM_API_KEY='%s'\n" "$literal" >.env
expect "takes a single-quoted value as it is written" 1 literal.txt
git rm -q -f literal.txt

# A value that cannot be taken for certain is never searched for in part: the check fails.
for unclear in \
  '"invented-zebrawood\"more"' \
  '"invented-zebrawood\\more"' \
  '"invented-zebrawood$MORE"' \
  '"invented-zebrawood"more' \
  '"invented-zebrawood"# a comment' \
  '"invented-zebrawood' \
  "'invented-zebrawood" \
  'invented-zebrawood\more' \
  'invented-zebrawood$MORE' \
  'invented-zebrawood"more"' \
  'invented-zebrawood more'; do
  printf 'LLM_API_KEY=%s\n' "$unclear" >.env
  # Named without the key word, which the helper takes for the key.
  expect "fails on the unclear value ${unclear//zebrawood/...}" 2
done

# Windows PowerShell 5.1 writes UTF-16 with `>`.
{
  printf '\xff\xfe'
  printf 'LLM_API_KEY=%s\r\n' "$key" | iconv -f UTF-8 -t UTF-16LE
} >.env
expect "fails on a .env in UTF-16" 2
rm .env
mkdir .env
expect "fails on a .env that cannot be read" 2
rmdir .env
printf 'LLM_API_KEY=%s\n' "$key" >.env

# Staged content that the working file no longer holds.
echo clean >staged.txt
expect "reads the staged content" 1 staged.txt

# A tracked file changed but not staged, in a folder, seen from that folder.
git add staged.txt
mkdir folder
echo clean >"folder/with space.txt"
git add folder
holding "folder/with space.txt"
cd folder
expect "reads tracked files, from any folder of the repository" 1 "folder/with space.txt"
cd ..
git add folder
echo clean >"folder/with space.txt"
git add folder

holding untracked.txt
expect "leaves untracked files alone" 0
printf 'ZZ\0%s\0' "$key" >binary.bin
git add binary.bin
expect "reads binary files" 1 binary.bin

[ "$failures" = 0 ] || { echo "$failures test(s) failed" >&2; exit 1; }
