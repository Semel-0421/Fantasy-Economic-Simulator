# Aid redesign: one aid per product, quality and quantity kinds, owner habits, state policy

Date: 2026-12-14. Status: draft for the user's review. Korean copy: `2026-12-14-aid-redesign-design.ko.md`.
First of three specs from `Docs/superpowers/notes/2026-12-14-aid-season-land-works/findings.ko.md`.
The other two (seasonal harvest and storage; fief competition) are not covered here.

## 1. Why

An aid (recipe role `aid`, DEC-081) is a tool a facility buys each week; without it output is 70%.
Three problems were found.

- **Necessities lose when everyone buys.** Demand for a necessity is inelastic (0.6), so 43% more
  supply lowers the price more than it raises the volume. Formula F7 predicts sector revenue 13 to
  21% lower for low and mid grades. Nothing has been measured in a simulation run yet.
- **Facilities buy without looking at profit.** `try_aids` buys whenever the aid is in stock and the
  cash is there. `aids_are_worth_it` only limits bidding when the aid is short, and it compares the
  aid with the whole output, not with the 30% the aid adds. At anchor prices 10 or 11 recipes lose
  money on every aided week (`produce_farm`, `pickler`, `porridge_kitchen`, `clay_pit` and others).
- **Recipes carry up to three aids.** 72 of 235 recipes have two or three, all bought or none.
  The era 2 kit (hand tools and mill gear, 270 coins) costs more than the era 3 kit (205).

## 2. Goals

- One aid per product. This is a rule of the data, checked at load.
- An aid on a necessity raises the grade; an aid on anything else adds volume.
- Who buys is a result, not a constant: owners differ in habit, and a nation can push.
- Build in three stages that each stand and can be measured alone.

Non-goals: seasons, storage loss, land quality, reclamation, sluices, granaries, policy made by a
lord for a fief, the player's choice screen, any change to the elasticity 0.6 (measurement first).

Anti-goals: a second aid line per recipe; a per-facility habit; a rule that needs a new save
column per facility.

## 3. Approaches

1. **Data only.** One aid per recipe, seed and barrels become inputs. Cheap, but the treadmill and
   blind buying stay.
2. **1 plus kinds plus a profit test.** Solves both problems. Every owner behaves alike, so the
   aided share is the same everywhere and no policy exists.
3. **2 plus owner habits plus two state policies.** What the user asked for. **Chosen** (user,
   2026-12-14), built in the order 1, 2, 3 so work can stop after stage 2 if time runs out.

## 4. Decided by the user

- A product has one aid only.
- A necessity's aid is a quality aid; the others are quantity aids. The kind is fixed per product.
- Seed is a required input, not an aid.
- The operator chooses whether to buy, by disposition. The choice is only buy or not.
- A fief or a nation can make operators buy by policy.
- Scope is approach 3.
- A quality aid raises the grade when it is used; the recipe as written is the unaided state.

## 5. Design

### 5.1 Stage 1: data

`data/free/recipes.csv` and `data/fullscale/recipes.csv`:

- Seed lines (`grain` in `grain_farm_e1..e4`, `produce` in `produce_farm_e1..e4`) change role
  `aid` to `in`.
- `barrels` lines (12 recipes) change role `aid` to `in`.
- In the 60 era 2 recipes that have both `hand_tools` and `mill_gear`, the `hand_tools` line is
  removed. Era 2 recipes with `hand_tools` alone keep it.
- The header comment says: at most one `aid` line per recipe.

`fes-data` rejects a recipe with more than one `aid` line, naming the recipe.

**A required input a facility makes itself must not starve it.** Today a facility with a missing
input makes nothing that week (`inputs_in_stock` returns `None`). A grain farm whose market has no
grain would stop for good. Rule: before it sells, a facility puts its own output into its input
store (`agents.input_store`) for any input line of the same base good, up to the slot's cap. New
worlds start those slots full.

### 5.2 Stage 2: kinds and the profit test

**Kind.** Derived at load, not written in the data: a recipe whose first `out` line is a good of
class `necessity` has a quality aid; every other recipe has a quantity aid.

**Quantity aid.** As today: unaided output is `facility.unaided_output_permille` (700) of each line.

**Quality aid.** Unaided, the facility puts out the recipe as written, in full. Aided,
`facility.aided_grade_up_permille` (200, placeholder) of each output line is put out one grade
higher; the rest is unchanged. Where no higher grade exists (a Best line) nothing moves. It uses
the mechanism the specialty grade-up already has (`up_good`). The specialty share
(`specialty.grade_up_permille`) is taken from the same line independently, so a specialty node
with the aid moves both shares, and the cap by the lowest input grade applies after both.

The two kinds therefore read differently: a quantity recipe is written in its aided state (70%
without), a quality recipe in its unaided state (a share one grade up with).

**Profit test.** One function decides the purchase for every facility that is not under a mandate:

- `gain` = worth of the aided output minus worth of the unaided output, both at this week's offer
  prices of the cells the facility sells into, after the spread (`offer_on`).
- `cost` = the aid's quantity times its price, plus haul, minus any aid subsidy (5.3).
- The aid is bought when `gain > cost` and the cash covers inputs plus `cost`.

Bidding for a short aid uses the same test; `aids_are_worth_it` is replaced by it. In stage 2 every
owner uses the test. The player's facilities keep today's rule (buy when possible) until the
choice screen exists.

### 5.3 Stage 3: owner habits and state policy

**Habit.** One byte per group in `GroupTable`, drawn once from the world seed when the group is
founded, never changed.

| Habit | Buys the aid | Default share (placeholder) |
|---|---|---|
| Calculating | when the profit test passes | 500‰ |
| Customary | whenever in stock and affordable (today's rule) | 300‰ |
| Frugal | never | 200‰ |

Shares come from `aid.habit_permille` (three values that sum to 1000). State groups are always
customary. A facility with no owner group (`-1`) is calculating.

**Policies.** Two, per nation and base good, each with an end year, stored in `DevelopmentState`
beside `subsidies`.

- **Aid mandate:** every facility in the nation whose first output is that good buys its aid as a
  customary owner does. No fine: an owner that cannot buy (no stock, no cash) is not punished.
- **Aid subsidy:** the state pays `aid.subsidy_share_permille` (500) of the aid's cost from the
  same weekly room as product subsidies (`subsidy_left`). The profit test sees the lower cost.

**When a nation enacts one** (placeholders, in the yearly review that enacts product subsidies):

- A necessity whose mid-grade price at the review is above 1.2 times its anchor in the nation's
  capital market gets an aid mandate for `aid.policy_years` (3). At most one new mandate per nation per year.
- With money above its reserve target and no product subsidy enacted that year, the nation gives
  an aid subsidy for the necessity with the lowest aided share, for the same number of years.
  Aided share of a good in a nation: of its facilities whose first output is that good and that
  ran last week, the part that ran aided.
- **Candidates (user 2026-12-22).** For both policies a necessity is a candidate only when at least
  one facility of the nation that ran last week makes it as first output with a recipe that has an
  aid line. The aided share still counts every facility that ran, with an aid line or not; only
  eligibility changes. Eligibility follows the recipes in use, so it widens when a later era's
  recipes are loaded.

Each enactment raises an event like `SubsidyEnacted`.

## 6. Constraints

- Determinism: habits and policies use `DetRandom` keyed by the world seed; no wall clock, no
  hash-map iteration order.
- Save: new columns follow the existing versioned readers. An older save loads with every group
  customary and no policies.
  Since the stock market package old saves are refused whole (`agents.asset_markets` below 4); the two old sections still read as above.
- Golden hashes change at every stage and are re-recorded; hash equality is not a gate
  (money-flow redesign, 2026-12-08).
- Each stage adds a decision entry after DEC-144 and a line in `Docs/GDD/CHANGELOG.md`; stage 1
  amends DEC-081's draft detail ("all bought or none").
- File length, Clippy and format gates as in `Docs/superpowers/agent-rules.md`.

## 7. How each stage is checked

- **Stage 1:** loading rejects a two-aid recipe, and both shipped data sets load. A grain farm in a market with no grain keeps producing for 52 weeks.
- **Stage 2:** an aided necessity facility puts out the full quantity with 20% one grade higher
  and an unaided one puts out the recipe as written; an unaided luxury facility puts out 70%. A facility whose aid costs more than its gain does not
  buy and does not bid. Wage room (F6) of `pickler_e2` and `porridge_kitchen_e2` is reported
  before and after.
- **Stage 3:** over 1,000 groups the habit shares are within 3 points of the config. A frugal
  owner never buys; under a mandate it buys. Under an aid subsidy a calculating owner whose test
  failed by less than the subsidy buys. A save written at stage 3 reloads to the same state.
- **After Plan 3 merges:** part B of the formula checks measures `aided_share`, `profit_aided`
  and `profit_unaided` by good. Numbers marked placeholder are tuned then, not before.

## 8. Calls made by the Planner (correct any of these)

- Barrels become inputs, like seed.
- Era 2 keeps `mill_gear` and drops `hand_tools`, which puts aid cost in era order
  (120, 150, 205, 793). Demand for hand tools in era 2 falls; this is not measured.
- The share a quality aid moves up is 20%, the value the findings note calls safe. The note
  forecasts, for food at 20%, low grade 1.35 times and high grade 0.59 times the anchor when every
  facility is aided; with habits fewer are. Part B measures it.
- No fine under a mandate.
- The habit sits on the owner group. A node has one private enterprise, so its primary
  facilities share a habit; habits differ between nodes, not inside one.
- Three habits and their shares, the 20% grade share, the 1.2 price trigger, 3 years and 50%
  subsidy are placeholders.
- Policy by a lord for a fief waits for the third spec; `NobleState` has no policy today.

## 9. Left to the builder

Names of functions and columns, where the profit test lives, how the input store is filled at
world start, the layout of the new save columns, and the split into files.

## 10. Not known

- F7 and every figure in the findings note are forecasts from throwaway calculators.
- Whether dropping `hand_tools` in era 2 leaves its makers without buyers.
- Whether the 1.2 trigger ever fires in a ten-year run.
- The note counted 11 seed recipes; the data has 8.

## 11. On hold

- **The grade-up share by era (user, 2026-12-15).** The forecast (formula checks F8 and F9, on the data after stage 1) has only 5 of the 17 quality recipes of era 4 pay at the placeholder 200‰: the era-4 aid costs 793 a week against 205 in era 3. Raising the share to 300‰ makes 10 pay and brings nearly every recipe of eras 1 to 3 over the line, but the share of owners who buy stays near 37 to 39% at any value, because the upper grades glut. No value is changed. An era is a start setting today, not a stage a world reaches: there is no research tree, and `eras.csv` gives all four eras the same population, income and level cap. The era-4 figures are judged again once the research tree is designed; until then `facility.aided_grade_up_permille` stays 200. The forecast took demand by grade from the recipe as written, which may understate demand for the upper grades.
