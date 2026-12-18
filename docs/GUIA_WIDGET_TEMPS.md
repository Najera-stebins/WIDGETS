---
title: Widget de escritorio de temperaturas (CPU, GPU, SSD) y uso de RAM
subtitle: Guía de instalación, arranque automático y troubleshooting (Windows y Linux)
lang: es-ES
---

![Widget en funcionamiento (datos de ejemplo)](captura_widget.png){width=45%}

# 1. Concepto general y analogía

## 1.1 Qué hace el widget

Es una pequeña ventana sin bordes, semitransparente, que se queda en el escritorio y cada 2 segundos muestra:

| Dato | Fuente en Linux | Fuente en Windows |
|---|---|---|
| Temperatura CPU | `/sys/class/hwmon` (driver `coretemp` Intel, `k10temp` AMD) | LibreHardwareMonitor |
| Uso de CPU (%) | `psutil` | `psutil` |
| Temperatura GPU | `nvidia-smi` (NVIDIA) o `amdgpu` en hwmon (AMD) | `nvidia-smi` (NVIDIA) o LibreHardwareMonitor (AMD/Intel) |
| Uso de GPU (%) | `nvidia-smi` (solo NVIDIA) | `nvidia-smi` (solo NVIDIA) |
| Uso de RAM | `psutil` | `psutil` |
| Temperatura de cada SSD/HDD | hwmon `nvme` (NVMe) y `drivetemp` (SATA) | LibreHardwareMonitor |

Cada valor se pinta en **verde**, **amarillo** o **rojo** según unos umbrales configurables, con una barra debajo.

## 1.2 Analogía: el cuadro de mandos del coche

Piensa en el PC como un coche:

- Los **sensores** de hardware son los termómetros que el fabricante ya ha soldado en el motor (CPU), en el turbo (GPU) y en el depósito (discos). Están ahí siempre, pero no tienen pantalla.
- El **kernel / driver** es el cableado que lleva esas lecturas hasta el salpicadero. En Linux ese cableado ya viene de serie (`/sys/class/hwmon`). En Windows **no**: Windows no ofrece las temperaturas de CPU ni de discos a programas normales, por eso necesitamos instalar un "cableado extra": **LibreHardwareMonitor** (LHM), que carga un driver y publica todo en una mini web local (`http://localhost:8085/data.json`).
- El **widget** es la pantallita del salpicadero: no mide nada por sí mismo, solo **lee** al cableado y lo dibuja.
- El **arranque automático** es como que el salpicadero se encienda solo al girar la llave: en Windows es un acceso directo en la carpeta *Inicio*; en Linux un fichero `.desktop` en `~/.config/autostart`.

## 1.3 Arquitectura

```
monitor_widget.py  (interfaz tkinter, cada 2 s)
        |
        v
sensores.py  --->  psutil ............... uso CPU y RAM
             --->  nvidia-smi ........... temp y uso GPU NVIDIA
             --->  Linux:   /sys/class/hwmon/hwmon*/temp*_input
             --->  Windows: http://localhost:8085/data.json (LibreHardwareMonitor)
```

# 2. Ficheros involucrados y rutas absolutas

## 2.1 Ficheros del proyecto (repositorio `widgets`)

| Ruta en el repo | Función |
|---|---|
| `widget_temps/monitor_widget.py` | Programa principal: ventana, colores, menú, guardado de posición. |
| `widget_temps/sensores.py` | Lectura de sensores. Ejecutado solo, hace de **diagnóstico**. |
| `widget_temps/requirements.txt` | Dependencia Python: `psutil`. |
| `widget_temps/instalar_windows.ps1` | Instala `psutil`, crea el acceso directo de inicio y lanza el widget. |
| `widget_temps/desinstalar_windows.ps1` | Borra el acceso directo y cierra el widget. |
| `widget_temps/instalar_linux.sh` | Instala paquetes, carga `drivetemp`, crea el autostart y lanza el widget. |
| `widget_temps/desinstalar_linux.sh` | Borra el autostart y cierra el widget. |
| `widget_temps/tests/test_sensores.py` | Pruebas con sensores simulados. |

## 2.2 Rutas del sistema que se crean o se leen

**Windows**

| Ruta absoluta | Qué es |
|---|---|
| `C:\Users\<usuario>\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup\WidgetTemps.lnk` | Acceso directo de arranque (equivale a `shell:startup`). |
| `C:\Users\<usuario>\AppData\Roaming\WidgetTemps\config.json` | Configuración: posición, opacidad, umbrales... (`%APPDATA%\WidgetTemps`). |
| `C:\Windows\System32\nvidia-smi.exe` | Herramienta del driver NVIDIA para leer la GPU. |
| `http://localhost:8085/data.json` | Datos publicados por LibreHardwareMonitor. |

**Linux**

| Ruta absoluta | Qué es |
|---|---|
| `/home/<usuario>/.config/autostart/widget-temps.desktop` | Lanzador que el escritorio (GNOME, KDE, XFCE, Cinnamon...) ejecuta al iniciar sesión. |
| `/home/<usuario>/.config/widget-temps/config.json` | Configuración del widget. |
| `/sys/class/hwmon/hwmonN/name` | Nombre del driver del sensor (`coretemp`, `k10temp`, `nvme`, `drivetemp`, `amdgpu`...). |
| `/sys/class/hwmon/hwmonN/tempX_input` | Temperatura en **miligrados** (52000 = 52,0 °C). |
| `/sys/class/hwmon/hwmonN/tempX_label` | Etiqueta del sensor (`Package id 0`, `Tctl`, `Composite`...). |
| `/etc/modules-load.d/drivetemp.conf` | Hace que el módulo `drivetemp` (temperatura SATA) se cargue en cada arranque. |
| `/usr/bin/nvidia-smi` | Herramienta del driver propietario NVIDIA. |

# 3. Configuración y paso a paso detallado

## 3.1 Obtener el código

```bash
git clone https://github.com/najera-stebins/widgets.git
cd widgets/widget_temps
```

- `git clone <url>`: descarga el repositorio completo a una carpeta `widgets`.
- `cd widgets/widget_temps`: entra en la carpeta del widget. **No muevas la carpeta después de instalar**: el arranque automático apunta a su ruta absoluta. Si la mueves, vuelve a ejecutar el instalador.

> Consejo: déjala en una ruta fija, por ejemplo `C:\Herramientas\widgets` o `/home/<usuario>/Herramientas/widgets`.

## 3.2 Windows 10 / 11

### Paso 1: instalar Python

1. Descarga Python 3 de `https://www.python.org/downloads/`.
2. En el instalador marca **"Add python.exe to PATH"** (si no, ni `python` ni `pip` se encontrarán desde la consola).
3. Deja marcada la opción **tcl/tk and IDLE** (es `tkinter`, la librería gráfica que usa el widget).

### Paso 2: instalar y configurar LibreHardwareMonitor (obligatorio para CPU y SSD)

1. Descarga la última versión desde `https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases` (zip) y descomprímela en una ruta fija, p. ej. `C:\Herramientas\LibreHardwareMonitor`. Alternativa con winget:

   ```powershell
   winget install LibreHardwareMonitor.LibreHardwareMonitor
   ```

2. Ejecuta `LibreHardwareMonitor.exe` **como administrador** (lo necesita para cargar su driver y leer los registros de la CPU y el SMART de los discos).
3. Menú **Options**:
   - **Remote Web Server → Run**: arranca el servidor web. Puerto por defecto **8085** (se cambia en *Remote Web Server → Port*). El widget lee `http://localhost:8085/data.json`.
   - **Run On Windows Startup**: LHM crea una tarea programada que lo arranca con privilegios elevados al iniciar sesión (sin preguntar por UAC cada vez).
   - **Start Minimized** y **Minimize To Tray**: para que no estorbe en pantalla.
4. Si Windows pregunta por el **Firewall**, puedes permitir solo **redes privadas**; el widget accede por `localhost`, que no atraviesa el firewall, así que también puedes denegarlo.

### Paso 3: ejecutar el instalador del widget

Abre **PowerShell** (no hace falta administrador) en la carpeta `widget_temps` y ejecuta:

```powershell
powershell -ExecutionPolicy Bypass -File .\instalar_windows.ps1
```

- `-ExecutionPolicy Bypass`: permite ejecutar este script concreto aunque la política del sistema sea `Restricted`, sin cambiar la política global.
- `-File .\instalar_windows.ps1`: script a ejecutar.

Qué hace el script, paso a paso:

1. Busca `py` o `python` en el PATH. Si no lo encuentra, se detiene con un mensaje.
2. `python -m pip install --user --upgrade -r requirements.txt`: instala `psutil` solo para tu usuario (`--user`, sin permisos de administrador).
3. Calcula la ruta de `pythonw.exe` (el mismo Python pero **sin ventana negra de consola**).
4. Crea `WidgetTemps.lnk` en la carpeta *Inicio* del usuario con:
   - `TargetPath` = `pythonw.exe`
   - `Arguments` = ruta completa a `monitor_widget.py` (entre comillas, por si hay espacios)
   - `WorkingDirectory` = carpeta `widget_temps`
5. Lanza el widget en ese momento.

### Alternativa manual (sin script)

1. `Win + R` → `shell:startup` → Enter. Se abre la carpeta *Inicio*.
2. Botón derecho → Nuevo → Acceso directo → destino:

   ```
   "C:\Users\<usuario>\AppData\Local\Programs\Python\Python313\pythonw.exe" "C:\Herramientas\widgets\widget_temps\monitor_widget.py"
   ```

3. Nombre: `WidgetTemps`.

## 3.3 Linux (Ubuntu/Debian, Fedora, Arch)

```bash
cd ~/Herramientas/widgets/widget_temps
bash instalar_linux.sh
```

Qué hace `instalar_linux.sh` línea a línea:

| Paso | Comando | Explicación |
|---|---|---|
| 1 | `set -euo pipefail` | `-e` para en el primer error, `-u` error si se usa una variable sin definir, `-o pipefail` un fallo en una tubería cuenta como fallo. |
| 2 | `sudo apt-get install -y python3-tk python3-psutil lm-sensors` | `python3-tk` = interfaz gráfica; `python3-psutil` = uso CPU/RAM; `lm-sensors` = herramienta `sensors` para diagnóstico. En Fedora usa `dnf`, en Arch `pacman`. |
| 3 | `sudo modprobe drivetemp` | Carga el módulo del kernel que expone la temperatura de discos **SATA** en hwmon (los NVMe no lo necesitan). |
| 4 | `echo drivetemp \| sudo tee /etc/modules-load.d/drivetemp.conf` | Lo hace **persistente**: systemd-modules-load lo carga en cada arranque. |
| 5 | Crea `~/.config/autostart/widget-temps.desktop` | Estándar XDG Autostart, válido en GNOME, KDE Plasma, XFCE, Cinnamon, MATE. |
| 6 | `nohup python3 monitor_widget.py &` | Lo lanza ya, desligado de la terminal. |

Contenido del `.desktop` generado, directiva por directiva:

```ini
[Desktop Entry]
Type=Application                 # es un programa (no un enlace ni un directorio)
Name=Widget Temps                # nombre visible en "Aplicaciones al inicio"
Comment=Temperaturas de CPU, GPU, SSD y uso de RAM
Exec=/usr/bin/env python3 "/ruta/a/monitor_widget.py"   # comando a ejecutar
Path=/ruta/a/widget_temps        # directorio de trabajo
Terminal=false                   # no abrir terminal
X-GNOME-Autostart-enabled=true   # activado en GNOME
X-GNOME-Autostart-Delay=5        # espera 5 s a que el escritorio termine de cargar
```

**GPU NVIDIA en Linux**: necesitas el driver propietario (incluye `nvidia-smi`). Con `nouveau` la temperatura sale por hwmon si el kernel la expone.

## 3.4 Uso del widget

| Acción | Resultado |
|---|---|
| Arrastrar con botón izquierdo | Mueve el widget. La posición se guarda en `config.json` al soltar. |
| Botón derecho → **Siempre encima** | Activado: flota sobre todas las ventanas. Desactivado (por defecto): queda en el escritorio, detrás de las ventanas. |
| Botón derecho → **Bloquear posición** | Impide moverlo sin querer. |
| Botón derecho → **Opacidad** | 100 % a 50 %. |
| Botón derecho → **Abrir carpeta de configuración** | Abre la carpeta de `config.json`. |
| Botón derecho → **Salir** | Cierra el widget (volverá a arrancar en el próximo inicio de sesión). |

Si lo lanzas dos veces, la segunda copia se cierra sola (bloqueo de instancia única en el puerto local `127.0.0.1:47863`).

## 3.5 Parámetros de `config.json`

Se crea al mover el widget o cambiar una opción. Edítalo con el widget **cerrado**.

```json
{
  "x": 40,
  "y": 40,
  "intervalo_ms": 2000,
  "opacidad": 0.88,
  "siempre_encima": false,
  "bloqueado": false,
  "lhm_url": "http://localhost:8085/data.json",
  "umbrales": {
    "CPU":   {"aviso": 70, "critico": 85},
    "GPU":   {"aviso": 70, "critico": 83},
    "DISCO": {"aviso": 55, "critico": 70},
    "uso":   {"aviso": 75, "critico": 90}
  }
}
```

| Parámetro | Significado |
|---|---|
| `x`, `y` | Posición en píxeles desde la esquina superior izquierda de la pantalla. |
| `intervalo_ms` | Milisegundos entre lecturas. 2000 = 2 s. No bajes de 1000: cada lectura lanza `nvidia-smi`. |
| `opacidad` | De 0.3 a 1.0. |
| `siempre_encima` | `true` / `false`. |
| `bloqueado` | `true` / `false`. |
| `lhm_url` | Solo Windows. Cámbialo si pusiste otro puerto en LHM. |
| `umbrales.<grupo>.aviso` | A partir de este valor el dato se pinta amarillo. |
| `umbrales.<grupo>.critico` | A partir de este valor se pinta rojo. `uso` se aplica a CPU uso, GPU uso y RAM (en %). |

Umbrales orientativos: CPU de escritorio hasta ~85 °C en carga es normal (Ryzen 7000 y algunos Intel trabajan a 90-95 °C por diseño); GPU hasta ~83 °C; NVMe empieza a reducir velocidad (*thermal throttling*) en torno a 70-80 °C; HDD mecánicos idealmente por debajo de 50 °C.

# 4. Verificación y pruebas de funcionamiento

## 4.1 Diagnóstico de sensores (ambos sistemas)

```bash
python3 sensores.py        # Linux
python  sensores.py        # Windows
```

Salida esperada (ejemplo):

```
CPU    CPU                              52.0 °C
CPU    CPU uso                           7.3 %
GPU    GPU                              47.0 °C  (NVIDIA GeForce RTX 4070)
GPU    GPU uso                           3.0 %
RAM    RAM                              41.0 %  (6.5 / 16.0 GB)
DISCO  nvme0 Samsung SSD 980 1TB        41.9 °C
```

Si falta una línea, la sección 5 dice por qué.

## 4.2 Pruebas automáticas

```bash
python3 -m unittest discover -s tests -v
```

Deben salir 7 pruebas **OK**. Prueban la lectura de hwmon, el JSON de LHM y la salida de `nvidia-smi` con datos simulados, sin depender de tu hardware.

## 4.3 Verificación en Windows

```powershell
# ¿Responde LibreHardwareMonitor?
Invoke-RestMethod http://localhost:8085/data.json | Select-Object -ExpandProperty Children

# ¿Está el puerto 8085 escuchando?
Get-NetTCPConnection -LocalPort 8085 -State Listen

# ¿Existe el acceso directo de inicio?
Test-Path "$([Environment]::GetFolderPath('Startup'))\WidgetTemps.lnk"

# ¿Está el widget en marcha?
Get-CimInstance Win32_Process -Filter "Name like 'python%'" |
  Where-Object CommandLine -like '*monitor_widget.py*' |
  Select-Object ProcessId, CommandLine

# GPU NVIDIA
nvidia-smi --query-gpu=name,temperature.gpu,utilization.gpu --format=csv
```

Comprobación de arranque: **Administrador de tareas → Aplicaciones de arranque**: deben aparecer `WidgetTemps` (o `pythonw`) y `LibreHardwareMonitor`, ambos *Habilitado*. Reinicia y comprueba que el widget aparece solo.

## 4.4 Verificación en Linux

```bash
# Sensores que ve el kernel (nombre del driver de cada hwmon)
grep -H . /sys/class/hwmon/hwmon*/name

# Lecturas en crudo (miligrados)
grep -H . /sys/class/hwmon/hwmon*/temp*_input

# Vista legible de lm-sensors
sensors

# ¿drivetemp cargado?
lsmod | grep drivetemp

# ¿Existe el autostart y es válido?
cat ~/.config/autostart/widget-temps.desktop
desktop-file-validate ~/.config/autostart/widget-temps.desktop

# ¿Está el widget en marcha?
pgrep -af monitor_widget.py

# GPU NVIDIA
nvidia-smi --query-gpu=name,temperature.gpu,utilization.gpu --format=csv
```

Comprobación de arranque: cierra sesión, vuelve a entrar y el widget debe aparecer en unos 5 segundos. En GNOME también puedes verlo en **Ajustes → Aplicaciones → Inicio** (o en la app *Retoques/Tweaks*). En KDE: **Preferencias del sistema → Arranque y apagado → Autoarranque**.

# 5. Errores comunes y troubleshooting

## 5.1 Errores típicos de despliegue

| Síntoma | Causa | Solución |
|---|---|---|
| Windows: aviso amarillo *LibreHardwareMonitor no responde* | LHM cerrado, sin **Remote Web Server → Run**, u otro puerto. | Abrir LHM como admin, activar el servidor web, comprobar el puerto con `Get-NetTCPConnection -LocalPort 8085`. Ajustar `lhm_url`. |
| Windows: LHM funciona pero la CPU no sale o marca 0 | LHM sin privilegios de administrador; o antivirus bloqueando su driver (WinRing0/PawnIO). | Ejecutar como admin; activar *Run On Windows Startup* (usa tarea elevada). Añadir exclusión en el antivirus si lo bloquea. |
| Windows: aparece y desaparece una ventana negra | El acceso directo usa `python.exe` en vez de `pythonw.exe`. | Volver a ejecutar `instalar_windows.ps1` o corregir el destino del `.lnk`. |
| `python` no se reconoce como comando | Python no está en el PATH, o solo existe el alias de Microsoft Store. | Reinstalar marcando *Add to PATH*, o usar `py`. Desactivar alias en *Configuración → Aplicaciones → Alias de ejecución*. |
| `No module named tkinter` | Linux: falta `python3-tk`. Windows: se desmarcó *tcl/tk* al instalar Python. | `sudo apt install python3-tk` / reinstalar Python con tcl/tk. |
| Aviso *Falta psutil* | No se instaló la dependencia en **el mismo Python** que ejecuta el widget. | `python -m pip install psutil` (Windows) / `sudo apt install python3-psutil` (Linux). |
| `running scripts is disabled on this system` | Política de ejecución de PowerShell. | Usar `powershell -ExecutionPolicy Bypass -File .\instalar_windows.ps1`. |
| Linux: `error: externally-managed-environment` con pip | PEP 668 en Debian 12 / Ubuntu 23.04+. | Usar los paquetes de la distro (`python3-psutil`), que es lo que hace el instalador. |
| Linux: SSD SATA sin temperatura | Módulo `drivetemp` no cargado o kernel < 5.6. | `sudo modprobe drivetemp`, comprobar con `lsmod`. Algunos adaptadores USB-SATA no pasan la temperatura. |
| Linux: CPU sin temperatura (VM) | Las máquinas virtuales no exponen sensores reales. | Normal: el widget mostrará uso de CPU y RAM pero no temperaturas. |
| GPU NVIDIA sin datos | Driver propietario no instalado o `nvidia-smi` fuera del PATH. | `nvidia-smi` en consola debe funcionar. En Linux, instalar el driver propietario. |
| El widget no arranca al iniciar sesión | Carpeta movida o renombrada después de instalar. | Volver a ejecutar el instalador desde la nueva ruta. |
| El widget no aparece en pantalla | Quedó fuera de la pantalla (monitor desconectado). | El programa lo recoloca dentro de la pantalla al arrancar; si no, borra `x` e `y` de `config.json`. |
| Desaparece al pulsar Win + D | Comportamiento de Windows con ventanas normales. | Activar *Siempre encima*, o hacer clic en cualquier ventana para recuperarlo. |
| Linux Wayland: no se puede mover o sale en otra posición | Wayland limita que las apps posicionen sus ventanas. tkinter corre sobre XWayland. | Funciona en la mayoría de casos; si da problemas, iniciar sesión en "Ubuntu on Xorg" / "Plasma (X11)". |

## 5.2 Errores típicos de examen (conceptos)

- Confundir **miligrados** con grados: `temp1_input = 52000` son **52 °C**, no 52000.
- Pensar que `/sys` es un disco: es un **sistema de ficheros virtual** (sysfs) que el kernel genera en memoria; no se edita con editores ni se respalda.
- `~/.config/autostart` es **por usuario** y se ejecuta al **iniciar sesión gráfica**, no al arrancar el sistema. Para servicios sin interfaz se usaría **systemd** (`/etc/systemd/system/*.service`), que no sirve para ventanas gráficas.
- En Windows, la carpeta *Inicio* (`shell:startup`) es por usuario; `shell:common startup` (`C:\ProgramData\Microsoft\Windows\Start Menu\Programs\StartUp`) es para todos los usuarios y requiere administrador.
- Un programa en *Inicio* **no** se ejecuta elevado aunque el usuario sea administrador (UAC). Por eso LHM usa una **tarea programada** con "privilegios más altos" en lugar del acceso directo.
- `localhost` no pasa por el firewall de Windows para conexiones desde la misma máquina: si el widget falla, el problema casi nunca es el firewall sino que LHM no esté sirviendo.

## 5.3 Desinstalar

```powershell
powershell -ExecutionPolicy Bypass -File .\desinstalar_windows.ps1
```

```bash
bash desinstalar_linux.sh
```

Para borrar también la configuración: `%APPDATA%\WidgetTemps` en Windows y `~/.config/widget-temps` en Linux.
