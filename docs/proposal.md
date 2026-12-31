# Omni GPUI · One app declaration, several presentations

> This is the original proposal. See [the reference](reference.md) for the working Rust API and build commands, and [verification](verification.md) for verification. The proposed syntax and roadmap below are historical.

**Design proposal.** An app author should be able to write “compare cutoff across tracks and let me adjust the selected track” without choosing a chart, a slider, a sidebar or a sheet. Give them a typed Rust vocabulary for the task. Give the design team ownership of the presentation rules. Keep GPUI as the renderer and event system.

Two questions shaped the proposal. Can a continuous edit survive a change of surface? Can text, selection and action scope survive a change of layout or input system?

## What building an app feels like

This is the proposed API, in Rust-like notation. A connector exposes a domain model, which can be local, remote or simulated. The declaration chooses what is useful. Every name such as `cutoff` or `set_cutoff` below denotes a typed handle supplied by that model.

```rust
let tracks = studio.tracks();
let active = selection("track", tracks.by_id());
let t = tracks.at(active);

app("Studio")
    .tab("sound", "Sound", [
        browse(tracks).select_into(active),
        group("filter", "Filter", [
            trend(t.effective_cutoff.samples()).over(one_cycle),
            adjust(t.cutoff).write(t.set_cutoff).preview(t.audition_cutoff),
        ]),
        group("tone", "Tone", [
            adjust(t.wavetable).write(t.set_wavetable),
            adjust(t.gain).write(t.set_gain),
        ]),
    ])
    .tab("compare", "Compare", [
        compare(tracks, by(track.name), measure(track.cutoff))
            .select_into(active).open("sound"),
    ])
    .action(undo(studio.history()).scope(Workspace))
```

The app chooses a **question**. A time series supports looking up a sample, following a trend, comparing periods or detecting a limit violation. Those need different displays. Supply a useful default for an unambiguous request like `inspect(temperature)`. Require a question or use a lossless labeled list when the meaning is ambiguous. Never invent an aggregation, a missing unit, a threshold or a write permission.

The same vocabulary should cover the draft editor. A section selection determines both the passage and the destination for an edit. A filtered view has its own count. Assembly uses the conversation's domain order.

```rust
let sections = conversation.sections();
let selected = selection("section", sections.by_id());
let section = sections.at(selected);

tab("replies", "Replies", [
    browse(sections.filtered_by(filters)).select_into(selected)
        .empty("No messages", paste).no_matches("No matches", clear_filters),
    group("respond", "Respond", [
        passage(section.incoming, section.revision).on_range(inspect_range),
        compose(section.reply).write(section.edit_draft),
        action(section.mark_ready).when(section.can_mark, section.reason),
    ]),
    status(conversation.local_save, conversation.remote_ack),
    action(conversation.preview_ready).primary().count(conversation.ready_count),
])
```

Define Paste once. Invoke it from the empty state, a local action or a shortcut. Preview, copy and mark as sent are separate commands. A failed copy leaves the preview open. The platform cannot infer permission to send.

## Where the compiler stops

| Stage | Input → output | Decisions |
| --- | --- | --- |
| Declare | Typed Rust builders → application description | Data sources, IDs, tasks, groups, relationships, actions and effects. No window handles. |
| Check | Description + target inventory → checked plan | Type and unit compatibility, reference resolution, write bindings, unique keys, available host implementations and fallbacks. |
| Resolve | Checked plan + live measurements + previous surface → presentation | Which regions are adjacent, which controls fit, how to enter a value, where actions live and what should stay mounted. |
| Render | Presentation + projected values → GPUI elements and host controls | Focus, layout, drawing, gestures and accessibility. Emit typed intents back to the shared session. |
| Package | Shared app + target adapter + assets → release artifact | Cargo and platform tooling build each supported target. This is a separate build step from live resolution. |

Start with ordinary Rust functions. Let Rust check generic types. Run a pure `check(spec, target)` in tests and the build command for each requested target. Also check at startup for dynamically registered content. A Rust builder alone does not run the whole checker during compilation. A build tool can emit a validated plan and diagnostics later. Avoid a second source language, generated per-screen Rust and a general constraint solver until there is a demonstrated need.

The plan contains stable task IDs, dependency edges, command bindings and the **eligible** presentations for each task. It can be plain Rust data. Keep closures, live connector instances and GPUI entities in registries keyed by ID. Do not put records, secrets or handles in a distributable plan. Check multiple possible screen sizes even when building only one target.

Example diagnostics should be specific enough to fix.

```text
sound/filter/cutoff    Cannot bind SetGain(Decibels) to Cutoff(Percent).
replies/respond/draft  Android has no verified composition adapter or equivalent fallback.
compare/by-track       Comparing multiple units requires an explicit conversion or separate groups.
```

A missing mandatory capability fails the target check. A permission that may be denied at runtime needs an explicit recovery path. Optional features can degrade only when the app has supplied an acceptable alternative. Report build results per target.

## Bindings and state ownership

| Contract | Required information |
| --- | --- |
| Source or query | Keyed records or samples, revision, ordering, paging or subscription lifetime, loading and failure state. Include timestamps and gaps for a series. |
| Property | Stable key, value type, unit, bounds, step, parsing, formatting, reset rule, domain validation and availability. Bind it to an object ID. |
| Selection | Single or multiple IDs, scope and fallback if an item disappears. Keep selection separate from sorting, filtering and scroll offsets. |
| Edit | Typed property address, allowed write, preview policy, validation and commit boundary. A computed value is read-only unless a write mapping exists. |
| Action | Stable command ID, target and scope, input, availability with reason, effect, confirmation policy and undo policy. Recheck at dispatch. |
| Result | Changed keys, new revision, explicit follow-up effects, failure or conflict. Distinguish local durability from remote acknowledgement. |

**Read path.** An adapter turns a file, service or engine into keyed projections. Subscribe only while needed. A new selection cancels or supersedes outstanding reads. Discard results for old keys or revisions. Update just the affected value or collection. A new sample should rarely trigger layout planning.

**Write path.** Control → intent with captured ID and revision → session validation → domain command → changed projections → persistence or outbound effect. One handler serves every presentation. Keep credentials and privileged operations behind the appropriate service boundary. A UI permission is never the only check. Do not replay non-idempotent commands automatically after reconnecting.

**Three IDs.** `cutoff` names a definition. `(track_42, cutoff)` names a value. `(window_2, sound/filter, track_42, cutoff)` names a mounted editor. Two views can share the value and history while retaining independent focus.

**One gesture.** Begin captures the address, revision and old value, and grants one active writer. Valid previews update both surfaces and any preview sink. Commit one changed base value, one undo entry and one save request. Cancel restores the previous preview sink value. A no-op produces no write. Ignore stale gesture events. Cancel on lost capture, target deletion or interruption. Reject conflicting revisions and preserve a recoverable draft. Save failure leaves a visible dirty state. Undo is a new durable change. External effects need their own semantics.

**Different lifetimes.** The application owns durable records and invariants. The shared session owns selection, commands, provisional values and history. Each surface owns its route, focus, preferred split and scroll. The active text control owns composition. Persist completed draft edits incrementally and group history by typing session. A keyboard appearing or a reflow must never submit a draft. Store durable IDs and intent for restoration. Recreate handles locally. Cross-device sync is separate work.

## Design language and component library

Use three layers. App authors use the task names in the left column. Component authors implement the other two columns from shared primitives. Each presentation must document its required data, accessible name, value and actions, input paths, size needs, disabled states and fallback.

| Task | Roomy presentation | Compact or alternative presentation |
| --- | --- | --- |
| Inspect a quantity | Aligned label, tabular value, unit and optional reference | Inline value and details |
| Follow a continuous measure over time | Labeled line, gaps preserved, exact values on demand | Sparkline, time range and accessible sample list |
| Compare a measure by category | Aligned bars and exact values on one scale when a zero baseline is meaningful | Ordered value rows with the same units and scope |
| Browse records and inspect one | Collection alongside detail | List → detail with Back, or a picker for a small set |
| Adjust a bounded value | Scrub or drag, arrow keys and exact entry | Large steps and exact entry, optional horizontal drag |
| Choose one option | Visible choices when labels fit | Picker, searchable for many options, keys constrained to the set |
| Read or compose prose | Selectable passage next to a multiline editor | Focused editor with a route back to source |
| Invoke a scoped command | Local action, menu and shortcut | Labeled primary action and visible overflow |
| Report persistence | Persistent status with details and recovery | Short state label and the same recovery actions |

Use a labeled table for precise multi-field lookup. Preserve missing observations as gaps. Ordering and aggregation require domain approval. Keep charts and equivalent text or tables on the same projection. Avoid switching controls when a live record count oscillates around a threshold.

**Grouping is a relationship.** A tab is a named destination with stable restoration and back behavior. A group says “read these together.” A master selection scopes dependent detail. A comparison needs a common scale or aligned values. A sequence implies order. A primary action stays reachable with its prerequisites. Declare exceptional requirements such as simultaneous visibility only when the task actually needs them. The framework can split, stack, collapse or route to detail while preserving those promises.

**Visual grammar.** Start with the the draft editor sample theme. Define roles once and generate Rust and CSS from them. Candidate dark roles are canvas `#171a20`, text `#e1e6ee`, secondary text `#9ea8b8`, separator `#323742` and accent `#99bcff`. Add panel, raised, selection, focus, danger and live signal roles. Use a 4-unit spacing scale, a 14-unit starting body size, tabular numbers and a consistent value column. Scale text with preferences. Separate visual density from the hit region. A focused control has a ring, a selected row has a marker and an invalid value has a reason. Keep base values visually distinct from live modulation. Verify contrast, zoom and reading order in each host.

**Primitives.** Share label/value rows, focus rings, selectable rows, field shells, action triggers, separators and status text. Put navigation, inspector, comparison and editor compositions above them. Allow a specialized GPUI canvas for a timeline or graph through the same selection, commands, measurements and accessibility contract. Evaluate third-party primitives individually.

### Deterministic planning

1. Filter by task, value, permissions, required operations and accessibility. Keep each command reachable once in the focus order for its location.
2. Ask the host which implementations work. Track touch, precise pointer, hover, keyboard and text input independently. Check safe areas, keyboard occlusion, text scaling and reduced motion.
3. Measure candidate compositions inside the allocated region. First fit the primary task and navigation. Move secondary actions to overflow, then collapse supporting groups or switch to a detail route. Measure children against the resulting space.
4. Prefer the user's supported density and saved arrangement. Use a documented tie-break order and a small margin before switching back. Keep valid active editors mounted. Defer disruptive swaps during composition or capture.
5. Diff by stable ID. Restore the caret, focus and previous split when temporary constraints lift. Log the winning rule and rejected alternatives in a gallery inspector.

A narrow desktop pane can receive keyboard commands. A large touch tablet can display parallel panes with larger targets. A web app can be either. Changing transport or platform by itself should have little visual effect.

## Hosts and release outputs

| Host | First implementation | Proposed output |
| --- | --- | --- |
| Desktop | GPUI window, session entity, focus and key contexts, native storage adapter. Start on Linux. | Native executable and assets per OS and architecture, then platform packaging. |
| Web | Single-threaded GPUI WASM shell. Prefer native browser controls for selection, composition and accessibility as needed. | A versioned site with HTML, JS bindings, optimized `.wasm`, CSS, fonts and assets. |
| Android | Pin a compatible gpui-mobile revision. Bridge lifecycle, touch cancellation, insets, IME, accessibility and system Back. | Native library per supported ABI in a Gradle app. Debug APK for testing, signed APK or AAB for distribution. |

The browser compiles and instantiates the delivered Wasm module. “AOT” can describe compiling Rust to Wasm before deployment. A portable browser release is a site bundle. See [MDN on Wasm loading](https://developer.mozilla.org/en-US/docs/WebAssembly/Guides/Loading_and_running) and [Android's build guide](https://developer.android.com/build/building-cmdline).

**One release command.** Aim for `cargo xtask dist --app studio --targets all`. This is a proposed interface. Let the app manifest list its supported hosts and map logical connector names to implementations. For example, a `projects` connector could bind to desktop files, a browser database or Android app storage. Run the same fixture against every implementation. Build each host on a runner with its required SDKs. Collect outputs under `dist/studio/<version>/<target>/` with the app revision, plan version, asset hashes and capability report. A missing required target makes the overall release incomplete. Keep signing separate from local development.

For the web hybrid, compute one geometry snapshot for GPUI and DOM controls. Keep the focused native node stable, queue callbacks outside render/input reentrancy, and prevent duplicate accessible controls. Bind ranges to source ID, revision and unit. In `A😀B` the emoji is UTF-16 range `[1, 3)`. Reject stale ranges and surrogate splits. Define grapheme behavior before exposing text cuts.

**Compatibility evidence.** The original proposal targeted GPUI 0.3.0. The [0.3.0 platform source](https://github.com/zed-industries/gpui/blob/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9/crates/gpui_platform/src/gpui_platform.rs) provides desktop and web entry points. The [mobile manifest](https://github.com/itsbalamurali/gpui-mobile/blob/main/Cargo.toml) pins GPUI 0.3.0. Its [task list](https://github.com/itsbalamurali/gpui-mobile/blob/main/TODO.md) flags assistive technology and text input work. Treat that as a reason to test early. This is source evidence only. Check each target's resolved Cargo features and duplicate dependencies before choosing a lockfile. Keep the web threading feature explicit and use a minimal mobile feature set.

## First proof and exit criteria

Start with modules in one library and thin target entry points. Extract crates when dependencies require it. Put typed declarations in `spec`, pure checks and planning in `planner`, transactions and subscriptions in `session`, primitives and GPUI presentations in `ui`, and OS code in `hosts`. Give the gallery a local fixture and a way to vary space and input independently.

1. **Check the hosts early.** On each target open a window, edit text including IME, expose a named action to assistive technology and log cancellation. Record what actually works. A missing capability should show up in the target report before building a catalog.
2. **Prove the edit loop.** Display two views of the same two-track fixture in one desktop process. Wavetable and cutoff are 0–100% in integer steps. Gain is 0–42 dB. Preserve the synthesizer’s normalized cutoff. Use the original legacy adapter mappings and test round trips. Display bypass and a synthetic effective signal.
3. **Prove alternate tasks.** Compare base cutoff across tracks and show the effective series for one track. Select a comparison row to inspect the same ID. Reflow the inspector and insert a row during an edit. A hundred previews produce zero saves, release produces one undo entry, and undo from the other surface restores both. Cancellation and modulation produce no history.
4. **Prove portability.** Mount the compact inspector on Android. Verify vertical scrolling across a horizontal editor, interruption, exact entry above the keyboard and system Back. Run the same declaration on web at wide and compact widths with pointer and touch. Device results belong in separate columns from successful builds.
5. **Try to break the abstraction with prose.** Add the draft editor's selectable passage, draft, scoped actions and persistence status. Test composition through resize, emoji ranges, duplicate action dispatch, denied clipboard, offline edits and conflicts. A renderer change must leave the draft and history intact.

Stop expanding the API if an app needs screen coordinates, platform branches or parallel handlers to express an ordinary task. Identify the missing semantic or host capability first.

### Runnable starting point

[examples/resolve.rs](../examples/resolve.rs) is a standalone experiment. It prints decisions for both domains across three simulated environments. The thresholds are examples, the enum values stand in for connector handles and the phone's missing long-text adapter is intentionally simulated. It exercises the runtime choice only. It does not implement the proposed builder, validation pipeline, writes, GPUI renderers or packaging.

```sh
rustc --edition 2024 examples/resolve.rs -o /tmp/omni-plan
/tmp/omni-plan
rustc --edition 2024 --test examples/resolve.rs -o /tmp/omni-tests
/tmp/omni-tests
```
