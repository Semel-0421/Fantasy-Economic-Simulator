# Stage 3: entries and ways out on the new maps

Counted on the `next/` files after "Terrain per continent", with 166 permille for a road tile of plains, pasture, forest and coast (six tiles a week). Optimised test build with debug info, one run each. The merchant step is the slowest and the fastest of weeks 1 to 6 from a flat start.

**Decided (user, 2026-12-25): the detour rule with k = 250 permille** (`road.entry_detour_permille`, a placeholder). "As written" is the rule of 7.3 without it. The code runs k = 250.

## Large set (60 water entries)

| | As written | k = 0 | k = 100 | k = 250 |
|---|---|---|---|---|
| Land entries, both directions | 47,138 | 14,936 | 13,442 | 10,270 |
| – road entry, city and village | 39,112 | 9,934 | 8,628 | 5,664 |
| – road entry, city and city | 4,222 | 1,186 | 990 | 766 |
| – open entry whose way is all road (two villages) | 3,274 | 3,274 | 3,274 | 3,274 |
| – open entry off the road | 530 | 542 | 550 | 566 |
| Ways out of a city: mean / median / 95% / most | 95.5 / 94 / 179 / 267 | 25.0 / 24 / 46 / 55 | 21.7 / 21 / 33 / 41 | 14.9 / 15 / 22 / 28 |
| Ways out of a village: mean / median / 95% / most | 18.7 / 16 / 37 / 38 | 7.0 / 7 / 11 / 16 | 6.5 / 6 / 9 / 12 | 5.3 / 5 / 7 / 9 |
| City pairs of a continent within 8 weeks (of 12,250) | 96.8% | 94.7% | 94.4% | 93.3% |
| Pairs in the all-pairs table | 519,572 | 488,114 | 483,396 | 449,482 |
| Pairs whose cheapest way takes longer than the fastest | 388,642 | 356,500 | 351,094 | 322,598 |
| Entries with 0 / 1 / 2 gates (the rest 3 or more) | 13,554 / 13,946 / 9,236 | 10,554 / 3,704 / 558 | 10,386 / 2,802 / 218 | 8,684 / 1,468 / 108 |
| Entries by weeks, from 1 | 12,080, 8,890, 7,410, 6,232, 4,992, 3,502, 2,040 | 11,348, 2,822, 642, 122, 2 | 11,338, 2,066, 38 | 9,826, 432, 12 |
| Time: costs and entries (each build) | 141 ms | 98 ms | 123 ms | 150 ms |
| Time: all-pairs table (each build) | 615 ms | 251 ms | 294 ms | 221 ms |
| Time: merchant step | 21 to 46 s | 1.2 to 2.5 s | 0.9 to 2.0 s | 0.49 to 0.96 s |

The land of the settlements (once) takes about 3 ms.

## Small set (4 water entries)

| | As written | k = 0 | k = 100 | k = 250 |
|---|---|---|---|---|
| Land entries, both directions | 240 | 210 | 198 | 146 |
| – road entry, city and village / city and city | 160 / 24 | 134 / 20 | 124 / 18 | 78 / 12 |
| – open entry, all road / off the road | 44 / 12 | 44 / 12 | 44 / 12 | 44 / 12 |
| Ways out of a city: mean / most | 13.5 / 15 | 11.4 / 15 | 10.5 / 15 | 6.9 / 13 |
| Ways out of a village: mean / most | 6.8 / 8 | 6.15 / 8 | 5.9 / 8 | 4.75 / 7 |
| Entries by weeks, from 1 | 156, 72, 12 | 150, 56, 4 | 150, 48 | 134, 12 |
| City pairs within 8 weeks | 24 of 24 | 24 of 24 | 24 of 24 | 24 of 24 |
| Pairs in the all-pairs table | 756 | 756 | 756 | 746 |

Entries take 0.3 to 0.4 ms, the table 0.2 ms.

## What to know

- In no variant is a village out of reach of its own city (farthest: 2 weeks small, 4 weeks large).
- Detours are dropped slowest first, and only ways that still stand make a chain. Without that, two near cities each send a place over the other and neither keeps it.
- City pairs drop out of 8 weeks because every hop is rounded up to whole weeks.
- **The cheapest way is not true hop by hop with a fresh 8 weeks.** At k = 250 about 69% of the pairs of the large set (309,793 of 449,482) would take longer than 8 weeks, up to 25, if each stop asked again without the weeks left; small set 53 of 746, up to 10. `RoadDistances::path` and `next_hop_within` keep the weeks; `next_hop` is for a first step only. Whoever walks a way in stages 4 and 5 has to use the first two.
- `agents.facility_remote_sale` is the slowest system of weeks 1 and 2 on the large map (week 1 as a whole: 18 s, week 2: 6 s at k = 250). A whole week takes 2.1 to 2.6 s from week 3.
