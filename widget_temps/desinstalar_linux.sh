#!/usr/bin/env bash
# desinstalar_linux.sh - Quita el arranque automatico y cierra el widget.
DESKTOP="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/widget-temps.desktop"
rm -f "$DESKTOP" && echo "Eliminado: $DESKTOP"
pkill -f monitor_widget.py && echo "Widget cerrado." || echo "El widget no estaba en marcha."
