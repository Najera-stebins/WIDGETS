"""
sensores.py - Lectura de sensores de hardware para el widget de temperaturas.

Devuelve una lista de "lecturas" con este formato:
    {"grupo": "CPU", "nombre": "CPU", "tipo": "temp", "valor": 54.0}
    {"grupo": "RAM", "nombre": "RAM", "tipo": "uso", "valor": 41.2,
     "detalle": "6.5 / 16.0 GB"}

Fuentes de datos segun el sistema operativo:
  - Comun:   psutil (uso de CPU y RAM) y nvidia-smi (GPU NVIDIA).
  - Linux:   /sys/class/hwmon (coretemp, k10temp, amdgpu, nvme, drivetemp...).
  - Windows: LibreHardwareMonitor con su servidor web activo
             (http://localhost:8085/data.json), porque Windows no expone
             las temperaturas de CPU ni de discos sin un driver de terceros.
"""

import glob
import json
import os
import re
import shutil
import subprocess
import sys
import urllib.request

try:
    import psutil
except ImportError:  # el widget sigue funcionando, solo sin uso de CPU/RAM
    psutil = None

ES_WINDOWS = sys.platform.startswith("win")

# ----------------------------------------------------------------------------
# Utilidades
# ----------------------------------------------------------------------------

_NUMERO = re.compile(r"-?\d+(?:[.,]\d+)?")


def numero_de_texto(texto):
    """Convierte '45,5 °C' o '45.5 °C' en 45.5. Devuelve None si no hay numero."""
    if texto is None:
        return None
    m = _NUMERO.search(str(texto))
    if not m:
        return None
    return float(m.group(0).replace(",", "."))


def _leer(ruta):
    try:
        with open(ruta, "r", encoding="utf-8", errors="replace") as f:
            return f.read().strip()
    except OSError:
        return None


def _temp_valida(t):
    # Descarta lecturas absurdas (sensores desconectados devuelven -127, 0, 255...)
    return t is not None and 1.0 < t < 125.0


# ----------------------------------------------------------------------------
# Uso de CPU y RAM (psutil, ambos sistemas)
# ----------------------------------------------------------------------------

def leer_uso_cpu_ram():
    lecturas = []
    if psutil is None:
        return lecturas
    # interval=None: compara con la llamada anterior, no bloquea la interfaz
    lecturas.append({"grupo": "CPU", "nombre": "CPU uso", "tipo": "uso",
                     "valor": psutil.cpu_percent(interval=None)})
    mem = psutil.virtual_memory()
    gb = 1024 ** 3
    lecturas.append({"grupo": "RAM", "nombre": "RAM", "tipo": "uso",
                     "valor": mem.percent,
                     "detalle": f"{mem.used / gb:.1f} / {mem.total / gb:.1f} GB"})
    return lecturas


# ----------------------------------------------------------------------------
# GPU NVIDIA (nvidia-smi, ambos sistemas)
# ----------------------------------------------------------------------------

def leer_nvidia_smi():
    exe = shutil.which("nvidia-smi")
    if not exe and ES_WINDOWS:
        posible = r"C:\Windows\System32\nvidia-smi.exe"
        exe = posible if os.path.exists(posible) else None
    if not exe:
        return []
    opciones = {}
    if ES_WINDOWS:
        opciones["creationflags"] = 0x08000000  # CREATE_NO_WINDOW: sin consola parpadeando
    try:
        salida = subprocess.run(
            [exe, "--query-gpu=name,temperature.gpu,utilization.gpu",
             "--format=csv,noheader,nounits"],
            capture_output=True, text=True, timeout=3, **opciones).stdout
    except (OSError, subprocess.SubprocessError):
        return []
    return parsear_nvidia_smi(salida)


def parsear_nvidia_smi(salida):
    lecturas = []
    lineas = [l for l in salida.splitlines() if l.strip()]
    for i, linea in enumerate(lineas):
        partes = [p.strip() for p in linea.split(",")]
        if len(partes) < 3:
            continue
        nombre = "GPU" if len(lineas) == 1 else f"GPU {i}"
        temp = numero_de_texto(partes[1])
        uso = numero_de_texto(partes[2])
        if _temp_valida(temp):
            lecturas.append({"grupo": "GPU", "nombre": nombre, "tipo": "temp",
                             "valor": temp, "detalle": partes[0]})
        if uso is not None:
            lecturas.append({"grupo": "GPU", "nombre": f"{nombre} uso",
                             "tipo": "uso", "valor": uso})
    return lecturas


# ----------------------------------------------------------------------------
# Linux: /sys/class/hwmon
# ----------------------------------------------------------------------------

CPU_DRIVERS = ("coretemp", "k10temp", "zenpower", "cpu_thermal", "soc_thermal")
GPU_DRIVERS = ("amdgpu", "radeon", "nouveau")
DISCO_DRIVERS = ("nvme", "drivetemp")
# Etiqueta preferida por driver: la que mejor representa "la temperatura" del chip
PREFERIDA = {
    "coretemp": ("package id 0", "physical id 0"),
    "k10temp": ("tctl", "tdie"),
    "zenpower": ("tdie", "tctl"),
    "amdgpu": ("edge", "junction"),
    "nvme": ("composite",),
}


def _temps_de_hwmon(carpeta):
    """Devuelve lista de (etiqueta, grados) de un hwmon."""
    res = []
    for entrada in sorted(glob.glob(os.path.join(carpeta, "temp*_input"))):
        bruto = _leer(entrada)
        try:
            grados = int(bruto) / 1000.0
        except (TypeError, ValueError):
            continue
        etiqueta = _leer(entrada.replace("_input", "_label")) or \
            os.path.basename(entrada).replace("_input", "")
        res.append((etiqueta, grados))
    return res


def _elegir(driver, temps):
    preferidas = PREFERIDA.get(driver, ())
    for pref in preferidas:
        for etiqueta, grados in temps:
            if etiqueta.lower() == pref and _temp_valida(grados):
                return grados
    validas = [g for _, g in temps if _temp_valida(g)]
    return max(validas) if validas else None


def _nombre_disco(carpeta, driver):
    """Intenta devolver algo legible como 'nvme0 Samsung SSD 980' o 'sda'."""
    dispositivo = os.path.realpath(os.path.join(carpeta, "device"))
    if driver == "nvme":
        # hwmon cuelga de /sys/class/nvme/nvmeX  (o del PCI con un hijo nvme/nvmeX)
        nombre = os.path.basename(dispositivo)
        if not nombre.startswith("nvme"):
            hijos = glob.glob(os.path.join(dispositivo, "nvme", "nvme*"))
            if hijos:
                dispositivo = hijos[0]
                nombre = os.path.basename(dispositivo)
        modelo = _leer(os.path.join(dispositivo, "model"))
        return f"{nombre} {modelo}".strip() if modelo else nombre
    bloques = glob.glob(os.path.join(dispositivo, "block", "*"))
    nombre = os.path.basename(bloques[0]) if bloques else "disco"
    modelo = _leer(os.path.join(dispositivo, "model"))
    return f"{nombre} {modelo}".strip() if modelo else nombre


def leer_hwmon_linux(raiz="/sys/class/hwmon", hay_nvidia=False):
    lecturas = []
    cpu_cands, acpi = [], None
    for carpeta in sorted(glob.glob(os.path.join(raiz, "hwmon*"))):
        driver = (_leer(os.path.join(carpeta, "name")) or "").lower()
        temps = _temps_de_hwmon(carpeta)
        if not temps:
            continue
        valor = _elegir(driver, temps)
        if valor is None:
            continue
        if driver in CPU_DRIVERS:
            cpu_cands.append(valor)
        elif driver == "acpitz" and acpi is None:
            acpi = valor
        elif driver in GPU_DRIVERS:
            if driver == "nouveau" and hay_nvidia:
                continue  # nvidia-smi ya la cubre
            lecturas.append({"grupo": "GPU", "nombre": "GPU", "tipo": "temp",
                             "valor": valor, "detalle": driver})
        elif driver in DISCO_DRIVERS:
            lecturas.append({"grupo": "DISCO", "nombre": _nombre_disco(carpeta, driver),
                             "tipo": "temp", "valor": valor})
    if cpu_cands:
        cpu = max(cpu_cands)  # varios sockets / CCD: mostrar el mas caliente
    else:
        cpu = acpi  # ultimo recurso (portatiles sin coretemp accesible)
    if cpu is not None:
        lecturas.insert(0, {"grupo": "CPU", "nombre": "CPU", "tipo": "temp", "valor": cpu})
    # Si hay varias GPU no-NVIDIA, numerarlas
    gpus = [l for l in lecturas if l["grupo"] == "GPU"]
    if len(gpus) > 1:
        for i, g in enumerate(gpus):
            g["nombre"] = f"GPU {i}"
    return lecturas


# ----------------------------------------------------------------------------
# Windows: LibreHardwareMonitor (servidor web /data.json)
# ----------------------------------------------------------------------------

def _tipo_hardware(nodo):
    """Clasifica un nodo de hardware de LHM por su icono o su HardwareId."""
    img = (nodo.get("ImageURL") or "").lower()
    hid = (nodo.get("HardwareId") or "").lower()
    if not hid:
        for hijo in _recorrer(nodo):
            sid = (hijo.get("SensorId") or "").lower()
            if sid:
                hid = sid
                break
    clave = img + " " + hid
    if "cpu" in clave:
        return "CPU"
    if any(k in clave for k in ("nvidia", "ati.png", "amd.png", "gpu")):
        return "GPU"
    if any(k in clave for k in ("hdd", "nvme", "ssd", "storage", "/ata/")):
        return "DISCO"
    return None


def _recorrer(nodo):
    for hijo in nodo.get("Children", []) or []:
        yield hijo
        yield from _recorrer(hijo)


def _temps_lhm(nodo_hw):
    """Lista de (texto, grados) de las temperaturas de un hardware de LHM."""
    res = []
    for grupo in nodo_hw.get("Children", []) or []:
        es_grupo_temp = (grupo.get("Text", "").lower() in ("temperatures", "temperaturas")
                         or "temperature" in (grupo.get("ImageURL") or "").lower())
        if not es_grupo_temp:
            continue
        for sensor in grupo.get("Children", []) or []:
            g = numero_de_texto(sensor.get("Value"))
            if _temp_valida(g):
                res.append((sensor.get("Text", ""), g))
    return res


def _elegir_lhm(tipo, temps):
    orden = {
        "CPU": ("cpu package", "core (tctl/tdie)", "core (tctl)", "tdie", "core max", "core average"),
        "GPU": ("gpu core", "gpu hot spot"),
        "DISCO": ("composite temperature", "temperature", "temperature 1"),
    }.get(tipo, ())
    for pref in orden:
        for texto, g in temps:
            if texto.lower() == pref:
                return g
    return max(g for _, g in temps) if temps else None


def parsear_lhm(datos):
    lecturas = []
    # Raiz -> nodo del PC -> hardware
    pcs = datos.get("Children", []) or []
    hardware = []
    for pc in pcs:
        hardware.extend(pc.get("Children", []) or [])
    contador = {"GPU": 0}
    for hw in hardware:
        tipo = _tipo_hardware(hw)
        if tipo is None:
            continue
        temps = _temps_lhm(hw)
        valor = _elegir_lhm(tipo, temps)
        if valor is None:
            continue
        if tipo == "CPU":
            lecturas.append({"grupo": "CPU", "nombre": "CPU", "tipo": "temp",
                             "valor": valor, "detalle": hw.get("Text", "")})
        elif tipo == "GPU":
            contador["GPU"] += 1
            lecturas.append({"grupo": "GPU", "nombre": "GPU", "tipo": "temp",
                             "valor": valor, "detalle": hw.get("Text", "")})
        else:
            lecturas.append({"grupo": "DISCO", "nombre": hw.get("Text", "Disco"),
                             "tipo": "temp", "valor": valor})
    if contador["GPU"] > 1:
        i = 0
        for l in lecturas:
            if l["grupo"] == "GPU":
                l["nombre"] = f"GPU {i}"
                i += 1
    return lecturas


def leer_lhm(url, timeout=1.5):
    try:
        with urllib.request.urlopen(url, timeout=timeout) as r:
            return parsear_lhm(json.loads(r.read().decode("utf-8", errors="replace")))
    except (OSError, ValueError):
        return None  # None = LHM no responde (distinto de "sin sensores")


# ----------------------------------------------------------------------------
# Punto de entrada
# ----------------------------------------------------------------------------

def leer_todo(config):
    """Devuelve (lecturas, avisos). 'avisos' explica fuentes que fallan."""
    avisos = []
    nvidia = leer_nvidia_smi()

    if ES_WINDOWS:
        temps = leer_lhm(config.get("lhm_url", "http://localhost:8085/data.json"))
        if temps is None:
            temps = []
            avisos.append("LibreHardwareMonitor no responde (CPU/SSD sin temp)")
    else:
        temps = leer_hwmon_linux(hay_nvidia=bool(nvidia))

    # La GPU NVIDIA por nvidia-smi tiene prioridad sobre la de LHM/hwmon
    if nvidia:
        temps = [t for t in temps if t["grupo"] != "GPU"]

    uso = leer_uso_cpu_ram()
    if psutil is None:
        avisos.append("Falta psutil: pip install psutil")

    orden = {"CPU": 0, "GPU": 1, "RAM": 2, "DISCO": 3}
    todas = temps + nvidia + uso
    # orden estable: grupo, y dentro del grupo la temperatura antes que el uso
    todas.sort(key=lambda l: (orden.get(l["grupo"], 9), l["tipo"] != "temp"))
    return todas, avisos


if __name__ == "__main__":
    # Modo diagnostico: python sensores.py  -> imprime lo que detecta
    if psutil:
        psutil.cpu_percent(interval=None)
        import time
        time.sleep(0.5)
    lecturas, avisos = leer_todo({})
    for l in lecturas:
        unidad = "°C" if l["tipo"] == "temp" else "%"
        extra = f"  ({l['detalle']})" if l.get("detalle") else ""
        print(f"{l['grupo']:6} {l['nombre']:30} {l['valor']:6.1f} {unidad}{extra}")
    for a in avisos:
        print("AVISO:", a)
    if not lecturas:
        print("No se ha detectado ningun sensor.")
