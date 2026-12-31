# Mixer Zaza

Mezclador de audio para Windows 11 (y Windows 10 a partir de la compilación 20348 para capturar por programa).
Separa el sonido de cada programa, decide qué se graba y qué no, y añade efectos y voces.

Descarga: [`descarga/Mixer-Zaza-1.0.1.zip`](descarga/Mixer-Zaza-1.0.1.zip)

## Qué hace

- Un canal por programa, micrófono o «todo el PC menos…», hasta 16.
- 6 buses de grabación y 6 salidas. Lo que no está en un bus no se graba.
- Grabador multipista en WAV de 24 bits, con todas las pistas alineadas.
- 39 efectos, entre ellos reducción de ruido, compresor, limitador y bajar la música al hablar.
- 105 voces, atajos globales, perfiles, 6 aspectos y control desde el móvil.

## Estabilidad

| Problema habitual | Solución |
|---|---|
| Desincronización: cada dispositivo tiene su propio reloj | `drift.rs` mide la cola y corrige la velocidad unas millonésimas |
| Un dispositivo se desconecta o se cuelga | `streams.rs` lo vigila y lo reabre; el resto sigue |
| Los efectos retrasan la voz respecto al juego | `mixer.rs` compensa la diferencia en la grabación |
| Windows frena los programas minimizados | Se pide no aplicar ahorro de energía y se usa prioridad de audio |
| Cortes repetidos con el PC cargado | El margen de cola aumenta solo |
| Bajar el volumen de un programa bajaba también su grabación | `win.rs` mide ese volumen y lo compensa |
| Windows baja el juego durante las llamadas | Se avisa en Ajustes, con acceso directo a la opción de Windows |
| Apagón durante una grabación | La cabecera del WAV se actualiza cada segundo |

## Límites

- Si silencias un programa en Windows, tampoco se graba. Con «todo el PC menos…» no se compensa el volumen de cada uno.
- No crea dispositivos virtuales: eso exige un controlador firmado por Microsoft. Para enviar un bus a OBS o
  Discord hay que instalar aparte un cable virtual, como VB-CABLE.
- Los programas siguen sonando por Windows: sus efectos cambian la grabación, no lo que se oye.
- No admite complementos VST3 ni ASIO.
- El control desde el móvil usa HTTP sin cifrar: solo para la red de casa.

## Compilar

```bash
# Windows, desde Linux con mingw-w64
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

`WebView2Loader.dll` debe ir junto al `.exe`; se genera en `target/…/build/webview2-com-sys/…/out/x64`.

## Pruebas

```bash
cargo test --lib                                      # motor, efectos y voces
cargo build --target-dir target/sim && node tests/ui.js   # programa completo con dispositivos simulados
```

Datos del usuario: `%APPDATA%\MixerZaza` (configuración, perfiles y `registro.txt`).
