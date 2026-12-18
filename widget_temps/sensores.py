"""
sensores.py - Lectura de sensores de hardware para el widget de temperaturas.

Devuelve una lista de "lecturas" con este formato:
    {"grupo": "CPU", "nombre": "CPU", "tipo": "temp", "valor": 54.0}
    {"grupo": "RAM", "nombre": "RAM", "tipo": "uso", "valor": 41.2,
     "detalle": "6.5 / 16.0 GB"}

Fuentes de datos segun el sistema operativo:
  - Comun:   psutil (uso de CPU y RAM) y NVML (GPU NVIDIA).
  - Linux:   /sys/class/hwmon (coretemp, k10temp, amdgpu, nvme, drivetemp...).
  - Windows: LibreHardwareMonitor con su servidor web activo
             (http://localhost:8085/data.json), porque Windows no expone
             las temperaturas de CPU ni de discos sin un driver de terceros.

Bajo consumo:
  - GPU NVIDIA por NVML (la libreria del driver, cargada una sola vez con
    ctypes) en lugar de lanzar el proceso nvidia-smi en cada lectura.
    nvidia-smi solo se usa si NVML no esta disponible.
  - En Windows, si LibreHardwareMonitor ya da la GPU, no se consulta NVML.
  - En Linux, la busqueda de sensores en /sys se hace una vez por minuto;
    entre medias solo se leen los ficheros ya localizados.
"""

import ctypes
import glob
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.request

psutil = None        # el widget sigue funcionando sin psutil, solo sin uso de CPU/RAM
ERROR_PSUTIL = None  # motivo real del fallo, para mostrarlo en el widget


def cargar_psutil():
    """Importa psutil; si falla guarda el motivo. Se reintenta en cada lectura,
    asi el widget se recupera solo si psutil se instala o se vuelve accesible."""
    global psutil, ERROR_PSUTIL
    if psutil is not None:
        return True
    try:
        import psutil as _psutil
        psutil = _psutil
        ERROR_PSUTIL = None
        psutil.cpu_percent(interval=None)  # primera muestra de referencia
        return True
    except Exception as exc:  # ImportError, DLL que no carga, etc.
        ERROR_PSUTIL = f"{type(exc).__name__}: {exc}"
        return False


cargar_psutil()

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
                     "detalle": f"{mem.used / gb:.1f}/{mem.total / gb:.0f}G"})
    return lecturas


# ----------------------------------------------------------------------------
# GPU NVIDIA: NVML (preferido) o nvidia-smi (respaldo)
# ----------------------------------------------------------------------------

def lecturas_gpu(gpus):
    """gpus: lista de (nombre_modelo, temp, uso) -> lecturas del widget."""
    lecturas = []
    for i, (modelo, temp, uso) in enumerate(gpus):
        nombre = "GPU" if len(gpus) == 1 else f"GPU {i}"
        if _temp_valida(temp):
            lecturas.append({"grupo": "GPU", "nombre": nombre, "tipo": "temp",
                             "valor": float(temp), "detalle": modelo})
        if uso is not None:
            lecturas.append({"grupo": "GPU", "nombre": f"{nombre} uso",
                             "tipo": "uso", "valor": float(uso)})
    return lecturas


class _Utilizacion(ctypes.Structure):
    _fields_ = [("gpu", ctypes.c_uint), ("memory", ctypes.c_uint)]


class NVML:
    """Acceso directo a la libreria del driver NVIDIA (nvml.dll / libnvidia-ml.so).

    Se carga una vez; cada lectura son 2 llamadas a funciones C por GPU,
    sin crear procesos: es lo mas barato que existe para leer una NVIDIA.
    """

    def __init__(self):
        self.lib = None
        self.handles = []
        self.nombres = []
        rutas = ([os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "System32", "nvml.dll"),
                  r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll", "nvml.dll"]
                 if ES_WINDOWS else ["libnvidia-ml.so.1", "libnvidia-ml.so"])
        for ruta in rutas:
            try:
                self.lib = ctypes.CDLL(ruta)
                break
            except OSError:
                continue
        if self.lib is None:
            return
        try:
            if self.lib.nvmlInit_v2() != 0:
                self.lib = None
                return
            n = ctypes.c_uint()
            self.lib.nvmlDeviceGetCount_v2(ctypes.byref(n))
            for i in range(n.value):
                h = ctypes.c_void_p()
                if self.lib.nvmlDeviceGetHandleByIndex_v2(i, ctypes.byref(h)) == 0:
                    buf = ctypes.create_string_buffer(96)
                    self.lib.nvmlDeviceGetName(h, buf, 96)
                    self.handles.append(h)
                    self.nombres.append(buf.value.decode(errors="replace"))
        except (AttributeError, OSError):
            self.lib = None

    @property
    def disponible(self):
        return self.lib is not None and bool(self.handles)

    def leer(self):
        gpus = []
        t = ctypes.c_uint()
        u = _Utilizacion()
        for h, nombre in zip(self.handles, self.nombres):
            temp = t.value if self.lib.nvmlDeviceGetTemperature(h, 0, ctypes.byref(t)) == 0 else None
            uso = u.gpu if self.lib.nvmlDeviceGetUtilizationRates(h, ctypes.byref(u)) == 0 else None
            gpus.append((nombre, temp, uso))
        return gpus


_nvml = None
_nvidia_smi = "sin buscar"


def leer_nvidia():
    """Lecturas de GPU NVIDIA: NVML si se puede, si no nvidia-smi."""
    global _nvml, _nvidia_smi
    if _nvml is None:
        _nvml = NVML()
    if _nvml.disponible:
        return lecturas_gpu(_nvml.leer())
    if _nvidia_smi == "sin buscar":  # buscar el ejecutable una sola vez
        _nvidia_smi = shutil.which("nvidia-smi")
        if not _nvidia_smi and ES_WINDOWS:
            posible = r"C:\Windows\System32\nvidia-smi.exe"
            _nvidia_smi = posible if os.path.exists(posible) else None
    if not _nvidia_smi:
        return []
    opciones = {"creationflags": 0x08000000} if ES_WINDOWS else {}  # CREATE_NO_WINDOW
    try:
        salida = subprocess.run(
            [_nvidia_smi, "--query-gpu=name,temperature.gpu,utilization.gpu",
             "--format=csv,noheader,nounits"],
            capture_output=True, text=True, timeout=3, **opciones).stdout
    except (OSError, subprocess.SubprocessError):
        return []
    return parsear_nvidia_smi(salida)


def parsear_nvidia_smi(salida):
    gpus = []
    for linea in salida.splitlines():
        partes = [p.strip() for p in linea.split(",")]
        if len(partes) >= 3:
            gpus.append((partes[0], numero_de_texto(partes[1]), numero_de_texto(partes[2])))
    return lecturas_gpu(gpus)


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
REDESCUBRIR_S = 60  # cada cuanto se vuelve a buscar sensores nuevos en /sys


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


def descubrir_hwmon(raiz="/sys/class/hwmon"):
    """Localiza una vez los ficheros de temperatura: [(driver, nombre_disco, [(etiqueta, ruta)])]."""
    sensores = []
    for carpeta in sorted(glob.glob(os.path.join(raiz, "hwmon*"))):
        driver = (_leer(os.path.join(carpeta, "name")) or "").lower()
        if driver not in CPU_DRIVERS + GPU_DRIVERS + DISCO_DRIVERS + ("acpitz",):
            continue  # ignora placa base, wifi, bateria... (menos ficheros que leer)
        entradas = []
        for entrada in sorted(glob.glob(os.path.join(carpeta, "temp*_input"))):
            etiqueta = _leer(entrada.replace("_input", "_label")) or \
                os.path.basename(entrada).replace("_input", "")
            entradas.append((etiqueta, entrada))
        if entradas:
            nombre = _nombre_disco(carpeta, driver) if driver in DISCO_DRIVERS else ""
            sensores.append((driver, nombre, entradas))
    return sensores


def _elegir(driver, temps):
    for pref in PREFERIDA.get(driver, ()):
        for etiqueta, grados in temps:
            if etiqueta.lower() == pref and _temp_valida(grados):
                return grados
    validas = [g for _, g in temps if _temp_valida(g)]
    return max(validas) if validas else None


_cache_hwmon = {"raiz": None, "t": 0.0, "sensores": []}


def leer_hwmon_linux(raiz="/sys/class/hwmon", hay_nvidia=False):
    c = _cache_hwmon
    ahora = time.monotonic()
    if c["raiz"] != raiz or ahora - c["t"] > REDESCUBRIR_S:
        c.update(raiz=raiz, t=ahora, sensores=descubrir_hwmon(raiz))

    lecturas = []
    cpu_cands, acpi = [], None
    for driver, nombre_disco, entradas in c["sensores"]:
        temps = []
        for etiqueta, ruta in entradas:
            bruto = _leer(ruta)
            try:
                temps.append((etiqueta, int(bruto) / 1000.0))
            except (TypeError, ValueError):
                continue
        valor = _elegir(driver, temps)
        if valor is None:
            continue
        if driver in CPU_DRIVERS:
            cpu_cands.append(valor)
        elif driver == "acpitz":
            acpi = valor if acpi is None else acpi
        elif driver in GPU_DRIVERS:
            if driver == "nouveau" and hay_nvidia:
                continue  # NVML/nvidia-smi ya la cubre
            lecturas.append({"grupo": "GPU", "nombre": "GPU", "tipo": "temp",
                             "valor": valor, "detalle": driver})
        else:
            lecturas.append({"grupo": "DISCO", "nombre": nombre_disco,
                             "tipo": "temp", "valor": valor})
    cpu = max(cpu_cands) if cpu_cands else acpi  # acpitz: ultimo recurso
    if cpu is not None:
        lecturas.insert(0, {"grupo": "CPU", "nombre": "CPU", "tipo": "temp", "valor": cpu})
    gpus = [l for l in lecturas if l["grupo"] == "GPU"]
    if len(gpus) > 1:
        for i, g in enumerate(gpus):
            g["nombre"] = f"GPU {i}"
    return lecturas


# ----------------------------------------------------------------------------
# Windows: LibreHardwareMonitor (servidor web /data.json)
# ----------------------------------------------------------------------------

def _recorrer(nodo):
    for hijo in nodo.get("Children", []) or []:
        yield hijo
        yield from _recorrer(hijo)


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


def _sensores_lhm(nodo_hw, grupo_es, icono):
    """Lista de (texto, valor) del grupo de sensores indicado (Temperatures, Load...)."""
    res = []
    for grupo in nodo_hw.get("Children", []) or []:
        if not (grupo.get("Text", "").lower() in grupo_es
                or icono in (grupo.get("ImageURL") or "").lower()):
            continue
        for sensor in grupo.get("Children", []) or []:
            v = numero_de_texto(sensor.get("Value"))
            if v is not None:
                res.append((sensor.get("Text", ""), v))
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
    hardware = []
    for pc in datos.get("Children", []) or []:  # Raiz -> PC -> hardware
        hardware.extend(pc.get("Children", []) or [])
    for hw in hardware:
        tipo = _tipo_hardware(hw)
        if tipo is None:
            continue
        temps = [(t, g) for t, g in _sensores_lhm(hw, ("temperatures", "temperaturas"),
                                                  "temperature") if _temp_valida(g)]
        valor = _elegir_lhm(tipo, temps)
        if valor is None:
            continue
        if tipo == "CPU":
            lecturas.append({"grupo": "CPU", "nombre": "CPU", "tipo": "temp",
                             "valor": valor, "detalle": hw.get("Text", "")})
        elif tipo == "GPU":
            lecturas.append({"grupo": "GPU", "nombre": "GPU", "tipo": "temp",
                             "valor": valor, "detalle": hw.get("Text", "")})
            cargas = dict((t.lower(), v) for t, v in _sensores_lhm(hw, ("load", "carga"), "load"))
            if "gpu core" in cargas:
                lecturas.append({"grupo": "GPU", "nombre": "GPU uso", "tipo": "uso",
                                 "valor": cargas["gpu core"]})
        else:
            lecturas.append({"grupo": "DISCO", "nombre": hw.get("Text", "Disco"),
                             "tipo": "temp", "valor": valor})
    # Varias GPU: numerarlas manteniendo la pareja temp/uso
    temps_gpu = [l for l in lecturas if l["grupo"] == "GPU" and l["tipo"] == "temp"]
    if len(temps_gpu) > 1:
        i = -1
        for l in lecturas:
            if l["grupo"] == "GPU":
                if l["tipo"] == "temp":
                    i += 1
                    l["nombre"] = f"GPU {i}"
                else:
                    l["nombre"] = f"GPU {i} uso"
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

    if ES_WINDOWS:
        temps = leer_lhm(config.get("lhm_url", "http://localhost:8085/data.json"))
        if temps is None:
            temps = []
            avisos.append("LHM OFFLINE: sin temp CPU/SSD")
        # Si LHM ya trae la GPU no se consulta nada mas (ahorro de recursos)
        nvidia = [] if any(t["grupo"] == "GPU" for t in temps) else leer_nvidia()
    else:
        nvidia = leer_nvidia()
        temps = leer_hwmon_linux(hay_nvidia=bool(nvidia))

    # La GPU NVIDIA por NVML/nvidia-smi tiene prioridad sobre hwmon/LHM
    if nvidia:
        temps = [t for t in temps if t["grupo"] != "GPU"]

    if not cargar_psutil():
        avisos.append("PSUTIL: " + (ERROR_PSUTIL or "no disponible")[:48])
    uso = leer_uso_cpu_ram()

    orden = {"CPU": 0, "GPU": 1, "RAM": 2, "DISCO": 3}
    todas = temps + nvidia + uso
    # orden estable: grupo, y dentro del grupo la temperatura antes que el uso
    todas.sort(key=lambda l: (orden.get(l["grupo"], 9), l["tipo"] != "temp"))
    return todas, avisos


if __name__ == "__main__":
    # Modo diagnostico: python sensores.py  -> imprime lo que detecta
    if psutil:
        psutil.cpu_percent(interval=None)
        time.sleep(0.5)
    lecturas, avisos = leer_todo({})
    fuente_gpu = "NVML" if (_nvml and _nvml.disponible) else (
        "nvidia-smi" if _nvidia_smi not in (None, "sin buscar") else "LHM/hwmon o ninguna")
    for l in lecturas:
        unidad = "°C" if l["tipo"] == "temp" else "%"
        extra = f"  ({l['detalle']})" if l.get("detalle") else ""
        print(f"{l['grupo']:6} {l['nombre']:30} {l['valor']:6.1f} {unidad}{extra}")
    for a in avisos:
        print("AVISO:", a)
    if not lecturas:
        print("No se ha detectado ningun sensor.")
    print(f"Fuente GPU NVIDIA: {fuente_gpu}")
