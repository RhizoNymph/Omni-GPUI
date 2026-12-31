# Connect data and save edits

Use [Connector](../crates/omni/src/session.rs) to load an optional typed document and store a revision-checked snapshot. Pass a boxed implementation to `omni_gpui::mount` in your GPUI app, or replace the default local connector in `Host::build`. The included implementations are in-memory and [local](../src/store.rs). Storage is plaintext JSON in `$OMNI_DATA` or the XDG data directory under `omni-gpui`, Android private files, or browser localStorage under `omni.<key>`.

## Edits and delivery

A session owns selection, edits, undo and delivery. Preview values stay out of the saved document. Commit publishes one validated change. A cancelled drag or unchanged value produces no history. Use Escape to cancel, Shift for fine pointer adjustment, the number for exact input and Ctrl/Cmd+Z for committed undo. Drafts enter the document on Done. The status bar distinguishes pending, failed and conflicting saves. Retry is available after failure. A conflict stops writes and retains the local change in memory. Copy any unsaved work before reopening. Invalid or incompatible files are preserved.

The supplied hosts flush synchronously on commit. For an asynchronous adapter, drive `next_write` and `acknowledge` on the owning session with the original ticket. Only one write can be outstanding. A later edit stays dirty when an earlier revision succeeds. Native writers use a file lock and replacement by rename. Browser revision checks cannot make localStorage atomic across tabs. Network sync, schema migration, merging, encryption and recovery of uncommitted edits after process death are outside this implementation.

## Implement a connector

Start with the [Lights example](first-app.md). To keep changes between desktop sessions, replace the connector argument in [main.rs](../examples/lights/main.rs) with this one.

```rust
Box::new(omni_gpui::store::Local::new("target/lights-data".into(), "lights"))
```

Run from the workspace root. Change Desk to 80%, quit and reopen. Inspect `target/lights-data/lights.json`. Use a different directory to test first launch again without overwriting a document.

For another backend, implement the two methods in [Connector](../crates/omni/src/session.rs).

| Operation | Contract |
| --- | --- |
| `load()` | Return `Ok(None)` only when no document exists. Surface any read or decoding error. |
| `store(write)` | Compare app, version and expected revision before replacing the snapshot. Report `Saved` after writing, `Conflict` for a stale base, or `Failed` for a retryable failure. |

## Choose the owner of each change

- A domain command validates and updates one record. Parcel seals an order only after all items are packed.
- A view owns temporary details such as scrolling or the currently visible group of steps.
- A host starts audio, downloads a WAV or performs another external effect. Undo only reverses document edits.
- A live agent integration would need a separate service for requests, cancellation and credentials. Bind responses to the originating project and request, even if the user switches projects. Relay simulates that interaction.

Keep private data out of the public gallery. Browser storage is shared by pages on the same origin. The sample documents use distinct keys, without encryption.
