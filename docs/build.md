# Build and run

Use [Cargo.lock](../Cargo.lock). This workspace was exercised on Linux x86_64 with Rust nightly-2026-10-02, GPUI 0.3.0 and the pinned gpui-mobile revision in [Cargo.toml](../Cargo.toml). A clean checkout needs the tools below.

| Target | Tools | Output under `dist/<app>/` |
| --- | --- | --- |
| desktop | Rust, GPUI Linux build dependencies for X11/Wayland, fonts and graphics. Pulse playback also uses `aplay` from alsa-utils | `desktop/omni-gpui` for the build host |
| web | `rustup target add wasm32-unknown-unknown` and `cargo install wasm-bindgen-cli --version 0.2.130 --locked` | `web/` with HTML, JS, precompiled Wasm and license |
| android | JDK 17, Python 3, zip, SDK platform 35, build-tools 36.0.0, NDK 30, cargo-ndk 4.1.2, `rustup target add aarch64-linux-android` | `android/omni-arm64-v8a-debug.apk` |

Set `JAVA_HOME` and `ANDROID_HOME` for Android. The default SDK location is `~/Android/Sdk`. The APK includes the matching Java IME and accessibility bridge. For an x86_64 emulator add `x86_64-linux-android` and run `ABI=x86_64 cargo xtask dist --app studio --targets android`. Android uses a local debug key under `target/`. The optional `--release` flag optimizes builds but keeps the APK debuggable and locally signed. These are development builds. Browser builds use GPUI WebGL. Serve the complete web directory over HTTP.

## Linux desktop

Use rustup to install the tested toolchain for this checkout. The planner runs without a display.

```sh
git clone https://github.com/RhizoNymph/Omni-GPUI.git
cd Omni-GPUI
rustup toolchain install nightly-2026-10-02
rustup override set nightly-2026-10-02
cargo xtask plan --app parcel
```

For the visual host, install a C/C++ toolchain, CMake, pkg-config, Clang with libclang, and development libraries for windowing and fonts. On Ubuntu, start with the following packages. Other distributions may package the libraries differently.

```sh
sudo apt install build-essential cmake pkg-config clang libclang-dev libssl-dev \
  libfontconfig1-dev libfreetype-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libx11-dev libxcb1-dev libxcb-xkb-dev libxrandr-dev \
  libxi-dev libxcursor-dev libvulkan1 mesa-vulkan-drivers alsa-utils
cargo run --locked --example lights
cargo xtask dist --app parcel --targets desktop
dist/parcel/desktop/omni-gpui
```

Run `cargo run --locked` for Studio or `cargo run --locked -- --inbox` for Replies. Desktop accepts `--touch` for touch controls and `--single` to start without a second pane. Studio and Replies open paired on wide screens.

## WebAssembly

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cargo xtask dist --app relay --targets web --release
python3 -m http.server 8080 --bind 127.0.0.1 --directory dist/relay/web
```

Open [the local server](http://127.0.0.1:8080/). Enable WebGL and local storage. If the canvas stays blank, check that the server returns the module as `application/wasm` and the JS and Wasm files come from the same build. A standalone web build opens its configured app. The hash `#inbox` on initial load selects Replies. The [hosted gallery](publishing.md) selects by route.

## Android

Install the SDK and tools listed above. Add platform-tools to PATH. Select a device with `ANDROID_SERIAL` if several are connected.

```sh
rustup target add aarch64-linux-android
cargo install cargo-ndk --version 4.1.2 --locked
cargo xtask dist --app pulse --targets android
adb install -r dist/pulse/android/omni-arm64-v8a-debug.apk
```

See [verification](verification.md) for emulator setup and test data handling.

## Package several targets

```sh
cargo xtask dist --app letterpress --targets desktop,web
cargo xtask dist --app gridshift --targets all --release
```

Each package includes the shared registry and starts with the selected app. Keep credentials out of declarations. The build emits `plan.txt` alongside the requested host directories.
