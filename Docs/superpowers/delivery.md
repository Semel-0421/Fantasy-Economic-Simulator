# Delivery and verification

WebAssembly builds and GitHub Pages deployments have stopped. Leave the last Pages deployment in place. The target is a native Rust client with a Tauri shell; the V44 desktop shell is not yet connected to the engine.

## Workflows

- `.github/workflows/engine.yml` runs the native engine checks.
- `.github/workflows/web.yml` and `.github/workflows/release.yml` still contain the wasm build steps. The wasm crate is gone, so those jobs fail until they are cut down to the engine-free web checks (`npm run lint`, `npm run typecheck`, `npm test`). That change is on the unmerged `codex/remove-wasm` branch.
- Tags no longer publish a web ZIP or an itch.io build.

## Checks before a push

See [shared rules section 4](agent-rules.md#4-checks-run-by-the-builder-reviewed-by-antigravity). Measure turn time only when the user asks (rule 16).
