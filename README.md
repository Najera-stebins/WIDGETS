# Schedule Zaza

Planificador semanal minimalista para Android, de uso personal. Sin cuenta, sin internet y con todo desbloqueado.

## 1. Concepto general y analogía

Es una agenda de papel abierta por la semana actual, pero que además avisa, repite tareas y guarda archivos.
La app tiene dos piezas: la interfaz (HTML, CSS y JavaScript) es la agenda, y la parte de Android (Java) es la persona que te da un toque en el hombro a la hora indicada.

## 2. Ficheros involucrados

| Ruta dentro del proyecto | Función |
|---|---|
| `app/src/main/assets/www/core.js` | Fechas, repeticiones, avisos, `.ics` y validación de copias |
| `app/src/main/assets/www/app.js` | Pantallas y gestos |
| `app/src/main/assets/www/style.css` | Estética y temas |
| `app/src/main/java/com/zaza/schedule/MainActivity.java` | Ventana, archivos y compartir |
| `app/src/main/java/com/zaza/schedule/Reminders.java` | Alarmas y notificaciones |
| `app/src/main/java/com/zaza/schedule/TodayWidget.java` y `WidgetService.java` | Widget con las tareas de hoy |
| `app/src/main/AndroidManifest.xml` | Permisos y componentes |
| `tests/` y `app/src/test/` | Pruebas |
| `keystore.properties` y `schedule-zaza.jks` | Firma. No se suben a Git |

En el móvil los datos quedan en `/data/data/com.zaza.schedule/`, accesible solo para la app.

## 3. Compilar paso a paso

Requisitos: JDK 17 o superior y el SDK de Android 35.

1. Crear `local.properties` en la raíz con la línea `sdk.dir=/ruta/al/sdk`.
2. Copiar en la raíz `schedule-zaza.jks` y `keystore.properties`.
3. Ejecutar `./gradlew assembleRelease`. `./gradlew` descarga la versión correcta de Gradle y `assembleRelease` genera el APK firmado.
4. El resultado está en `app/build/outputs/apk/release/app-release.apk`.

Para publicar una actualización hay que subir `versionCode` en `app/build.gradle` y firmar con la misma clave.

## 4. Verificación

- `node --test tests/*.test.js`: lógica.
- `node tests/ui.js`: interfaz en Chromium (necesita Playwright).
- `node tests/android.js`: teclado, guardado y avisos con un puente de Android simulado.
- `node tests/fuzz.js`: usuario aleatorio, carga y repeticiones al azar.
- `./gradlew testReleaseUnitTest`: alarmas y notificaciones. Pendiente de una primera ejecución: Maven Central limitó la descarga de Robolectric al crear el proyecto.
- `apksigner verify --verbose app-release.apk`: firma.
- `adb shell dumpsys alarm | grep zaza`: aviso programado en el móvil.

## 5. Errores comunes

| Problema | Causa y solución |
|---|---|
| `SDK location not found` | Falta `local.properties` |
| `INSTALL_FAILED_UPDATE_INCOMPATIBLE` | APK firmado con otra clave. Usar la original; desinstalar borra los datos |
| No llegan avisos | Permitir notificaciones y poner la batería de la app en Sin restricciones |
| Las repeticiones dejan de avisar | Los avisos se calculan a 400 días vista: basta con abrir la app |

## Límites

- No hay sincronización automática con Google, Outlook o Apple: se usa importar y exportar `.ics`.
- No hay plan familiar: haría falta un servidor y cuentas.
