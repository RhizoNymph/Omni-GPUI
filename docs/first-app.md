# Build your first app

Lights controls two lamps with one adjustable property. You will change a scale, add a third lamp, then register the declaration for packaging. Everything runs on sample data.

## Run Lights

After [installing the Linux prerequisites](build.md#linux-desktop), run the following command in the workspace root.

```sh
cargo run --locked --example lights
```

Choose Desk, drag Brightness to 80% and select Bedside. Bedside should still be at 30%. Select Desk again and choose Undo. The value returns to 60%.

![The same brightness setting with pointer and touch controls](screenshots/lights.png)

The [entry point](../examples/lights/main.rs) mounts the app in GPUI with an in-memory connector. The [declaration](../examples/lights/app.rs) contains the data and tasks. Only the entry point depends on the windowing platform.

## Add a lamp

Open `examples/lights/app.rs`. Add a new entry to the vector in `seed()`, keeping both existing entries.

```rust
Lamp { id: 3, name: "Hall".into(), brightness: 40 },
```

Every record needs a stable, unique ID. A label is allowed to change. Using a row's position as its identity would send an edit to the wrong object after sorting.

## Change an interaction

In the brightness quantity, change `step: 5` to `step: 10`. The scale now permits 0, 10, 20 and so on up to 100. Every starting value must land on the scale. Try 43 for Hall to see validation fail, then restore 40.

```sh
cargo test --locked --example lights
cargo run --locked --example lights
```

Select Desk. The touch control now moves from 60% to 70% with one press. The pointer control uses the same steps. Change `Task::Adjust("brightness")` to `Task::Inspect("brightness")` to see a readout instead. Restore Adjust before continuing.

## Package the declaration

The desktop example calls `mount` directly. For the shared packaging commands, add the following module declaration near the top of [src/apps.rs](../src/apps.rs).

```rust
#[path = "../examples/lights/app.rs"]
pub mod lights;
```

Add this arm before the catch-all in `apps::resolve`.

```rust
"lights" => bind(name, target, lights::spec(), lights::seed()),
```

The registry key must match `Spec::key`. Now run the planner and build the desktop host.

```sh
cargo xtask plan --app lights
cargo xtask dist --app lights --targets desktop
dist/lights/desktop/omni-gpui
```

Expect a list on a wide surface and a wrapping picker on the phone. The packaged app uses the shared local store. A change to seed data only affects a new document. See [connectors](connectors.md) to control storage and [build targets](build.md) for web and Android.

## Choose the next example

For a text field whose edits invalidate an approval, follow [Letterpress](../projects/letterpress/mod.rs). For a derived series, see [Gridshift](../projects/gridshift/mod.rs). For a time-based edit with transient playback, start with [Pulse](../projects/pulse/mod.rs).
