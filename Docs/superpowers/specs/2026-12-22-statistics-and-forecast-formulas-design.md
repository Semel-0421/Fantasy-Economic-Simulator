# Statistics and forecast formulas after M2 · design

Corrected 2026-12-24 by C1 to C18 of the statistics history plan.

Status: **approved by the user, 2026-12-22**; the user checks the formulas again later, so a formula found wrong then is corrected without a new approval. Written on `claude/plan4a-impl` at 49ee4eed (banks, coinage, precious metals, unified stock market and aid joined). This document is the catalogue of formulas; building them is a later package. It replaces nothing that is approved: the statistics office design of 2026-12-08, the formula checks of 2026-12-12 and the user's workbook standard (annual statements, industry ledger, supply and use, Leontief, Laspeyres CPI with the year-2 basket, double deflation, bottleneck log, zero-residual SFC, Benchmark sheet) stay as they are, and their definitions and column names are reused here.

Policy goal: the Friedman monetarist line. Money, velocity and prices are the centre of the macro tables, and expectations are adaptive.

## 1. Three rules for every formula

1. **Only series the engine records.** Section 3 lists what exists and section 4 what must be recorded anew. No formula may read a value that is not in one of the two.
2. **Class G or class D.**
   - **G (game):** the result feeds a decision of an NPC, a price, a rate or a saved value. It is computed in the engine with integers and the fixed-point type `Fx` (Q47.16), i128 for sums, and gives the same bits on every machine.
   - A statistic of section 6 that section 8a gives to NPCs is class G for that use: the published figure is computed in the engine and saved with the publication. The rest of section 6 is class D.
   - **D (display):** the result is only shown (statistics office tables, newspaper, charts, the player's analysis screen). It may be computed with `f64` in the view layer or the client. A D value is never read back by a system and never saved.
   Logarithms, roots, exponentials and the normal distribution are allowed in both classes. In class G they come from the integer helpers of section 5.
3. **One unit of account, the silver piece.** **[User 2026-12-22]** The engine counts money in the minor unit: 1 gold piece = 100 silver pieces, and every price, wage, balance and rate base is a whole number of silver pieces. The purpose is accuracy: a cheap good no longer jumps by a third when its price moves by one. Every money value in this document is in silver pieces, written `u`; the screen shows gold and silver. The move itself is section 12.

Periods: week `t` (52 a year), quarter `q` (13 weeks), year `y`. Scopes are those of the office: world, continent, nation, region. Rates are in permille unless stated.

## 2. What is already computed (kept)

| Formula | Where |
|---|---|
| Money price index `I = money_total / baseline`; exchange rate `e = mean(I) / I_own`, the value of one own coin (it rises when the own price level falls) | `economy/currency.rs` `update_rates` |
| Basket CPI, Laspeyres, first-quarter household basket and year-2 market basket, base 10000 | `stats/price_index.rs` |
| Published inflation `π = I_y / I_{y-1} − 1`, published at the new year with no lag (office tables lag 2 weeks) | `finance_system.rs` `publish` |
| Sector cash and financial accounts, zero-residual SFC, bond reconciliation | `stats/cash_tables.rs`, `stats/bond_evidence.rs` |
| Employment rate, population weighted | `stats/regional.rs` |
| Share fundamental × continent premium; premium by momentum, net credit and reversion | `agents/asset_prices.rs`, `asset_markets.rs` |
| NPC expectations: demand forecast per quarter, after-tax expected profit over one quarter, expected raid loss, migration | `agents/demand_forecast.rs`, `intermediation/expected_profit.rs` |
| Long-run activity as an exponential average of deflated spending | `agents/labor_market.rs` |

Missing against the approved statistics office design: **GDP and velocity.** They are S1 to S5 below.

## 3. Series that exist

- Journal flows by (payer sector, payee sector, kind), goods flows by (good category, sector, sector), holding value only and no quantity: 4 quarters and 10 years, per scope. H6 and H8 need quantity and value by good, which the quarter fold adds.
- Production accounts: quantity, local value and value converted at the exchange rate to reference coins (not a constant-price value) for 18 classes (output, inputs, aid, haul, transport, home output, subsidies) by (posting region or a higher node, industry, good-grade). Region is the finest scope.
- Price evidence: sums of end-of-week quotes and of settled demand per (outlet, good-grade), 4 quarters and 10 years; deliveries.
- Regional totals: coins held, population, employed person-quarters, per scope; coins issued per continent and the world only.
- Bond, deposit and loan registers (opening, issued, redeemed, written off, interest, closing), term deposits, fund units, custody, guarantees.
- Company statements (balance, income, cash flow) for groups with shares, bonds or write-offs; build-cost vintages per facility; inventory at cost.
- Finance records per nation, quarterly, 20 kept: total, cash, reserve, deposits, lent, term deposits, fund value, bank capital, price index; loan and lender rates.
- Stock market: premium, expectation, debt, phase, leverage, credit growth, short interest per continent; share fundamental on demand.
- Households: population, income per head, necessities wanted and met, cash, spent, saved in the year, quintile cash.
- Market cell: price, previous price, stock, supply, demand.

## 4. New recorded history (class G state, saved)

| Id | Series | Kept | Why |
|---|---|---|---|
| H1 | Per market cell: exponential mean `m` and exponential variance `v` (around `m`) of the weekly log price change (two `Fx`), and the count of observed weeks, capped at 52. A cell is updated only on its level's price step, every 1, 2 or 4 weeks, and the step's change is scaled to weeks | running | Volatility and trend without a 52-week ring per cell |
| H2 | Per listing: quarter-end share price; per continent: share index | 20 quarters | Returns, beta, P/E history |
| H3 | Per bond issuer: the quarter-end accrual rate (the config rate, plus the nation's spread for a state bond) and its spread over the lowest rate of the continent. It is not a market yield: there is no bond price | 20 quarters | Credit view, yield curve |
| H4 | Per scope, region at the finest: wage bill (kinds `Wage`, `WeeklyWage`, `Upkeep`, `SurplusLevy`) and employed person-quarters, both already recorded, joined as a wage rate by a read function; no new state | 4 q + 10 y | Real wage, labour share |
| H5 | Per (region, industry): capacity weeks, run weeks, and idle weeks by reason: missing input, unprofitable (an input is missing and the guard `input_cost >= output_value` withheld the bid), no cash, no demand (no room or a plan of zero), blocked (a block on the business or an empty mine). There is no labour reason: production has no labour input | 4 q + 10 y | The workbook's bottleneck log; utilisation |
| H6 | Per (scope, good), quarterly: exponential means of log quantity sold and of log price, their covariance and the variance of log price (four `Fx`); plus the exponential mean and variance of weekly units sold (two more), which give F12's weekly demand `d` and its standard deviation `σ_d` | running | Demand elasticity, safety stock |
| H8 | Per (scope, good): units and value sold by seller group in the period, added to the quarter fold | 4 q + 10 y | Market shares |
| H9 | Per scope: exponential means, covariance and variance of the yearly change of unemployment and of the activity gap | running | Okun coefficient |
| H7 | Per scope: yearly input coefficient matrix by industry, built by a read function from the yearly production accounts; no new state | 10 y | Leontief tables |

In every exponential update of this document `λ` is the weight of the old value: `x̄_t = λ·x̄_{t−1} + (1 − λ)·x_t`. Memory of H1, H6 and H9 is fixed per cell and does not grow with time. H2, H3 are rings of 20. The new state (H4 and H7 add none) goes into the statistics save section, or into records that already live there, with a version step. The section is outside the world hash, so no hash moves; a save or step file of the version before is refused, so those committed fixtures are re-recorded at the M3 join.

## 5. Integer math helpers (new module `fes-core/src/fxmath.rs`)

`log2` and `sqrt` exist as private functions in `economy/pricing/demand.rs`; they move here and become public.

| Helper | Method | Error bound to test |
|---|---|---|
| `isqrt(u128) -> u64`, `Fx::sqrt` | Newton, exact floor | exact |
| `Fx::ln`, `Fx::log2` | leading-zero count + 64-entry table + linear step | ≤ 2⁻¹² |
| `Fx::exp` | range reduction by ln 2 + table + cubic | ≤ 2⁻¹² relative |
| `Fx::pow(x, y) = exp(y·ln x)`; `Fx::powi` by squaring | | as above |
| `normal_cdf(z)` | table of 256 points on [0, 4], linear, symmetric | ≤ 10⁻⁴ |
| `ew_update(mean, var, x, λ)` | exponential mean and variance in one step | exact in Fx |

Tests are mechanical: each helper against an `f64` reference on seeded random inputs within its bound, monotone where the function is monotone, no panic and no overflow on the whole input range.

## 6. Statistics formulas

Class D, except the figures section 8a hands to NPCs (S5, S11, S12, S13, S18 and the forecasts built on them), which are class G as published. `P` is the CPI of the scope (year-2 basket) unless a formula names the GDP deflator; `ref` is the reference price.

### Output and income
- **S1 GDP by production.** `GVA_j = output_j − intermediate_j` per industry from the production accounts (facilities and transport, as in the workbook); `GDP_prod = Σ_j GVA_j`, output minus intermediate at market prices as posted: the luxury tax is inside output and the product subsidy is not, and taxes and subsidies are memo lines. Consigned goods are not added: `ConsignedOutput` repeats units already in facility output and serves as a comparator only. Trade, commission, storage and insurance have no output row, so their value added is absent, and freight a merchant pays is transport output with no user row: GDP is too low by the trade margin and too high by that freight (accepted for now, lead 2026-12-22).
- **S2 Real GDP by double deflation.** `GVA_j^real = output_j^ref − intermediate_j^ref`, where a `ref` value is quantity × the reference price of the good (not the converted value of the production accounts); taxes and subsidies are not added. **GDP deflator** `= GDP_nominal / GDP_real`, both with the same coverage.
- **S3 GDP by expenditure.** `C + G + I + ΔInv + X − M`: household purchases, state purchases and public wages, construction and facility founding, change of stocks at cost, goods leaving and entering the scope (freight and deliveries). Not built from the goods lanes, which hold value by category only: no final-use quantity, no cost of goods sold, no stock by nation or region, no split of the home surplus between eaten and spoiled. It is a later package of its own, with those records **[User 12-23]**.
- **S4 GDP by income.** `wages + dividends + retained profit and distribution margin`. Wages and dividends are recorded; retained profit is not (a filed statement has no profit line), so the last is one closing line, the residual, where DEC-142 and the user's workbook have two. It is reported, and neither bounded nor tested as an identity.
- **S5 Money and velocity.** `M0` = coin supply, counted by currency, for continents and the world only (nations and regions have none; M1, M2 and velocity are still published there). `M1` = coins held outside banks + demand deposits, counted at the seat of the account, at face; `M2 = M1` + term deposits + fund units at value. On a continent and the world `M0 − M1 = bank_own + overdrawn` (the banks' own coins, and the negative balances, which are no money). The means come from a new weekly record of the money aggregates per scope, since the finance records are quarter-end points that add demand, term and fund coins together. `V = GDP_nominal / mean(M1)`; Cambridge `k = 1 / V`. **Quantity check** `Δln M + Δln V = Δln P + Δln Y` with `M = mean(M1)`, `P` the GDP deflator and `Y` real GDP; then the residual is rounding only. The same line with the CPI in place of the deflator is shown beside it, and its residual is the gap between the two price measures.
- **S6 Real balances and real interest.** `m = M1 / P`; Fisher: `1 + r = (1 + i) / (1 + π)`, with `i` the loan rate and also the bond accrual rate (H3).

### Prices
- **S7 Index family.** Laspeyres (kept, the official one), Paasche `Σp₁q₁ / Σp₀q₁`, Fisher `√(L·P)`, and the Jevons geometric mean inside one good across outlets. Published inflation stays on the money index; the basket indices are shown beside it with the gap `I_money − CPI`.
- **S8 Dispersion.** Coefficient of variation of one good's price across outlets of a scope; the law-of-one-price gap of two markets against the carriage and tariff between them.

### Labour and households
- **S9 Labour.** Wage rate `W = wage bill / employed`; real wage `W / P`; labour share `wages / GDP`; productivity `GDP_real / employed`; unemployment `1 − employment rate`.
- **S10 Households.** Saving rate `saved / income`; Engel share `necessity spending / spending`; needs met `met / wanted`; **Gini** from the five quintile shares `s_k` of cash, `k = 1` the poorest: `G = 1 − Σ_k s_k (2(5 − k) + 1) / 5`.

### Firms and industries
- **S11 Industry ledger.** Margin `(output − inputs − wages) / output`; return on assets, return on equity, debt to equity, interest cover `operating profit / interest`, current ratio, stock turnover `cost of goods sold / mean stock`, days of stock `52·7 / turnover` from the statements.
- **S12 Supply and use, Leontief.** Input coefficients `a_ij = input_ij^ref / output_j^ref`, the use of industry i's goods by industry j per unit of j's output (H7). Viability by Hawkins–Simon (formula check L1). Inverse `L = (I − A)⁻¹` by the series `I + A + A² + …` stopped when the largest term is under 1 permille. Output multiplier `Σ_i L_ij`; employment multiplier with labour coefficients; cost prices `p = (I − Aᵀ)⁻¹ v` (L2); demand push `Δx = L Δf` (L3).
- **S13 Bottleneck log.** Utilisation `run weeks / capacity weeks`; idle shares by reason (H5).
- **S14 Market power.** Herfindahl `HHI = Σ share_g²` over seller groups of a good in a scope (H8); Lerner `(p − mc) / p` with `mc` the unit input and wage cost.

### Government, banks, outside
- **S15 State.** Balance and primary balance over GDP; debt over GDP; interest over receipts; tariff share of receipts; debt path `Δb = (r − g)·b − primary balance` (r real rate, g real growth).
- **S16 Banks.** Full-reserve check `custody = deposits + claims`; loans over deposits; write-offs over loans; spread `loan rate − deposit rate`; capital over loans; custody share (4c, when built).
- **S17 Outside.** Trade balance; openness `(X + M) / GDP`; terms of trade `export index / import index`; with the engine's `e` (value of one own coin; `P*` the mean price level of the others): real exchange rate `e · P / P*`, which is 1 at parity; purchasing-power gap `e − P* / P`.
- **S18 Stock market.** Price to earnings, price to book, dividend yield, market value, the continent index as a chained value-weighted Laspeyres index of H2, premium, leverage, short interest (kept).

## 7. Forecast formulas

**[User 2026-12-22] The purpose of the statistics office:** its official figures are public. NPCs use them for their decisions, the player sees the same figures at the same time, and so the player can foresee how NPCs will move and use it. From this follow three rules.

1. **One source.** An NPC decision that uses a statistic or a forecast reads the figure the office has published (with the office's lag of 2 weeks), never a hidden current value. What the engine already lets an agent know directly (its own books, the prices of the market it stands in, its known quotes) stays as it is.
2. **Same figure, same time.** Every published figure and every forecast built from published figures is on the player's screens in the turn it is published. A forecast an NPC uses is therefore class G: computed in the engine from published figures, saved, and shown unchanged.
3. **Stated rules.** For each decision use this document names the figure, the rule and the agents that follow it, so that the screen can say "merchants weigh a trip by F14". The numbers of the rule are balancing values.

Each forecast below is published (information use). Its **decision use**, where one is proposed, is listed in section 8a; each decision use changes how NPCs behave and is built and reviewed as its own step.

- **F1 Expected price, adaptive.** In logs: the expected weekly drift is H1's mean, `m_t = λ·m_{t−1} + (1 − λ)·Δln p_t`; the forecast `h` weeks ahead is `ln p_t + h·m_t`, shown with a band of `±2σ√h`.
- **F2 Volatility.** `v_t = λ·v_{t−1} + (1 − λ)·(Δln p_t − m_t)²`, `σ = √v` (H1); yearly `σ√52`.
- **F3 Demand elasticity.** `ε = cov(ln q, ln p) / var(ln p)` from H6; revenue rises with price when `|ε| < 1`.
- **F4 Inflation outlook, monetarist.** `π^e = (μ − g) + Δv^e`, with `μ` money growth over the last year, `g` the trend of real GDP growth (exponential mean) and `Δv^e` the exponential mean of velocity change; shown beside the adaptive `π^e_{y+1} = λ·π^e_y + (1 − λ)·π_y`. Under the fixed `k` rule `μ = k`, so the outlook is `k − g + Δv^e`.
- **F5 Permanent income (Friedman).** `Y^p_t = Y^p_{t−1} + θ·(Y_t − Y^p_{t−1})`; planned consumption `= c·Y^p`; transitory income `Y − Y^p` is saved.
- **F6 Money demand (Cagan).** `ln(M / P) = α − β·π^e`: flight from money as expected inflation rises; the base for hoarding and for the fall of coin credibility in 4c.
- **F7 Bonds.** Price `B = Σ_{k=1..n} c / (1 + y)^k + F / (1 + y)^n`; yield to maturity by bisection in `Fx`; duration `D = Σ k·PV_k / B`; spread over the best issuer of the continent; expected loss `PD × (1 − recovery)`.
- **F8 Default distance (Merton, formula check M1).** `z = (ln(A / D) + (μ_A − σ_A²/2)·T) / (σ_A·√T)`, `PD = N(−z)`, with assets `A` and debt `D` from the statements, `μ_A` the return on assets of S11, and `σ_A ≈ σ_E · E / (E + D)` where `σ_E` is the yearly volatility of the share (the standard deviation of quarterly returns from H2, times 2) and `E` its market value. An issuer without listed shares takes the `σ_A` of its industry's listed groups, or has no figure.
- **F9 Shares.** Gordon `P = D₁ / (r − g)` when `r > g`; earnings yield; **beta** `cov(r_i, r_m) / var(r_m)` on quarterly returns (H2); required return `r = r_f + β·(r_m − r_f)`. Shown against the engine's fundamental × premium.
- **F10 Cost of carry and forward price.** `F = S·exp((r + s − y)·T)`: interest `r`, storage and spoilage `s`, convenience `y`, all per week, `T` in weeks (a yearly rate is divided by 52). The fair price of a delivery request or a forward contract of `T` weeks.
- **F11 Option value (Black–Scholes, Black-76).** `C = S·N(d₁) − K·e^{−rT}·N(d₂)`, `d₁ = (ln(S/K) + (r + σ²/2)T) / (σ√T)`, `d₂ = d₁ − σ√T`; on a forward `C = e^{−rT}(F·N(d₁') − K·N(d₂'))` with `d₁' = (ln(F/K) + σ²T/2) / (σ√T)`, `d₂' = d₁' − σ√T`. Rates and `σ` on one time basis. The game has no option contract today. Uses that exist: the fair fee of a bank guarantee, the fair premium of cargo insurance (a put on the cargo), the value of a pre-emption right. Shown as a reference price only.
- **F12 Stock keeping.** Order quantity `Q = √(2·D·S / H)` (D demand per year, S cost of one order or trip, H cost of holding one unit a year); safety stock `z·σ_d·√L` with `σ_d` the standard deviation of weekly sales (H6) and `L` the lead time in weeks; reorder point `d·L + safety stock`.
- **F13 Produce or stop.** Produce while `p ≥ mc`; stop while `p < average variable cost` (the engine's guard `input_cost >= output_value` is this rule); break-even quantity `fixed cost / (p − variable cost per unit)`.
- **F14 Trade under risk.** Expected trip profit `(E[p_dest] − p_src − carriage − tariff)·q − expected raid loss`; certainty equivalent `μ − ½·A·s²`, where `s = p_dest·q·σ·√h` is the money risk of the load: `σ` from F2 at the destination, `h` the weeks of the trip.
- **F15 Exchange rate.** With the engine's `e` (value of one own coin): purchasing power `e^e = P* / P` (times trust in 4c); interest parity `Δe^e = i* − i` (the own coin is expected to lose value when its interest is higher).
- **F16 Activity gap.** Gap `ln Y − trend` with the exponential trend; Okun: unemployment change against the gap, coefficient `cov / var` from H9.
- **F17 Carried over from the formula checks of 12-12.** F1 shortage premium, F2 glut floor `κ / (κ + m)`, F5 adjustment half-life, F6 break-even price ratio, F7 to F9 aid. **F3 (price path under metal minting) and F4 (liquidity ceiling `M / I = M₀`) predate the money redesign and are re-derived under the fixed `k` rule before use.**

## 8. Where each result is used

| Place | Formulas |
|---|---|
| Statistics office tables (quarterly, yearly, lag 2 weeks) | S1 to S6, S9, S10, S12, S13, S15 to S17 |
| Newspaper | inflation outlook F4, the gap `I_money − CPI`, S18, S13 headline reasons |
| Player's analysis screen (Steam UI stage) | S7, S8, S11, S14, F1 to F3, F7 to F14 |
| Company filings | S11 ratios, F8 |
| NPC decisions | section 8a |

### 8a. Decision uses (class G, from published figures)

| Agents | Figure | Rule (replaces or adds to) |
|---|---|---|
| Merchants | F1, F2, F14 | A trip is weighed by its certainty equivalent instead of the plain expected profit of one quarter; the destination price is the published forecast where the merchant holds no fresher quote of its own |
| Wholesale dealers, facilities | F12, F3 | Stock target = reorder point; order size = `Q`; a dealer's bid falls as the published elasticity says a glut is near |
| Facilities, investors | S13, S11, S12 | A new facility or a change of use prefers the industry whose published idle reason is "no demand" least and whose margin is highest; input shortage named by the bottleneck log raises the bid for that input |
| Households | F5, F4 | Planned spending follows permanent income; expected inflation from the published outlook moves the split between coin and goods (with F6, the base of hoarding in 4c) |
| Bond and bill buyers, banks | F7, F8, section 13 | Yield asked = base rate + the option spread of section 13 (which already holds the expected loss; where no option figure exists, base rate + F7's expected loss instead); discount and advance on a secured bill from the volatility of the pledged good |
| Share buyers | S18, F9 | The fundamental stays the engine's; the published earnings yield against the bond rate (H3) moves the money put into shares (it adds to the premium rule, it does not replace it) |
| The state, the mint | S5, F4 | Unchanged: the fixed `k` rule needs no forecast. The figures are published so the player can check the rule is kept |

Order of building: merchants, then dealers and facilities, then finance, then households (the widest effect, last).

## 9. Checks (mechanical only)

- Identities: GDP by production and by income agree at world scope (income closes with the residual line of S4, so this proves only that the postings add up; expenditure joins with its own package); the quantity check residual is within rounding; SFC residual 0 (kept); Fisher index lies between Laspeyres and Paasche; shares of idle reasons sum to 1000 permille; `HHI ≤ 1000000`.
- Helpers: section 5 bounds.
- Determinism: every class G value is equal after save and load and across two runs with one seed. No class D value appears in a save.
- No recorded number is pinned.

## 10. Build order (later package, after this document is approved)

1. `fxmath` helpers and their tests.
2. H1 to H9 recording and the save step.
3. S1 to S6 (closes the gap of the statistics office design), then S7 to S18 as views.
4. F1 to F17 as views.
5. Decision uses, one by one, each with its own approval.

## 11. Open questions for the user

- **Q1 Unit of account: decided.** **[User 2026-12-22]** The engine counts in silver pieces at 1:100 (section 1 rule 3, section 12). What stays open is only the timing and the coin names of section 12.
- **Q2 Decision uses: decided in principle.** **[User 2026-12-22]** NPCs use the office's published figures and the player sees the same (section 7 rules, section 8a). Open: the user's word on the table of 8a, row by row, when each step is built.
- **Q3 History length.** 20 quarters for H2 and H3 (matches the finance records). Longer costs save size.
- **Q4 Black–Scholes: checked for bills, bonds and shares in section 13** **[User 2026-12-22 asked for the check]**. Open: approval of the uses proposed there; new option or forward contracts remain a later design.

## 12. The move to silver pieces (its own package)

Decided by the user on 2026-12-22; the details below are the lead's proposal.

- **What changes.** One constant `money.minor_per_major = 100`. Every money value in the data and the config is multiplied by 100: base prices of goods, wages, building and plot costs, fees, tolls per unit, start cash, reserve targets, mint pars (`coinage.coins_per_solith` 100 becomes 10000, `coins_per_argen` 80 becomes 8000), thresholds in coins. Rates in permille, quantities and ratios do not change.
- **What must be checked.** Every product of two money values and every `money × quantity` sum for overflow with values 100 times larger (i64 holds it; the sites that already use i128 stay); every literal coin amount in code (minimum fees of 1, rounding floors, `max(1, …)`): a floor of one coin becomes a floor of one silver piece and is 100 times weaker, so each is decided one by one; views and the web types, which show `gold.silver`.
- **Saves.** A save version step multiplies stored money by 100 on load, or old saves are refused. Proposal: refuse, since fixtures are re-recorded at M3 anyway.
- **Relation to coinage.** The coin metals solith and argen stay two metals that strike the same unit of account (4b, 4m); "gold piece" and "silver piece" are the names of the major and minor unit of account, not of the two metals. The names shown to the player are an open point.
- **Timing (proposal).** Designed now, built once at the M3 join before the balancing pass, in the same step that re-records the fixtures: every recorded number changes anyway, and doing it earlier would collide with lane C and the trails work. Until then this document's formulas are unit-free.

## 13. Black–Scholes on the instruments the game already has

The user asked (2026-12-22) whether the option formula can serve the existing bill trade, bonds and shares. It can, in the structural form of Merton (1974): each of the three is an option on an asset whose value and volatility the engine can state. No new contract is needed.

Notation: `C(S, K, σ, T, r)` and `P(S, K, σ, T, r)` are the call and put of F11; `T` in years, `σ` yearly (weekly `σ` of H1 times `√52`, quarterly `σ` of H2 times 2). For goods that spoil or cost storage the put is taken on the forward of F10 (Black-76), not on the spot price, or it comes out too small.

| Instrument | Option reading | Inputs | What it gives | Fit |
|---|---|---|---|---|
| **Secured bill** (discounted against pledged goods; wholesaler design section 4, banking L4) | The lender holds the face and is short a put on the pledged goods: if they are worth less than the face at the due date, it bears the gap | `S` = pledged quantity × price, `K` = face, `σ` of the good from H1, `T` = weeks to due / 52 | Upper bound of the fair discount = time value + `P(S, K)`: exact when the lender can claim only the pledge. Where the borrower stays liable beyond the pledge (the usual bill), the loss needs both a default and a shortfall, so the charge is `PD × P(S, K)` with `PD` from F8 or the lender's own write-off rate. Advance limit: the largest face with `P / K` under a set loss share, in place of the flat 50% cap. A grain bill and a jewellery bill then get different terms | **Good.** One asset, a short term, volatility is recorded per cell |
| **Guaranteed bill** (banking G6) | The guarantor is short the same put | as above with the borrower's goods or assets | Fair guarantee fee = `P` | Good |
| **Price cover** (a product of the private banks, 4a) | It is a put on a good sold to its holder | `S` price now, `K` covered price, `σ` from H1 | Fair premium = `P(S, K)` | **Good**, the most direct use |
| **Cargo insurance** | A put on the load, plus the raid risk, which is not a price risk | `σ` from H1, raid loss from the engine's own expected raid loss | Premium = `P` + expected raid loss | Fair; the raid part stays the engine's rule |
| **Company bond, bank loan to a group** | Risky debt = safe debt − put on the group's assets | `A` assets, `D` face of all debt, `σ_A` as in F8, `T` to maturity | Value `B = D·e^{−rT} − P(A, D)`; spread `= −ln(B / D) / T − r`; default chance `N(−d₂)` | **Fair.** Needs listed shares or an industry `σ_A`; statements are quarterly |
| **State bond** | **[User 2026-12-22]** Not an option. A state bond is part of the nation's expected tax receipts drawn forward, and the state is built so that it cannot break the rule (`2026-12-22-state-bond-tax-anticipation-design.md`) | expected tax receipts, yearly debt service | Price = coupons and face discounted at the bond's rate; published **tax cover** = pledged share of expected receipts ÷ yearly service | **No option formula** |
| **Share** | A call on the group's assets with strike = its debt | `A`, `D`, `σ_A`, `T` = mean maturity of the debt | `E = C(A, D)`: never below zero and never below net assets `A − D·e^{−rT}`; the gap over net assets is large only for a group near its debt. Shown beside the engine's fundamental (facility value + years of earnings + money − loans), which is a different measure. **Not used as a price floor:** `σ_A` is itself taken from the share price, so that would be circular | **Display only** |
| **Margin loan on shares, short position** | The lender is short a put on the shares pledged (a call for a short) | `S` shares × price, `K` loan, `σ_E` from H2 | The advance a private lender can give at a set loss share; the call level of a margin loan. The state still sets no ratio (stock market K2): this is each lender's own sum | Good |
| **Pre-emption right** (mine and mint, 4m) | A call on the metal at the agreed price | `σ` of the metal from H1 | Fair value of the right | Fair |

**Limits, stated on the screen where a figure is shown.**
- The formula assumes prices move in small steps with a steady volatility. Game prices are reset weekly and can jump (crop failure, a debasement). The result is a fair-value guide, not a price the market enforces: there is no arbitrage in the game that would pull prices to it.
- It needs the recorded volatility (H1, H2). A cell with fewer than 13 observed weeks shows no figure.
- `r` is the lender's own rate for the term. Under full reserve there is no risk-free lending by the state, so the best issuer's yield of the continent stands in.
- As a class G input (the bond and bill row of 8a) it is computed with the integer helpers of section 5 once a quarter per instrument, from published figures.

**Proposed uses, in order.** (1) Price cover premium and secured-bill discount and advance: they replace flat numbers with a rule the player can read and beat. (2) Guarantee fee and margin advance. (3) Bond spread, after H2 has four quarters of history; the share figure is shown only. State bonds are left out.
