#!/bin/bash
# Looks for the old names in the finished files. Usage: check-name.sh <file or folder>...
# Prints what it finds and stops with an error when a file name, or a text that is
# not an address of a source repository or a build path, still has an old name.
set -uo pipefail
. "$(cd "$(dirname "$0")" && pwd)/versions.env"
base=$(tr 'A-Z' 'a-z' <<<"$UPSTREAM_NAME"); panel=$(tr 'A-Z' 'a-z' <<<"$PANEL_NAME")
[ -n "$base" ] && [ -n "$panel" ] || { echo "Name check: no names to look for"; exit 2; }
old="$base|$panel"
bad=0; count=0
# The strings tool on a Mac has no -e option, so test it before use.
if command -v strings >/dev/null && strings -a -n 6 -e l "$0" >/dev/null 2>&1; then tool=strings; else tool=grep; fi
texts() { # file, s = plain text, l = wide text
  if [ "$tool" = strings ]; then strings -a -n 6 -e "$2" "$1" 2>/dev/null || true
  elif [ "$2" = s ]; then LC_ALL=C grep -aoiE "[ -~]{0,80}($old)[ -~]{0,80}" "$1" || true
  else LC_ALL=C tr -d '\000' <"$1" | LC_ALL=C grep -aoiE "[ -~]{0,80}($old)[ -~]{0,80}" || true; fi
}
while IFS= read -r -d '' f; do
  count=$((count + 1))
  case $(basename "$f" | tr 'A-Z' 'a-z') in *"$base"*|*"$panel"*) echo "FILE NAME: $f"; bad=1 ;; esac
  for enc in s l; do
    hits=$(texts "$f" $enc | grep -iE "$old" | sort | uniq -c | head -40)
    [ -n "$hits" ] || continue
    echo "== $f ($enc)"; cut -c1-220 <<<"$hits"
    grep -viE "github\.com[/:]$base|$base-org|registry/src|git/checkouts|pub-cache/git" <<<"$hits" >/dev/null && bad=1
  done
done < <(find "$@" -type f -print0)
echo "$count files read with $tool"
[ $count -gt 0 ] || { echo "Name check: nothing to read"; exit 2; }
[ $bad = 0 ] && echo "Name check: clean"
exit $bad