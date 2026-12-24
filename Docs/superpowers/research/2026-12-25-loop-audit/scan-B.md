# Scan B: `fes-sim/src/agents/` without `merchants/` and `intermediation/`

Checkout `D:/FES-work/m3-scan` at 9021eb8e. Paths are relative to `engine/fes-sim/src/agents/`. Nothing was built, run or measured: every count below is worked out from the code.

"Before" = 1 gold is 1 unit. "Now" = 1 gold is 100 silver. A transfer of 0 writes no journal record (`stats/journal.rs:974`), so a part that used to round to 0 was free and now costs a transfer.

## 1. The 41 listed sites

None of the 41 is a finding by itself.

| file:line | function | what bounds the passes | class | cost of one pass |
|---|---|---|---|---|
| asset_prices.rs:148 | sell_land_for_player | plots, one less a pass; breaks if households cannot pay | rows | land price + 1 transfer |
| bank_seizure.rs:178 | sell_plots | player plots at the node; breaks when nothing was raised | rows | full valuation (margin shortfall, up to twice a plot) |
| bank_system.rs:386 | check_margin | player loans, next loan every pass | rows | full valuation (`sell_assets`) |
| banks.rs:179 | fit_claims | trailing empty rows | rows | cheap |
| bond_desk.rs:680 | live_rooms (tests only) | trailing zero pairs | rows | cheap |
| cargo.rs:296 | take from lots | lots | rows | cheap |
| contract_system.rs:202 | signing | configured count per nation; ends when nothing was signed | rows | full search |
| credit_system.rs:487 | service_bonds | bond rows | rows | touches a table |
| credit_system.rs:494 | default scan | bond rows; each default removes the issuer's rows | rows | touches a table |
| credit_system.rs:550 | default_company | bond rows | rows | cheap |
| demand_forecast.rs:778 | shorts climbing | tree depth | rows | touches a table |
| demand_forecast/bid_pass.rs:133 | push_member | tree depth | rows | cheap |
| facilities.rs:154 | learn_slot | tree depth | rows | cheap |
| facilities.rs:246 | spawn_exclusive | configured count | rows | cheap |
| facilities/remote_sale/hire_pass.rs:202 | surveyed | worker count | rows | one evaluator fork |
| facilities/remote_sale/sale_pass.rs:106 | sell_all | lots; `apply_surveys` always uses at least 1 | rows | full search (survey) |
| finance_system.rs:201 | trim history | records over the limit | rows | cheap |
| input_store.rs:430 | consign inputs | input lots; a pass ends a lot or fills the room | rows | touches a table |
| investment.rs:265 | list_new_groups | groups | rows | cheap |
| labor_market.rs:248 | pay_pooled_wages | nodes + payers (two pointers) | rows | 1 transfer; see finding 9 |
| merchant_vehicles.rs:163 | cell_to_order_from | tree depth | rows | cheap |
| private_banks/postal.rs:275 | pay_out_orders | money orders: next or removed | rows | 1 transfer |
| private_banks/term.rs:474 | mature | buckets: next or removed | rows | scans every deposit; see finding 1 |
| private_banks/term.rs:533 | remove_bucket | deposits | rows | cheap; row count grew, see finding 1 |
| production/lines.rs:45 | input_sources | tree depth | rows | cheap |
| production/lines.rs:194 | find_nearest_market | tree depth | rows | cheap |
| production/lines.rs:214 | find_ancestor_market | tree depth | rows | cheap |
| requests/flights.rs:133 | take_arrived | flights | rows | cheap |
| requests/lots.rs:199 | drop_lots_of | lots | rows | cheap |
| seeding/opening/opportunities.rs:712 | affordable_trade | binary search over units | bits | full trade quote |
| seeding/opening/opportunities.rs:792 | range test | tree depth | rows | cheap |
| seeding/opening/opportunities.rs:796 | range test | tree depth | rows | cheap |
| share_capital/write_off.rs:36 | take_short | short rows of the facility | rows | touches a table (rescans it each pass) |
| share_capital/write_off.rs:140 | cancel_rows | share rows | rows | cheap |
| start/demand.rs:200 | closeness | tree depth | rows | cheap |
| start/demand.rs:683 | levels_for | facility types × (level cap − 1); goods, not money | rows | cheap |
| start/history.rs:145 | crop_yields | tree depth | rows | cheap |
| start/history/effects.rs:251 | found_places | target places; goes on only if a pass founded one | rows | full search |
| state_projects.rs:479 | finish | projects | rows | touches a table |
| ventures.rs:355 | far market | tree depth | rows | cheap |
| ventures.rs:388 | sail | binary search over units | bits | cheap |

## 2. Sites found by the extra greps

| file:line | function | what bounds the passes | class | cost of one pass |
|---|---|---|---|---|
| private_banks/term.rs:667 | npc_deposits | household nodes + groups; **one new row each, every week** | **per-unit-rows** (finding 1) | 1 transfer + 1 row |
| private_banks/shares.rs:495 | take_up_bank_right | shares in the right, one at a time | **step-search** (finding 2) | cheap |
| money_ledger/households.rs:106 | transfer_weighted | populated nodes of the nation, + 1 | **per-unit-rows** (finding 3) | 1 transfer |
| production/upkeep.rs:225 | settle_wages | wage recipients, + 2 | **per-unit-rows** (finding 4, known) | 1 transfer or accrual |
| private_banks/invest.rs:60 | sell_holdings | the seller's bond rows | **stall** (finding 5) | scans bonds and buyers |
| private_banks/fund_shorts.rs:164 | FundDesk::sell | all facilities | **stall** (finding 6) | full valuation |
| bond_desk.rs:568, :627 | subscription, raise_as | buyers | **per-unit-rows** (finding 7) | 1 transfer, maybe 1 row |
| private_banks/postal.rs:139-191 | collect_postage | populated places | **per-unit-rows** (finding 8) | 1 transfer |
| nobles.rs:200, :241 | collect_tax, collect_allotted_tax | payers × 3 or 4 shares | per-unit-rows, minor (finding 9) | 1 transfer |
| money_ledger.rs:154 | pay_from_group | household accounts, then one covering pass | per-unit-rows, minor (finding 9) | 1 transfer |
| bond_desk.rs:283 | take_for_security_above | towns | per-unit-rows, minor (finding 9) | 1 transfer |
| requests/post.rs:267, requests/town.rs:293 | raise_rewards, raise_reward | requests, one rise a week | per-unit-rows, minor (finding 9) | 1 transfer |
| asset_markets.rs:433 | weekly principal | 2 banks a book | per-unit-rows, minor (finding 9) | transfers |
| policy_system.rs:290 | lobbying | groups | per-unit-rows, minor (finding 9) | 1 transfer |
| migration_system.rs:157, :296 | migration | villages × towns, yearly | per-unit-rows, minor (finding 9) | 1 transfer |
| start/demand.rs:416 | settle | 24 fixed passes | rows | touches a table |
| bank_seizure.rs:105, :139, :307, :375 | seizure steps | rows; amounts in closed form | rows | valuation |
| nobles.rs:103, :390 | title shares, fief_purse | 3 titles; length of the chain | rows | cheap |
| private_banks/term.rs:268, :398, :739, :751, :839 | split, draw, funding rows | weights, buckets, funding rows; rest in one step | rows | cheap |
| bank_system.rs:626, :637 | refill_shares | 3 accounts a nation; wallets | rows | cheap |
| asset_markets.rs:299, :327, :435, :450, :473, :606 | book steps | books, nodes, facilities, banks | rows | touches a table |
| shorts.rs:386 | buy back | short rows; count in closed form | rows | valuation |
| requests/settle.rs:103, :241 | settle | requests, flights, lots | rows | touches a table |
| state_spending.rs:37 | weekly state spending | nations | rows | pays through finding 3 |
| credit_system.rs:690 | sell_state_bonds | nations | rows | pays through findings 3 and 7 |
| ../economy/coinage_split.rs:34 | fill (helper) | each pass caps at least one entry | rows | cheap |
| ../economy/fiscal_math.rs:31, :49 | service_year, largest_face (helpers) | 52 weeks; binary search | bits | cheap |

## 3. Findings, most important first

### Finding 1. `private_banks/term.rs:667` `npc_deposits`: per-unit-rows, and the rows are rescanned for every group

- **Path.** `bond_desk.rs:81-106 depositors` lists every household node and every group whose `bond_buy_share.mul_int(spare)` is above 0. `term.rs:667-681` opens a deposit for each. `open_deposit` (307-352) always pushes a new `TermDeposits` row (347-350), which lives 52 weeks.
- **Why it multiplies.** `TermDeposits::held` (111-116) scans all rows. `economy/national_credibility.rs:89-102 term_held` calls it for both banks of the nation, and `placeable` (118) calls that for each entrusting group in `move_custody` (188, unless the nation is behind on its debt) and again in `count_entrusted` (234). That is up to 4 full scans a group and week. Other scans: `mature` (474), `remove_bucket` (533), `term_principal` (national_credibility.rs:270).
- **Scene.** The share is 5 per mille (default `credit.bond_buy_permille`). One node needed about 100 gold idle for a row before; about 1 gold is enough now, and gives a deposit of 1 silver. A nation of 33 nodes with 50 gold idle each: 0 rows before; now 33 a week and 1,716 standing after a year, with a transfer in and one out for each. With 300 entrusting groups those rows alone add 300 × 4 × 1,716 = about 2.1 million row visits a week, from 0.
- **Certainty.** Mechanism read and certain. How many nodes hold 1 to 100 gold idle is a guess.
- **Smallest repair.** A least deposit of 1 gold, like the other `LEAST_` floors: less than that stays in the purse. Separately, add up what groups hold once a week in one pass over the rows, and let `placeable` read that. The second part changes no result.

### Finding 2. `private_banks/shares.rs:495-498` `take_up_bank_right`: step-search

- **Path.** The count starts at the player's right and goes down one share at a time until `cost_of(price, n) <= coins`.
- **Scene.** `bank.shares` starts at 10,000 and a bonus issue multiplies counts by `share.regroup_ratio` = 10. A right of 1,000,000 shares and coins for 1,000: 999,000 passes for one command. Same before and after the unit move, because shares did not scale. At the opening count it is at most about 10,000 cheap passes.
- **Certainty.** Read and certain. It runs only on a player command, so it is no weekly cost.
- **Smallest repair.** Use the closed form that is already there (`shares_for`, line 188), then the minimum with the count. Two cares: `shares_for` gives 0 for a price of 0, where the present search gives the whole right; and `cost_of` may round, so check the count at the edge. `share_capital/companies.rs:441` already uses the closed form.

### Finding 3. `money_ledger/households.rs:93-113` `transfer_weighted`: per-unit-rows

- **Path.** One transfer to each populated node (106-110), then a second one to the first node for the rest (112).
- **Callers.** Weekly: dividends to household holders (`production/upkeep.rs:312` → `share_capital/companies.rs:149`), nobles (`nobles.rs:313`), state spending (`state_spending.rs:49`, `:51`), fund short fees and buy-backs (`fund_shorts.rs:116`, `:144`), loans from asset books (`asset_markets.rs:510`, `:673`). On events: `shorts.rs:237/336/348`, `private_banks/shares.rs:319/354/389/677`, `companies.rs:181/186/199/828`, `credit_system.rs:705`, `ventures.rs:84`.
- **Scene.** A nation of 33 nodes of similar size. A dividend part of 5 gold: every share rounded to 0 and the rest went out as 1 transfer before; 33 + 1 now. A part of 0.4 gold: 0 before, up to 34 now. This repeats for each dividend-paying facility with household holders, each week.
- **Certainty.** Mechanism certain; how many small payments there are is likely, not counted.
- **Smallest repair.** Add the rest to the first node's share before paying, as `labor_market.rs:243` does. That saves one transfer a call and keeps every balance. The large saving needs more: gather a week's payments to a nation's households and pay each node once.

### Finding 4. `production/upkeep.rs:208-230` `settle_wages`: per-unit-rows (already known)

- **Path.** One settlement for home, one a recipient, and one more to `recipients[0]` for the rest; the same again for unpaid wages through `accrue`.
- **Scene.** From the brief: 33 payments a facility and week where it was 4.6.
- **Certainty.** Read and certain. **Repair:** as finding 3.

### Finding 5. `private_banks/invest.rs:60-68` `sell_holdings`: stall, bounded by the seller's bond rows

- **Path.** `resell` asks for the coins still needed. `bond_desk.rs:566-575 subscription` floors every buyer's part, so a sale can leave up to (buyers − 1) silver. The next row is asked for that rest and every part floors to 0. Each such pass still runs `issue_rows` over the bond table and builds the buyers. Then line 78 values a share and sells a whole one (at least 100 silver) for the few silver missing.
- **Reached from.** `fund.rs:452 raise_coins` (redemptions weekly at `fund.rs:544`, `fund_shorts.rs:104`, `:134`), `companies.rs:555`, `sell_for_liquidity`.
- **Scene.** Need 1,000 silver, 12 buyers with like offers, 60 bond rows: the first row raises 996, the other 59 rows move 0, then one share is sold for 4 silver. The rest is the same number of units before and now. What is new is that a need below 1 gold used to be 0 and never started the walk.
- **Certainty.** Mechanism certain; how often is likely.
- **Smallest repair.** In `subscription`, give the rest to buyers that still have room. That mends it for every caller. The alternative is to stop when the rest is smaller than the number of buyers.

### Finding 6. `private_banks/fund_shorts.rs:164-205` `FundDesk::sell`: stall, bounded by facilities

- **Path.** It ends early only at `cost >= target` (165). When less than one share price is missing, it still values every facility left (`share_price`, 171) and computes `room` (176, scans shares and shorts) to get a count of 0.
- **Scene.** Target 12,345 silver and all prices at the floor of 100: it stops at 12,300, then values every later facility for nothing. With 400 facilities and the target met at the 10th, 390 wasted valuations a fund and week. Before, a price floor of 1 hit any whole target exactly.
- **Certainty.** Mechanism certain; it runs only while the market is heated, so mild.
- **Smallest repair.** End when `target - cost` is below the least share price.

### Finding 7. `bond_desk.rs:568-577` and `:627-645`: per-unit-rows on bond issues

- **Path.** Each buyer with a part above 0 pays one transfer and may get a new `BondTable` row. Rows are served weekly (`credit_system.rs:506`, `debt_service.rs:173`).
- **Scene.** An issue of 10 gold over 30 like buyers: every part was 0 before, so nothing was raised; now 30 rows of 33 silver. A row below 1 gold is redeemed in one week (`LEAST_*_PRINCIPAL` = 100), so rows do not pile up.
- **Certainty.** Likely; mild.
- **Smallest repair.** A least part a buyer, the rest to the largest buyer. Note that this again refuses very small issues, so it is a rule change and not only a repair.

### Finding 8. `private_banks/postal.rs:139-191` `collect_postage`: per-unit-rows

- **Scene.** Postage is 200 silver for 1,000 people (was 2 gold), with a carry from place to place. Villages of 100 people: 1 gold from every 5th place before; 20 silver from every place now. Five times the transfers there, at most one a populated place and week.
- **Certainty.** Read and certain; small.
- **Smallest repair.** Bill whole gold and keep the carry, or accept it.

### Finding 9. Minor, same kind; no repair proposed

Each of these pays a part that used to round to 0. All are bounded by rows.

- `nobles.rs:200-218`, `:241-248`: tax shares, 3 or 4 transfers a payer.
- `money_ledger.rs:154-185`: one transfer a household account.
- `bond_desk.rs:283-296`: one a town.
- `labor_market.rs:248`: nodes whose wage share was 0. The rest is already put into the first weight, so this is the model for findings 3 and 4.
- `requests/post.rs:293-311`, `requests/town.rs:309-326`: a reward rise may be a few silver, one transfer a request and week.
- `policy_system.rs:321`, `asset_markets.rs:433-439`, `migration_system.rs:296` (yearly).

## 4. What I did not look at

- **Only loop headers seen in greps, bodies not read:** `strategic_subsidy.rs`, `defense.rs`, `roads.rs`, `investment.rs`, `order_system.rs`, `trade_place.rs`, `receipts*`, `state_projects.rs`, `production/job/*`, `production/bankruptcy.rs`, `seeding/` beyond the listed sites, `private_banks/guarantee.rs`, `private_banks/resolution.rs`, `contracts/`, `contract_system/`. No bound in those headers is an amount. Payments inside those bodies were not checked for per-unit-rows.
- `migration_system.rs:375` (`for _ in 0..14`), probably a test.
- **Recursion:** no search for functions that call themselves (the pattern needs backreferences, which Grep does not support).
- **Loops in helpers outside the area**, except the ones named above.
- **No measurement.** Counts in findings 1, 3, 5, 6 and 7 are worked examples.
