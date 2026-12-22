#!/usr/bin/env bash
# Compila y firma NeonBlock.apk en Ubuntu, sin Android Studio.
#   apt-get install -y default-jdk aapt apksigner zipalign dalvik-exchange curl
# La clave se crea la primera vez. Guardala: Android solo actualiza la app
# si la version nueva lleva la misma firma.
set -euo pipefail
cd "$(dirname "$0")"

CACHE="${HOME}/.cache/neonblock"
SDK="$CACHE/android-all-14.jar"
CLAVE="${NEONBLOCK_CLAVE:-$CACHE/clave.jks}"
CONTRASENA="${NEONBLOCK_CONTRASENA:-neonblock}"
V=14-robolectric-10818077
mkdir -p "$CACHE"
[ -f "$SDK" ] || { curl -fL -o "$SDK.tmp" \
  "https://repo1.maven.org/maven2/org/robolectric/android-all/$V/android-all-$V.jar"; mv "$SDK.tmp" "$SDK"; }
[ -f "$CLAVE" ] || keytool -genkeypair -keystore "$CLAVE" -storepass "$CONTRASENA" \
  -alias neonblock -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=Neon Block"

rm -rf build; mkdir -p build/clases
aapt package -f -M AndroidManifest.xml -S res -A assets -I "$SDK" -F build/base.apk
javac -nowarn -Xlint:-options -encoding UTF-8 -source 8 -target 8 -classpath "$SDK" \
  -d build/clases $(find src -name '*.java')
dalvik-exchange --dex --min-sdk-version=28 --output=build/classes.dex build/clases
(cd build && aapt add base.apk classes.dex >/dev/null)
zipalign -f 4 build/base.apk build/alineado.apk
apksigner sign --ks "$CLAVE" --ks-pass "pass:$CONTRASENA" --out NeonBlock.apk build/alineado.apk
rm -f NeonBlock.apk.idsig
apksigner verify --verbose NeonBlock.apk | head -4
