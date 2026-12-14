# Design: formula checks and the game's own macro formulas (2026-12-12)

Korean version: `2026-12-12-formula-checks-design.ko.md`.
Status: draft for user approval. Nothing is built yet.

## 1. Intent

Balancing today means changing data, running 30-year simulations and reading the result. The user wants to know **before** a run whether a change can work, and afterwards **where** the run departed from what the rules imply.

A tool computes predictions from the data files and the engine's own rules, runs on every data change, and records prediction against result in the Benchmark KPI form.

## 2. Goals, non-goals, anti-goals

Goals
- Find production chains that cannot be sustained at any price, from data alone, in milliseconds.
- Predict prices, the price level and the liquidity limit from formulas derived from this engine's rules (section 5).
- Record predicted against actual per seed and year, so that large gaps point at bottlenecks or cash-flow bugs.

Non-goals
- Showing forecasts inside the game (statistics office forecasts). The formulas are written so that this can follow later.
- Changing any engine rule. Section 7 lists what the formulas reveal. Acting on it is a separate decision.
- Predicting the time path of a run (which year a bankruptcy wave starts).

Anti-goals
- A check that blocks balance work because a tunable value looks wrong. Only mathematical impossibility blocks.
- Any link from this tool into `fes-sim` or `fes-wasm`. The simulation stays integer-only and deterministic.

## 3. Constraints

- New crate `engine/fes-forecast` (library and binary). Stage 1 depends on `fes-data` and `fes-core` only. Plan 3 (ledger pipeline) is rewriting `fes-sim`. Stage 1 must not touch it.
- Floating point (`f64`) is allowed here, because the tool is offline analysis.
- Workspace lints and the file-length limit apply.
- Statistics definitions and column names follow the user's two workbooks (Benchmark, industry ledger and IO).
- Golden hashes are not a gate (paused since 2026-12-08). This tool changes no simulation result.

## 4. Approaches considered

| | Approach | Trade-off |
|---|---|---|
| A | Textbook formulas only (Leontief, MV = PQ, Phillips, Merton) | Quick to specify. Three of them do not describe this engine (section 5.1), so their errors would say nothing. |
| B | **Textbook formulas where the engine matches them, own formulas derived from the engine's rules elsewhere** | Needs the derivations of section 5. Every prediction error then means "the run departed from its own rules". **Chosen.** |
| C | No formulas. A small fast simulation as the predictor | Predicts time paths. It is a second simulator to maintain, and it explains nothing. |

The user chose "block only what is mathematically impossible" on 2026-12-12 and asked for own formulas where reality has none.

## 5. The formulas

### 5.1 Why textbook formulas do not fit

Read from the engine on 2026-12-12 (`economy/pricing/reprice.rs`, `economy/currency.rs`, `economy/currency_system.rs`, `agents/finance_system.rs`):

- **The price level is set by the money stock alone.** `price_index = money_total / baseline_money_total` per continent. Velocity and output are not in it. The exchange equation `π = Δm + Δv − Δy` therefore predicts the wrong inflation whenever output or velocity moves.
- **Every market price is pulled to `base_price × price_index`.** Supply and demand move a price around that anchor. They do not set its level. Cobweb and Phillips-curve models assume they do.
- **There is no policy rate and no credit creation** (full reserve, DEC-144). A Taylor rule has nothing to predict.

Kept from the textbook: the Leontief quantity and price models (the recipes are fixed-coefficient, exactly as Leontief assumes) and the Merton default distance (stage 2).

### 5.2 Notation

| Symbol | Meaning | Default |
|---|---|---|
| `a` | `price_adjust_rate` | 0.25 |
| `m` | `price_max_step` per turn | 0.15 |
| `κ` | `price_anchor_rate` | 0.02 |
| `σ` | `stock_pressure` | 0.25 |
| `A` | anchor = `base_price × price_index` | |
| `r` | price ratio `p / A` | |
| `D(r)` | weekly demand at ratio `r` (the engine's demand curve) | |
| `S` | weekly supply | |
| `M0` | `baseline_money_total` | 5,000,000 (fullscale 50,000,000) |
| `ρ` | `mint_rate_per_year` | 0.03 |
| `C` | coins the metal reserves can ever yield: gold × `coins_per_gold_unit` + silver × `coins_per_silver_unit` | 20,000,000 |

The price step is `p' = p + p·s + κ(A − p)`, with `s = clamp(a·π, ±m)` and pressure `π = (D − S − σ·stock) / (D + S + σ·stock)`.

### 5.3 F1: shortage premium

When demand exceeds supply, stock is zero and the price settles where the step is zero:

```
r* · (κ − clamp(a · π(r*), ±m)) = κ,   π(r) = (D(r) − S) / (D(r) + S)
```

One unknown per market cell. Solve by bisection.

Consequences
- **The market does not clear.** At `r*` demand still exceeds supply by `D(r*) − S`. This is permanent rationing, by rule.
- **Runaway threshold.** If the pressure stays above `κ / a` (0.08 at defaults) the price has no resting point. It climbs until the demand curve cuts demand (necessities stop at `necessity_choke`, 5 times the anchor).

### 5.4 F2: glut price and floor

When supply exceeds demand, stock builds until sales equal supply:

```
r* = max( D⁻¹(S),  κ / (κ + m) )
```

- `D⁻¹(S)` is the ratio at which demand equals supply. For constant elasticity `ε` it is `(D0 / S)^(1/ε)`.
- **Floor.** No price rests below `κ / (κ + m)` of its anchor (11.8% at defaults), whatever the glut.

### 5.5 F3: price level path under metal minting

Each year a share `ρ` of the remaining reserve is minted, so the reserve shrinks geometrically:

```
I(t) = 1 + (C / M0) · (1 − (1 − ρ)^t),     I(∞) = 1 + C / M0
```

`I` is the price index and `t` the year. This holds if all minted coin stays on the continent. Stage 2 measures the leak.

For the k% rule of project 4 (DEC-144) the formula becomes `I(t) = (1 + k)^t`. The formula sits behind a trait that mirrors the engine's `CurrencyModel`, so it changes with the model.

### 5.6 F4: liquidity ceiling

Because the anchor scales with money, the money stock measured in base prices never changes:

```
M / I = M0            (real balances are constant)
V_required = Y_base / M0
Y_max      = M0 · V_max
```

- `Y_base` is a year's transactions valued at base prices. Stage 1 reports the turnover multiplier (coins of gross turnover per coin of final consumption, from the Leontief model). `V_required` needs the population and is computed in stage 2.
- `V_max` is the highest velocity the payment cycle allows. Stage 2 estimates it from the statistics office's velocity table.
- **Meaning.** Minting cannot relieve a shortage of cash, because prices rise in step. Real growth must come from velocity. When `V_required` exceeds `V_max`, facilities stop for lack of cash.

This is a hypothesis until stage 2 confirms it. The lag of prices behind their anchor is short (F5), so it does not weaken the claim at year ends.

### 5.7 F5: adjustment speed

Added 2026-12-13. F1 gives where a price rests. F5 gives how fast it gets there. Near a resting ratio `r*` of 1 or more, with no stock carried over, the gap `x = r − r*` shrinks by a fixed factor each turn:

```
s* = κ · (1 − 1/r*)                         (the step at rest, from F1)
λ  = 1 + s* − κ − a·ε·(1 − (s*/a)²) / 2
x(t+1) = λ · x(t)
half-life      = ln 0.5 / ln λ
gap left       = λ^t
mean gap share = (1 − λ^T) / (T · (1 − λ))   (average over T turns)
```

- Checked against the float model of the price step on 2026-12-13: `λ` matched to 3 decimals at four resting points.
- **Meaning.** The anchor jumps once a year with the money stock. At the configured values a necessity (`ε` 0.6) closes half the gap in 6.9 weeks and keeps 0.6% of it after a year. A luxury (`ε` 1.5) needs 3.0 weeks. Year-end comparisons are therefore fair, and real balances (F4) are constant at year ends.
- The yearly mean lags more: a necessity's mean price over the year sits 20% of that year's jump below its resting point. In free mode (12% jump) that is about 2% of the price.
- Not covered: resting ratios below 1, where carried stock sets the pace, and a step at the clamp `m`.

### 5.8 F6: break-even price ratio

Added 2026-12-13. A facility that makes good `i` and buys its inputs at their anchor prices covers its costs only when its price ratio is at least

```
r_be(i) = (Σ_j a_ji · base_j + upkeep_i) / base_i + w
```

- `w` is the wage share of output value, measured in stage 2. Stage 1 reports `1 − r_be` at `w = 0` as the good's wage room.
- **Meaning.** Between the floor (F2) and `r_be` a good's makers lose money on every unit. A glut that rests there predicts which goods' facilities go bankrupt.
- A hypothesis until stage 2 compares the bankruptcy rate of goods below and above their break-even.

### 5.9 F7: net effect of aid inputs

Added 2026-12-13. An aid input raises a facility's output from `u` of the full amount to all of it (`u` is `facility_unaided_output`, 0.7, a placeholder the user will replace). More supply moves the price down the demand curve, so the gain is not `1/u`.

```
k              = 1 + s · (1/u − 1)        (supply factor; s = share of the good's supply made with aid)
price factor   = r*(x) / r*(x · k)        (x = measured demand ÷ supply; r* from F1 and F2)
sector revenue = k · price factor
aided facility's revenue against nobody aiding = (1/u) · price factor
```

Where the price clears (a glut), the price factor is `k^(−1/ε)`.

- **Meaning.** At `u` 0.7 and every facility aided, a necessity (`ε` 0.6) sells 43% more at a 45% lower price: sector revenue falls 21% before the aid is paid for. A luxury (`ε` 1.5) gains 13%, not 43%. From a balanced market the necessity still loses 13%, because without aid it would earn a shortage premium (F1).
- A single small facility (`s` near 0) gains `1/u` at an unchanged price, so each buys aid while all lose together. For a necessity, once 56% of supply is aided even the aided facilities earn less than if nobody aided.
- This holds for any `u` below 1 while aid works by raising output. Aid that cut costs or raised grade would not pass through the demand curve.
- Intermediate goods have no elasticity of their own. The tool uses the luxury value for them, so their figures are rough.
- A hypothesis until stage 2 measures the aided share and the profit of aided and unaided facilities per good.

### 5.10 Textbook formulas kept

- **L1, chain viability.** Input coefficients `A` per era from `recipes.csv`. The chain is viable only if the spectral radius of `A` is below 1 (Hawkins–Simon). **This is the only blocking check.**
- **L2, cost price.** `p = (I − Aᵀ)⁻¹ v`, with `v` the facility upkeep per unit in stage 1. Wages enter in stage 2 from the industry ledger. Compared with `base_price`. A good whose cost exceeds its base price is a warning.
- **L3, demand shock.** `Δx = (I − A)⁻¹ Δf`. Report only.
- **M1, default distance** (Merton). Later than stage 2 (section 6).

### 5.11 F8: does an aid pay

Added 2026-12-14 for the aid redesign (`2026-12-14-aid-redesign-design.md`). One number per recipe with an aid: the weekly gain of buying it over its weekly cost, at base prices.

- **Kind.** Quality when the recipe's first output is a necessity (class `necessity`: neither luxury nor semi, with household demand), else quantity.
- **Quantity aid.** `gain = (1 − u) × Σ q × p` over the output lines.
- **Quality aid.** `gain = g × Σ q_k × (p_{k+1} − p_k)` over the lines below Best whose next grade exists; `g` is the grade-up share (0.2).
- **Cost.** `Σ` aid quantity × base price. A recipe with several aids is noted; its cost is their sum.

A ratio at or under 1 means a calculating owner does not buy at base prices.

### 5.12 F9: how many owners buy

A share `c` of owners always buys (customary, 0.3), a share `k` buys only when the aid pays (calculating, 0.5), the rest never buys (frugal). The more producers buy, the less the aid earns, so the share settles where the gain meets the cost:

- Prices follow F1 and F2 by grade. Demand per grade is the recipe as written; supply is that quantity scaled by `u + (1 − u) s` (quantity aid), or with `g × s` of each line moved one grade up (quality aid). A grade the recipe does not make sells at its anchor.
- `s* = c + k` when the aid still pays there, `s* = c` when it does not pay even there, else the `s` in between where gain equals cost.
- With an aid subsidy the cost is `(1 − 0.5) ×` cost. Under an aid mandate everyone buys (`s = 1`).
- **Sector revenue** at `s*` against nobody buying: `Σ supply × price` over both. This is F7's question for the new design.

`fes-forecast check` prints, per era and kind, how many recipes pay, the mean resting share with and without the subsidy, the mean sector revenue and the recipes that do not pay; the CSV holds one `aid_choice` and one `aid_subsidy` row per recipe. The five numbers are the redesign's placeholders, held in the tool until the data files carry them.

**Not covered.** Every producer of a good is taken to use the same recipe; inputs keep their base price; the lowest-input cap on grades and the specialty share are left out.

### 5.13 F12: fresh and preserved shares

For the food groups of the seasons spec (`2026-12-15-seasons-manor-patronage-design.md`, F1 and F2): does preserved food keep a market when households eat fresh food first?

- Fresh output is what today's demand weights imply: `fresh weight + Σ preserved weight ÷ yield`, a week.
- **Quantities force the split.** Preserved food made must be preserved food wanted: `(52 × supply − L × σ × N ÷ v) × yield = 52 × N − L × σ × N`, with need `N`, season `L` weeks, fresh share `σ` in season and survival `v = (1 − spoil)^weeks` on the way to the table. `σ` is cut to 0…1; when it is cut, the fresh output the year needs differs from today's and is printed.
- **The price follows.** Households take the share `σ` at a retail gap `premium − (premium − 1) × σ` (F2 read backwards). With fresh food at its anchor at the source, preserved food sits at `1 ÷ (v × gap)` of its anchor.
- **Preserving pays** when the recipe can pay at least 1 for its fresh input at that price: `(outputs − other inputs − aids − upkeep) ÷ fresh input at anchor`, before wages.

`fes-forecast check` prints this per era and group for households 0 to 3 weeks from the source; the CSV holds `fresh_share` rows. The premium (1.5), the spoilage (produce 8%, meat 15%, fish 25% a week) and the season (produce 16 weeks) are the spec's placeholders, held in the tool.

**Not covered.** One market with every household at the same distance; home output; wages; the offer and storage rules; a preserving recipe's second fresh input (canned food's meat is a cost here).

### 5.14 F15: years to a privilege

Standing follows `(standing + gain) × keep` each year (seasons spec P2), so a steady gain rests at `gain × keep ÷ (1 − keep)`, nine times the gain at `keep` 0.9. The tool prints, per privilege, the yearly gain that just holds its threshold, what that is in tax, jobs or gifts, and the years from zero at a gain of 50, 100 and 200.

## 6. What gets built

### Stage 1: static check (after approval)

`fes-forecast check --data <dir> [--era <n>] [--csv <file>]`

- Reads the data directory. Runs L1, L2, F1 to F4 at the configured values.
- Prints a text report. Writes `forecast_static.csv` (one row per good and era: cost, base price, margin, floor ratio, runaway flag. One row per continent and year: predicted price index).
- Exit code 1 only when L1 fails. Warnings never change the exit code.
- Runs in CI (`engine.yml`) for `data/free` and `data/fullscale`, and in `Tools/pre-commit.sh` when a file under `data/` is staged.

### Stage 2: predicted against actual (after Plan 3)

`fes-forecast compare --data <dir> --actuals <file> --csv <file>`

- A probe test in `fes-sim` runs seeds 623546, 875438 and 73057 for 10 years and writes what it measured to an actuals file. `compare` reads that file, so `fes-forecast` still does not depend on `fes-sim`.
- `compare` writes `forecast_vs_actual.csv` with columns `seed, year, scope, metric, key, predicted, actual, error_pct`.
- Metrics: price index (F3), coin in circulation against coin issued, price ratio and unmet demand per good (F1, F2), the price floor, velocity against `V_required` (F4), and the correlation between cash tightness and the bankruptcy rate.
- The measured wage share enters the cost prices of L2.
- Added 2026-12-13: the slowest-adjusting good (F5), and per good the break-even ratio beside the measured price ratio with the bankruptcy rate of goods below and above it (F6). The probe also measures facilities and bankruptcies per good.
- Added 2026-12-13: per good the aid's predicted price factor and sector revenue factor (F7) beside the measured aided share and the mean profit of aided and unaided facilities.
- The probe is run by hand, like `economy_health`. `compare` can be built before Plan 3 lands. The probe cannot.
- Left for later: output by industry (L3) and the Merton default distance (M1). M1 needs a series of each firm's asset value, which the engine does not keep.

## 7. What the formulas already say

Computed at the configured values on 2026-12-12. The price formulas were checked against a float model of the price step. They are not yet checked against a full run.

| Finding | Value |
|---|---|
| Free mode, first-year money growth from minting | 12% (fullscale: 1.2%) |
| Free mode, price level after 30 years | 3.4 times (ceiling 5 times). Fullscale: 1.24 times (ceiling 1.4) |
| Lowest resting price of any good | 11.8% of its anchor |
| Pressure beyond which a price runs away | 8% |
| Demand 50% above supply, elasticity 1 | price 1.43 times the anchor, 5% of demand still unmet |
| Half of a price gap closes in (necessity, luxury) | 6.9 weeks, 3.0 weeks |
| Price gap left a year after the anchor jumps (necessity) | 0.6% |
| Every maker of a necessity buys aid (output +43%) | price −45%, sector revenue −21% |
| The same for a luxury | price −21%, sector revenue +13% |
| Demand 3 times supply, elasticity 0.3 | price 23 times the anchor, so the necessity choke (5 times) stops it first |

The free-mode figure assumes all minted coin circulates. If the first stage-1 report confirms 12%, the free mode's coin supply and reserves are far out of proportion to the fullscale ones.

## 8. Left to the builder

- How goods with several producing recipes enter `A` (proposal: one matrix per era using the cheapest recipe, and a list of the recipes left out).
- Whether `aid` inputs count in `A` (proposal: two variants, with and without).
- The eigenvalue method (power iteration is enough for a non-negative matrix).
- The exact text report layout.

## 9. Order of work

1. Crate, data loading, L1 with the blocking exit code, CI and pre-commit hooks.
2. L2 and L3 with the CSV.
3. F1 to F4 with tests against a float model of the price step.
4. Stage 2 after Plan 3 lands.
