#!/usr/bin/env bash
# Fails when the LLM key of .env is in a tracked or staged file (adr-014), naming the files.
# The value never reaches the output or a command's arguments: it stays in this shell and goes to
# git through a pipe. Does nothing without .env or with no LLM_API_KEY in it.
#   bash scripts/check_env_key.sh
# No trace, even if the caller asked for one: it would print the key.
set +xv
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

[ -f .env ] || exit 0

# Every value given to the name, read with shell builtins only. An empty one is left out: an
# empty pattern would match every file.
keys=()
while IFS= read -r line || [ -n "$line" ]; do
  line="${line#$'\xef\xbb\xbf'}"
  line="${line%$'\r'}"
  [[ "$line" =~ ^[[:space:]]*(export[[:space:]]+)?LLM_API_KEY[[:space:]]*=[[:space:]]*(.*)$ ]] || continue
  value="${BASH_REMATCH[2]}"
  if [[ "$value" =~ ^\"([^\"]*)\" ]] || [[ "$value" =~ ^\'([^\']*)\' ]]; then
    value="${BASH_REMATCH[1]}"
  else
    value="${value%%[[:space:]]#*}"
    value="${value%"${value##*[![:space:]]}"}"
  fi
  if [ -n "$value" ]; then keys+=("$value"); fi
done <.env

[ "${#keys[@]}" -gt 0 ] || exit 0

# The files of the index (--cached), then the tracked files as they are now.
found=""
for where in --cached ""; do
  status=0
  names="$(printf '%s\n' "${keys[@]}" |
    git -c core.quotePath=false grep ${where:+"$where"} --files-with-matches --fixed-strings -f -)" || status=$?
  # 1 means that nothing matched; more means that the search itself failed.
  [ "$status" -le 1 ] || { echo "ERROR: the key check could not search the repository." >&2; exit 2; }
  found+="$names"$'\n'
done

files="$(sort -u <<<"$found" | sed '/^$/d')"
[ -n "$files" ] || exit 0

echo "ERROR: the LLM key of .env is in these tracked or staged files:" >&2
while IFS= read -r file; do
  # A file named after the key would print it.
  for value in "${keys[@]}"; do file="${file//"$value"/<the key>}"; done
  printf '  %s\n' "$file" >&2
done <<<"$files"
exit 1
