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
