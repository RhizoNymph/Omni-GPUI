#!/usr/bin/env bash
# Build a disposable debug APK without requiring a Gradle daemon or release key.
set -euo pipefail
cd "$(dirname "$0")/.."
export ANDROID_HOME=${ANDROID_HOME:-"$HOME/Android/Sdk"}
tools="$ANDROID_HOME/build-tools/${BUILD_TOOLS:-36.0.0}"
platform="$ANDROID_HOME/platforms/android-35/android.jar"
if [[ -n "${JAVA_HOME:-}" ]]; then export PATH="$JAVA_HOME/bin:$PATH"; fi
work=$(mktemp -d "$PWD/target-android.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
abi=${ABI:-arm64-v8a}
cargo ndk -t "$abi" -P 28 -o "$work/lib" build --locked --lib --profile "${PROFILE:-android}" "$@"
# Compile the IME and accessibility bridge from the same revision as the Rust host.
src=$(cargo metadata --locked --offline --format-version 1 --filter-platform aarch64-linux-android |
  python3 -c 'import pathlib,json,sys; print(next(pathlib.Path(p["manifest_path"]).parent for p in json.load(sys.stdin)["packages"] if p["name"]=="gpui-mobile"))')
dir="${OMNI_DIST:-dist}/android"
mkdir -p "$work/classes" "$dir"
javac --release 11 -classpath "$platform" -d "$work/classes" "$src/src/android/java/dev/gpui/mobile/GpuiInputActivity.java" "$src/src/android/java/dev/gpui/mobile/GpuiPlatformView.java" android/OmniActivity.java
"$tools/d8" --min-api 28 --lib "$platform" --output "$work" "$work"/classes/dev/gpui/mobile/*.class "$work"/classes/dev/omni/gallery/*.class
manifest=android/AndroidManifest.xml
if [[ "${OMNI_APP:-studio}" != studio ]]; then
  [[ "$OMNI_APP" =~ ^[a-z][a-z0-9_]*$ ]] || exit 2
  sed -e "s/dev.omni.gallery\"/dev.omni.app_${OMNI_APP}\"/" -e "s/Omni Gallery/Omni ${OMNI_APP^}/" "$manifest" > "$work/AndroidManifest.xml"
  manifest="$work/AndroidManifest.xml"
fi
"$tools/aapt2" link -o "$work/base.apk" -I "$platform" --manifest "$manifest" -A "$src/example/android/gradle/app/src/main/assets" -A assets/licenses
(cd "$work" && zip -q -0 base.apk classes.dex "lib/$abi/libomni_gpui.so")
"$tools/zipalign" -P 16 -f 4 "$work/base.apk" "$work/aligned.apk"
key=target/omni-debug.jks
if [[ ! -f "$key" ]]; then
  keytool -genkeypair -keystore "$key" -storepass android -keypass android -alias debug -keyalg RSA -keysize 2048 -validity 365 -dname "CN=Omni Local Debug"
fi
out="$dir/omni-$abi-debug.apk"
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android --out "$out" "$work/aligned.apk"
"$tools/apksigner" verify --verbose "$out"
