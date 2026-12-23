# The desk's split by largest remainder

Branch `claude/bond-desk-rounding`, from `claude/plan4a-impl` at `b25438b5`.

## What changed

- `economy/coinage_split.rs`: new `split_by_remainder(amount, weights, caps)`. No existing helper split by largest remainder (`split_room`, `refill_shares` and `private_banks::term::split` give what is left to the largest weight). `split_room` already had the fill up to caps, so both now share it (`fill`) and differ only in who is first for a unit left over. `split_room` gives the same results as before.
- `bond_desk.rs`, `take_for_security_above`: the total is `min(want, what the towns can pay)`, cut to whole units, and that amount is split. Before, every part was rounded down first and the sum was cut.
- `bond_desk.rs`, `subscription`: the same helper, after the postal bank's first part.
- In both, the parts sum to the amount as far as offers and coins go. If buyers are short of coins, the sum is what they can pay together, not `min(want, offered)`: both bounds of the order cannot hold there.
- `credit_system.rs`, `desk_room`: takes the amount wanted, see below.

Callers of the towns' split: `asset_prices.rs` (two), and through `take_from_households` `private_banks/shares.rs`, `private_banks/fund_shorts.rs`, `asset_markets.rs`, `commands/securities.rs`. Callers of `subscription`: `raise_as` and `allotment` (`desk_room`).

## For the review: largest remainder is not monotone

The comment on `subscription` promised that no part falls as the amount grows, and the search of the bond room (A3) rests on it. Largest remainder does not keep this: offers 1, 3, 3 give 1, 1, 1 for 3 coins and 0, 2, 2 for 4. `sell_state_bonds` sold `min(shortfall, room)`, an amount the search had not tested. With six buyers offering 90 to 155 and expected tax 2,000 the room is 3,932, but a sale of 3,929 has a service of 501 against a pledge of 500: over the cap of A3, and a panic of the `debug_assert` there.

Fix: `desk_room` takes the shortfall and tests the split of exactly what is sold, so no sale passes the cap. What remains: the search may stop at a local limit, so the room can be somewhat below the largest face that fits. It never goes above the cap. A split that is monotone by construction (a divisor method) would avoid this but is another rule than the one ordered. This is the lead's to decide.

## Tests

Failed on the old formula (8 of 141 run):

- `coinage_split::`: `one_unit_goes_to_the_largest_remainder` (with 7 over 3, 3, 3), `equal_remainders_go_by_the_order_of_the_entries`, `a_part_short_of_coins_gives_its_units_to_the_others_up_to_their_offers`, `the_parts_sum_to_what_is_wanted_and_payable` (all small cases; the old formula stopped at a division by zero for empty offers, which its callers excluded).
- `bond_desk::tests::`: `one_share_is_sold_where_the_towns_offer_enough_together` (one share of 10 over 7, 7, 7), `a_town_short_of_coins_leaves_its_part_to_the_others`.
- `fiscal_state::one_more_coin_would_not_fit_with_the_desks_split`: now asks for parts that sum to exactly the amount; before it allowed less.
- `fiscal_state::a_sale_below_the_room_fits_the_pledge_too`: failed there only because the amount wanted was not used yet. In its final form it was run with the new split and the old way of testing the room: it fails at 3,929 of room 3,932, and passes with the fix.

`a_split_of_wide_amounts_does_not_overflow` passed before and after.

## `funds_sell_short_while_heated_and_cover_after`

The extra 1,000 coins are out of the set-up and the test passes. On this base it also passes without them on the old formula, so it does not show the fault here. The failure seen in the merchant facility demand join was not reproduced on this branch; run this test again after that join.

## Behaviour that changed elsewhere

- Household purchases of shares, fund shorts, bank share issues and bond issues now take the full amount that is offered and wanted; before they could be a few coins, or one share, short. So recorded world hashes can move. No fixture was recorded.
- Who gets the odd coin changes: the largest remainder, no longer nobody. A buyer short of coins no longer lowers the sum while others have room in their offers.
- No other test needed a change.

## Checks

- `fmt` and `clippy` (workspace, all features, all targets) clean.
- `stock_market`, fiscal, bond, credit, share and short tests: `Summary [ 230.008s] 290 tests run: 290 passed (4 slow), 1839 skipped`.
- Package gate of C1b (without `replay`): `Summary [ 213.566s] 986 tests run: 986 passed, 1281 skipped`.
- The full suite was not run (order).
