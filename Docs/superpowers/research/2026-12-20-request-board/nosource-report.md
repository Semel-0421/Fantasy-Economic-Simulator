# Why requests find no source (NoSource), S0

Branch `claude/request-board` at `0b94ba5`, free data, today's settings (S0), 5 years, seeds 1–3, release. Temporary `eprintln!` instrumentation in `weigh_request` (not committed, removed; study figures were identical to the S0 sweep row). Window: after the player's arrival (turn ≥ 26), 77,195 NoSource weighings, the same count as the tally. Raw: `nosrc2.win` (session scratch, not kept) (tab-separated: stage, good, town?, continent cells, stocked cells, turn, weeks left, turns to poster, higher grade).

Counts are weighings (group × request × week), not distinct requests: a request near its end is weighed by many groups each week.

## Breakdown

| Reason | Weighings | Share |
|---|---|---|
| A1. Market cells in reach, all empty; **no stock on the poster's whole continent** | 24,951 | 32% |
| A2. Market cells in reach, all empty; stock elsewhere on the continent, out of reach | 13,555 | 18% |
| B. A stocked source in reach, but the trip ends after the deadline | 38,689 | 50% |
| No market cell in reach / only abroad / no road | 0 | 0% |

- B is mostly old requests: 68% have 1–3 weeks left.
- **Grades:** a request names one grade (`min_grade` is saved but no merchant code reads it), and merchants look only for that exact good. In 15,052 weighings (19.5%) a **higher grade** of the same good was stocked in reach and would arrive in time.

## Goods (era 1 data; g0 = low, g1 = mid)

- A1 (no stock on the continent): town low salt 6,613; facility crop and precious raws: saffra 3,409, luneth 1,549, varn 1,518, solith 1,368, argen 1,028; town charcoal 1,163; facility barrels 1,104; town salt fish, shoes, clothes, pottery 770–920 each.
- A2 (stock out of reach): town pickles 5,716, town cheese 3,636, hand tools 972, mid salt 817.
- B (too late): town pickles 7,177, cheese 6,178, produce 5,147; hand tools 4,095; mid salt 2,445.
- Higher grade would fill: town low salt 4,462 (almost all of it in A1), produce 1,563, facility mid salt 1,242, pickles 986, charcoal 724.

## What this means

1. **Supply, not the board, is the main limit.** A third of NoSource is goods nobody stocks on the poster's continent (low salt, regional crops and precious raws, some basic products). Board settings cannot fix that; production or geography would.
2. **Grade matching is a rule gap.** Requests carry `min_grade` but merchants never source a higher grade. Low salt for towns is the clearest case: mid salt is there, low salt is not.
3. **Reach matters for a few town goods** (pickles, cheese): matches the sweep, where `request.reach_turns,6` raised town deliveries 19%.
4. **Half the refusals are requests in their last weeks.** A longer deadline did not raise delivered units in the sweep (S3), so the open question is why those requests were not taken in their early weeks (other refusals, losing to trade, or no group nearby).

## Options (user's decision; none done)

- a. **Grade substitution:** merchants may source any grade ≥ `min_grade`, and posters accept it (rule change: what a facility's input store and a town's market do with a higher grade, and at what reward). Upper bound about 20% of NoSource.
- b. **Production check:** why low salt and the crop and precious raws have no stock on whole continents (facility placement, deposits, era data). Diagnosis first, no rule change.
- c. **Request life study:** follow each request from posting to end (refusal per week) to explain group B.
- d. Board numbers (Task 5) after a–c; S2 remains the best single board lever for towns.
