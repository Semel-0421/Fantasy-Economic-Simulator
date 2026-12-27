# M2 and V44 cloud handoff

This is an untested integration branch based on M2 480d61a4. The user requested a push before tests for Claude Code Cloud. No release, merge or production profile changes. See [Korean](CLOUD.ko.md).

## Getting the sources

Use the root of the codex/v44-m2-cloud checkout. Keep the repository layout. The desktop crate reads engine/ and data/ at compile time. This branch includes the full V44 presentation sources, a local copy of the M2 map worker, sea links for large free play and the chapter 3 opening stock correction. The older web/ client is separate.

```sh
git lfs pull --include="Tools/v44/**"
cd Tools/v44/native
npm ci --no-audit --no-fund
npm run build
cargo build --release --locked
```

Use Node 22+, Rust with edition 2024 support, and Tauri 2 host dependencies. LFS must download the PNG files. If the environment has no LFS credentials or objects, report that dependency rather than replacing images. Linux needs WebKitGTK 4.1 and GTK development libraries. A Linux build does not establish Windows packaging or WebView2 behavior. Use the Windows prerequisites listed in README.md. For the portable source set, run node export.cjs with a new, nonexistent destination path outside the checkout. Do not run the combined verify script before the build.

## After the build

Set V44_CHROMIUM to an installed Chromium executable on hosts without Edge. Run npm test, then cargo test --locked from the native directory. Include the web worker and embedded assets in review. On an isolated Windows host build the debug executable with cargo build --locked before running node smoke.cjs and the following PowerShell command.

```powershell
node trip-live.cjs (Resolve-Path 'target/debug/fes-v44-shell.exe').Path
```

Use temporary profiles. Release builds ignore FES_V44_TEST_DIR. Never point a runner at a real save. No tests, builds or launches were run on this candidate before push.

## Integration review

- Follow the private bank flow from counter.js through src/bank.rs, src/counter.rs and src/session.rs. Check preview, cancellation, settlement and receipt balances. Verify rate units, share prices and subscription terms against the engine.
- Follow atlas.js, desk.js, world-map.js and src/atlas.rs. Filter by products, public sites and weekly NPC roles. Inspect three routing objectives, exact remaining stops after transfer, repricing, changed routes, same-turn arrival, refusal, and separate wallets. Only confirm one leg per command.
- In src/slot.rs and src/session.rs review optional itinerary metadata for both free modes and story saves. Keep the replay view unchanged. Test old saves and saves taken during travel on copies.
- Review scenario 3 opening inventory and all three chapters. Keep existing work separate from later backend changes.
- [52 command routes](command-links.ko.tsv) were traced in source only. Build and run in the cloud. Check first purchase, early rejection, renewal and the last valid week at a local owned coin-metal mine. Compare the fee with the grant and reload the ledger.
- In free play check bank rights at private banks and facility and venture rights under bonds and shares. Check partial fills against the issuer-continent wallet, including after divestment. Keep scenario snapshots unchanged.
