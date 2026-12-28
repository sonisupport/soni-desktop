# Tries the Windows installer on a throwaway computer. Never run this on your own computer.
# With -Wait it stays for some minutes, so that a real helper can connect to it. With -Other it
# opens the command line of that computer and types there. The password for both comes from
# SONI_TRY_PASSWORD. -Part refused does only the tests with files that Windows refuses, -Part live
# only those that need the server. It ends early when the server does not know the address here.
param([Parameter(Mandatory)][string]$Installer, [string]$Out = 'pictures', [int]$Wait = 0, [string]$Other = '', [ValidateSet('all', 'refused', 'live')][string]$Part = 'all')
if (-not $env:GITHUB_ACTIONS) { throw 'Only for a throwaway cloud computer.' }
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
. "$PSScriptRoot\windows.ps1"
$bad = 0; $began = Get-Date
function Save-Screen([string]$Name) {
  $b = [Windows.Forms.SystemInformation]::VirtualScreen
  $i = New-Object Drawing.Bitmap $b.Width, $b.Height; $g = [Drawing.Graphics]::FromImage($i)
  $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $i.Size); $i.Save("$Out\$Name.png"); $g.Dispose(); $i.Dispose()
}
# The top of a window every few seconds, all in one picture.
function Save-Strip([string]$Name, $Window, [int]$Count, [int]$Pause = 3) {
  $r = New-Object SoniWindows+Box; [void][SoniWindows]::GetWindowRect($Window.Handle, [ref]$r); $w = $r.Right - $r.Left; $h = 90
  $i = New-Object Drawing.Bitmap ($w + 50), ($h * $Count); $g = [Drawing.Graphics]::FromImage($i); $g.Clear([Drawing.Color]::White); $f = New-Object Drawing.Font 'Segoe UI', 10; $t = Get-Date
  for ($n = 0; $n -lt $Count; $n++) {
    $g.CopyFromScreen($r.Left, $r.Top, 50, $n * $h, (New-Object Drawing.Size $w, $h)); $g.DrawString("$([int]((Get-Date) - $t).TotalSeconds) s", $f, [Drawing.Brushes]::Black, 4, $n * $h + 10); Start-Sleep $Pause
  }
  $i.Save("$Out\$Name.png"); $g.Dispose(); $i.Dispose()
}
# The log of a run is public, so it shows no internet address.
function Hide-Address([string]$Text) { $Text -replace '\b\d{1,3}(\.\d{1,3}){3}\b', '(address)' }
function Test-Point([string]$What, [bool]$Ok) { if ($Ok) { "ok    $What" } else { "FAIL  $What"; $script:bad++ } }
function Show-Windows { Get-Window | Where-Object { $_.Title -notmatch '^(Program Manager|Default IME|MSCTFIME UI)$' } | ForEach-Object { "      window: $($_.Title) ($($_.Program).exe, $($_.Kind))" } }
# The real window of the app. Its message box has the same title, but it is of another kind.
function Wait-App([int]$Seconds = 60) {
  for ($n = 0; $n -lt $Seconds * 2; $n++) { $w = Get-Window '^Soni Desktop( - Install)?$' | Where-Object { $_.Program -eq 'sonidesktop' -and $_.Kind -match '^FLUTTER_RUNNER' } | Select-Object -First 1; if ($w) { return $w }; Start-Sleep -Milliseconds 500 }
}
# Opens the app and looks whether its window comes. Gives the window in $main.
function Test-App([string]$What, [string]$Program, [string]$Picture, [int]$More = 8) {
  Start-Process $Program; $script:main = Wait-App; Start-Sleep $More; Save-Screen $Picture; Show-Windows
  Get-Window '^Soni Desktop$' | Where-Object Kind -eq '#32770' | ForEach-Object { "      it says: $(Get-Words $_)" }
  Test-Point $What ([bool]$script:main)
}
function Stop-App { Get-Process sonidesktop -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 2 }
function Get-Report([string]$Name) { (Start-Process $help -ArgumentList '--report', "$Out\$Name.txt" -PassThru).WaitForExit(90000) | Out-Null; Get-Content "$Out\$Name.txt" }
# The names to look for come from versions.env.
$names = foreach ($line in Get-Content "$PSScriptRoot\versions.env") { if ($line -match '^(UPSTREAM|PANEL)_NAME=(\w+)$') { $Matches[2].ToLower() } }
if (@($names).Count -ne 2) { throw 'versions.env has no names' }
$old = $names -join '|'
# Minimize only: one of these windows is the cloud computer's own runner.
(New-Object -ComObject Shell.Application).MinimizeAll()

$here = "$env:TEMP\Soni-Desktop-Windows-install.exe"; Copy-Item $Installer $here
if ($Part -ne 'live') {
'== double click on the installer'
Test-App 'install window opens' $here 'win-1-install-window'
Get-Process sonidesktop -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
if ($Part -eq 'all') {
  # A browser adds (1) to the name of a second download.
  $again = "$env:TEMP\Soni-Desktop-Windows-install (1).exe"; Copy-Item $Installer $again; Test-App 'a second download opens the window too' $again 'win-1b-second-download'
  $line = (Get-CimInstance Win32_Process -Filter "Name='sonidesktop.exe'" | Where-Object CommandLine -match '--install' | Select-Object -First 1).CommandLine; "      started with: $line"
  Test-Point 'a second download opens it for installing' ([bool]$line)
  Get-Process sonidesktop -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
}

# Starts a program while Windows refuses one of its files. There must be one message of the
# program itself that names the right file, and no box of Windows, such as "sonidesktop.exe - Bad Image".
function Test-Refused([string]$Program, [string]$File, [string]$What, [string]$Picture) {
  Start-Process $Program; $w = $null
  for ($n = 0; $n -lt 50 -and -not $w; $n++) { Start-Sleep -Milliseconds 500; $w = Get-Window '^Soni Desktop$' | Where-Object Kind -eq '#32770' | Select-Object -First 1 }
  Start-Sleep 3; Save-Screen $Picture; Show-Windows
  $raw = @(Get-Window '(Bad Image|System Error|Application Error|Entry Point|has stopped)'); $words = if ($w) { Get-Words $w }; "      it says: $words"
  Test-Point "${What}: one clear message" ($words -match 'Windows error \d+' -and $words -match 'administrator')
  Test-Point "${What}: it names $File" ($words -match [regex]::Escape($File))
  Test-Point "${What}: no error box of Windows" (-not $raw)
  $raw | ForEach-Object { [void](Push-Button $_ 'OK') }
  Get-Process sonidesktop, 'Soni-Desktop-Windows-install' -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq (Get-Process -Id $PID).SessionId } | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 2
}
'== a file of the app is damaged'
$app = "$env:LOCALAPPDATA\sonidesktop"; $plugin = 'texture_rgba_renderer_plugin.dll'
foreach ($file in $plugin, 'libsonidesktop.dll') {
  Copy-Item "$app\$file" "$env:TEMP\part.dll" -Force; [IO.File]::WriteAllBytes("$app\$file", (New-Object byte[] 4096))
  Test-Refused "$app\sonidesktop.exe" $file "damaged $file" "win-1c-damaged-$file"
  Copy-Item "$env:TEMP\part.dll" "$app\$file" -Force
}
}

'== install'
Start-Process $here -ArgumentList '--silent-install'
for ($n = 0; $n -lt 60 -and (Get-Service SoniDesktop -ErrorAction SilentlyContinue).Status -ne 'Running'; $n++) { Start-Sleep 1 }
Start-Sleep 8
$dir = "$env:ProgramFiles\SoniDesktop"; $exe = "$dir\SoniDesktop.exe"; $help = "$dir\SoniDesktopTroubleshooter.exe"
Test-Point 'program is in Program Files' (Test-Path $exe)
$svc = Get-Service SoniDesktop -ErrorAction SilentlyContinue; Test-Point "service runs ($($svc.DisplayName))" ($svc.Status -eq 'Running')
$entry = Get-ItemProperty 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object { $_.PSChildName -match 'soni' }
"      list of installed apps: $($entry.DisplayName) | $($entry.Publisher) | $($entry.DisplayVersion)"
$links = Get-ChildItem "$env:ProgramData\Microsoft\Windows\Start Menu\Programs", "$env:PUBLIC\Desktop", "$env:USERPROFILE\Desktop" -Recurse -Filter *.lnk -ErrorAction SilentlyContinue | Where-Object Name -match "soni|$old"
$links | ForEach-Object { "      shortcut: $($_.FullName)" }
Test-Point 'shortcuts exist' ([bool]$links)
Test-Point 'sonidesktop:// links open the app' ("$((Get-ItemProperty 'Registry::HKEY_CLASSES_ROOT\sonidesktop\shell\open\command' -ErrorAction SilentlyContinue).'(default)')" -match 'SoniDesktop')
Test-Point 'troubleshooter is installed' (Test-Path $help)
Test-Point 'troubleshooter is in the Start menu' ([bool]($links | Where-Object Name -match 'Troubleshooter'))

# A rule of Windows refuses these files and allows everything else. Smart App Control refuses
# the files that it does not know in the same way. Without files everything is allowed again.
function Set-Rule([string[]]$Files) {
  $x = "$env:TEMP\rule.xml"; $all = "$env:windir\schemas\CodeIntegrity\ExamplePolicies\AllowAll.xml"; $place = "$env:windir\System32\CodeIntegrity\SiPolicy.p7b"
  $rules = @(); foreach ($f in $Files) { $rules += New-CIPolicyRule -DriverFilePath $f -Level Hash -Deny }
  if ($rules) { Merge-CIPolicy -PolicyPaths $all -Rules $rules -OutputFilePath $x | Out-Null } else { Copy-Item $all $x -Force }
  # Not only watch; leave scripts alone; no restart needed.
  Set-RuleOption -FilePath $x -Option 3 -Delete; Set-RuleOption -FilePath $x -Option 11; Set-RuleOption -FilePath $x -Option 16
  $t = [IO.File]::ReadAllText($x) -replace ' PolicyType="[^"]*"' -replace '(?s)\s*<(Base)?PolicyID>.*?</(Base)?PolicyID>'
  if ($t -notmatch '<PolicyTypeID>') { $t = $t -replace '</VersionEx>', '</VersionEx><PolicyTypeID>{A244370E-44C9-4C06-B551-F6016E563076}</PolicyTypeID>' }
  [IO.File]::WriteAllText($x, $t)
  ConvertFrom-CIPolicy -XmlFilePath $x -BinaryFilePath "$env:TEMP\rule.p7b" | Out-Null; Copy-Item "$env:TEMP\rule.p7b" $place -Force
  $r = Invoke-CimMethod -Namespace root\Microsoft\Windows\CI -ClassName PS_UpdateAndCompareCIPolicy -MethodName Update -Arguments @{ FilePath = $place }
  "      rule set, answer $($r.ReturnValue)"; Start-Sleep 3
}
$code = 0
if ($Part -ne 'live') {
  '== a rule of Windows refuses a file, like Smart App Control does'
  Stop-App; Set-Rule "$dir\$plugin"
  $code = [SoniWindows]::Open("$dir\$plugin"); "      Windows opens the file with error $code"
}
if ($code -ne 0) {
  Test-Refused $exe $plugin 'refused file, installed app' 'win-1d-refused-app'
  Test-Refused $here $plugin 'refused file, installer' 'win-1e-refused-installer'
  $p = Start-Process $here -ArgumentList '--silent-install' -PassThru; [void]$p.WaitForExit(60000)
  Test-Point "a silent installation stops with an error ($($p.ExitCode)) and changes nothing" ($p.HasExited -and $p.ExitCode -ne 0 -and (Get-Service SoniDesktop).Status -eq 'Running')
  $text = Get-Report 'report-refused'; $text | Where-Object { $_ -match 'PROBLEM|CHECK ' } | ForEach-Object { "      report: $($_.Trim())" }
  Test-Point 'the troubleshooter names the file and the reason' (($text -join "`n") -match "App files.*$([regex]::Escape($plugin))" -and ($text -join "`n") -match 'Blocked by Windows.*refused')
  Set-Rule @(); Test-Point 'without the rule Windows opens the file again' ([SoniWindows]::Open("$dir\$plugin") -eq 0)
} elseif ($Part -ne 'live') { 'skip  the rule does not work on this computer' }

'== open'
function Get-Log { (Get-ChildItem "$env:APPDATA\SoniDesktop\log", "$env:WINDIR\ServiceProfiles\LocalService\AppData\Roaming\SoniDesktop\log", "$env:WINDIR\System32\config\systemprofile\AppData\Roaming\SoniDesktop\log" -Recurse -Filter *.log -ErrorAction SilentlyContinue | ForEach-Object { Get-Content $_.FullName -Raw }) -join "`n" }
Test-App 'main window opens' $exe 'win-2-main-window' 12
if ($Part -ne 'refused') {
  # The server may refuse the address of a cloud computer. Then sign-on cannot be tried here.
  $m = [regex]::Match((Get-Log), 'start (?:udp|tcp): ([\w.-]+):(\d+)'); $open = $false
  if ($m.Success) { $c = New-Object Net.Sockets.TcpClient; $open = try { $c.ConnectAsync($m.Groups[1].Value, [int]$m.Groups[2].Value).Wait(8000) } catch { $false }; $c.Dispose() }
  "      this computer can reach the ID server: $open"
  if ($Part -eq 'live' -and -not $open) { 'STOP  The address of this cloud computer is not on the list of the server. Start this test again.'; exit 1 }
  # Only an answer of the server counts as proof.
  $proof = 'Latency of [\w.-]+:\d+: |request_pk received|keep_alive: \d+ms'
  for ($n = 0; $open -and $n -lt 60 -and (Get-Log) -notmatch $proof; $n++) { Start-Sleep 1 }
  if ($open) {
    Start-Sleep 5; Save-Screen 'win-3-main-window-later'
    '== the live light while the network of the app is cut and comes back'
    Set-NetFirewallProfile -All -Enabled True; New-NetFirewallRule -DisplayName 'try cut' -Direction Outbound -Program $exe -Action Block | Out-Null; Save-Strip 'win-3b-light-cut' $main 12
    Remove-NetFirewallRule -DisplayName 'try cut'; Save-Strip 'win-3c-light-back' $main 12
  }

  if ($Part -eq 'all') {
  '== troubleshooter'
  $text = Get-Report 'report'; $text | ForEach-Object { "      $_" }
  Test-Point 'it sees the app and the service' (@($text -match 'OK +(App files|Background service|Windows Firewall)').Count -eq 3)
  Stop-App
  # Break three things and let it repair them.
  Stop-Service SoniDesktop -Force -ErrorAction SilentlyContinue; Set-Service SoniDesktop -StartupType Disabled
  netsh advfirewall firewall delete rule name=all program="$exe" | Out-Null
  Remove-ItemProperty 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Policies\System' SoftwareSASGeneration -ErrorAction SilentlyContinue
  Test-App 'main window opens without the service' $exe 'win-3d-service-stopped' 18; Stop-App
  Get-Report 'report-broken' | Where-Object { $_ -match 'PROBLEM|CHECK ' } | ForEach-Object { "      broken: $($_.Trim())" }
  Start-Process $help; $w = Wait-Window '^Soni Desktop Troubleshooter$'
  # The buttons are grey while it checks and while it repairs.
  $ready = Wait-Button $w 'Check again' 120; Save-Screen 'win-4-troubleshooter-problems'
  Test-Point 'Fix problems can be pressed' ([bool]$ready -and (Push-Button $w 'Fix problems'))
  for ($n = 0; $n -lt 60 -and (Get-Service SoniDesktop).Status -ne 'Running'; $n++) { Start-Sleep 1 }
  Test-Point 'it ends the repair and checks again' ([bool](Wait-Button $w 'Check again' 120)); Save-Screen 'win-5-troubleshooter-after'
  Get-Process SoniDesktopTroubleshooter -ErrorAction SilentlyContinue | Stop-Process -Force
  $text = Get-Report 'report-after'; $text | ForEach-Object { "      after: $_" }
  Test-Point 'it repaired the service, the firewall and Ctrl + Alt + Del' ((Get-Service SoniDesktop).Status -eq 'Running' -and (Get-Service SoniDesktop).StartType -eq 'Automatic' -and @($text -match 'OK +(Background service|Windows Firewall|Ctrl \+ Alt \+ Del)').Count -eq 3)
  if ($code -ne 0) { Test-Point 'an old entry about a refused file is only information' (($text -join "`n") -match 'INFO +Blocked by Windows.*opens all files') }
  if ((Get-Service SoniDesktop).Status -ne 'Running') { Set-Service SoniDesktop -StartupType Automatic; Start-Service SoniDesktop }
  Start-Process $exe; Start-Sleep 8
  }

  # These take minutes, so they run beside the rest.
  $search = Start-Job -ArgumentList $dir, $old, $names {
    param($dir, $old, $names)
    Get-ChildItem $dir, "$env:APPDATA\SoniDesktop", "$env:LOCALAPPDATA\sonidesktop", "$env:ProgramData", "$env:TEMP" -Recurse -Force -ErrorAction SilentlyContinue | Where-Object Name -match $old | ForEach-Object { "file: $($_.FullName)" }
    foreach ($r in 'HKLM\Software', 'HKLM\System\CurrentControlSet\Services', 'HKCU\Software') { foreach ($w in $names) { reg query $r /s /f $w 2>$null | Where-Object { $_ -match $old } | ForEach-Object { "registry: $_" } } }
  }

  if ($env:SONI_TRY_PASSWORD -and $Other -and $open) {
    '== the command line of another computer, typing fast'
    Start-Process $exe -ArgumentList '--terminal', $Other, '--password', $env:SONI_TRY_PASSWORD
    $w = Wait-Window "^$Other(@\S+)? - Soni Desktop" 60; Start-Sleep 9; Save-Screen 'win-7-command-line'; Test-Point 'the window opens' ([bool]$w); $tries = 0
    # Sends the text into a file there and reads its fingerprint back through the clipboard.
    function Test-Typing([string]$What, [string]$Text, [scriptblock]$Type) {
      $script:tries++; $Text = "$Text $script:tries"; Push-Point $w; Send-Text "cat > /tmp/try.txt`n" 60; Start-Sleep 1; & $Type "$Text`n"; Start-Sleep 1; Send-Together 0x11 0x44; Start-Sleep 1
      Send-Text "clear; sha256sum < /tmp/try.txt | cut -c1-24; cat -A /tmp/try.txt`n" 60; Start-Sleep 2; Save-Screen "win-8-$($What -replace '\W+', '-')"
      [Windows.Forms.Clipboard]::Clear(); Send-Together 0x11 0x41; Send-Together 0x11 0x43; $got = "$(Get-Clipboard -Raw)"; Push-Point $w
      $sum = -join ([Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes("$Text`n")) | ForEach-Object { $_.ToString('x2') })
      Test-Point "typing arrives exactly: $What" ($got -match $sum.Substring(0, 24))
      if ($got -notmatch $sum.Substring(0, 24)) { "      there: $($got -replace '\s+', ' ')" }
    }
    $long = 'The quick BROWN fox jumps over 13 lazy dogs; bookkeeper aabbcc 112233 (x) {y} [z] #7 %8 & | / ~ ^ * = + - _ @ ! success OFFICE mississippi 0099'
    foreach ($pause in 0, 15, 40) { Test-Typing "$pause ms between the letters" $long { param($t) Send-Text $t $pause } }
    foreach ($pause in 10, 25) { Test-Typing "keys overlap, $pause ms" 'the quick brown fox jumps over 13 lazy dogs and the bookkeeper adds 0099 success mississippi' { param($t) [SoniWindows]::Roll($t, $pause) } }
    # Many short lines: Enter must never overtake a letter.
    Test-Typing 'forty short lines' ((1..40 | ForEach-Object { "ab$_" }) -join "`n") { param($t) Send-Text $t 0 }
    # Copied lines end with two characters on Windows. The other computer must get one Enter for each.
    Test-Typing 'pasted lines' ((1..40 | ForEach-Object { "line $_ of a script" }) -join "`n") { param($t) [Windows.Forms.Clipboard]::SetText(($t -replace "`n", "`r`n")); Send-Together 0x11 0x56; Start-Sleep 1 }
    Stop-App; Start-Process $exe; Start-Sleep 8
  }

  if ($Wait -gt 0 -and $env:SONI_TRY_PASSWORD -and $open) {
    '== a helper connects'
    Test-Point 'the service serves the connection' ((Get-Service SoniDesktop).Status -eq 'Running')
    & $exe --password $env:SONI_TRY_PASSWORD | Out-Null
    # An administrator of this computer, for PowerShell as administrator.
    New-LocalUser sonitest -Password (ConvertTo-SecureString $env:SONI_TRY_PASSWORD -AsPlainText -Force) | Out-Null; Add-LocalGroupMember Administrators sonitest
    # Only the part near the clock runs, like on most computers, and somebody works here meanwhile.
    Stop-App; $stop = "$env:TEMP\watch-stop.txt"
    $watch = Start-Process powershell -WindowStyle Hidden -PassThru -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSScriptRoot\watch-windows.ps1`"", '-Out', "`"$Out`"", '-Stop', "`"$stop`""
    "      waiting $Wait minutes on $env:COMPUTERNAME"
    $end = (Get-Date).AddMinutes($Wait); $n = 0
    while ((Get-Date) -lt $end -and -not (Test-Path "$env:PUBLIC\done.txt")) { Start-Sleep 20; $n++; Save-Screen ("win-6-helper-{0:00}" -f $n) }
    Set-Content $stop 'stop'; [void]$watch.WaitForExit(20000)
    $notes = @(Get-Content "$Out\watch.txt" -ErrorAction SilentlyContinue); $notes | ForEach-Object { "      $_" }
    Test-Point 'somebody worked here meanwhile' ([bool]($notes -match ' begin$') -and [bool]($notes -match ' text: '))
    Test-Point 'no window of the app came up' (-not ($notes -match ' (window|told shown): sonidesktop '))
    Test-Point 'the app never took the keyboard' (-not ($notes -match ' (front|told front): sonidesktop '))
    Test-Point 'every letter typed here arrived' ([bool]($notes -match ' text: complete'))
    foreach ($kind in @('soni-try', 'PowerShell'), @('soni-try-admin', 'PowerShell as administrator'), @('soni-try-typed', 'the keyboard on this screen')) {
      Get-Content "$env:PUBLIC\$($kind[0]).txt" -ErrorAction SilentlyContinue | ForEach-Object { "      $($kind[1]): $_" }
      Test-Point "the helper used $($kind[1])" (Test-Path "$env:PUBLIC\$($kind[0]).txt")
    }
  }
  $id = (& $exe --get-id | Out-String).Trim(); Test-Point 'the computer has an ID' ($id -match '^\d{6,}$')
  $text = Get-Log; $text -split "`n" | Where-Object { $_ -match 'rendezvous_mediator|ERROR|WARN' } | Select-Object -First 40 | ForEach-Object { "      log: $(Hide-Address $_.Trim())" }
  if ($open) { Test-Point 'signed on to the Soni ID server' ($text -match $proof) } else { 'skip  sign-on, this computer cannot reach the server' }
  "      other servers in the log: $(([regex]::Matches($text, "[a-z0-9.-]+\.$($names[0])\.com") | ForEach-Object Value | Sort-Object -Unique) -join ', ')"

  '== old name'
  $found = Receive-Job $search -Wait
  $found | Select-Object -First 20 | ForEach-Object { "      $_" }
  Test-Point 'the search ended well' ($search.State -eq 'Completed')
  Test-Point 'no file with the old name' (-not ($found -match '^file:'))
  Test-Point 'no registry entry with the old name' (-not ($found -match '^registry:'))
  netsh advfirewall firewall show rule name=all | Where-Object { $_ -match "soni|$old" } | Sort-Object -Unique | ForEach-Object { "      firewall: $_" }
}

'== nothing crashed'
# 1000 crash, 1002 no answer, 1026 .NET crash; 26 is every error box of Windows, such as "Bad Image".
function Get-Seen([string]$Log, [int[]]$Id) { Get-WinEvent -FilterHashtable @{ LogName = $Log; Id = $Id; StartTime = $began } -ErrorAction SilentlyContinue | ForEach-Object { "$($_.TimeCreated.ToString('T')) $($_.Message) $($_.Properties.Value -join ' ')" -replace '\s+', ' ' } | Where-Object { $_ -match 'soni' } }
$crash = @(Get-Seen 'Application' 1000, 1002, 1026); $crash | ForEach-Object { "      crash: $($_.Substring(0, [Math]::Min(300, $_.Length)))" }
Test-Point 'Windows saw no crash of the app' (-not $crash)
$boxes = @(Get-Seen 'System' 26); $boxes | ForEach-Object { "      box: $($_.Substring(0, [Math]::Min(300, $_.Length)))" }
Test-Point 'Windows showed no error box for the app' (-not $boxes)

'== remove'
Stop-App
Start-Process $exe -ArgumentList '--uninstall'
for ($n = 0; $n -lt 40 -and ((Test-Path $exe) -or (Get-Service SoniDesktop -ErrorAction SilentlyContinue)); $n++) { Start-Sleep 1 }
Test-Point 'uninstall removes the program and service' (-not (Test-Path $exe) -and -not (Get-Service SoniDesktop -ErrorAction SilentlyContinue))
"$bad problems"; exit [int]($bad -gt 0)
