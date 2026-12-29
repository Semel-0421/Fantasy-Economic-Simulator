# Count: the orders of places and the grade they ask for

Worlds of `tests/dispositions_world.rs` (`worlds(&[])`), 26 weeks, seed and data as in the tests. "Not made": no recipe of the set puts the good out in the grade that is ordered. 22 of the 35 goods that households buy have no Low recipe in the free set.

**Open entries of places after 26 weeks**

| | sample world | small map |
|---|---|---|
| all | 73 | 15 |
| of these not made in the grade ordered | 38 | 6 |
| units they still ask for | 296 | 68 |
| coins in their accounts | 3,138,412 | 740,868 |
| largest group | furniture: 22 entries, 224 units | furniture: 4 entries, 56 units |

**The 26 weeks**

| | made: sample | made: small | not made: sample | not made: small |
|---|---|---|---|---|
| entries seen on the board | 199 | 40 | 363 | 55 |
| units filled by workshops | 301 | 132 | 906 | 32 |
| units filled by merchants and flows | 493 | 20 | **0** | **0** |
| units filled by the player | 0 | 0 | 0 | 0 |
| units given up, coins back | 443 | 180 | 1,180 | 488 |

- Whoever filled an entry in a grade nobody makes was a workshop, thus a member of the guild with a better grade.
- In the sample world these were fish 414, salt 308, argen 56 and 32 each of four other luxuries. Furniture, the largest group, was never filled.
- Units are the coins that left the account over the reward at the start of the week; the player does nothing in these worlds.

So no carrier and no player fills such an entry today, and the condition to stop is not met.
