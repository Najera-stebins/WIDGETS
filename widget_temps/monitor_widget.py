"""
monitor_widget.py - Widget de escritorio con temperaturas de CPU, GPU, SSD y uso de RAM.

Uso:
    python monitor_widget.py          (Linux)
    pythonw monitor_widget.py         (Windows, sin ventana de consola)

Controles:
    - Arrastrar con el boton izquierdo: mover el widget (la posicion se guarda).
    - Boton derecho: menu (siempre encima, bloquear posicion, opacidad, salir).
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
    "intervalo_ms": 2000,       # cada cuanto se refrescan los datos
    "opacidad": 0.88,           # 0.3 = casi transparente, 1.0 = opaco
    "siempre_encima": False,    # False = se queda "en el escritorio", detras de las ventanas
    "bloqueado": False,         # True = no se puede arrastrar
    "lhm_url": "http://localhost:8085/data.json",
    # Umbrales de color (°C): verde < aviso <= amarillo < critico <= rojo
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


# ----------------------------------------------------------------------------
# Interfaz
# ----------------------------------------------------------------------------

FONDO = "#15171c"
FONDO_BARRA = "#2a2e37"
TEXTO = "#e6e6e6"
TEXTO_SUAVE = "#8a909c"
VERDE, AMARILLO, ROJO = "#4caf50", "#f2b632", "#e5484d"
# Simbolos del juego WGL4: presentes en Segoe UI (Windows) y DejaVu (Linux)
ICONOS = {"CPU": "\u25a0", "GPU": "\u25c6", "RAM": "\u2261", "DISCO": "\u25cf"}
ANCHO = 260


class Widget:
    def __init__(self):
        self.cfg = cargar_config()
        self.raiz = tk.Tk()
        self.raiz.title("Widget Temps")
        self.raiz.overrideredirect(True)          # sin bordes ni barra de titulo
        self.raiz.configure(bg=FONDO)
        self.raiz.attributes("-alpha", self.cfg["opacidad"])
        self.raiz.attributes("-topmost", self.cfg["siempre_encima"])
        self._colocar(self.cfg["x"], self.cfg["y"])

        fuente = "Segoe UI" if sensores.ES_WINDOWS else "DejaVu Sans"
        self.f_titulo = (fuente, 9, "bold")
        self.f_nombre = (fuente, 9)
        self.f_valor = (fuente, 10, "bold")

        self.marco = tk.Frame(self.raiz, bg=FONDO, padx=12, pady=10)
        self.marco.pack(fill="both", expand=True)
        cab = tk.Frame(self.marco, bg=FONDO)
        cab.pack(fill="x", pady=(0, 6))
        tk.Label(cab, text="MONITOR DEL SISTEMA", font=self.f_titulo,
                 fg=TEXTO_SUAVE, bg=FONDO).pack(side="left")
        self.lbl_aviso = tk.Label(self.marco, text="", font=(fuente, 8),
                                  fg=AMARILLO, bg=FONDO, wraplength=ANCHO - 24,
                                  justify="left")
        self.cuerpo = tk.Frame(self.marco, bg=FONDO)
        self.cuerpo.pack(fill="x")

        self.filas = {}        # clave -> (lbl_valor, canvas_barra)
        self.claves = None     # para detectar cambios en los sensores

        self._crear_menu()
        for w in (self.raiz, self.marco, cab, self.cuerpo):
            self._enlazar_raton(w)

        if sensores.psutil:
            sensores.psutil.cpu_percent(interval=None)  # primera muestra de referencia
        self.raiz.after(300, self.actualizar)

    # --- posicion y raton -------------------------------------------------

    def _colocar(self, x, y):
        # Evita que el widget quede fuera de pantalla (p. ej. al quitar un monitor)
        self.raiz.update_idletasks()
        ancho_pant = self.raiz.winfo_screenwidth()
        alto_pant = self.raiz.winfo_screenheight()
        x = max(0, min(int(x), ancho_pant - 100))
        y = max(0, min(int(y), alto_pant - 60))
        self.raiz.geometry(f"+{x}+{y}")

    def _enlazar_raton(self, w):
        w.bind("<ButtonPress-1>", self._inicio_arrastre)
        w.bind("<B1-Motion>", self._arrastrar)
        w.bind("<ButtonRelease-1>", self._fin_arrastre)
        w.bind("<Button-3>", self._mostrar_menu)

    def _inicio_arrastre(self, e):
        self._dx = e.x_root - self.raiz.winfo_x()
        self._dy = e.y_root - self.raiz.winfo_y()

    def _arrastrar(self, e):
        if self.cfg["bloqueado"]:
            return
        self.raiz.geometry(f"+{e.x_root - self._dx}+{e.y_root - self._dy}")

    def _fin_arrastre(self, _e):
        if self.cfg["bloqueado"]:
            return
        self.cfg["x"], self.cfg["y"] = self.raiz.winfo_x(), self.raiz.winfo_y()
        guardar_config(self.cfg)

    # --- menu contextual --------------------------------------------------

    def _crear_menu(self):
        self.v_encima = tk.BooleanVar(value=self.cfg["siempre_encima"])
        self.v_bloq = tk.BooleanVar(value=self.cfg["bloqueado"])
        self.menu = tk.Menu(self.raiz, tearoff=0)
        self.menu.add_checkbutton(label="Siempre encima", variable=self.v_encima,
                                  command=self._cambiar_encima)
        self.menu.add_checkbutton(label="Bloquear posicion", variable=self.v_bloq,
                                  command=self._cambiar_bloqueo)
        sub = tk.Menu(self.menu, tearoff=0)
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

    # --- datos ------------------------------------------------------------

    def _color(self, lectura):
        if lectura["tipo"] == "uso":
            u = self.cfg["umbrales"]["uso"]
        else:
            u = self.cfg["umbrales"].get(lectura["grupo"], self.cfg["umbrales"]["CPU"])
        v = lectura["valor"]
        if v >= u["critico"]:
            return ROJO
        if v >= u["aviso"]:
            return AMARILLO
        return VERDE

    def _reconstruir(self, lecturas):
        for hijo in self.cuerpo.winfo_children():
            hijo.destroy()
        self.filas.clear()
        grupo_anterior = None
        for l in lecturas:
            if grupo_anterior is not None and l["grupo"] != grupo_anterior:
                tk.Frame(self.cuerpo, bg=FONDO, height=4).pack(fill="x")
            grupo_anterior = l["grupo"]
            fila = tk.Frame(self.cuerpo, bg=FONDO)
            fila.pack(fill="x", pady=1)
            nombre = l["nombre"]
            if len(nombre) > 24:
                nombre = nombre[:23] + "\u2026"
            icono = ICONOS.get(l["grupo"], "")
            tk.Label(fila, text=f"{icono}  {nombre}", font=self.f_nombre, fg=TEXTO,
                     bg=FONDO, anchor="w").pack(side="left")
            lbl = tk.Label(fila, text="", font=self.f_valor, fg=TEXTO, bg=FONDO, anchor="e")
            lbl.pack(side="right")
            barra = tk.Canvas(self.cuerpo, height=4, bg=FONDO_BARRA,
                              highlightthickness=0, width=ANCHO - 24)
            barra.pack(fill="x", pady=(0, 3))
            for w in (fila, lbl, barra, *fila.winfo_children()):
                self._enlazar_raton(w)
            self.filas[self._clave(l)] = (lbl, barra)

    @staticmethod
    def _clave(l):
        return (l["grupo"], l["nombre"], l["tipo"])

    def actualizar(self):
        try:
            lecturas, avisos = sensores.leer_todo(self.cfg)
        except Exception as exc:  # nunca dejar morir el widget por un sensor raro
            lecturas, avisos = [], [f"Error leyendo sensores: {exc}"]

        claves = [self._clave(l) for l in lecturas]
        if claves != self.claves:
            self._reconstruir(lecturas)
            self.claves = claves

        for l in lecturas:
            lbl, barra = self.filas[self._clave(l)]
            color = self._color(l)
            if l["tipo"] == "temp":
                texto = f"{l['valor']:.0f} °C"
                fraccion = min(l["valor"] / 100.0, 1.0)
            else:
                texto = f"{l['valor']:.0f} %"
                if l.get("detalle") and l["grupo"] == "RAM":
                    texto = f"{l['detalle']}  {l['valor']:.0f} %"
                fraccion = min(l["valor"] / 100.0, 1.0)
            lbl.config(text=texto, fg=color)
            barra.delete("all")
            ancho = barra.winfo_width() or (ANCHO - 24)
            barra.create_rectangle(0, 0, int(ancho * fraccion), 4, fill=color, width=0)

        if avisos:
            self.lbl_aviso.config(text="\n".join(avisos))
            self.lbl_aviso.pack(fill="x", pady=(6, 0))
        else:
            self.lbl_aviso.pack_forget()

        self.raiz.after(int(self.cfg["intervalo_ms"]), self.actualizar)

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
