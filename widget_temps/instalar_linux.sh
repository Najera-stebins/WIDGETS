#!/usr/bin/env bash
# instalar_linux.sh - Instala dependencias y hace que el widget arranque al iniciar sesion.
# Uso:  bash instalar_linux.sh
set -euo pipefail

CARPETA="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCRIPT="$CARPETA/monitor_widget.py"
AUTOSTART="${XDG_CONFIG_HOME:-$HOME/.config}/autostart"
DESKTOP="$AUTOSTART/widget-temps.desktop"

echo "==> Instalando paquetes del sistema (pide sudo)"
if command -v apt-get >/dev/null; then
    sudo apt-get install -y python3-tk python3-psutil lm-sensors
elif command -v dnf >/dev/null; then
    sudo dnf install -y python3-tkinter python3-psutil lm_sensors
elif command -v pacman >/dev/null; then
    sudo pacman -S --needed --noconfirm tk python-psutil lm_sensors
else
    echo "Gestor de paquetes no reconocido: instala tkinter, psutil y lm-sensors a mano."
fi

echo "==> Cargando el modulo drivetemp (temperatura de discos SATA)"
if sudo modprobe drivetemp 2>/dev/null; then
    echo drivetemp | sudo tee /etc/modules-load.d/drivetemp.conf >/dev/null
    echo "    drivetemp cargado y persistente en /etc/modules-load.d/drivetemp.conf"
else
    echo "    drivetemp no disponible en este kernel (los NVMe funcionan igual)."
fi

echo "==> Creando el lanzador de inicio: $DESKTOP"
mkdir -p "$AUTOSTART"
cat > "$DESKTOP" <<DESK
[Desktop Entry]
Type=Application
Name=Widget Temps
Comment=Temperaturas de CPU, GPU, SSD y uso de RAM
Exec=/usr/bin/env python3 "$SCRIPT"
Path=$CARPETA
Terminal=false
X-GNOME-Autostart-enabled=true
X-GNOME-Autostart-Delay=5
DESK
chmod 644 "$DESKTOP"

echo "==> Lanzando el widget"
nohup /usr/bin/env python3 "$SCRIPT" >/dev/null 2>&1 &
echo "Listo. Diagnostico de sensores:  python3 \"$CARPETA/sensores.py\""
