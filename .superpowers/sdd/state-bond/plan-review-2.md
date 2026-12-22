VERDICT: REVISE

Two text corrections to the plan are needed, both short. Neither changes the design. With them in, a builder can start; I see no need for a third full review.

Code read at `a2f8606e` (seed founding joined), under `engine/fes-sim/src/`. The plan's lines are of `fecc7ff2`.

## Blockers

**N1. Task 0 stops the builder: list (b) misses a wallet payment.** `turn_opening::start_systems` calls `receipts::settle_open` before any system (`turn_opening.rs:131-135`). It settles the player's open purchases through `settle_market_money` (`agents/receipts/window.rs:97-136`). For a lot owned by a nation, the charges are posted with the seller, `BankReserve(n)`, as payer: `MarketCommission` and `StorageFee` (`economy/settlement/charges.rs:104-125`, `stats/journal.rs:965`). That is before `SimPhase::Environment` and not on the list, so Task 0 Step 3 says "stop and report".
It is harmless: the charges come out of the same sale's proceeds, never out of older coins. Both rates default to 0 (`fes-data/src/config/mod.rs:53-54`, `:119-124`) and I found no key that sets them in `data/free` or `data/fullscale`, so today it shows only in the code or in a test that sets a rate.
*Fix:* add to (b): "the market charges on the nation's own lots the player bought (`receipts/window.rs:97`), taken from the sale's proceeds".

**N2. Task 5: a finished project does not wait past the new year; it is dropped.** The plan says a farm or mine finished while its nation is held "opens in the first Finance phase after the hold ends". But `plan()` removes at each new year every project of the nation with `done_turn < turn` (`agents/state_projects.rs:190-193`). An existing test asserts this for farms, `a_waiting_farm_gives_up_at_the_new_year` (`state_projects_seed_tests.rs:200`), and it is not in the table of broken tests. A nation behind across a new year loses a project it has already paid for. No coin is lost, but the builder has two contradicting rules.
*Fix:* choose one. (i) The new-year rule stands: write "opens after the hold ends, or is dropped at the next new year like a farm without seed". (ii) `plan()` keeps finished projects while `held(nation)`; add a test across a new year. I recommend (ii), limited to held nations: the existing farm test then stays valid.
Also name `opening_seed` (`:516-532`): it is new, and it reads the raw reserve. The hold test in `finish` must come before it.

## Should fix while building

**F1. `allotment` lacks two inputs (Task 4).** `raise_as` is to "pay by it", but `raise_as` also serves resales. Its buyers depend on `resale` (`bond_desk.rs:480`), it leaves out the payee (`:481`), and the postal bank goes first only for a new issue (`:499`). The signature given has neither `resale` nor `payee`. Used as written for a resale, it could allot bonds to the seller. Add both, or state that it serves new issues only.

**F2. The seller's row has no way into `raise_as` (Task 5).** `move_holding` needs `from`, but `raise` and `resell` (`bond_desk.rs:432`, `:453`) carry only the payee, and the plan gives no new signature. State it. Direct callers missing from the repair table:
- `tests/private_banks_fund.rs:191`
- `tests/private_banks_invest.rs:201`
- inline `bond_desk.rs:639` and `:721`

The inline `:721` test resells for `Group(0)` with issuer 0 and sets up no seller row, so its set-up must gain one.

**F3. The allowed list of `a_behind_state_spends_nothing` is too narrow.** After a seizure by the national bank, `distribute_auction_proceeds` pays the residual from the wallet (`bank_system.rs:519-562`) through `pay_share_holder`. Its payees also include `Households` and `BankFund` (`share_capital/companies.rs:134-152`), as kind `Transfer`. The plan allows only Player, vault or custody, and Group. Add the shareholders of a seized facility; otherwise the test can fail on correct code.

**F4. Task 5 is too large for one review.** It holds the new column, the resale, save version 2, the load check, the service system, the hold, two spenders and about 20 tests. Split it as 7 was split:
- 5a: `overdue`, `move_holding`, save and load check.
- 5b: service, hold, spenders.

## Notes

**Review 1, blockers**

| Item | Resolved in | Checked against the code |
|---|---|---|
| B1 close before the archive | Task 3, Task 0(a) | Yes. The archive clears the journal at `stats/save/journal_archive.rs:326`. I found no production event subscriber, so `finish:dispatch` moves no coin. |
| B2 week, not quarter | Task 3 Step 3 | Yes. `week_start` is at `stats/journal/week.rs:98`; test `two_weeks_of_one_quarter_are_each_counted_once`. |
| B3 every spender held | Task 5 | Yes. The raw readers were `state_projects.rs:143` and `metal_purchases.rs:118-145`. The others I found go through `spendable` or `state_excess`: spending, defence, roads, subsidies, aid, policy loans, share purchases, bank refill, scripted coupon. |
| B4 `overdue` follows the face | Task 5 | Yes. The writers of a state row's face are `commands/bonds.rs:146`, `:248`, `private_banks/invest.rs:67`, `raise_as` (`bond_desk.rs:463`) and the service. I found no merge or succession path. The gap is F2. |
| B5 payments before the service | Task 0(b) | Mostly. See N1. |

**Review 1, should-fix items**

| Item | Resolved in |
|---|---|
| S1 | Task 5 test; the list needs F3 |
| S2 | Task 4, sum by row and exact split |
| S3 | Task 5, `overdue_principal_is_counted_once` |
| S4 | Task 7b rule 1 |
| S5 | Task 3 Step 3, `turn_records` |
| S6 | Task 8 |
| S7 | Task 5, `held` |
| S8 | Task 5, "Save" |
| S9 | Split into 7a and 7b |

- The worked numbers in Tasks 1 and 5 agree with the formulas (checked by hand).
- Treasure sold through a receipt does reach `nation_sale_paid` (`charges.rs:93`), so Task 7b's list of callers covers the player's purchases.
- The load check `arrears == Σ (interest + overdue)` will refuse a save from any test that pushes a state row with interest and saves before a service has run. Expect a few such set-ups.
- I found no new path that creates or destroys coins.

Not checked: nothing was compiled or run, so every "the test would fail" is from reading. The search for wallet payers was by grep and reading; Task 0(b) and (d) remain the safety net.
