#!/bin/bash
# Runs in ubuntu:22.04. Gets the source, puts our name on it, makes the bridge
# files and builds the video libraries. Result: /work/src and /opt/artifacts.
#
# Start this script and 2-build.sh at the same time, with the same folders:
#   v="-v $PWD:/kit:ro -v soni-work:/work -v soni-libs:/opt/artifacts -v $PWD/out:/out"
#   docker run -d --env-file settings.env $v ubuntu:22.04 bash /kit/ci/linux/1-prepare.sh
#   docker run -d $v ubuntu:18.04 bash /kit/ci/linux/2-build.sh
# settings.env holds the four SONI_ settings from the README.
set -euo pipefail
. /kit/ci/versions.env
RUST_VERSION=1.75.0
BRIDGE_FLUTTER_VERSION=3.22.3
VCPKG_COMMIT_ID=9e593bb18ea69cc5095e012465dcd675a822ed0d
export DEBIAN_FRONTEND=noninteractive
LOG=/work/log; mkdir -p $LOG
rm -f /work/READY /work/FAILED
trap 'touch /work/FAILED' ERR
say() { echo "$(date +%T) $*"; }

say "packages"
apt-get update -y >$LOG/apt1.log 2>&1
apt-get install -y ca-certificates clang cmake curl gcc git g++ libclang-dev libgtk-3-dev llvm-dev \
  nasm ninja-build pkg-config wget unzip zip xz-utils tar python3 python3-pip autoconf automake \
  libtool make perl libva-dev meson libdrm-dev libegl1-mesa-dev libgles2-mesa-dev jq >>$LOG/apt1.log 2>&1
git config --global --add safe.directory '*'

say "source"
if [ ! -f /work/BRANDED ]; then
  rm -rf /work/src /work/bridge
  git clone -q --depth 1 --branch "$UPSTREAM_TAG" --recurse-submodules --shallow-submodules \
    "$UPSTREAM_REPO" /work/src 2>$LOG/clone.log
  [ "$(git -C /work/src rev-parse HEAD)" = "$UPSTREAM_COMMIT" ]
  python3 -I /kit/brand/apply-brand.py /work/src | tee $LOG/brand.log
  touch /work/BRANDED
fi

bridge() {
  set -euo pipefail
  [ -f /work/src/src/bridge_generated.rs ] && return 0
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain "$RUST_VERSION" -c rustfmt
  . "$HOME/.cargo/env"
  cd /opt
  curl -sSf https://storage.googleapis.com/flutter_infra_release/releases/releases_linux.json -o rel.json
  sha=$(jq -r --arg v "$BRIDGE_FLUTTER_VERSION" '.releases[]|select(.version==$v and .channel=="stable")|.sha256' rel.json | head -1)
  f=flutter_linux_${BRIDGE_FLUTTER_VERSION}-stable.tar.xz
  curl -sSf -O https://storage.googleapis.com/flutter_infra_release/releases/stable/linux/$f
  echo "$sha  $f" | sha256sum -c -
  tar xf $f && rm $f
  export PATH=/opt/flutter/bin:$PATH
  cargo install -j 4 cargo-expand --version 1.0.95 --locked
  cargo install -j 4 flutter_rust_bridge_codegen --version 1.80.1 --features uuid --locked
  rm -rf /work/bridge && cp -a /work/src /work/bridge && cd /work/bridge
  sed -i 's/extended_text: 14.0.0/extended_text: 13.0.0/g' flutter/pubspec.yaml
  git apply .github/patches/flutter_3.22_bridge_pubspec.lock.diff
  (cd flutter && flutter pub get --enforce-lockfile)
  flutter_rust_bridge_codegen --rust-input ./src/flutter_ffi.rs --dart-output ./flutter/lib/generated_bridge.dart \
    --c-output ./flutter/macos/Runner/bridge_generated.h
  for x in src/bridge_generated.io.rs flutter/lib/generated_bridge.dart flutter/lib/generated_bridge.freezed.dart \
    flutter/macos/Runner/bridge_generated.h src/bridge_generated.rs; do
    cp "$x" "/work/src/$x"
  done
}

libs() {
  set -euo pipefail
  export VCPKG_ROOT=/opt/artifacts/vcpkg VCPKG_BINARY_SOURCES="clear;files,/opt/artifacts/cache,readwrite" VCPKG_MAX_CONCURRENCY=6 VCPKG_DISABLE_METRICS=1
  mkdir -p /opt/artifacts/cache
  if [ ! -x $VCPKG_ROOT/vcpkg ]; then
    rm -rf $VCPKG_ROOT
    git clone -q https://github.com/microsoft/vcpkg $VCPKG_ROOT
    git -C $VCPKG_ROOT checkout -q "$VCPKG_COMMIT_ID"
    $VCPKG_ROOT/bootstrap-vcpkg.sh -disableMetrics
  fi
  cd /work/src
  $VCPKG_ROOT/vcpkg install --triplet x64-linux --x-install-root="$VCPKG_ROOT/installed"
  python3 - <<'PY'
import importlib.util, sys
spec = importlib.util.spec_from_file_location("b", "build.py")
b = importlib.util.module_from_spec(spec)
sys.argv = ["build.py"]
spec.loader.exec_module(b)
print("built", b.build_libdrmtap_so())
PY
}

say "bridge files and libraries"
bridge >$LOG/bridge.log 2>&1 & P1=$!
libs >$LOG/libs.log 2>&1 & P2=$!
R1=0; R2=0
wait $P1 || R1=$?
say "bridge finished with $R1"
wait $P2 || R2=$?
say "libraries finished with $R2"
if [ $R1 != 0 ] || [ $R2 != 0 ]; then touch /work/FAILED; exit 1; fi
touch /work/READY
say "ready"