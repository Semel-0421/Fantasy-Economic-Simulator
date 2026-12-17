# Company founding, facility management and hiring

## Does founding actually work in the source?

### Takeaway
The Rust command validates and applies a real capital contribution. Facility acquisition is independently available before incorporation.

### Cited Findings
- Local rust-port working files at HEAD 3278c87 include uncommitted changes. Get-FileHash matched both [facility.rs](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/facility.rs#L272) and [player_command.rs](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/player_command.rs#L214) individually against [V42 facility](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/facility.rs#L272) and [V42 dispatch](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/player_command.rs#L214).
- FoundCompany requires a valid headquarters at the player's current node, a valid guidance axis, no existing player company and enough continental coins for the caller-supplied nonnegative cost. Zero is allowed by this validator. It creates a player company, transfers the stake as ShareIssue, attaches existing player facilities, records opening accounts and emits guidance for the selected focus. [Wallet and ownership](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/facility.rs#L30) and [implementation](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/facility.rs#L280).
- Commands cover facility cash transfers, control mode, purchases, expansion, repurposing and request settings. Purchases require an open eligible NPC facility, local presence, valid seller settlement, clear obligations, non-state ownership, valid axis, asking price coverage and sufficient funds. [Commands](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/player_command.rs#L53), [request switch](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/player_command.rs#L173), [purchase](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/facility.rs#L150), [expansion and repurposing](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/facility.rs#L340).
- Tests cover location and invalid focus, acquisition before founding, preview without statement mutation, facility inclusion after application and opening cash and basis. [Validation tests](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/tests/player_commands.rs#L166) and [accounting test](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/stats/founding_tests.rs#L8).

### Inferences
- A fixed founding fee cannot be inferred from test stakes of 17 or 100.

### Gaps
- Static audit only. Tests were inspected without execution. The two source comparisons do not establish binary provenance.

## Can the player hire individual talent or reach company controls?

### Takeaway
V43 disables both management entries. The engine models aggregate labor and travel guards. No named recruit selection or training command surfaced.

### Cited Findings
- V43 documents its separate V42 WASM build and disabled workflows. The management links pass a disabled flag and the town production district is disabled. [Build](evidence/ux-v43/REPORT.md#L5), [menu](evidence/ux-v43/game43.js#L107), [link construction](evidence/ux-v43/game43.js#L116), [town](evidence/ux-v43/game43.js#L256).
- V43 supports generic preview and queue operations. The guards checkbox sends a boolean in Travel, affecting costs and encounter risk. [Bridge](evidence/ux-v43/engine43.js#L35), [travel UI](evidence/ux-v43/map43.js#L143), [risk](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/travel.rs#L129), [fee](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/travel.rs#L202).
- Merchant wage payments and quarterly employment adjustment operate on aggregated purses. The player command enum lacks named recruitment or training. [Labor](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/agents/labor_market.rs#L40), [state](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/agents/labor.rs#L9), [commands](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/player_command.rs#L27).
- Searches for FoundCompany and BuyFacility under both web/src trees located schema entries only. The separate UI-M1 Tauri tree has generic dispatch and command parsing. [Current schema](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/web/src/sim/types.ts#L17), [UI-M1 schema](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/75b1c36da79f51636ace6483d6cee644a676037c/web/src/sim/types.ts#L17), [Tauri](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/75b1c36da79f51636ace6483d6cee644a676037c/desktop/src/main.rs#L26), [parser](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/75b1c36da79f51636ace6483d6cee644a676037c/engine/fes-sim/src/client/transport_orders.rs#L3).

### Inferences
- A complaint about missing access in V43 is supported. Founding has substantial engine support. A named hiring and development workflow would require additional backend capabilities based on the examined command set.

### Gaps
- No playtest or IPC invocation. No Tauri project was located in the current checkout. The separate UI-M1 source does not establish release availability.
