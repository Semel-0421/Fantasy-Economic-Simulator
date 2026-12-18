# S1 bridge timeout · 2026-12-16

Codex Builder, effort unknown. codex/ui-m1-p3 on 7107e64. Index tree ed53a12f7a046d283fad20cafe96183cad7e487b unchanged. No implementation, gate waiver, commits or push. One isolated diagnostic after the user requested investigation. Antigravity J-581f3245 recommended phase tracing. Final review via agy CLI conversation d963011b-96f0-4d5e-a916-b05c86bd37d7 after MCP disconnected.

## Evidence

- Previous web/tests/bridge.test.ts:95–108 failure in ../vitest20.log, 771.279 s. Frozen P2 D:/fes-ui-m1-work/t7focusFinal.log and t7web.log show 93.284 and 105.986 s. No controlled comparison. Source bytes for bridge.test.ts, host.ts, bridge.ts, prepare.mjs and package-lock.json match across these checkouts today. WASM differs.
- Scratch copied sources, data and optimized bindings. Only added timestamps around host.handle, replies and assertion checkpoints to the test copy. Scoped typos exit 0. Unchanged test settings, data, WASM and 240 s limit. Single-case filter, Vitest 3.2.4 exit 1, 20 unrelated tests excluded. Scratch and dependency junction removed. Native S1 7/7 and Rust ui_transport 2/2 are separate evidence.
- The case lasted 757.347 s. Free start id 1 took 4.786 s. Scenario id 2 took 752.491 s synchronously (7505.8363–759997.3163 ms), about 99.36% of the case. Host logged ok=true immediately before posting, with no checkpoint before original line 97. No evidence of receipt by the bridge or execution of any S1 view, subsequent next or contract assertion.
- web/tests/bridge.test.ts:32–49 uses a same-thread MessageChannel. web/src/sim/host.ts:21–44 calls session.dispatch before returning a promise. Vitest runner dist/chunk-hooks.js:1852–1890 cannot interrupt synchronous work and also checks elapsed time at resolution. The recorded time includes the host call. This is not a measurement of native Steam startup.
- engine/fes-wasm/src/lib.rs:264–277 → engine/fes-sim/src/client/transport.rs:176–238 → builder.rs:139–166,245–285. Fullscale config.csv:252–253 plus data/scenarios/s1_first_venture.ron:7–11 imply 20 prehistory and 33 warmup advances. No breakdown inside this call. Test input omits history_events.csv and eras.csv. web/src/data/files.ts includes optional history_events.csv. No causal link established.

## Disposition

Antigravity recommends no more identical reruns. Engine owner should isolate loading, pipeline initialization, opening assignment, prehistory, warmup, finalization and serialization before choosing a repair. Evaluate nonblocking dispatch separately from engine cost. Separate quick contracts from the expensive S1 integration only if both remain mandatory. No timeout relaxation, fixture change, or new execution authorized here. §3.5 stays blocked.

## Artifacts

D:/FES-work/ui-m1-p3/logs/s1diag21/ · phases.log · vitest.log · vitest.exit · antigravity.txt

WASM SHA-256 50831A99CEEB84EB8B469EF77339F333A44B6C49D76EC890969D039C228C14B3

`node node_modules/vitest/vitest.mjs run tests/bridge.test.ts -t "runs a scenario: intro, objectives, the offered contract accepted, results" --testTimeout 240000 --bail 1`
