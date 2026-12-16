# Windows desktop direction

2026-12-04 · User direction and prototype record · [Korean](08_Windows_Direction.ko.md)

## Confirmed direction

Windows desktop is the primary game target. Explore a more substantial economic game with desktop-sized views, keyboard and mouse controls, and room to inspect a large world and its trade data. The map zoom and visitable locations remain applicable design work. Browser payload and mobile layout are no longer requirements for these desktop experiments.

The Windows version retains the project's pixel-art direction. In-game location scenes use pixel artwork for backgrounds and interactive objects, with crisp scaling as the window grows.

The location prototype gives the stall, cart, gate, guild, finance, and journal their own backgrounds and controls. The market, cart, and gate retain their connected actions. The guild shows local supply contracts for inspection, finance shows balances, and the journal shows this session's actions.

## Prototype

The local Windows x64 prototype uses a native WPF window and an isolated Rust subprocess. The UI and engine exchange JSON lines over standard input and output on the same machine. The prototype uses the existing Rust rules, full-scale world files, and Korean display-name tables. It supports searching and selecting locations, zooming and panning the route view, inspecting market quotes and cargo, buying and selling, ordering travel, and advancing the weekly clock.

The full-scale dataset loaded with 1,580 nodes and 3,150 directed routes. An automated run exercised the packaged Windows app at turns 20–23, including read-only remote selection, a real purchase that added cargo, advancing a week, and a travel order. The route display uses schematic positions because the engine's map view has no terrain coordinates.

## Open decisions

WPF and the subprocess protocol are choices for this prototype. The production client, geographic renderer, save compatibility, and turn order interface are open. Each accepted trade or travel command in the prototype advances one week. The prototype runs from a fixed seed, starts after the simulation's prehistory, and keeps session progress in memory.
