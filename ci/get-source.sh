#!/bin/bash
# Gets the exact source version, applies the Flutter changes when asked, and
# puts our name on it. Works on Linux, Mac and Windows (Git Bash).
# Usage: get-source.sh <target folder> [3.44]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
target=$1
variant=${2:-}
. "$here/versions.env"

# Server settings: one NAME=value per line, from the repository secret.
if [ -n "${SONI_SETTINGS:-}" ]; then
  while IFS= read -r line; do
    line=${line%$'\r'}
    case $line in SONI_*=*) export "${line?}" ;; esac
  done <<<"$SONI_SETTINGS"
fi

# Plain line ends everywhere: Windows would change them and the edits would not fit.
git config --global core.autocrlf false
git config --global core.eol lf
git config --global core.longpaths true
git clone -q --depth 1 --branch "$UPSTREAM_TAG" --recurse-submodules --shallow-submodules \
  https://github.com/rustdesk/rustdesk "$target"
[ "$(git -C "$target" rev-parse HEAD)" = "$UPSTREAM_COMMIT" ] || { echo "unexpected source version" >&2; exit 1; }

if [ "$variant" = "3.44" ]; then
  (cd "$target" && bash .github/patches/apply_flutter_3.44_source_patches.sh >/dev/null)
fi
PY=python3
command -v python3 >/dev/null || PY=python
$PY -I "$here/../brand/apply-brand.py" "$target"