#!/usr/bin/env bash
# Ejecuta la pantalla y el servicio con el codigo de Android 14 (Robolectric), sin movil.
# Requiere haber ejecutado compilar.sh, que descarga Android y crea build/base.apk.
# stub/ sustituye a androidx.test, que solo esta en el repositorio de Google.
set -euo pipefail
cd "$(dirname "$0")/../.."
AQUI=tests/android; LIB=build/robolectric; SAL=build/pruebas; DEP="$PWD/build/android"
SDK="$HOME/.cache/neonblock/android-all-14.jar"
[ -d "$LIB" ] || mvn -q -B -f $AQUI/pom.xml dependency:copy-dependencies -DoutputDirectory="$PWD/$LIB"
rm -rf "$SAL"; mkdir -p "$SAL/com/android/tools" "$DEP"
ln -sf "$SDK" "$DEP/android-all-14-robolectric-10818077.jar"
cat > "$SAL/com/android/tools/test_config.properties" <<P
android_merged_manifest=$PWD/AndroidManifest.xml
android_resource_apk=$PWD/build/base.apk
android_merged_assets=$PWD/assets
android_custom_package=com.widgets.neonblock
P
javac -nowarn -encoding UTF-8 -cp "$LIB/*:$SDK" -d "$SAL" \
  $(find $AQUI/stub src -name '*.java') $AQUI/PruebaAndroid.java
ABRIR=()
for p in lang util io net text nio lang.reflect lang.invoke util.concurrent; do
  ABRIR+=(--add-opens "java.base/java.$p=ALL-UNNAMED"); done
java "${ABRIR[@]}" -Drobolectric.offline=true -Drobolectric.usePreinstrumentedJars=false \
  -Drobolectric.dependency.dir="$DEP" -cp "$SAL:$LIB/*:$SDK" \
  org.junit.runner.JUnitCore com.widgets.neonblock.PruebaAndroid
