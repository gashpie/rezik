# Installs rezik-server on Windows: a task that starts it with the computer, and a rule of the
# firewall for private networks. Run it in PowerShell as administrator:
#
#   powershell -ExecutionPolicy Bypass -File install.ps1           installs it, or a newer version
#   powershell -ExecutionPolicy Bypass -File install.ps1 -Remove   removes it; the settings stay
#
# It was tried only by automated tests, never with a real machine.
#Requires -RunAsAdministrator
param([switch]$Remove)
$ErrorActionPreference = "Stop"
$name = "Rezik server"
$dir = Join-Path $env:ProgramFiles "Rezik server"
$program = Join-Path $dir "rezik-server.exe"
$data = Join-Path $env:ProgramData "rezik"

if (Get-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue) {
    Stop-ScheduledTask -TaskName $name
    Unregister-ScheduledTask -TaskName $name -Confirm:$false
    Get-Process rezik-server -ErrorAction SilentlyContinue | Where-Object Path -eq $program | Wait-Process -Timeout 10
}
Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue | Remove-NetFirewallRule
if ($Remove) {
    Remove-Item -Recurse -Force $dir
    return
}

New-Item -ItemType Directory -Force $dir, $data | Out-Null
Copy-Item (Join-Path $PSScriptRoot "rezik-server.exe") $program
# The task runs with few rights, as Local Service (S-1-5-19), which has to write the settings and the key.
icacls $data /grant "*S-1-5-19:(OI)(CI)M" | Out-Null
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 3 `
    -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
Register-ScheduledTask -TaskName $name -Settings $settings `
    -Action (New-ScheduledTaskAction -Execute $program) `
    -Trigger (New-ScheduledTaskTrigger -AtStartup) `
    -Principal (New-ScheduledTaskPrincipal -UserId "S-1-5-19" -LogonType ServiceAccount) | Out-Null
New-NetFirewallRule -DisplayName $name -Direction Inbound -Program $program -Protocol TCP -LocalPort 7878 `
    -Profile Private -Action Allow | Out-Null
Start-ScheduledTask -TaskName $name
Write-Host "Rezik server runs and starts with the computer. Its key: & '$program' key"
