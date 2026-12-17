# Market access and trading rules

## Did the market run out for ten years?

### Takeaway
C repeatedly saw zero available grain. The record cannot establish an absence of physical grain or production.

### Cited Findings
- Independently parsed each 다음 주 action's five shop rows from [C events](evidence/blind-v43r/C/events.ndjson). All 520 distinct weeks 26–545 in Aurelia Village 2-1-2 showed zero low and mid grain, displayed ranges 5–9 and 8–16 coins. Low and mid produce stocks ranged 13–17 and 462–1,344, low fish 6–17, each always priced 3. The three summarized rows match [comparison lines 982–1004](evidence/blind-v43r/comparison.json). Repeated observations share one history.
- [V43 free data loader lines 22–25](evidence/ux-v43/engine43.js) loads [goods lines 1–6](evidence/ux-v43/data/goods.csv). Grain has empty class and zero base demand, unlike produce. [Recipes lines 3–15 and 126–157](evidence/ux-v43/data/recipes.csv) include mid grain farm outputs and mill and malt inputs. Direct household grain purchases are a weak explanation.
- In the V42 source snapshot [market view lines 351–362](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/economy/pricing/mod.rs) reads integer prices converted to fixed point and [owned units lines 136–138 and 497–499](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/economy/markets/lots.rs) subtract reservations from physical units. [UI lines 17, 43–47](evidence/ux-v43/trade43.js) floors this value for price display. [Repricing lines 59–101](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/economy/pricing/reprice.rs) rounds steps, applies anchor pull and a minimum. Default minimum is [1, line 458](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-data/src/config/defaults.rs), with [price.min override line 12](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-data/src/config/prices_and_currency.rs) absent from [free config](evidence/ux-v43/data/config.csv).
- [Conlon and Mortimer 2013, abstract](https://doi.org/10.1257/mic.5.4.1) tracked vending availability at four-hour intervals to account for demand estimation bias and substitution. This is a measurement analogy only.

### Inferences
- For each node, grade, week and phase reconcile closing physical units = opening + deliveries + new listings − withdrawals − fills − losses, classifying each crossing once. Separate reserved units, eligibility and player affordability. If arrivals clear before input, diagnose timing and access. If none arrive, trace production, grade conversion, local retention and routing. Compare adjacent nodes. Record pressure, rounded delta, anchor, minimum and update dates before attributing 3 to a floor or changing prices.

### Gaps
- No phase ledger or live configuration dump. Snapshot source correspondence to the exact binary was not independently established.

## What should a trader know?

### Takeaway
Reference prices can mislead when no buyer can pay. Preserve discovery through dated observations.

### Cited Findings
- [C events](evidence/blind-v43r/C/events.ndjson) contain one sale review at week 546, showing reference 2 and no buyer after buying 11 at 3. [Dealer offer lines 62–66](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/economy/markets.rs) computes retail less one with minimum zero. [Resale lines 267–324](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/trade/resale.rs) considers local dealer eligibility, cash, room and contracts. [Trade lines 248–249](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/trade.rs) reports empty bids.
- [EVE official matching rules](https://support.eveonline.com/hc/en-us/articles/203218932-Buy-and-Sell-Orders) distinguish order sides and apply range, price and remaining quantity constraints. This supports distinguishing executable depth from a quote, without establishing an optimal disclosure policy.

### Inferences
- 500 − 11 × 3 = 467 cash. A hypothetical full resale at 2 returns 22, a loss of 11 before costs. No realized sale. Reconcile each currency's cash change to settled receipts minus payments and fees plus net transfers, reserving funds separately. Compare net receipts after travel costs and elapsed weeks against a feasible alternative using the same starting funds and capacity. No opportunity cost estimate from C alone.
- Test last-seen place, week, quantity and quote versus local-only information on matched routes. Measure failed trips, correct recognition of stale data and exploration. Keep unknown values blank and revalidate on arrival. Avoid guaranteed buyers or omniscient live maps based on C.

### Gaps
- Earlier funded bids and the final binding constraint are unknown.

## Which timing rules need verification?

### Takeaway
Keep intended rules and prototype behavior separate.

### Cited Findings
- UX notes lines 26 and 55 (local V41 notes) require repeatable immediate goods trades and weekly move or wait. [V43 shop lines 82–83](evidence/ux-v43/trade43.js) discloses next-week processing and [bridge lines 35–39](evidence/ux-v43/engine43.js) queues orders. [Travel lines 32–42](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/agents/travel.rs) auto-arrives at a preset turn.
- [Command fields lines 45–52 and 107–113](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/player_command.rs) specify issuer and amount for bonds, facility and count for shares. [Shares lines 95–131](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/securities.rs) use world price. [Bonds lines 96–142](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/737cc8c553ed789f0afd220db53d0ce962bb1b7b/engine/fes-sim/src/commands/bonds.rs) use amount.

### Inferences
- Test repeated same-week trades with updated balances, wait mid-trip without progress, and a controlled price change between order and next-turn settlement against the brief's fixed quantity and price requirement. Check reservation, cancellations and double settlement separately.

### Gaps
- No evidence here of actual securities price slippage or a bond repricing defect. No simulation reruns.
