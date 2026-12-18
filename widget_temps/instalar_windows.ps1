# instalar_windows.ps1 - Instala dependencias y hace que el widget arranque con Windows.
# Uso (PowerShell, en la carpeta widget_temps):
#   powershell -ExecutionPolicy Bypass -File .\instalar_windows.ps1

$ErrorActionPreference = "Stop"
$Carpeta = Split-Path -Parent $MyInvocation.MyCommand.Path
$Script  = Join-Path $Carpeta "monitor_widget.py"

# 1) Localizar Python. Se ignoran los accesos directos de Microsoft Store
#    (WindowsApps\python.exe, 0 bytes), que solo abren la tienda.
$Python = $null
$Candidatos = @()
foreach ($cand in @("py", "python")) {
    $Candidatos += Get-Command $cand -All -ErrorAction SilentlyContinue | ForEach-Object { $_.Source }
}
$Candidatos += Get-ChildItem "$env:LOCALAPPDATA\Programs\Python\Python3*\python.exe", "$env:ProgramFiles\Python3*\python.exe" `
    -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | ForEach-Object { $_.FullName }
foreach ($c in $Candidatos) {
    if ($c -and $c -notlike "*\WindowsApps\*" -and (Test-Path $c)) { $Python = $c; break }
}
if (-not $Python) {
    Write-Host "No se encuentra Python. Instalalo desde https://www.python.org (marca 'Add python.exe to PATH')." -ForegroundColor Red
    exit 1
}
Write-Host "Python encontrado: $Python"

# 2) Instalar psutil en el site-packages del propio Python (se carga siempre, tambien
#    al arrancar con Windows). --ignore-installed evita que pip se conforme con una copia
#    en la carpeta de usuario. Si no hay permiso (Python en Program Files), usa --user.
$Req = Join-Path $Carpeta "requirements.txt"
& $Python -m pip install --upgrade --ignore-installed -r $Req
if ($LASTEXITCODE -ne 0) { & $Python -m pip install --user --upgrade -r $Req }
& $Python -c "import psutil; print('psutil OK en', psutil.__file__)"

# 3) Ruta de pythonw.exe (igual que python.exe pero sin ventana de consola)
$PythonExe = & $Python -c "import sys; print(sys.executable)"
$PythonW = Join-Path (Split-Path $PythonExe) "pythonw.exe"
if (-not (Test-Path $PythonW)) { $PythonW = $PythonExe }
Write-Host "Se usara: $PythonW"

# 4) Acceso directo en la carpeta Inicio del usuario (shell:startup)
$Inicio = [Environment]::GetFolderPath("Startup")
$Lnk = Join-Path $Inicio "WidgetTemps.lnk"
$Shell = New-Object -ComObject WScript.Shell
$Acceso = $Shell.CreateShortcut($Lnk)
$Acceso.TargetPath = $PythonW
$Acceso.Arguments = "`"$Script`""
$Acceso.WorkingDirectory = $Carpeta
$Acceso.Description = "Widget de temperaturas CPU/GPU/SSD y RAM"
$Acceso.Save()
Write-Host "Acceso directo creado: $Lnk" -ForegroundColor Green

# 5) Lanzarlo ya
Start-Process -FilePath $PythonW -ArgumentList "`"$Script`"" -WorkingDirectory $Carpeta
Write-Host "Widget lanzado. Recuerda: LibreHardwareMonitor debe estar abierto con el servidor web activo (puerto 8085)." -ForegroundColor Yellow
