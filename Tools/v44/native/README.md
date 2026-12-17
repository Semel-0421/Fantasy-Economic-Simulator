# V44 standalone desktop verification

[한국어](README.ko.md) · [39-command audit](commands.csv)

The Rust and Tauri shell embeds UI resources. No simulation, legacy browser runner or active saves are connected. All five menu items stay disabled. Tab, Enter and Escape open and close help and restore focus.

## Isolated Windows build

Install Rust MSVC with rustfmt and Clippy, WebView2, Edge, Node 22+ and npm. Obtain the actual LFS images and icon first. Start at the repository root. Choose a destination that does not already exist.

```powershell
Set-Location Tools/v44/native
node export.cjs D:/FES-work/V44-clean
Set-Location D:/FES-work/V44-clean/native
npm ci --no-audit --no-fund
npm run verify
.\target\debug\fes-v44-shell.exe
```

Export copies shared UI sources, art, embedded font, local names and translations, native code and checks. Edit the branch sources, not the exported copy. Direct verification in the original native folder also works. A cold dependency cache requires package downloads. Launching the executable needs neither Node nor a server.

- node isolation.cjs checks local tool resolution, external imports and the selected Cargo graph. Cross-platform lock entries are not active host dependencies.
- npm run build creates dist using shared UI, the desktop adapter and local sources. The seven locale files originally came from 7465df8. English names provide fallbacks.
- npm test checks unavailable transport, overlapping requests, lost replies, slot boundaries and offline input at 1280×720 and 1280×800. Set V44_CHROMIUM to override Edge.
- npm run verify includes these checks plus formatting, Clippy, a locked build and embedded WebView2 smoke test. Use the default target directory. smoke.cjs uses an isolated test profile and temporary loopback debugging. Capture output is title-native.png.

## Handoff

The CSV maps 39 commands including 24 added forms. UI lines refer to 872c16b, Rust to 432a4a8 and review to 3e34c90. Historical evidence includes four direct successes, six recorded, six conditional, three rejected and twenty unverified. All native commands remain unverified.

Before enabling adapter.js, confirm the engine revision, supported operations and views, request IDs, state revisions, fill reconciliation and slot compatibility. UI responses and slot names in tests are provisional. Do not invent balances or automatically resubmit lost orders. Packaging and distribution rights remain separate.
