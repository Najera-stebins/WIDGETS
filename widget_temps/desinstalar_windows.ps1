# desinstalar_windows.ps1 - Quita el arranque automatico del widget.
$Lnk = Join-Path ([Environment]::GetFolderPath("Startup")) "WidgetTemps.lnk"
if (Test-Path $Lnk) { Remove-Item $Lnk; Write-Host "Eliminado: $Lnk" } else { Write-Host "No estaba instalado." }
# Cerrar el widget si esta corriendo
Get-CimInstance Win32_Process -Filter "Name like 'python%'" |
    Where-Object { $_.CommandLine -like "*monitor_widget.py*" } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force; Write-Host "Widget cerrado (PID $($_.ProcessId))" }
