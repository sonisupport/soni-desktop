#!/bin/bash
# Tries the Mac app on a throwaway computer. Never run this on your own computer.
# Usage: try-mac.sh <disk image> <folder for pictures>
set -uo pipefail
[ -n "${GITHUB_ACTIONS:-}" ] || { echo 'Only for a throwaway cloud computer.'; exit 1; }
. "$(dirname "$0")/versions.env"; old=$(tr 'A-Z' 'a-z' <<<"$UPSTREAM_NAME")
bad=0; dmg=$1; out=$2; mkdir -p "$out"
point() { if [ "$1" = 0 ]; then echo "ok    $2"; else echo "FAIL  $2"; bad=$((bad + 1)); fi; }
app=/Applications/SoniDesktop.app

echo '== open the disk image'
m=$(hdiutil attach "$dmg" -nobrowse | awk -F'\t' '/\/Volumes\//{print $NF}' | tail -1); echo "      disk name: $m"; ls "$m"
open "$m"; sleep 5; screencapture -x "$out/mac-1-disk-image.png"
cp -R "$m"/*.app /Applications/; ls -d /Applications/*[Ss]oni*
app=$(ls -d /Applications/*[Ss]oni*.app | head -1)
codesign --verify --deep --strict "$app"; point $? 'signature is whole'
xattr -w com.apple.quarantine "0081;$(printf %x "$(date +%s)");Chrome;" "$app"
echo "      macOS check: $(spctl -a -vv "$app" 2>&1 | tr '\n' ' ')"
xattr -dr com.apple.quarantine "$app"

echo '== open the app'
open "$app"; sleep 20; screencapture -x "$out/mac-2-main-window.png"
name=$(defaults read "$app/Contents/Info" CFBundleExecutable)
pgrep -x "$name" >/dev/null; point $? "the app runs ($name)"
lsappinfo list | grep -i soni | head -3
osascript -e 'tell application "System Events" to get {name, displayed name} of (every process whose background only is false)' 2>&1 | head -2
"$app/Contents/MacOS/$name" --get-id | grep -Eq '^[0-9]{6,}$'; point $? 'the computer has an ID'
# Only an answer of the server counts as proof.
for n in $(seq 1 90); do logs=$(find ~/Library/Logs -ipath '*soni*' -name '*.log' 2>/dev/null); [ -n "$logs" ] && grep -hqE 'Latency of [a-z0-9.-]+:[0-9]+: |request_pk received|keep_alive: [0-9]+ms' $logs && break; sleep 1; done
[ -n "$logs" ] && grep -hE 'rendezvous_mediator|ERROR|WARN' $logs | head -20 | sed 's/^/      log: /'
[ -n "$logs" ] && grep -hqE 'Latency of [a-z0-9.-]+:[0-9]+: |request_pk received|keep_alive: [0-9]+ms' $logs; point $? 'signed on to the Soni ID server'
echo "      other servers in the log: $(grep -hoE "[a-z0-9.-]+\.$old\.com" $logs 2>/dev/null | sort -u | tr '\n' ' ')"

echo '== old name'
hits=$(find "$app" ~/Library /Library -iname "*$old*" -not -path '*/Caches/Homebrew/*' 2>/dev/null | head); [ -z "$hits" ]; point $? 'no file with the old name'; [ -n "$hits" ] && echo "$hits"
osascript -e "quit app \"$app\"" 2>/dev/null; sleep 2; pkill -x "$name"; rm -rf "$app"; hdiutil detach "$m" >/dev/null 2>&1
echo "$bad problems"; [ $bad = 0 ]