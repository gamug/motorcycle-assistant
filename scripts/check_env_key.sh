#!/usr/bin/env bash
# Fails when the LLM key of .env is in a tracked or staged file (adr-014), naming the files.
# The value never reaches the output or a command's arguments: it stays in this shell and goes to
# git through a pipe. Does nothing without .env or with no LLM_API_KEY in it. It fails, showing
# nothing of the file, when .env cannot be read or a value cannot be taken for certain. With a
# key to search for, it also fails on a file in UTF-16, which it cannot search.
#   bash scripts/check_env_key.sh
# No trace, even if the caller asked for one: it would print the key.
set +xv
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

[ -e .env ] || exit 0

refuse() {
  echo "ERROR: the key check $1" >&2
  exit 2
}

# Windows PowerShell writes UTF-16 with `>`: read line by line, its name would not be found.
# Only the number of NUL bytes leaves the pipe.
nuls="$(tr -dc '\0' <.env | wc -c)" || refuse "cannot read .env."
[ "$nuls" -eq 0 ] || refuse "cannot read .env: it holds NUL bytes. Save it as UTF-8, not UTF-16."

# A value is taken only when it is certain what the program would read (dotenvy): in single
# quotes, as written; in double quotes or without quotes, with nothing that it would change
# (a backslash, a $, a quote, a space). A comment may follow, after a space.
rest='([[:space:]]*|[[:space:]]+#.*)$'
single="^'([^']*)'$rest"
double='^"([^"\$]*)"'"$rest"
bare='^([^"'\''\$[:space:]]*)'"$rest"

# Every value given to the name, read with shell builtins only. An empty one is left out: an
# empty pattern would match every file. A carriage return counts as a space.
keys=()
while IFS= read -r line || [ -n "$line" ]; do
  line="${line#$'\xef\xbb\xbf'}"
  [[ "$line" =~ ^[[:space:]]*(export[[:space:]]+)?LLM_API_KEY[[:space:]]*=[[:space:]]*(.*)$ ]] || continue
  value="${BASH_REMATCH[2]}"
  if [[ "$value" =~ $single ]] || [[ "$value" =~ $double ]] || [[ "$value" =~ $bare ]]; then
    value="${BASH_REMATCH[1]}"
  else
    refuse "cannot take the value of LLM_API_KEY in .env for certain: write it on one line, without quotes or in single quotes, with no backslash, \$, quote or space in it."
  fi
  if [ -n "$value" ]; then keys+=("$value"); fi
done <.env

[ "${#keys[@]}" -gt 0 ] || exit 0

# Both look at the files of the index (--cached), then at the tracked files as they are now.

# Names the files that start with a UTF-16 byte order mark, in either byte order. git gives each
# match as name, line and column, ended by NUL bytes, then the two bytes matched.
utf16_files() {
  printf '\xff\xfe\n\xfe\xff\n' |
    LC_ALL=C git grep "$@" --text --only-matching --line-number --column -z --fixed-strings -f - |
    while IFS= read -r -d '' name && IFS= read -r -d '' number && IFS= read -r -d '' column &&
      IFS= read -r _; do
      if [ "$number:$column" = 1:1 ]; then printf '%s\n' "$name"; fi
    done
}

# Names the files that hold a key.
key_files() {
  printf '%s\n' "${keys[@]}" |
    git -c core.quotePath=false grep "$@" --files-with-matches --fixed-strings -f -
}

# The names a search gives, over the index and the working files.
search() {
  local where names status
  for where in --cached ""; do
    status=0
    names="$("$1" ${where:+"$where"})" || status=$?
    # 1 means that nothing matched; more means that the search itself failed.
    [ "$status" -le 1 ] || refuse "could not search the repository."
    printf '%s\n' "$names"
  done | sort -u | sed '/^$/d'
}

# Prints the names, one to a line.
list() {
  local file value
  while IFS= read -r file; do
    # A file named after the key would print it.
    for value in "${keys[@]}"; do file="${file//"$value"/<the key>}"; done
    printf '  %s\n' "$file" >&2
  done <<<"$1"
}

with_key="$(search key_files)"
in_utf16="$(search utf16_files)"

if [ -n "$with_key" ]; then
  echo "ERROR: the LLM key of .env is in these tracked or staged files:" >&2
  list "$with_key"
fi
if [ -n "$in_utf16" ]; then
  echo "ERROR: these tracked or staged files are in UTF-16, which the key check cannot search; save them as UTF-8:" >&2
  list "$in_utf16"
fi
[ -z "$with_key$in_utf16" ] || exit 1
