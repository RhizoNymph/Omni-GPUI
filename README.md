# Omni GPUI

Describe what someone should see and change in Rust. Omni GPUI chooses the controls and layout for the available space and input method. The same app declaration runs on Linux desktop, in a WebAssembly browser tab, and on Android.

**[Try the live gallery](https://rhizonymph.github.io/Omni-GPUI/gallery/)** · [Documentation](https://rhizonymph.github.io/Omni-GPUI/) · [Build your first app](docs/first-app.md)

On a phone or a slow connection, try the [lightweight gallery](https://rhizonymph.github.io/Omni-GPUI/gallery/?mode=light). It runs the same app logic using browser controls and needs no WebGL.

## Try a workflow in a desktop browser

1. Open [Parcel](https://rhizonymph.github.io/Omni-GPUI/gallery/#parcel). Sort **Left** twice and select **P-512**, the order with 96 items left.
2. Choose **Pack remainder**, then **Seal parcel**. Watch the order move to the end of the queue.
3. Choose **Narrow view**. Use **Queue** and **Pack** to move between views. The same order stays selected.
4. Choose **Touch**, then decrease **Packed** once. The seal breaks. **Undo** restores it.

Use **Classic** to compare the default group layout with the adaptive one. Choose **Adaptive** to switch back. The gallery saves committed changes in your browser. **Reset sample** starts the current demo over. Use fictional data.

[![Parcel showing a sortable queue beside the selected order](docs/screenshots/field-parcel.png)](https://rhizonymph.github.io/Omni-GPUI/gallery/#parcel)

| Try another app | What to do |
| --- | --- |
| [Gridshift](https://rhizonymph.github.io/Omni-GPUI/gallery/#gridshift) | Move Start offset to −7 h and watch Quarry’s peak fall below 60 kW. |
| [Letterpress](https://rhizonymph.github.io/Omni-GPUI/gallery/#letterpress) | Shorten the Café label to 96 characters. Resize while typing, then approve it. |
| [Relay](https://rhizonymph.github.io/Omni-GPUI/gallery/#relay) | Run a request, switch projects and return to approve it. Providers are local simulations. |
| [Pulse](https://rhizonymph.github.io/Omni-GPUI/gallery/#pulse) | Play a one-bar loop, add a bass hit and export a WAV. |

## Run your first app on Linux

Start with [Rust and the Linux build dependencies](docs/build.md#linux-desktop). Run these commands in a graphical session.

```sh
git clone https://github.com/RhizoNymph/Omni-GPUI.git
cd Omni-GPUI
cargo run --locked --example lights
```

Select **Desk** and drag **Brightness**. With both panes visible, undo from the touch pane. The two views share one document. Lights starts fresh each time you run it.

## Make one change

In [the Lights declaration](examples/lights/app.rs), change `step: 5` to `step: 10`. Run the example again and tap **+**. Desk now goes from 60% to 70%. Both controls use the scale you declared.

To inspect the layout choices for a full app and run it locally, try Parcel.

```sh
cargo xtask plan --app parcel
cargo xtask dist --app parcel --targets desktop
dist/parcel/desktop/omni-gpui
```

Continue with [your first app](docs/first-app.md), [building for web or Android](docs/build.md), or the [full documentation](https://rhizonymph.github.io/Omni-GPUI/).
