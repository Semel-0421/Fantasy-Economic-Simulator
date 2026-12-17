# V44 desktop preparation, phases 0–2

[한국어](README.ko.md) · [Command map](commands.csv)

The Rust and Tauri shell embeds presentation assets. It has no simulation, IPC handlers or active saves. All five menus are locked. Tab, Enter and Escape open and close connection help. Play-V44.cmd belongs to the historical runner.

## Build on Windows

Use WebView2, Rust MSVC tools, Node 22+ and Git LFS. From the repository root run the following commands.

```powershell
git lfs pull --include="Tools/v44/art/**,Tools/v44/assets/**,Tools/v44/native/icons/**"
npm ci --prefix web
Set-Location Tools/v44/native
node build.cjs
cargo build --locked
.\target\debug\fes-v44-shell.exe
```

Repeat the Node and Cargo builds after UI edits. Only tooling and localization come from web. Distribution packaging and rights clearance are separate.

- node adapter.test.cjs checks disabled behavior, overlapping requests, lost and invalid replies and slot boundaries. Fixtures stay outside the app.
- node test.cjs checks 1280×720 and 1280×800 offline. Set V44_CHROMIUM to a local Chromium executable if needed.
- node smoke.cjs checks the embedded page in a temporary WebView2 profile with debugging on loopback only during testing. Optionally pass the executable path.

## Integration handoff

The CSV maps 39 commands including 24 additional forms. UI line numbers refer to 872c16b, Rust to 432a4a8 and review notes to 3e34c90. Legacy evidence distinguishes direct assertions, recorded runs, conditional checks, rejection and unknowns. All native actions remain unverified.

The build substitutes native/adapter.js for the parent historical adapter. The port is absent. Only enable features after explicit support is confirmed. The next phase must map the provisional UI responses and slots to the agreed engine protocol including session, request ID, revision, receipt reconciliation and slot recovery. Never infer support from Tauri globals or calculate engine outcomes in the UI.
