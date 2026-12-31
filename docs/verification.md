# Verification guide

Use `scripts/check.sh` for the normal development loop. It requires a native Rust build environment, rustfmt, Clippy and Z3 on PATH. The verified solver version is 4.13.3. No GUI, network service or emulator is needed for the tests once dependencies are cached.

```sh
cargo test --locked -p omni
OMNI_SEED=42 cargo test --locked -p omni --test contracts replayable_simulation
PROPTEST_CASES=2048 cargo test --locked -p omni --test contracts
cargo test --locked --lib -p omni-gpui
scripts/prove.sh
scripts/check.sh
```

The default check includes all seven application plans and the [field example tests for composition, project scope, pattern edits and audio](../tests/projects.rs). For the additional Linux, browser and emulator scenarios, see the [field guide](gallery.md#reproduce-the-checks).

## What each layer establishes

- [Property tests](../crates/omni/tests/contracts.rs) generate integer ranges and values, logical dimensions, text scales, independent keyboard and touch modes, and sequences of preview values. They check bounded and monotone snapping, idempotence, layout rules and equality of the saved document and undo count after direct entry versus a committed gesture. Proptest shrinks failures. Preserve the reported failing case in a regression test.
- **Deterministic simulation testing (DST)** runs the real session with a virtual clock and transport against an independent model of records, history, previews, revisions and disk contents. Each of 128 seeds runs 600 ticks twice, for 153,600 tick executions. A tick can edit, interrupt a surface, switch record, undo, retry or inject a stale completion. The scheduler delays a write by 1–12 ticks and can fail it. Assertions run during the trace and the two final documents must agree. `OMNI_SEED` selects one schedule. This is a simulation of the application state machine, not a scheduler for OS threads or the GPUI renderer.
- [Bounded exploration](../crates/omni/src/delivery.rs) walks the production delivery graph through three edits and three attempts. It includes retries, conflicts and all previously issued tickets with every receipt type. It deduplicates reachable states. A stale completion must leave the state unchanged.
- [Application tests](../tests/application.rs) exercise rejected commands, read-only fields, stale drafts, preview isolation, two writers, corrupted data and round trips through the native connector. GPUI tests in [ui.rs](../src/ui.rs) and [editor.rs](../src/editor.rs) cover paired edits, touch direction, cancellation, navigation across resize, Unicode boundaries, composition and guarded actions. The three tests in [examples/resolve.rs](../examples/resolve.rs) exercise the original planning experiment separately.
- **SMT proofs** use Z3 to find counterexamples. [delivery.smt2](../proofs/delivery.smt2) checks the base case for every valid saved revision and the inductive step for arbitrary modeled events. Durable revision never exceeds current revision or decreases, saved status agrees with equality, only a matching success advances durability, stale receipts are inert and conflicts remain blocked. [scale.smt2](../proofs/scale.smt2) checks the integer rounding formula for valid i32 endpoints, aligned steps and pre-clamped offsets. Results stay in range and on the grid, preserve order and are idempotent. The driver requires exactly three `unsat` results and fails on errors, timeout or unknown.
- **Boundary of the proofs.** These are manually maintained mathematical models. The delivery proof assumes a single session and correctly routed receipts. The snap proof excludes float-to-integer pointer conversion. Neither proves Rust/model equivalence, storage correctness, eventual delivery, accessibility or rendering. Change the models, implementation tests and simulation together when altering those contracts.

## End-to-end checks

Run `scripts/check.sh --hosts` from the project root. This includes the checks above and builds Studio and Replies for desktop, web, ARM64 Android and x86_64 Android. The test APKs are debug signed. **This command clears the two sample apps' data on the named disposable emulator.** The Android script rejects physical devices and other AVD names. It leaves normal desktop data and browser profiles alone.

In addition to the [build requirements](build.md), install Python 3, Xvfb, libX11, libXtst, FFmpeg with x11grab, a software graphics driver, Node.js and Playwright with Chromium. The tested Playwright version is 1.62.1. Use a local Node install or set `NODE_PATH`. Set `CHROMIUM` only to override Playwright's executable. Put adb and the Android emulator on PATH.

Use a disposable Pixel 5 AVD named `OmniTest`, API 36 x86_64 Google APIs system image, 1080×2340 at 440 dpi, default keyboard and portrait orientation. Create that profile through Android Studio or avdmanager. Start the emulator in a separate terminal and wait until boot completes.

```sh
emulator -avd OmniTest -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader -cores 3 -memory 3072 -port 5582 -no-metrics
```

The default test serial is `emulator-5582`. Override it with `OMNI_EMULATOR`. To repeat one host after building its artifacts, use the following commands.

```sh
python3 tests/desktop.py
OMNI_TEST_APP=inbox python3 tests/desktop.py
node tests/web.cjs
python3 tests/android.py
OMNI_TEST_APP=inbox python3 tests/android.py
```

| Exercised host | Observed checks |
| --- | --- |
| Linux x86_64, X11 on Xvfb | XTest pointer and keyboard events. Studio step and paired undo checked against the file. Replies text and Mark ready. |
| Chromium, WebGL on SwiftShader | Compiled Wasm for both apps. Drag with zero preview writes, paired undo, exact entry, reload, compact touch controls, draft across resize and Mark ready. |
| Android API 36, x86_64 emulator | Step, visible keyboard, exact value, undo, horizontal drag, vertical scrolling, background and resume, accessibility labels, text draft and Mark ready. Values checked in app-private storage. |
| Android ARM64 | Both packages built, aligned and signature verified. No physical-device run. |

The host scripts save screenshots and Android accessibility trees under `target/`. They drive fixed reference sizes. Review coordinates after a layout change. They do not establish browser compatibility beyond Chromium, full screen-reader support, behavior on other Android keyboards, macOS or Windows support, or production release readiness.
