#!/bin/bash
# Lab 3: the way through the System Settings like a person, with an administrator made for this test.
set -uo pipefail
[ -n "${GITHUB_ACTIONS:-}" ] || { echo 'Only for a throwaway cloud computer.'; exit 1; }
here=$(cd "$(dirname "$0")" && pwd); dmg=$1; out=$2; mkdir -p "$out"
shot() { screencapture -x "$out/lab3-$1.png"; }
now() { date +%H:%M:%S; }
m=$(hdiutil attach "$dmg" -nobrowse | awk -F'\t' '/\/Volumes\//{print $NF}' | tail -1)
cp -R "$m"/*.app /Applications/; hdiutil detach "$m" >/dev/null
app=$(ls -d /Applications/*[Ss]oni*.app | head -1); xattr -dr com.apple.quarantine "$app"
name=$(defaults read "$app/Contents/Info" CFBundleExecutable); bundle=$(defaults read "$app/Contents/Info" CFBundleIdentifier)
swiftc -O "$here/mac-ask.swift" -o /tmp/ask || exit 1
own="$HOME/Library/Preferences/com.soniinteriors.SoniDesktop/SoniDesktop_local.toml"
show() { local d; for d in "/Library/Application Support/com.apple.TCC/TCC.db" "$HOME/Library/Application Support/com.apple.TCC/TCC.db"; do sudo sqlite3 "$d" "select service, auth_value, length(csreq) from access where client = '$bundle';" | tr '\n' ' '; done; echo; }
wait_question() { local i q; for i in $(seq 1 "$1"); do q=$(/tmp/ask read); [ -n "$q" ] && { sleep 1; return 0; }; sleep 1; done; echo "      no question within $1 s"; return 1; }
page() { echo "== $(now) $1"; /tmp/ask list | grep -v 'Window Server\|Dock' | sed 's/^/      /'; /tmp/ask read | sed 's/^/      /'; shot "$1"; }
mine() { local w; w=$(/tmp/ask window 'Soni Desktop') || { echo '      no window of the app'; return; }; screencapture -x -o -l"$w" "$out/lab3-$1-app.png"; echo "      -- the list of the app"; /tmp/ask words "$out/lab3-$1-app.png" | grep -iE 'Permission|Screen|Access|Input|Micro|Back|Connect' | sed 's/^/      /'; }
settings_end() { osascript -e 'quit app "System Settings"' >/dev/null 2>&1; sleep 5; }
restart() { osascript -e "quit app id \"$bundle\"" >/dev/null 2>&1; sleep 3; pkill -f "MacOS/$name\$"; sleep 1; open "$app"; }
forget() { [ -f "$own" ] && { grep -n 'soni-' "$own" | sed 's/^/      /'; sed -i '' '/soni-asked/d' "$own"; }; }
wait_switch() { local i; for i in $(seq 1 45); do /tmp/ask tree com.apple.systempreferences 2>/dev/null | grep -q SoniDesktop_Toggle && return 0; sleep 2; done; echo '      no switch in the System Settings'; return 1; }
flip() { # the switch in the System Settings, with the password of the administrator
  local i; wait_switch || { page "$1-none"; return 1; }
  shot "$1-switch"; /tmp/ask flip SoniDesktop
  for i in $(seq 1 20); do sleep 1; /tmp/ask login com.apple.systempreferences labadmin "$pw" && break; done
  sleep 1; shot "$1-password"; /tmp/ask push com.apple.systempreferences 'Modify Settings'; sleep 4
  page "$1-after"; /tmp/ask tree com.apple.systempreferences | grep -E 'AXSheet|AXButton|SoniDesktop|quit|Quit|Later' | grep -v 'Add\|Remove\|Search\|Back' | head -20; show; mine "$1-after"
}

echo "== $(now) an administrator for this test"
pw="Lab-$RANDOM$RANDOM"; sudo sysadminctl -addUser labadmin -fullName 'Lab Admin' -password "$pw" -admin 2>&1 | grep -v "$pw" | tail -2
dscl . -authonly labadmin "$pw" >/dev/null 2>&1 && echo '      the password works' || echo '      THE PASSWORD DOES NOT WORK'

echo "== $(now) A: every question answered, with Later"
open "$app"; wait_question 150; page a1-question; /tmp/ask press 'Open System Settings'; flip a1
/tmp/ask push com.apple.systempreferences Later; sleep 6; page a1-later; mine a1-later
settings_end; page a1-back; mine a1-back
wait_question 20 || { echo '      the app is started again'; restart; wait_question 60; }
page a2-question; /tmp/ask press 'Open System Settings'; flip a2; settings_end; page a2-back; mine a2-back
wait_question 20 || { echo '      the app is started again'; restart; wait_question 60; }
page a3-question; /tmp/ask press Allow; sleep 5; mine a3-after
wait_question 20; page a4-question; /tmp/ask login SecurityAgent labadmin "$pw"; sleep 1; shot a4-password; /tmp/ask push SecurityAgent OK; sleep 15; page a4-after; mine a4-after
ls /Library/LaunchDaemons/ /Library/LaunchAgents/ | grep -i soni | sed 's/^/      /'; show; pgrep -fl "$name" | sed 's/^/      /'
restart; sleep 12; page a5-restarted; mine a5-restarted

echo "== $(now) B: Quit & Reopen"
forget; tccutil reset ScreenCapture "$bundle"; echo "      reset without sudo: $?"; restart; wait_question 60; page b1-question; mine b1-question
echo "      before: $(pgrep -fl "$name" | tr '\n' ';')"
/tmp/ask press 'Open System Settings'; flip b1; /tmp/ask push com.apple.systempreferences 'Quit & Reopen'; sleep 12; page b1-reopened; mine b1-reopened
echo "      after: $(pgrep -fl "$name" | tr '\n' ';')"
settings_end; page b1-end; mine b1-end

echo "== $(now) C: a newer version with another signature"
osascript -e "quit app id \"$bundle\"" >/dev/null 2>&1; sleep 3; pkill -f "MacOS/$name\$"
codesign -dvvv "$app" 2>&1 | grep -E '^CDHash=|^Signature'; echo lab > "$app/Contents/Resources/lab.txt"
codesign --force --deep --preserve-metadata=entitlements,flags,runtime -s - "$app" 2>&1 | tail -1; codesign -dvvv "$app" 2>&1 | grep -E '^CDHash='
forget; open "$app"; sleep 10; wait_question 60; page c1-question; mine c1-question; show
/tmp/ask press 'Open System Settings'; wait_switch; /tmp/ask tree com.apple.systempreferences | grep SoniDesktop_Toggle; shot c1-settings; settings_end
/tmp/ask press Deny; sleep 2
echo "   $(now) the old entries are taken out"
for s in ScreenCapture Accessibility ListenEvent Microphone; do tccutil reset "$s" "$bundle"; done; show
forget; restart; wait_question 60; page c2-question; mine c2-question; /tmp/ask press 'Open System Settings'; flip c2
/tmp/ask push com.apple.systempreferences 'Quit & Reopen'; sleep 12; settings_end; page c2-end; mine c2-end; /tmp/ask press Deny

echo "== $(now) D: the question about the local network"
mkdir -p /tmp/Net.app/Contents/MacOS; swiftc -O -target "$(uname -m)-apple-macos13.0" "$here/net.swift" -o /tmp/Net.app/Contents/MacOS/Net 2>&1 | grep -i error
cat > /tmp/Net.app/Contents/Info.plist <<'EOF'
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.soniinteriors.net</string><key>CFBundleExecutable</key><string>Net</string><key>CFBundleName</key><string>Net</string><key>CFBundlePackageType</key><string>APPL</string><key>NSLocalNetworkUsageDescription</key><string>Soni Desktop connects directly to computers in the same office. That is faster.</string></dict></plist>
EOF
codesign --force -s - /tmp/Net.app; open --stdout /tmp/net.txt /tmp/Net.app; sleep 9; page d1; sed 's/^/      /' /tmp/net.txt
/tmp/ask press Allow OK; sleep 6; page d2; tail -3 /tmp/net.txt | sed 's/^/      /'
echo "== $(now) end"