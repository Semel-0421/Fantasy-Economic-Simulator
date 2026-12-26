# NPC mines save the renewal fee (order W4)

Base `2cbd52fd` (engine code of `rust-port` `37812fd2`), rule in `2aa34f44`. Pushed on `claude/relaxed-rubin-2zlkts`: this session may push to no other branch.

**The rule.** Each week an NPC mine's dividend leaves fee × weeks passed / weeks of the term in its cash, on top of the dividend buffer; it renews in the first of its last 52 weeks in which its cash covers the fee and its dividend buffer (repair below), and in the week the right ends, or after a lapse, when its cash covers the fee. A lapsed right counts as a whole term passed, so an idle mine keeps the whole fee. A right renewed ahead saves nothing until its new term starts. No new saved column, no new save version. Besides the files of the order, `agents/production/mod.rs` hands the savings to `Upkeep` (the caller) and `upkeep_tests.rs` got the new field.

**One old test was changed.** `npc_mine_renews_when_it_can_pay` asserted that a mine with the fee in its cash does not renew one week before its end. The new rule contradicts that. The test now ends the right a year later and asserts the same for the week before the last year. `lapsed_right_stops_the_mine_at_once` is unchanged.

**Rights, 30 years, `data/free`** (old: every mine lapses at turn 260 and none returns):

| run | mines | old lapsed / granted | new granted, per round of five years | new lapsed |
|---|---|---|---|---|
| seed 1 | 9 | 9 / 0 | 9, 9, 9, 9, 4, 4 | 5 in year 25 |
| seed 2 | 9 | 9 / 0 | 9, 4, 4, 4, 4, 4 | 5 in year 10 |
| seed 3 | 9 | 9 / 0 | 9, 9, 9, 9, 9, 6 | 3 at turn 1560, the end |
| flat start, seed 1 | 6 | 6 / 0 | 6, 6, 6, 6, 3, 3 | 3 in year 25 |

**Who still lapses, and why.** All 16 lie in nation 1, and all lapsed when it had stopped buying metal.
- Seeds 1, 3 and flat: an emergency suspends the nation's purchases for 156 weeks (from turn 1145, 1457 and 1145). The mines then dig a quarter to under a half, sell little and pay no dividend, but do not earn the rest of the fee.
- Seed 2: the coin supply stands 5 % over the path in year 9, so the crown buys 85 units in the year instead of 2,335 the year before. The mines held 78 to 86 % of the fee at the lapse.
- No mine that lapsed came back: an idle mine earns next to nothing, so trying again every week does not help it. Seed 2's five are idle for 20 years, at 40 to 88 % of the fee. **This may need a rule.**
- The saving is kept from the dividend only. Four of the mines that lapsed (f181 in seed 1; f177, f178, f179 in seed 3) also paid 0.56 to 1.16 million as `InternalFunding` (their own carriages) in the slump or the year before it. f177 would have missed the fee by only 50,000 without that; f178 and f179 had passed to a bank by the end.

**Metal dug and coin supply** (units per five years; supply in % of the path target at the end, nation 0 / 1):

| years | seed 1 old | new | seed 2 old | new | seed 3 old | new |
|---|---|---|---|---|---|---|
| 0-4 | 21,340, 100/100 | 21,458, 100/100 | 20,428, 100/100 | 20,017, 100/100 | 19,212, 100/100 | 19,265, 100/100 |
| 5-9 | 0, 90/90 | 26,282, 100/100 | 0, 90/101 | 21,770, 100/105 | 0, 90/90 | 24,761, 100/100 |
| 10-14 | 0, 78/78 | 28,121, 100/100 | 0, 78/103 | 13,254, 100/111 | 0, 78/78 | 26,847, 100/100 |
| 15-19 | 0, 67/67 | 31,197, 100/100 | 0, 67/97 | 14,595, 100/100 | 0, 67/67 | 29,278, 100/100 |
| 20-24 | 0, 58/65 | 27,806, 100/95 | 0, 58/85 | 16,063, 100/91 | 0, 58/58 | 32,357, 100/100 |
| 25-29 | 0, 51/79 | 17,506, 100/89 | 0, 50/73 | 18,044, 100/79 | 0, 51/53 | 30,748, 100/98 |

`metals_report` counts no rights, so they were counted from the events in a scratch runner over the same worlds.

**What else moved.**
- Dividends of the mines: 15 to 18 % less over years 0 to 4 (flat 29 %), then 78 to 193 million per five years where the old code paid 3 to 5.
- Cash of the mines, seed 1: 13.6 million at the end of year 3 (old 1.0), 0.8 after the fees of 17.1 million.
- Mean share price of the mines, years 0 to 4: 184,000 to 314,000 (seed 1), 162,000 to 225,000 (seed 2), 187,000 to 277,000 (seed 3).
- Wallets, end of year 4: 91/95 to 101/100 million in seed 1, the fees. End of year 29: 170/207 to 209/208 (seed 1), 185/109 to 216/122 (seed 2), 164/149 to 214/209 (seed 3).

**Five years, both starts, seed 1.** Flat start: equal up to week 13; from week 14, the first smaller dividend, facilities, funds, groups, bonds, term deposits and household cash differ, from week 15 markets, merchants, contracts, labour and banks, by week 188 every section the economy drives. Living start: the prehistory already plays under the rule, so 38 sections differ in the first week. Events over the five years, old to new, living: merchant bankruptcies 136 to 102, loans written off 57 to 44, loans in default 75 to 57, facilities founded 58 to 53, funds short at a redemption 0 to 17. Flat: 203 to 199, 69 to 76, 93 to 97, 25 to 24, 12 to 14. One seed each, so this shows that they move and not which way.

**Checks.** fmt and clippy (`-D warnings`, all targets and features) clean; the metals modules and the upkeep tests pass; full default suite passes (3,004 tests of `fes-sim`, none failed).

## Repair: an early renewal leaves the working cash

All tables above were made under `2aa34f44`, before this repair, and were not run again (no 30-year run).

**The rule now.** Before the week the right ends, an NPC mine renews only when its cash covers the fee and the dividend buffer. `Upkeep` and the renewal use one function, `dividend_buffer`. The renewal runs before production, so the week's real costs are not known yet: it takes a full week at capacity (`requests::post::economics`: base wage, output wage, aid at its price). At the renewals of the run below that was about 32,000 a week and a buffer of 826,000 to 847,000 for a solith mine (argen 729,000 to 748,000), where a week with nothing dug costs 5,250 and gives 136,500. `Upkeep` counts the week as it was, so in a slump its buffer is the smaller one; such a mine waits and renews in the last week with the fee alone. `BuyMiningRight` is unchanged.

**Tests, seen failing first.** `an_early_renewal_leaves_the_mine_its_buffer` (under `2aa34f44`: wages unpaid in the renewal week), `a_right_that_ends_is_renewed_with_the_fee_alone`, `savings_for_the_largest_fee_stay_in_range` (overflow). Two older tests gave the mine the bare fee a year ahead and now give it the buffer as well: `npc_mine_renews_when_it_can_pay`, `npc_mine_saves_the_fee_and_renews_in_its_last_year`.

**Savings of a huge fee.** The product is taken in `i128`; the sum with the buffer saturates.

**Six years, `data/free`, seed 1.**

| | `2aa34f44` | repair |
|---|---|---|
| renewed / lapsed | 9 / 0 | 9 / 0 |
| turns of renewal (right ends at 260) | 210 to 212 | 212 to 215 |
| lowest cash at the end of the renewal week | 218,907 | 760,457 |
| mines with unpaid wages in that week or the four after | 0 | 0 |

So no mine was short in this run even before the repair: all nine sold metal in the renewal week. The fault needs a mine that sells little in that week, as in the test.

**A mine that never had a right.** It can exist. `solith_mine` and `argen_mine` are not state-owned, so an investor may found one, or turn a facility into one, in a village with the site's tag when the metal's market asks for it. Mines that stand at the start, prehistory included, get a free right from `set_up_rights`; a later one gets nothing. It starts with 50,000, may dig nothing without a right, and buys its first right only when its cash covers the fee (1.66 to 2.08 million), which it cannot earn. It would pay wages until it closes. In the six years no such mine appeared (9 mines, 9 rights every week). Nothing was built: whether the founder pays the first fee, or founding is refused without a right, is a rule to decide.

**Checks.** fmt, clippy (`-D warnings`, all targets and features) and the 160 metals tests pass. The full default suite runs once at the end of order W2, on the same branch.
