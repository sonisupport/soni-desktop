#!/bin/bash
for f in brand bridge libs cargo flutter; do [ -f /work/log/$f.log ] && { echo "== $f"; tail -n ${1:-3} /work/log/$f.log | cut -c1-220; }; done; date +%T
