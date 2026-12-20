# Living start: the world begins as a running economy

Date: 2026-11-16. Status: approved by the user on 2026-11-16. Korean copy: `2026-11-16-living-start-design.ko.md`.

**[User]** marks the user's decisions; **[Call]** marks the planner's proposals.

## 1. Intent

The world does not start empty. An economy has already been running for years, and the player joins it as a
newcomer. **[User]** What exists at the start (facilities, their size, money, stock) matches the economic scale of
the world's development stage (era). **[User]**

Why: the economy-flow work (`2026-11-15-economy-flow-design.md`, Tasks 1-8e) showed that today's start state is
not sized to anything. Facility slots are fixed per node level and each slot draws a random eligible type, so a
continent may start with 2 toolsmiths against a need of about 110 tools a week. It takes 2-3 years of investment to
fill the gaps, and the first years carry the bankruptcy waves and shortages that come from that.

## 2. What the player meets **[User: an unbalanced, living economy]**

- Regions differ: some have raws to spare, some are short; some trades are rising, some are declining.
- Gaps between regions and empty niches are visible as opportunities from the first week.
- The imbalance comes from both geography and history. **[User]**
  - Geography is the base: terrain, specialties, distance and population decide what is made where and what is
    dear where.
  - History sits on top: a few regions carry the marks of past events (a famine, a worked-out mine, a new road, a
    boom), so each world has its own story.

## 3. Scope

- **In:** era-1 worlds (free mode, full scale). A per-era scale table whose era-1 row is used now. **[User: era 1
  first]**
- **Out (step 3b):** starting at eras 2-4; the player choosing a start era.
- **Unchanged:** the economy rules of the economy-flow spec (request board, input stores, consignment, market
  town, reach), the map, the catalogue.

## 4. Approaches

- **A. Computed start.** Size facilities to computed demand; plant history marks directly in the start state.
  Instant and controllable, but a computed state is not the simulation's own steady state, so the first months
  lurch (the year-1 bankruptcy waves were this kind of lurch).
- **B. Long prehistory.** Seed a small world and run 10-20 years with investment and events. Most organic, but over
  a minute on the web at full scale, and what survives the waves is hard to steer.
- **C. Computed base plus a short prehistory. [User: chosen]** Size the base from demand (geography), then run
  1-2 years before the player arrives, with a few history events during that run so their marks settle into the
  economy. Faster and steerable like A, settled like B. Scenarios already warm up 4-33 weeks; this reuses that.

## 5. Design

### 5.1 Sizing the base from demand **[Call]**

- A **region** for sizing is a city with its villages (the market-town unit of economy-flow 12.3).
- At world build, for each region and each era-1 good, compute weekly demand at the anchor price:
  - households: the existing demand curve (`demand_forecast::at_anchor`) over the region's population;
  - industry: the input and aid lines of the facilities placed to serve that demand, solved from finished goods
    back to raws (a facility placed adds its inputs to its region's demand, nearest region that can make them).
    Input and aid demand is summed per continent in thousandths of a run and rounded once; the remainder units go
    to the regions with the largest fractions (ties to the lower region index), so a small demand spread over many
    regions is not lost.
- Facility count per type and region = demand ÷ the type's level-1 weekly output, times the region's **balance
  factor**, rounded; a type is placed only where its terrain allows. Where land or slots run short, raise the
  level of existing facilities instead of adding more.
- **Balance factor** (geography): 1.0 base; terrain affinity and specialty sources raise it (surplus, export
  regions); regions with no terrain for a good get none of it (import regions); plus a seeded spread (±25%) so no
  two regions are alike.
- Exclusive specialties keep their own rule (`spawn_exclusive`), sized by continental demand.
- Node slots (`producers.<level>.*`) become a cap on facilities per node, not the count.

### 5.2 Starting money and stock **[Call]**

- Facility cash: 8 weeks of its upkeep plus inputs at anchor prices (today: a flat 500/2000/1000).
- Market stock: 2 weeks of the cell's computed supply; input stores 4 weeks (economy-flow 6.9, unchanged).
- Noble purses: one year of their fief's expected income (today: 0, so towns cannot post requests in year 1).
- Merchant and group cash and the money supply rules stay as they are; the ledger seeds after the above.

### 5.3 History events during the prehistory **[Call]**

A history event is a lasting change applied to one region at a seeded week of the prehistory. Four kinds:

| Event | Effect during the prehistory | Mark left at the player's start |
|---|---|---|
| Crop failure | crops in the region yield 40% for 26 weeks | poorer households, high food prices, closed farms |
| Worked-out mine | one ore or salt source in the region stops for good | a declining town, idle workers, cheap land |
| New road | one route to the region gets cheaper and faster | a booming trade town, falling price gaps |
| Boom | a group builds 2-3 facilities of one trade there | a crowded trade, low output prices, rising rivals |

- Count: 2-4 events per continent, at least one region apart, chosen and timed by the world seed.
- Events use the existing modifier and facility systems where they can (world events are market modifiers today;
  a lasting effect is a long modifier, a closed source, a route change, or a placed facility).
- The player's start shows a short **chronicle**: each event, where and when, in one line (21 languages).

### 5.4 The prehistory run **[Call]**

- `world.prehistory_weeks`: 52 in free mode and full scale (config, `[Draft]`).
- Investment, bankruptcy, requests and events run as in play. The player is placed after it, like a scenario's
  warm-up.
- Scenarios keep their own warm-up on top of the living start; Task 9 of the economy-flow plan retunes them after
  this is built.
- The web build shows a loading screen while the prehistory runs.

### 5.5 The per-era scale table **[Call]**

- `data/*/eras.csv` (new): one row per era with the scale inputs sizing reads: population multiplier, facility
  level cap, the household income level, merchant counts per node level. Only the era-1 row is used now; rows 2-4
  are filled in step 3b.

### 5.6 Determinism and budget

- Same map, seed and config give the same start (hashes recorded by `fes-golden`).
- Start time on the web: free mode under 3 s, full scale under 12 s (prehistory included). The turn budget during
  play is unchanged.

## 6. Success test

At the player's start (after the prehistory), free mode seeds 1-3:
- Living: at least 30% of (road-linked city pair, raw good) entries show a gap above the merchant's trade band
  (opportunities exist), and every continent shows at least one region short and one in surplus of a necessity.
- Running: in the first year after the start, facility bankruptcies under 10%; no later year above 20% (the
  economy-flow section 9 tests then count from the player's start).
- Sized: hand tools made per week at the start ≥ 80% of Primary need on every continent (free mode and full scale).
- Chronicle lists every applied event.
- Start time within 5.6.

## 7. Settled after the builder check **[Call]**

1. **Gated, then flipped.** Sizing and prehistory are behind config (`world.sized_start` 0/1, `world.prehistory_weeks`).
   Small-map unit tests keep the old spawn (off). The default flips on for free mode and full scale in the last
   build step, with fixtures re-recorded once. Scenarios use the living start and keep their own warm-up after it;
   economy-flow Task 9 retunes them afterwards.
2. **If it does not settle:** the builder may tune the sizing inputs (cash weeks, stock weeks, balance spread,
   noble purse) and `prehistory_weeks` (up to 104), with a budget of 12 tuning runs; no economy rule changes. The
   section 6 numbers are a tuning target; anything still failing is reported with numbers and cause, and the
   planner rules (as in economy-flow Task 8).
3. **Money is not minted.** Each continent's money supply is unchanged. Facility cash, noble purses and the stock's
   value are held out of the supply first, like other agents' cash today; households and traders' floats split
   what is left.
4. **The calendar does not restart.** The world's date runs through the prehistory (the chronicle dates past
   events), and the player arrives at its end. Player-facing systems (opening protection, objectives, the
   player's ledger) start at placement. Bankruptcy shares in section 6 count facilities alive at placement and
   failures after it.
5. **Budget.** Full scale runs about 0.13-0.15 s a week today, so 52 weeks are about 7-8 s; the prehistory runs the
   normal pipeline. If the 12 s target is missed, the builder reports it rather than adding a cheaper mode.
6. **When slots and level caps cannot meet demand:** raise levels up to the era cap, then accept the shortage for
   goods whose terrain or specialty limits them; otherwise add facilities beyond the node slot (the slot is a
   soft cap for sizing). Investment keeps its own profit test afterwards and does not top up to the slot.
7. **Era 1** uses the goods' `era` column; the era-1 row of `eras.csv` reproduces today's values (population and
   income multiplier 1.0, today's merchant counts).

## 7a. Population scale **[User, 2026-11-16: reduce population]**

The solver (Task 2) found that today's map populations (about 650,000 per village) want about 1,800 primaries per
continent at anchor prices, against 55 in today's start (about 32x). The map's populations are reduced so that
era-1 demand fits today's facility scale: the free and full-scale map populations (node `population` and
`households.<level>.population`) are divided by one factor, chosen so the solver places about as many primaries
per continent as today's start (55-70). Everything per head (demand curve, income, taxes) keeps its rule; money
splits by population keep their shares. Applies to all worlds, so the economy-flow balance (DEC-138) is re-checked
in Task 8.

## 8. Left to the builder

- The exact demand-solving order and rounding, within 5.1.
- How each history event maps onto existing systems.
- Where the chronicle appears in the existing UI.
