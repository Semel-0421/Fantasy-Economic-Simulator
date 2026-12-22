# Balancing analysis (2026-12-23) — reference only

> **Research for reference. Neither settled values nor work orders.** The user decides the game systems; balancing happens after the systems are complete (user, 2026-12-23). Do not change rules or settings on the strength of this document. Only items marked **[User]** are decisions.

Korean copy: `2026-12-23-balancing-analysis.ko.md`. Reference document, not reviewed. Base: `claude/plan4a-impl` `6e50253c` and `2026-12-23-decisions-and-patch-log.md`.
Marks: **[User]** decided by the user. **[Proposal]** not tested yet. **[Rough]** a simplified calculation, not an engine run. No engine setting was changed.

## 1. User decisions
- **[User]** Debase, then recall and recoin. Fineness is lowered only in fiscal distress.
- **[User]** When metal is short, the state buys metal for minting.
- **[User]** DEC-152 re-agreed: one pan-continental stock market (lists all issues) and several markets each covering only its continent. Not built; until then the current continent market stands in for the pan-continental one and the banks assist share business.

## 2. Monetary balancing values
| Item | Engine now or 4c draft | Suggestion for reference | Range one could compare |
|---|---|---|---|
| `currency.k_permille` | 30 | 10 | 10, 20, 30 |
| `mint.preempt_permille` / `mint.market_bid_permille` | 800 / 950 | keep | cap 80, 95, 100% |
| Reference price | proportional to M | M ÷ population-based Y* | current, proposal |
| `markets.producer_float_permille` | 500 | keep | 500, 1000 |
| `coinage.min_fineness_permille` | 400 | keep | 400, 500, 700 |
| `coinage.debase_step_permille` | 100 | keep | 50, 100 |
| `coinage.remint_share_permille` | 200 (first year 50%) | keep | 100, 200, 500 |
| `recoin.min_cover_permille` | 250 | keep | 250, 500 |
| `hoard.household_permille` | 500 | decide after comparison | 0, 100, 250, 500 |

Debasement, hoarding and recoinage of 4c are designed, not built.

- **Credit-crunch test [Proposal]:** nominal GDP falls 15% or more in a year and the proceeds cut rate (+3 pp) or the cash-short idle rate (+6 pp) also worsens. Based on the 2026-12-08 measurements; so indicative only.
- V (nominal GDP ÷ M) and the statistics design's V (nominal GDP ÷ mean M1) have different denominators.

## 3. Game theory results **[Rough]**
An individual model without price response; read only the order of types and its reversals.
- Normal market: aggressive-regional first (96.0 a week; lowest cautious-expedition 80.2).
- With 30% of proceeds unpaid, peddlers lead (aggressive-peddler 29.4); regional and expedition types go bankrupt at 41-137% a year.
- Cautious is always the lowest within an occupation.
- Regional and expedition are nearly the same strategy under free trade.
- Debasement is a prisoner's dilemma between nations: with five, the debaser +1.8%, each other -0.4%.
- Hoarding: at coin quality 90% about 93% of household spare money can leave circulation within a year (4c draft values).

| Point to consider **[Proposal]** | Now | Range |
|---|---|---|
| Cautious cash limit | 50% | 50-75% |
| Cautious minimum margin | 20% | 5-20% |
| Peddler load | 50% | 40-60% |
| Expedition upkeep discount on trips of 2+ weeks (new rule) | none | 10-30% |

Example criteria **[Proposal]:** no type above 25% share in normal years, all nine at 5% or more, and after a crunch the order returns to range within 5 years.

## 4. Differences from the decision log
- The DEC-152 re-agreement is not in the log yet.
- DEC-152 is also used on `rust-port` for the game title.
- The values above are in the current money unit, before the silver-unit move.
- Log finding (seed 1): 16-34 merchant groups a week with 0 coins; not in the rough model.
- The engine has no rule that picks a small or interventionist state; it is a test condition only.

## 5. Stage 3 simulation results
**[Rough]** A reduced model, not the engine (20 seeds, 40 years per condition). Reference only; read the order, not the amounts.
- k 1/2/3%: inflation 0.8/1.7/2.8% a year, real GDP 93/100/100 (k 3% = 100), idle 19/14/13%. No crunch in normal runs.
- Forced 10 pp debasement (k 3%, hoarding 50%): nominal GDP -12% with one nation (below the crunch line), -24% with two, -45% with five. Every run with two or more crunched. With five, -17% even without hoarding.
- Runs with a crunch under metal shortage: 5/45/50% at k 1/2/3% without state purchases, 0% with them.
- Merchant shares (years 30-40): aggressive-peddler 21.8%, ordinary-peddler 20.2%, cautious-peddler 16.4%, the other six 6.4-7.3%. This differs from the individual model in section 3.
- Government: real GDP against current, small 95%, interventionist 102%. Lobbying, favours and waste are not modelled, so this does not rank them.
- Limits: the wage deduction (model 0.7M, measured 4.3M) and median merchant cash (962, measured about 650) do not match the engine. Debasement and hoarding are unbuilt 4c draft rules. The bond amendment and stock markets are left out.

## 6. Stage 4 historical event checks
**[Rough]** The stage 3 reduced model, k 3%, medians of 20 runs per condition. Reference only, not a request to change rules.
- Great Depression: nominal GDP -24% with the money fall only, -23% with the velocity fall only, -38% with both. Actual nominal GDP -45% (BEA); Friedman-Schwartz money income -53%. Real: model (both) -33%, BEA -26%, F&S real income -36%. The velocity fall is fed in from history, not produced by the model.
- English recoinage of 1696: recalling everything with 15% new money ready gives nominal GDP -31% and a crunch in 100% of runs; with 50% ready, -8% and 0%.
- Debasement (Ottoman 1585-86 type, year 4): without hoarding prices x2.3 (history: x2 within 3 years). With the 4c draft hoarding rule (10% a week) prices x1.1 and output x0.4, which does not match history.
- 4c draft recoinage condition (computed): with the k 3% target reserve (4.5% of money), recoinage cannot start when average fineness is below about 82%.
- Crunch test: the one-year -15% line caught 0% of the money-only Depression case, a cumulative 5-year-peak line caught 100%. Both 0% in normal runs.
- Limits: Rome and Byzantium compared by direction only; cases with prices up tens of times are outside the model.
