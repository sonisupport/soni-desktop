#!/bin/bash
# Builds the phone app for the iPhone out of a finished source folder: ci/get-source.sh makes it, and
# the bridge files must be in it already. Only on a Mac with Xcode.
#   iphone.sh <source folder> <out folder>
# Needs what the base program needs: vcpkg at the right commit (VCPKG_ROOT), Rust with the target
# aarch64-apple-ios, and Flutter.
#
# An iPhone opens only apps that a paid Apple developer account has signed. What belongs to the
# account comes from the environment:
#   SONI_APPLE_TEAM      the team's ID, 10 letters and digits
#   SONI_APPLE_KEY       the key file (.p8) of App Store Connect as base64 text
#   SONI_APPLE_KEY_ID    the key's ID
#   SONI_APPLE_ISSUER    the issuer's ID, shown above the list of keys
#   SONI_APPLE_WAY       release-testing = registered iPhones (when nothing is set),
#                        app-store-connect = TestFlight
# Without them the result is not signed. No iPhone takes that one, but it can be signed later: the app
# asks for no special rights from Apple (Runner.entitlements is empty), so nothing gets lost.
set -euo pipefail
src=$(cd "$1" && pwd); mkdir -p "$2"; out=$(cd "$2" && pwd)
t0=$(date +%s); say() { echo "$(( $(date +%s) - t0 )) s: $*"; }
cd "$src"
version=$(sed -n 's/^version = "\([0-9.]*\)"$/\1/p' Cargo.toml | head -1)
IFS=. read -r a b c <<< "$version"; code=$(( a * 10000 + b * 100 + c ))

"$VCPKG_ROOT/vcpkg" install --triplet arm64-ios --x-install-root="$VCPKG_ROOT/installed"
say "libraries are ready"
cargo build --locked --release --features flutter,hwcodec --target aarch64-apple-ios --lib
say "the program is ready"
# The bridge tool writes this file for the Mac. The iPhone's project wants the same one.
[ -f flutter/ios/Runner/bridge_generated.h ] || cp flutter/macos/Runner/bridge_generated.h flutter/ios/Runner/
cd flutter
flutter pub get --enforce-lockfile
flutter build ipa --release --no-codesign --build-name "$version" --build-number "$code"
archive=$PWD/build/ios/archive/Runner.xcarchive
app=$(ls -d "$archive"/Products/Applications/*.app)
say "the app is ready: $(basename "$app")"

work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
if [ -n "${SONI_APPLE_KEY:-}" ]; then
  base64 -d <<< "$SONI_APPLE_KEY" > "$work/key.p8"
  way=${SONI_APPLE_WAY:-release-testing}
  cp ios/exportOptions.plist "$work/how.plist"
  /usr/libexec/PlistBuddy -c "Set :method $way" -c "Add :teamID string $SONI_APPLE_TEAM" "$work/how.plist"
  xcodebuild -exportArchive -archivePath "$archive" -exportPath "$work/signed" -exportOptionsPlist "$work/how.plist" \
    -allowProvisioningUpdates -authenticationKeyPath "$work/key.p8" \
    -authenticationKeyID "$SONI_APPLE_KEY_ID" -authenticationKeyIssuerID "$SONI_APPLE_ISSUER"
  cp "$work"/signed/*.ipa "$out/Soni-Desktop-iPhone.ipa"
  signed="signed for $way"
else
  mkdir "$work/Payload"; cp -R "$app" "$work/Payload/"
  (cd "$work" && zip -qry "$out/Soni-Desktop-iPhone-not-signed.ipa" Payload)
  ditto -c -k --keepParent "$archive" "$out/Soni-Desktop-iPhone-not-signed.xcarchive.zip"
  signed="not signed"
fi
say "ready: version $version ($code), $signed"
