# WIDGETS

## widget_temps: monitor de temperaturas en el escritorio

Widget estilo **cyberpunk** (neón cian/magenta, barras segmentadas, líneas CRT), sin bordes y semitransparente, que arranca con el sistema y muestra cada 3 s:

- Temperatura y uso de la **CPU**
- Temperatura y uso de la **GPU** (NVIDIA vía NVML, AMD vía hwmon o LibreHardwareMonitor)
- Uso de **RAM** (GB usados / total y %)
- Temperatura de cada **SSD/HDD** (NVMe y SATA)

Consumo mínimo: un solo Canvas que solo repinta lo que cambia, sin animaciones, prioridad baja y sin lanzar procesos en cada lectura (≈0,03 % de CPU y 33 MB de RAM).

Funciona en **Windows 10/11** (requiere LibreHardwareMonitor con el servidor web activo) y **Linux** (lee `/sys/class/hwmon`).

![captura](docs/captura_widget.png)

### Instalación rápida

Windows (PowerShell, dentro de `widget_temps`):

```powershell
powershell -ExecutionPolicy Bypass -File .\instalar_windows.ps1
```

Linux:

```bash
bash widget_temps/instalar_linux.sh
```

Diagnóstico de sensores: `python widget_temps/sensores.py`

Guía completa (concepto, rutas, paso a paso, verificación y troubleshooting):
[Markdown](docs/GUIA_WIDGET_TEMPS.md) · [PDF](docs/GUIA_WIDGET_TEMPS.pdf) · [ODT](docs/GUIA_WIDGET_TEMPS.odt)

## bloqueador_youtube: YouTube sin anuncios en Android

**Neon Block** es una app para Android 9 o superior que abre YouTube y quita los anuncios, con un interruptor para encenderlo o apagarlo. No usa VPN, así que convive con Tailscale. En la app oficial de YouTube salta y silencia los anuncios mediante el servicio de accesibilidad, pero no los elimina. En las demás apps y webs bloquea con el DNS privado de Android.

- App: [`bloqueador_youtube/NeonBlock.apk`](bloqueador_youtube/NeonBlock.apk)
- Guía: [`docs/GUIA_NEON_BLOCK.md`](docs/GUIA_NEON_BLOCK.md) (también en PDF y ODT)
- Compilar: `bash bloqueador_youtube/compilar.sh`
