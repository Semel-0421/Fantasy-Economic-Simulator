# Stage 3: entries and ways out on the new maps

Counted on the `next/` files after "Terrain per continent". Optimised test build with debug info, one run each. The merchant step is the slowest and the fastest of weeks 1 to 6 from a flat start.

**Decided (user, 2026-12-25): the detour rule with k = 250 permille** (`road.entry_detour_permille`, a placeholder). "As written" is the rule of 7.3 without it. The code runs k = 250.

## Large set (60 water entries)

| | As written | k = 0 | k = 100 | k = 250 |
|---|---|---|---|---|
| Land entries, both directions | 47,140 | 15,004 | 13,464 | 10,276 |
| – road entry, city and village | 39,112 | 9,996 | 8,648 | 5,666 |
| – road entry, city and city | 4,222 | 1,190 | 990 | 766 |
| – open entry whose way is all road (two villages) | 3,264 | 3,264 | 3,264 | 3,264 |
| – open entry off the road | 542 | 554 | 562 | 580 |
| Ways out of a city: mean / median / 95% / most | 95.5 / 94 / 179 / 267 | 25.2 / 24 / 46 / 55 | 21.7 / 21 / 33 / 41 | 14.9 / 15 / 22 / 28 |
| Ways out of a village: mean / median / 95% / most | 18.7 / 16 / 37 / 38 | 7.0 / 7 / 11 / 15 | 6.5 / 6 / 9 / 12 | 5.3 / 5 / 7 / 9 |
| City pairs of a continent within 8 weeks (of 12,250) | 95.2% | 93.2% | 91.9% | 90.3% |
| Pairs in the all-pairs table | 494,930 | 468,068 | 458,980 | 431,142 |
| Pairs whose cheapest way takes longer than the fastest | 337,944 | 302,632 | 295,978 | 276,288 |
| Entries with 0 / 1 / 2 gates | 13,560 / 13,942 / 9,236 (the rest 3 or more) | 10,620 / 3,708 / 558 | 10,398 / 2,812 / 218 | 8,698 / 1,460 / 108 |
| Entries by weeks, from 1 | 10,940, 8,966, 7,694, 6,414, 5,188, 3,678, 2,168 | 10,640, 3,434, 782, 140, 8 | 10,636, 2,788, 40 | 9,612, 650, 14 |
| Time: costs and entries (each build) | 98 ms | 88 ms | 90 ms | 93 ms |
| Time: all-pairs table (each build) | 483 ms | 179 ms | 195 ms | 130 ms |
| Time: merchant step | 17.5 to 49 s | 1.1 to 2.0 s | 1.1 to 2.6 s | 0.43 to 0.85 s |

The land of the settlements (once) takes 2.6 ms.

## Small set (4 water entries)

| | As written | k = 0 | k = 100 | k = 250 |
|---|---|---|---|---|
| Land entries, both directions | 240 | 210 | 198 | 146 |
| – road entry, city and village / city and city | 160 / 24 | 134 / 20 | 124 / 18 | 78 / 12 |
| – open entry, all road / off the road | 42 / 14 | 42 / 14 | 42 / 14 | 42 / 14 |
| Ways out of a city: mean / most | 13.5 / 15 | 11.4 / 15 | 10.5 / 15 | 6.9 / 13 |
| Ways out of a village: mean / most | 6.8 / 8 | 6.15 / 8 | 5.9 / 8 | 4.75 / 7 |
| City pairs within 8 weeks | 24 of 24 | 24 of 24 | 24 of 24 | 24 of 24 |
| Pairs in the all-pairs table | 756 | 756 | 756 | 744 |

Entries take 0.3 ms, the table 0.14 to 0.2 ms.

## What to know

- In no variant is a village out of reach of its own city (farthest: 1 week small, 4 weeks large).
- Detours are dropped slowest first, and only ways that still stand make a chain. Without that, two near cities each send a place over the other and neither keeps it.
- City pairs drop out of 8 weeks because every hop is rounded up to whole weeks.
- **The cheapest way is not true hop by hop with a fresh 8 weeks.** At k = 250 about 46% of the pairs of the large set (200,433 of 431,142) would take longer than 8 weeks, up to 19, if each stop asked again without the weeks left; small set 44 of 744, up to 10. `RoadDistances::path` and `next_hop_within` keep the weeks; `next_hop` is for a first step only. Whoever walks a way in stages 4 and 5 has to use the first two.
- `agents.facility_remote_sale` took 18.9 s in week 1 and 3.3 s in week 2 on the large map at k = 250, then 0.15 to 0.2 s. A whole week takes 2.2 to 2.7 s from week 3.
