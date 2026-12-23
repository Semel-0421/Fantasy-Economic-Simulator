# The foreclosure test after the bond desk rounding

Branch `claude/bond-desk-rounding-fix`, from `claude/plan4a-impl` at `fe77cc7a`. Only a test scene changes; no engine code.

## Cause: the scene, not the rounding

`foreign_foreclosure_requires_funded_exchange_for_each_sale`, `Venture funding 1`: the compared number is how many venture shares the player still holds. `left: 3` means that nothing was sold; 2 is right by the rules (exchange for one share, so one is sold). The code did not fund a sale too many, it sold one too few in this scene.

The scene cleared all offers and put one offer of 1,000,000 on `nation_nodes[nation][0]`. That is the nation's own node (node 3, level Nation), which has no household account: its payments are booked on its core town, node 13. Before, the split took that offer and `transfer` charged node 13. Since point 2 of review 1 (`6c4033d`), only nodes with their own account sell, so the scene had no buyer.

A played world cannot reach this state: such a node never holds coins, so `offers_of` gives it an offer of 0 (measured in `rounding-report.md`, "Review 1 fixes", point 2).

`rounding-report.md` says that no other test needed a change. That was wrong: this one did, and the two test selections run there do not contain `bank_system::statistics_tests`.

## What changed

`agents/bank_statistics_tests.rs`, `seed_foreign_collateral`: the offer is put on the account that node pays from, `household_account_node(first)`. The town offers 1,000,000 and holds as much, so only the exchange limits the sale. No assertion changed.

It still proves what its name says: with the exchange limit taken out of `sell_venture_shares` (all 3 shares sold, tried and reverted), it fails at `Venture funding 0`, `left: 0, right: 3`.

## Test lines

- Before: `assertion left == right failed: Venture funding 1`, `left: 3`, `right: 2`; `Summary [ 0.247s] 1 test run: 0 passed, 1 failed, 2317 skipped`.
- After: `Summary [ 0.276s] 1 test run: 1 passed, 2317 skipped`.

## The same dependence elsewhere

- By reading: no other test outside `bond_desk.rs` sets household offers on a node without an account. The other uses of a nation's first node are not about offers: `systems_credit.rs` goes to the account node already, `private_banks_postal.rs` uses it as the address of a money order, `state_spending.rs` sets its population.
- By running, default profile, whole workspace, tests with bank, credit, bond, stock market, securities, short, share, asset, foreclosure, seizure, venture, fund, land, invest or loan in the name: `Summary [ 243.520s] 616 tests run: 616 passed (4 slow), 1841 skipped`.

`fmt` and `clippy` clean. The full suite was not run.
