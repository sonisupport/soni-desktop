#!/bin/bash
# Builds the phone app for Android out of a finished source folder: ci/get-source.sh makes it, and
# the bridge files must be in it already.
#   android.sh <source folder> <out folder> [arm64-v8a|x86_64]     (x86_64 is for the emulator)
# Needs what the base program needs: the NDK (ANDROID_NDK_HOME), vcpkg at the right commit
# (VCPKG_ROOT), Rust with cargo-ndk, Flutter and Java 17.
# The key that signs the app comes from the environment: SONI_ANDROID_KEY (the key file as base64
# text) and SONI_ANDROID_KEY_PASSWORD. Without them a made-up key signs it: only for tests, because
# a phone takes a new version only when it has the same key as the one before.
set -euo pipefail
src=$(realpath "$1"); mkdir -p "$2"; out=$(realpath "$2"); abi=${3:-arm64-v8a}
case $abi in
  arm64-v8a) rust=aarch64-linux-android; page=android-arm64; with=flutter,hwcodec ;;
  x86_64) rust=x86_64-linux-android; page=android-x64; with=flutter ;;
  *) echo "Use: android.sh <source folder> <out folder> [arm64-v8a|x86_64]"; exit 1 ;;
esac
t0=$(date +%s); say() { echo "$(( $(date +%s) - t0 )) s: $*"; }
cd "$src"
version=$(sed -n 's/^version = "\([0-9.]*\)"$/\1/p' Cargo.toml | head -1)
IFS=. read -r a b c <<< "$version"; code=$(( a * 10000 + b * 100 + c ))

(cd flutter && bash build_android_deps.sh "$abi" > "$out/libraries.log" 2>&1) || { tail -20 "$out/libraries.log"; exit 1; }
say "libraries are ready"
(cd flutter && flutter pub get --enforce-lockfile > "$out/pages.log" 2>&1) || { tail -20 "$out/pages.log"; exit 1; }

cargo ndk --platform 24 --target "$rust" build --locked --release --lib --features "$with"
j=flutter/android/app/src/main/jniLibs; rm -rf "$j"; mkdir -p "$j/$abi"
cp "${CARGO_TARGET_DIR:-target}/$rust/release/liblibsonidesktop.so" "$j/$abi/libsonidesktop.so"
cp "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/$rust/libc++_shared.so" "$j/$abi/"
say "the program is ready"

key=$(mktemp -d); trap 'rm -rf "$key" "$src/flutter/android/key.properties"' EXIT
if [ -n "${SONI_ANDROID_KEY:-}" ]; then
  base64 -d <<< "$SONI_ANDROID_KEY" > "$key/key.p12"; word=$SONI_ANDROID_KEY_PASSWORD; signed="with our key"
else
  word=only-for-tests; signed="with a made-up key, only for tests"
  keytool -genkeypair -storetype PKCS12 -keystore "$key/key.p12" -storepass $word -alias soni -keyalg RSA -keysize 2048 -validity 30 -dname "CN=Only for tests" 2>/dev/null
fi
printf 'storeFile=%s\nstorePassword=%s\nkeyAlias=soni\nkeyPassword=%s\n' "$key/key.p12" "$word" "$word" > flutter/android/key.properties
sed -i 's/^org.gradle.jvmargs=-Xmx1024M/org.gradle.jvmargs=-Xmx3g/' flutter/android/gradle.properties
(cd flutter && flutter build apk --release --target-platform "$page" --build-name "$version" --build-number "$code")
cp flutter/build/app/outputs/flutter-apk/app-release.apk "$out/Soni-Desktop-Android.apk"
say "ready: version $version ($code), signed $signed"
