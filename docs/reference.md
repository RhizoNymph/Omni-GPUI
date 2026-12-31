# Declare tasks and choose layouts

## Fields and tasks

The sample registry in [src/apps.rs](../src/apps.rs) loads declarations from [projects](gallery.md) and defines Studio and Replies. An author provides a mapping from a named field to a record and declares the tasks that use it. For example, these are the relevant parts of Studio.

```rust
Quantity {
    key: "cutoff",
    label: "Base cutoff",
    scale: PERCENT,
    get: |t: &Track| t.cutoff,
    set: Some(|t, value| t.cutoff = value),
}
```

```rust
Group {
    key: "filter",
    label: "Filter",
    tasks: vec![
        Trend { label: "Simulated cutoff · one cycle", unit: "%", samples: cycle },
        Adjust("cutoff"),
    ],
}
```

1. Implement [Record](../crates/omni/src/plan.rs) for a serializable row with a stable ID. Use `validate` for cross-field rules. Define a `Spec<R>` and an initial `Vec<R>`. Give the document an app key and schema version. Seeds are used only on first open.
2. Supply `Quantity` fields with integer scales, `Prose` fields and `Command` handlers. A missing setter makes a field read-only. Setters mutate a copy, and handlers run only after the availability check. Keep them deterministic and free of external side effects. Commands can update multiple fields atomically.
3. Declare tabs, groups and tasks. Use a dedicated group containing only `Browse` to allow a collection rail. Mixed groups stay together. Add one arm such as `"meters" => bind(name, target, meters(), readings()),` in `apps::resolve`. Match the spec key. Use lowercase ASCII letters, digits and underscores starting with a letter.
4. Run `cargo xtask plan --app meters`, then `cargo xtask dist --app meters --targets all`. The registry is shared between the planner and the hosts. No changes to the renderer, packaging scripts or target entry points are required for another local app.

## Task reference

The planner checks the actual Rust declaration and seed data, including duplicate IDs, scales, references, destinations, write permissions and required text capabilities. It prints sample decisions for four environments. Cargo compiles the application and the planner into each host. At runtime, the same rules run per pane using the current usable size and input mode. The generated `plan.txt` is an inspection report. A window resize never requires recompilation.

| Task | Default presentation | Adaptation |
| --- | --- | --- |
| Browse | Record list next to details | Wrapping picker below 640 logical units, or inside a mixed group |
| Inspect, Adjust | Labeled value, relative drag, exact entry | Touch step buttons and horizontal label drag with vertical scrolling |
| Lookup | Sortable columns with stable record IDs | Summaries on narrow screens, with the same ordering and page |
| Compare | Common-scale bars with selectable records | Labeled rows on compact surfaces |
| Trend | Line with range and units | Sparkline on compact surfaces |
| Passage, Compose | Read-only selection or focused text editor | Same editor entity survives resize and IME occlusion |
| Invoke | Labeled action | Disabled state explains unmet prerequisites |
| Choose | Single choice from a validated set | Options wrap and indicate selection |
| History | Newest-first transcript with speaker and author | Scroll within the available height |
| Sequence | Editable bar, track mixer, transport and WAV export | 4, 8 or 16 steps at once, with separate mixer rows for touch |

[Composition rules](../crates/omni/src/composition.rs) inspect groups and links between tabs when the declaration is checked. A lookup that uniquely targets a detail tab with actions can share one workspace with that detail. A source passage alongside a measured draft can become a proof. An event history with a draft and actions produces a conversation. The [adaptive renderer](../src/ui/adaptive.rs) presents those roles and falls back to the regular group layout when no rule fits. Changing a title or app key has no effect on the decision. Run `cargo xtask plan --app relay` or `cargo xtask plan --app pulse` to see the reasons, widths and resolved components.

[Media types](../crates/omni/src/media.rs) describe attributed events and bounded patterns. Relay uses local provider simulations and per-project approvals. Pulse supports one bar per loop. [Playback](../src/audio.rs) is a host effect. Editing a step changes the saved pattern, while playing, stopping and exporting leave the undo stack alone.

[plan.rs](../crates/omni/src/plan.rs) owns the task vocabulary, checks and rules. [ui.rs](../src/ui.rs) owns the shared colors, typography, grouping, controls and event handling. [editor.rs](../src/editor.rs) handles GPUI text input and UTF-16 ranges. [lib.rs](../src/lib.rs) attaches the platform. Presentation uses IBM Plex Sans for controls, IBM Plex Serif for proofs, a dark canvas and 32 or 44 logical unit control targets. The planner accepts text scale and keyboard availability. The sample hosts currently use 100% text scale and keep keyboard commands available in touch mode.

## Reading a plan

Run `cargo xtask plan --app pulse`. Look up the same tab in each environment. The four reports use 1120 and 390 units for pointer input and 390 and 1000 for touch.

```text
Sequencer · editable timing and transport · second column 0 px
phone / song   collection_rail=false keyboard=false preview_capacity=0
  songs / browse  → Picker
  clock / adjust bpm → Stepper
  tracks / sequence pattern → StepGrid(4)
```

Here the grid shows four steps at a time. Changing the page changes the visible range, leaving the 16 stored positions and current playback time intact. Switch to a pointer at the same width and the smaller targets allow eight steps.

## Predicting a composition

The compiler checks these patterns in order on each tab. Whole groups move together. Width thresholds are logical units after accounting for text scale.

| Pattern | Required declaration | Wide behavior |
| --- | --- | --- |
| Sequencer | Any Sequence | The grid fills the surface. Other groups share a toolbar where space permits. |
| Conversation | History, Compose and Invoke | From 760 units, context moves beside the transcript. |
| Monitor | A group containing only trends and readouts, with both present, plus an adjustment elsewhere | From 800 units, controls sit beside the plot. |
| Manuscript | A passage-only group plus a group containing Compose and Inspect, with no Adjust on the tab | From 720 units, the source stays beside the draft. |
| Review | A lookup-only group and a passage | From 920 units, the index and selected text share a view. |
| Comparisons | Multiple groups containing only Compare tasks | From 920 units, the groups alternate across two columns. |
| Flow | All other tabs | A separate Browse group can become a collection rail from 640 units. |

A second pass follows lookup links. A tab containing just one lookup can pair with a different Flow tab that has an action and no collection of its own. Exactly one lookup must point to that destination. This becomes a **Worklist**. At 920 units or wider both routes are visible. Below that threshold, follow a row to its detail and return using the tabs.

Try changing the title in [Parcel](../projects/parcel/mod.rs) and rerun its plan. The worklist survives. Remove the actions on its detail tab and that relationship disappears. [Regression tests](../tests/projects.rs) cover both cases.
