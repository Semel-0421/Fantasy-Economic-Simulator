# Task R13: price risk from real swings (MH1, MH3)

**Please look at these first**

1. **A market's change is counted a week.** Regions step their prices every 2 weeks, nations and continents every 4. The spec says "the average weekly price change", so the last step of a market is divided by its weeks, and every market counts each week, also when it did not step. The plan's `week_swing(price, prev)` has no weeks and would have counted a region double and a nation four times; it is `MeanSwing { add(before, now, weeks), mean() }` now.
2. **Which nation.** The swing is that of the nation the load goes to, since the price falls there. A place outside the nations (a market of the continent) has none; there the group's own nation counts. The bank that sells the cover is that of the group's nation, as before.
3. **The chance is in whole thousandths.** 10 permille do not fit 16 binary digits; without rounding, three weeks would give 59.97. Rounded, the start gives exactly the 60 of before.
4. **Across the sea** no cover is sold, but the fear is there: a free load for another continent loses the whole fear when compared.

**Built**

- `agents/price_swing.rs` (new): `MeanSwing`, `fall_chance`, `close_week`; `Discontent.swing` (nation x base good, raw), starts at 10 permille, moves a thirteenth of the way at the end of each week, saved in `agents.discontent` (version still 1). A negative swing or a wrong length is refused.
- `merchants/job_risk.rs` (new): `buy_cover`, moved out of `job_sales.rs`, and what it weighed, now shared (`price_risk`, `cover_bank`), with `score_at_risk` for the comparison. Fear and fee are one computation for both.
- `buy_cover` takes the mean chance of the own goods aboard by their value (`load_at`).
- `took_a_request` compares the order with the free load's profit less its risk. `search.score` and `search.profit` are not touched: the choice among free loads, the bids and the booked profit stay.
- The fee counts as the risk only where the cover can be had: a bank with room, a destination on the same continent, and coins for the fee after the load is paid.
- `merchants.hedge_chance_permille` is gone from the reader, the defaults, the parity text, both `config.csv` and the table in `Docs/GDD/02_Data_Formats.md`. `merchants.hedge_swing_factor` 2 and `merchants.hedge_chance_max_permille` 500 are in `RegionalRules` and both files. The client does not read any of them. The copies of the old C# project (`Assets/`) keep the old key.

**Tests**

New, `tests/price_risk.rs` (7): the six of the plan and `the_swing_follows_the_markets_of_the_nation`. The comparison runs through `MerchantSystem` on one road: fifty units bring 1,000 as a free load and 850 as an order; fear 240 for the cautious and 80 for the bold; a fee of 80 or of 160; a bank without coins. New in `job_risk.rs`: `goods_count_by_their_value`.

| Older test changed | Why |
|---|---|
| `discontent::a_wrong_figure_is_refused` | also a negative swing |
| `private_banks_products::cover_premium_and_claim_use_bank_capital` | the key is gone: factor and most at 1,000 instead of the chance at 1,000 |
| `detailed_freight_tests::price_fall_cover_is_priced_on_own_cargo` | the same |
| `collection_tests` (`Firm::new`) | `Discontent::new` takes the swings |
| `fes-data` `dispositions` | the two keys are in the list |

**Checks**

- On stubs (chance 0, no swing): 7 run, 6 failed for the expected reasons; `a_calm_one_sells_none` passes there by its nature.
- Built: `price_risk`, `discontent`, `requests_merchants`, `private_banks_products`, `systems_merchants`, `detailed_freight_tests`, `collection_tests`: 66 run, 66 passed. After the last change in a test: `price_risk` and `job_risk` 8 of 8.
- `fes-data` `dispositions` 4 of 4. fmt and clippy clean.

**Not run:** the whole suite, neighbour suites, the full map, the client.

**Older tests that may turn red:** those that count premiums, claims or orders taken by merchants in the sample world over many weeks (`private_banks_long`, `economy_health`, `requests_reward`), and recorded saves or hashes: the section of discontent is longer.

**For the next task:** nothing.
