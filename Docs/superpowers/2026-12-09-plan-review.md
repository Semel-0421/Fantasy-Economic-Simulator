# Economic project queue and scope review for project 2

The approved [Plan 2 design](specs/2026-12-09-wholesaler-design.md) supersedes the opening-cash proposal below. New worlds leave the former float allocation unissued. The user will set Plans 3 and 4's goals and scope when Plan 2 closes.

2026-12-09, rust-port at `6e8988d` plus the current working tree. This inventory uses the decision log, plans, hand-offs, implementation reports and settlement code. Simulation measurements are historical.

## Agreed project order

| Project | Agreed direction | Evidence of progress |
|---|---|---|
| 1. Statistics office | Transfer journal, national accounts, statements, disclosures, player reporting adjustments, newspapers and views | Formal spec and ten-task plan. Tasks 1–3 committed. Later local implementation and verification leave expenditure reconciliation, consolidation and some disclosure and investor paths open. Revisit official GDP and its income velocity after project 2. |
| 2. Wholesaler and market float | Sellers own consignments, buyers pay sellers, operator matches and stores goods and earns fees | DEC-143 and section 6 specify the direction. No dedicated implementation plan in the plans directory. The user assigned this design to Codex. |
| 3. Intermediaries and carriage | Compare in-house and outsourcing costs. Hire directly on a tie. Trading companies trade for their own account and carriers earn freight. | DEC-141/143 define roles. Comparison horizon, review frequency and detailed spec are open. |
| 4. Finance and currency | Full reserves, lending existing coins, treasury/national bank wallet, continental accounting and national coinage, k% path, bullion, credibility, fineness, standard coin, recoinage and press coverage | DEC-144 sets the direction. Specification follows projects 1–3. |

See the [queue](HANDOFF-2026-12-08.md), [decisions](../GDD/03_Decisions.md), [office plan](plans/2026-12-08-statistics-office.md) and [verification record](../../.superpowers/sdd/2026-12-08-statistics-office/final-verification.ko.md).

## Existing project 2 scope

| Subject | Recorded direction | Detail left for design |
|---|---|---|
| Title and settlement | Producers, merchants, trading companies and households retain title until a funded purchase. The buyer pays the seller directly. Unsold inventory remains with the consignor. | Partial fills, own-stock withdrawal, succession and separate cash, sales and stock observations. |
| Market operation | Operator matches bids, stores goods and collects fees. Existing supply/demand pricing remains. A merchant guild or the town may own the operator. | Owner assignment, trading and storage charges, incidence and collection time. Small own-funded stabilisation stock is optional. |
| Priority and losses | Household surplus first, then FIFO. A funded standing bid can execute immediately. Existing decay rules apply. | Tie-breaks, partial buys, loss allocation and rounding by owner. |
| Working capital | Discounting bills secured on consigned inventory at a bank or merchant guild **already appears in the design**. | Valuation, limit, maturity, recourse, default, releasing collateral upon sale or decay, preventing double pledges. |
| Opening balance sheet | The earlier review assigned the float share to sellers. The later Plan 2 decision leaves those coins unissued. [Opening decision](specs/2026-12-09-wholesaler-design.md) | Exact allocation and owners of starting physical stock. The user deferred regional opening allocation and caps. |
| Other flows | Identify the real counterparty for consumption, production, merchant trade, contracts, defence, bills and household surplus. | Trace partially settled deliveries, wages, restart funds, operating capital and repayment funding. Reassess GDP and velocity using implemented observations. |

Section 6 supersedes the operator's pooled cash, outright acquisition of all inventory and owner-funded losses in section 5. Craft guilds cover quality, licensing and entry. Merchant guilds cover insurance, warehouses and trade interests. Project boundaries differ slightly across documents. The office spec cites DEC-143 item 3 under project 2, and its Korean project 3 entry also names the guild split. Track operator ownership and the broader guild implementation separately. [Economic actors §6](../GDD/reviews/ECONOMIC_ACTORS_2026-12-08.md) · [Office spec](specs/2026-12-08-statistics-office-design.md) · [Subsequent decisions](../../.superpowers/sdd/2026-12-08-statistics-office/decisions-and-follow-ons.ko.md)

## Boundaries found in the current code

- **Production and consumption.** Before Plan 2, facilities handed over all output even when partially paid. Household consignments held per-cell units and deferred proceeds. Supply/demand counters used for pricing can repeat the quantity of an executed fill. [Facility settlement](../../engine/fes-sim/src/agents/production/job.rs) · [Market stock](../../engine/fes-sim/src/economy/markets.rs) · [Household settlement](../../engine/fes-sim/src/agents/purses_systems.rs)
- **Merchants, contracts and player.** Detailed and aggregate trade, deposits, request escrow and player commands have distinct settlement paths. Separate origin seller proceeds, freight and destination sales. Verify executable quotes and scenario opening guarantees. [Aggregate requests](../../engine/fes-sim/src/agents/merchants/flow_requests.rs) · [Contracts](../../engine/fes-sim/src/agents/contract_system.rs) · [Player trade](../../engine/fes-sim/src/commands/trade.rs)
- **Defence and credit.** Defence includes goods procurement. Applying the historical example of garrison payroll to all spending would change the economic use. Identify actual debtors, creditors, funded buyers of seized goods and custody of unsold collateral. [Defence](../../engine/fes-sim/src/agents/defense.rs) · Historical float lending (`33c60bb:engine/fes-sim/src/agents/trader_loans.rs`) · [Seizure](../../engine/fes-sim/src/agents/bank_seizure.rs)
- **Persistence and accounts.** Legacy saves lack seller title for some inventory. Distinguish opening stock, cash allocation, legacy format handling and historical account readability. Reconcile per owner, market and good: opening + receipts − sales − withdrawals − decay = closing units. In each currency, buyer payments equal seller net proceeds plus all fee and tax receipts. Identify both exchange and reserve legs where currencies differ. Reconcile weekly observations to same-seed quarterly totals. [Consignment tests](../../engine/fes-sim/tests/consignment.rs) · [Accounts](../../engine/fes-sim/src/stats/account.rs) · [Save tests](../../engine/fes-sim/tests/old_save.rs)

## Other planned work

- The [merchant algorithm](plans/2026-12-06-merchant-algorithm.md) has probe results, starting vehicle commit `c4df73a` and the zero-wage fast path `bd3b2d4`. The hand-off defers Task 3 and Tasks 4–10. These cover levy removal, upkeep, shrink-before-bankruptcy, vehicle orders, load budget, separately specified trade credit in 6c, capacities, request rewards and deadlines, measurement and documentation. Task 6b was dropped and 6c may miss the bundle. [1:3:10 transport](plans/2026-12-06-vehicle-capacity-spread.md) is merged into Task 7. Its float-capped payment for a surrendered vehicle intersects with project 2 title and settlement.
- [Hex-join fixes](plans/2026-11-23-hex-joins-fixes.md) and [bulk trade](plans/2026-11-22-bulk-trade.md) have implementation reports and outstanding hand-offs. The bulk-trade three-seed price-gap target remained open. The living-start final fix received review approval. [Bulk-trade measurements](../../.superpowers/sdd/2026-11-22-bulk-trade/task-3-report.md) · [Living-start review](../../.superpowers/sdd/2026-11-16-living-start/final-fix-rereview.md)
- [Windows-first development](../GDD/08_Windows_Direction.md), the [merchant interface](../GDD/07_Merchant_UI_Concept.md) and [repeat-trade design](../GDD/reviews/TRADE_SYSTEM_DESIGN_2026-12-05.md) are separate product work. Production client technology, save compatibility and intra-week order handling remain open.
- The [Rust-port roadmap](plans/2026-11-04-rust-port-roadmap.md) assigned its own Plan 2 to world construction and the turn pipeline. The [earlier economy roadmap](../GDD/04_Roadmap.md) uses P numbers and includes progression, automation, balance and war. The catalogue below inventories the current checkout. It does not establish individual merge or release status.

## All files in the plan directory

- [Plan 1: Engine Foundation and Parity Harness — Implementation Plan](plans/2026-11-04-plan1-engine-foundation.md)
- [Rust port roadmap](plans/2026-11-04-rust-port-roadmap.md)
- [Plan 2: World Build and Turn Pipeline — Implementation Plan](plans/2026-11-07-plan2-world-build-pipeline.md)
- [Plan 3: Economy Systems — Implementation Plan](plans/2026-11-07-plan3-economy-systems.md)
- [Plan 4: Agents and Finance Systems — Implementation Plan](plans/2026-11-08-plan4-agents-finance.md)
- [Plan 5: Web Shell and Delivery — Implementation Plan](plans/2026-11-09-plan5-web-shell.md)
- [Plan 7B: UI and Presentation Pass — Implementation Plan](plans/2026-11-09-plan7b-ui.md)
- [Plan 7C: Names, Assets Pass and Judged Release — Implementation Plan](plans/2026-11-09-plan7c-release.md)
- [Plan 6: Scenarios and Presentation — Implementation Plan](plans/2026-11-10-plan6-scenarios.md)
- [Plan 7D: Language options (Korean and the 20 most spoken languages) — Implementation Plan](plans/2026-11-10-plan7d-korean.md)
- [Plan 8: Pre-release Refactoring — Implementation Plan](plans/2026-11-10-plan8-refactor.md)
- [Plan 7E: High-resolution asset contract (4x files, smooth downscaling) — Implementation Plan](plans/2026-11-11-hires-asset-loader.md)
- [Plan 7A: Non-UI Work Before Submission — Implementation Plan](plans/2026-11-11-plan7a-non-ui.md)
- [UI Assets Implementation Plan (rev. 2026-11-16)](plans/2026-11-11-ui-assets.md)
- [Economy flow: the request board — Implementation Plan](plans/2026-11-15-economy-flow.md)
- [Economy step 3a: one catalogue at era 1 — Implementation Plan](plans/2026-11-15-economy-step3a.md)
- [Living start — Implementation Plan](plans/2026-11-16-living-start.md)
- [Forecast at the Output Market Implementation Plan](plans/2026-11-19-forecast-output-market.md)
- [Bulk Trade Implementation Plan](plans/2026-11-22-bulk-trade.md)
- [Hex Joins Implementation Plan (GPU shader, CPU reference)](plans/2026-11-22-hex-joins.md)
- [Market Stock Decay Implementation Plan](plans/2026-11-22-stock-decay.md)
- [Tag Tiles Implementation Plan](plans/2026-11-22-tag-tiles.md)
- [Hex Joins Fixes Implementation Plan](plans/2026-11-23-hex-joins-fixes.md)
- [Merchant algorithm: draft improvement plan](plans/2026-12-06-merchant-algorithm.md)
- [Vehicle capacity spread 1:3:10](plans/2026-12-06-vehicle-capacity-spread.md)
- [Transfer Journal, Statistics Office and Group Disclosures Implementation Plan](plans/2026-12-08-statistics-office.md)

The merchant Task 3 trial reached 90.8–91.7% year-three household consumption across three seeds against a 95% threshold after removing the levy. Economic step 3b and later work include era and recipe changes, research, separate household and industrial demand, parallel factories and goods upgrades. Some later-era art depends on that work. The judged release and submission have owner procedures. [Merchant trial](../../.superpowers/sdd/2026-12-06-merchant-algorithm/probe-report.md) · [Economic step 3a](plans/2026-11-15-economy-step3a.md) · [Output-market follow-up](plans/2026-11-19-forecast-output-market.md) · [Art plan](plans/2026-11-11-ui-assets.md) · [Release procedure](../release/judged-release.ko.md)
