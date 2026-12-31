# Five field tests for Omni GPUI

Open the [live gallery](https://rhizonymph.github.io/Omni-GPUI/gallery/) to try the five compiled WebAssembly apps. Each tab loads a real GPUI application. The HTML launcher supplies the task prompts and changes the available space. All controls inside the frame come from the shared renderer. Each app has an independent local sample document. Nothing is submitted to an external service.

Start with [Relay](https://rhizonymph.github.io/Omni-GPUI/gallery/#relay) for project-scoped approvals or [Pulse](https://rhizonymph.github.io/Omni-GPUI/gallery/#pulse) for time-based editing. Select **Classic** to compare the same document with the original group layout and **Adaptive** to return. **Pair views** adds a second touch presentation on wide displays. On wide screens, **Narrow view** changes the frame width while keeping the editor alive. **Touch** changes the input mode independently. Use **Done** before switching apps. Switching apps reloads the frame, dropping undo history and any unfinished edit. **Reset sample** in the wide toolbar clears only the selected example's browser document after confirmation.

## Open on a phone

Try [the standard gallery](https://rhizonymph.github.io/Omni-GPUI/gallery/) first. If the canvas stays blank or the connection is slow, choose **Light mode** above the demo or [open the smaller download directly](https://rhizonymph.github.io/Omni-GPUI/gallery/?mode=light). The gallery can switch automatically when the graphics backend fails to start.

Light mode uses native browser controls with the same Rust records, actions, validation and audio mixer. It needs WebAssembly but no WebGL. It shows one column and uses four-step pages in Pulse. Choose **Use GPUI** to return to the canvas and compare layouts. Finish your edit before switching. Saved changes are shared in the same browser, while undo history and playback restart. If the browser blocks storage, light mode may show **Session only**.

## Run the gallery locally

With local web builds in place, run this from the project root and open [localhost](http://127.0.0.1:8765/).

```sh
python3 scripts/showcase.py
```

For a fresh checkout, set up [the build tools](build.md) and run the following commands first.

```sh
for app in gridshift parcel letterpress relay pulse; do
  cargo xtask dist --app "$app" --targets web
done
```

Replace `web` with `all` for Linux, web and ARM64 Android builds. Launch the desktop executable at `dist/<app>/desktop/omni-gpui`. The debug APKs are in `dist/<app>/android/`. Each package has its own storage. The examples use generated or fictional local data.

## What the compiler chose

The [planner](../crates/omni/src/composition.rs) looks for relationships among tasks and groups. It uses the same rules for any application key. The original Gridshift, Parcel and Letterpress declarations are unchanged. To inspect a choice, run `cargo xtask plan --app parcel` or read `dist/parcel/plan.txt`.

| Declared relationship | Wide workspace | Narrow workspace |
| --- | --- | --- |
| Trend with measurements and separate adjustments | Signal plot with a control column and site previews | One plot above the controls |
| Lookup leading to one actionable detail tab | Queue stays alongside the selected record | Navigate between queue and detail |
| Source text alongside a measured draft | Source and typeset proof, notes stay visible during edits | Stacked reading and focused editing |
| History, draft and commands | Conversation and decisions beside project context | Context, conversation and review in one scroll |
| Editable step sequence linked to tempo | Mixer and timing grid | Page through the same bar in smaller groups |

## 1. Gridshift · Continuous feedback

[Open Gridshift](https://rhizonymph.github.io/Omni-GPUI/gallery/#gridshift) · [Source](../projects/gridshift/mod.rs) · [Fleet screenshot](screenshots/field-fleet.png) · [Android](screenshots/gridshift-android.png)

Move a four-hour production batch so Quarry can stay below a 60 kW import limit. Start offset moves the batch relative to 17:00. The battery shifts load from evening to midday. The curve has 24 hourly samples. Negative values mean export.

- Drag the offset while watching the main curve, peak import and headroom. The site previews scale independently. Release once. Check the undo count.
- Try a negative seven-hour offset for a 47 kW peak. Accept the plan, open Fleet and compare signed headroom across sites. Pick a different site directly from a comparison row.
- On touch, swipe across the field name, then swipe vertically from the same position.

**Design question** Can you find the peak and tell how much headroom is left? The curve auto-scales. Its zero line and numeric range matter when comparing edits. This is a deliberately simple energy model with no hardware connection.

![Gridshift with controls beside the import curve](screenshots/field-gridshift.png)

## 2. Parcel · Identity under reordering

[Open Parcel](https://rhizonymph.github.io/Omni-GPUI/gallery/#parcel) · [Source](../projects/parcel/mod.rs) · [After sorting and sealing](screenshots/field-reordered.png) · [Android](screenshots/parcel-android.png)

Find order **P-512** among 512 generated orders. Sort **Left** twice for descending numeric order. The order should appear first with 96 items outstanding.

- Open the order, pack the remainder and seal it. Watch the queue on a wide screen, or return to Queue on a phone. The same order is now on page 43 and still selected.
- Change Packed to 95 by clicking its value, or subtract one item in touch mode. The seal breaks. Undo restores it.
- Try entering more than the requested quantity on a smaller order. The invalid change must leave the order untouched.

**Design question** Is it easier to track one order through a sort using aligned columns or compact summaries? Both are generated by [Lookup](../src/ui/lookup.rs). It renders 12 rows at a time and sorts all records in memory. Saves still serialize the entire document. Remote paging and full-text search would need more work.

![Parcel with a shared queue and detail workspace](screenshots/field-parcel.png)

## 3. Letterpress · Editing and approval

[Open Letterpress](https://rhizonymph.github.io/Omni-GPUI/gallery/#letterpress) · [Source](../projects/letterpress/mod.rs) · [Proof queue](screenshots/field-queue.png) · [Android](screenshots/letterpress-android.png)

Edit five museum labels with different problems. Café starts 13 characters over budget. Ferry has no credit. Type contains a combining accent. Mail has no caption.

- Shorten the Café caption to at most 96 characters. Toggle **Narrow view** while typing. The editor shows a live count of extended grapheme clusters.
- Finish and approve. Verify the status in Proofs. Return to the label, change the credit and see approval clear. Undo should restore approval along with the old credit.
- Compare reading the source notes with editing the caption. Opening a proof row returns to that object.

**Design question** Does keeping the archive beside the editor help? Below 720 logical units the draft gets the full surface. Try crossing that boundary mid-sentence.

![Letterpress with source notes and proof](screenshots/field-letterpress.png)

## 4. Relay · Project and provider boundaries

[Open Relay](https://rhizonymph.github.io/Omni-GPUI/gallery/#relay) · [Source](../projects/relay/mod.rs) · [Backlog](screenshots/field-backlog.png) · [Android](screenshots/relay-android.png)

Run the starter request in Trailhead with Atlas. Switch to Scout before deciding. Open Typecase and run its request with Beacon. Return to Trailhead, add the proposal and check **Backlog**. The task should credit Atlas, while Typecase still has its own pending decision. Undo the approval and dismiss it instead.

The three providers are deterministic local simulations for planning, regression testing and design alternatives. Editing a brief or request changes that project alone. No model calls, credentials, shell execution or external writes are involved. The backlog, conversation and drafts are saved locally in plaintext. Use sample data.

**Design question** Can you tell which project and author own a pending action after switching context? A live connector would also need run IDs, cancellation and a way to handle late events independently of the selected project.

![Relay with a pending decision](screenshots/field-proposal.png)

## 5. Pulse · Editing during playback

[Open Pulse](https://rhizonymph.github.io/Omni-GPUI/gallery/#pulse) · [Source](../projects/pulse/mod.rs) · [Narrow steps](screenshots/field-steps.png) · [Android](screenshots/pulse-android.png)

Play Sketch. Add a bass hit, solo it with **S**, adjust its level and turn solo off. Change tempo, undo a step edit and switch to Blank. Each loop keeps its own data. Switching loops stops playback. **Clear** removes all hits in the selected bar and can be undone. Playback position and the page you are viewing stay out of the document.

Pulse is a one-bar, four-voice step sequencer. Each cell is an on/off trigger at a fixed pitch. It has no microphone recording, arrangement timeline or plug-ins. The synth renders one bar of mono audio at 24 kHz. **Export WAV** downloads a 16-bit file in the browser, writes to `OMNI_EXPORT_DIR` or the temporary directory on Linux, and uses app-specific files on Android. Linux playback needs `aplay`. Live edits restart the rendered buffer at the current phase, so output latency or a brief discontinuity is possible.

**Design question** On a narrow screen, do you want to stay on the steps you are editing while the playhead moves to a different section? Switch **Touch** on and off at 390 logical units to compare four and eight visible steps.

![Pulse playing a loop](screenshots/field-playing.png)

## Reproduce the checks

```sh
scripts/check.sh
cargo test --locked --test projects
# With the gallery running and Playwright available
node tests/projects.cjs
# With Linux binaries built and Xvfb available
for app in gridshift parcel letterpress relay pulse; do
  OMNI_TEST_APP="$app" python3 tests/desktop.py
done
```

[Domain tests](../tests/projects.rs) enumerate all 616 site, start-time and battery combinations, process all 512 orders, verify Unicode boundaries and check invalid lookup declarations. They also test renamed declarations, provider ownership, undo, mixer behavior and PCM output. [Browser tests](../tests/projects.cjs) drive the compiled canvases and assert actual saved values after edits, undo, sorting, resizing and navigation. They check playback phase and the downloaded WAV as well.

For Android, follow the [disposable emulator setup](verification.md#end-to-end-checks). The following test clears only the five example packages on OmniTest. It checks persisted state through the emulator after activating controls by their accessibility labels.

```sh
for app in gridshift parcel letterpress relay pulse; do
  ABI=x86_64 cargo xtask dist --app "$app" --targets android
done
python3 -B tests/projects_android.py
```

Interactive checks used X11 on Linux, Chromium WebGL and the x86_64 Android API 36 emulator. ARM64 APKs were built and signature checked. Physical phones and release builds were not tested.
