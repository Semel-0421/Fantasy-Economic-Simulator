# Report: the vault as the design has it (R14, point 1)

Code `c569d6f7`. The guild rows, the repairs and the eleven are in `guild-rows-and-repairs-report.md`.

**Please look at these first**

1. **One addition of mine: a group with empty hands may set off.** `set_off` (a group with nothing to do goes to the next market) asked for the fee in hand. A group robbed on the way to a village would then never come to its coins. It now counts the waiting claim, and the bank pays the fee in the same week as a debt of the group. Hired rows are left out. It is one line in `job_trip.rs` (`coins_for_a_fee`); without it the group stands still until something else brings coins.
2. **Purchases in a village are paid from the coins in hand only.** A group that left its coins in the town buys there with what its load brought. I added no rule; it is the price of the vault.
3. **An order also needs a post office where the group stands,** not only a branch, because the player's order does. A branch in a place where nobody lives takes coins into the vault and sends no order.

**Built**

- `leave_before_trip`: vault = laden, a branch here, destination inside the nation. Order = empty, a branch here, post offices of the nation at both ends, and the road is feared. Else in hand. `TripCoins` has `inside` and `post` in place of `branch_there`.
- `top_up`: what the hands lack for a due comes from the claim. Used by the weekly loan payment, bills with recourse, own debts and capital debts. An order under way cannot be drawn.

**What a waiting claim meets**

| Case | What happens |
|---|---|
| The bank fails | The claim stays whole and is paid at the next branch, as the player's (test) |
| The bank changes hands | The claim is on the bank, not on its owner; nothing moves (read in the code, no test with a merchant) |
| The group moves its home | It is not ready to move while coins are away, as before (test of R14) |
| It never comes by a branch | Dues, bills, debts and taxes draw on the claim; it goes bankrupt only when claim and hands are empty, and then orders under way join the estate (tests) |
| Seen from afar (aggregate) | It stands still and the claim waits (read, no test) |

**Repair after the reading:** a group that is a party of a supply contract, as buyer or seller, keeps all its coins in hand until the contract's row is gone (`dues`; test `a_party_of_a_supply_contract_carries_its_coins`, red first for the buyer; `merchant_vaults` 22 of 22, fmt and clippy clean). A group that signs while coins already wait at the bank gets them at its next branch, not before.

**Tests**

New in `merchant_vaults`: `it_leaves_its_coins_before_a_laden_trip_to_a_village`, `what_it_left_comes_back_over_a_branch`, `an_order_goes_to_any_place_with_a_post_office` (paid there; in hand where nobody lives), `each_way_asks_for_its_own_places`, `with_empty_hands_it_goes_to_its_coins`, `coins_at_the_bank_keep_a_group_from_bankruptcy`. In `exits`: `a_row_with_coins_at_the_bank_is_not_bankrupt`, `what_the_bank_keeps_ends_with_the_debts`, `the_bank_pays_a_loan_and_a_bill_from_the_vault`.

| Older test changed | Reason |
|---|---|
| `a_failed_bank_pays_merchants_like_the_player` | The group is in a village first, then at a branch |
| `a_bankrupt_merchants_claim_joins_the_estate` → `…_coins_join_…` | The claim is spent on the debts before the failure; the order under way joins the estate |
| `abroad_without_a_branch_…` → `abroad_away_from_a_branch_…` | A branch at the destination is no condition any more |
| `an_empty_one_sends_an_order_…` | New fields of `TripCoins` |
| `private_banks_postal::money_order_holds_the_coins_in_full` | It took all coins in transit for the player's. Merchants of the sample now send orders too. It asks for the player's own order, and for the full reserve each week |

**Checks**

- Red first: 47 run, 10 failed (the nine new ones and the failed bank). The scenes of `it_leaves_…` and `with_empty_hands_…` were wrong at that time (goods with the wrong holder, a fee of 101 for 100) and were put right after the code, so their red run says little; `each_way_…` was red for the rule itself.
- Now `merchant_vaults`, `price_risk`, `private_banks_postal`, `merchants::exits`, `merchants::system`, `own_debts`, `bank_npc`, `secured`, `relocation`: 257 run, 257 passed. fmt and clippy clean.

**Not run:** the whole suite, neighbour suites, the full map, the client. Nothing was measured, so how many groups use the vault now is not known.

**Older tests that may turn red:** those that step the sample world and take all coins of a trade bank's vault or of the post for the player's own (`private_banks_wallet`, `private_banks_products`, `private_banks_views`, `private_banks_guarantee`), and those that follow single merchants with little cash over several weeks.

`credit/secured.rs` is at 995 lines: no more room there.
