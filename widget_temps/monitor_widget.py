"""
monitor_widget.py - Widget de escritorio estilo cyberpunk con temperaturas de
CPU, GPU, SSD y uso de RAM. Disenado para consumir lo minimo.

Uso:
    python monitor_widget.py          (Linux)
    pythonw monitor_widget.py         (Windows, sin ventana de consola)

Controles:
    - Arrastrar con el boton izquierdo: mover el widget (la posicion se guarda).
    - Boton derecho: menu (siempre encima, bloquear posicion, opacidad, salir).

Por que gasta tan poco:
    - Toda la interfaz es UN solo Canvas: los elementos se dibujan una vez y en
      cada ciclo solo se modifican los textos y segmentos cuyo valor ha cambiado.
      Si nada cambia, tkinter no repinta nada.
    - Sin animaciones: el unico "parpadeo" (el punto de latido) cambia una vez
      por lectura, no en un temporizador propio.
    - El proceso se ejecuta con prioridad baja para no competir con juegos o
      programas en primer plano.
"""

import json
import os
import sys
import tkinter as tk

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sensores  # noqa: E402

# ----------------------------------------------------------------------------
# Configuracion
# ----------------------------------------------------------------------------

if sensores.ES_WINDOWS:
    DIR_CONFIG = os.path.join(os.environ.get("APPDATA", os.path.expanduser("~")), "WidgetTemps")
else:
    DIR_CONFIG = os.path.join(os.environ.get("XDG_CONFIG_HOME",
                                             os.path.expanduser("~/.config")), "widget-temps")
FICHERO_CONFIG = os.path.join(DIR_CONFIG, "config.json")

CONFIG_DEFECTO = {
    "x": 40,                    # posicion en pantalla (pixeles desde la izquierda)
    "y": 40,                    # posicion en pantalla (pixeles desde arriba)
    "intervalo_ms": 3000,       # cada cuanto se refrescan los datos (mas alto = menos consumo)
    "opacidad": 0.9,            # 0.3 = casi transparente, 1.0 = opaco
    "siempre_encima": False,    # False = se queda "en el escritorio", detras de las ventanas
    "bloqueado": False,         # True = no se puede arrastrar
    "prioridad_baja": True,     # ejecuta el proceso con prioridad baja
    "lhm_url": "http://localhost:8085/data.json",
    # Umbrales de color (°C o %): normal < aviso <= amarillo < critico <= rojo
    "umbrales": {
        "CPU":   {"aviso": 70, "critico": 85},
        "GPU":   {"aviso": 70, "critico": 83},
        "DISCO": {"aviso": 55, "critico": 70},
        "uso":   {"aviso": 75, "critico": 90},
    },
}


def cargar_config():
    cfg = json.loads(json.dumps(CONFIG_DEFECTO))  # copia profunda
    try:
        with open(FICHERO_CONFIG, "r", encoding="utf-8") as f:
            usuario = json.load(f)
        umbrales = usuario.pop("umbrales", {})
        cfg.update(usuario)
        for k, v in umbrales.items():
            cfg["umbrales"].setdefault(k, {}).update(v)
    except (OSError, ValueError):
        pass
    return cfg


def guardar_config(cfg):
    try:
        os.makedirs(DIR_CONFIG, exist_ok=True)
        with open(FICHERO_CONFIG, "w", encoding="utf-8") as f:
            json.dump(cfg, f, indent=2, ensure_ascii=False)
    except OSError:
        pass


def bajar_prioridad():
    """Prioridad 'por debajo de lo normal' (Windows) o nice 10 (Linux)."""
    try:
        if sensores.psutil:
            p = sensores.psutil.Process()
            if sensores.ES_WINDOWS:
                p.nice(sensores.psutil.BELOW_NORMAL_PRIORITY_CLASS)
            else:
                p.nice(10)
    except Exception:
        pass


# ----------------------------------------------------------------------------
# Tema cyberpunk
# ----------------------------------------------------------------------------

FONDO = "#07070d"          # casi negro azulado
FONDO_PANEL = "#0b0b16"
SCANLINE = "#0d0d1a"       # lineas horizontales tenues tipo monitor CRT
CIAN = "#00f0ff"           # neon principal: valores normales y marco
CIAN_OSCURO = "#00515a"    # "halo" del marco y segmentos apagados con tinte
MAGENTA = "#ff2a6d"        # cabecera y estado critico
AMARILLO = "#fcee0a"       # estado de aviso
VERDE = "#05ffa1"          # latido / OK
SEG_APAGADO = "#16162a"
TEXTO_TENUE = "#5a6b8c"

ANCHO = 300
MARGEN = 14
ALTO_CAB = 34
ALTO_FILA = 30
HUECO_GRUPO = 6
ALTO_PIE = 24
SEGMENTOS = 24
CHAFLAN = 12               # esquinas cortadas en diagonal

ETIQUETAS = {"CPU": "CPU.TEMP", "CPU uso": "CPU.LOAD", "GPU": "GPU.TEMP",
             "GPU uso": "GPU.LOAD", "RAM": "MEM.USE"}


def _etiqueta(l):
    n = l["nombre"]
    if n in ETIQUETAS:
        return ETIQUETAS[n]
    if l["grupo"] == "GPU":  # "GPU 0", "GPU 1 uso"
        partes = n.split()
        return f"GPU{partes[1]}.{'LOAD' if n.endswith('uso') else 'TEMP'}"
    if l["grupo"] == "DISCO":
        return ("SSD." + n.upper().replace(" ", "_")[:22]).rstrip("_-")
    return n.upper()[:24]


class Widget:
    def __init__(self):
        self.cfg = cargar_config()
        if self.cfg.get("prioridad_baja", True):
            bajar_prioridad()

        self.raiz = tk.Tk()
        self.raiz.title("Widget Temps")
        self.raiz.overrideredirect(True)          # sin bordes ni barra de titulo
        self.raiz.configure(bg=FONDO)
        self.raiz.attributes("-alpha", self.cfg["opacidad"])
        self.raiz.attributes("-topmost", self.cfg["siempre_encima"])

        mono = "Consolas" if sensores.ES_WINDOWS else "DejaVu Sans Mono"
        self.f_cab = (mono, 10, "bold")
        self.f_etq = (mono, 8)
        self.f_val = (mono, 10, "bold")
        self.f_pie = (mono, 7)

        self.lienzo = tk.Canvas(self.raiz, width=ANCHO, height=100, bg=FONDO,
                                highlightthickness=0, bd=0)
        self.lienzo.pack()
        self.lienzo.bind("<ButtonPress-1>", self._inicio_arrastre)
        self.lienzo.bind("<B1-Motion>", self._arrastrar)
        self.lienzo.bind("<ButtonRelease-1>", self._fin_arrastre)
        self.lienzo.bind("<Button-3>", self._mostrar_menu)

        self.filas = {}      # clave -> dict(ids de canvas y ultimo estado pintado)
        self.claves = None
        self.latido = False
        self.id_latido = self.id_pie = None
        self.ultimo_pie = None

        self._crear_menu()
        self._colocar(self.cfg["x"], self.cfg["y"])
        if sensores.psutil:
            sensores.psutil.cpu_percent(interval=None)  # primera muestra de referencia
        self.raiz.after(300, self.actualizar)

    # --- posicion y raton -------------------------------------------------

    def _colocar(self, x, y):
        # Evita que el widget quede fuera de pantalla (p. ej. al quitar un monitor)
        ancho_pant = self.raiz.winfo_screenwidth()
        alto_pant = self.raiz.winfo_screenheight()
        x = max(0, min(int(x), ancho_pant - 100))
        y = max(0, min(int(y), alto_pant - 60))
        self.raiz.geometry(f"+{x}+{y}")

    def _inicio_arrastre(self, e):
        self._dx = e.x_root - self.raiz.winfo_x()
        self._dy = e.y_root - self.raiz.winfo_y()

    def _arrastrar(self, e):
        if not self.cfg["bloqueado"]:
            self.raiz.geometry(f"+{e.x_root - self._dx}+{e.y_root - self._dy}")

    def _fin_arrastre(self, _e):
        if not self.cfg["bloqueado"]:
            self.cfg["x"], self.cfg["y"] = self.raiz.winfo_x(), self.raiz.winfo_y()
            guardar_config(self.cfg)

    # --- menu contextual --------------------------------------------------

    def _crear_menu(self):
        estilo = dict(tearoff=0, bg=FONDO_PANEL, fg=CIAN, activebackground=MAGENTA,
                      activeforeground=FONDO, selectcolor=CIAN, bd=0,
                      font=self.f_etq)
        self.v_encima = tk.BooleanVar(value=self.cfg["siempre_encima"])
        self.v_bloq = tk.BooleanVar(value=self.cfg["bloqueado"])
        self.menu = tk.Menu(self.raiz, **estilo)
        self.menu.add_checkbutton(label="Siempre encima", variable=self.v_encima,
                                  command=self._cambiar_encima)
        self.menu.add_checkbutton(label="Bloquear posicion", variable=self.v_bloq,
                                  command=self._cambiar_bloqueo)
        sub = tk.Menu(self.menu, **estilo)
        for pct in (100, 90, 80, 70, 60, 50):
            sub.add_command(label=f"{pct} %",
                            command=lambda p=pct: self._cambiar_opacidad(p / 100))
        self.menu.add_cascade(label="Opacidad", menu=sub)
        self.menu.add_separator()
        self.menu.add_command(label="Abrir carpeta de configuracion", command=self._abrir_config)
        self.menu.add_command(label="Salir", command=self.raiz.destroy)

    def _mostrar_menu(self, e):
        self.menu.tk_popup(e.x_root, e.y_root)

    def _cambiar_encima(self):
        self.cfg["siempre_encima"] = self.v_encima.get()
        self.raiz.attributes("-topmost", self.cfg["siempre_encima"])
        guardar_config(self.cfg)

    def _cambiar_bloqueo(self):
        self.cfg["bloqueado"] = self.v_bloq.get()
        guardar_config(self.cfg)

    def _cambiar_opacidad(self, valor):
        self.cfg["opacidad"] = valor
        self.raiz.attributes("-alpha", valor)
        guardar_config(self.cfg)

    def _abrir_config(self):
        guardar_config(self.cfg)
        if sensores.ES_WINDOWS:
            os.startfile(DIR_CONFIG)  # noqa: (solo existe en Windows)
        else:
            os.system(f'xdg-open "{DIR_CONFIG}" >/dev/null 2>&1 &')

    # --- dibujo -----------------------------------------------------------

    def _color(self, l):
        u = self.cfg["umbrales"]["uso"] if l["tipo"] == "uso" else \
            self.cfg["umbrales"].get(l["grupo"], self.cfg["umbrales"]["CPU"])
        if l["valor"] >= u["critico"]:
            return MAGENTA
        if l["valor"] >= u["aviso"]:
            return AMARILLO
        return CIAN

    def _marco(self, alto):
        """Fondo, scanlines, marco de neon con esquinas cortadas y cabecera (estatico)."""
        c, a, ch = self.lienzo, ANCHO, CHAFLAN
        for y in range(0, alto, 3):
            c.create_line(0, y, a, y, fill=SCANLINE)
        forma = [ch, 1, a - 1, 1, a - 1, alto - ch, a - ch, alto - 1, 1, alto - 1, 1, ch]
        c.create_polygon(*forma, outline=CIAN_OSCURO, fill="", width=3)  # halo
        c.create_polygon(*forma, outline=CIAN, fill="", width=1)          # linea de neon
        # Detalles de las esquinas cortadas (acento magenta)
        c.create_line(1, ch + 10, 1, ch, ch, 1, ch + 10, 1, fill=MAGENTA, width=2)
        c.create_line(a - 1, alto - ch - 10, a - 1, alto - ch, a - ch, alto - 1,
                      a - ch - 10, alto - 1, fill=MAGENTA, width=2)
        # Cabecera
        c.create_rectangle(MARGEN, 11, MARGEN + 4, 23, fill=MAGENTA, width=0)
        c.create_text(MARGEN + 10, 17, text="SYS//MONITOR", anchor="w",
                      fill=MAGENTA, font=self.f_cab)
        c.create_text(a - MARGEN - 14, 17, text="ONLINE", anchor="e",
                      fill=TEXTO_TENUE, font=self.f_pie)
        self.id_latido = c.create_rectangle(a - MARGEN - 8, 14, a - MARGEN - 2, 20,
                                            fill=VERDE, width=0)
        c.create_line(MARGEN, ALTO_CAB - 4, a - MARGEN, ALTO_CAB - 4, fill=CIAN_OSCURO)
        c.create_line(MARGEN, ALTO_CAB - 4, MARGEN + 60, ALTO_CAB - 4, fill=CIAN, width=2)

    def _reconstruir(self, lecturas):
        """Solo se ejecuta al arrancar o si aparece/desaparece un sensor."""
        c = self.lienzo
        c.delete("all")
        self.filas.clear()
        grupos = len({l["grupo"] for l in lecturas})
        alto = ALTO_CAB + len(lecturas) * ALTO_FILA + max(0, grupos - 1) * HUECO_GRUPO + ALTO_PIE
        c.config(height=alto)
        self._marco(alto)

        ancho_seg = (ANCHO - 2 * MARGEN) / SEGMENTOS
        y = ALTO_CAB + 4
        grupo_ant = None
        for l in lecturas:
            if grupo_ant is not None and l["grupo"] != grupo_ant:
                y += HUECO_GRUPO
            grupo_ant = l["grupo"]
            c.create_text(MARGEN, y + 7, text=_etiqueta(l), anchor="w",
                          fill=TEXTO_TENUE, font=self.f_etq)
            id_val = c.create_text(ANCHO - MARGEN, y + 7, text="", anchor="e",
                                   fill=CIAN, font=self.f_val)
            segs = []
            for i in range(SEGMENTOS):
                x0 = MARGEN + i * ancho_seg
                segs.append(c.create_rectangle(x0, y + 17, x0 + ancho_seg - 2, y + 22,
                                               fill=SEG_APAGADO, width=0))
            self.filas[self._clave(l)] = {"val": id_val, "segs": segs,
                                          "texto": None, "color": None, "n": -1}
            y += ALTO_FILA

        c.create_line(MARGEN, alto - ALTO_PIE + 2, ANCHO - MARGEN, alto - ALTO_PIE + 2,
                      fill=CIAN_OSCURO, dash=(2, 3))
        self.id_pie = c.create_text(MARGEN, alto - ALTO_PIE / 2 + 2, text="", anchor="w",
                                    fill=TEXTO_TENUE, font=self.f_pie)
        self.ultimo_pie = None

    @staticmethod
    def _clave(l):
        return (l["grupo"], l["nombre"], l["tipo"])

    def _pintar_fila(self, fila, l):
        """Cambia SOLO lo que difiere de lo ya pintado."""
        c = self.lienzo
        color = self._color(l)
        if l["tipo"] == "temp":
            texto = f"{l['valor']:.0f}°C"
        elif l["grupo"] == "RAM" and l.get("detalle"):
            texto = f"{l['detalle']} {l['valor']:.0f}%"
        else:
            texto = f"{l['valor']:.0f}%"
        n = round(min(max(l["valor"], 0), 100) / 100 * SEGMENTOS)

        if texto != fila["texto"] or color != fila["color"]:
            c.itemconfigure(fila["val"], text=texto, fill=color)
        if n != fila["n"] or color != fila["color"]:
            for i, s in enumerate(fila["segs"]):
                c.itemconfigure(s, fill=color if i < n else SEG_APAGADO)
        fila.update(texto=texto, color=color, n=n)

    def actualizar(self):
        try:
            lecturas, avisos = sensores.leer_todo(self.cfg)
        except Exception as exc:  # nunca dejar morir el widget por un sensor raro
            lecturas, avisos = [], [f"ERR: {exc}"[:60]]

        claves = [self._clave(l) for l in lecturas]
        if claves != self.claves:
            self._reconstruir(lecturas)
            self.claves = claves

        for l in lecturas:
            self._pintar_fila(self.filas[self._clave(l)], l)

        pie = ("// " + " | ".join(avisos)) if avisos else "// STATUS: NOMINAL"
        if pie != self.ultimo_pie:
            self.lienzo.itemconfigure(self.id_pie, text=pie,
                                      fill=AMARILLO if avisos else TEXTO_TENUE)
            self.ultimo_pie = pie

        self.latido = not self.latido
        self.lienzo.itemconfigure(self.id_latido, fill=VERDE if self.latido else FONDO)

        self.raiz.after(max(1000, int(self.cfg["intervalo_ms"])), self.actualizar)

    def ejecutar(self):
        self.raiz.mainloop()


def instancia_unica():
    """Evita abrir dos widgets si se lanza dos veces (p. ej. autostart + a mano)."""
    import socket
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    try:
        s.bind(("127.0.0.1", 47863))
    except OSError:
        return None
    return s  # mantener la referencia viva mientras corre el programa


if __name__ == "__main__":
    candado = instancia_unica()
    if candado is None:
        sys.exit(0)
    Widget().ejecutar()
