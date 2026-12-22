---
title: "Neon Block: YouTube sin anuncios en Android, con interruptor"
lang: es
---

# 1. Concepto general y analogía

Imagina que YouTube es un camión de reparto que trae en la misma caja tu paquete (el vídeo) y los folletos (los anuncios).

- **Un bloqueador por DNS** es un portero que solo mira la matrícula del camión. Como vídeo y anuncios llegan en el mismo camión, o lo deja pasar entero o te quedas sin vídeo. Por eso no quita los anuncios de YouTube.
- **Neon Block** abre la caja en tu casa, tira los folletos y te da el paquete. Para eso el vídeo tiene que verse **dentro de Neon Block**.

| Qué | ¿Lo hace? |
|---|---|
| Quitar anuncios al ver YouTube dentro de Neon Block | Sí, es su función |
| Quitar anuncios en la app oficial de YouTube | No: Android no deja que una app modifique otra |
| Quitar anuncios en otras apps o webs | No (ver apartado 3.4) |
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
| Encendido | `BLOQUEO ON` (verde) | Quita los anuncios |
| Apagado | `BLOQUEO OFF` (magenta) | YouTube normal, con anuncios |

Al cambiarlo, la página se recarga. La posición se recuerda al cerrar la app.

## 3.3 Enviar un vídeo desde la app oficial

En YouTube: **Compartir → Más → Neon Block**. El vídeo se abre sin anuncios.

## 3.4 Opcional: anuncios de otras apps y webs

Android trae un DNS privado que no ocupa el hueco de la VPN:

1. **Ajustes → Conexión y compartir → DNS privado**.
2. Elige **Nombre de host del proveedor de DNS privado**.
3. Escribe `dns.adguard-dns.com` y guarda.

`dns.adguard-dns.com` es el servidor público de AdGuard, que no resuelve dominios publicitarios. AdGuard verá los nombres de los dominios que consultas. Para apagarlo, elige **Automático**. Si Tailscale deja de resolver nombres, vuelve a **Automático** o conéctate al PC por su IP.

## 3.5 Cómo funciona por dentro

`bloqueo.js` actúa en tres capas:

1. **Datos:** intercepta `JSON.parse`, `Response.json` y `ytInitialPlayerResponse`, y borra `adPlacements`, `adSlots`, `playerAds` y `adBreakHeartbeatParams` antes de que el reproductor los lea.
2. **Estilo:** oculta los anuncios de las listas y de debajo del vídeo.
3. **Red de seguridad:** cada 0,5 s busca un anuncio en marcha (`.ad-showing`) y lo salta.

Además, `Filtro.java` corta las peticiones a dominios publicitarios como `doubleclick.net`.

El único permiso de la app es `INTERNET`.

## 3.6 Compilar (opcional, en Ubuntu 24.04)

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

1. Abre Neon Block: arriba debe poner `BLOQUEO ON` en verde.
2. Reproduce tres o cuatro vídeos de canales grandes: deben empezar sin anuncio.
3. Apaga el interruptor y repite: deberían volver los anuncios (YouTube no los pone siempre).
4. Cierra y abre la app: el interruptor sigue como lo dejaste.
5. Con Neon Block abierto, comprueba que Tailscale sigue conectado.

En el PC, prueba del script (requiere Node.js y Playwright):

```bash
node bloqueador_youtube/tests/prueba_bloqueo.js
```

Resultado esperado: `bloqueo.js: encendido y apagado OK`.

**Estado de las pruebas:** el script se ha probado en Chromium con una página que imita a YouTube, y el filtro de direcciones con 19 comprobaciones. No se ha probado todavía en un móvil ni contra el YouTube real.

# 5. Errores comunes y troubleshooting

| Síntoma | Causa probable | Solución |
|---|---|---|
| "Aplicación no instalada" al actualizar | La nueva versión lleva otra firma | Desinstala la anterior e instala de nuevo |
| No deja instalar el APK | Falta el permiso de fuente | Repite el paso 3 del apartado 3.1 |
| Vuelven a salir anuncios | YouTube cambió su código | Hay que actualizar `bloqueo.js` |
| YouTube avisa de que usas un bloqueador | Detección de YouTube | Apaga el interruptor, o actualiza `bloqueo.js` |
| Google no deja iniciar sesión | Google restringe el acceso desde navegadores integrados | Usa Neon Block sin sesión y envíale vídeos con **Compartir** |
| El vídeo se para al apagar la pantalla | La app se pausa en segundo plano | Es el comportamiento previsto |
| Pantalla en blanco | WebView anticuado | Actualiza **Android System WebView** en Google Play |
| `resources.arsc` al instalar tras compilar | Falta alinear el APK | Usa `compilar.sh`, que ya ejecuta `zipalign` |
