# try.ps1 <part>: the search for remote access tools on a real Windows that is thrown away afterwards.
# The tools are dummies, and tools-try.exe plays the console. It changes services, planned tasks and
# Remote Desktop, so never run it on your own computer. Parts:
#   bare     what it finds on a computer full of other programs, and what that costs
#   tools    three tools are turned off, opened again, and allowed again
#   back     the console cannot be reached for a while (about 14 minutes)
#   nothing  the console does not say anything about tools any more (about 12 minutes)
#   windows  the three ways in that Windows brings along
#   hints    other programs that are worth a look
param([Parameter(Mandatory)][ValidateSet('bare', 'tools', 'back', 'nothing', 'windows', 'hints')][string]$Part, [string]$Built = 'built', [string]$Out = 'pictures')
if (-not $env:GITHUB_ACTIONS -and -not (Test-Path C:\throwaway.txt)) { throw 'Only for a throwaway Windows.' }
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
New-Item -ItemType Directory -Force $Out, C:\tries | Out-Null
$Built = (Resolve-Path $Built).Path; $Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
. "$PSScriptRoot\..\windows.ps1"
$T = 'C:\tries'; $Log = "$T\log.txt"; $bad = 0; $Begin = Get-Date
# On a slow computer everything may take longer.
$Slow = 1; if ($env:TRY_SLOW) { $Slow = [int]$env:TRY_SLOW }

# --- what a try needs
function Say([string]$Text) { Write-Host ('{0,5} s  {1}' -f [int]((Get-Date) - $Begin).TotalSeconds, ($Text -replace '\b\d{1,3}(\.\d{1,3}){3}\b', '(address)')) }
function Save-Screen([string]$Name) {
  try {
    $b = [Windows.Forms.SystemInformation]::VirtualScreen
    $i = New-Object Drawing.Bitmap $b.Width, $b.Height; $g = [Drawing.Graphics]::FromImage($i)
    $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $i.Size); $i.Save("$Out\$Part-$Name.png"); $g.Dispose(); $i.Dispose()
  } catch { Say "      no picture: $($_.Exception.Message)" }
}
# What should be, for how many seconds at most, and how it is checked.
function Test-Until([string]$What, [int]$Seconds, [scriptblock]$Is) {
  $end = (Get-Date).AddSeconds($Seconds * $Slow); $why = ''
  while ($true) {
    $ok = $false; try { $ok = [bool](& $Is) } catch { $why = " ($($_.Exception.Message))" }
    if ($ok) { Say "ok    $What"; return }
    if ((Get-Date) -ge $end) { Say "FAIL  $What$why"; $script:bad++; return }
    Start-Sleep -Milliseconds 400
  }
}
# What must not happen, and for how many seconds to look.
function Test-Never([string]$What, [int]$Seconds, [scriptblock]$Is) {
  $end = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $end) {
    if ([bool](& $Is)) { Say "FAIL  $What"; $script:bad++; return }
    Start-Sleep -Milliseconds 400
  }
  Say "ok    $What"
}
# The word of the console. The file is never empty or gone: that would be a word of its own.
function Set-Want([string]$Word) {
  [IO.File]::WriteAllText("$T\want.new", $Word)
  if (-not (Test-Path "$T\want.json")) { Move-Item "$T\want.new" "$T\want.json" }
  else {
    for ($n = 0; Test-Path "$T\want.new"; $n++) {
      try { [IO.File]::Replace("$T\want.new", "$T\want.json", [NullString]::Value) } catch { if ($n -gt 100) { throw }; Start-Sleep -Milliseconds 20 }
    }
  }
  Say "== the console: $Word"
}
# The search runs as Windows itself does, like the service of the app.
function Start-Search([int]$Seconds) {
  $do = New-ScheduledTaskAction -Execute cmd.exe -Argument "/c $T\tools-try.exe $T $($Seconds * $Slow) > $Log 2>&1"
  $how = New-ScheduledTaskSettingsSet -Priority 5 -ExecutionTimeLimit (New-TimeSpan -Hours 5) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
  Register-ScheduledTask SoniTry -Action $do -Settings $how -User SYSTEM -RunLevel Highest -Force | Out-Null
  Start-ScheduledTask SoniTry; $script:Started = Get-Date
}
function Get-Log { Get-Content $Log -Encoding UTF8 -ErrorAction SilentlyContinue }
# The small program may be writing this file right now.
function Get-Told {
  for ($n = 0; $true; $n++) {
    try { $r = Get-Content "$T\report.json" -Raw -Encoding UTF8 | ConvertFrom-Json; if ($r) { return $r } } catch { if ($n -ge 5) { throw } }
    if ($n -ge 5) { return }
    Start-Sleep -Milliseconds 100
  }
}
function Get-Find([string]$Tool) { (Get-Told).finds | Where-Object { $_.tool -eq $Tool } }
function Get-Events([string]$What = '') { Get-Log | Where-Object { $_ -match '^\s*\d+ s event (\{.*\})' } | ForEach-Object { ($_ -replace '^\s*\d+ s event ', '') | ConvertFrom-Json } | Where-Object { -not $What -or $_.what -eq $What } }
function Test-On([string]$Name, [string]$Words = '') { [bool](Get-CimInstance Win32_Process -Filter "Name='$Name'" | Where-Object { -not $Words -or ([string]$_.CommandLine).Contains($Words) }) }
function Get-Start([string]$Name) { $s = Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Services\$Name"; "$($s.Start)$(if ($s.DelayedAutostart) { ' delayed' })" }
# Windows' note about something that starts with it: 2 = on, 3 = off, nothing = no note.
function Get-Note([string]$Root, [string]$List, [string]$Name) {
  $k = Get-Item "$($Root):\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\$List" -ErrorAction SilentlyContinue
  if ($k) { $v = $k.GetValue($Name); if ($v) { $v[0] } }
}
function Show-Report {
  $r = Get-Told
  Say "      report: whole $($r.whole), off $($r.off | ConvertTo-Json -Compress), windows $($r.windows | ConvertTo-Json -Compress)"
  foreach ($f in $r.finds) { Say "      $($f.tool) | $($f.name) | $($f.state) | auto $($f.auto) | $($f.version) | $($f.places -join '; ')" }
}

# --- the computer
$AnyDesk = "${env:ProgramFiles(x86)}\AnyDesk\AnyDesk.exe"; $Tight = "$env:ProgramFiles\TightVNC\tvnserver.exe"
$Viewer = "$env:APPDATA\TeamViewer\TeamViewer.exe"; $Renamed = "$env:USERPROFILE\Downloads\Invoice 2026.exe"
$Harmless = "$env:ProgramFiles\Some Tool\Harmless.exe"; $Acme = "$env:USERPROFILE\Desktop\Acme.exe"; $Own = "$env:ProgramFiles\SoniDesktop\SoniDesktop.exe"
function Put([string]$Dummy, [string]$To) { New-Item -ItemType Directory -Force (Split-Path $To) | Out-Null; Copy-Item "$Built\$Dummy" $To -Force }
function Set-Line([string]$Key, [string]$Name, $Value) { if (-not (Test-Path $Key)) { New-Item $Key -Force | Out-Null }; Set-ItemProperty $Key $Name $Value }
function New-Link([string]$Path, [string]$Target, [string]$Words) {
  New-Item -ItemType Directory -Force (Split-Path $Path) | Out-Null
  $l = (New-Object -ComObject WScript.Shell).CreateShortcut($Path); $l.TargetPath = $Target; $l.Arguments = $Words; $l.Save()
}
function Set-Computer {
  $now = 'SOFTWARE\Microsoft\Windows\CurrentVersion'; $old = 'SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion'
  # AnyDesk, installed: a service that waits a little, two lines and a shortcut for everybody.
  Put AnyDesk.exe $AnyDesk
  New-Service AnyDesk -BinaryPathName "`"$AnyDesk`" --service" -DisplayName 'AnyDesk Service' -StartupType Automatic | Out-Null
  sc.exe config AnyDesk start= delayed-auto | Out-Null
  Set-Line "HKLM:\$now\Run" Helper "`"$AnyDesk`" --tray"; Set-Line "HKLM:\$old\Run" Helper32 "`"$AnyDesk`" --tray"
  New-Link "$([Environment]::GetFolderPath('CommonStartup'))\AnyDesk.lnk" $AnyDesk '--tray'
  $u = "HKLM:\$old\Uninstall\AnyDesk"; Set-Line $u DisplayName AnyDesk; Set-Line $u Publisher 'AnyDesk Software GmbH'; Set-Line $u DisplayVersion 'ad 9.0.4'; Set-Line $u InstallLocation (Split-Path $AnyDesk)
  # TightVNC: a service by hand, and a planned task.
  Put tvnserver.exe $Tight
  New-Service tvnserver -BinaryPathName "`"$Tight`" --service" -DisplayName 'TightVNC Server' -StartupType Manual | Out-Null
  Register-ScheduledTask -TaskPath '\Somebody\' -TaskName Morning -Action (New-ScheduledTaskAction -Execute $Tight -Argument '-run') -Trigger (New-ScheduledTaskTrigger -Daily -At 3am) -Force | Out-Null
  # TeamViewer only for one person, without an installer, and once more under another name.
  Put TeamViewer.exe $Viewer; Put TeamViewer.exe $Renamed
  Set-Line "HKCU:\$now\Run" Meeting "`"$Viewer`" --tray"; New-Link "$([Environment]::GetFolderPath('Startup'))\Meeting.lnk" $Viewer ''
  # Everybody can write names of this length, and that must not stop the search.
  [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("$now\Run", $true).SetValue('a' * 3000, 'x')
  # A service that cannot start, because its program is gone.
  New-Service TeamViewer -BinaryPathName "`"$env:ProgramFiles\TeamViewer\TeamViewer_Service.exe`"" -DisplayName TeamViewer -StartupType Automatic | Out-Null
  # A program on another computer. Nobody may hear there that this search runs, so its file stays closed.
  Put TeamViewer.exe C:\elsewhere\Report.exe; New-SmbShare -Name elsewhere -Path C:\elsewhere -ReadAccess Everyone -ErrorAction SilentlyContinue | Out-Null
  Set-Line "HKCU:\$now\Run" Report '\\localhost\elsewhere\Report.exe'
  # Programs that nobody may touch.
  Put Harmless.exe $Harmless; Put Acme.exe $Acme; Put SoniDesktop.exe $Own
  (Get-Item $Harmless).LastWriteTime = (Get-Date).AddHours(-1)
  New-Service SomeTool -BinaryPathName "`"$Harmless`" --service" -DisplayName 'Some Tool' -StartupType Automatic | Out-Null
  New-Service SoniDesktop -BinaryPathName "`"$Own`" --service" -DisplayName 'Soni Desktop Service' -StartupType Automatic | Out-Null
  Set-Line "HKLM:\$now\Run" Tool $Harmless; Set-Line "HKLM:\$now\Run" SoniDesktop "`"$Own`" --tray"
}
# Somebody who has a folder on this computer and is not signed in. Gives back the number of this person.
function New-Person([string]$Name) {
  net.exe user $Name "$((New-Guid).ToString('N').Substring(0, 9))aA1!" /add | Out-Null
  $sid = (New-Object Security.Principal.NTAccount $Name).Translate([Security.Principal.SecurityIdentifier]).Value
  Add-Type -Namespace Soni -Name Profiles -MemberDefinition '[DllImport("userenv.dll", CharSet = CharSet.Unicode)] public static extern int CreateProfile(string sid, string name, System.Text.StringBuilder path, uint size);'
  $path = New-Object Text.StringBuilder 260; $code = [Soni.Profiles]::CreateProfile($sid, $Name, $path, 260)
  Say "      a second person: $code, $path"
  $sid
}
function Get-Morning { (Get-ScheduledTask -TaskPath '\Somebody\' -TaskName Morning).State }
function Wait-Report([int]$Seconds = 240) { Test-Until 'the report is there' $Seconds { (Get-Told).at }; Show-Report }

# --- the parts
Copy-Item "$Built\tools-try.exe" $T -Force
Remove-Item $Log, "$T\report.json", "$T\want.json" -ErrorAction SilentlyContinue
# Minimize only: one of these windows is the cloud computer's own runner.
(New-Object -ComObject Shell.Application).MinimizeAll()
$w = Get-CimInstance Win32_OperatingSystem; Say "$($w.Caption) $($w.Version), signed in: $env:USERNAME, session $((Get-Process -Id $PID).SessionId)"

if ($Part -eq 'bare') {
  Set-Want '{"scan": 1, "off": [], "away": 0, "hints": true}'; Start-Search 1500
  Wait-Report 300
  $p = Get-Process tools-try; Say "      the first $([int]((Get-Date) - $Started).TotalSeconds) s: $([int]$p.CPU) s of one processor, $([int]($p.WorkingSet64 / 1MB)) MB"
  $before = $p.CPU; Start-Sleep 60; $p.Refresh()
  Say "      after that, in 60 s: $([math]::Round($p.CPU - $before, 2)) s of one processor"
  Test-Until 'it costs less than one percent of one processor' 1 { $p.CPU - $before -lt 0.6 * $Slow }
  Test-Until 'nothing is found that is not there' 1 { -not ((Get-Told).finds | Where-Object { $_.tool -ne 'other' }) }
  Say "      programs $(@(Get-Process).Count), services $(@(Get-Service).Count), planned tasks $(@(Get-ScheduledTask).Count)"
}

if ($Part -eq 'tools') {
  Set-Computer
  Start-Service AnyDesk; foreach ($p in $Viewer, $Renamed, $Harmless, $Acme) { Start-Process $p }; Start-Process $AnyDesk '--tray'
  Set-Want '{"scan": 1, "off": [], "away": 0}'; Start-Search 2400
  Wait-Report
  Test-Until 'AnyDesk runs, and starts by itself' 15 { $f = Get-Find anydesk; $f.state -eq 'running' -and $f.auto -and $f.places -contains $AnyDesk }
  Test-Until 'TeamViewer is found under its own name and under another' 5 { $f = Get-Find teamviewer; $f.state -eq 'running' -and $f.auto -and $f.places -contains $Viewer -and $f.places -contains $Renamed }
  Test-Until 'TightVNC is found, and does not run' 5 { $f = Get-Find tightvnc; $f -and $f.state -ne 'running' -and $f.auto }
  Test-Until 'one only sounds like such a tool' 5 { (Get-Find other | Where-Object { $_.name -match 'Acme' }).state -eq 'running' }
  if (Test-Path \\localhost\elsewhere\Report.exe) { Test-Until 'nothing was opened on another computer' 1 { -not ((Get-Told).finds | Where-Object { "$($_.places)" -like '*\\localhost*' }) } } else { Say '      no other computer here' }
  Test-Until 'nobody hears about the others' 1 { -not ((Get-Told).finds | Where-Object { "$($_.name) $($_.places)" -match 'Some Tool|SoniDesktop' }) }

  Set-Want '{"scan": 1, "off": ["anydesk", "teamviewer", "tightvnc"], "away": 0}'
  Test-Until 'the services do not start any more' 30 { (Get-Start AnyDesk) -match '^4' -and (Get-Start tvnserver) -eq '4' -and (Get-Start TeamViewer) -eq '4' }
  Test-Until 'none of the three runs' 30 { -not (Test-On AnyDesk.exe) -and -not (Test-On TeamViewer.exe) -and -not (Test-On 'Invoice 2026.exe') }
  Test-Until 'the lines that start them are noted as off' 5 { (Get-Note HKLM Run Helper) -eq 3 -and (Get-Note HKLM Run32 Helper32) -eq 3 -and (Get-Note HKCU Run Meeting) -eq 3 }
  Test-Until 'the shortcuts are noted as off' 5 { (Get-Note HKLM StartupFolder AnyDesk.lnk) -eq 3 -and (Get-Note HKCU StartupFolder Meeting.lnk) -eq 3 }
  Test-Until 'the planned task is off' 5 { (Get-Morning) -eq 'Disabled' }
  Test-Until 'the report says that it worked' 30 { $o = (Get-Told).off; $o.anydesk -eq 'done' -and $o.teamviewer -eq 'done' -and $o.tightvnc -eq 'done' }
  Test-Until 'and that none of them starts by itself any more' 5 { $f = @('anydesk', 'teamviewer', 'tightvnc' | ForEach-Object { Get-Find $_ }); $f.Count -eq 3 -and -not ($f | Where-Object auto) }
  Test-Until 'nobody hears about the first time' 1 { -not (Get-Events) }
  Test-Until 'nothing else was touched' 1 { (Get-Start SomeTool) -eq '2' -and (Get-Start SoniDesktop) -eq '2' -and (Test-On Harmless.exe) -and (Test-On Acme.exe) -and -not (Get-Note HKLM Run Tool) -and -not (Get-Note HKLM Run SoniDesktop) }
  Save-Screen 'off'; Show-Report

  $p = Start-Process $AnyDesk '--child' -PassThru; Say "      somebody opens AnyDesk, it runs: $(-not $p.HasExited)"
  Test-Until 'it is closed then' 25 { -not (Test-On AnyDesk.exe) }
  Test-Until 'a message tells the person why' 15 { $script:box = Get-Window '^Soni Desktop$' | Select-Object -First 1; $box }
  if ($box) { Say "      it says: $(Get-Words $box)"; Save-Screen 'message'; Test-Until 'the message can be closed' 5 { Push-Button $box OK } }
  Test-Until 'the console hears who it was' 15 { $e = Get-Events closed; @($e).Count -eq 1 -and $e.tool -eq 'anydesk' -and $e.user -eq $env:USERNAME -and $e.place -eq $AnyDesk }
  Start-Process $Renamed
  Test-Until 'the renamed one is closed, too' 25 { -not (Test-On 'Invoice 2026.exe') }
  Test-Until 'and the console hears about it' 15 { Get-Events closed | Where-Object { $_.tool -eq 'teamviewer' -and $_.place -eq $Renamed } }
  Start-Process $AnyDesk '--uninstall'
  Test-Never 'a tool may take itself off the computer' 25 { -not (Test-On AnyDesk.exe '--uninstall') }
  Get-Process AnyDesk -ErrorAction SilentlyContinue | Stop-Process -Force
  Set-Service AnyDesk -StartupType Automatic; Start-Service AnyDesk; $p = Start-Process $AnyDesk -PassThru
  Test-Until 'somebody switches the service on, and everything is off again' 90 { (Get-Start AnyDesk) -match '^4' -and -not (Test-On AnyDesk.exe) }
  Test-Until 'the console hears that, too' 15 { Get-Events again | Where-Object { $_.tool -eq 'anydesk' } }

  Set-Want '{"scan": 1, "off": [], "away": 0}'
  Test-Until 'the services start as they did before' 40 { (Get-Start AnyDesk) -eq '2 delayed' -and (Get-Start tvnserver) -eq '3' -and (Test-On AnyDesk.exe '--service') }
  Say "      AnyDesk's service: $(Get-Start AnyDesk)"
  Test-Until 'also the one that cannot run right now' 10 { (Get-Start TeamViewer) -eq '2' }
  Test-Until 'the lines and shortcuts are noted as on' 10 { (Get-Note HKLM Run Helper) -eq 2 -and (Get-Note HKLM Run32 Helper32) -eq 2 -and (Get-Note HKCU Run Meeting) -eq 2 -and (Get-Note HKLM StartupFolder AnyDesk.lnk) -eq 2 -and (Get-Note HKCU StartupFolder Meeting.lnk) -eq 2 }
  Test-Until 'the planned task is on again' 15 { (Get-Morning) -eq 'Ready' }
  Test-Until 'the report says so, too' 30 { -not @((Get-Told).off.PSObject.Properties).Count }
  # Three minutes after the start, it is news when somebody opens a tool that may run.
  while (((Get-Date) - $Started).TotalSeconds -lt 200 * $Slow) { Start-Sleep 2 }
  Test-Until 'nobody has opened one of them by hand until now' 1 { -not (Get-Events seen) }
  $p = Start-Process $AnyDesk -PassThru
  Test-Never 'it may run again' 20 { $p.HasExited }
  Test-Until 'the console hears that somebody opened it' 30 { Get-Events seen | Where-Object { $_.tool -eq 'anydesk' -and $_.place -eq $AnyDesk } }

  # An administrator describes a tool so that something else fits, and corrects it.
  Set-Want '{"scan": 1, "off": ["own-1"], "away": 0, "more": [{"id": "own-1", "name": "My tool", "files": ["harmless.exe"]}]}'
  Test-Until 'a wrong description turns off the wrong program' 40 { (Get-Start SomeTool) -eq '4' -and (Get-Note HKLM Run Tool) -eq 3 -and -not (Test-On Harmless.exe) }
  Set-Want '{"scan": 1, "off": ["own-1"], "away": 0, "more": [{"id": "own-1", "name": "My tool", "files": ["harmful.exe"]}]}'
  Test-Until 'the right one gives it back' 40 { (Get-Start SomeTool) -eq '2' -and (Get-Note HKLM Run Tool) -eq 2 -and (Test-On Harmless.exe '--service') }

  # The service is switched on while this app does not run. An own description must not hide that.
  Set-Want '{"scan": 1, "off": ["anydesk", "own-1"], "away": 0, "more": [{"id": "own-1", "name": "My tool", "files": ["harmful.exe"]}]}'
  Test-Until 'AnyDesk is turned off once more' 40 { (Get-Start AnyDesk) -match '^4' -and -not (Test-On AnyDesk.exe) }
  Stop-ScheduledTask SoniTry; Get-Process tools-try -ErrorAction SilentlyContinue | Stop-Process -Force
  Set-Service AnyDesk -StartupType Automatic; Start-Search 900
  Test-Until 'what was switched on while this app did not run is off again' 60 { (Get-Start AnyDesk) -match '^4' }
  Test-Until 'the console hears about it, too' 15 { Get-Events again | Where-Object { $_.tool -eq 'anydesk' } }

  # Whoever takes this app off a computer gets everything back, and no notes stay behind.
  $sid = New-Person somebody; $theirs = "Registry::HKEY_USERS\$sid"; $hive = "$env:SystemDrive\Users\somebody\NTUSER.DAT"
  $note = { $k = Get-Item "$theirs\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" -ErrorAction SilentlyContinue; if ($k) { $v = $k.GetValue('Meeting'); $k.Close(); if ($v) { $v[0] } } }
  reg.exe load "HKU\$sid" $hive | Out-Null; reg.exe add "HKU\$sid\SOFTWARE\Microsoft\Windows\CurrentVersion\Run" /v Meeting /d $Viewer /f | Out-Null
  Set-Want '{"scan": 1, "off": ["anydesk", "teamviewer"], "away": 0}'
  Test-Until 'both are turned off once more' 40 { (Get-Start AnyDesk) -match '^4' -and -not (Test-On AnyDesk.exe) -and (Get-Note HKCU Run Meeting) -eq 3 }
  Test-Until 'for a second person, too' 10 { (& $note) -eq 3 }
  for ($n = 0; $n -lt 20 -and (Test-Path $theirs); $n++) { [gc]::Collect(); [gc]::WaitForPendingFinalizers(); reg.exe unload "HKU\$sid" 2>$null | Out-Null; Start-Sleep -Milliseconds 500 }
  Test-Until 'who is not signed in any more' 1 { -not (Test-Path $theirs) }
  Stop-ScheduledTask SoniTry; Get-Process tools-try -ErrorAction SilentlyContinue | Stop-Process -Force
  & "$T\tools-try.exe" --back | ForEach-Object { Say "      $_" }
  Test-Until 'everything is back when this app leaves the computer' 20 { (Get-Start AnyDesk) -eq '2 delayed' -and (Test-On AnyDesk.exe '--service') -and (Get-Note HKLM Run Helper) -eq 2 -and (Get-Note HKLM StartupFolder AnyDesk.lnk) -eq 2 -and (Get-Note HKCU Run Meeting) -eq 2 }
  Test-Until 'and there are no notes any more' 1 { -not (Test-Path HKLM:\SOFTWARE\SoniToolsTry\Tools) }
  Test-Until "the second person's registry is closed again" 1 { -not (Test-Path $theirs) }
  reg.exe load "HKU\$sid" $hive | Out-Null
  Test-Until 'and nothing is off in it' 1 { (& $note) -eq 2 }
}

if ($Part -eq 'nothing') {
  Set-Computer; Start-Service AnyDesk
  Set-Want '{"scan": 1, "off": ["anydesk"], "away": 0}'; Start-Search 1500
  Test-Until 'AnyDesk is off' 40 { (Get-Start AnyDesk) -match '^4' -and -not (Test-On AnyDesk.exe) }
  Set-Want 'nothing'
  Test-Never 'it is still off after nine minutes' 540 { (Get-Start AnyDesk) -notmatch '^4' -or (Test-On AnyDesk.exe) }
  Test-Until 'after ten minutes everything is back' 120 { (Get-Start AnyDesk) -eq '2 delayed' -and (Test-On AnyDesk.exe '--service') -and (Get-Note HKLM Run Helper) -eq 2 -and (Get-Note HKLM StartupFolder AnyDesk.lnk) -eq 2 }
  Start-Process $AnyDesk
  Test-Never 'and nobody closes it' 25 { -not (Test-On AnyDesk.exe) }
}

if ($Part -eq 'back') {
  Set-Computer; Start-Service AnyDesk
  Set-Want '{"scan": 1, "off": ["anydesk", "teamviewer"], "away": 1}'; Start-Search 1500
  Test-Until 'AnyDesk is off' 40 { (Get-Start AnyDesk) -match '^4' -and -not (Test-On AnyDesk.exe) }
  Set-Want 'silent'; Start-Sleep 75
  Start-Process $AnyDesk; Start-Process $Renamed
  Test-Until "AnyDesk's service runs again, so that somebody can come in" 40 { (Get-Start AnyDesk) -match '^3' -and (Test-On AnyDesk.exe '--service') }
  Test-Never 'nothing is closed while the console is away' 30 { -not (Test-On AnyDesk.exe) -or -not (Test-On 'Invoice 2026.exe') }
  Set-Want '{"scan": 1, "off": ["anydesk", "teamviewer"], "away": 1}'; $talks = Get-Date
  Test-Until 'the console hears about both' 30 { $e = Get-Events let; ($e | Where-Object tool -eq anydesk) -and ($e | Where-Object tool -eq teamviewer) }
  Test-Never 'nothing is closed right away' (540 - ((Get-Date) - $talks).TotalSeconds) { -not (Test-On AnyDesk.exe) -or -not (Test-On 'Invoice 2026.exe') }
  Test-Until 'after ten minutes both are closed' 120 { -not (Test-On AnyDesk.exe) -and -not (Test-On 'Invoice 2026.exe') }
  Test-Until 'a message tells the person why' 15 { $script:box = Get-Window '^Soni Desktop$' | Select-Object -First 1; $box }
  if ($box) { Say "      it says: $(Get-Words $box)"; Save-Screen 'message' }
  Test-Until 'and the service is off' 15 { (Get-Start AnyDesk) -match '^4' }

  # Windows starts again while the console is away once more. Then the service stands still.
  Set-Want 'silent'; Start-Sleep 75; Start-Process $AnyDesk
  Test-Until "AnyDesk's service runs once more" 40 { Test-On AnyDesk.exe '--service' }
  Stop-ScheduledTask SoniTry; Get-Process tools-try, AnyDesk -ErrorAction SilentlyContinue | Stop-Process -Force
  Test-Until 'everything is closed' 20 { -not (Test-On AnyDesk.exe) -and -not (Test-On tools-try.exe) -and (Get-Service AnyDesk).Status -eq 'Stopped' }
  Start-Search 600
  Test-Never 'nothing starts by itself' 15 { Test-On AnyDesk.exe }
  Start-Process $AnyDesk
  Test-Until 'whoever opens it has a working service again' 40 { Test-On AnyDesk.exe '--service' }
  Test-Never 'and it stays open' 20 { -not (Test-On AnyDesk.exe '--service') }
}

if ($Part -eq 'windows') {
  $ts = 'HKLM:\SYSTEM\CurrentControlSet\Control\Terminal Server'; $ra = 'HKLM:\SYSTEM\CurrentControlSet\Control\Remote Assistance'
  function Test-Waits { [bool](Get-NetTCPConnection -State Listen -LocalPort 3389 -ErrorAction SilentlyContinue) }
  Say "      at first: fDenyTSConnections $((Get-ItemProperty $ts).fDenyTSConnections), port 3389 waits: $(Test-Waits), fAllowToGetHelp $((Get-ItemProperty $ra -ErrorAction SilentlyContinue).fAllowToGetHelp)"
  $help = "$env:SystemRoot\System32\quickassist.exe"; $real = (Test-Path $help) -or [bool](Get-AppxPackage -AllUsers *QuickAssist* -ErrorAction SilentlyContinue); Say "      Quick Assist is there: $real"
  Set-Line $ts fDenyTSConnections 0; Set-Line $ra fAllowToGetHelp 1; Start-Service TermService
  Test-Until 'Remote Desktop waits for somebody' 30 { Test-Waits }
  if (-not (Test-Path $help)) { Copy-Item "$Built\Harmless.exe" $help }
  Start-Process $help
  Set-Want '{"scan": 1, "off": [], "away": 0, "hints": true}'; Start-Search 900; Wait-Report
  Test-Until 'the report has all three' 20 { $w = (Get-Told).windows; $w.'windows-remote-desktop'.state -eq 'on' -and $w.'windows-remote-assistance'.state -eq 'on' -and $w.'quick-assist'.state -eq 'running' }
  Set-Want '{"scan": 1, "off": ["windows-remote-desktop", "windows-remote-assistance", "quick-assist"], "away": 0, "hints": true}'
  Test-Until 'Remote Desktop is off' 30 { (Get-ItemProperty $ts).fDenyTSConnections -eq 1 }
  Test-Until 'nobody can come in that way any more' 30 { -not (Test-Waits) }
  Test-Until 'Remote Assistance is off' 10 { (Get-ItemProperty $ra).fAllowToGetHelp -eq 0 }
  Test-Until 'Quick Assist is closed' 30 { -not (Test-On quickassist.exe) }
  Test-Until 'the report says so' 30 { $r = Get-Told; $r.windows.'windows-remote-desktop'.state -eq 'off' -and $r.windows.'windows-remote-assistance'.state -eq 'off' -and @($r.off.PSObject.Properties | Where-Object Value -eq done).Count -eq 3 }
  Show-Report
  Start-Process $help; Test-Until 'somebody opens Quick Assist, and it is closed' 30 { -not (Test-On quickassist.exe) -and (Get-Events closed | Where-Object tool -eq 'quick-assist') }
  Set-Line $ts fDenyTSConnections 0
  Test-Until 'somebody switches Remote Desktop on, and it is off again' 30 { (Get-ItemProperty $ts).fDenyTSConnections -eq 1 }
  Test-Until 'the console hears about it' 15 { Get-Events again | Where-Object tool -eq 'windows-remote-desktop' }
  Set-Want '{"scan": 1, "off": [], "away": 0, "hints": true}'
  Test-Until 'everything is back' 30 { (Get-ItemProperty $ts).fDenyTSConnections -eq 0 -and (Get-ItemProperty $ra).fAllowToGetHelp -eq 1 -and (Test-Waits) }
  Test-Until "nobody is worried about Windows' own port" 1 { -not (Get-Events listens) }
}

if ($Part -eq 'hints') {
  Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices.ComTypes;
public static class SoniDisc {
  public static void Write(object from, string path, int block, int blocks) {
    IStream s = (IStream)from; byte[] b = new byte[block];
    using (FileStream f = File.Create(path)) { while (blocks-- > 0) { s.Read(b, block, IntPtr.Zero); f.Write(b, 0, block); } }
  }
}
'@
  $down = "$env:USERPROFILE\Downloads"; $temp = "$env:LOCALAPPDATA\Temp\From a mail"
  Put Harmless.exe $Harmless; Put SoniDesktop.exe $Own
  function Get-Unsigned([string]$Name) { Get-Events unsigned | Where-Object { $_.place -like "*\$Name" } }
  $address = (Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -notmatch '^(127|169\.254)\.' } | Select-Object -First 1).IPAddress
  foreach ($words in '--listen 5900', '--inside 5901', '--listen 12345', '--listen 5938') { Start-Process $Harmless $words }
  Start-Process $Own '--listen 21118'; Start-Sleep 2
  if ($address) { Start-Process $Harmless "--talk $address 5938" } else { Say '      no address of its own here' }
  Set-Want '{"scan": 1, "off": [], "away": 0, "hints": true}'; Start-Search 1200

  Test-Until 'a program that waits on 5900 is worth a look' 40 { Get-Events listens | Where-Object { $_.port -eq 5900 -and $_.name -eq 'Some Tool' -and $_.place -eq $Harmless } }
  if ($address) { Test-Until 'and one that talks to another computer on 5938' 20 { Get-Events talks | Where-Object { $_.port -eq 5938 -and $_.place -eq $Harmless } } }
  Test-Until 'not one that waits only for its own computer, nor other ports, nor this app' 1 { -not (Get-Events | Where-Object { $_.port -in 5901, 12345, 21118 -or $_.place -eq $Own }) }

  # Started by hand from the download folder, and from among the temporary files.
  Put Harmless.exe "$down\Loose.exe"; Put Harmless.exe "$temp\Helper.exe"; Put SoniDesktop.exe "$down\Soni-Desktop-guest.exe"; Put Installer.exe "$down\Soni-Desktop-Windows-install.exe"
  Copy-Item "$env:SystemRoot\System32\PING.EXE" "$down\Listed.exe"
  $node = (Get-Command node.exe -ErrorAction SilentlyContinue).Source
  Start-Process "$down\Loose.exe"; Start-Process "$temp\Helper.exe"; foreach ($n in 'guest', 'Windows-install') { Start-Process "$down\Soni-Desktop-$n.exe" }; Start-Process "$down\Listed.exe" '-t 127.0.0.1' -WindowStyle Minimized
  Test-Until 'a program without a signature from the download folder' 60 { (Get-Unsigned Loose.exe).name -eq 'Some Tool' }
  Test-Until 'one from among the temporary files' 30 { Get-Unsigned Helper.exe }
  if ($node) {
    Say "      signature of node.exe: $((Get-AuthenticodeSignature $node).Status)"
    Copy-Item $node "$down\Signed.exe"; Copy-Item $node "$down\Changed.exe"
    $f = [IO.File]::Open("$down\Changed.exe", 'Append'); $f.Write([byte[]](1..64), 0, 64); $f.Close()
    Say "      after a change: $((Get-AuthenticodeSignature "$down\Changed.exe").Status)"
    foreach ($p in 'Changed', 'Signed') { Start-Process "$down\$p.exe" '-e "setTimeout(() => 0, 9e8)"' -WindowStyle Minimized }
    Test-Until 'a signed program that somebody has changed' 90 { Get-Unsigned Changed.exe }
  }
  # A disc from a mail or the internet: Windows gives it a letter of its own.
  $disc = $null
  try {
    New-Item -ItemType Directory -Force "$T\disc" | Out-Null; Copy-Item "$Built\Harmless.exe" "$T\disc\Setup.exe"
    $i = New-Object -ComObject IMAPI2FS.MsftFileSystemImage; $i.FileSystemsToCreate = 3; $i.VolumeName = 'TRY'; $i.Root.AddTree("$T\disc", $false)
    $r = $i.CreateResultImage(); [SoniDisc]::Write($r.ImageStream, "$T\disc.iso", $r.BlockSize, $r.TotalBlocks)
    $disc = (Mount-DiskImage "$T\disc.iso" -PassThru | Get-Volume).DriveLetter
  } catch { Say "      no disc here: $($_.Exception.Message)" }
  if ($disc) { Start-Process "$($disc):\Setup.exe"; Test-Until 'a program from a disc' 60 { Get-Unsigned Setup.exe } }

  Test-Until 'not this app, not a part of Windows, not a signed program' 1 { -not (Get-Unsigned 'Soni-Desktop-*.exe') -and -not (Get-Unsigned Listed.exe) -and -not (Get-Unsigned Signed.exe) }
  Test-Until 'they still run' 1 { (Test-On Listed.exe) -and (Test-On Soni-Desktop-guest.exe) -and (Test-On Soni-Desktop-Windows-install.exe) -and (-not $node -or (Test-On Signed.exe)) }
  Get-Process Loose | Stop-Process -Force; Start-Sleep 12; Start-Process "$down\Loose.exe"; Start-Sleep 20
  Test-Until 'each of them is told only once' 1 { @(Get-Unsigned Loose.exe).Count -eq 1 -and @(Get-Events listens | Where-Object port -eq 5900).Count -eq 1 }
  Test-Until 'and nothing is closed' 1 { (Test-On Loose.exe) -and (Test-On Helper.exe) -and (Test-On Harmless.exe '5900') }
}

Say '== what the console heard'
Get-Log | ForEach-Object { if ($_ -match 'report ') { $_ -replace '(report \w+): .*', '$1' } else { $_ } } | Select-Object -First 80 | ForEach-Object { Say "      $_" }
Set-Want 'nothing'; Start-Sleep 3
if ($bad) { Say "== $Part`: $bad FAILED"; exit 1 }
Say "== $Part`: ALL GOOD"
