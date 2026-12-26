#!/bin/bash
# Looks for the old names in the finished files. Usage: check-name.sh <file or folder>...
# Prints what it finds and stops with an error when a file name, or a text that is
# not an address of a source repository or a build path, still has an old name.
set -uo pipefail
bad=0
while IFS= read -r -d '' f; do
  case $(basename "$f" | tr 'A-Z' 'a-z') in *rustdesk*|*cortendesk*) echo "FILE NAME: $f"; bad=1 ;; esac
  for enc in s l; do
    if command -v strings >/dev/null; then text=$(strings -a -n 6 -e $enc "$f" 2>/dev/null || true); else text=$(LC_ALL=C grep -aoiE '[ -~]{0,80}(rustdesk|cortendesk)[ -~]{0,80}' "$f" || true); fi
    hits=$(grep -iE 'rustdesk|cortendesk' <<<"$text" | sort | uniq -c | head -40)
    [ -n "$hits" ] || continue
    echo "== $f ($enc)"; cut -c1-220 <<<"$hits"
    grep -viE 'github\.com[/:]rustdesk|rustdesk-org|registry/src|git/checkouts' <<<"$hits" >/dev/null && bad=1
  done
done < <(find "$@" -type f -print0)
[ $bad = 0 ] && echo "Name check: clean"
exit $bad