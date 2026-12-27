# Orders W8 to W8f: statutory interest on late debts

**W8f (the repairs after the second review of W8d) is at the very end.** Where it differs from the parts before, W8f holds.

**W8e (the lead's answers to the two open questions of W8d) comes before it.** The two debts that W8d lists under "Not repaired" are repaired there.

**W8d (the repairs after the first review) comes before that.** Where it differs from the parts before, W8d holds.

**W8c (the unpaid commission is collected; the line in `assets.rs`) is at the end.** Where it differs from the W8b part, W8c holds: `commission_since` is gone, and the commission is now a debt in the debt table.

**W8b (small debts, open carriages, commissions) is at the end.** Where it differs from the W8 part, W8b holds: wages now bear interest, and the two debts under "Not covered" are covered.

Built and measured on `348e7280` (rust-port after "Join W2"), without U and T. The two commits were then put on `claude/eager-planck-4wbhpn` after `c11154c2`; they applied without a conflict and need nothing from U or T. Design: `2026-12-26-overdue-interest-design.md`, sections 1 to 5. Model: Opus, no subagents.

## Read this first

- **Wages bear no interest in practice.** A wage debt is one debt per row and week, at most 200 coins. One week of 10 % on less than 520 coins rounds down to 0, and nothing carries the rest. In both five-year runs the interest on wages is 0. The same rounding leaves out 3 to 18 % of the late upkeep. This follows the order (each debt, the bonds' formula, no new saved field), so I did not change it. See question 1.
- **Share 0 is today's game.** With all shares at 0, all 260 week hashes are equal to a build of `348e7280`, on the flat and on the living start.

## What changed

1. **Base rate:** `base_rate` (`finance_system.rs`) gives `loan_interest_per_year`. `loan_rate` uses it too.
2. **Shares:** `config/statutory.rs`, twelve keys `statutory.<kind>_permille`, 1000 each; below 0 is refused. A key at its default stays out of the data hash. Documented in `02_Data_Formats.md`.
3. **Growth:** `grow_late_debts` (`intermediation/interest.rs`) runs once a week as the first step of the week's opening, before any collector. It covers the debt table, the tolls kept with a carriage, the custody claims (damages, penalties, storage costs) and the partners' capital debts. A debt of an earlier week grows by `BondRate::weekly` at its statutory rate, on all that is open.
4. **Nothing new is saved.** No version changed.

Payment, write-off and order of payment are untouched: they read the grown amount.

## Where I had to choose

| Place | Choice |
|---|---|
| When in the week | At the opening, not at the end of the week: the quarter's opening, the wages and the rows' own debts all collect before the end |
| First week | A debt that arose in week t grows for the first time at the opening of t+1, so a debt paid in its own week bears nothing |
| Own and employer's upkeep, own and employer's route fees | One share each for both |
| Former owner's claim after a spin-off | No key; free as agreed (design, section 3) |
| Capital debt that another debtor took over | Counts from the week it was taken over, as its age does. What had run up before goes along |
| Late company tax that is shared with the headquarters' noble | The interest joins the period that is paid last and is shared at that period's split. Without this the save check refuses the ledger |
| Agency penalty and storage costs | Their agreements record at most the agreed sum; interest paid stays out of `penalty_balance` and `reimbursement_paid`. Without this a save could be refused |
| Damages | What is paid counts as damages first, so a client is made good once the damages themselves are paid |
| Debts that name a member | The interest counts as that row's cost, as the debt does |
| Tax books | No new entry when interest runs up. Paid interest goes the way of its debt: on wages, damages and claims it counts when paid; on tolls, upkeep, fees and taxes it lowers no taxable profit, because those were deducted when they arose |
| Claim without an exchange rate | Still waits (W5), and grows while it waits |

## Not covered

These are owed but are not in the debt table, and nothing saved says since when:

- damages and delay penalties of a carriage that is still open (worked out anew at each attempt to settle);
- the unpaid commission of an agency (`commission_balance`).

## Tests

- Twelve new tests. Nine failed first because the interest was missing: a toll at the week's opening (10,019, coins unchanged), each kind at its own share, interest on interest, payment, write-off, capital debts, custody claims, the shared company tax, the agency's records.
- Two passed before and after, as they should: a debt of this week, and share 0 with the free claim. The test of the config keys was written together with the keys.
- No existing test was changed.

## Five years, small set, seed 1

The coin gap is 0 on every continent in every week of all runs. "Before" is the same build with all shares at 0. The living start includes its weeks before week 1. "Debt weeks" counts each late debt once a week.

| Kind | Flat: debt weeks before / after | Flat: interest added | Living: debt weeks before / after | Living: interest added |
|---|---|---|---|---|
| Insurance claims | 518 / 956 | 631,065 | 860 / 765 | 394,577 |
| Supply advances | 441 / 488 | 235,888 | 803 / 851 | 351,890 |
| Upkeep, employer | 44,668 / 39,570 | 95,941 | 37,142 / 32,195 | 76,175 |
| Upkeep, own | 4,014 / 4,262 | 8,020 | 3,152 / 3,635 | 6,077 |
| Company tax | 353 / 344 | 48,804 | 259 / 195 | 43,574 |
| Tolls | 511 / 437 | 19,843 | 830 / 998 | 74,672 |
| Route fees, own | 677 / 797 | 3,434 | 1,509 / 1,611 | 16,085 |
| Route fees, employer | 494 / 412 | 502 | 1 / 1 | 3 |
| Wages | 13,039 / 11,059 | 0 | 44,853 / 41,847 | 0 |
| Partners' capital | 13 / 0 | 0 | 0 / 0 | 0 |
| **All** | | **1,043,497** | | **963,053** |

Damages to shippers and consignors, tax refunds and severance tax were never late in these runs: only the tests cover them.

| Events | Flat before / after | Living before / after |
|---|---|---|
| Merchants bankrupt | 219 / 224 | 134 / 165 |
| Loans written off | 79 / 80 | 59 / 70 |
| NPC loans defaulted | 91 / 84 | 75 / 70 |
| Supply contracts broken | 4 / 11 | 18 / 19 |
| Company bonds defaulted | 26 / 29 | 21 / 23 |

The games differ from the first weeks on (flat from week 4), so with one seed these numbers do not show what the interest itself caused. How much of the interest was paid and how much written off was not measured.

## Open questions for the lead (both answered by W8b)

1. **Wages:** leave them without interest in practice, or work out the interest on the sum a debtor owes of one kind to one creditor and add it to the oldest debt? The second needs no saved field either. I would do it: otherwise the share for wages has no effect at today's wage.
2. Shall the two debts under "Not covered" bear interest? Both would need a saved week.

## Checks

- fmt, and clippy with `-D warnings`: clean.
- 1,149 tests of `fes-data`, `agents::` and the neighbouring names, and 215 integration tests (exits, coins, saves, settlement, banks, finance, tax books, consignment): all passed.
- Again on `claude/eager-planck-4wbhpn`, with U and T underneath: 1,170 tests of `fes-data`, `agents::` and the neighbouring integration tests passed; fmt and clippy clean. The five-year runs were not repeated there.
- Not run: the full default suite, golden records, benches.

---

# Order W8b

Commits after `f79fd3ad` on `claude/eager-planck-4wbhpn`: `f507364a` (point 1) and `12d458f1` (point 2). Each was cherry-picked alone on top of `e06a2d57`, on `348e7280` and on `origin/rust-port` (`a7185c1d`): no conflict. All three together also go onto `origin/rust-port`.

## Read this first

- **Nothing in the game ever collects an unpaid commission.** `commission_balance` is written at the sale and read by nobody but the save check; when the agency is cleared at a quarter's end, it is gone. The interest now runs on it as ordered, but it is never paid. A rule that collects the commission is a new rule, so I did not write one (question 1).
- **One line is left for the join.** A company's debts count the open delay penalty of its carriages; the interest on that penalty is not in it yet. On rust-port that line was rewritten by the speed repairs, so a change here would have broken the cherry-pick. In `partnership/assets.rs`, `all_claims`, replace `let due = terms.penalty - ...penalties_paid;` with:

  ```rust
  let progress = table.carriage_progress.get(id)?;
  let interest = progress.late_liability.map_or(0, |late| late.penalty_interest);
  let due = terms.penalty - progress.penalties_paid + interest;
  ```

  The open damages themselves are not counted there either, before and after this order.
- **Share 0 is still today's game:** all 260 week hashes and all event counts are equal to `c11154c2` (this branch before W8), flat and living. For this comparison the new part of the save section was left out of the hash.

## Point 1: which kinds are summed

The rule: a kind is summed when nothing else depends on which of its debts carries the interest. One sum per debtor, creditor and kind, and also per currency and per member the debt names, because a debt of a member is that member's cost. One rounding; the oldest debt takes the interest (of equal age: the first in the table).

| Kind | Summed? | Why |
|---|---|---|
| Wages, upkeep (own, employer's), route fees (own, employer's), supply advances, insurance claims, severance tax, tax refunds, tolls in the debt table, damages a merchant took over as its own debts | yes | |
| Tolls kept with a carriage | per dispatch | Their payment is booked on the dispatch |
| Company tax | no | The ledger shares it out by period |
| Custody claims (damages, penalties, storage costs) | no | Their contracts record what was paid |
| Capital debts | no | Each has its own week of takeover |
| Open carriages, commissions | no | One record per contract |

Own and employer's upkeep are two kinds of debt with one share, so they are summed apart. A wage paid is also linked to the dispatches of the week it was earned; the interest follows the oldest wage there (statistics only).

What still rounds to 0: a sum below about 515 coins at 10 %. In the runs that is 1.6 % (flat) and 0.9 % (living) of the late wages by value.

## Point 2: the two debts

**Open carriage.** New: `CarriageProgress::late_liability` (first week unpaid, interest on the damages, interest on the penalty). It is set when a settlement could not be paid in full and removed when all is paid. The interest runs at the share of damages, on what is open plus earlier interest. The delay penalty itself is worked out as before. Payment covers the damages first, then their interest, so interest never counts as damages made good. When the carrier fails, the claim takes the open rest and the interest, and the record is removed.

**Commission.** New: `AgencyTerms::commission_since`. The interest is added to `commission_balance`. Its key is `statutory.commission_permille`, default 1000: none of the twelve kinds is the same thing.

**Save.** `agents.contracts` goes from version 15 to 16. The new fields stand at the end of the section, so everything before them is unchanged. Version 15 loads; 14 and older are refused as before. In an older save an unpaid commission is late from the week of loading. An unpaid carriage gets its week from its first settlement after loading, which runs in that same week.

## What I decided myself

- The claim made from a late carriage keeps the week of closing as its date, not the first unpaid week. An older date would change the order of payment also at share 0.
- Damages whose value at the deadline is not known yet bear nothing: there is no sum.
- Amounts that cannot be paid because an exchange rate is missing do grow, as in W8.
- `missing_units` moved from `custody/freight.rs` to `CarriageTerms`, so that the interest and the claim count the same units.

## Tests

- Point 1: four new tests. Three failed first (thirty debts of 150 owe 8 more after a week; payment; write-off). The one on debts that must not be summed passed before and after.
- Point 2: seven new tests, all failed first: the open carriage with a save and load in the middle, part payment, the claim, an older save; the commission, its own share, its save and an older save.
- Changed tests: the version number in `contracts_tests.rs` and `old_save.rs`.

## Five years, small set, seed 1

"Before" is `c11154c2`, "W8" is `e06a2d57`, both with U and T underneath; so the flat numbers differ from the table above. Each run took under a minute. The coin gap is 0 in all runs.

| Interest added | Flat: W8 / W8b | Living: W8 / W8b |
|---|---|---|
| Wages | 0 / 5,987 | 0 / 18,255 |
| Upkeep, employer | 114,061 / 151,481 | 76,175 / 119,004 |
| Upkeep, own | 8,224 / 8,782 | 6,077 / 5,625 |
| Route fees (own and employer) | 3,741 / 4,855 | 16,088 / 10,620 |
| Tolls | 20,360 / 17,518 | 74,672 / 31,912 |
| Company tax | 47,493 / 44,739 | 43,574 / 8,658 |
| Supply advances | 234,696 / 96,476 | 351,890 / 405,349 |
| Insurance claims | 81,413 / 72,453 | 394,577 / 395,026 |
| Partners' capital | 0 / 0 | 0 / 237 |
| **All** | **509,988 / 402,291** | **963,053 / 994,686** |

Open carriages and commissions were never late in these runs: only the tests cover them.

| Events | Flat: before / W8 / W8b | Living: before / W8 / W8b |
|---|---|---|
| Merchants bankrupt | 212 / 207 / 218 | 134 / 165 / 137 |
| Loans written off | 80 / 73 / 79 | 59 / 70 / 62 |
| NPC loans defaulted | 91 / 90 / 92 | 75 / 70 / 58 |
| Supply contracts broken | 4 / 5 / 2 | 18 / 19 / 18 |
| Company bonds defaulted | 27 / 27 / 27 | 21 / 23 / 24 |

The games part in the first weeks, so with one seed these differences do not show an effect of the interest.

## Open question for the lead (answered by W8c)

1. Shall an unpaid commission be collected at all, for example at the next sale or as a debt of the consignor when the agency closes?

## Checks

- fmt, and clippy with `-D warnings`: clean.
- 1,195 tests of `fes-data`, `agents::` and the neighbouring integration tests passed. After that, two small changes (a simpler sum in point 1, the date of the claim); 468 tests of the modules touched passed again.
- On `origin/rust-port` with W8 and point 2: 76 tests of the two orders passed.
- Not run: the full default suite, golden records, benches.

---

# Order W8c

| Commit | What |
|---|---|
| `f8eabbcb` | Merge of `origin/rust-port` (`a7185c1d`) |
| `cd2565fa` | Point 1: the unpaid commission is a late debt that is collected |
| `9489aa9c` | Point 2: a company's debts count the interest on its open delay penalties |

## Read this first

- **No agency sale happened in the five-year runs, flat or living.** Not one commission was charged, paid or unpaid. So the runs show that nothing else moved, and only the tests cover the commission. I did not look into why the agencies sell nothing there.
- **Share 0 is today's game:** all 260 week hashes and all event counts equal those of `origin/rust-port`, flat and living. As before, the new part of the save section was left out of the hash.

## The merge

One conflict, in `asset_prices.rs`: rust-port's side was taken, as the lead decided. The file is now the same as on rust-port. Everything else merged by itself.

## Point 1: the unpaid commission

**What carries it.** The debt table can carry it. The unpaid rest of a commission is a debt of the new kind `DebtKind::Commission` (saved as 14): from the consignor to the agent, in the contract's currency, dated in the week of the sale. It follows the unpaid insurance claims:

- The weekly collection pays it from the week after the sale, oldest first, before the tax books of the week are read. The consignor then deducts it and the agent earns it in the week it is paid, as with a commission paid at once.
- A merchant on its own account pays it with its other own debts.
- It bears interest through the general code, at `statutory.commission_permille`, summed per consignor and agent.
- It does not depend on the agency, so it stays when the agency ends and is cleared.
- When the consignor goes bankrupt or closes for good, what is still unpaid is written off or passed on like its other debts.

**What was taken out.** `commission_since`, its place in the save, its check and the commission's own interest loop.

**What was kept.** `AgencyTerms::commission_balance`, because one thing still reads it: the loading of a version 15 save, which turns the balance into a debt of the week of loading. In a running game it is always 0.

**Save.** `agents.contracts` stays at version 16, since version 16 was never on rust-port. A save written by this branch between W8b and W8c does not load any more.

## Point 2: the line in `assets.rs`

Done as proposed in the W8b part. The test failed first (60 owed instead of 67).

## What I decided myself

- **Who pays the exchange fee.** At the sale the agent bears it, out of the commission. When a late commission is paid, the consignor pays it on top, as with the other late debts to private creditors.
- **Rank.** In a bankruptcy the commission stands with the running costs (tolls, upkeep, route fees), not with the clients' claims.
- **Closings wait for it.** A facility that owes a commission cannot close, and an agent's company that is owed one cannot be wound up, until it is paid. This is the existing rule for every open debt.

## Tests

- Four new tests for the commission, all failed first: paid later with its interest, in two parts and with a save and load between; kept when the agency ends, with a save and load; paid to an agent abroad without a coin made or lost; the balance of an older save. They replace the three commission tests of W8b.
- Two existing tests extended, both failed first: a company kept as an estate pays its commissions, and a company that closes has them written off.
- The tables of all debt kinds (interest, payers) hold the new kind.
- One new test for point 2.

## Five years, small set, seed 1

"Before" is `origin/rust-port`. Each run took under a minute. The coin gap is 0 in all runs.

| | Flat: before / now | Living: before / now |
|---|---|---|
| Merchants bankrupt | 219 / 209 | 134 / 137 |
| Loans written off | 79 / 71 | 59 / 62 |
| NPC loans defaulted | 91 / 85 | 75 / 58 |
| Supply contracts broken | 4 / 2 | 18 / 18 |
| Company bonds defaulted | 26 / 29 | 21 / 24 |

With one seed these differences do not show an effect of the interest.

## Checks

- fmt, and clippy with `-D warnings`: clean.
- 871 tests passed: intermediation, merchants, contracts, facilities, and the neighbouring tests on coins, exits, saves, replay and rollback.
- Not run: the full default suite, golden records, benches.
- No open question.

---

# Order W8d

| Commit | What |
|---|---|
| `603c0479` | Merge of `origin/rust-port` (`e6a77f61`), no conflict |
| `93a27bd1` | Point 1: save checks, and a bound for every debt |
| `773b56c5` | Point 2: tolls, insurance claims and commissions are paid at their rank |
| `f75a7c16` | Point 3: the smaller points |

## Read this first

- **The design puts the three debts inside the ranks** (6.4: clients at 3, "tolls and operating debts" at 6; 5.8: a retained company pays "by rank, from every coin it receives"). So I repaired and did not stop.
- **The five-year runs do not exercise point 2.** All 260 week hashes and all event counts are equal before and after, flat and living. Only one of the three debts, a toll of 7,438, came up at a closing, leaving or retained company, and nothing was paid on it (the upkeep and route fees at those estates got nothing either). The tests alone cover the repair.
- **Two more debts are left behind when a company closes** (see "Not repaired").

## Point 1: the save checks

**a. The commission balance.** `ContractTable::read` checks it before it becomes a debt. Version 16: anything but 0 is refused. Version 15: 0 or a possible debt; a negative balance is refused. The check that could never fire is gone.

**b. The late liability of a carriage.** Refused when its first week lies after the week of the save, or when cargo of the contract is still aboard. "Aboard" means a loaded title of the contract. Once the cargo of a carriage is closed no title comes back, so the game never writes such a save.

**c. Amounts near the largest number.** The saves bound share capital (a quarter of `i64::MAX`), but no debt. I added one bound, `interest::MOST_OWED` = `i64::MAX >> 16` = 140,737,488,355,327. Above it `Fx::mul_int` can no longer hold the result.

- A save is refused when one open debt is above it: debts, tolls of carriages, custody claims, capital debts, the damages and penalty of a late carriage with their interest, an old commission balance, and the freight and largest possible damages of a carriage.
- Interest stops at it, for every kind that grows. So the game does not write a save that it refuses.
- The sums over several debts saturate. `partnership/assets.rs` clamps its total in place of a panic, and the missing units of a carriage are counted in 64 bits.

## Point 2: a closing company

- **Order.** Wages; clients (custody claims, then insurance claims); tax; operating debts (upkeep, route fees, tolls, commissions), oldest first. Then the spin-off claim, the write-off and the sweep.
- **Where.** The final estate and the retained company use the same code, so both changed together. `paid_by_rank` has no exception any more: the weekly collection leaves every debt of a retained company to its ranks.
- **Tolls of a carriage** are paid too, and keep the link to their dispatch.
- **Tax books.** A toll was deducted when it accrued, so its payment is marked and not deducted again. A commission and a claim count when they are paid, as before.
- **Which debts pass to an heir or are written off** did not change.

**The call on members: the same rule, repaired.** 5.4 names client claims and operating arrears among the debts a partnership calls its members for. A late commission and a late insurance claim now do so, in the weekly collection and at the closing. Abroad the call asks only for what the exchange can pay now, with the fee.

## Point 3

- The GDD lists `13 Claim` and `14 Commission`, and the new reasons to refuse a save.
- `write_off_liquidation_debts` sums by creditor, currency and rank.
- The test of the agent abroad asserts the consignor's balance: 5,000 - 1,049 (1,000 and the fee, 5 % rounded down).
- **A consignor without books.** The smallest consistent thing was a few lines, so I did it: `tax_books::purse_currency` also knows the coins of households and of the player. A late commission or claim is collected from them and paid to them. `account_currency` itself is unchanged, because the tax books read its `None` as "keeps no books".

## What I decided myself

- **A leaving partner.** `settle_leaving` pays the company's debts with the same code before it works out the partner's part. So it now pays these three as well, from the company's own coins.
- **Custody claims before insurance claims** within the clients' rank. They lie in two tables; one order by age over both would have meant rewriting the custody payment.
- **The sole row of a company without partner accounts** also gives its coins for these debts at the closing, as it does for wages and upkeep.
- **The bound for debts** is lower than that for share capital, because a debt is multiplied by a rate each week.

## Not repaired, and why

The first two are repaired by W8e.

- **A carriage toll of a company that closes without an heir.** What it cannot pay is not written off: `write_off_liquidation_debts` does not read the carriages. The toll stays with the closed company and goes on bearing interest. The order says not to change which debts are written off.
- **An advance refund (`AdvanceRefund`) owed by a company.** No weekly collection, rank or write-off of a company takes this kind; only merchant rows pay it, and an heir takes it over. 6.4 puts it at rank 3. It was so before W8. Found by reading the code, not by a test.
- **Coins and goods in a hostile save** have no bound of their own. The order was about debts.

## Tests

- Each repair had a test that failed first, except the consignor's balance (nothing was wrong there) and the exact size of the bound, which I settled after the first failing run.
- New for point 1: eight tests on refused saves and on growth up to the bound, one old test extended.
- New for point 2: a closing company with 65, 45 and 25 coins; a retained company with 30; the call for each of the three kinds; the call abroad. One old test changed: a retained company now pays in `pay_retained`, not in the weekly collection.
- New for point 3: losses by rank; households and the player as debtors.

## Checks

- fmt, and clippy with `-D warnings`: clean.
- 924 tests of the touched and neighbouring modules (intermediation, merchants, contracts, facilities, old saves, coins, exits, replay, rollback, consignment): all passed. No full run.
- Five years, small set, seed 1, against `603c0479`: equal, as said above. The coin gap is 0.

## Open questions for the lead

Answered by order W8e: yes to both.

1. Should the unpaid carriage toll of a closed company be written off with its other debts?
2. Should a company pay an advance refund with the clients, and write off the rest when it closes?

# Order W8e

One commit after `0e55c862`: `00bb8d72`. Both points share their tests, so I did not split it.

## Read this first

- **A company can owe an advance refund, and does so in play.** In five years it happened 2 times on the flat start (350,112 coins) and 8 times on the living start. So point 2 is repaired.
- **The five-year results change because of it**, from the first week in which such a debt is collected. Before, such a debt stayed until an heir took it over.
- **No company closed without an heir while it owed one of these debts** in either run. Only the tests cover the write-offs.

## Point 1: the carriage toll of a closed company

- `write_off_liquidation_debts` also takes the open tolls of the debtor's carriages. They leave `toll_arrears`, so the carriage shows no open toll and can be cleared as finished.
- The loss is added to the treasury's other losses at the operating rank and counted in `MerchantExitStats::written_off`.
- Tolls of other debtors keep their link and their order.
- A toll that passes to an heir is as before: that path does not call this function, and its test passes unchanged.
- A closing that is rolled back restores the toll: the settlement undo already keeps every carriage with an open toll. I read this and did not add a test.

## Point 2: the advance refund

**How a company comes to owe it.** A trading company is the contract party as seller (`signing.rs`, `ranked.push((.., group))`) and holds the buyer's deposit in its own coins. When the contract ends undelivered, `refund_once` in `supply_week.rs` pays back what the company still has; the rest becomes an `AdvanceRefund` of `Account::Group(seller)`. Callers: `finish` (the term ends) and `close_supply_of` (the buyer goes bankrupt). `close_legacy_supply` does the same for old saves.

**What happens to it now.**

- The weekly collection takes it from a living company with its other late client debts and calls the members for it.
- The estate and the retained company pay it at the clients' rank, before tax, oldest first with the insurance claims.
- A closing without an heir writes off the rest at the clients' rank.
- What passes to an heir, and what a merchant row owes itself, did not change.

**The tax books** are not touched: giving back a deposit is neither a cost nor an income (`TransferKind::Withdraw`, as in the payment at the close).

## What I decided myself

- **Exchange fee.** The company pays the refund in the buyer's coins, with the fee on top, as merchant rows pay it and as a commission is paid. `pay_commission` became `pay_party` for both kinds.
- **The early exit** of `write_off_liquidation_debts` now asks `scans::debt_amounts`, which reads the tolls of carriages too. Its own assert replaces the one that stood there.

## Tests

Six failed first for the expected reason, then passed:

- a seller company with 40 of 100 coins at the end of a contract, through the real supply week: it owes 60, does not pay in the same week, pays in the next (new);
- the call on the members for this kind, at home and abroad;
- a retained company pays it between the insurance claim and the tax;
- a closing company with 74, 54 and 12 coins, one toll on a carriage and one in the table;
- the losses by rank, and an empty `toll_arrears`.

## Checks

- fmt, and clippy with `-D warnings`: clean.
- 941 tests of the touched and neighbouring modules (as for W8d, and supply contracts): all passed. No full run.
- Five years, small set, seed 1, against `0e55c862`. The coin gap is 0 in all four runs.

| | flat, before | flat, after | living, before | living, after |
|---|---|---|---|---|
| First week that differs | | 110 | | 125 |
| Refunds a company could not pay | 2 | 2 | 8 | 8 |
| Coins of them | 350,112 | 350,112 | 1,657,983 | 1,340,598 |
| `MerchantBankrupt` | 209 | 213 | 137 | 154 |
| `LoanWrittenOff` | 71 | 74 | 62 | 64 |
| `SupplyContractBroken` | 2 | 2 | 18 | 20 |

- **What the payments look like.** With members to call, most debts were paid in full the week after (for example 357,904 in one payment). A company without coins pays what it earns: one on the flat start still owed 157,714 of 170,475 after 165 weeks, because the interest takes most of what it pays.
- **More bankruptcies on the living start (137 to 154).** Members now pay these refunds from their own coins, which can be a cause. One seed cannot tell that from the runs drifting apart after week 125. I did not look further.

# Order W8f

| Commit | What |
|---|---|
| `e3dc67b2` | Points 1 to 4: the replacement after the charge, and the save checks (with the GDD line) |
| `dbe1f9d0` | The smaller points (the GDD wording is in the first commit) |

## Read this first

- **The reviewer's path is real**, and it exists in both forms: with damages that could not be paid, and with damages paid in full.
- **It could also stop the game.** When the contract has an allowance, the carriage panicked in the same week ("original freight balance matches settlement history"). The purchase opens the settled freight again, and more freight had been paid by then than the delivered units earn.
- All four points are repaired in the game or in the checks. No check was loosened.

## Point 1: no replacement after the charge

**Reproduced.** The carriage arrives in the last week for a replacement and 10 units are missing. The carrier has too few coins, so no replacement is found and the damages are charged. The freight then arrives and pays for the 10 units.

| Case | Before the repair |
|---|---|
| Damages unpaid, no allowance | Replacement bought and still aboard, with a late liability: the save the check refuses |
| Damages unpaid, allowance of 2 | Panic in the same week |
| Damages paid in full, contract open because the reserve paid only 44 of 50 of the freight | Replacement bought: the owner has the damages and gets the goods |

**Repair.** `CarriageProgress::charged`: a late liability exists, or damages or a penalty were paid. `replacement_request` returns nothing then. Detailed and aggregate carriages both ask it before they choose and before they buy, so no path leads around it. It reads saved state only, so it also holds after loading.

**What it does not cover, on purpose.** If the cargo closes and nothing is charged (damages and penalty are 0), a replacement is still possible in that last week. In practice this is a load lost to a raid, which the shipper replaces at its own cost. Nobody is paid twice there, and there is no late liability.

## Point 2: every state passes its own check

- I clamp where the amount is made; the check is unchanged. `CarriageProgress::late_with` gives the late liability with its interest cut so that principal and interest stay within `MOST_OWED`.
- `pay_carriage_liability` and `record_liability` both take it from there, so neither the stored interest nor the claim made from it passes the bound, and the plain `+` cannot overflow.
- `run_up` adds with saturation.
- Principals are not cut: a debt above the bound from play alone is decided.

## Points 3 and 4

- A save is refused when the penalty of any carriage is below 0 or above `MOST_OWED`. In play it is never above the freight.
- A version 15 save is refused when its debt list holds a commission.

## Smaller points

- `settle_rest` takes the tolls of carriages out only at the operating rank of a company.
- `pay_insurance_claim` calls the members for what can be paid now: `ExchangeBudget::source_limit_now`, on the same `available_now` as `cost_now`.
- The test of a late debt abroad has a reserve of 40 for a debt worth 200 there, and an allowance of 1,000. It fails when `cost_now` is turned back into `cost`, and when `source_limit_now` is turned back into `source_limit`; I tried both.
- The GDD names the whole amount of a custody claim, the penalty and the version 15 rule. The comment in `shelf_tests.rs` says 999 and 50.

## Tests

- These failed first: replacement after unpaid damages (with and without allowance), after paid damages, a liability whose principal grows at the bound, a claim made at the closing, the penalty, the older save with a commission, and the call abroad for a claim.
- `settle_rest` has no new test: what it pays did not change.

## Checks

- fmt, and clippy with `-D warnings`: clean.
- 920 tests of the touched and neighbouring modules: all passed. After that I only moved the clamp into `late_with` (a clippy limit on function length) and ran 492 of them again (carriages, freight, intermediation, contracts, old saves): all passed.
- No full run and no five-year run: the order did not ask for one. So I do not know how often point 1 happens in play.
