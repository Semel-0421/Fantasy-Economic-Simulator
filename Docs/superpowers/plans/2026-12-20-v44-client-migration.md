# V44 native client: migration to the current engine

2026-12-20 · Planner (Claude) · [한국어](2026-12-20-v44-client-migration.ko.md)

**Goal.** Move the Tauri 2 desktop client (Steam, Windows) from the engine it was built on to the current Rust engine. Say, command by command and view by view, what breaks, who fixes it and in what order, so that screen work starts beside engine work.

**Owners (user, 2026-12-20; execution plan section 11).** Codex builds the frontend, Claude the backend. The whole client is Codex's: the shell's Rust in `Tools/v44/native/src`, `Cargo.toml`, `Cargo.lock`, and the HTML, CSS and JS in `Tools/v44/` and `Tools/v44/native/*.js`, `*.css`, the JS tests, text and layout. `engine/` is Claude's: what the client needs from the engine is asked for in the issue and built by a Claude session. Nobody reviews their own commit: Claude reads the client work, Codex the engine work. This plan first gave the screen tasks to Claude; the user corrected that on 2026-12-20.

**Fixed for this plan (not reopened).** Native only: no wasm, web build or browser bridge. D2: a purchase can be cancelled in the turn it was made. D11: a receipt is cancelled whole. D12: no turning back on a trip. DEC-151: the toll is a travel pass paid at departure, never refunded. Other towns show only the last seen quote and its age. Bank and coinage screens are stage UI-M4 and wait for the `privateBanks` (A6) and `coinage` (B4) views.

## 1. Sources

| What | Where |
|---|---|
| Client | `D:/FES-work/v44-phase3`, branch `codex/v44-native-coverage` at `5373a63e`. Client in `Tools/v44/`, shell in `Tools/v44/native/`. |
| Old engine (what the client links) | The same clone, `engine/`. It is review baseline `432a4a8` plus the wasm removal `701cfbac` (only build files, `parallel.rs`, `pipeline.rs`, `probe.rs`, `replay.rs`, `simulation.rs`, save helpers; no command or view change). |
| Current engine | `D:/FES-work/plan4-base`, ref `origin/claude/plan4a-impl` at `f814cf83`: V44 trade core groups 1 and 2, V44 Plan B, Plan 4 packages up to A5. Merge base with the client's engine: `432a4a8`. |
| Documents | native plan `origin/backup/2026-12-19-v44-native-prep:Docs/superpowers/plans/2026-12-17-v44-native.md`; handoff and plan `origin/codex/v44-claude-handoff:…/2026-12-18-v44-claude-{handoff,plan}.md`; trade core rev 7.2 `origin/claude/v44-backend-review-plan:…/2026-12-18-v44-trade-core.md`; on the ref: `2026-12-19-v44-plan-b.md`, `2026-12-14-plan4-execution.md` §11, `AGENTS.md`, `Docs/superpowers/agent-rules.md` §4. |

The client clone has one uncommitted change: an untracked `MEMORY.md` (931 bytes, an agent's note of the clone's state). Leave it.

## 2. Baseline: the client today

**Engine link.** No worker, no transport to another process. The shell is a Rust crate that links the engine directly: `Tools/v44/native/Cargo.toml` depends on `../../../engine/fes-sim` (feature `scenario`) and `../../../engine/fes-data`. Data is embedded at build time from `data/free` (free mode) and `data/fullscale` (scenarios) by `include_str!` in `src/trade.rs:16-45`. The engine runs on the Tauri thread pool (`src/main.rs:27-40`, `spawn_blocking`).

**Transport.** One Tauri command `desktop` (`src/main.rs:27`) takes `{session, version, id, op, payload}` and returns `{id, session, version, ok, value|error}`. Protocol 3 (`src/session.rs:44-50`): `hello` opens a session with a new UUID; ids must rise; a stale `version` is refused; the last mutating reply is kept and re-read by `receipt` after a timeout (`adapter.js:39-66`, `session.rs:56-67`). The JS side is `Tools/v44/native/adapter.js` (`window.gamePort`).

**Ops (23).** `hello`, `receipt`, `readSlot`, `readStory`, `view`, `save`, `start`, `load`, `storyStart`, `storyResume`, `contract`, `preview`, `buy`, `sell`, `previewTravel`, `travel`, `advance`, `previewTake`, `take`, `previewBusiness`, `business`, `previewCounter`, `counter` (`session.rs:84-99`, `:140-200`, `:225-290`). Every mutating op except `save` and `contract` queues one command and steps one week.

**Command routes in the shell.**

| Shell module | Commands |
|---|---|
| `src/trade.rs` (`buy`, `sell`, `preview`) | BuyGoods (`pay_from_deposit: false`), SellGoods |
| `src/journey.rs` (`travel`, `advance`) | Travel |
| `src/orders.rs` (`take`) | TakeRequest |
| `src/business.rs` (`business`) | FoundCompany, BuyFacility, MoveFacilityCash, SetFacilityControl, SetFacilityRequests, ExpandFacility, RepurposeFacility, MoveCargo |
| `src/counter.rs:9-115` (`counter`) | ConsignGoods, WithdrawConsignment, JoinGuild, MoveGuildHallCargo, BankTransfer, Exchange, TakeLoan, RepayLoan, BuyPlot, SellPlot, BuyShip, SellShip, BuyLicense, BuyTradeLicense, Bid, BuildRoad, SetDisclosure, Lobby, BuyBond, SellBond, BuyShare, SellShare, BuyVentureShare, SellVentureShare, BuyShortLicence, SellShort, CoverShort |

That is all 39 rows of `commands.csv`. The CSV's `screen_source` column points at the legacy controllers (`finance43.js`, `business.js`, `extended.js`, `trade43.js`, `map43.js`, `game43.js`); the native build strips their `<script>` tags (`build.cjs:14-19`). The shipped screens are `native/desk.js` (desktop, market, ledger, save), `atlas.js` (hex map), `journey.js` (route book, request board), `company.js` (company desk), `counter.js` (업무·금융), `insights.js` (F2 reports), `story.js` (chapters), `preferences.js` (F10).

**Engine reads.** 13 view functions: `views::{purse, cargo, map, requests, shares, consignments, exchange, licences, player_bills, caravans, chronicle, company_filings, newspapers}`; `preview::position`; `Simulation::{preview, preview_queued, step, queue, save, load}`; `TurnReport` and `SimEventRecord`; `stats::office::office_table`. The shell also reads about 40 engine components and helpers directly (MarketStore, FacilityTable, PlayerState, CargoTable, GroupTable, LandState, NodeBanks, asset prices, `commands::support::*`). All 150 imported names still exist at `f814cf83`.

**Saves.** In `app_local_data_dir` (debug: `FES_V44_TEST_DIR`): `profile.lock` (one process, `slot.rs:10-24`), `free-v1.slot` = magic `FES-V44/free/1`, JSON header `{week, data hash, ledger}`, engine bytes, SHA-256 (`slot.rs:46-90`); `story-v1.slot` = command log replayed on load, checksum over the log and the rebuilt view JSON (`session.rs:365-410`).

**Language.** Screen text is Korean, written in the JS and in the shell's error strings. `native/locale/` holds only name data (`en`, `ko`) and the Korean scenario translator, bundled by `build.cjs:47-53`. No UI catalogue.

**Wasm.** No wasm in shipped code. `isolation.cjs` and `test.cjs` already fail on wasm, Worker, IndexedDB and `engine43`. `Cargo.lock` lists `wasm-bindgen` crates; they come from Tauri's dependency graph and `isolation.cjs:15` checks they are not in the Windows build graph (not re-run here). `README.ko.md:5` still names the "WASM 제거판"; that is text only.

## 3. Gap table: commands

Engine paths are at `f814cf83`, under `engine/fes-sim/src/commands/`. "Same" means the struct, its fields and its validate rules did not change in a way the screens see (checked by diffing the struct and its `impl Command` against `432a4a8`). Every command can now return a coded refusal (`CommandResult::Rejected`, see row X1).

| # | Client name | Engine (path::symbol) | Difference | Owner | Size |
|---|---|---|---|---|---|
| 1 | BankTransfer | `bank.rs::BankTransfer` | Changed: the national bank serves only a company (`company_branch`, code `NeedsCompany`); withdrawal uses the deposit left after open purchases (`free_deposit`). A player without a company deposits through `PrivateBankTransfer` (A6). | Codex | M |
| 2 | Exchange | `bank.rs::Exchange` | Same | — | — |
| 3 | TakeLoan | `bank.rs::TakeLoan` | Changed: new field `lender: i32` (a `LenderId`: nation, or `!group` for a private bank); national lender only for a company. `counter.rs:44` does not compile. | Codex | M |
| 4 | RepayLoan | `bank.rs::RepayLoan` | Changed: as TakeLoan. `counter.rs:45`, `services.rs:109` (loan found by `nation`) must use `lender`. | Codex | M |
| 5 | Bid | `bank.rs::Bid` | Same | — | — |
| 6 | BuyBond | `bonds.rs::BuyBond` | Same fields; the offer now comes from `bond_desk::resale_offered`. Not verified for screen effect. | Codex | S |
| 7 | SellBond | `bonds.rs::SellBond` | Same | — | — |
| 8 | MoveFacilityCash | `facility.rs::MoveFacilityCash` | Same | — | — |
| 9 | SetFacilityControl | `facility.rs::SetFacilityControl` | Same | — | — |
| 10 | BuyFacility | `facility.rs::BuyFacility` | Same (refusal now coded `NoFunds`) | — | — |
| 11 | FoundCompany | `facility.rs::FoundCompany` | Same | — | — |
| 12 | ExpandFacility | `facility.rs::ExpandFacility` | Same | — | — |
| 13 | RepurposeFacility | `facility.rs::RepurposeFacility` | Same | — | — |
| 14 | JoinGuild | `places.rs::JoinGuild` | Same (coded `NoFunds`) | — | — |
| 15 | MoveGuildHallCargo | `places.rs::MoveGuildHallCargo` | Same | — | — |
| 16 | BuyPlot | `places.rs::BuyPlot` | Same (coded `Travelling`, `NoFunds`) | — | — |
| 17 | SellPlot | `places.rs::SellPlot` | Same | — | — |
| 18 | BuyLicense | `licenses.rs::BuyLicense` | Same | — | — |
| 19 | BuyTradeLicense | `licenses.rs::BuyTradeLicense` | Same | — | — |
| 20 | BuyShip | `licenses.rs::BuyShip` | Same | — | — |
| 21 | SellShip | `licenses.rs::SellShip` | Same fields; a seized-ship loan is now repaid to its `LenderId`. No screen change. | — | — |
| 22 | Lobby | `licenses.rs::Lobby` | Same | — | — |
| 23 | BuildRoad | `places.rs::BuildRoad` | Same | — | — |
| 24 | BuyShare | `securities.rs::BuyShare` | Same fields; the cap is `share_capital::outside_cap` instead of a config number. `exchange` view `room` follows it. | — | — |
| 25 | SellShare | `securities.rs::SellShare` | Same | — | — |
| 26 | BuyShortLicence | `securities.rs::BuyShortLicence` | Same fields; deposit test uses `free_deposit`. | — | — |
| 27 | SellShort | `securities.rs::SellShort` | Same fields; lent limit from `lent_share_limit`. | — | — |
| 28 | CoverShort | `securities.rs::CoverShort` | Same | — | — |
| 29 | BuyGoods | `trade.rs::BuyGoods` | Changed: in free mode it is an immediate trade (`Simulation::apply_now`, `turn_opening.rs:272`) in the week's input window; it parks the funds, returns a `ReceiptId`, and the purchase can be cancelled this turn (D2, D11). The queued path still compiles and settles at once, but it is not the design. Buying no longer advances the week. | Codex | L |
| 30 | SellGoods | `trade.rs::SellGoods` | Changed: immediate trade; units bought this turn are refused with `CancelInstead` (D2); bids come as price tiers; `NoBidder`/`NoDemand` codes. | Codex | M |
| 31 | ConsignGoods | `trade/consignment.rs::ConsignGoods` | Changed: immediate trade in free mode; receipt lots are tracked into consignment. | Codex | S |
| 32 | WithdrawConsignment | `trade/consignment.rs::WithdrawConsignment` | Changed: as ConsignGoods. | Codex | S |
| 33 | MoveCargo | `trade.rs::MoveCargo` | Changed: immediate trade in free mode (no week advance). | Codex | S |
| 34 | Travel | `travel.rs::Travel` | Same fields and rules. Screen text changes: the toll is a travel pass paid at departure, never refunded (DEC-151); no turning back (D12); the quote now comes from `views::trip_quote`. | Codex | S |
| 35 | BuyVentureShare | `securities.rs::BuyVentureShare` | Same fields; `household_shares` now takes `&WorldState` (`invest.rs:105` does not compile). | Codex | S |
| 36 | SellVentureShare | `securities.rs::SellVentureShare` | Same | — | — |
| 37 | TakeRequest | `requests.rs::TakeRequest` | Same (file unchanged) | — | — |
| 38 | SetDisclosure | `disclosure.rs::SetDisclosure` | Same (file unchanged; still off by default) | — | — |
| 39 | SetFacilityRequests | `requests.rs::SetFacilityRequests` | Same | — | — |
| X1 | (all) | `mod.rs::CommandResult::Rejected(RejectReason)`, `CommandResult::reject()` | New variant. `if let CommandResult::Error(..) = preview(..)` in `business.rs:140`, `counter.rs:163`, `journey.rs:89`, `orders.rs:63` still compiles but lets a coded refusal pass as Ok. Must use `.reject()`. Refusal codes (`reject.rs`, 26 codes) should reach the screens instead of English text. | Codex | M |

**New commands the client lacks.** `CancelPurchase { receipt }` (`trade/cancel.rs`), `WaitOnRoad` (`travel.rs`), the nine private-bank commands (`private_bank.rs`: PrivateBankTransfer, SetMainBank, SendMoneyOrder, OpenTermDeposit, BuyFundUnits, RedeemFundUnits, BuyBankShare, SellBankShare, SetBankPolicy) and `TakeUpRight` (`securities.rs`).

## 4. Gap table: views and reads

| Client read | Engine at `f814cf83` | Difference | Owner | Size |
|---|---|---|---|---|
| `views::purse` | `views.rs::purse` | Changed: `deposits` are now the free deposit (minus open purchases); `LoanView` gains `lender`. | Codex | S |
| `views::shares` | `views.rs::shares` | Changed: `HoldingView` gains `outstanding`, `change`, `right`, `right_price` (additive); `room` from `outside_cap`. | Codex | S |
| `views::exchange` | `views.rs::exchange` | Changed: `room` from `outside_cap`. | Codex | S |
| `preview::position` | `preview.rs::position` | Changed: `stock` is `settlement::shelf_stock` (own consignment counted as in the trade board). | Codex | S |
| `SimEventRecord` | `event_record.rs` | Changed: `CommandRejected` gains `code`, `args` (skipped in serde); new `PurchaseCancelled`, `ShareCountChanged`. Shell matches on events (`counter.rs:216`, `journey.rs:100`). | Codex | S |
| `views::cargo`, `map`, `requests`, `consignments`, `licences`, `player_bills`, `caravans`, `chronicle`, `company_filings`, `newspapers` | `views.rs` | Same (signature and body unchanged) | — | — |
| `stats::office::office_table`, `aggregate::Scope` | `stats/office.rs`, `stats/aggregate.rs` | Same signature and enum; `aggregate.rs` was rewritten inside (575 lines). Report totals not verified. | Codex | S |
| `Simulation::{preview, preview_queued, step, queue, save, load}`, `TurnReport` | `simulation.rs`, `preview.rs` | Same signatures. `load` now validates receipts, known quotes and private banks. | — | — |
| Direct component reads (about 40 types and helpers) | `agents/*`, `economy/*`, `world/*` | Names all present. No public field was removed from `markets.rs`, `player.rs`, `cargo.rs`. Every other field use: not verified (no compile run). | Codex | M |
| Saves `free-v1.slot`, `story-v1.slot` | `TURN0_KEYS` gains 14 sections; `data/free/config.csv` and `data/fullscale/config.csv` changed | Old free slots fail the data hash check (`slot.rs:80`). Old story slots fail: their checksum covers the view JSON, which changes, and a logged `TakeLoan` lacks `lender`. | Codex | S |

## 5. What the current engine has that the client lacks

| Feature | Engine | First release? |
|---|---|---|
| Week opening and immediate trades | `Simulation::open_week`, `apply_now(cmd, request)` with replay-safe request ids, `ApplyOutcome` (`turn_opening.rs:240-330`) | yes |
| Trade board per good | `views::trade_board(sim, good, pay_from_deposit)`: price, stock, `buy_max` + `buy_limit`, `cart_ordinary`, `cancellable` receipts, `saleable`, bid tiers, `sell_limit`, `week_open` | yes |
| Receipts | `views::receipt(sim, id)`: fills, gross, buyer costs, seller charges, tax, net, wallet, deposit, basis, status Open/Cancelled/Closed. No serde derive yet. | yes |
| Purchase cancel | `CancelPurchase { receipt }`, whole receipt (D11), only in the open window (D2) | yes |
| Trip quote | `views::trip_quote(sim, to, guards, insurance)`: weeks, fee, passage, guards, insurance, toll and their currencies, `affordable` | yes |
| Waiting on the road | `WaitOnRoad`: one per week, not in the departure week, not with goods in the cart (codes `NotTravelling`, `CarryingGoods`, `WeekSpent`) | yes |
| Known quotes | `views::known_quotes(sim)`: per market node, `seen_turn`, `weeks_ago`, prices; live for the town the player is in | yes |
| Settlement | `views::settlement(sim)`: bank branch, places, actions with the code `validate` gives now | yes, for the town panel |
| Typed refusals | `RejectCode` (26), `RejectReason { code, args, text }` | yes |
| Private banks | `views::private_banks` (A6 fills it) and nine commands | later, UI-M4 |
| Coinage | no view at `f814cf83` (B4) | later, UI-M4 |
| Share rights | `TakeUpRight`, `HoldingView::right` | later |

## 6. Order of work

Tasks C* and S* are Codex's, except S0 (written) and C5 (engine). "Now" means it can start against the mock fixtures of S0 without the engine port.

| Task | Owner | Files | Done when | Checks | Waits for |
|---|---|---|---|---|---|
| **S0** JSON contract and mocks | Claude wrote it on 2026-12-20 (`d5616e3` on `claude/s0-contract`, a draft read from the engine types); Codex owns it from there and changes it as the shell needs | new `Tools/v44/native/contract.md`, `Tools/v44/native/fixtures/*.json` | One JSON shape per new op and view: `tradeBoard`, `receipt`, `tripQuote`, `knownQuotes`, `settlement`, refusal `{code, args}`, `applyOutcome`, `wait`, `cancelPurchase`. Shapes follow the engine structs at `f814cf83` field for field. Codex signs off on the issue. | `node` parses every fixture; field names match the structs | **now** |
| **C0** Baseline | Codex | none | The engine gates of section 7 run at `f814cf83`; the result is recorded, failures listed, not fixed | section 7 | the user's decision D-1 (where the source lives) |
| **C1** Compile on the current engine | Codex | `Tools/v44/native/{Cargo.toml,Cargo.lock}`, `src/counter.rs`, `src/services.rs`, `src/invest.rs`, and any field fix | Shell builds against the current engine with old behaviour: `lender` in TakeLoan/RepayLoan (national lender = nation), `household_shares(&world, …)`, loans found by `lender`. Path deps stay `../../../engine/*` when the client sits at `Tools/v44/native` of the main tree. | `cargo build --locked`, `cargo clippy --locked --no-deps -- -D warnings`, `cargo test --locked` of the shell | C0 |
| **C2** Coded refusals through the protocol | Codex | `src/session.rs`, `business.rs`, `counter.rs`, `journey.rs`, `orders.rs`, `trade.rs` | Every preview uses `CommandResult::reject()`; replies carry `error: {code, args, text}`; a test shows a `Rejected` preview is refused | shell tests; `adapter.test.cjs` | C1, S0 |
| **C3** Immediate trades | Codex | `src/trade.rs`, `src/session.rs`, `src/counter.rs`, `src/business.rs`, `src/slot.rs` | Free mode: `open_week` after start, load and each `advance`; `buy`, `sell`, ConsignGoods, WithdrawConsignment, MoveCargo go through `apply_now` with the protocol id as request id and do not step; new ops `tradeBoard`, `cancelPurchase`, `receipt` (view; rename the protocol's re-read op to `lastReply`); `advance` steps. Scenarios keep queue + step. Save works with the window open. | new shell tests: buy, cancel, buy again, sell old cargo, save and load in the window, resend gives the stored outcome | C2 |
| **C4** Travel, quotes and town | Codex | `src/journey.rs`, `src/session.rs`, `src/trade.rs` (view) | `previewTravel` returns `views::trip_quote`; new op `wait` (WaitOnRoad, steps the week); `view` carries `knownQuotes` and `settlement` | shell tests: wait in arrival week, two waits, wait with goods refused, quotes age after a wait | C2 |
| **C5** Engine helpers the shell needs | Claude, on what Codex asks for in the issue | `engine/fes-sim/src/views/receipt.rs` | `ReceiptView` gets the `serde` derive like `TradeBoard` | engine gates, `serde_roundtrip::` | C0 |
| **C6** Saves | Codex | `src/slot.rs`, `src/session.rs` | New magic `FES-V44/free/2` and a new story header; old slots are refused with code `old_save` and left on disk | shell tests with an old slot fixture | C1, decision D-2 |
| **S1** Market screen for immediate trade | Codex | `native/desk.js`, `desk.css`, `desk.test.cjs` | Buy and sell do not advance the week; the board shows buy limit, saleable units, bid tiers, the reason when 0; a separate "next week" control | `node desk.test.cjs` on S0 mocks | **now** (S0); live after C3 |
| **S2** Receipts and cancel | Codex | `native/desk.js`, `insights.js`, `reports.test.cjs` | Receipt panel from `receipt`; cancel cancels a whole receipt (D11) and only this turn (D2); selling this turn's goods shows "cancel instead"; the ledger takes fees, tax and net from receipts, not from cash change | `reports.test.cjs`, `desk.test.cjs` | **now**; live after C3 |
| **S3** Refusal texts | Codex | new `native/reasons.js`, `adapter.js`, `adapter.test.cjs` | One map from the 26 codes (+ `old_save`) to Korean text with args; unknown code shows a generic notice; shell English is never shown | `adapter.test.cjs` | **now**; live after C2 |
| **S4** Route book and road | Codex | `native/journey.js`, `atlas.js`, `desk.test.cjs` | Quote shows weeks, fee, passage, guards, insurance and the toll as a travel pass paid at departure, never refunded; on the road a "wait a week" control, disabled with goods in the cart or after a wait this week; no turn-back control | `desk.test.cjs` | **now**; live after C4 |
| **S5** Known quotes | Codex | `native/atlas.js`, `insights.js` | Other towns show the last seen price and "N주 전"; the current town shows live prices; the regional comparison uses known quotes, not the player's own trades | `reports.test.cjs` | **now**; live after C4 |
| **S6** Town panel | Codex | `native/desk.js`, `counter.js` | Places and actions from `settlement`, with the code as the disabled reason | `desk.test.cjs` | S0; live after C4 |
| **S7** Finance counter on lenders | Codex | `native/counter.js` | Loans listed by lender; national bank actions disabled with `NeedsCompany` for a player without a company; private bank items stay hidden until UI-M4 | `desk.test.cjs` | **now**; live after C1-C2 |
| **S8** Save messages | Codex | `native/desk.js`, `story.js` | An old slot shows a clear "old save cannot be opened" notice and keeps the file | `desk.test.cjs` | C6 |
| **S9** Cleanup | Codex | `native/README.md`, `README.ko.md`, `commands.csv` | README describes immediate trade, receipts, waiting, travel pass; drop the wasm wording; add a column for the new engine state to `commands.csv`, keep the old columns as history | review | C3, C4 |
| **J1** Joint smoke | Codex; Claude's lead session reads the result | none | Played smoke of section 7 passes on the PC with a debug and a release build | section 7 | C3-C6, S1-S8 |
| Later | Claude (engine views), then Codex (screens) | — | Bank screens (`privateBanks`, A6), coinage (B4), share rights, V44 Plan C (securities settle next turn) | — | UI-M4, Plan C |

Codex runs one lane at a time on the PC: C0 → C1 → C2 → C3 → C4 → C6, with C5 (Claude) slotted anywhere after C0. S1-S5 and S7 can start on the fixtures of S0 before the shell is ported; Codex orders them with the C tasks as it sees fit.

## 7. Checks

**Client (in `Tools/v44/native`).** `node isolation.cjs`; `node build.cjs`; `npm test` (`adapter.test.cjs`, `reports.test.cjs`, `desk.test.cjs`, `test.cjs`); `cargo fmt --check`; `cargo clippy --locked --no-deps -- -D warnings`; `cargo test --locked`; `cargo build --locked`; `node smoke.cjs target/debug/fes-v44-shell.exe` with isolated profiles. `npm run verify` runs them all; it is one heavy job. Scenario tests `cargo test --locked campaigns:: -- --test-threads=1` are long.

**Engine (in `engine/`, agent rules §4).** `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo nextest run --workspace --all-features` for the pre-push gate; while working, a package filter such as `cargo nextest run -p fes-sim --all-features -E 'test(immediate_trade::) | test(purchase_cancel::) | test(trade_board::) | test(trip_quote::) | test(known_quotes::) | test(wait_on_road::)'`. A filter that runs 0 tests is not a pass. Golden fixtures only when a task changes engine state (C5 does not).

**Played smoke (J1).** Free mode, seed 1: open the week; buy; cancel the purchase; buy again; try to sell it (cancel instead); sell older cargo; consign and withdraw; next week; quote a trip; depart; wait a week; try a second wait; arrive; see the old town's quote with its age; save, quit, reopen; check balances and cargo against receipts. Then one chapter: start, one weekly action, save, resume. Korean IME, 1280×720 and 1280×800.

**Where it runs.** On the PC, one heavy job at a time: the client checks (they need Windows, WebView2 and the Tauri build), the played smoke, the installer. In a cloud session: the engine gates and long tests, and the shell's `cargo test` if the image has the Tauri Linux dependencies (not verified). A cloud session needs the source on the remote (decision D-1).

## 8. Where the client source lives

The client source is unpublished. Whether to push it is the user's decision (D-1).

- **If pushed:** copy `Tools/v44/` into a branch from the ref (later rust-port), without `*.log`, title screenshots, `node_modules`, `target`, `dist`. The shell's path deps resolve unchanged. Codex works there; cloud sessions can run engine gates; briefs and reports go in one GitHub issue for the package.
- **If kept local:** Codex works in `D:/FES-work/v44-phase3` on a new branch, with `engine/` replaced by the ref's engine (a subtree or a fresh checkout of the ref with `Tools/v44` copied in). All checks run on the PC; no cloud help; issues carry text only, no code links.

## 9. Risks and open decisions

| # | Question | Options | Recommendation |
|---|---|---|---|
| D-1 | Push the client source? | (a) push to a branch of the public repo; (b) a private repo; (c) keep local | (b) if a private repo is acceptable; else (a) only after checking the art's distribution rights (the native plan flags them open), and without logs and screenshots. (c) puts every check on the PC. |
| D-2 | Old saves | Settled, not open | **[User 12-16]** No save migration is built before the public release. Old slots are refused with a clear message (task C6, S8); old story slots cannot pass their checksum anyway. **[Planner 12-20]** |
| D-3 | Weekly commands in free mode (company, finance, travel) | (a) confirm = queue one command and step the week, as now; (b) queue several, run them on "next week" | (a) for the first release. The engine refuses immediate trades once anything is queued (`QueueNotEmpty`), and a preview of a second queued command does not see the first. Revisit with Plan C. |
| D-4 | Languages | Settled: the release ships the Steam survey top 20 languages **[User 12-19]**. Open only: when the catalogues are bundled | **[Planner 12-20]** Screens are migrated in Korean and English first; bundling the `web/src/i18n` catalogues into the client with esbuild (no web build) is its own screen task after S9. At `f814cf83` `web/src/i18n` holds 20 catalogues (en + 19). The client's `locale` copies only name data and the scenario translator from `web/`. |

Risks without a decision:
- The shell reads about 40 engine components directly. A field moved or made private breaks the build late. C1 finds it; the cure is a public view, not a wider `pub`.
- The ref is a lane branch, not rust-port. Known red tests and Clippy errors on lane branches (Plan 2 baseline, tests red until M2) must be recorded in C0, not fixed. Rebase onto rust-port after M2.
- Securities, bonds and loans keep the weekly queue until V44 Plan C; their prices are indicative, as the README already says.

## 10. Not verified

- No build or test was run (read-only work). Field uses of the ~40 direct component reads, report totals after the `aggregate.rs` rewrite, and the BuyBond offer change are unverified.
- Whether `wasm-bindgen` in `Cargo.lock` is outside the Windows graph was not re-run.
- Whether a cloud image can build the Tauri shell.
- The count of 21 language catalogues.
