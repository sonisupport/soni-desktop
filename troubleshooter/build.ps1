# Makes SoniDesktopTroubleshooter.exe with the C# compiler that is part of Windows.
# Usage: build.ps1 -Out <folder> [-SettingsFile settings.env]
# The server addresses come from that file, or from SONI_SETTINGS (see README.md).
param([Parameter(Mandatory)][string]$Out, [string]$SettingsFile)
$ErrorActionPreference = 'Stop'
$text = if ($SettingsFile) { Get-Content $SettingsFile -Raw } else { $env:SONI_SETTINGS }
$value = @{}
foreach ($line in "$text" -split "`r?`n") { if ($line -match '^(SONI_\w+)=([\w.:/-]+)\s*$') { $value[$Matches[1]] = $Matches[2] } }
foreach ($n in 'SONI_ID_SERVER', 'SONI_RELAY_SERVER', 'SONI_API_SERVER') { if (-not $value[$n]) { throw "$n is missing" } }
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$icon = Join-Path (Split-Path $PSScriptRoot) 'brand\icons\res\icon.ico'
$made = Join-Path ([IO.Path]::GetTempPath()) "soni-settings-$PID.cs"
@"
namespace SoniTroubleshooter
{
    static class Settings
    {
        public const string IdServer = "$($value.SONI_ID_SERVER)", RelayServer = "$($value.SONI_RELAY_SERVER)", ApiServer = "$($value.SONI_API_SERVER)";
    }
}
"@ | Set-Content $made -Encoding UTF8
$refs = 'System.dll', 'System.Core.dll', 'System.Drawing.dll', 'System.Windows.Forms.dll', 'System.ServiceProcess.dll', 'Microsoft.CSharp.dll' | ForEach-Object { "/r:$_" }
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /optimize+ /platform:anycpu /warn:3 `
  "/win32icon:$icon" "/win32manifest:$PSScriptRoot\app.manifest" "/out:$Out\SoniDesktopTroubleshooter.exe" `
  $refs "$PSScriptRoot\Checks.cs" "$PSScriptRoot\Repair.cs" "$PSScriptRoot\Waking.cs" "$PSScriptRoot\Window.cs" $made
$code = $LASTEXITCODE
Remove-Item $made
if ($code -ne 0) { throw "The compiler stopped with $code" }
