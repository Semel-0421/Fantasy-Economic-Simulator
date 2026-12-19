# V44 native 4-1 · Backend planning questions

[한국어](README.ko.md) · 2026-12-18 · For Claude Code in plan mode

Plan only. Leave the optimization lane untouched. No implementation, merge or deployment. Distinguish confirmed user decisions from open design questions. Identify existing support, decisions, owning modules, verification and dependencies. The backend owns economic decisions, NPC behavior, fills and settlement. The native app uses public queries and commands. Keep WASM retired.

## Evidence and limits

- This branch adds discussion documents only. Its parent c95b40f is a remote backend reference. The local native experiment used e09a8a6 with a selective V44 presentation import in 27c4018 and follow-up 4-1 work. Do not assume equivalence. Identify the integration commit and supported data version first.
- data/free, seed 1, data hash 14694245040191592437. In Aurelia Hamlet 1, week 27, buy one produce@low (ID 4) with 500 cash. Price 3, debit 3, cart 0 to 1, week 28 cash 497. Preview, actual event and restart agreed. Zero fee was inferred by reconciliation.
- **Review resale rejection first.** Starting independently from that opening state, buy one of each stocked item (IDs 4, 8, 9, 16, 17, 96, 108, 136, 137, 161) and preview selling one unit at the same market. All ten attempts lacked a funded bid. Requesting the displayed stock for the purchase gave the same result. Requested quantities do not imply full fills. A separate 55-purchase sequence on seed 1 also produced no successful sale preview in the attempts made. Successful sale was demonstrated only with test-specific demand and pricing. Do not generalize to other markets or seeds.
- Distinguish inventory, available dealer funds, resale room and demand. An immediate same-market refusal may be intended. Inspect engine/fes-sim/src/commands/trade.rs, commands/trade/resale.rs, preview.rs and views.rs.

## Priority 1 · Trading

1. **Confirmed.** Goods trades are immediate and repeatable within the same week without arbitrary per-turn quantity or count caps. The adapter currently uses preview_queued then queue and step, advancing a week. Specify a public operation independent of time progression, same-week refresh timing for stock and prices, partial fills, refusals and immediate save/resume. Preserve actual stock, money, cargo and license constraints.
2. **Open.** What is the intended path if the starting market lacks bids? Supply a reproducible organic sale and a rejection control. Decide which reasons such as insufficient funding, absent demand, licensing and capacity can be disclosed. Adding an artificial buyer or changing economic parameters requires a separate decision.
3. **Contract.** Distinguish purchasable stock, cart ownership, saleable quantity, displayed market price and actual bids. Request stable rejection codes and public arguments for localization. For split orders and foreign currency, identify order and fill IDs, market, side, request and execution week, requested quantity, per-fill quantity, price and currency, fees, tax, basis, net settlement and wallet deltas. Avoid inferring costs from cash changes alone.
4. **Accounting checks.** In an isolated local cash transaction, gross equals the sum of quantity times price per fill. A purchase debits gross plus buyer costs. A sale credits gross less seller costs. Cart change must match fills. Reconcile foreign currencies, deposits, reservations and subsidies separately. Check economic invariance on rejection and cancellation, receipt lookup after lost replies, duplicate protection and save/resume after two same-week trades.

## Priority 2 · Map and settlement

- The free map exposes 8 cities, 20 villages and 54 directed links. The native diagram uses illustrative coordinates. Define stable site IDs, terrain and coordinate coverage, direction, base turns versus actual duration and freight quotes. Destination selection alone must never move the player or advance time.
- Each travel week should offer movement or waiting. Define allowed actions at preparation, departure, interruption, arrival and save, cost attribution, refunds and observation dates for last-known prices. Keep private remote prices and NPC decisions hidden.
- views::exchange covers listed facilities. Define a local list of markets, bank branches and public facilities, availability and lock reasons, ownership and purchase eligibility.

## Priority 3 · Later integrations

Securities orders fix price and quantity in the order week and apply after the next turn calculation. Plan reservations, cancellation, failed settlements and separate balances. Define dates, money precision, silver conversion and lossless transport outside the safe integer range. Native slots store engine saves, data hash, week and ledger. Agree on compatibility when data changes, old purchase-only ledgers, receipt lifetime and crash recovery.

**Claude deliverable.** Provide a bilingual support matrix and minimal staged plan, separating questions for the user. Distinguish independent work before optimization finishes from integration checks afterward. Exclude unrequested benchmarks and golden hash comparisons for investigations.
