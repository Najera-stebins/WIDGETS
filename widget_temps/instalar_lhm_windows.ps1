# instalar_lhm_windows.ps1 - Arranca LibreHardwareMonitor al iniciar sesion, elevado y sin preguntar.
# Crea una tarea programada "LibreHardwareMonitor" con privilegios mas altos (como hace su
# opcion "Run On Windows Startup"). Hay que ejecutarlo como administrador:
#   Start-Process powershell -Verb RunAs -ArgumentList '-ExecutionPolicy Bypass -File .\instalar_lhm_windows.ps1 -Usuario "EQUIPO\usuario"'
param(
    [string]$Usuario = "$env:USERDOMAIN\$env:USERNAME",
    [string]$Exe = ""
)
$ErrorActionPreference = "Stop"

if (-not $Exe) {
    $perfil = (Get-CimInstance Win32_UserProfile | Where-Object {
        $_.SID -eq (New-Object Security.Principal.NTAccount($Usuario)).Translate([Security.Principal.SecurityIdentifier]).Value
    }).LocalPath
    $Exe = Get-ChildItem "$perfil\AppData\Local\Microsoft\WinGet\Packages", "C:\Herramientas" -Recurse `
        -Filter LibreHardwareMonitor.exe -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
}
if (-not $Exe -or -not (Test-Path $Exe)) { Write-Host "No se encuentra LibreHardwareMonitor.exe" -ForegroundColor Red; exit 1 }

$accion    = New-ScheduledTaskAction -Execute $Exe -WorkingDirectory (Split-Path $Exe)
$disparo   = New-ScheduledTaskTrigger -AtLogOn -User $Usuario
$principal = New-ScheduledTaskPrincipal -UserId $Usuario -LogonType Interactive -RunLevel Highest
# ExecutionTimeLimit 0 = sin limite (por defecto Windows mata las tareas a las 72 h)
$ajustes   = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) `
               -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances IgnoreNew

Register-ScheduledTask -TaskName "LibreHardwareMonitor" -Action $accion -Trigger $disparo `
    -Principal $principal -Settings $ajustes -Description "Sensores para el widget de temperaturas" -Force | Out-Null
Start-ScheduledTask -TaskName "LibreHardwareMonitor"
Write-Host "Tarea 'LibreHardwareMonitor' registrada y lanzada: $Exe" -ForegroundColor Green
