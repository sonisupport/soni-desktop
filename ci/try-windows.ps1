# Tries the Windows installer on a throwaway computer. Never run this on your own computer.
# With -Wait it stays for some minutes, so that a real helper can connect to it. The password
# for that comes from SONI_TRY_PASSWORD.
param([Parameter(Mandatory)][string]$Installer, [string]$Out = 'pictures', [int]$Wait = 0)
if (-not $env:GITHUB_ACTIONS) { throw 'Only for a throwaway cloud computer.' }
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$bad = 0
function Save-Screen([string]$Name) {
  $b = [Windows.Forms.SystemInformation]::VirtualScreen
  $i = New-Object Drawing.Bitmap $b.Width, $b.Height; $g = [Drawing.Graphics]::FromImage($i)
  $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $i.Size); $i.Save("$Out\$Name.png"); $g.Dispose(); $i.Dispose()
}
function Test-Point([string]$What, [bool]$Ok) { if ($Ok) { "ok    $What" } else { "FAIL  $What"; $script:bad++ } }
function Get-Titles { Get-Process | Where-Object MainWindowTitle | ForEach-Object { "      window: $($_.MainWindowTitle) ($($_.ProcessName).exe, $($_.MainModule.FileVersionInfo.FileDescription))" } }
# The names to look for come from versions.env.
$names = foreach ($line in Get-Content "$PSScriptRoot\versions.env") { if ($line -match '^(UPSTREAM|PANEL)_NAME=(\w+)$') { $Matches[2].ToLower() } }
if (@($names).Count -ne 2) { throw 'versions.env has no names' }
$old = $names -join '|'
# Minimize only: one of these windows is the cloud computer's own runner.
(New-Object -ComObject Shell.Application).MinimizeAll()

'== double click on the installer'
$here = "$env:TEMP\Soni-Desktop-Windows-install.exe"; Copy-Item $Installer $here
Start-Process $here
for ($n = 0; $n -lt 60 -and -not (Get-Process sonidesktop -ErrorAction SilentlyContinue | Where-Object MainWindowTitle); $n++) { Start-Sleep 1 }
Start-Sleep 6; Save-Screen 'win-1-install-window'; Get-Titles
Test-Point 'install window opens' ([bool](Get-Process sonidesktop -ErrorAction SilentlyContinue | Where-Object MainWindowTitle))
Get-Process sonidesktop -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
# A browser adds (1) to the name of a second download.
$again = "$env:TEMP\Soni-Desktop-Windows-install (1).exe"; Copy-Item $Installer $again; Start-Process $again; Start-Sleep 10; Save-Screen 'win-1b-second-download'
$line = (Get-CimInstance Win32_Process -Filter "Name='sonidesktop.exe'" | Where-Object CommandLine -match '--install' | Select-Object -First 1).CommandLine; "      started with: $line"
Test-Point 'a second download opens the install window too' ([bool]$line)
Get-Process sonidesktop -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2

'== a file that Windows refuses'
$app = "$env:LOCALAPPDATA\sonidesktop"; $part = "$app\texture_rgba_renderer_plugin.dll"
if (Test-Path $part) {
  Copy-Item $part "$env:TEMP\part.dll"; [IO.File]::WriteAllBytes($part, (New-Object byte[] 4096))
  $p = Start-Process "$app\sonidesktop.exe" -PassThru; Start-Sleep 5; Save-Screen 'win-1c-damaged-file'
  Get-Process sonidesktop -ErrorAction SilentlyContinue | Stop-Process -Force; Copy-Item "$env:TEMP\part.dll" $part -Force
}

'== install'
Start-Process $here -ArgumentList '--silent-install'
for ($n = 0; $n -lt 60 -and (Get-Service SoniDesktop -ErrorAction SilentlyContinue).Status -ne 'Running'; $n++) { Start-Sleep 1 }
Start-Sleep 8
$dir = "$env:ProgramFiles\SoniDesktop"; $exe = "$dir\SoniDesktop.exe"
Test-Point 'program is in Program Files' (Test-Path $exe)
$svc = Get-Service SoniDesktop -ErrorAction SilentlyContinue; Test-Point "service runs ($($svc.DisplayName))" ($svc.Status -eq 'Running')
$entry = Get-ItemProperty 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object { $_.PSChildName -match 'soni' }
"      list of installed apps: $($entry.DisplayName) | $($entry.Publisher) | $($entry.DisplayVersion)"
$links = Get-ChildItem "$env:ProgramData\Microsoft\Windows\Start Menu\Programs", "$env:PUBLIC\Desktop", "$env:USERPROFILE\Desktop" -Recurse -Filter *.lnk -ErrorAction SilentlyContinue | Where-Object Name -match "soni|$old"
$links | ForEach-Object { "      shortcut: $($_.FullName)" }
Test-Point 'shortcuts exist' ([bool]$links)
Test-Point 'sonidesktop:// links open the app' ("$((Get-ItemProperty 'Registry::HKEY_CLASSES_ROOT\sonidesktop\shell\open\command' -ErrorAction SilentlyContinue).'(default)')" -match 'SoniDesktop')

'== open'
function Get-Log { (Get-ChildItem "$env:APPDATA\SoniDesktop\log", "$env:WINDIR\ServiceProfiles\LocalService\AppData\Roaming\SoniDesktop\log", "$env:WINDIR\System32\config\systemprofile\AppData\Roaming\SoniDesktop\log" -Recurse -Filter *.log -ErrorAction SilentlyContinue | ForEach-Object { Get-Content $_.FullName -Raw }) -join "`n" }
Start-Process $exe; Start-Sleep 15; Save-Screen 'win-2-main-window'; Get-Titles
# The server may refuse the address of a cloud computer. Then sign-on cannot be tried here.
$m = [regex]::Match((Get-Log), 'start (?:udp|tcp): ([\w.-]+):(\d+)'); $open = $false
if ($m.Success) { $c = New-Object Net.Sockets.TcpClient; $open = try { $c.ConnectAsync($m.Groups[1].Value, [int]$m.Groups[2].Value).Wait(8000) } catch { $false }; $c.Dispose() }
"      this computer can reach the ID server: $open"
# Only an answer of the server counts as proof.
$proof = 'Latency of [\w.-]+:\d+: |request_pk received|keep_alive: \d+ms'
for ($n = 0; $open -and $n -lt 60 -and (Get-Log) -notmatch $proof; $n++) { Start-Sleep 1 }
if ($open) { Start-Sleep 5; Save-Screen 'win-3-main-window-later' }

'== troubleshooter'
$help = "$dir\SoniDesktopTroubleshooter.exe"
Test-Point 'troubleshooter is installed' (Test-Path $help)
Test-Point 'troubleshooter is in the Start menu' ([bool]($links | Where-Object Name -match 'Troubleshooter'))
(Start-Process $help -ArgumentList '--report', "$Out\report.txt" -PassThru).WaitForExit(90000) | Out-Null
Get-Content "$Out\report.txt" | ForEach-Object { "      $_" }
Test-Point 'it sees the app and the service' (@(Select-String -Path "$Out\report.txt" -Pattern 'OK +(App files|Background service|Windows Firewall)').Count -eq 3)
Get-Process sonidesktop -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | Stop-Process -Force
# Break three things and let it repair them.
Stop-Service SoniDesktop -Force -ErrorAction SilentlyContinue; Set-Service SoniDesktop -StartupType Disabled
netsh advfirewall firewall delete rule name=all program="$exe" | Out-Null
(Start-Process $help -ArgumentList '--report', "$Out\report-broken.txt" -PassThru).WaitForExit(90000) | Out-Null
Get-Content "$Out\report-broken.txt" | Where-Object { $_ -match 'PROBLEM|CHECK ' } | ForEach-Object { "      broken: $($_.Trim())" }
$p = Start-Process $help -PassThru; Start-Sleep 25; Save-Screen 'win-4-troubleshooter-problems'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
function Push-Button([string]$Name) {
  $c = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), $Name
  $b = [Windows.Automation.AutomationElement]::FromHandle((Get-Process -Id $p.Id).MainWindowHandle).FindFirst('Descendants', $c)
  if ($b) { $b.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() } else { "      no button $Name" }
}
Push-Button 'Fix problems'; Start-Sleep 35; Save-Screen 'win-5-troubleshooter-after'
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
(Start-Process $help -ArgumentList '--report', "$Out\report-after.txt" -PassThru).WaitForExit(90000) | Out-Null
Get-Content "$Out\report-after.txt" | ForEach-Object { "      after: $_" }
Test-Point 'it repaired the service and the firewall' ((Get-Service SoniDesktop).Status -eq 'Running' -and @(Select-String -Path "$Out\report-after.txt" -Pattern 'OK +(Background service|Windows Firewall)').Count -eq 2)
Start-Process $exe; Start-Sleep 5

if ($Wait -gt 0 -and $env:SONI_TRY_PASSWORD) {
  '== a helper connects'
  & $exe --password $env:SONI_TRY_PASSWORD | Out-Null
  "      waiting $Wait minutes on $env:COMPUTERNAME"
  $end = (Get-Date).AddMinutes($Wait); $n = 0
  while ((Get-Date) -lt $end -and -not (Test-Path "$env:PUBLIC\done.txt")) { Start-Sleep 20; $n++; Save-Screen ("win-6-helper-{0:00}" -f $n) }
  Get-Content "$env:PUBLIC\soni-try.txt" -ErrorAction SilentlyContinue | ForEach-Object { "      from the helper: $_" }
  Test-Point 'the helper used PowerShell' (Test-Path "$env:PUBLIC\soni-try.txt")
}
$ids = (Get-Process sonidesktop -ErrorAction SilentlyContinue).Id
Test-Point 'main window opens' ([bool](Get-Process sonidesktop -ErrorAction SilentlyContinue | Where-Object MainWindowTitle))
$id = (& $exe --get-id | Out-String).Trim(); Test-Point 'the computer has an ID' ($id -match '^\d{6,}$')
$text = Get-Log; $text -split "`n" | Where-Object { $_ -match 'rendezvous_mediator|ERROR|WARN' } | Select-Object -First 40 | ForEach-Object { "      log: $($_.Trim())" }
if ($open) { Test-Point 'signed on to the Soni ID server' ($text -match $proof) } else { 'skip  sign-on, this computer cannot reach the server' }
"      other servers in the log: $(([regex]::Matches($text, "[a-z0-9.-]+\.$($names[0])\.com") | ForEach-Object Value | Sort-Object -Unique) -join ', ')"

'== old name'
$files = Get-ChildItem $dir, "$env:APPDATA\SoniDesktop", "$env:LOCALAPPDATA\sonidesktop", "$env:ProgramData", "$env:TEMP" -Recurse -Force -ErrorAction SilentlyContinue | Where-Object Name -match $old
$files | Select-Object -First 10 | ForEach-Object { "      file: $($_.FullName)" }
Test-Point 'no file with the old name' (-not $files)
$keys = foreach ($r in 'HKLM\Software', 'HKLM\System\CurrentControlSet\Services', 'HKCU\Software') { foreach ($w in $names) { reg query $r /s /f $w 2>$null | Where-Object { $_ -match $old } } }
$keys | Select-Object -First 10 | ForEach-Object { "      registry: $_" }
Test-Point 'no registry entry with the old name' (-not $keys)
$tasks = netsh advfirewall firewall show rule name=all | Where-Object { $_ -match "soni|$old" } | Sort-Object -Unique
$tasks | ForEach-Object { "      firewall: $_" }

'== remove'
Get-Process sonidesktop -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | Stop-Process -Force
Start-Process $exe -ArgumentList '--uninstall'
for ($n = 0; $n -lt 40 -and ((Test-Path $exe) -or (Get-Service SoniDesktop -ErrorAction SilentlyContinue)); $n++) { Start-Sleep 1 }
Test-Point 'uninstall removes the program and service' (-not (Test-Path $exe) -and -not (Get-Service SoniDesktop -ErrorAction SilentlyContinue))
"$bad problems"; exit [int]($bad -gt 0)