"""Pruebas de los lectores de sensores con datos simulados.

Ejecutar desde la carpeta widget_temps:
    python -m unittest discover -s tests -v
"""
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import sensores  # noqa: E402


def _escribir(ruta, contenido):
    os.makedirs(os.path.dirname(ruta), exist_ok=True)
    with open(ruta, "w") as f:
        f.write(contenido)


def _puede_crear_enlaces():
    """Windows solo permite enlaces simbolicos con modo desarrollador o como admin."""
    with tempfile.TemporaryDirectory() as d:
        try:
            os.symlink(d, os.path.join(d, "prueba"))
            return True
        except OSError:
            return False


@unittest.skipUnless(_puede_crear_enlaces(),
                     "simula /sys con enlaces simbolicos (no disponibles en este Windows)")
class TestHwmonLinux(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        base = self.tmp.name
        self.raiz = os.path.join(base, "class", "hwmon")
        os.makedirs(self.raiz)

        def hwmon(n, nombre, temps, device=None):
            d = os.path.join(base, "devices", f"hw{n}")
            _escribir(os.path.join(d, "name"), nombre)
            for i, (etq, milis) in enumerate(temps, 1):
                _escribir(os.path.join(d, f"temp{i}_input"), str(milis))
                if etq:
                    _escribir(os.path.join(d, f"temp{i}_label"), etq)
            if device:
                os.symlink(device, os.path.join(d, "device"))
            os.symlink(d, os.path.join(self.raiz, f"hwmon{n}"))

        # CPU Intel: debe elegir "Package id 0", no el core mas caliente
        hwmon(0, "coretemp", [("Package id 0", 52000), ("Core 0", 58000)])
        hwmon(1, "acpitz", [(None, 27800)])
        # NVMe con modelo
        nvme = os.path.join(base, "nvme", "nvme0")
        _escribir(os.path.join(nvme, "model"), "Samsung SSD 980 1TB")
        hwmon(2, "nvme", [("Composite", 41850), ("Sensor 1", 41850), ("Sensor 2", 47850)], nvme)
        # SATA via drivetemp
        sata = os.path.join(base, "scsi", "0:0:0:0")
        os.makedirs(os.path.join(sata, "block", "sda"))
        _escribir(os.path.join(sata, "model"), "CT500MX500SSD1")
        hwmon(3, "drivetemp", [(None, 35000)], sata)
        # GPU AMD
        hwmon(4, "amdgpu", [("edge", 48000), ("junction", 55000)])

    def tearDown(self):
        self.tmp.cleanup()

    def test_lecturas(self):
        res = sensores.leer_hwmon_linux(self.raiz)
        por_nombre = {l["nombre"]: l for l in res}
        self.assertEqual(por_nombre["CPU"]["valor"], 52.0)
        self.assertEqual(res[0]["nombre"], "CPU")
        self.assertAlmostEqual(por_nombre["nvme0 Samsung SSD 980 1TB"]["valor"], 41.85)
        self.assertEqual(por_nombre["sda CT500MX500SSD1"]["valor"], 35.0)
        self.assertEqual(por_nombre["GPU"]["valor"], 48.0)

    def test_cache_no_redescubre(self):
        sensores.leer_hwmon_linux(self.raiz)
        original = sensores.descubrir_hwmon
        sensores.descubrir_hwmon = lambda raiz: self.fail("no debe volver a buscar en /sys")
        try:
            res = sensores.leer_hwmon_linux(self.raiz)  # segunda lectura: usa la cache
        finally:
            sensores.descubrir_hwmon = original
        self.assertEqual(res[0]["valor"], 52.0)

    def test_sin_hwmon(self):
        self.assertEqual(sensores.leer_hwmon_linux("/no/existe"), [])


class TestLHM(unittest.TestCase):
    # Estructura reducida del /data.json de LibreHardwareMonitor (valores con coma decimal)
    DATOS = {"Text": "Sensor", "Children": [{
        "Text": "MI-PC", "ImageURL": "images_icon/computer.png", "Children": [
            {"Text": "AMD Ryzen 7 5800X", "ImageURL": "images_icon/cpu.png", "Children": [
                {"Text": "Temperatures", "ImageURL": "images/temperature.png", "Children": [
                    {"Text": "Core (Tctl/Tdie)", "Value": "61,4 °C", "SensorId": "/amdcpu/0/temperature/2"},
                    {"Text": "CCD1 (Tdie)", "Value": "58,0 °C", "SensorId": "/amdcpu/0/temperature/3"}]},
                {"Text": "Load", "ImageURL": "images/load.png", "Children": [
                    {"Text": "CPU Total", "Value": "12,0 %"}]}]},
            {"Text": "NVIDIA GeForce RTX 3070", "ImageURL": "images_icon/nvidia.png", "Children": [
                {"Text": "Temperatures", "ImageURL": "images/temperature.png", "Children": [
                    {"Text": "GPU Core", "Value": "44.0 °C"},
                    {"Text": "GPU Hot Spot", "Value": "53.0 °C"}]},
                {"Text": "Load", "ImageURL": "images/load.png", "Children": [
                    {"Text": "GPU Core", "Value": "37,0 %"},
                    {"Text": "GPU Memory", "Value": "20,0 %"}]}]},
            {"Text": "Generic Memory", "ImageURL": "images_icon/ram.png", "Children": []},
            {"Text": "Samsung SSD 970 EVO 500GB", "ImageURL": "images_icon/hdd.png", "Children": [
                {"Text": "Temperatures", "ImageURL": "images/temperature.png", "Children": [
                    {"Text": "Composite Temperature", "Value": "39,0 °C"},
                    {"Text": "Temperature 2", "Value": "45,0 °C"}]}]},
            {"Text": "WDC WD10EZEX", "ImageURL": "images_icon/hdd.png", "Children": [
                {"Text": "Temperatures", "ImageURL": "images/temperature.png", "Children": [
                    {"Text": "Temperature", "Value": "33 °C"}]}]},
        ]}]}

    def test_parseo(self):
        res = sensores.parsear_lhm(self.DATOS)
        por_nombre = {l["nombre"]: l["valor"] for l in res}
        self.assertEqual(por_nombre["CPU"], 61.4)
        self.assertEqual(por_nombre["GPU"], 44.0)
        self.assertEqual(por_nombre["Samsung SSD 970 EVO 500GB"], 39.0)
        self.assertEqual(por_nombre["WDC WD10EZEX"], 33.0)
        self.assertEqual(por_nombre["GPU uso"], 37.0)
        self.assertEqual(len(res), 5)

    def test_lhm_caido(self):
        self.assertIsNone(sensores.leer_lhm("http://127.0.0.1:9/data.json", timeout=0.3))


class TestNvidiaSmi(unittest.TestCase):
    def test_una_gpu(self):
        res = sensores.parsear_nvidia_smi("NVIDIA GeForce RTX 4070, 47, 13\n")
        self.assertEqual(res[0]["nombre"], "GPU")
        self.assertEqual(res[0]["valor"], 47.0)
        self.assertEqual(res[1]["nombre"], "GPU uso")
        self.assertEqual(res[1]["valor"], 13.0)

    def test_dos_gpus(self):
        res = sensores.parsear_nvidia_smi("A, 40, 1\nB, 50, 2\n")
        self.assertEqual([l["nombre"] for l in res], ["GPU 0", "GPU 0 uso", "GPU 1", "GPU 1 uso"])

    def test_nvml_simulado(self):
        class LibFalsa:
            def nvmlDeviceGetTemperature(self, h, sensor, ref):
                ref._obj.value = 61; return 0
            def nvmlDeviceGetUtilizationRates(self, h, ref):
                ref._obj.gpu = 88; return 0
        n = sensores.NVML.__new__(sensores.NVML)
        n.lib, n.handles, n.nombres = LibFalsa(), [object()], ["RTX TEST"]
        self.assertEqual(n.leer(), [("RTX TEST", 61, 88)])
        res = sensores.lecturas_gpu(n.leer())
        self.assertEqual([(l["nombre"], l["valor"]) for l in res], [("GPU", 61.0), ("GPU uso", 88.0)])

    def test_numero_de_texto(self):
        self.assertEqual(sensores.numero_de_texto("45,5 °C"), 45.5)
        self.assertEqual(sensores.numero_de_texto("[N/A]"), None)


if __name__ == "__main__":
    unittest.main()
