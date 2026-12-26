#!/bin/bash
# Runs in ubuntu:18.04, so that the package also works on older Linux computers.
# Builds the app and the .deb package. Result: /out. See 1-prepare.sh for the start command.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
LOG=/work/log; mkdir -p $LOG
say() { echo "$(date +%T) $*"; }

say "packages"
apt-get update -y >$LOG/apt2.log 2>&1
apt-get install -y build-essential clang cmake curl gcc git g++ libayatana-appindicator3-dev libasound2-dev \
  libclang-10-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev libgtk-3-dev libpulse-dev libva-dev \
  libxcb-randr0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxdo-dev libxfixes-dev llvm-10-dev nasm ninja-build \
  pkg-config python3 rpm unzip wget xz-utils libssl-dev ca-certificates >>$LOG/apt2.log 2>&1
apt-get remove -y libopus-dev >>$LOG/apt2.log 2>&1 || true
git config --global --add safe.directory '*'

say "rust and flutter"
cd /opt
wget -q -O rust.tar.gz https://static.rust-lang.org/dist/rust-1.75.0-x86_64-unknown-linux-gnu.tar.gz
echo "473978b6f8ff216389f9e89315211c6b683cf95a966196e7914b46e8cf0d74f6  rust.tar.gz" | sha256sum -c -
tar xzf rust.tar.gz && rm rust.tar.gz
(cd rust-1.75.0-x86_64-unknown-linux-gnu && ./install.sh >$LOG/rust.log 2>&1) && rm -rf rust-1.75.0-x86_64-unknown-linux-gnu
wget -q https://storage.googleapis.com/flutter_infra_release/releases/stable/linux/flutter_linux_3.24.5-stable.tar.xz
echo "a7c82f551a9eae018e078f6bb186171e5a77920d35a3d75a61d9a593d0a9e4ae  flutter_linux_3.24.5-stable.tar.xz" | sha256sum -c -
tar xf flutter_linux_3.24.5-stable.tar.xz && rm flutter_linux_3.24.5-stable.tar.xz
(cd /opt/flutter && git apply /work/src/.github/patches/flutter_3.24.4_dropdown_menu_enableFilter.diff) 2>/dev/null || PATCH_LATER=1

say "waiting for the bridge files and libraries"
while [ ! -f /work/READY ]; do
  [ -f /work/FAILED ] && { say "the first part failed"; exit 1; }
  sleep 5
done
[ "${PATCH_LATER:-}" = 1 ] && (cd /opt/flutter && git apply /work/src/.github/patches/flutter_3.24.4_dropdown_menu_enableFilter.diff)

say "app core"
cd /work/src
export VCPKG_ROOT=/opt/artifacts/vcpkg DRMTAP_PREBUILT_DIR=/work/src/third_party/libdrmtap/build-pkg
export CARGO_HOME=/opt/artifacts/cargo-home CARGO_INCREMENTAL=0
sed -i 's/\["cdylib", "staticlib", "rlib"\]/["cdylib"]/g' Cargo.toml
cargo fetch --locked >$LOG/cargo-fetch.log 2>&1
python3 -I /kit/brand/apply-plugins.py --cargo
cargo build --locked --lib --features hwcodec,flutter,unix-file-copy-paste,drm,drm-wake --release >$LOG/cargo.log 2>&1

say "app window"
export PATH=/opt/flutter/bin:$PATH DEB_ARCH=amd64
(cd flutter && flutter pub get --enforce-lockfile) >$LOG/flutter.log 2>&1
python3 -I /kit/brand/apply-plugins.py /work/src
python3 ./build.py --flutter --skip-cargo >>$LOG/flutter.log 2>&1

say "package"
ls -l *.deb
bash /kit/ci/check-name.sh flutter/build/linux/x64/release/bundle
cp *.deb /out/
say "done"