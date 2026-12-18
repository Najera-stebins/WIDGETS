---
title: Widget de escritorio de temperaturas (CPU, GPU, SSD) y uso de RAM
subtitle: Guía de instalación, arranque automático y troubleshooting (Windows y Linux)
lang: es-ES
---

![Widget con tema cyberpunk (datos de ejemplo)](captura_widget.png){width=50%}

# 1. Concepto general y analogía

## 1.1 Qué hace el widget

Es una pequeña ventana sin bordes, semitransparente y con **estética cyberpunk** (neón cian y magenta sobre negro, esquinas cortadas, barras segmentadas y líneas de monitor CRT) que se queda en el escritorio y cada 3 segundos muestra:

| Dato | Fuente en Linux | Fuente en Windows |
|---|---|---|
| Temperatura CPU | `/sys/class/hwmon` (driver `coretemp` Intel, `k10temp` AMD) | LibreHardwareMonitor |
| Uso de CPU (%) | `psutil` | `psutil` |
| Temperatura GPU | NVML (NVIDIA) o `amdgpu` en hwmon (AMD) | LibreHardwareMonitor; NVML como respaldo |
| Uso de GPU (%) | NVML (solo NVIDIA) | LibreHardwareMonitor; NVML como respaldo |
| Uso de RAM | `psutil` | `psutil` |
| Temperatura de cada SSD/HDD | hwmon `nvme` (NVMe) y `drivetemp` (SATA) | LibreHardwareMonitor |

Cada valor se pinta en **cian** (normal), **amarillo** (aviso) o **magenta** (crítico) según unos umbrales configurables, con una barra de 24 segmentos debajo. NVML es la librería del propio driver NVIDIA (`nvml.dll` / `libnvidia-ml.so`); `nvidia-smi` solo se usa si NVML no está disponible.

## 1.2 Analogía: el cuadro de mandos del coche

Piensa en el PC como un coche:

- Los **sensores** de hardware son los termómetros que el fabricante ya ha soldado en el motor (CPU), en el turbo (GPU) y en el depósito (discos). Están ahí siempre, pero no tienen pantalla.
- El **kernel / driver** es el cableado que lleva esas lecturas hasta el salpicadero. En Linux ese cableado ya viene de serie (`/sys/class/hwmon`). En Windows **no**: Windows no ofrece las temperaturas de CPU ni de discos a programas normales, por eso necesitamos instalar un "cableado extra": **LibreHardwareMonitor** (LHM), que carga un driver y publica todo en una mini web local (`http://localhost:8085/data.json`).
- El **widget** es la pantallita del salpicadero: no mide nada por sí mismo, solo **lee** al cableado y lo dibuja.
- El **arranque automático** es como que el salpicadero se encienda solo al girar la llave: en Windows es un acceso directo en la carpeta *Inicio*; en Linux un fichero `.desktop` en `~/.config/autostart`.

## 1.3 Arquitectura

```
monitor_widget.py  (interfaz tkinter: un solo Canvas, cada 3 s)
        |
        v
sensores.py  --->  psutil ............... uso CPU y RAM
             --->  NVML (ctypes) ........ temp y uso GPU NVIDIA (nvidia-smi de respaldo)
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
| `widget_temps/instalar_lhm_windows.ps1` | Crea la tarea programada que arranca LibreHardwareMonitor elevado al iniciar sesión, sin aviso de UAC. Se ejecuta como administrador. |
| `widget_temps/instalar_linux.sh` | Instala paquetes, carga `drivetemp`, crea el autostart y lanza el widget. |
| `widget_temps/desinstalar_linux.sh` | Borra el autostart y cierra el widget. |
| `widget_temps/tests/test_sensores.py` | Pruebas con sensores simulados. |

## 2.2 Rutas del sistema que se crean o se leen

**Windows**

| Ruta absoluta | Qué es |
|---|---|
| `C:\Users\<usuario>\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup\WidgetTemps.lnk` | Acceso directo de arranque (equivale a `shell:startup`). |
| `C:\Users\<usuario>\AppData\Roaming\WidgetTemps\config.json` | Configuración: posición, opacidad, umbrales... (`%APPDATA%\WidgetTemps`). |
| `C:\Windows\System32\nvml.dll` | Librería del driver NVIDIA que usa el widget para leer la GPU (vía de bajo consumo). |
| `C:\Windows\System32\nvidia-smi.exe` | Herramienta del driver NVIDIA, solo de respaldo si falta `nvml.dll`. |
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
   - **Run On Windows Startup**: LHM crea una tarea programada que lo arranca con privilegios elevados al iniciar sesión (sin preguntar por UAC cada vez). Alternativa por script, que además quita el límite de 72 h que Windows pone por defecto a las tareas:

     ```powershell
     Start-Process powershell -Verb RunAs -ArgumentList '-ExecutionPolicy Bypass -File D:\widgets\widget_temps\instalar_lhm_windows.ps1'
     ```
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

## 3.5 Apariencia cyberpunk y bajo consumo

**Analogía:** un cartel de neón encendido no gasta nada extra por estar quieto; solo cuesta cuando cambias una letra. El widget funciona así: dibuja el marco, las líneas CRT y los segmentos **una sola vez** y en cada lectura solo cambia los textos o segmentos cuyo valor ha variado. Si la CPU sigue a 58 °C, no se repinta nada.

Medidas aplicadas para que casi no consuma:

| Medida | Ahorro |
|---|---|
| Toda la interfaz es **un único Canvas** en lugar de decenas de etiquetas y barras | Menos objetos gráficos y repintados más pequeños. |
| Solo se modifica lo que cambia (texto, color o número de segmentos) | Con valores estables el coste de dibujo es prácticamente cero. |
| **Sin animaciones**: el punto verde de latido cambia una vez por lectura | No hay temporizadores extra despertando la CPU. |
| GPU NVIDIA por **NVML** (llamadas a la librería del driver) en vez de lanzar `nvidia-smi` | Lanzar un proceso en cada lectura cuesta decenas de milisegundos de CPU en Windows; NVML son microsegundos. |
| En Windows, si LibreHardwareMonitor ya da la GPU, no se consulta NVML | Una sola fuente de datos por lectura. |
| En Linux, los sensores de `/sys` se buscan una vez por minuto y entre medias solo se leen los ficheros ya localizados | Sin recorrer carpetas en cada ciclo. |
| Intervalo por defecto **3 s** | Un tercio menos de lecturas que con 1 s. |
| Proceso con **prioridad baja** (por debajo de lo normal en Windows, `nice 10` en Linux) | Nunca compite con un juego o programa en primer plano. |

Medido en el entorno de pruebas durante 60 s: **0,03 % de CPU** y **33 MB de RAM** (la mayor parte es el propio intérprete Python y Tk).

**El que más consume es LibreHardwareMonitor**, no el widget. Para reducirlo:

- En LHM, desmarca en su menú el hardware que no necesitas (placa base, red, controladores, batería, fuente...). Cada componente desmarcado es un sensor menos que sondear.
- Si tu versión de LHM tiene la opción **Options → Update Interval**, súbela a 2 o 3 s para que coincida con el widget.
- No abras la ventana de LHM: minimizado en la bandeja no dibuja gráficas.

## 3.6 Parámetros de `config.json`

Se crea al mover el widget o cambiar una opción. Edítalo con el widget **cerrado**.

```json
{
  "x": 40,
  "y": 40,
  "intervalo_ms": 3000,
  "opacidad": 0.9,
  "siempre_encima": false,
  "bloqueado": false,
  "prioridad_baja": true,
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
| `intervalo_ms` | Milisegundos entre lecturas. 3000 = 3 s. Mínimo 1000. Más alto = menos consumo. |
| `opacidad` | De 0.3 a 1.0. |
| `siempre_encima` | `true` / `false`. |
| `bloqueado` | `true` / `false`. |
| `prioridad_baja` | `true` (recomendado): el proceso corre con prioridad baja. |
| `lhm_url` | Solo Windows. Cámbialo si pusiste otro puerto en LHM. |
| `umbrales.<grupo>.aviso` | A partir de este valor el dato se pinta amarillo. |
| `umbrales.<grupo>.critico` | A partir de este valor se pinta magenta. `uso` se aplica a CPU uso, GPU uso y RAM (en %). |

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
RAM    RAM                              41.0 %  (6.5/16G)
DISCO  nvme0 Samsung SSD 980 1TB        41.9 °C
Fuente GPU NVIDIA: NVML
```

La última línea indica `Fuente GPU NVIDIA: NVML` cuando se usa la vía de bajo consumo. Si falta una línea, la sección 5 dice por qué.

## 4.2 Pruebas automáticas

```bash
python3 -m unittest discover -s tests -v
```

Deben salir 9 pruebas **OK** (en Windows, 3 aparecen como omitidas, *skipped*: simulan `/sys` de Linux con enlaces simbólicos, que Windows no permite sin el modo desarrollador). Prueban la lectura y la caché de hwmon, el JSON de LHM (temperaturas y carga de GPU), NVML simulado y la salida de `nvidia-smi`, sin depender de tu hardware.

## 4.3 Verificación en Windows

```powershell
# ¿Responde LibreHardwareMonitor?
Invoke-RestMethod http://localhost:8085/data.json | Select-Object -ExpandProperty Children

# ¿Está el puerto 8085 escuchando?
Get-NetTCPConnection -LocalPort 8085 -State Listen

# Consumo del widget: CPU acumulada (s), RAM (MB) y prioridad
Get-Process pythonw | Select-Object Id, CPU,
  @{n='RAM_MB';e={[math]::Round($_.WorkingSet64/1MB,1)}}, PriorityClass

# Consumo de LibreHardwareMonitor
Get-Process LibreHardwareMonitor | Select-Object Id, CPU,
  @{n='RAM_MB';e={[math]::Round($_.WorkingSet64/1MB,1)}}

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

# ¿Está el widget en marcha? ¿Cuánto consume? (NI = 10 es prioridad baja)
pgrep -af monitor_widget.py
ps -o pid,ni,%cpu,rss,cmd -C python3 | grep monitor_widget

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
| El instalador dice que no encuentra Python, o abre la Microsoft Store | El `python` del PATH es el acceso directo vacío de la tienda (`WindowsApps\python.exe`, 0 bytes). | El instalador ya lo ignora y busca en `%LOCALAPPDATA%\Programs\Python`. Instala Python con `winget install Python.Python.3.12`. |
| `python` no se reconoce como comando | Python no está en el PATH, o solo existe el alias de Microsoft Store. | Reinstalar marcando *Add to PATH*, o usar `py`. Desactivar alias en *Configuración → Aplicaciones → Alias de ejecución*. |
| `No module named tkinter` | Linux: falta `python3-tk`. Windows: se desmarcó *tcl/tk* al instalar Python. | `sudo apt install python3-tk` / reinstalar Python con tcl/tk. |
| Aviso *Falta psutil* | No se instaló la dependencia en **el mismo Python** que ejecuta el widget. | `python -m pip install psutil` (Windows) / `sudo apt install python3-psutil` (Linux). |
| `running scripts is disabled on this system` | Política de ejecución de PowerShell. | Usar `powershell -ExecutionPolicy Bypass -File .\instalar_windows.ps1`. |
| Linux: `error: externally-managed-environment` con pip | PEP 668 en Debian 12 / Ubuntu 23.04+. | Usar los paquetes de la distro (`python3-psutil`), que es lo que hace el instalador. |
| Linux: SSD SATA sin temperatura | Módulo `drivetemp` no cargado o kernel < 5.6. | `sudo modprobe drivetemp`, comprobar con `lsmod`. Algunos adaptadores USB-SATA no pasan la temperatura. |
| Linux: CPU sin temperatura (VM) | Las máquinas virtuales no exponen sensores reales. | Normal: el widget mostrará uso de CPU y RAM pero no temperaturas. |
| GPU NVIDIA sin datos | Driver propietario no instalado o `nvidia-smi` fuera del PATH. | `nvidia-smi` en consola debe funcionar. En Linux, instalar el driver propietario. |
| El widget no arranca al iniciar sesión | Carpeta movida o renombrada después de instalar. | Volver a ejecutar el instalador desde la nueva ruta. |
| `Fuente GPU NVIDIA: nvidia-smi` en lugar de NVML | No se encuentra `nvml.dll` / `libnvidia-ml.so` (driver antiguo o instalación parcial). | Funciona igual, pero gasta algo más. Actualiza el driver NVIDIA. |
| Los textos no salen con letra monoespaciada | Falta la fuente Consolas (Windows) o DejaVu Sans Mono (Linux). | Windows la trae de serie; en Linux `sudo apt install fonts-dejavu-core`. |
| LHM consume mucho | Sondea todo el hardware cada segundo y con la ventana abierta dibuja gráficas. | Desmarca el hardware que no usas, sube su intervalo y déjalo minimizado en la bandeja (sección 3.5). |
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
