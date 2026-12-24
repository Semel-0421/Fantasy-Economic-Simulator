# M3: the profit pay-out of a merchant company

**Stopped at point 1 of the order: the texts do rule on a shortage of working cash. No code is changed.** The one-pass repair fits the texts; the sentence "what a partner must leave comes out of its own share" does not. One decision is needed (last section).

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

## Decision needed

**A or B? Recommended: A.** It ends the fault, pays by stake and leaves the approved rule as it is. If A, points 2 to 5 of the order can follow as written, with "what can be paid" = B of the design: 6,923 in this scene, not 13,461.

## Not done

Points 2 to 5: the failing test, the change, the property test, the two measurements, fmt, clippy and tests. They depend on the decision.
