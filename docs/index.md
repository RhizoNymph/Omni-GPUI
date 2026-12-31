# Omni GPUI

Build a GPUI app around what people need to do. Describe the records, actions and relationships once. The same Rust declaration can become a desktop workspace, a browser app or a touch interface on Android.

## Start with a task

Open [Parcel in the gallery](https://rhizonymph.github.io/Omni-GPUI/gallery/#parcel). Select an order, switch to **Narrow view** and open **Pack**. Return to full width. The worklist and the detail now sit together, with the same record selected.

[![Parcel showing the order list and the details of one shipment](screenshots/field-parcel.png)](https://rhizonymph.github.io/Omni-GPUI/gallery/#parcel)

The author declared a lookup with a destination and actions that operate on one order. The planner found that relationship and used the available width to choose between two routes and a split view.

## Choose a path

| I want to… | Start here |
| --- | --- |
| Try the range of interfaces | [Five guided demos](gallery.md#what-the-compiler-chose) |
| Make a small working app | [Build Lights](first-app.md) |
| Understand a layout decision | [Read a compiler plan](reference.md#reading-a-plan) |
| Bring my own data | [Connect a store](connectors.md) |
| Package an app | [Desktop, WebAssembly and Android](build.md) |
| Reproduce the checks | [Testing and proof boundaries](verification.md) |

## What ships today

Omni GPUI is an experimental Rust workspace. The planner validates declarations and provides rules to the shared GPUI renderer. It chooses from a finite set of layouts, and the regular group view handles unfamiliar combinations. You can compare them with **Classic** and **Adaptive**.

The examples use fictional data. Relay simulates agents locally. Pulse is a four-voice step sequencer. The desktop host has been exercised on Linux, the web host in Chromium and the Android host on an x86_64 emulator. The [original proposal](proposal.md) records ideas beyond the current implementation.
