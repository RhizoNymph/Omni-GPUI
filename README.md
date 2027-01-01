# Omni GPUI

Build a Rust app for Linux desktop, the browser, and Android from one declaration. You define the data, what users can change, and which tasks belong together. Omni GPUI chooses controls and layouts for the available space and input method.

[Developer docs](https://rhizonymph.github.io/Omni-GPUI/) · [Task reference](docs/reference.md) · [Live gallery](https://rhizonymph.github.io/Omni-GPUI/gallery/) · [Lightweight gallery](https://rhizonymph.github.io/Omni-GPUI/gallery/?mode=light)

## Build a stock tracker

You’ll create an app where a user selects an item, edits the number in stock, and sees how many to reorder. The app saves each item’s count and calculates the reorder quantity from it.

### 1. Start in the workspace

Omni GPUI is an experimental Rust workspace. Develop your app in a clone or fork. Install [Rust and the Linux desktop dependencies](docs/build.md#linux-desktop), then run these commands.

```sh
git clone https://github.com/RhizoNymph/Omni-GPUI.git
cd Omni-GPUI
mkdir -p projects/stock
```

### 2. Define your data and tasks

Create `projects/stock/mod.rs` with the following code. Each `Item` has a stable ID so an edit stays attached to the right item even if the list changes order.

```rust
use omni::{Group, Quantity, Record, Scale, Spec, Tab, Task};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    id: u64,
    name: String,
    count: i32,
}

impl Record for Item {
    fn id(&self) -> u64 { self.id }
    fn label(&self) -> &str { &self.name }
}

pub fn seed() -> Vec<Item> {
    vec![
        Item { id: 1, name: "Notebooks".into(), count: 8 },
        Item { id: 2, name: "Pens".into(), count: 35 },
    ]
}

pub fn spec() -> Spec<Item> {
    let units = Scale { min: 0, max: 100, step: 1, unit: "pcs" };
    Spec {
        key: "stock",
        title: "Stock",
        version: 1,
        quantities: vec![
            Quantity {
                key: "count",
                label: "In stock",
                scale: units,
                get: |item| item.count,
                set: Some(|item, count| item.count = count),
            },
            Quantity {
                key: "reorder",
                label: "To reorder",
                scale: units,
                get: |item| (20 - item.count).max(0),
                set: None,
            },
        ],
        prose: vec![],
        commands: vec![],
        tabs: vec![Tab {
            key: "inventory",
            label: "Inventory",
            groups: vec![
                Group {
                    key: "items",
                    label: "Items",
                    tasks: vec![Task::Browse],
                },
                Group {
                    key: "supply",
                    label: "Supply",
                    tasks: vec![Task::Adjust("count"), Task::Inspect("reorder")],
                },
            ],
        }],
    }
}
```

`Browse` selects the record. `Adjust("count")` writes through the setter. `Inspect("reorder")` reads the calculated value. Giving `Browse` its own group lets the planner place the item list beside the details when there’s room.

### 3. Register the app

The planner and all three hosts use [src/apps.rs](src/apps.rs). Add this module alongside the other project declarations.

```rust
#[path = "../projects/stock/mod.rs"]
pub mod stock;
```

In the same file, insert this arm in `resolve` before the final `_ =>` arm. The name must match `Spec::key`.

```rust
"stock" => bind(name, target, stock::spec(), stock::seed()),
```

### 4. Inspect the plan and run it

```sh
cargo xtask plan --app stock
cargo xtask dist --app stock --targets desktop
dist/stock/desktop/omni-gpui
```

The first command validates your app and prints the controls chosen for each environment. Look for `Scrub` on desktop and `Stepper` on a touch phone. You can run the planner without a display.

In the app, select **Notebooks** and change **In stock** from 8 to 15. **To reorder** should drop from 12 to 5. Switch to **Pens** and check that its count is still 35. Choose **Undo** to reverse the notebook edit.

The packaged app saves committed edits locally. `seed()` supplies initial data only when no saved document exists. See [Connect data](docs/connectors.md) to use your own store.

### 5. Build the same app for another target

After installing the [web](docs/build.md#webassembly) or [Android](docs/build.md#android) prerequisites, run the command for your target.

```sh
cargo xtask dist --app stock --targets web --release
cargo xtask dist --app stock --targets android
```

Serve `dist/stock/web/` over HTTP or install the debug APK from `dist/stock/android/`.

## Where to go next

- [Add text input and approval rules](projects/letterpress/mod.rs) by following how an edit clears a previous approval.
- [Plot a derived series](projects/gridshift/mod.rs) by pairing a trend with adjustable inputs.
- [Mount a declaration in an existing GPUI app](examples/lights/main.rs) using an in-memory connector.
- [Understand layout decisions](docs/reference.md) and [test your app](docs/verification.md).
