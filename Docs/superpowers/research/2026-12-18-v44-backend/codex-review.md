# V44 native 4-1 backend review for Claude

2026-12-18 · Builder discussion draft · No implementation or fixture changes

## 1. Facts and support at D8

I compared the English README, review and attached diagnostic at d6bb7a7. The engine tree object is 56f943976fbf711c38e86e196d1e01bfc27c7584 at d6bb7a7, ec92bf3 and c95b40f. D8 fixes data/free at 14694245040191592437. I did not recompute the data hash, replay the experiment or use the modified diagnostic tree as source. Paths below start at engine/fes-sim/src unless specified.

### Section 0

| Claim | Verdict and evidence |
|---|---|
| Queue, step and preview | Agree for normal play. simulation.rs:45–61,140–143 and commands/mod.rs:133–156 drain in Commands. No immediate public transaction. preview.rs:159–205 temporarily runs the queue and candidate, isolates candidate trades and restores journal, services, world and pending events. Direct trait calls bypass orchestration. |
| Buy price and empty bids | Agree for local gross. commands/trade.rs:73–115,140–205 uses the cell price, caps by funds, quantity room, load, supply and scenario authorization. Local coins pay first. Lines 236–257 check licence and cargo before the generic empty-bid error. A market quote separately carries buyer debit, FX and seller charges (economy/settlement.rs:185–262). |
| String errors | Agree. commands/mod.rs:23–26,135–151 includes a pre-arrival rejection outside command validators. Cover that path too. |
| One price, no fill information | Correct per event, misleading per order. commands/trade.rs:22–33,196–205 emits one aggregate buy even across seller lots. commands/trade/resale.rs:212–286 emits **one event per bid**, each repeating the original request. Sum filled only. Each base payment is units × bid price, FIFO costs are journaled, then a separate subsidy raises the reported unit price. A missing price_continent means local. No averaged price. The defensive zero-fill event in settle differs from normal validation rejection. |
| Map fields | Agree (views.rs:371–400,413–445). Directed turns already include terrain extra turns (world/routes.rs:71–84). |
| Departure, arrival and quote visibility | Agree on timing. Correct the visibility claim. lib.rs:5 and commands/mod.rs:13 export commands::travel::try_quote (commands/travel.rs:255–280). It finds a direct route and prices the cart. Validation separately checks travel, load, licence and funds (347–369). Payment, ship movement, fixed arrival and encounter happen at departure (371–425). agents/travel.rs:24–42 arrives late in Commands. commands/trade.rs:47–54 blocks goods trade on the road. |
| Exchange | Agree, narrowly. views.rs:481–514 requires a branch and stationary player, lists active non-state NPC facilities in the branch nation, including other nodes. It does not enumerate local buildings or venture shares. |

### Section 1

| Row | Verdict | Coverage and gap |
|---|---|---|
| 1-1 | Agree, missing | Several queued commands can run in order, but the caller cannot commit and refresh between them without stepping. |
| 1-2 | Agree, partial | Partial purchases and sales already exist (trade.rs:98–149, trade/resale.rs:163–209). simulation.rs:146–170 saves world and stats including journal (stats/save.rs:64–85), excludes queued commands and event delivery. pipeline.rs:90–95 clears both on load. No durable immediate response. |
| 1-3 | Agree, missing public breakdown | Separate invalid input, licence, cart, capacity, funding and executable demand. See below. |
| 1-4 | Agree, missing | Preserve text while adding stable public codes and typed arguments through validation, preview, dispatch and replay. |
| 1-5 | Agree, partial | views.rs:69–84,244–265,461–464 separates consignment and cart and offers an indicative price. Actual bids depend on quantity, competing stock and funding. |
| 1-6 | Agree, missing durable receipt | economy/settlement.rs:427–523,538–584 consumes specific titles, settles fills and agency proceeds, records goods and costs. Capture actual postings there and at resale. A public trade event cannot reconstruct them. |
| 1-7 | Qualify partial | No durable request lookup. Rejected validation skips apply, but prepare may fill caches, rejection emits an event and step runs the economy (commands/mod.rs:35–41,133–156, commands/bonds.rs:184–199). Test economic invariance at the command boundary. |
| 1-8 | Agree, missing | No original receipt link. Today sale can use multiple bids or scenario protection. D2/D11 require targeted cancellation independent of those bids. |
| 2-1 | Agree, partial | Use node key plus data identity across loads. Array index alone is insufficient. No map coordinates in this contract. |
| 2-2 | Agree, partial | Public price calculation exists. Add raw map duration, adjusted duration, eligibility and safe disclosure. Selection has no command side effects. |
| 2-3 | Agree, missing | No per-week progress input. Existing arrival happens after normal command validation in its due week. |
| 2-4 | Agree, missing | No player observation history with acquisition week. Market price history cannot establish a visit. |
| 2-5 | Agree, missing combined view | commands/places.rs:54–183,205–338 handles guild membership, hall cargo, land and roads. Reuse commands/facility.rs:143 onward for purchase eligibility and branch/site checks for access. Ownership, access, listing and eligibility are distinct. |
| 3 securities | Resolve unchecked to partial | commands/securities.rs:53–194,197–299 validates exchange and computes share/venture payments at execution. Lines 305–536 cover licence and short operations. commands/bonds.rs:92–247 handles issue and sale offers. No fixed order-week reservation, cancellation and post-calculation settlement lifecycle. |
| 3 money and dates | Agree, partial | Coins use i64, data identity and seed need unsigned precision, turn is i32 (simulation.rs:146–152,329). No complete native wire contract here. |
| 3 slots | Agree, partial | Header and data mismatch check exist (simulation.rs:146–152,202–207). Scenario marker explicitly limits loading. Native atomic ledger recovery and historical receipt migration are separate work. |

### Section 2-R

The interpretation is broadly correct with two qualifications. In agents/demand_forecast.rs:637–681,685–757,774–819 a non-due target returns default. For one good, due reachable origins use their own shelves first, then reachable ancestors in order. Shared payer wallets and currency-eligible shelves are depleted in the projection. At the target, `units` sums min(want, remaining wallet / price) **before** target allocation. It includes demand already served. Own consumption is allocated separately. Internal room sums funded units left unserved there, then clamps to a nonnegative i32 for output. **ahead = units − internal room + remaining eligible shelf units**. It counts stock serving funded buyers plus residual stock, excluding own units already consumed. It is neither raw stock nor a literal count of rival sellers. Use room directly.

C6 zero suffices to block ordinary bids after protected allocations (trade/resale.rs:171–208). Positive room alone proves nothing about a fill. The schedule may exclude blocked dealers, price ≤ 1, zero capacity or zero projected units (economy/markets.rs:163–210), and cash can reduce the quoted price. A protected opening bid can bypass ordinary demand. C1–C6 are conditional, overlapping checks.

The scratch harness widened five symbols. It teleports one player, resets each coin balance, accumulates purchases across goods and sites, stops after up to 12 valid buys per site and unwraps a dealer. The weekly loop also carries state forward. Both call SellGoods::validate only. Read the reported good 117 at 112 as an accepted validation, with no evidence of payment or even that 112 was the bid. The weekly refusal concerns selling. There is no independent verification of the counts or unique nodes here. For the README control, restore an identical opening per case, log actual bought units and all limiting checks, then execute a funded sale of older cargo and reconcile cart, title and currency postings alongside a zero-room refusal. Keep altered cash/location controls separate from a naturally reached seed-1 path. Week 26 with raised funds cannot establish week 27 with 500 or the 55-buy sequence.

## 2. Optimization coordination

Local ref snapshot, including working changes, without fetching or merging. Round one (all opt/* through opt/integrate e1ea2d1) is already in local/relaxed-gates c95b40f. The preview_scratch field and its use predate that point (008b729, simulation.rs:30,40 and preview.rs:184,201). ec92bf3 and opt2/integrate diverge at c95b40f. The following 21 commits are integrated on the latter lane through c0ec38c (handoff, also locally tracked origin/claude/relaxed-gates-83gt3t), absent from D8. A handoff does not establish release acceptance.

| opt2/ branch | Work → merge | Area |
|---|---|---|
| custody2 | d599dc0 → 75efd57 | Bankruptcy and auction title scans |
| merchants2 | adaeebc → 0bf9b84 | Trip search and stock reads |
| production2 | 9fc685d → 8675d9f | Production batches and bankruptcy shelves |
| opening2 | 955ca50 → 9f07182 | Opening scans, closing debt |
| contracts2 | 44f57fc → e28d21a | Freight quotes and utilization |
| pricing2 | a5f6b8e → 9b2ef8e | Shelf titles, reach and repricing |
| quotes2 | 5a246b4 → d7dc3e0 | Facility hiring and remote sales |
| fix2-nits | ff8a700 → 6a90b78 | Assertions and prospect module |
| fix2-titles | 0b79e2c → 76ef90d | Owner-cell index |
| fix2-tests | 7f4a11b → aeaba4f | Parallel-path tests |

Beyond c0ec38c, opt3/tax3 f4eeeed changes agents/cargo/tax.rs, intermediation tax and hiring, plus probe.rs. opt3/merchants3 at c0ec38c has uncommitted agents/{demand_forecast/bid_pass,merchants/job*}.rs and economy/markets/bid_pass.rs work. opt3/opening3 at c0ec38c has uncommitted agents/contract_system/{carriage_plan*,supply_week}, seeding/opening/opportunities.rs and a new opportunities/survey.rs. Both also edit probe.rs. Recheck tips and dirty paths before integration. The unrelated dirty rust-port checkout is not this baseline.

### File ownership and earliest safe start

“Now” means technically independent once assigned. Use separate modules and serialize edits to shared registries, views.rs, preview and save wiring. Recheck economics on the integrated tree. No optimization merge is a prerequisite for drafting either design.

| Build | Expected files (including proposed additions) | Overlap and scheduling |
|---|---|---|
| 1 apply_now | simulation.rs, commands/mod.rs, preview.rs, pipeline.rs, events.rs | Now. No direct post-base overlap. Opening tax, hiring and evidence timing need integrated tests. |
| 2 CancelPurchase | commands/trade/cancel.rs, commands/player_command.rs, agents/{cargo,banks}.rs, economy/markets.rs, economy/markets/lots.rs, economy/settlement.rs, stats/{journal,bond_evidence}.rs, scenario/rules.rs | Design and cart tests now. Base shelf restore on merged opt2 title work or wait for its integration. Direct markets.rs and lots.rs overlap. Check tax3 lot consumers and custody succession before landing. |
| 3 TradeReceipt | commands/trade.rs, commands/trade/resale.rs, economy/settlement.rs, event_record.rs, agents/receipts.rs, agents/module.rs, stats/journal.rs, simulation.rs | Now for capture and storage. Consume existing LotFill without editing lots.rs. Coordinate any title schema expansion with 2. Verify pricing2 and custody postings. |
| 4 RejectReason | commands/{mod,support,trade}.rs, trade/resale.rs under commands, preview.rs, event_record.rs and affected validators | Now. Keep dealer diagnostics in command helpers. A shared bid-pass change would overlap merchants3. |
| 5 trade_board | views.rs, views/trade_board.rs, commands/trade.rs and trade/resale.rs | Now via shared read-only command quotes. Wait for merchants3 if changing either bid_pass.rs. Check pricing2 parity. |
| 6 trip_quote / E2 | views.rs, views/trip_quote.rs, commands/travel.rs, world/routes.rs | Now. Player routes are distinct from opt2 carrier and opt3 contract quote files. |
| 7 settlement | views.rs, views/settlement.rs, commands/{places,facility,bank,support}.rs | Now. Read existing tables, avoid editing facility remote-sale jobs. Retest owner changes after title integration. |
| 8 known quotes / E3 | agents/{known_quotes,module,travel}.rs, views.rs, pipeline.rs, simulation.rs | Now at observation boundaries. Avoid pricing2 internals. Recheck opening3 initial observations and post-price timing. |
| 9 weekly travel | commands/{travel,player_command,mod}.rs, agents/{player,travel}.rs, pipeline.rs, event_record.rs, scenario/script.rs | Design now. Build after design approval and 6. No direct conflict with NPC trip optimizations. Check cargo tax and arrival observation. |
| 10 securities | commands/{securities,bonds,player_command}.rs, agents/{securities,bond_desk,module}.rs, pipeline.rs, views.rs, stats/bond_evidence.rs | No direct conflict. Build after durable IDs and balance holds. Check bankruptcy, tax and closing order after integration. |
| 11 wire | Proposed native wire.rs and session.rs, slot.rs, trade.rs, journey.rs, orders.rs under Tools/v44/native/src in the separate V44 experiment | Schema and round-trip tests now. No optimization overlap. Bind only on the selected native integration tree. These files are outside D8. |

## 3. Build tasks and acceptance

Sizes estimate one builder's working days including focused tests, excluding gates, review and merge delays. Each numbered row uses the files in §2. Each behavioral slice starts with a focused failing test under engine/fes-sim/tests/ or a module test for private invariants, then the smallest fix and a green rerun (rule 15). Proposed test names follow. Split large rows at the indicated arrows into separately reported, locally committed tasks. No behavior ships on the strength of this discussion.

| Order / size | Depends on | First failing cases and done criteria |
|---|---|---|
| 4 · 2–4 d | Public contract | reject_reasons: typed validation → preview/dispatch parity → migrate remaining fail sites. Cover pre-arrival, invalid quantity, licence, cart, funds, capacity and unavailable bid. Assert stable precedence and old text, no private buyer data. |
| 3 · 4–6 d | ID contract, 4 for failures | trade_receipts: split buy and unequal sell bids → durable lookup → reload and deduplication. Include premium, foreign coin, unknown cost and rounding. Preview cannot consume IDs. Test corrupt and legacy saves. |
| 1 · 3–5 d | 3, 4 | immediate_trade: empty-queue guard and player-start checks → atomic apply → turn boundary. Two buys, partial fill, old-lot sale, refusal, retry and reload leave week unchanged. Check unchanged unit price, refreshed stock/load, no double dispatch at step, rollback on failure, quarterly evidence and scenario isolation. Release with 2. |
| 2 · 6–10 d | 1, 3, title integration, §4 | purchase_cancel: exact lot selection → inverse postings → interruption/restart. Cancel A after B for same good across owners, mixed deposit and cash, bank run, no bid, duplicate, partial, old stock, next week and downstream use. Compare against a control without A including subsequent clearing. |
| 5 · 2–3 d | 4, shared quote, 1–2 for parity | trade_board: stock, affordable/load-limited buy, owned, cancellable, ordinary saleable, display price and public executable tiers. Compare preview and receipt at same revision for zero, partial and multiple fills. No seller identity or balance leak. |
| 6 · 1–2 d | 4 | trip_quote: one-way edge, missing reverse, terrain adjustment exactly once, guards, insurance, ship, licence, overload, two currencies and unaffordable trip. Match departure postings. Selection leaves state untouched. |
| 7 · 2–3 d | 4 | settlement_view: branch absent/present, guild membership, closed/state/player-owned facility and insufficient funds. Compare action-specific lock codes with validators. Reject remote live enumeration. |
| 8 · 2–4 d | Observation contract with 6, 9 | known_quotes: unseen → local observation → departure, wait, reload, revisit. Persist key, good, currency, price and observed turn. Derive age from current turn. No remote refresh on selection, no stock or demand disclosure. |
| 9 · 5–9 d | Approved §4, 6, 8 hook | weekly_travel: transitions → payments/abort → encounter and save. Compare uninterrupted and resumed journeys, one-turn edge, move/wait/move, duplicate input, invalid commands, raid, claim, ship and exactly one arrival. |
| 10 · 5–9 d | 3, 4, 1 balance integration | security_orders: reserve → cancel → settle/fail. Freeze price, units, currency and order week. Block spending reserved cash or selling pledged/reserved assets twice. After next turn calculation settle once at locked terms despite price changes. Test issuer failure, cash shortfall, simultaneous orders, release of holds, save and retry for shares and bonds. Preserve existing short rules. |
| 11 · 2–3 d | Schema now, integrate after producers | Native wire tests: canonical signed/unsigned decimal strings for amounts, fixed-point raw values, IDs, seed and hash. Test ±(2^53+1), i64 limits, u64 max, invalid and overflowing strings. Round-trip integer week/calendar boundaries and explicit silver scale without floating conversion. Atomic slot generation binds save, hash, turn and ledger. Crash before/after replace yields one consistent generation. Mark legacy purchase-only history incomplete. |

For all reads compare balances, lots, week, events and journal before/after. For writes reconcile each currency and week. Gross = sum of base price × units. Buyer debit = principal plus buyer costs. Seller net = gross less seller charges plus separate subsidies. Track FX legs, deposit transfers and holds separately. Cart delta equals signed fills. Preserve unknown basis. Rejection changes no economic balance. Cancellation nets the selected economic effects to zero while retaining audit history.

### Gates and D10

- Discussion only here. Under the supplied workspace §4, skip Copilot, tests and gate reports for the isolated discussion commit. No replay, recording or benchmark.
- Future implementation uses one owner per check, focused red/green evidence and affected save/preview tests, then Copilot's fast staged/range, forbidden-path, size, trailer and status checks per batch. One commit and task report per task. Before any user-approved push run the applicable full §4 gate on the integration tree, including engine fmt, all-target/all-feature Clippy with warnings denied, all-feature tests and file length, plus applicable client lint, type checks, tests and build. Verify the chosen tree's target matrix before scheduling historical web/WASM commands. Do not reinstate retired WASM. Reuse unchanged results. No performance run for this review. For a changed native adapter, add its Rust build and tests plus keyboard-only and mixed-input checks on affected screens.
- Keep investigative checks separate from release CI (active rule 13). The historical D8 rule 13 prescribes replay after engine changes. For a build governed by that fixture procedure, run from engine/ per .github/workflows/engine.yml:29–36, `cargo run -p fes-golden -- check --fixtures fixtures` plain and with `--steps`, then `cargo run --release -p fes-golden -- check --fixtures fixtures --runs --run NAME` for Default_Seed2, Default_Seed3, NoBills, Default_Seed1_ThirtyYears (all 1,560 turns, no cutoff) and Default_Seed1_Living. Apply D10 at the responsible integration step under that procedure. Never use golden comparisons as economic investigation criteria.
- world/mod.rs:549–564 hashes every registered component key, version and bytes. An always-present empty receipt component (3), cargo codec change (2), observations (8), travel state (9) or reservations (10) can change untouched free runs. A save-only envelope outside world.hash may still affect snapshots or final save evidence. Inspect actual affected outputs (fes-golden/src/record_runs.rs:122–186). A changed expected fixture requires an explicit planned re-record in that step after explaining the delta and passing the invariants. List changed files and reasons, rerun the applicable release checks. No blanket re-record for views, dormant commands or unexplained differences.

## 4. Design drafts

### 4.1 Receipt-linked cancellation (1-8)

**Fixed by D2 and D11.** Cancel a current-turn purchase by receipt, regardless of demand, with full restitution for its units. Older cargo uses ordinary sale. Keep the review's partial-quantity interpretation within the remaining receipt. A mixed cart must expose the receipt choice and older saleable quantity separately. Never let generic FIFO SellGoods consume the protected portion.

**Identity and recovery.** Allocate monotonic IDs per slot on commit. Bind request ID to canonical payload and outcome for the slot lifetime. Return the original response on retry before rechecking age or queue. A reused ID with changed payload conflicts. Store order, receipt, fill and reversal IDs, actor, market key, good/grade, side, request and execution weeks, requested/filled/remaining units, status and revision. Each fill records unit price, currency, gross, payer-specific fee, storage, tax, subsidy, known/unknown cost and currency, net, wallet and reservation deltas. Keep private parties and posting references off the public wire. Save the outcome and economic changes atomically before acknowledgement.

**Physical link.** agents/cargo.rs:16–45,193–211,243–285,710–725 combines holder/good totals with FIFO lots, without stable purchase IDs. BuyGoods currently creates one cart lot even for several shelf fills. Give each created lot a persistent lot_id and purchase_receipt_id, with fill allocations (fill_id, offset, units, remaining basis). Preserve units, book/group/tax basis, basis currency, origin, title/contract and replacement flag. Keep a derived ID-to-holder/good index in CargoTable. Preserve parent ID and disjoint ranges on split, avoid merging different receipts, track moves, rebuild index on load and cover rollback/preview. Legacy lots have no cancellable link. Validate unique IDs, aggregate quantities, ownership and residuals.

**Reversal.** Save the source cell and LotFill (economy/markets/lots.rs:63–78) including sequence, owner, intake price, basis/currency and agency custody, plus consumed source slices and before/delta records for charge accumulators, liens, reservations, opening guarantees and settlement links. Allocate partial reversals in deterministic fill order by cumulative integer differences so the last unit exhausts every original amount. Preflight the complete inverse, remove only selected cart slices and recompute load. Restore title in original shelf order, coalesce only matching source fragments, repair indexes and return supply. Reverse actual seller net, operator and agency remittances, FX legs, costs, tax, subsidies and scenario effects where present. Net out affected journal, inventory, period and repricing inputs. Keep linked audit entries outside economic totals. Commit or roll back everything together. Never restore a whole old world over unrelated commands.

**Deposit example.** commands/trade.rs:82–96,151–178 spends coins first and withdraws the shortfall if enabled and available. For 30 due with 10 coins and 20 drawn, restore 10 spendable coins, 20 to the original national deposit and 20 to bank reserves from the unwound payment. The deposit is a claim, not another 20 coins. Refund all attributable buyer costs in original currencies. Record actual paid amounts, nation, withdrawal ID, previous limit state and evidence deltas. agents/banks.rs:49–57 also records deposit flows. An ordinary redeposit would manufacture turnover. Reverse evidence and recompute last_withdraw_turn from surviving withdrawals (commands/support.rs:80–90). Full reversal restores the prior allowance unless another withdrawal still uses it. A surviving partial draw still consumes the applicable bank-run allowance.

**User approval needed for new constraints.** To guarantee cancellation after intervening actions, propose reserving return capacity and keeping proceeds needed for reversal unavailable to dependent spending until week close. Keep cancellable quantities in the cart until close, staging conflicting delivery, consignment, warehouse or departure actions until the window ends. This changes liquidity and action timing. Test against immediate repeated trading and scenario obligations before approval. If unrestricted onward disposal is required, a dependent transaction reversal design is necessary. A late insufficient-funds refusal or substituting older cargo would violate D2/D11. Also flag the proposed proportional split of mixed funding on partial refunds for economic approval. No new fees or buyer of last resort.

### 4.2 Weekly legs (2-3)

**Fixed goal.** Every journey week offers move or wait. Preserve directed edges, licences, carrier limits, the existing single trip roll and currency attribution. The following timing and economic extensions are proposals requiring user approval.

| Stage | Proposed rule and approval boundary |
|---|---|
| Prepare | Selection and quoting only. All existing stationary actions remain available. Revalidate after changes. Abandoning preparation costs nothing. |
| Depart | **User rule change** — first move commits departure at the week boundary after same-week cancellation rights close. Freeze route, options, eligible cargo, tariff valuation and movement weeks. A wait before departure advances ordinary time without buying passage. |
| In transit | **User rule change** — accept one move or wait per week, read-only records and save/load. Reject local trading, banking, cargo moves, facilities, new exchange orders and second departures. Continue scheduled obligations and existing order settlement. Waiting consumes a week with no progress, extra toll or new risk roll. Require explicit input before advancing. |
| Interruption | **User rule change** — pause progress for a blocking scripted interruption, persist its resolution and expose only permitted responses, save and inspection. Never charge a second departure or reroll on resume. |
| Abort | **User rule change** — at a reached node drop future unstarted edges free of charge. Mid-edge propose returning to origin over the number of movement weeks already travelled, with no new trip roll or instant teleport. Keep spent passage, route fee, guard fee and premium. Release the unearned entry toll. Do not undo incurred losses or settled claims. This return path needs explicit approval on directed routes. |
| Arrival | **User rule change** — on the final movement close, settle entry once, move player and owned ship together, observe local quotes and enable stationary commands next input. This shifts the current early ship docking and late Commands arrival. Test the one-week boundary explicitly. |

**Attribution.** Preserve one route fee per trip (DEC-017), plus passage and guards to departure households and insurance to the existing insurer in departure currency. **User rule change** — reserve the destination-currency toll at departure and pay customs on entry instead of transferring immediately. Preserve DEC-014/027 valuation. Track held, paid, released, lost and recovered amounts by trip and currency. No automatic FX. A freight breakdown may allocate variable charges by their actual cargo contribution with deterministic integer residuals. Keep fixed charges at trip level. **User approval required** before capitalizing costs into lot basis or changing any loss or refund amount.

**Encounters and saves.** Preserve DEC-026's single roll per trip at departure, including scripted raid precedence, guards, scenario suppression and cargo insurance. Persist resolved result and claim status. No reroll on wait, return, reload or retry. Save versioned trip ID, origin/destination keys, directed route, phase, movement budget and progress, departure and last processed weeks, pending choice/request, interruption, return progress, carrier/ship, cargo links, options, frozen quote, payment/hold links, encounter and observation state. Derive earliest arrival from remaining moves. For valid old in-transit saves retain prepaid and already-rolled status and remaining duration. Reject inconsistent combinations. Keep D7's data-hash check.

## 5. Corrections and omissions for the plan

1. Reconcile the opening “nothing was run” with the later scratch run. State that only validation succeeded, correct four visibility edits to five symbols, and separate the diagnostic from the outstanding organic sale. Do not infer global market intent from this sample.
2. Keep E2 and E3 merged with 6 and 8. The workspace pixel UI spec (2026-12-14, lines 115,138–140) defines E1 as removal before application. Cancellation after settlement needs a separate inverse transaction. Share request plumbing only. D5's sketch is interim in light of DEC-075 and the workspace 2026-12-15 world-map decision. No coordinate work is requested here.
3. Do not return raw TripQuote blindly. commands/travel.rs:36–51 includes destination-valued cargo and risk. Even repeated toll quotes may reveal remote prices. Expose the required aggregate payable costs, suppress private inputs and evaluate inference through one-good probes. Keep local observation and last-seen age separate.
4. D1 fixes the displayed buy price between repricing passes. Stock, eligible quantities and executable bids can change immediately. Preserve DEC-006 pricing inputs, DEC-061 coin conservation, DEC-143 title and DEC-036/044 deposit constraints. Scenario guarantees stay behind the scenario switch (rule 14).
5. An extra event cannot provide durable receipts. Saving a receipt necessarily changes persisted state. Require unchanged economics from instrumentation and unchanged state from queries. pipeline.rs:220–264 runs opening tax, relocation, currency refresh and bond evidence before normal commands. Define immediate posting boundaries explicitly. In particular stats/bond_evidence.rs:90–99,205 onward can skip deposits before a period opens. Never run all opening jobs again on every click.
6. Keep README priority 3 explicit. A delayed share/bond order must protect quantities as well as funds, respect existing ownership, collateral and exchange rules (DEC-129–133), and settle after calculation. Wire precision gives no authority to change denominations. Retain D7 compatibility checks and audit-only legacy history.
7. Replace the blanket merge barrier with §2. Use §3 for the distinction between the historical checkout rules and current investigation limits. No optimization, fixture, engine or native changes are authorized by this review.

## Questions for Claude

- Which planned milestone owns the reproducible natural older-cargo sale and refusal control, including arrival and funding evidence?
- Should the first implementation plan include scenario migration alongside free mode or assign it to a separate compatibility milestone?
