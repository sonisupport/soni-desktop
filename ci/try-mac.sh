#!/bin/bash
# Tries the Mac app on a throwaway computer. Never run this on your own computer.
# Usage: try-mac.sh <disk image> <folder for pictures> [minutes to stay, so that a helper can connect]
# The password for the helper comes from SONI_TRY_PASSWORD.
set -uo pipefail
[ -n "${GITHUB_ACTIONS:-}" ] || { echo 'Only for a throwaway cloud computer.'; exit 1; }
here=$(cd "$(dirname "$0")" && pwd); . "$here/versions.env"; old=$(tr 'A-Z' 'a-z' <<<"$UPSTREAM_NAME")
bad=0; dmg=$1; out=$2; stay=${3:-0}; mkdir -p "$out"
point() { if [ "$1" = 0 ]; then echo "ok    $2"; else echo "FAIL  $2"; bad=$((bad + 1)); fi; }
shot() { screencapture -x "$out/$1.png"; }

echo '== open the disk image'
m=$(hdiutil attach "$dmg" -nobrowse | awk -F'\t' '/\/Volumes\//{print $NF}' | tail -1); echo "      disk name: $m"; ls "$m"
open "$m"; sleep 5; shot mac-1-disk-image
cp -R "$m"/*.app /Applications/; ls -d /Applications/*[Ss]oni*
app=$(ls -d /Applications/*[Ss]oni*.app | head -1)
codesign --verify --deep --strict "$app"; point $? 'signature is whole'
xattr -w com.apple.quarantine "0081;$(printf %x "$(date +%s)");Chrome;" "$app"
echo "      macOS check: $(spctl -a -vv "$app" 2>&1 | tr '\n' ' ')"
xattr -dr com.apple.quarantine "$app"
swiftc -O "$here/tap.swift" -o /tmp/tap || echo 'skip  no program for the mouse'

echo '== open the app'
open "$app"; sleep 20; shot mac-2-main-window
name=$(defaults read "$app/Contents/Info" CFBundleExecutable); bundle=$(defaults read "$app/Contents/Info" CFBundleIdentifier); bin="$app/Contents/MacOS/$name"
pgrep -x "$name" >/dev/null; point $? "the app runs ($name)"
osascript -e 'tell application "System Events" to get {name, displayed name} of (every process whose background only is false)' 2>&1 | head -2
"$bin" --get-id | grep -Eq '^[0-9]{6,}$'; point $? 'the computer has an ID'
# Only an answer of the server counts as proof.
proof='Latency of [a-z0-9.-]+:[0-9]+: |request_pk received|keep_alive: [0-9]+ms'
for n in $(seq 1 90); do logs=$(find ~/Library/Logs -ipath '*soni*' -name '*.log' 2>/dev/null); [ -n "$logs" ] && grep -hqE "$proof" $logs && break; sleep 1; done
[ -n "$logs" ] && grep -hE 'rendezvous_mediator|ERROR|WARN' $logs | head -20 | sed 's/^/      log: /'
[ -n "$logs" ] && grep -hqE "$proof" $logs; point $? 'signed on to the Soni ID server'
echo "      other servers in the log: $(grep -hoE "[a-z0-9.-]+\.$old\.com" $logs 2>/dev/null | sort -u | tr '\n' ' ')"

echo '== the first start asks for every permission, one after the other'
# The questions of macOS: which program shows them, their text and their buttons.
questions() { osascript "$here/mac-questions.applescript" "$@" 2>/dev/null; }
seen=''
for n in 1 2 3 4 5 6 7; do
  q=''; for i in 1 2 3 4 5 6 7 8; do q=$(questions); [ -n "$q" ] && break; sleep 1; done
  [ -n "$q" ] || break
  echo "      question $n: $q"; seen="$seen $q"; shot "mac-3-question-$n"
  echo "      pressed: $(questions Deny "Don’t Allow" "Don't Allow" Cancel)"; sleep 3
done
for want in 'screen' 'accessibility|control this computer' 'keystroke|monitor' 'microphone' 'background service'; do grep -qiE "$want" <<<"$seen"; point $? "it asked: $want"; done
shot mac-4-after-questions

# Buttons "Allow" of the list, counted from the corner of the window.
tap() { # x y
  osascript -e "tell application \"System Events\" to set frontmost of process \"$name\" to true"; sleep 1
  local at; at=$(osascript -e "tell application \"System Events\" to get position of window 1 of process \"$name\"" | tr -d ' ')
  /tmp/tap $(( ${at%,*} + $1 )) $(( ${at#*,} + $2 )); sleep 1
}
echo '== Allow opens the right page of the System Settings'
for row in '1 screen' '2 accessibility' '3 input' '4 microphone'; do
  tap 165 $(( 339 + 30 * ${row% *} )); sleep 5; questions Deny "Don’t Allow" "Don't Allow" >/dev/null
  shot "mac-5-allow-${row#* }"; title=$(osascript -e 'tell application "System Events" to get name of window 1 of process "System Settings"' 2>/dev/null); echo "      row $row: the settings show: $title"
  osascript -e 'quit app "System Settings"' 2>/dev/null; sleep 2
done

echo '== with every permission'
if csrutil status | grep -qi disabled; then
  # What a person does in the System Settings. Works only where the protection of macOS is off, like here.
  grant() { local db=$1 s; shift; for s in "$@"; do sudo sqlite3 "$db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier, flags, last_modified) values ('kTCCService$s', '$bundle', 0, 2, 4, 1, 'UNUSED', 0, $(date +%s));"; done; }
  grant '/Library/Application Support/com.apple.TCC/TCC.db' ScreenCapture Accessibility ListenEvent PostEvent
  grant "$HOME/Library/Application Support/com.apple.TCC/TCC.db" Microphone
  sudo killall tccd; sudo security authorizationdb write system.privilege.admin allow 2>&1 | tail -1
  osascript -e "quit app \"$app\""; sleep 3; open "$app"; sleep 8; shot mac-6-four-on
  tap 165 489; for n in $(seq 1 20); do ls /Library/LaunchDaemons/*[Ss]oni* >/dev/null 2>&1 && break; sleep 1; done; sleep 6; shot mac-7-all-on
  ls /Library/LaunchDaemons/ /Library/LaunchAgents/ | grep -i soni | sed 's/^/      /'
  ls /Library/LaunchDaemons/*[Ss]oni* >/dev/null 2>&1; point $? 'Allow adds the background service'
  sudo launchctl list | grep -i soni | sed 's/^/      /'; pgrep -fl "$name --server" >/dev/null; point $? 'the part that serves connections runs'
  osascript -e "quit app \"$app\""; sleep 3; open "$app"; sleep 10; shot mac-8-second-start
  [ -z "$(questions)" ]; point $? 'a second start asks nothing'
  if [ "$stay" -gt 0 ] && [ -n "${SONI_TRY_PASSWORD:-}" ]; then
    echo '== a helper connects'
    sudo "$bin" --password "$SONI_TRY_PASSWORD" >/dev/null; echo "      waiting $stay minutes on $(hostname)"
    end=$(( $(date +%s) + stay * 60 )); n=0
    while [ "$(date +%s)" -lt $end ] && [ ! -e /Users/Shared/done.txt ]; do sleep 20; n=$((n + 1)); shot "mac-9-helper-$(printf %02d $n)"; done
    for f in soni-try soni-try-typed; do sed "s/^/      $f: /" /Users/Shared/$f.txt 2>/dev/null; [ -e /Users/Shared/$f.txt ]; point $? "the helper left $f.txt"; done
  fi
  "$bin" --uninstall-service; sleep 4; ! ls /Library/LaunchDaemons/*[Ss]oni* >/dev/null 2>&1; point $? 'the background service can be removed'
else echo 'skip  the protection of macOS is on here'; fi

echo '== old name'
hits=$(find "$app" ~/Library /Library -iname "*$old*" -not -path '*/Caches/Homebrew/*' 2>/dev/null | head); [ -z "$hits" ]; point $? 'no file with the old name'; [ -n "$hits" ] && echo "$hits"
echo '== nothing crashed'
hits=$(find ~/Library/Logs/DiagnosticReports /Library/Logs/DiagnosticReports -iname '*soni*' 2>/dev/null | head); [ -z "$hits" ]; point $? 'macOS saw no crash of the app'; [ -n "$hits" ] && echo "$hits"
osascript -e "quit app \"$app\"" 2>/dev/null; sleep 2; pkill -x "$name"; rm -rf "$app"; hdiutil detach "$m" >/dev/null 2>&1
echo "$bad problems"; [ $bad = 0 ]