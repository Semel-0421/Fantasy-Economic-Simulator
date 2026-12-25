# Stage 3: entries and ways out, as of the first map

Counted on the first `next/` files of both sets (before "Terrain per continent"). To be counted again on the new files. Test build (optimised, with debug info), one run each.

## The rule as the design writes it (7.3, W4)

This is what the code does now.

| | Small set | Large set |
|---|---|---|
| Water entries | 4 | 60 |
| Land entries, both directions | 194 | 53,556 |
| – road entry, city and village | 126 | 44,830 |
| – road entry, city and city | 20 | 4,900 |
| – open entry whose way is all road (two villages) | 36 | 3,274 |
| – open entry off the road | 12 | 552 |
| Ways out of a city: mean / median / 95% / most | 10.9 / 13 / 14 / 14 | 109.6 / 135 / 187 / 231 |
| Ways out of a village: mean / median / 95% / most | 5.6 / 6 / 8 / 8 | 21.0 / 24 / 38 / 38 |
| City pairs of a continent within 8 weeks | 24 of 24 | 11,478 of 12,250 (93.7%) |
| Pairs in the all-pairs table (settlements) | 756 | 501,590 |
| Pairs whose cheapest way takes longer than the fastest | 238 | 341,074 |
| Entries by weeks, 1 to 7 | 146, 46, 2 | 10,816, 8,512, 7,878, 6,460, 5,562, 4,396, 3,412 |
| Entries with 0 / 1 / 2 or more gates | 128 / 66 / 0 | 13,518 / 13,276 / 26,762 |
| Villages that cannot reach their city | 0 | 0 (farthest 4 weeks) |
| Time: land of settlements (once) | 0.2 ms | 3 ms |
| Time: costs and entries (each build) | 0.4 ms | 93 ms |
| Time: all-pairs table (each build) | 0.2 ms | 440 to 500 ms |

## Fault to decide: a city has about 110 ways out on the large map

The design expects "villages along its roads and up to about five cities" (section 9). The rule gives more, because a city is one tile and the road web has ways round it. A walk that other cities stop still gets past them on the next road, and villages do not stop it. So a city gets an entry with places up to 7 weeks away.

The merchant search costs about (ways out)^3 (design, section 3), so the large map will be slow with it, and `share_capacity` divides over all these ways. I have not measured a merchant step.

The rule is approved, so I left it as it is. Tried beside it, not in the code:

| Large set | Land entries | City: mean / most | Village: mean / most | City pairs within 8 weeks | Table |
|---|---|---|---|---|---|
| As written | 53,556 | 109.6 / 231 | 21.0 / 38 | 93.7% | 440 to 500 ms |
| N: the walk also stops on a road tile beside another city | 16,060 | 27.2 / 80 | 7.5 / 18 | 90.3% | 205 ms |
| D0: no entry if a chain over one city takes no longer (exact time, before rounding to weeks) | 14,558 | 24.1 / 56 | 6.9 / 16 | 90.9% | 208 ms |
| D10: the same, chain at most 10% longer | 13,370 | 21.4 / 44 | 6.5 / 12 | 89.6% | 190 ms |
| D25: the same, chain at most 25% longer | 10,268 | 14.8 / 27 | 5.3 / 9 | 88.2% | 124 ms |

On the small set D25 gives 144 entries, city mean 7.5, village mean 4.4, all 24 city pairs in reach.

**Proposal: D25.** It keeps the sense of W4 ("without passing another city"): a way that is nearly the way over a city is that way. No place lost its city in any variant. The pairs that drop out of 8 weeks do so because every hop is rounded up to whole weeks. The 25% is a new number and needs a config key if it is taken.

Until this is decided the code follows the design as written; the change is one filter in `world/entries.rs`.
