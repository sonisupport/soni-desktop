#!/bin/bash
# Try the branding on two clean checkouts: as it is, and after the Flutter 3.44 changes.
set -euo pipefail
cd /tmp
[ -d clean ] || git clone -q --depth 1 --branch "$UPSTREAM_TAG" --recurse-submodules --shallow-submodules https://github.com/rustdesk/rustdesk clean
rm -rf t1 t2; cp -a clean t1; cp -a clean t2
(cd t2 && bash .github/patches/apply_flutter_3.44_source_patches.sh >/dev/null)
python3 -I /brand/apply-brand.py /tmp/t1 | head -1
python3 -I /brand/apply-brand.py /tmp/t2 | head -1
diff -rq t1 t2 --exclude .git || true
cat t1/NOTICE.txt
grep -n "doc/sonidesktop" t1/build.py