# Delivery and verification

WebAssembly builds and GitHub Pages deployments have stopped. Leave the last Pages deployment in place. The target is a native Rust client with a Tauri shell; the V44 desktop shell is not yet connected to the engine.

## Workflows

- `.github/workflows/engine.yml` runs the native engine checks on pull requests, on pushes to `rust-port` and on demand (`gh workflow run engine.yml --ref <branch>`). A push of a work branch starts nothing.
- `.github/workflows/web.yml` (pushes to `rust-port`, manual runs) and `.github/workflows/release.yml` (`v*` tags) run only the engine-free web checks in `web/`: `npm ci`, `npm run lint`, `npm run typecheck`, `npm test`. Browser tests, smoke tests and production web builds have stopped, so a pass says nothing about a playable browser build.
- Tags no longer publish a web ZIP or an itch.io build.

## Checks before a merge

See [shared rules section 4](agent-rules.md#4-checks-run-by-the-builder-reviewed-by-antigravity). Measure turn time only when the user asks (rule 16).
