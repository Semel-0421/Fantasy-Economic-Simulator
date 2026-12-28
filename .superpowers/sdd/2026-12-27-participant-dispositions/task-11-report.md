# Task 11: banks and lobbying (B1, B2, O1)

Model: Opus.

## Built

- `agents/private_banks/types.rs` (new): `type_policy`, `set_type_policies`, `fund_waits`, `share_buyers`.
- B1: at the start of each quarter (`PrivateBankSystem`, first week, before any bank acts) every trade bank takes its type's policy, by the loan rates `FinanceSystem` set at the last quarter's close. The rows of `PrivateBanks::policy` hold it, so there is no new section.
- `shares::policy` and `rate_offset` read the row of every trade bank. The postal bank keeps the defaults. A bank the player controls is passed over: what the player sets holds at once, and the type returns with the next quarter after the control ends.
- B2: `fund_waits` stands on the three ways a fund buys new shares: facility issues and listings (`take_issue`), ventures (`sell_venture_shares`), bank shares (`sell_to_funds`). The funds go on buying bonds.
- O1: `Review::pays_lobby` in `policy_system.rs`. `PolicyState::last_group_influence` (section version 3) is written at each review.

## Decisions

1. **Types hold from the first day.** `set_type_policies` also runs once when the world is built. Without it every trade bank would have the defaults for 13 weeks.
2. **The matcher in closed form:** the largest offset is `(postal * 1000 - 1) / own - 1000`, rounded down and held in -200..=200. A test compares it with the rule's own formula for 100 rates. An own rate of 0 gives 200 if the postal rate is above 0, else -200.
3. **The premium of B2** is `quarter_premium` of the stock market of the bank's continent, the market its shares trade on.
4. **The fund of a prudent bank that the player controls buys as today**, since a player-controlled row has no disposition.
5. **`last_group_influence` is the influence in the group's own nation**, lobbying included. That is where it pays, and `last_influence` counts lobbying too. What a group holds abroad is left out.
6. **An owner founded this week** has no habit yet at the review; `gather_groups` draws it first. A habit depends only on the seed and the row, so the draw gives what the next week would have given.

## For the lead

- **In the first review every calculating owner pays.** `last_influence` is 0 then, and the plan's `>=` reads 0 >= 0 as enough. From the second review on the rule works as meant. If they should ride free in the first year too, one more condition is needed; I followed the plan's formula.
- A calculating owner that pays gains influence by it, so one near 50 permille can pay in one year and not in the next.

## Checks

- 11 new tests in `tests/bank_types.rs`, the eight of the plan among them. 9 of the 11 were seen to fail on empty functions. The other two passed there: `full_reserves_hold` guards an invariant, and `types_hold_from_the_first_day` compares with `type_policy`, which was empty too.
- Tests of the touched code (banks, finance, policy, shares, credit, saves, views, fixtures): 1,216 run, 3 older ones red; see below.
- **Whole suite, once, on `59bc6cc6`** (Tasks 4 and 11 with the repairs of Task 4): 3,702 run, 3,701 passed, 1 failed, 96 skipped, 884 s. The failure is a set-up that W3 of Task 4 overtook (`purchase_cancel.rs`, see that report). It is repaired in `afbdedcf`, which changes this one test file only; it passes there with 107 others of the area. The suite was not run a second time.
- **1 against 8 workers:** sample world, seed 42, 26 weeks, saved every week: all 80 sections equal in all 26 saves. The comparison ran on the same engine code; it is not in the repository.
- `cargo fmt --check` and clippy with `-D warnings` clean.

## Older tests touched

All three hold a rule for lenders of one and the same rate. The set-up gave every lender the same own rate, which no longer makes the loan rates equal, because a trade bank's type moves its rate. The trade banks have no type in these tests now; what they check is unchanged.

| Test | What was off |
|---|---|
| `overdue_interest.rs`, `a_loan_of_an_older_save_takes_its_lenders_rate_of_the_week_it_is_loaded` (in `set_every_rate`, so for the file) | 4583 raw instead of 4588 |
| `private_banks_lending.rs`, `tie_goes_private_before_national_then_lower_id` | no tie: the matcher is a permille cheaper |
| `stats/bond_evidence.rs`, `bond_principal_reconciles_independent_register_and_survives_reload` | the interest on the loan of the trade bank |

New helper: `common::banks::without_bank_types`.

## Not checked

- How the types move the market: how much business goes from the postal to the trade banks, and how much less is lobbied. The plan names no run for it.
- For the balancing: a matcher undercuts the postal bank by the least step that shows, so borrowers who take the cheapest lender go to it as long as it has coins.

## For later tasks

- `PolicyState` is version 3 and refuses older saves, as the plan says.
- `views::private_banks` shows a trade bank's policy as it is; the client needs no new field. A text there that calls the policy the player's own is no longer true for a bank the player does not control.
- Tests that need equal lenders: `common::banks::without_bank_types`.
