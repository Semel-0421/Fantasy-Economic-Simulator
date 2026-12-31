# Stage 2, part C: shelf lots pass with the facility, a mine keeps the fee it saved

Model: Opus. Order S2-C of 12-27. Branch `claude/m3-view-fields`. Large set = `data/fullscale`, seed 1, game build, one worker.

**Part 1b (rework after the review) is at the end. Where it differs from the text of part 1 or part 2, part 1b holds.**

**In short**

1. Shelf lots, reserved ones too, no longer hold a due auction. No auction is refused for a title any more. In three years 186 auctions of the large set close; before the repair it was 8.
2. Ordinary bankruptcy had the same wait without end, and is repaired the same way: before, no facility with stock ever went bankrupt.
3. The list of open auctions still grows (1,669 after three years, before 1,718). What refuses now is the family without cash: 115,642 of 116,151 refusals. Nothing is built for it, as ordered.
4. A mine that the renewal refuses only for its buffer now keeps the fee. In the flat start all six mines renew; before, two lapsed.
5. Two things need a rule: a bankrupt facility whose group cannot refill it waits without end, and in the large set 412 of 457 mining rights still lapse at turn 260 (416 before), because the mines never earn the fee.

| Commit | What |
|---|---|
| `d40ed6fd` | Part 1: auctions and bankruptcy, with tests and GDD |
| `1498bb46` | Part 2: the dividend keeps what the renewal asks, with the test and plan 4m |
| `9d6c7f07` | Reviewer's note 1: the lines cache key holds `aid_kind` |
| `568db5a1` | Reviewer's note 2: the credibility tests check that the config values are over 0 |

## Part 1: auctions

### What changed

- `bank_system/pending_titles.rs`: a close waits for secured bills and request flights only. The lots stay in the facility's name; no coin, lot or save field moves (the cost basis does since part 1b).
- The same test serves the player's winning bid, so it closes on a producing facility.
- `production/bankruptcy.rs`: `go_bankrupt` waits for the same two things.
- Gone with the lot test: `go_bankrupt_all` and its owner index, `lots/succession/title_walk.rs`, three probe counters. `lots.rs` and `remote_sale` are not touched.
- `SYS_BANKING.md` and `SYS_PRODUCTION.md` say it in one sentence each.

From the parked `7e20d096` I took the idea of the tests, not its rule.

### What section 15 lists beside it

| Case | Wait without end? | Done |
|---|---|---|
| Ordinary NPC bankruptcy, held by shelf lots | **Yes, the same fault.** In the old saves 80 / 151 / 198 / 167 / 145 facilities were 5 or more weeks below zero at the ends of years 1 to 5, the longest for 252 weeks. All had lots | Repaired |
| The same facilities, but the owning group is too poor to refill | **Yes, another one.** 49 / 128 / 173 / 143 / 116 of the facilities above. `take_over` returns and the facility stays below zero | **Needs a rule.** Nothing built |
| Storage fees and a storage debt | No. The auction test does not read a storage debt (only the parked version and the direct purchase do) | Nothing to repair |

After the repair 183 / 241 / 293 facilities go bankrupt in years 1 to 3 and are refilled. 62 / 117 / 151 are still 5 or more weeks below zero at the year ends.

### What the facility owes at a close

Read in the code, not changed:

| | At an auction close |
|---|---|
| Storage debt | Nothing happens to it. It stays on the facility's account and passes with it |
| Arrears (cash below zero) | An NPC buyer pays the start cash that is missing on top of the price, and the count of weeks below zero starts again (DEC-109) |
| Secured bill, request in flight | The close waits |

At a bankruptcy a storage debt stays with the lots; without a lot it is written off (part 1b).

**For the lead:** a bankrupt player facility now goes to auction with its shelf lots, as a seized one already did. DEC-052 gives the player a claim on the warehouse only and is silent on the shelf. The direct purchase of a facility still sends the lots to the former group; I left it.

### Tests

Six in `bank_system/auction_title_tests.rs`: sold with unsold stock; a reserved lot passes and its reservation holds; the player's bid closes on a producing facility; a secured bill holds the close until it is settled; a request in flight holds it; a save between due and close loads to the same bytes.

In `tests/owned_lots.rs` one test asserted the fault (a facility with consigned output never goes bankrupt). It is replaced by `a_facility_with_unsold_output_goes_bankrupt_and_keeps_its_lots`.

### Two small runs, five years, `testing` on, seed 1

Coin gap 0 in every week, every self-check passed, every year-end save loads to the same bytes.

| Year | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| Flat: closed / open | 2 / 22 | 9 / 29 | 3 / 28 | 2 / 26 | 0 / 26 |
| Flat: bankruptcies | 11 | 2 | 0 | 0 | 1 |
| Living: closed / open | 5 / 1 | 0 / 4 | 0 / 11 | 9 / 25 | 5 / 28 |
| Living: bankruptcies | 0 | 2 | 0 | 8 | 5 |

### A save written before the repair

The save of year 2 of the large set (turn 124) loads under `testing` and runs 8 weeks: coin gap 0, all self-checks pass, 95 auctions close. The save of year 4 runs 40 weeks in the game build: coin gap 0, 203 close. Both end in a save that loads to the same bytes. These two runs already hold part 2.

### Three years of the large set

Coin gap 0 in every week. "Before" is the run B1.

| | Year 1 | Year 2 | Year 3 |
|---|---|---|---|
| Open at the year end | 428 | 1,061 | 1,669 |
| – before | 470 | 1,192 | 1,718 |
| Due at the year end | 414 | 1,050 | 1,664 |
| Closed in the year | 25 | 76 | 85 |
| – before | 0 | 3 | 5 |
| Checks of due auctions | 6,256 | 39,150 | 70,931 |
| Refused: pending title | 0 | 0 | 0 |
| – before | 6,691 | 43,082 | 74,966 |
| Refused: no family, or no cash | 6,213 | 38,888 | 70,541 |
| Refused: asking price | 18 | 186 | 305 |
| Shelf lots | 445,515 | 683,865 | 904,713 |
| – of facilities held by a bank | 24,729 | 90,135 | 195,011 |
| `agents.banks`, seconds | 0.38 | 0.60 | 0.74 |
| – before | 0.62 | 0.88 | 1.27 |

Tests ran beside this run, so the seconds are rough.

## Part 2: mining rights

### What I took and why

In the last 52 weeks of a right the dividend leaves at least the whole fee **and** the renewal's own buffer (26 weeks of costs at full capacity). It is the example of the order and the smallest change: one function, `early_renewal_cash`, now gives the number to both sides, so they cannot drift apart. The renewal's buffer of W4 is as it was. Before the last year and after a lapse nothing changes. A mine that never reaches fee and buffer keeps what it has, and in the last week the fee alone decides.

Test: `a_mine_refused_only_for_its_buffer_keeps_what_the_renewal_asks` in `tests/metals_rights.rs`. Case 194 renews in the last week with the fee alone; case 196 renews as soon as it holds both; a mine one coin short of the fee lapses. No dividend leaves before the renewal; coins conserved. It fails without the change.

### Flat start, `data/free`, seed 1, 265 weeks

Coin gap 0. All six renew.

| Mine | Renews at turn | Weeks left | Before the repair |
|---|---|---|---|
| 191, 192 | 212 | 48 | the same |
| 193, 195 | 214 | 46 | the same |
| 196 | **234** | 26 | lapsed at 260 |
| 194 | **260** | 0 | lapsed at 260 |

### Why 5 units a week instead of 50

- **The buyers limit it, not the quota and not the price.** A mine digs a market part and a crown part. The market part is the full output times the demand forecast, and that stands at its floor, `production.forecast_min_permille` = 100: 10 % of 50 is 5. It stood there from turn 53 on in all six mines. The stock on the shelf still grows (mine 191's cell: 2,484 units at turn 212, 2,842 at turn 259).
- The crown part fills the rest up to the right's 50 units, but only while the nation's metal is below its target. The target rises at the new year. The crown then buys for 4 to 7 weeks and the gap is closed for the rest of the year. In year 5 (turns 209 on) that ended at turns 212 to 214. The nation had coins left (about 20 million it could spend).
- So a mine lives on these few weeks of each year.

**Large set: the same.** In turns 124 to 131 and 228 to 259 all 457 mines stand at the floor and dig 5 a week, with a crown part of one unit at most, although every nation could spend. After the new year of turn 260 the mines that hold a right dig about 35.

### The large set still loses most rights

Continued from the old save of turn 228: 430 rights end at turn 260. 15 renew in that week and 3 one week later; 412 lapse. In B1, 416 were lapsed at turn 280. The 27 others end later.

This is not the fault repaired here. In the last week the fee alone decides, so the 412 held less than their fee. The cash of the 18 that renewed fell by 1.6 to 2.1 million in that week; half of all mines had under 1.28 million at turn 259. They do not earn it in five years at 5 units a week. The run starts 32 weeks before the end, so it does not show what the repair saves in the first 20 weeks of the last year. **Whether the fee, the floor or the crown's target should change is a balance question for the user.** Nothing changed.

## The reviewer's notes

1. `lines_cache.rs`: the key now holds `aid_kind`. There was no test that changes one input at a time, so I added one for the definitions, `every_definition_the_build_reads_is_in_the_key` (nine changes). It failed on the aid kind before the repair.
2. `tests/credibility_state.rs`: four tests now assert that the values they read are over 0.

## Checks

The full default suite after the merge of `origin/rust-port` (`d962d92e`): 3,448 passed, none failed, 96 skipped (the long gates), 724 s.

fmt and clippy (`-D warnings`, workspace, all targets and features) clean. Wasm leftovers met: none.

## Not done

- Nothing for an auction without a buyer, for a bankrupt facility with a poor group, or for the mining fee.
- One seed. The large set was not run from the start with part 2; the 40 weeks from the old save show it.
- The run programs were never committed.

---

# Part 1b: the rework after the review

| Commit | What |
|---|---|
| `ecc09502`, `a3c34339` | Points 1 to 6 with their tests and the two GDD pages |
| `cb52aae5` | The three points on part 2 |
| `83bb6eba`, `5c0c3b4c` | Two save tests read the evidence by its rows |

## 1. The storage debt at a bankruptcy

`take_over` closes the storage account only when the facility has no lot on a shelf. It is one helper in `bankruptcy.rs`, `close_idle_fee_account`, for all three branches. `close_market_fee_account` itself is as it was. A commission carry (under one coin) stays with the account too.

## 2. The taxpayer in the week of a handover

- `stats::set_facility_title` is now the one place that sets owner and group together. Four callers use it: a seizure at a bankruptcy, a seizure for the player's loan, the close of an auction, the direct purchase. It notes in the journal who held the facility before, and where the three posting lists stood.
- The tax books ask `Taxpayers::at(account, posting)`: a facility that changed hands later in the week answers to its holder of that moment. An NPC group is a taxpayer, the bank and the player are not. All rows go through it: cash, accruals, freight, goods, cost of goods, foreign commissions.
- The note is per turn and **not saved**: commands, sales, handover and tax books run in one step, so no save falls between them. The save format does not change.
- I did not use `journal.ownership`. It is saved, holds the group only, and the quarter's statistics read it.

## 3. The cost of the lots

- A new group takes the shelf lots at their book cost, without the old group's lines, as it takes the crops. Both now use `InventoryBasis::handed_over`.
- A `tax_only` lot goes over at **0, a known cost**. It has no book cost to pass on, and an unknown one would make the whole `Balance.inputs` of the buyer unknown. Crops and inputs treat it the same way.
- `take_over` never changes the group, so nothing moves there. A seizure does not either: the lots change only at the close.
- **The old group as buyer keeps its lines.** The stock is its own cost, which it has not deducted yet; nothing was sold to it. The crops do the same.
- The call sits in `set_facility_group`, so the founding of the player's company moves the player's lots at book cost as well. The player pays no company tax, so nothing follows from it.

## 4. The player's winning bid

The tax year of the facility starts afresh and `negative_cash_weeks` is 0. The bid costs what it did. **For the user:** a cash below zero is not settled. DEC-109 says the sale settles any arrears; an NPC buyer pays them, the player does not, and starts with the debt. A rule for it would change the client's bid screen.

## 5. Tests

In `bank_system/handover_tests.rs`, new:

| Test | Failed before |
|---|---|
| A storage debt stays with the lots at a bankruptcy (player, NPC with a loan, NPC without), with a save and load | yes |
| Without a lot it is written off (the same three) | no, as today |
| A storage debt stays with the lots at the close, with a save and load | no, as today |
| The buyer is not taxed on what the facility earned with the bank (real turn) | yes |
| A seized facility's week stays in the books of its old group (real turn) | yes |
| A new group takes the lots at book cost, a `tax_only` lot at 0 | yes |
| The old group keeps its lines when it buys back | no, as today |
| The player starts afresh with a won facility | yes |
| An `OrderTable` row collects its reserved lot after the sale and a load, through `OrderSystem` | no, as today |
| A bill and a flight hold a bankruptcy (the same three) | no, as today |

The two real-turn tests compare revenue, cost of goods and wages in the tax books with the postings before and after the handover. "Failed before" was seen with the four repairs taken out again. `a_request_in_flight_holds_the_handover` now lands the flight and asserts the sale.

## 6. Documents

`SYS_PRODUCTION.md` and `SYS_BANKING.md` name reserved and agency lots and say what happens to the storage debt, the cost and the tax week.

## The three points on part 2

1. The first week of a year: your reading holds, I found no mine that loses its right by it. One line at `fee_savings` says it. `a_mine_renews_across_a_year_that_changes_its_fee` crosses the year with a fee 10 % lower and 10 % higher, one coin short of what the renewal asked. Lower: it pays a dividend only from what is over the new fee and buffer, and renews the week after. Higher: no dividend, and it renews at the end with the fee alone.
2. `FeeSaving` and `Upkeep::fee_savings` are `pub(crate)`.
3. `a_mine_refused_only_for_its_buffer_…` adds an income to what the mine kept, instead of setting its cash. New: 53 weeks left, the old rule; 52, the floor; dividends go on after the renewal; and in `upkeep_tests.rs`, the floor never lowers the seasonal reserve. The three mine tests fail without the floor.

## Runs

Two small runs, 265 weeks, `testing` on, seed 1: coin gap 0 in every week, every self-check passed, every year-end save loads to the same bytes.

| Year | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| Flat: closed / open | 2 / 22 | 9 / 29 | 3 / 26 | 2 / 25 | 0 / 25 |
| Living: closed / open | 5 / 1 | 0 / 4 | 0 / 11 | 9 / 25 | 6 / 30 |

Three years of the large set, game build, one worker: coin gap 0, the saves load to the same bytes. "Part 1" is the table above. The base moved in between (merges of rust-port), so not every difference is from this rework.

| | Year 1 | Year 2 | Year 3 |
|---|---|---|---|
| Closed in the year | 25 | 76 | 104 |
| – part 1 | 25 | 76 | 85 |
| Open / due at the year end | 427 / 413 | 1,080 / 1,068 | 1,641 / 1,634 |
| Refused: no family, or no cash | 6,209 | 38,973 | 71,054 |
| Refused: asking price | 18 | 190 | 225 |
| Refused: pending title | 0 | 0 | 0 |
| Bankruptcies | 181 | 257 | 276 |
| Shelf lots | 445,504 | 684,168 | 904,494 |
| – of facilities held by a bank | 24,656 | 91,917 | 192,681 |
| `agents.banks`, seconds | 0.37 | 1.09 | 1.53 |
| – part 1 | 0.38 | 0.60 | 0.74 |

**`agents.banks` is slower**, by about 0.8 s in year 3 of a year of 101 s. I put it down to point 3: each close walks all shelf lots to find the facility's, about 7 ms a close. I did not measure the walk alone. An index by owner would spare it; it belongs to `lots.rs`, which this order does not touch.

## Checks

The full default suite on `83bb6eba`, which holds rust-port up to `da4fd7ec`: 3,468 passed, none failed, 96 skipped (the long gates), 1,043 s. After it only `5c0c3b4c`, which shortens one test for clippy; that test ran again and passed.

fmt and clippy (`-D warnings`, workspace, all targets and features) clean. Wasm leftovers met: none.

## Not done

- Nothing for an auction without a buyer, for a bankrupt facility with a poor group, for the mining fee, or for the player's arrears at a winning bid. All four wait for a rule.
- One seed.

---

# Part 3: who buys an auction nobody wins

Model: Opus. Order of 12-27 with its corrections: B.1 went to the Seasons session, and A.6 to A.9 were added.

| Commit | What |
|---|---|
| `169a42f8` | A.1 to A.6: buyers, falling reserve, the player's arrears; the test of B.2 |
| `2653ecf2`, `e4882b08` | GDD: rule, config keys, DEC-039, changelog |
| `7bfff135` | A.7: a bankrupt NPC facility whose group cannot fill its cash |
| `a46c346a` | A.8: the shelf lots of a lost facility, with DEC-052 |
| `34328faa` | A.9: the group is counted after the share consolidation |
| `a202a77b` | Replay (a test tool): a turn's changes of title; see "Found on the way" |

**In short**

1. The large set closes 405 / 843 / 922 auctions a year. Before it was 25 / 76 / 104. Open at the end of year 3: 255, before 1,641.
2. The list starts to grow again in year 3 (59, 128, 255 open): 39 rows stand at the floor, and nearly every refusal is "no cash". No family has the coins any more; see "What I read from it".
3. A.7 meets 120 / 194 / 283 bankruptcies a year in the large set. No facility waits below zero without end any more (before A.7: 36 / 90 / 116 at the year ends).
4. `agents.banks` takes 16.0 s of 143.3 s in year 3; in part 1b it took 1.5 of 101.2. See "Time".
5. The client was joined into `rust-port` meanwhile. One line of it must follow the falling reserve; see "What the client needs".

## What was built

- **Reserve.** `AuctionTable::reserve_at(row, config, turn)`. The close, `Bid::validate` and `pending_auctions` use it. The stored `reserve_price` stays the first reserve; nothing new is saved. A first reserve under 1 stays what it is.
- **Buyers.** `bank_system/auction_buyers.rs` reads the three tiers once for a pass and again after each sale. Under `testing` every use is compared with a fresh reading.
- **The richest that cannot pay ends its tier**, since the others of the tier have less.
- **The player's arrears (A.6).** Bid and arrears are checked together before a coin moves. The arrears go in as a transfer from the player to the facility, after the change of title and before the tax year starts. DEC-109's "its sale settles any arrears" now holds for the player; SYS-BANKING says so.
- **A.7.** `take_over` has one way to the auction, `auction_off`, for a player's facility, a borrower's and one nobody refills. The proceeds follow K9: `write_off_facility` pays the residual to all holders by share, the old group's own part to the group, and cancels the shares. So outside holders get their part and the group does not get everything. Without a group the part stays with the bank.
- **A.8.** `return_shelf` in `bankruptcy.rs`, called at the player's bankruptcy and in `hand_over` before the title changes, so the lots keep the player's cost. The cargo table has no limit but `i32`; nothing was refused or dropped.
- **A.9.** `Desk::refill_as_paid_issue` regroups, then looks at the group's coins, then pays the whole sum or nothing, and says which. `take_over` asks it first and auctions the facility when it says no. The assert is gone. There is one regrouping for each bankruptcy, and none for a facility with a loan, as before. A group that was too poor from the start now also carries out a consolidation that is due before the facility goes, since the rule says the regrouping comes first.

Three things to know on A.8:

- A facility seized for the player's loan keeps producing while the bank holds it. What it made then and did not sell goes back to the player too, because the rule names all free lots of the facility.
- The debt is written off only when the facility has no lot on **any** shelf, as `has_title` asks. With a far lot left, the debt at home stays as well.
- Two older tests asked for the rule before A.8 and now ask for the new one, for the player's case only: `a_storage_debt_stays_with_the_lots_at_a_bankruptcy`, and `owned_lots::a_facility_with_unsold_output_goes_bankrupt` (it had "and keeps its lots" in its name).

## Found on the way: replay lost the changes of title

The full suite failed once, in `credibility_custody::a_turn_that_adds_a_group_beside_a_claim_replays`. The weekly company tax charges each posting to who held the facility then, and reads that from the changes of title in the turn's journal. The replay of a recorded turn did not carry them, so it charged another holder. The game was right; the test tool was not. It showed now because facilities change hands more often. The step record now carries them (`stats/save/replay.rs`), with a test of its own. Step files written before cannot be read any more; none is in the repository.

## B.3: what assumes that a group sits where its facility stands

Nothing breaks. A nation lies within one continent, so the currency is always the same, and state enterprises and companies already own facilities away from their seat. What follows from it:

1. **Dividends go to the seat.** What a family passes on goes to the households of its own node, not to those of the facility (`upkeep.rs`).
2. **Nobody invests in a facility bought from afar.** Investment looks only at families seated at the node and at their own facilities there (`investment.rs`). The new owner does not extend it or change its use, and the local family cannot. **This is the one consequence I would put to the user.**
3. **Company tax differs from the lead's detail (f).** The yearly tax goes by the nation of the *facility* (`income_tax.rs`). Only a group in the quarterly regime pays at its seat (`tax/scope.rs`). I changed nothing.
4. Company bonds and credit rooms use the nation of the seat.
5. `bank_npc.set_off_claim` compares the nation where the group keeps its deposit with the lender's, so there is no set-off for a family from another nation.
6. Hiring and `fund_group_cash_from` compare currencies only.

A state enterprise's facility goes to the auction under A.7 like any other. I did not count how many did.

## Tests

`bank_system/auction_rule_tests.rs`, `handover_tests.rs`, `lost_shelf_tests.rs`, `tax_books/taxpayers.rs`, `tests/share_capital.rs`. "Failed before" was seen with the piece taken out again.

| Test | Failed before |
|---|---|
| Reserve by turn: before the cut, each step, floor, never below 1, first reserve 1 and 0, cut 0 and 1000, floor 0 and 1000 | yes |
| A family buys once the reserve has fallen to its cash | yes |
| A bid must reach the lowered reserve, and wins with it | yes |
| A player's loan counts on the lowered reserve (`pending_auctions`) | yes |
| A save between two cuts gives the same reserve | yes |
| Node before nation before continent | yes |
| The richest of a tier; a tie goes to the lowest id | yes |
| A tier that cannot pay passes to the next | yes |
| No able family: the world stays byte-equal (also with a rich guild, a family abroad and the player's group) | no, it guards |
| A family from the nation or the continent pays reserve and start cash, coins equal | yes |
| The player's arrears: cash 900, 0, -40; from coins, then deposits | yes |
| The bid without the arrears does not win; then a family buys | yes |
| A.7: poor group and no group: seized, coins equal, save and load, proceeds to the old group or the bank | yes |
| A.8: free lots at home go back at their cost, reserved and far lots stay, taken out inside the period and not after, save and load | yes |
| A.8: a lot under an agent stays | yes |
| A.8: seized for the player's loan and sold to another | yes |
| A.8: an NPC facility keeps its lots; the player wins its facility back | no, they guard |
| A.9: the consolidation takes the refill: nothing is paid in, no panic, coins equal | yes (the assert) |
| A.9: one coin more or less after the consolidation: restarted or auctioned; one consolidation | yes (the assert) |
| Replay: each change of title after the cursor; one past the postings is refused | yes |
| B.2: a facility sold twice in one turn, each posting to its holder then, in all three lists | no, as today |
| Config: five values out of range | new keys |

`credibility_debasement::no_debasement_below_the_floor_and_supply_passes_the_path_only_by_extra_pieces` passes on this branch with the joined mining fee (`415a4159`, merged from `d7d4520a`; one conflict in the changelog, both sides kept).

The free map has one nation on each continent, so the rule tests split one of them in the test.

## Runs

The runs are of the code with A.9. They give the same world hashes at every year end as the runs before A.8 and A.9: the runs have no facility of the player, and no consolidation fell due at a bankruptcy.

Two small runs, 265 weeks, `testing` on, seed 1: coin gap 0 in every week, every self-check passed, every year-end save loads to the same bytes.

| Year | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| Flat: closed (node / nation / continent) | 2 / 18 / 0 | 2 / 11 / 0 | 2 / 8 / 0 | 0 / 12 / 0 | 0 / 9 / 0 |
| – open at the year end | 6 | 0 | 6 | 2 | 1 |
| – refused: no cash / asking price | 383 / 0 | 168 / 0 | 149 / 4 | 86 / 7 | 8 / 10 |
| – bankruptcies, of them by A.7 | 14, 3 | 4, 0 | 4, 3 | 0, 0 | 1, 1 |
| Living: closed (node / nation / continent) | 5 / 1 / 0 | 2 / 2 / 0 | 0 / 13 / 0 | 5 / 15 / 0 | 4 / 8 / 0 |
| – open at the year end | 0 | 3 | 0 | 0 | 0 |
| – refused: no cash / asking price | 0 / 13 | 0 / 2 | 0 / 10 | 0 / 20 | 0 / 12 |
| – bankruptcies, of them by A.7 | 0, 0 | 2, 1 | 3, 2 | 3, 1 | 0, 0 |

No row stood at the floor in either run. Neither map can show the third tier: each continent has one nation.

Three years of the large set, game build, one worker: coin gap 0, the saves load to the same bytes. "Without A.7" is a run of the same code before A.7; "part 1b" is the table above.

| | Year 1 | Year 2 | Year 3 |
|---|---|---|---|
| Closed in the year | 405 | 843 | 922 |
| – by the player | 0 | 0 | 0 |
| – by the family of the node | 75 | 75 | 35 |
| – by a family of the nation | 313 | 603 | 469 |
| – by a family of the continent | 17 | 165 | 418 |
| – without A.7 | 327 | 658 | 728 |
| – part 1b | 25 | 76 | 104 |
| Open / due at the year end | 59 / 40 | 128 / 104 | 255 / 237 |
| – without A.7, open | 64 | 64 | 116 |
| – part 1b, open | 427 | 1,080 | 1,641 |
| Rows at the floor at the year end | 0 | 0 | 39 |
| – without A.7 | 0 | 0 | 6 |
| Refused: no family | 0 | 0 | 0 |
| Refused: no cash | 46 | 627 | 9,826 |
| Refused: asking price | 321 | 500 | 79 |
| Refused: pending title, reserve abroad | 0 | 0 | 0 |
| Bankruptcies | 263 | 507 | 616 |
| – with a bank loan | 82 | 152 | 161 |
| – by A.7 | 120 | 194 | 283 |
| – part 1b, all | 181 | 257 | 276 |
| At the bankruptcy limit and not handled, year end | 0 | 0 | 0 |
| – without A.7 | 36 | 90 | 116 |
| Shelf lots | 445,654 | 693,155 | 920,536 |
| – of facilities held by a bank | 3,105 | 7,063 | 16,952 |
| – part 1b, held by a bank | 24,656 | 91,917 | 192,681 |
| `agents.banks`, seconds, of the year's | 3.18 of 85.6 | 10.38 of 110.4 | 16.02 of 143.3 |
| – part 1b | 0.37 of 80.9 | 1.09 of 95.0 | 1.53 of 101.2 |
| Cash of all 1,500 families, millions | 397.9 | 240.5 | 158.4 |
| – without A.7 | 404.3 | 281.8 | 187.7 |
| – part 1b | 529.0 | 490.2 | 344.4 |
| Facilities whose family sits elsewhere / such families | 320 / 116 | 991 / 343 | 1,625 / 648 |

**What I read from it.** The three tiers work while families have coins. After year 3 the richest family of a continent has 0.27 to 0.44 million, and the middle one of the due facilities asks 0.42 to 0.68 million there (reserve and start cash). So from there on only a cheap facility finds a buyer, whatever the tier. The purchases themselves take part of the coins: the families hold 186 million less than in part 1b. But they also fell there, from 529 to 344 million in two years, with hardly a purchase. The purchases are spread over many families, not on a few. Whether the list goes on growing needs a longer run and is for the balancing. More bankruptcies than in part 1b are partly A.7, which counts facilities that stood below zero uncounted before.

**Time.** `agents.banks` takes about 17 ms for each close in year 3. Part 1b put 7 ms of a close down to the walk over all shelf lots, and a close now also reads titles and buyers again. I did not measure the parts. The index of the Seasons session removes the walks. The rest of the turn is slower as well, by 28 s in year 3. I did not look for the cause; the two runs were made at different times on a shared machine, so part of it can be the machine.

## Documents

SYS-BANKING (rule, placeholders, close), SYS-PRODUCTION, SYS-INVENTORY, SYS-INTEREST-GROUPS, 02_Data_Formats (three keys, [Draft] 4 / 100 / 300), DEC-039 and DEC-052 amended with the date, CHANGELOG.

## What the client needs

I changed nothing under `Tools/v44`.

- **`native/src/region.rs:136`** gives the least bid from `auctions.reserve_price[i]`, which is only the first reserve. It must read `auctions.reserve_at(i, &config, turn)`. Until then the form shows too high a least bid once the reserve has fallen; the engine itself accepts the lower one.
- **The arrears.** A bid wins only when the player can pay the bid and `max(0, -cash)` of the facility at the close, from coins and free deposits of its continent. The form shows neither. The arrears can still change until the close, so it is a figure "as of today".
- **`Desk::refill_as_paid_issue`** returns a bool now; the client does not call it.
- For A.8 nothing: `holdings.rs` already lists what a lost warehouse holds.

## Checks

- Full default suite once over everything of this order, on `bf40e8c6`: 3,492 passed, 96 skipped by their own marks, 982 s. A run before it had the one failure told in "Found on the way".
- After that only `415a4159` came, the mining fee from `rust-port`. On it 359 tests passed: auctions, bankruptcy, shares, owned lots, replay, custody, metals and mining rights, and the test above. The full suite did not run again.
- The client was not built here; the container lacks its system libraries.

fmt and clippy (`-D warnings`, workspace, all targets and features) clean. Wasm leftovers met: none.

## Not done

- B.1, the index by owner: with the Seasons session. I had written it but not committed it, and took it out again.
- The bank ending an auction, the mining fee: no rule, not in this order.
- One seed, three years.

---

# Part 3b: with the joined shelf lots

Model: Opus. Part 3 (`678e7e05`) and part 2 of the Seasons session (`c8394f9c`, `origin/claude/eager-planck-4wbhpn`) in one local scratch merge. The merge is not pushed, and no code of either package changed.

## In short

- **The two join without a conflict.** The default suite passes and the coins stay whole.
- **A close no longer takes long.** `agents.banks` takes 0.31 s of year 3 instead of 16.02 s.
- **One fault, before the merge into `rust-port`:** the Seasons tip should fail clippy. See "The fault".

## 1. Conflicts

None. Git joined the three files both sides change by itself: `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md` and `engine/fes-sim/tests/owned_lots.rs`. The second package to join has nothing to resolve by hand, as long as neither changes again.

I also read the shared ground for a conflict git cannot see, and found none. `return_shelf` takes only free lots off the shelf, and lots are joined at the end of the week, after every close. The change of title and `has_title` go through the index by owner.

## 2. The default suite

3,527 passed, 96 skipped by their own marks, 832 s, on the merge without any other change. fmt clean.

### The fault

`cargo clippy --workspace --all-targets --all-features -- -D warnings` stops at `engine/fes-sim/src/pipeline.rs:289`: `finish_turn` has 81 lines of code, the limit is 80 (`too_many_lines`). The mining fee (`d7d4520a`) and the joined lots (`finish:join_lots`) each added a line. The file is the same at `c8394f9c`, so part 3 has no share in it. I ran clippy on the merge only, not on `c8394f9c` itself. I fixed nothing.

## 3. Three years of the large set

Game build, seed 1, one worker, timers on. Coin gap 0 in every week, and the saves of all three year ends load to the same bytes.

| | Year 1 | Year 2 | Year 3 |
|---|---|---|---|
| Closed in the year (part 3) | 415 (405) | 895 (843) | 922 (922) |
| – by the family of the node | 68 (75) | 94 (75) | 21 (35) |
| – by a family of the nation | 324 (313) | 649 (603) | 503 (469) |
| – by a family of the continent | 23 (17) | 152 (165) | 398 (418) |
| Open at the year end | 54 (59) | 86 (128) | 139 (255) |
| Due at the year end | 40 (40) | 71 (104) | 123 (237) |
| Rows at the floor at the year end | 0 (0) | 0 (0) | 4 (39) |
| Refused: no cash | 12 (46) | 384 (627) | 5,617 (9,826) |
| Refused: asking price | 311 (321) | 644 (500) | 132 (79) |
| Refused: no family, pending title, reserve abroad | 0 | 0 | 0 |
| Bankruptcies | 244 (263) | 406 (507) | 554 (616) |
| – with a bank loan | 125 (82) | 189 (152) | 203 (161) |
| – by A.7 | 69 (120) | 97 (194) | 175 (283) |
| Shelf lots | 246,970 (445,654) | 279,007 (693,155) | 324,878 (920,536) |
| – of facilities held by a bank | 1,587 (3,105) | 1,870 (7,063) | 3,514 (16,952) |
| Cash of all 1,500 families, millions | 410.8 (397.9) | 253.3 (240.5) | 175.1 (158.4) |
| Facilities whose family sits elsewhere / such families | 328 / 117 (320 / 116) | 1,040 / 308 (991 / 343) | 1,670 / 610 (1,625 / 648) |
| `agents.banks`, seconds | 0.22 (3.18) | 0.28 (10.38) | 0.31 (16.02) |
| The year, seconds | 59.9 (85.6) | 64.4 (110.4) | 73.2 (143.3) |

The economy differs from part 3 for two reasons I did not separate: joined lots round differently, and the runs of part 3 were made before the mining fee came in from `rust-port`. It is one seed.

The seconds were not taken side by side: part 3 ran earlier on this shared machine. The drop of `agents.banks` is far too large to come from that. The drop of a whole year can partly.

## 4. Where the time of a close goes

The timers are in the scratch merge only. Seconds of the year:

| | Year 1 | Year 2 | Year 3 |
|---|---|---|---|
| All auctions (`bank/auctions`) | 0.017 | 0.038 | 0.046 |
| – titles read again | 0.000 | 0.000 | 0.000 |
| – buyers read again | 0.007 | 0.015 | 0.017 |
| – refused rows | 0.000 | 0.001 | 0.002 |
| – the closes | 0.009 | 0.022 | 0.026 |
| – – proceeds | 0.006 | 0.014 | 0.016 |
| – – – of it the write-off of the shares | 0.004 | 0.011 | 0.012 |
| – – change of title | 0.002 | 0.005 | 0.008 |
| – – – of it the shelf lots | 0.002 | 0.005 | 0.007 |
| Joining the lots at the end of the week (`finish:join_lots`) | 0.418 | 0.388 | 0.450 |

A close with everything read again takes 0.05 ms in year 3; part 3 had about 17 ms. Nearly all of the 17 ms was the walk over all shelf lots, as part 1b supposed. The largest single part left is reading the buyers again, 0.02 ms a close. There is nothing here worth optimising.

The rest of `agents.banks` is lending (0.18 s) and serving loans (0.08 s).

# Part 3c: after the review

Model: Opus. The repair of the three findings on part 3. Commits after `678e7e05`: `f06bdf75` (F1, F2), `0ca29108` (F3), `4f4e812d` (the rest of F1). No rule, value, document or save version changed.

## In short

- **F1 is repaired,** and the same fault existed for families: **a family's cash can fall between its check and the payment.** The old code stopped the game there too. See F1.
- **F2 and F3 are repaired** as ordered.
- The client needs nothing new.

## F1: the arrears leave the buyer's hands first

`agents/bank_system.rs`, `close`. Bid and arrears are now taken together, before `distribute_auction_proceeds`:

1. The arrears are read (`buyers_contribution`), and `gather` brings bid plus arrears from the player's deposits into their purse. It has no assert.
2. The bid is paid. Then `reserve_order_cash` takes the arrears out of the buyer's hands. They wait there, outside every balance the write-off can draw on.
3. After the change of title, `hand_over` pays the arrears from what was held and gives back what is not needed. The posting is still made after the change of title, so it falls into the same books and the same tax week as before.

The two asserts left in `close` (`paid == price`, `held || contribution == 0`) read a balance checked just before, and no coin moves in between.

**Why a family needs the same hold.** The order asked for one line on why a family's cash cannot fall. It can. A bank's fund that is short of the facility must buy the share back at the write-off. For the coins it sells its other holdings (`share_capital/companies.rs`, `pay_for_short` → `private_banks/fund.rs:492` → `private_banks/invest.rs:49`). If it holds shares of another facility of the buying family, the family buys them back from its own cash (`asset_prices.rs:438`). The old code then failed with `left 0, right 28321`. This holds for every family, the old group buying back included, so all of them go through the same hold.

**A purse below zero.** `player_means` counted it as nothing, but a payment nets it. The deposits then gave too little. Both now read the purse as it is.

## F2: the reserve

`agents/banks.rs`, `reserve_at`: the steps end when one does not lower the reserve, and `closes_turn` is subtracted saturating.

## F3: titles in a step record

`stats/save/replay.rs`: `valid_title` adds with `checked_add`. A step record is refused when a change of title is not of the record's turn, or when a posting index falls from one change to the next. Equal indexes are allowed: two facilities can change hands with no posting between them.

## What the reviewer could not read

- **`GroupTable` holds no removed group.** Rows are never removed (`agents/groups.rs:107`). A group changes its kind only as a company (`agents/intermediation/hiring/succession.rs:234, 717, 954`), and `AuctionBuyers::build` takes only private enterprises that are not the player's (`agents/bank_system/auction_buyers.rs:33`).
- **No private enterprise gets a negative `node` in the game.** Each one is founded at a real node: `agents/groups.rs:367, 382`, `agents/money_ledger.rs:204`, `agents/state_projects.rs:615`, `agents/subsidies.rs:376`, `agents/intermediation/hiring/lifecycle.rs:960`. Loading a save does not check the column, as far as I found, so a forged save could hold one. That is older than part 3, and I left it.
- **An NPC family is never a short seller.** A short is opened in two places only: for the player (`commands/securities.rs:658`) and for a bank's fund (`agents/private_banks/fund_shorts.rs:219`). Everything else lowers, rescales or removes a row.

## Tests

| Test | Failed before with |
|---|---|
| `the_arrears_leave_the_players_hands_before_the_write_off_closes_their_short` (nothing carried, 25 coins carried) | `left 10, right 0: the means were read before` |
| – the same, with a purse of −5 | `held \|\| contribution == 0` (checked by putting the old reading back) |
| `a_familys_payment_leaves_its_hands_before_a_fund_offers_it_its_own_share` | `left 0, right 28321` |
| `the_reserve_can_be_read_at_any_turn` | `attempt to subtract with overflow` |
| `the_reserve_falls_by_steps_to_its_floor` (a cut of 0) | passed, after 3.9 s of empty steps |
| `a_change_of_title_is_never_past_the_end_of_the_index_range` | `attempt to add with overflow` |
| `replay_refuses_changes_of_title_of_another_turn_or_out_of_order` | not refused, for the turn and for the order apart |

In the first test the deposit is the player's only means: it covers the margin, the bid and the arrears to the coin. Coins are equal before and after, and the player ends with 0.

## Checks

On `4f4e812d`:

```
fmt      exit 0
clippy   exit 0   (workspace, all targets, all features, -D warnings)
tests of bank_system
     Summary [   5.506s] 46 tests run: 46 passed, 1486 skipped
default suite (workspace, all features)
     Summary [ 814.838s] 3512 tests run: 3512 passed (3 slow), 96 skipped
```

## Not done

- No long run: the rule and its values are the same.
- No check of the group table's `node` column at load (see above).

# Part 4: a far owner invests

Model: Opus. Order C4 on the user's word of 12-27 ("투자하게 함"). Branch `claude/far-owner-investment`, cut from the tip of part 3 (`4a712b26`).

| Commit | What |
|---|---|
| `cecad5b7` | The rule and its tests |
| `c6dbce63` | The documents |

## In short

- **Built as ordered.** Nothing in the code stood against any of the five points.
- **Far families mostly change the use of what they bought.** In three years of the large set they made 168 changes of use and 28 extensions.
- **For the user: about three of four NPC facilities still get no investment.** See "Who still gets none".

## What was built

All in `engine/fes-sim/src/agents/investment.rs`:

- `invest_at` lets the town's own investor take its turn, as before. Then it goes through `far_owners(node)`: the private enterprises seated elsewhere that hold a working NPC facility there, by ascending group id, each once.
- `take_turn` holds the yearly limit for one owner in one town. A family with two facilities in the town has one limit for both.
- `invest_for(group, node)` is the old `invest` without the choice of the group. So a far family uses the same code for its cash less the start cash, its bond room at the nation of its seat, the weighing, the payback limit, seed and fee, and the payment to the households of the facility's town.
- `best_project` leaves out new facilities for a far family, and `seed_costs` does not ask for their seed.

No new config key, no change of the save.

**Without a far owner nothing changes.** `far_owners` is then empty, and the turn of the town's investor is the old code. As a check I ran the small world (`data/free`, seed 1) for 105 weeks on `4a712b26` and on this branch. The hashes are equal after weeks 52, 104 and 105. That world had one far-owned facility after week 52 and five after week 104, but no far project paid, so it also shows that a turn without a project leaves no trace.

## Tests

`investment/far_owner_tests.rs`, ten tests. All families but the test's own are without coins.

| Test | Failed before with |
|---|---|
| `a_far_family_extends_its_facility_up_to_the_yearly_limit` (limits 1 and 2; the works go to the households of the facility's town) | level `left 1, right 2` |
| `a_far_family_changes_the_use_of_its_facility` | `left (11, 1), right (16, 0)`: type and right to change |
| `a_far_family_short_of_one_coin_changes_nothing` (the save is byte-equal; with that coin it extends) | level `left 1, right 2` in the second half |
| `far_owners_follow_the_towns_investor_in_the_order_of_their_groups` | `left [352], right [352, 31]` |
| `a_far_family_borrows_at_the_nation_of_its_seat` | `left (false, 1), right (true, 2)`: bonds issued and level |
| `a_save_between_two_years_changes_nothing` | `grown > 1` |
| `the_year_opens_the_same_for_any_worker_count` (one and four) | "the far family invested" |
| `a_far_family_has_one_yearly_limit_for_all_it_owns_in_a_town` | `left 2, right 1`, with the owners not reduced to one entry each |
| `a_far_family_founds_nothing_away_from_its_seat` | passes on the old code, as nobody acted there; fails when a far family may found |
| `a_town_whose_facilities_are_held_at_home_has_no_far_owner` | names the new function, so it cannot run on the old code |

I also broke the new code on purpose: far owners in descending order, far owners before the town's investor, bonds at the nation of the facility, and the start cash not kept back. Each time exactly the test meant for it failed.

## Three years of the large set

Game build, seed 1, one worker, nothing beside it. Coin gap 0 in every week, and the saves of all three year ends load to the same bytes. In brackets part 3.

| | Year 1 | Year 2 | Year 3 |
|---|---|---|---|
| Closed in the year | 416 (405) | 797 (843) | 835 (922) |
| – by the player | 0 | 0 | 0 |
| – by the family of the node | 75 (75) | 83 (75) | 42 (35) |
| – by a family of the nation | 326 (313) | 590 (603) | 483 (469) |
| – by a family of the continent | 15 (17) | 124 (165) | 310 (418) |
| Open at the year end | 53 (59) | 72 (128) | 115 (255) |
| Due at the year end | 45 (40) | 56 (104) | 100 (237) |
| Rows at the floor at the year end | 0 (0) | 0 (0) | 1 (39) |
| Refused: no cash | 47 (46) | 336 (627) | 4,125 (9,826) |
| Refused: asking price | 339 (321) | 507 (500) | 115 (79) |
| Refused: no family, pending title, reserve abroad | 0 | 0 | 0 |
| Bankruptcies | 255 (263) | 469 (507) | 529 (616) |
| – with a bank loan | 78 (82) | 125 (152) | 102 (161) |
| – by A.7 | 119 (120) | 180 (194) | 264 (283) |
| Shelf lots | 445,368 (445,654) | 689,033 (693,155) | 914,715 (920,536) |
| – of facilities held by a bank | 2,278 (3,105) | 4,069 (7,063) | 9,386 (16,952) |
| Cash of all 1,500 families, millions | 429.4 (397.9) | 281.7 (240.5) | 192.5 (158.4) |
| Facilities whose family sits elsewhere / such families | 338 / 118 (320 / 116) | 983 / 287 (991 / 343) | 1,569 / 561 (1,625 / 648) |
| `agents.banks`, seconds | 1.86 (3.18) | 6.26 (10.38) | 9.39 (16.02) |
| `agents.investment`, seconds | 0.05 | 0.08 | 0.10 |
| The year, seconds | 77.4 (85.6) | 90.7 (110.4) | 111.0 (143.3) |

**The brackets do not show the effect of this rule alone.** The runs of part 3 were made before the mining fee came in from `rust-port`. The order asked for one run, so there is none of `4a712b26` beside it. It is also one seed.

### Projects

Each year of the run holds one opening of a calendar year, in which all of these fall.

| | Year 1 | Year 2 | Year 3 |
|---|---|---|---|
| **Far families: change of use** | 26 | 110 | 32 |
| **Far families: extension** | 2 | 26 | 0 |
| – their cost, millions, without seed and fee | 7.2 | 46.9 | 6.9 |
| Families of the town: founding | 26 | 43 | 0 |
| – change of use | 0 | 6 | 0 |
| – extension | 0 | 2 | 0 |
| Companies and state enterprises: founding | 326 | 110 | 70 |
| – extension | 28 | 9 | 9 |

In year 3 the families are short of coins, so they do little, near or far.

## Who still gets none

The owner of each working NPC facility at the year end, beside the investor its town would have at that moment:

| | Year 1 | Year 2 | Year 3 |
|---|---|---|---|
| The town's investor | 2,009 | 1,734 | 1,419 |
| A far family | 338 | 983 | 1,569 |
| **Neither** | **9,853 (81%)** | **9,617 (78%)** | **9,390 (76%)** |
| – the town's family, a company of the capital is richer | 6,764 | 3,270 | 2,502 |
| – the town's family, a state enterprise of the capital is richer | 606 | 3,990 | 4,742 |
| – a company that is not the investor | 1,700 | 2,098 | 1,996 |
| – a state enterprise that is not the investor | 783 | 259 | 150 |

- **A family rarely invests at home.** Of 1,575 towns it is the richest in 65, 193 and 148. In the others a company or the state enterprise of the capital comes first, and that one weighs only its own facilities or founds a new one.
- **So a far family is now better off than a near one:** it always gets its turn, the town's own family only when it is the richest. This follows from the order (points 2 and 3), and I changed nothing. It is the question I would put to the user.
- The count is of a moment. The investor is chosen again for each project, so the second one of a year can be another group.

## Documents

- `Docs/GDD/03_Decisions.md`: DEC-080 amended with the user's word; the limit in DEC-125 follows.
- `Docs/GDD/systems/SYS_STATE_ECONOMY.md` ("Investment"), `Docs/GDD/02_Data_Formats.md` (the meaning of `investment.projects_per_node`), `Docs/GDD/CHANGELOG.md`.

The client needs nothing: no command, event, view or save field changed.

## Checks

On `c6dbce63`:

```
fmt      exit 0
clippy   exit 0   (workspace, all targets, all features, -D warnings)
tests of investment and bank_system
     Summary [  10.928s] 94 tests run: 94 passed, 3307 skipped
default suite (workspace, all features)
     Summary [1008.062s] 3522 tests run: 3522 passed (6 slow), 96 skipped
```

## Not done

- No comparison run of part 3 with the mining fee, and no run beyond three years.
- Clippy after a merge with the Seasons tip still fails at `pipeline.rs:289` (Part 3b, "The fault"). Nothing here touches that file.

# Part 5: every family invests in what it owns

Model: Opus. Order C5 on the user's word of 12-27 ("투자하게 함"; to my question the user answered "마을 가문도 투자"). Branch `claude/home-owner-investment`, cut from `rust-port` at `09874743` (its code is that of `577588e3`).

| Commit | What |
|---|---|
| `6ed02d75` | The rule and its tests |
| `4c7e7f1f` | The documents |
| `50387f5e` | More tests: one order for both kinds of family, and both seats for saves, workers and coins |

## In short

- **Built as ordered.** Nothing in the documents or the code stood against any of the five points.
- **It changes little in the first three years.** The families of the towns now take about 1,350 turns a year, and in three openings they carried out 8 changes of use and no extension. The turns are real; the rules for a project leave them almost nothing to do. See "Why so little".
- **Still without a turn: 26%, 20% and 20% of the NPC facilities**, all of companies and state enterprises.

## What was built

All in `engine/fes-sim/src/agents/investment.rs`:

- `families_at(node)` replaces `far_owners`: every private NPC enterprise that holds a working NPC facility there, seated anywhere, by ascending group id, each once.
- `invest_at` notes who carried out the projects of the town's investor. Each family then gets the yearly limit less its own projects among those.
- `Scope` says what a turn may do: `Town` weighs everything and founds, `Own` only extends and changes use. It replaces the question whether the group is a far family. So a family of the town founds only when `richest_at` chose it.

One reading of mine: a family whose try as the town's investor failed still gets its own turn. The failed try took no project, so nothing counts toward the limit. It can matter when the best project was a new facility whose bonds fell short, and an extension is cheaper.

No new config key, no change of the save, no command, event or view changed: the client needs nothing.

## Tests

`investment/far_owner_tests.rs`, 15 tests. "Failed before" is the run on the code of `rust-port`.

| Test | Failed before with |
|---|---|
| `a_family_of_the_town_extends_its_facility_beside_a_richer_company` | `left [], right [31]` |
| `a_family_of_the_town_changes_the_use_of_its_facility_beside_a_richer_company` | type `left 11, right 16` |
| `what_a_family_did_as_the_towns_investor_counts_toward_its_limit` | level `left 2, right 3` |
| `families_of_the_town_and_from_elsewhere_share_one_order` | `left [352, 31], right [352, 351, 31]` |
| `a_family_short_of_one_coin_changes_nothing` (home and far; byte-equal save, and with that coin it extends) | level `left 1, right 2` |
| `a_save_between_two_years_changes_nothing` (home and far) | `grown > 1` |
| `the_year_opens_the_same_for_any_worker_count` (home and far; one and four) | "the family invested" |
| `a_family_of_the_town_founds_nothing_beside_a_richer_company` | passes on the old code, as the family had no turn; fails when its own turn may found |
| `a_turn_of_their_own_is_for_families_with_a_working_facility` | names the new function, so it cannot run on the old code |

The other six are those of part 4. I also broke the new code on purpose: own turns that may found, projects as the investor not counted, and descending order. Each failed the test meant for it, and one more that covers the same point.

## Three years of the large set

Game build, seed 1, one worker. `rust-port` without the change (`09874743`) ran at the same time on the same machine, so the seconds carry some noise; read them as a pair. Coin gap 0 in every week of both, and all six saves load to the same bytes.

The split by who acted comes from a second run of the same three years with counting lines in a copy outside the repository. Its hashes at weeks 52, 104 and 156 equal those of the measured run.

| Opening of calendar year | 2 | 3 | 4 |
|---|---|---|---|
| Town's investors: founding | 352 | 146 | 58 |
| – extension | 27 | 10 | 13 |
| – change of use | 0 | 3 | 0 |
| **Home families, own turn: change of use** | **0** | **6** | **2** |
| – extension | 0 | 0 | 0 |
| Far families: change of use | 20 | 108 | 35 |
| – extension | 0 | 20 | 0 |
| `agents.investment`, seconds (without the change) | 0.067 (0.059) | 0.102 (0.086) | 0.198 (0.179) |

| Year end of the run | 1 | 2 | 3 |
|---|---|---|---|
| Cash of the 1,500 families, millions (without the change) | 411.9 (409.9) | 258.0 (257.7) | 178.4 (183.1) |
| The year, seconds (without the change) | 72.9 (74.6) | 85.2 (73.1) | 101.8 (96.6) |

One seed. The two runs part ways after the first own turns, so small differences between them are not the effect of the rule.

### Who still gets no turn

Working NPC facilities at the opening, by owner. "The town's investor" counts whoever was the investor for either project of the year.

| Opening of calendar year | 2 | 3 | 4 |
|---|---|---|---|
| All | 12,234 | 12,348 | 12,249 |
| The town's investor | 1,524 | 2,285 | 1,175 |
| A home family | 7,439 | 6,843 | 7,263 |
| A far family | 100 | 751 | 1,379 |
| **None: a company** | **2,668 (22%)** | **1,981 (16%)** | **2,282 (19%)** |
| **None: a state enterprise** | **503 (4%)** | **488 (4%)** | **150 (1%)** |

Part 4 had 76 to 81% without a turn, counted at the year ends.

### Why so little

What stops an extension of the home families' facilities, asked at the opening after the town's investor and before the own turns:

| Opening of calendar year | 2 | 3 | 4 |
|---|---|---|---|
| Primary, which is never extended (DEC-080), or at the highest level | 3,852 | 3,512 | 4,004 |
| The market does not ask for more (`wanted`: plan, price or stock) | 3,587 | 3,329 | 3,257 |
| Adds no profit | 0 | 0 | 1 |
| Would pay back | 0 | 2 | 1 |
| May change its use (DEC-125: taken over after a bankruptcy) | 20 | 78 | 93 |

- **It is not the money.** Of the home families' turns that ended without a project, 97 to 99% would have found none with unlimited coins either (1,378 of 1,390; 1,322 of 1,350; 1,311 of 1,345).
- About half of what they hold is primary and the other half tertiary, and only about 1% may change its use. Far families hold what they won at auctions, so nearly all of theirs may.
- To see more home investment, those conditions would have to change (`investment.min_plan_permille`, the stock limit, who may change a use, extension of primaries). They are approved rules, so I changed nothing.

## Documents

`Docs/GDD/03_Decisions.md` (DEC-080, the amendment of 2026-12-27; the limit in DEC-125), `Docs/GDD/systems/SYS_STATE_ECONOMY.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`.

## Checks

On `50387f5e`; after it only this report changed:

```
fmt      exit 0
clippy   exit 0   (workspace, all targets, all features, -D warnings)
default suite (workspace, all features)
     Summary [1127.312s] 3547 tests run: 3547 passed (2 slow), 96 skipped
```

## Not checked

- No second seed, nothing beyond three years, no golden check.
- `rust-port` has moved on since the cut (the client's bid form); I did not merge it, and did not test against it.
- The timing runs shared the machine with each other.
- `claude/upbeat-brown-1057qd` holds the first two commits on the old base `6c78585d`, from before this order came. This branch replaces it; nothing there needs a review.
- The remark of review 111 stands here too, in both halves: `families_at` does not check a group index that is too high, and `invest_for` reads the nation of the seat without checking a negative one. A forged save would still fail there. It stays with the save-hardening pass.
