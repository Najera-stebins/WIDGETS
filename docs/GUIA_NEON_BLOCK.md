---
title: "Neon Block: YouTube sin anuncios en Android, con interruptor"
lang: es
---

# 1. Concepto general y analogía

Imagina que YouTube es un camión de reparto que trae en la misma caja tu paquete (el vídeo) y los folletos (los anuncios).

- **Un bloqueador por DNS** es un portero que solo mira la matrícula del camión. Como vídeo y anuncios llegan en el mismo camión, o lo deja pasar entero o te quedas sin vídeo. Por eso no quita los anuncios de YouTube.
- **Neon Block** abre la caja en tu casa, tira los folletos y te da el paquete. Para eso el vídeo tiene que verse **dentro de Neon Block**.
- **En la app oficial**, Neon Block hace de ayudante con el mando a distancia: no puede sacar los folletos de la caja, pero quita el sonido en cuanto ve un anuncio y pulsa **Saltar** en cuanto aparece el botón.

| Qué | ¿Lo hace? |
|---|---|
| Quitar anuncios al ver YouTube dentro de Neon Block | Sí, es su función |
| Saltar y silenciar anuncios en la app oficial de YouTube | Sí, con el permiso de accesibilidad (apartado 3.3) |
| Eliminar del todo los anuncios de la app oficial | No: Android no deja que una app modifique otra. Los que no se pueden saltar se ven, sin sonido |
| Quitar anuncios en otras apps y webs | Sí, la mayoría, con el DNS privado (apartado 3.6). No los que comparten servidor con el contenido |
| Quitar el patrocinio que el creador graba en su vídeo | No: forma parte del vídeo |
| Convivir con Tailscale | Sí: no usa VPN |

Android solo admite **una VPN activa**. Un bloqueador de tipo VPN desconectaría Tailscale, y con él Moonlight/Sunshine.

Bloquear anuncios va contra las condiciones de uso de YouTube. La opción oficial sin anuncios es YouTube Premium.

# 2. Ficheros involucrados y rutas

Rutas dentro del repositorio:

| Ruta | Función |
|---|---|
| `bloqueador_youtube/NeonBlock.apk` | La app, lista para instalar |
| `bloqueador_youtube/AndroidManifest.xml` | Nombre, versión, permisos y función "Compartir" |
| `bloqueador_youtube/assets/bloqueo.js` | El bloqueo: es lo que se retoca si YouTube cambia |
| `bloqueador_youtube/src/com/widgets/neonblock/MainActivity.java` | Pantalla, interruptor y navegador interno |
| `bloqueador_youtube/src/com/widgets/neonblock/Filtro.java` | Qué direcciones se bloquean |
| `bloqueador_youtube/src/com/widgets/neonblock/ServicioYouTube.java` | Salta y silencia en la app oficial |
| `bloqueador_youtube/src/com/widgets/neonblock/BotonRapido.java` | Botón de ajustes rápidos |
| `bloqueador_youtube/src/com/widgets/neonblock/Ajustes.java` | Posición del interruptor, común a toda la app |
| `bloqueador_youtube/src/com/widgets/neonblock/Dns.java` | DNS privado para las demás apps |
| `bloqueador_youtube/res/xml/accesibilidad.xml` | Limita el servicio a la app de YouTube |
| `bloqueador_youtube/compilar.sh` | Compila y firma el APK |
| `bloqueador_youtube/tests/` | Pruebas |

En el móvil:

| Ruta | Función |
|---|---|
| `/storage/emulated/0/Download/NeonBlock.apk` | Ubicación habitual del APK descargado |
| `/data/data/com.widgets.neonblock/` | Datos privados: cookies y posición del interruptor |

# 3. Configuración y paso a paso

## 3.1 Instalar

Requisito: Android 9 o superior. Los nombres de los menús pueden variar un poco según la versión de HyperOS.

1. Descarga `NeonBlock.apk` en el móvil.
2. Abre **Archivos → Descargas** y toca `NeonBlock.apk`.
3. Android avisará de que la fuente no está permitida. Toca **Ajustes** y activa **Permitir de esta fuente** para la app desde la que abres el APK. Ese permiso autoriza a esa app a instalar otras.
4. Vuelve atrás y toca **Instalar**.
5. Play Protect puede avisar de que no conoce al desarrollador, porque la app no está en Google Play. Elige **Más detalles → Instalar de todas formas**.
6. Al terminar, desactiva el permiso del paso 3.

## 3.2 Usar el interruptor

| Posición | Texto | Efecto |
|---|---|---|
| Encendido | `Bloqueo activado` (texto claro) | Quita los anuncios |
| Apagado | `Bloqueo desactivado` (texto gris) | YouTube normal, con anuncios |

![Aspecto de Neon Block](captura_neon_block.png){width=11cm}

Al cambiarlo, la página se recarga. La posición se recuerda al cerrar la app.

El interruptor vale tanto para Neon Block como para la app oficial.

El resto de opciones están en el menú **⋮**. Tocar el título **Neon Block** recarga la página.

## 3.3 Activarlo en la app oficial de YouTube

1. Abre Neon Block y toca **⋮ → Activar en la app de YouTube → Abrir ajustes**.
2. Entra en **Aplicaciones descargadas** (o **Servicios instalados**) **→ Neon Block** y actívalo.
3. Si Android dice **Ajuste restringido**, es la protección para apps instaladas fuera de Google Play. Ve a **Ajustes → Aplicaciones → Neon Block**, toca los tres puntos de arriba, elige **Permitir ajustes restringidos** y repite el paso 2.
4. Recomendado en Xiaomi/POCO: en **Ajustes → Aplicaciones → Neon Block → Ahorro de batería**, elige **Sin restricciones**, para que el sistema no cierre el servicio.
5. Botón rápido: baja el panel de ajustes rápidos, toca **Editar** y arrastra **Neon Block**. Así lo enciendes y apagas sin salir de YouTube.

El permiso de accesibilidad es potente, porque permite leer la pantalla y pulsar en ella. En `accesibilidad.xml`, `packageNames` limita los avisos a `com.google.android.youtube`, y el servicio comprueba que YouTube está en primer plano antes de actuar. No guarda ni envía nada.

## 3.4 Iniciar sesión con tu cuenta

1. En Neon Block toca **⋮ → Iniciar sesión**.
2. Arriba, en lugar de Neon Block, debe poner `accounts.google.com`. Es la página oficial de Google: si pone otra cosa, no escribas la contraseña.
3. Escribe tu correo y contraseña y confirma la verificación en dos pasos si la tienes.
4. Al volver a YouTube, el menú pone **Cerrar sesión** y tienes tus suscripciones, historial y listas.
5. Para salir, toca **⋮ → Cerrar sesión**.

Neon Block no lee ni guarda la contraseña. La sesión queda en cookies dentro de los datos privados de la app, igual que en un navegador, y no se incluye en copias de seguridad.

Google suele rechazar el acceso desde navegadores integrados en apps. Por eso Neon Block se identifica como un Chrome normal, pero Google puede cambiar sus comprobaciones y volver a rechazarlo. Usar un bloqueador va contra las condiciones de YouTube, así que hay un riesgo para la cuenta. Si te preocupa, usa una secundaria.

## 3.5 Enviar un vídeo desde la app oficial

Para verlo sin ningún anuncio. En YouTube: **Compartir → Más → Neon Block**. El vídeo se abre sin anuncios.

## 3.6 Bloquear anuncios en las demás apps y webs

Usa el **DNS privado** de Android, que no ocupa el hueco de la VPN. El DNS es la agenda que traduce nombres a direcciones: esta agenda no tiene apuntados los números de las empresas de publicidad.

**Opción A: a mano, sin PC**

1. En Neon Block toca **⋮ → Bloquear en otras apps → Continuar**. Se copia `dns.adguard-dns.com`.
2. En los ajustes, busca **DNS privado**.
3. Elige **Nombre de host del proveedor de DNS privado**, pega el nombre y guarda.
4. Para quitarlo, elige **Automático** en el mismo sitio.

**Opción B: que lo controle el interruptor (una sola vez, con el PC)**

1. En el móvil, activa las opciones de desarrollador y, dentro, **Depuración USB**. En Xiaomi/POCO activa también **Depuración USB (Ajustes de seguridad)**.
2. Instala `adb` en Windows:

```powershell
winget install Google.PlatformTools
```

3. Abre una consola nueva, conecta el móvil por USB, acepta el aviso del móvil y comprueba que aparece como `device`:

```powershell
adb devices
```

4. Concede el permiso:

```powershell
adb shell pm grant com.widgets.neonblock android.permission.WRITE_SECURE_SETTINGS
```

| Parte | Significado |
|---|---|
| `adb shell` | Ejecuta la orden dentro del móvil |
| `pm grant` | Concede un permiso a una app |
| `com.widgets.neonblock` | Nombre interno de Neon Block |
| `WRITE_SECURE_SETTINGS` | Permite cambiar ajustes del sistema, entre ellos el DNS privado |

5. Desactiva las opciones de depuración.
6. En Neon Block toca **⋮ → Bloquear en otras apps**. Desde entonces, el interruptor y el botón rápido encienden y apagan también el DNS, y al apagarlo vuelve el que tenías.

`dns.adguard-dns.com` es el servidor público de AdGuard, que verá los nombres de los dominios que consultas. Si con Tailscale deja de funcionar el nombre de un equipo, conéctate por su IP.

## 3.7 Cómo funciona por dentro

`bloqueo.js` actúa en tres capas:

1. **Datos:** intercepta `JSON.parse`, `Response.json` y `ytInitialPlayerResponse`, y borra los anuncios del vídeo, de las listas, de la búsqueda y de los Shorts antes de que YouTube los lea.
2. **Estilo:** oculta los anuncios de las listas y de debajo del vídeo.
3. **Red de seguridad:** cada 0,3 s busca un anuncio en marcha (`.ad-showing`) y lo salta.

Además, `Filtro.java` corta las peticiones a dominios publicitarios como `doubleclick.net`.

En la app oficial, `ServicioYouTube.java` busca el botón de saltar y el contador del anuncio por su identificador o su texto. Al empezar un anuncio silencia el volumen multimedia, y lo devuelve al acabar o al salir de YouTube. Si subes el volumen a mano, lo respeta. Si ya tenías el móvil en silencio, no lo cambia.

La app pide `INTERNET` y, solo si lo activas, el servicio de accesibilidad.

## 3.8 Compilar (opcional, en Ubuntu 24.04)

```bash
sudo apt-get install -y default-jdk aapt apksigner zipalign dalvik-exchange curl
```

| Paquete | Para qué |
|---|---|
| `default-jdk` | `javac` (compila) y `keytool` (crea la clave) |
| `aapt` | Empaqueta manifiesto y recursos |
| `dalvik-exchange` | Convierte las clases Java a `classes.dex`, el formato de Android |
| `zipalign` | Alinea el contenido a 4 bytes, obligatorio en Android 11 o superior |
| `apksigner` | Firma el APK |
| `curl` | Descarga las clases de Android 14 |

`-y` responde "sí" a la confirmación de `apt-get`.

```bash
bash bloqueador_youtube/compilar.sh
```

La clave de firma se crea en `~/.cache/neonblock/clave.jks`. No se sube al repositorio. Con `NEONBLOCK_CLAVE` y `NEONBLOCK_CONTRASENA` puedes usar otra.

# 4. Verificación y pruebas de funcionamiento

En el móvil:

1. Abre Neon Block: arriba debe poner `Bloqueo activado`.
2. Reproduce tres o cuatro vídeos de canales grandes: deben empezar sin anuncio.
3. Apaga el interruptor y repite: deberían volver los anuncios (YouTube no los pone siempre).
4. Cierra y abre la app: el interruptor sigue como lo dejaste.
5. En la app oficial, reproduce varios vídeos: el anuncio debe quedarse sin sonido, saltarse solo si tiene botón, y el sonido debe volver con el vídeo.
6. Toca **⋮ → Información**: verás qué está activado y cuántos anuncios se han silenciado y saltado. Con **Copiar** puedes enviar esos datos si algo falla.
7. Con Neon Block abierto, comprueba que Tailscale sigue conectado.

En el PC, prueba del script (requiere Node.js y Playwright):

```bash
node bloqueador_youtube/tests/prueba_bloqueo.js
```

Resultado esperado: `bloqueo.js: encendido y apagado OK`.

Pruebas de la pantalla y del servicio con el código real de Android 14 (requiere Maven y haber compilado antes):

```bash
bash bloqueador_youtube/tests/android/probar.sh
```

Resultado esperado: `OK (19 tests)`.

**Estado de las pruebas:** el filtro pasa 44 comprobaciones y el script pasa las suyas en Chromium con una página que imita a YouTube. En el YouTube real, la portada, la búsqueda y la apertura de un vídeo se comportan igual con el bloqueo encendido y apagado, sin errores; el vídeo no llegó a reproducirse en ese entorno y no apareció ningún anuncio que bloquear. La pantalla, el servicio para la app oficial y el cambio de DNS pasan 19 pruebas en un Android 14 simulado, con pantallas de YouTube inventadas. Falta probarlo en un móvil, sobre todo el inicio de sesión con Google y los botones reales de la app de YouTube.

# 5. Errores comunes y troubleshooting

| Síntoma | Causa probable | Solución |
|---|---|---|
| "Aplicación no instalada" al actualizar | La nueva versión lleva otra firma | Desinstala la anterior e instala de nuevo |
| No deja instalar el APK | Falta el permiso de fuente | Repite el paso 3 del apartado 3.1 |
| "Ajuste restringido" al activar | Protección de Android para apps de fuera de Google Play | Paso 3 del apartado 3.3 |
| En la app oficial no salta ni silencia | Servicio apagado, o YouTube cambió los botones | Revisa el servicio y el paso 4 del apartado 3.3; si sigue, hay que actualizar `ServicioYouTube.java` |
| Una app de banco avisa o no abre | Algunas desconfían de los servicios de accesibilidad activos | Desactiva el servicio mientras usas el banco |
| Sin internet con el DNS privado puesto | La red bloquea ese DNS (wifi de hoteles, institutos) | Pon **DNS privado** en **Automático** |
| `adb` responde `SecurityException` | Falta **Depuración USB (Ajustes de seguridad)** | Actívala y repite el paso 4 |
| Vuelven a salir anuncios | YouTube cambió su código | Hay que actualizar `bloqueo.js` |
| YouTube avisa de que usas un bloqueador | Detección de YouTube | Apaga el interruptor, o actualiza `bloqueo.js` |
| Google dice que el navegador no es seguro | Google restringe el acceso desde navegadores integrados | Actualiza **Android System WebView** y reinténtalo. Si sigue, usa Neon Block sin sesión y envíale vídeos con **Compartir** |
| Pide una llave de acceso y no avanza | El navegador integrado no admite llaves de acceso | Toca **Probar otro método** y usa la contraseña |
| El vídeo se para al apagar la pantalla | La app se pausa en segundo plano | Es el comportamiento previsto |
| Pantalla en blanco | WebView anticuado | Actualiza **Android System WebView** en Google Play |
| `resources.arsc` al instalar tras compilar | Falta alinear el APK | Usa `compilar.sh`, que ya ejecuta `zipalign` |
