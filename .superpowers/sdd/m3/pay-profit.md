# M3: the profit pay-out of a merchant company

**Built by reading A (the lead's decision of 12-25), commit `c7ab89f3` on `5a71da64`.** A company pays B of design 5.7 once, by stake. What a row still lacks to W after it stays set aside in the company. In the scene below equal stakes now draw 3,462 and 3,461 in 2 payments, where they drew 10,000 and 3,461 in 6,540.

Texts: `Docs/superpowers/specs/2026-12-23-merchant-exits-design.md` (approved by the user, `cdd16e21`), its plan and its model script.

## What the texts rule

**(b) A partner short of working cash.** Design 5.7, points 2 and 3:

> distributable coins = payable coins − what its rows lack to W − `partner reserve weeks` of wages

> B is the largest amount up to `max(0, E − ΣS)` that the distributable coins cover when what the rows lack to W is counted **after** the payout: the payout itself fills their working cash

So what a row still lacks after the pay-out is set aside in the company, out of the common coins, **before** B is split. It is not given to the short partner as profit: the weekly top-up (5.5) lends it as the company's capital, and it comes back. It covers all rows, hired ones without a stake too. B itself is always split by stake.

**(a) A rest that cannot be split.** Three texts:

- 5.3: floor for each, then one coin each by the largest remainder, in row order for ties. The parts add up to B, so B itself leaves no rest.
- 5.7: "A coin that rounding leaves distributable is paid by the same rule."
- Plan, Task 11: "The payout is repeated with the remaining surplus until the search returns 0." The model script does the same.

The design means single coins of rounding. The repeat in the plan is what opens the hole.

## The fault

`Group(5902)`, week 13 of the fullscale start, in silver. Payable 18,661, wage reserve 5,200, two equal stakes, W = 10,000. The first partner has 0 coins, the second 27,230. Profit not yet paid out: 146,754, so the coins are the limit.

1. First pass: B = 6,923, parts 3,462 and 3,461. The first partner still lacks 6,538; exactly that stays set aside. This is the result the design describes.
2. Second pass: a pay-out of 1 goes to the first partner by the tie rule. Its lack falls by the same 1, so the check still holds. Of 2 coins, one would go to the other partner, and the check fails. So the search finds 1, again and again, 6,538 times.

The coins set aside as a **loan** to the first partner are thus paid to it as **profit**: 10,000 against 3,461.

The plan's own test case `nothing_payable_is_left_by_rounding` shows the same in small: stakes 3, 10 and 9, 7 coins. The loop pays 0, 5 and 2, which is what each lacks, not its stake.

## The two readings

| | Paid to each | Stays in the company | Payments |
|---|---|---|---|
| Today | 10,000 and 3,461 | 5,200 | 6,540 |
| **A.** The design's B, one pass | 3,462 and 3,461 | 11,738: the wage reserve and the 6,538 set aside | 2 |
| **B.** The order: a shortage comes out of the partner's own share only | 6,731 and 6,730 | 5,200 | 2 |

Both pay equal stakes equally, conserve the coins and end the loop. These are worked figures from a small script of the rule, not engine runs. The script gives today's result exactly as the engine's trace does.

**A** keeps the approved rule.
- Over 20,000 random cases of the script, each part is less than one coin from stake × paid, and at most 1 coin that could be paid stays in the company.
- The second partner gets less now because the first is short, but loses nothing: the 6,538 stay in the equity of both and are lent, not given.
- To change: remove the loop in `pay_profit`; the plan's sentence on the repeat; the design's sentence on the coin of rounding; the recursion in the model script and its check after an opening; the test `nothing_payable_is_left_by_rounding`; and the check `unpaid_after_opening`, which must allow one coin.

**B** changes the approved rule of 5.7.
- The first partner would stand at 6,731 of 10,000. The next top-up could take the missing 3,269 from the 5,200 kept for wages, because it leaves only one week of wages (5.5).
- It must also be said what holds for the lack of hired rows, which have no share it could come out of, and for capital debts (5.7, point 2), which are paid from the same distributable coins.

## Decision

A. The order's sentence "what a partner must leave comes out of its own share" is withdrawn by the lead.

## What changed

- `partnership/quarter.rs` `pay_profit`: one pass, no loop. What a company has earned and not paid out is now one function, `surplus`, for the pay-out and for the check.
- `unpaid_after_opening`: reports profit when a coin or more a partner stays distributable. It compares the coins left above what the rows lack. The search it used before would find the same free coins for a partner short of W that the loop found.
- The model script: the recursion of the pay-out is gone, and its check after an opening allows less than one coin a partner. It passes, and each of the ten rules removed one at a time still makes it fail, the rule on the lack included.

**Rounding leaves less than one coin a partner.** 69,000 random companies of up to nine partners that the coins limit had 0 coins left in 67,849 cases and 1 in 1,142. A wider run after the review of the M3 candidate (1,080,000 companies, stakes up to 300) had 1 coin in 9,341 cases, 2 in 136 and 3 in 3. The search finds a payout that fits, not always the largest. The coins stay in the company and count at the next opening.

## Texts amended, confirmed by the user (2026-12-25)

The old sentence stands in each place; the new wording is beside it, marked.

1. Design 5.7, point 3, the sentence on the coin of rounding (`2026-12-23-merchant-exits-design.md` and `.ko.md`).
2. Plan, Task 11, the sentence on the repeat (`2026-12-23-merchant-exits.md` and `.ko.md`).

Two more lines say the same in passing and are **not** changed, because the order names only the two above:

- Design section 11, the probe of run 7: "no company holds distributable coins above ΣS … after an opening". It now holds but for one coin.
- Plan, Task 11, step 1: the listed test `nothing_payable_is_left_by_rounding`. It is now `rounding_leaves_at_most_one_coin_distributable`.

## Tests

- `equal_stakes_draw_equally_while_one_lacks_working_cash`: the scene of `Group(5902)` with 13,461 silver to pay. Failed before with 10,000 against 3,461. Checks both parts, the coins, and 2 payments.
- `every_payout_is_the_stakes_part_of_what_is_paid`: 300 random companies of four partners. Each part is less than one silver from stake × paid, and paid plus what stays is the total. Failed before: 0, 2, 6 and 69 for stakes 2, 13, 38 and 39.
- `rounding_leaves_at_most_one_coin_distributable`: the old rounding case. It would pass on the old code too; it holds the new bound.
- fmt and clippy are clean. 581 tests of partnership, merchants, exits, hiring, estates and intermediation pass. The full suite was not run, as ordered.

## Measured

Fullscale start, seed 1, old (`7bb26a21`) and new (`c7ab89f3`) one after the other on the same machine, seconds:

| | Old | New |
|---|---|---|
| `open_quarter/pay_out` | 135 | **18** |
| The whole opening of the quarters (`open_quarter`) | 158 | 38 |
| All weeks of the start | 370 | 274 |
| `stock_burst_stops_credit_in_every_nation_of_the_continent`, alone | 552 | 394 |

The 113 s of the order are from a faster machine; before the unit move the pay-out took 18 s there. The old time of the burst test is from the run for "Review of step 2".

Not done: the full suite, a look at balance. The change moves coins: partners short of working cash get less as profit and more as a loan, so the start world is not the same as before.
