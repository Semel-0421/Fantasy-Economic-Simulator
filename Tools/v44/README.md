# V44 optional backend review

[한국어](README.ko.md) · [Screens](gallery.html) · [Evidence](../../Docs/superpowers/research/v44/research.md)

Standalone review only. No integration into the default Rust engine, web app or Tauri. Fetch origin backup/2026-12-16-main and pull Git LFS objects for Tools/v44. Run npm ci --prefix web from the repository root. In Tools/v44 run node prepare.cjs and node server.cjs --test. Use Node 22+, tar, Rust 1.99.1 with wasm32-unknown-unknown and wasm-bindgen-cli 0.2.100 (WASM_BINDGEN can point at the executable). The build extracts commit 737cc8c553ed789f0afd220db53d0ce962bb1b7b into .snapshot, adds the operations read model there and generates local bundles. No built binaries are committed.

With the server running at 127.0.0.1 port 47644, run node check44.cjs and node facilitycheck.cjs 3 from here. Use the web Playwright Chromium installation or set V44_CHROMIUM. Press F for 24 additional commands. Validate ownership, cash and contribution accounting, preview isolation, disclosure boundaries and save restoration. Recruitment remains unavailable. Positive paths for conditional orders including auctions and shorts still require separate checks. Recheck compatibility before porting the binding to another engine. Artwork release clearance is separate.
