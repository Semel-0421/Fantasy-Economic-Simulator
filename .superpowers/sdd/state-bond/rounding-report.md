# The towns' split by largest remainder

Branch `claude/bond-desk-rounding`, from `claude/plan4a-impl` at `b25438b5`.

## What changed

- `economy/coinage_split.rs`: new `split_by_remainder(amount, weights, caps)`. No existing helper split by largest remainder (`split_room`, `refill_shares` and `private_banks::term::split` give what is left to the largest weight). `split_room` already had the fill up to caps, so both now share it (`fill`) and differ only in who is first for a unit left over. `split_room` gives the same results as before.
- `bond_desk.rs`, `take_for_security_above`: the total is `min(want, what the towns can pay)`, cut to whole units, and that amount is split. Before, every part was rounded down first and the sum was cut. If towns are short of coins, the sum is what they can pay together, not `min(want, offered)`: both bounds of the order cannot hold there.
- `subscription`, `desk_room` and `sell_state_bonds` are as joined in `b25438b5`.

## Decided: `subscription` unchanged

The first version (`11891eb`) used largest remainder in `subscription` too. That split is not monotone: offers 1, 3, 3 give 1, 1, 1 for 3 coins and 0, 2, 2 for 4. The search of the bond room (A3) rests on "no part falls as the amount grows": with six buyers offering 90 to 155 and expected tax 2,000 the room was 3,932, but a sale of 3,929 had a service of 501 against a pledge of 500. Lead's decision: `subscription` keeps rounding down, which costs a sale at most a few coins and no unit.

Two tests in `fiscal_state` pin it. Both failed on the split of `11891eb` with the joined `desk_room`, and pass now:

- `no_part_of_the_desks_split_falls_as_the_amount_grows`: 200 rounds of random small offers and coins, fixed seed, every amount up to all that is offered.
- `a_sale_below_the_room_fits_the_pledge_too`: the case above, kept as a guard. It cannot fail while the split is monotone, but it does if the split changes.

The towns' split is not monotone either, and its comment says so. Checked for a search or a bound that assumes it: `sell_shares_of` and `sell_venture_shares_above` (`asset_prices.rs`), above them `sell_shares`, `sell_venture_shares` (`bank_seizure.rs`), `invest.rs` and the sale commands; `sell_to_households` (`private_banks/shares.rs`), `sell` (`fund_shorts.rs`), `take` (`asset_markets.rs`), `SellShort` (`commands/securities.rs`). Each reads only the total taken, and the total never falls as the amount grows. The two searches by halves over amounts in `fes-sim/src/agents` (`largest_face` for the bond room, `sail` in `ventures.rs`) do not use this split.

## Tests

Failed on the old formula of the towns' split:

- `coinage_split::`: `one_unit_goes_to_the_largest_remainder` (with 7 over 3, 3, 3), `equal_remainders_go_by_the_order_of_the_entries`, `a_part_short_of_coins_gives_its_units_to_the_others_up_to_their_offers`, `the_parts_sum_to_what_is_wanted_and_payable` (all small cases; the old formula stopped at a division by zero for empty offers, which its callers excluded).
- `bond_desk::tests::`: `one_share_is_sold_where_the_towns_offer_enough_together` (one share of 10 over 7, 7, 7), `a_town_short_of_coins_leaves_its_part_to_the_others`.

`a_split_of_wide_amounts_does_not_overflow` passed before and after. `one_more_coin_would_not_fit_with_the_desks_split` asserts again what it did before.

## `funds_sell_short_while_heated_and_cover_after`

The extra 1,000 coins are out of the set-up and the test passes. On this base it also passes without them on the old formula, so it does not show the fault here. The failure seen in the merchant facility demand join was not reproduced on this branch; run this test again after that join.

## Behaviour that changed elsewhere

- Sales to households (facility, venture and bank shares, short sales of funds and of the player, repayment of margin credit) now take the full amount that is offered and wanted; before they could be a few coins, or one share, short. So recorded world hashes can move. No fixture was recorded.
- Which town pays the odd coin changes: by the largest remainder. A town short of coins no longer lowers the sum while others have room in their offers.
- Bond issues and resales do not change.
- No other test needed a change.

## Checks

- `fmt` and `clippy` (workspace, all features, all targets) clean.
- `stock_market`, fiscal, bond, credit, share and short tests: `Summary [ 235.978s] 291 tests run: 291 passed (4 slow), 1839 skipped`.
- Package gate of C1b (without `replay`): `Summary [ 208.153s] 987 tests run: 987 passed, 1281 skipped`.
- The full suite was not run (order).

## Review 1 fixes

All in `take_for_security_above`, tests in `bond_desk::tests` unless named otherwise.

1. Overflow: the offers and the caps are summed in `i128` and clamped to `i64::MAX` (`wide_sum`). `a_sale_over_wide_offers_does_not_overflow` failed before (add with overflow).
2. Towns that share one account: the split goes only over nodes that are their own account and are not the payee, so each account counts once; `debug_assert_eq!(part, planned)` after the transfer. `a_node_that_shares_the_account_of_a_town_adds_no_coins` failed before (10 coins moved for no share) and does not filter its nodes; `a_town_that_sells_does_not_buy_from_itself` failed before (9 instead of 14).
   - Was it reachable? No, neither before this branch nor on it. The old formula had the same shape: it did not filter the nodes either. But `transfer` books every payment on the town's account, so a node without its own account never holds coins, and `offers_of` computes its offer from those coins: 0. Measured every week for 104 weeks in the sample world and in the world with the living start (seed 42, 8 such nodes each): coins and offers were always 0. `only_a_node_with_its_own_account_holds_coins_and_offers` keeps this for 30 weeks. No caller passes a household account as payee: they pay a group, a bank fund, the player or a purse.
   - `offers_of` needs no change, because it already gives such a node 0.
3. Price: `unit_price <= 0` and `whole <= 0` return 0. `a_price_of_nothing_sells_nothing` failed before (division by zero). Not reachable from the callers: facility and venture share prices are at least 1, and the other callers pass 1.
4. Wide split: both assertions were added to `coinage_split::a_split_of_wide_amounts_does_not_overflow`. They passed at once: no fault in `fill`.
5. Added, all passed at once: caps binding over two rounds with a remainder, empty input and all-zero weights (`coinage_split`), `a_sale_below_its_minimum_moves_nothing`, `a_bad_report_and_a_town_short_of_coins_still_sell_whole_units`. `fill` has a `debug_assert` on equal lengths.

Checks: `fmt` and `clippy` clean. The full suite was not run (order).

- Stock market, fiscal, bond, credit, share and short tests: `Summary [ 270.707s] 299 tests run: 299 passed (4 slow), 1839 skipped`.
- Package gate of C1b: `Summary [ 231.687s] 995 tests run: 995 passed, 1281 skipped`.

`origin/claude/plan4a-impl` was merged after these runs; it brought only the decision log (two files under `Docs/`).
