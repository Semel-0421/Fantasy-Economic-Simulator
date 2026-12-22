# Era change and research: first draft

Date: 2026-12-22. Status: **first draft for discussion. Nothing in it is approved, nothing is built from it.** Research on era change starts on top of the joined M3 work of Plan 4, not before (user, 2026-12-22; `plans/2026-12-14-plan4-execution.md` section 12, "Era change"). Korean copy: `2026-12-22-era-change-research-draft.ko.md`.
Marks: **[User]** was decided by the user (date given); **[Fixed]** is a standing decision this draft must not change; **[Doctrine]** follows from the monetarist line the user set as the goal; **[Planner]** is the Planner's reading or proposal; **[Draft]** is a rule of this draft, open to change. Every rule below is [Draft] and every number is a placeholder for the final balancing pass.
Research behind it: `reports/시대 변화와 연구 테크트리 사례.md` and its four notes in `research_notes/시대 변화와 연구 테크트리 사례/` (Korean). Where this draft leans on a figure the report flags as "search summary only" or "[patch]", the flag is kept.

## 1. Purpose and how the game works today

### 1.1 Purpose

The user asked how facilities without an aid work, found that most era 1 recipes have none, and concluded that the game needs era change during play (2026-12-22). This draft collects what other games and economic history say, lays out three ways to do it in this game, recommends one, and lists the questions the user has to answer before a spec can be written. It fixes no values.

### 1.2 The era is fixed when the data is loaded

- `GameDatabase::load` calls `load_at_era(source, 1)` (`engine/fes-data/src/database.rs` lines 98 to 100). The only non-test caller in the engine loads era 1; tests, examples and `fes-golden` call `load_at_era` with 2 to 4. Nothing moves a running game to another era.
- `load_at_era` (lines 104 to 159): a good whose `era` column in `goods.csv` is after the loaded era is skipped (`later_goods`, line 253). A recipe that uses such a good is dropped (`load_recipes`, lines 334 to 369). A facility type whose first recipe column is after the loaded era is not loaded at all (line 453). Every other facility type gets **one** recipe: the one of the latest era not after the loaded era (lines 456 to 461), stored as `FacilityDef.recipe`.
- The content hash covers the text of the data files plus the effective config. For eras 2 to 4 the era is folded into it; era 1 hashes as before (lines 152 to 157). A save whose data hash differs is refused (`engine/fes-sim/src/simulation.rs` line 267).
- `data/free/eras.csv` has one row per era with population, income, level cap and merchant counts. All four rows are identical today. The start of a world reads the row of the loaded era (`agents/start/demand.rs`, `agents/start/balances.rs`, `agents/start/spawn.rs`).
- The owners' investment test (`engine/fes-sim/src/agents/investment.rs`) weighs a facility's weekly gain against its cost with `investment_payback_years`; `unit_margin` reads `db.recipes[def.recipe]`, the one recipe of the type. A facility taken over after a bankruptcy may change its use once for `facility.repurpose_cost_permille` (500) of the new type's value (DEC-125, `repurpose_cost`, line 91). This is the nearest thing the code has to a conversion cost.

### 1.3 Recipes, aids and fuel in the data

Counted from `data/free/recipes.csv`, `facilities.csv` and `goods.csv` (method in 6.1):

- 82 facility types, 265 recipes named `<facility>_e<era>`. Roles `in`, `aid`, `out`; at most one aid per recipe, checked at load (`database.rs` line 424). Facility types that exist from each era on: 53 in era 1, 7 more in era 2, 10 more in era 3, 12 more in era 4. Goods per era: 53, 16, 13, 16.
- **The ladder.** For most facility types the total output of a later recipe is a fixed multiple of era 1 with the same inputs: 1.5 in era 2 (44 of 53 types), 2.5 in era 3 (43), 4 in era 4 (44). Example: `grain_farm` 120, 180, 300, 480 grain from 15 seed. `bakery_e1` turns flour 30 into bread 45 with no aid; `bakery_e2` adds produce 6, aid `mill_gear` and a pastries line; `bakery_e3` adds `aether_fuel` 2 and aid `rune_gears`; `bakery_e4` takes `aether_cell` 2 and aid `precision_runetools`. Seven types add another input in era 2 (bakery produce, brewery charcoal, chandlery salt, toolsmith charcoal, cartwright leather, stoneyard iron, silversmith copper); goldsmith and silversmith also take more of their precious input in each era.
- **Aids by era.** Era 1: 21 recipes have `hand_tools`, all of them Primary; the 32 Secondary and Tertiary recipes have no aid. Era 2: all 60 have `mill_gear`. Era 3: all 70 have `rune_gears`. Era 4: 81 of 82 have `precision_runetools` (the exception is `transmutation_works_e4`).
- **Fuel by era.** Era 3: 47 recipes take `aether_fuel`. Era 4: 53 take `aether_cell` and 4 still take `aether_fuel` (reagent works, steelworks, wire works, cement kiln). Fuel is a required input: a facility that lacks a required input makes nothing that week (aid spec 5.1).
- **Aid kind.** Derived at load: a recipe whose first output is a necessity has a quality aid, every other a quantity aid (`database.rs` lines 354 to 358). Aid redesign (`specs/2026-12-14-aid-redesign-design.md`): a quantity aid's recipe is written aided and runs at 70% without it; a quality aid's recipe is written unaided and, aided, moves 20% of each line one grade up.
- **Necessities.** 17 goods have class `necessity`; 15 exist in era 1 (soap comes in era 2, canned food in era 3). In era 1, 12 of them are made only by recipes without an aid line (bread, porridge, cheese, salt fish, sausage, pickles, clothes, shoes, pottery, cookware, candles, charcoal). Meat is made both by the hunting lodge (aid `hand_tools`) and the butchery (no aid); produce and salt are made with `hand_tools`. From era 2 every necessity recipe has an aid.
- **Owners' habits and state aid policy** (aid plan `plans/2026-12-14-aid-redesign.md`, Task 2, built on another branch; described here from the plan): every owner group draws a habit once from the world seed: calculating (buys the aid when the profit test passes, 500‰), customary (buys whenever in stock and affordable, 300‰), frugal (never buys, 200‰). State groups are customary. A nation may set an aid mandate (every habit buys as customary) or an aid subsidy (the state pays 500‰ of the aid's cost) for one base good for 3 years.
- **State-owned sources.** `mine` (ore) and `aether_mine` (aether stone, from era 3, terrain `aether_vein`) are state-owned facility types (`facilities.csv`, column `state_owned`).
- **Groups.** Each nation founds a state enterprise and companies; each city has one guild (`agents/groups.rs`, `KIND_GUILD`).

**What follows from the data [Planner].** A later recipe costs the same inputs as the earlier one, plus fuel from era 3, and gives 1.5 to 4 times the output. If recipes were a free menu, every era 2 recipe would beat its era 1 recipe at once, even without its aid (a quantity recipe of era 2 unaided gives 1.5 × 0.7 = 1.05 times era 1). Era 3 is held back only by fuel. So a menu needs a price on switching, or the "choice" is no choice: this is the conversion cost of R4.

## 2. What the research says

Summary of the report (`reports/시대 변화와 연구 테크트리 사례.md`); the flags are the report's.

- **Three era models.** (1) A shared clock: a gauge everyone fills, then the whole world moves (Civilization VII; Civ VI's World Era). (2) A personal ladder: each player pays for or accumulates its own era (Age of Empires II and IV, Endless Legend's 9 techs per era, Humankind's 7 era stars, Rise of Nations). (3) Mixed: research is personal, the frame is shared (Millennia, where the first nation into an age fixes it; Crusader Kings III, a year floor plus 50% of the earlier era's innovations, search summary only; Europa Universalis V, fixed calendar ages with national advances).
- **What was criticised.** Forced switching most of all: Civ VII stood at 48% positive on Steam months after release and in update 1.4 of May 2026 largely undid the change of civilization between ages. Second, "everyone ends in the same place": Victoria 3 players reach the full tree by about 1930. Third, chance and micromanagement: Stellaris' random research and Victoria 3's hand-setting of production methods.
- **Games that change recipes keep the old ones.** Victoria 3 gives a building 2 to 5 production-method groups; a technology adds a choice and never overwrites; new methods cost more inputs or fewer jobs, so old methods survive where inputs are dear (search summary only; whether switching costs money is unverified). EU5 lets automation pick the method monthly by availability and profit (pre-release material), and after release default buildings were reported running at a loss: an owner's choice only works if its profit comparison is right. Few games remove recipes; they retire vehicles and buildings.
- **Bootstrapping a new input.** Factorio's trigger technologies, Farthest Frontier's heavy tools bought only from traders, and keeping the old recipe as a fallback. This game already has the third: an aid is optional. No game literature on how a price forms in a market with zero supply was found.
- **Economics of diffusion.** Adoption follows an S-curve whose start, slope and ceiling are set by profitability (Griliches 1957, search summary only) and by imitation (Mansfield 1961, original formula unverified); Rogers' adopter groups (the laggards' 16% is unverified). New methods wait for their machines and fuel: steam spread where coal was cheap (Nuvolari et al., search summary only), took 1760 to 1910 (Crafts), and electric power paid only once factories were redesigned in the 1920s (David 1990). Resistance was about distribution (Hobsbawm on the Luddites), while guilds also carried skill (de la Croix, Doepke and Mokyr). Friedman is summarised as for short patents and against public research funds, from advocacy summaries only, original not read.
- **The report's ranking for this game.** 1 recipe menu with owner switching; 2 new methods only pay where their aid tools and fuel are on sale; 3 imitation and trade routes as the path of spread; 4 habits as adoption thresholds; 5 era as an outcome statistic with a world year floor for when methods become known. Low fit: shared gauge, ruler-bought eras, random card decks, state research funding.
- **Money (the report's own inference, no source).** Under a fixed coin path, rising productivity lowers prices; turning era change on must be checked for deflation in the price and credit statistics.

## 3. Options

### 3.1 Option A: recipe menu, owners switch by expected profit, era as a statistic

Every facility type keeps all its known recipes as a menu; each facility runs one. Owners switch when the expected gain pays back the conversion cost in time; habits set the threshold. A nation's or market's era is read off the output, not set.

### 3.2 Option B: era gate per nation (date floor plus earlier advances, as in CK3)

Each nation has an era. It moves up when the world year passes the era's floor and the nation has reached a share of the earlier era (for example half of its facilities run the latest recipe, or half the earlier era's new facility types stand in it). Moving up unlocks the era's recipes and facility types in that nation; facilities then switch (at once, or by A's rule).

### 3.3 Option C: world-wide era switch

At a set year, or when a world gauge fills, the whole world moves to the next era: every facility gets the next recipe, as `load_at_era` would give at a new start.

### 3.4 The three against this game

| | A: menu and owners | B: era per nation | C: world switch |
|---|---|---|---|
| What advances | each facility's current recipe; the era is a statistic | the nation's era; then its facilities | the world's era |
| Who decides | each owner group by its habit; the player for its own facilities | a rule on the nation's state; owners only inside it | the calendar or the gauge |
| What is spent | the conversion cost from the owner's cash or private credit; afterwards fuel and aid at market prices | as A inside the nation; nothing for the gate itself unless the state pays, which the doctrine rules out | nothing; output jumps for free |
| What the player does | carries aid tools and fuel to markets that lack them, finances or owns early adopters, arbitrages old and new prices | as A, plus watching which nations open first | little: plans around a known date |
| Money and prices (fixed coin stock) | output rises slowly market by market; prices of a good fall where adoption is high; early adopters profit, late ones lose margin; deflation is spread over years | steps per nation; a nation that opens sells cheaper abroad; trade and coin flow toward it | one step: every price falls at once; with demand elasticity 0.6 for necessities, revenue of whole trades drops in one week |
| Save and data hash | all eras' data loaded at once: new content hash, old saves refused; new saved column per facility (current recipe, week of switch) | as A, plus one byte per nation | needs all eras loaded too (the database is fixed at load), or a re-load mid-game, which the data hash forbids; one byte for the world |
| Determinism | decisions in facility index order, once a year, no random draw needed | yearly nation check in index order | trivial |
| AI load | each facility compares up to 4 recipes once a year with the existing payback test: about 82 types × facilities, yearly | small (yearly, per nation) plus A's load inside | none |
| Risks | a wrong profit comparison leaves loss-making facilities (EU5); too fast spread makes everyone converge (Victoria 3), too slow shows nothing; the free-productivity ladder needs a real conversion cost | the gate is a state action, close to the state picking a path; a share rule needs tuning; a nation can stall | Civ VII's backlash; no role for the merchant; cannot coexist with owner habits; one deflation shock |

## 4. Recommended direction **[Planner]**

**Option A, with B's world year floor only as the moment an era's methods become known.** Reasons: it fits a merchant player and private owners with habits; it needs no ruler; it keeps old recipes, which the research found to be the accepted pattern; the state does not pick winners **[Doctrine]**; and it reuses what the code already has: the payback test in `investment.rs`, the repurpose cost as a model for the conversion cost, the aid habits of Task 2, and optional aids that already solve the bootstrap of aid tools.

**Does the code support it?** Not yet; the pieces exist but the database holds one recipe per facility type and one era. It would take:

1. **One load of all eras.** A load mode that reads the goods, recipes and facility types of all four eras into one database, with an "era" field on each recipe and facility type (the data already has it). `load_at_era` stays for the start era. The content hash of the new mode is new; saves of the old mode are refused, as in A5. Household demand, market listings and the start placement must then skip goods and types that are not yet known (today the loader simply leaves them out).
2. **A current recipe per facility.** One saved byte per facility (which era's recipe it runs) and the week it switched; `unit_margin`, the production job and the aid purchase read the facility's recipe, not the type's.
3. **The conversion cost.** A one-off payment by the owner, modelled on `repurpose_cost` (a share of the type's value). It needs a payee so that no coin is created or destroyed; where the repurpose cost goes today was not traced.
4. **The supply bootstrap.** Aid tools need nothing: a recipe runs without its aid (70% for quantity aids, as written for quality aids), and the self-loops (`toolsmith_e2` makes `mill_gear` and uses it; `gear_foundry` makes and uses `rune_gears`; `lathe_works` makes and uses `precision_runetools`) start unaided. Fuel is a required input, so no era 3 recipe can run until `aether_fuel` is on sale; the fuel chain itself bootstraps because `aether_refinery` needs no fuel (aether stone and charcoal) and `cell_works` needs no cell. The gate of era 3 is therefore the aether mine, which is state-owned today (Q5).
5. **Trade routes and the merchant.** Fuel and tools made in one market reach others only by carriage. The merchant player and NPC merchants are thus the path along which a method becomes usable (report pattern 3), without a rule of their own.
6. **Habits as adoption thresholds.** The habit byte of aid Task 2 sets how fast an owner switches (rules A3 to A5). One habit per owner group, so all facilities of one group in one node switch alike, as the aid spec already accepts.
7. **Guilds.** Guild-owned facilities switch late but keep a skill bonus after switching (report pattern 9; no quantitative evidence).

## 5. Draft rules

Every rule is **[Draft]**; every number is a placeholder. Config names are suggestions.

**Knowledge (when a method is known)**
- K1 **[Draft]** Each era 2 to 4 has a world year floor (`era.known_year_e2`, `_e3`, `_e4`). Before it, no recipe and no facility type of that era is known anywhere.
- K2 **[Draft]** From its floor on, an era's recipes and facility types are known everywhere. Whether a method then spreads depends on supply and profit (S, A), not on knowledge.
- K3 **[Draft]** A world started at era N (today's `load_at_era`) starts with the floors of eras up to N passed and every facility on its era N recipe.

**Recipe menu**
- R1 **[Draft]** A facility's menu is every recipe of its type whose era is known. Era 1 recipes stay on the menu for good.
- R2 **[Draft]** Each facility runs one recipe at a time, its current recipe. No recipe is ever removed or forbidden.
- R3 **[Draft]** A new facility starts on the recipe its founder's test (A2) picks from the menu.
- R4 **[Draft]** Switching costs once `era.convert_cost_permille` (500) of the type's value, paid from the owner's cash or private credit, to a payee that keeps coin conserved. Switching back costs the same.
- R5 **[Draft]** For `era.learn_weeks` (52) after a switch, output is `era.learn_permille` (850) of the new recipe's output (David's reorganisation lag).

**Adoption**
- A1 **[Draft]** Owners other than the player review their facilities once a year, in facility index order; the player switches by command.
- A2 **[Draft]** Expected gain = weekly margin of the candidate recipe minus that of the current one, at last year's average prices in the facility's market, with fuel at market price and the aid counted only when the owner's habit would buy it. A candidate whose required inputs were not on sale in that market last quarter is skipped.
- A3 **[Draft]** A calculating owner switches when the gain pays back R4's cost within `era.payback_years_calculating` (3).
- A4 **[Draft]** A customary owner, and every state enterprise, switches only when A3 holds and at least `era.customary_share_permille` (250) of the same type's facilities in its market already run that era's recipe (imitation).
- A5 **[Draft]** A frugal owner switches only when the gain pays back within `era.payback_years_frugal` (2) and its own cash covers the cost without credit.
- A6 **[Draft]** Of several candidates that pass, the owner takes the one with the largest gain; ties go to the lower era.

**Supply**
- S1 **[Draft]** No rule is added for aid tools: a recipe runs without its aid as the aid rules say.
- S2 **[Draft]** A facility type of a known era may be founded by the existing founding rules. A good of a known era that nobody has sold yet in a market is quoted at its anchor price there, as at world start.
- S3 **[Draft]** Households in a market start to demand a good of a later era only after it has been sold there once.

**Player and trade**
- P1 **[Draft]** The player may switch its own facilities at the same cost (R4) and learning (R5).
- P2 **[Draft]** Methods themselves are not traded: no patent, licence or pattern book in this draft.

**Guilds and the state**
- G1 **[Draft]** A guild-owned facility uses A4 with `era.guild_share_permille` (500) in place of the customary share, and after switching gets `era.guild_skill_permille` (1050) of output once learning ends.
- N1 **[Doctrine]** The state neither orders nor subsidises a switch of method and funds no research. Aid mandates and aid subsidies (aid Task 2) stay as designed and apply to the aid of whatever recipe a facility runs.

**Era as a statistic**
- E1 **[Draft]** Each year, a market's and a nation's era is the highest N such that recipes of era N or later made at least half the value of its output in that year. The world's era is read the same way.
- E2 **[Draft]** The era statistic changes nothing in the simulation; it is shown and published.

**Data, saves, determinism, money**
- V1 **[Draft]** All eras are loaded at once; the new load has its own content hash; older saves are refused, without a converter; recorded start saves and fixtures are re-recorded (hash equality is no gate).
- V2 **[Draft]** Saved per facility: current recipe and week of the last switch; per world: nothing beyond K1's config.
- V3 **[Fixed]** Same seed, same result, at any worker count: decisions iterate in index order and draw no random number.
- V4 **[Fixed]** No coin is created or destroyed outside the mint rules: the conversion cost is a transfer.

## 6. Research and technology tree from the data

### 6.1 How it was counted

A script read `data/free/goods.csv`, `facilities.csv` and `recipes.csv` (comment lines skipped). For each facility type and each era column it took the recipe, its aid, its inputs tagged `power` (the fuels) and its outputs; for each aid and fuel it listed the facility types whose recipes put it out, with the era from which they do. Counts are recipes per era column (53, 60, 70, 82 = 265). No good or facility was added.

### 6.2 What each era needs and who makes it

| Era | Aid in that era's recipes | Made by (from era) | Maker's inputs | Fuel in that era's recipes | Made by (from era) | Maker's inputs |
|---|---|---|---|---|---|---|
| 1 | `hand_tools` (21 recipes, Primary only) | `toolsmith` (1) | iron 6, lumber 4 | none | | |
| 2 | `mill_gear` (60, all) | `toolsmith` (2), its second output | iron, lumber, charcoal; aid `mill_gear` itself | none | | |
| 3 | `rune_gears` (70, all) | `gear_foundry` (3, a new type) | iron 20, copper 10, aether fuel 4; aid `rune_gears` itself | `aether_fuel` (47) | `aether_refinery` (3, new) | aether stone 30, charcoal 10; aether stone from `aether_mine` (3, state-owned) |
| 4 | `precision_runetools` (81 of 82) | `lathe_works` (4, new) | rune steel 6, rune gears 4, mana wire 4, aether cell 2; aid itself | `aether_cell` (53), `aether_fuel` (4) | `cell_works` (4, new); `aether_refinery` | aether stone 20, copper 10, alchemic reagent 6 |

Upstream of era 4: `rune_steel` from `steelworks` (iron, alchemic reagent, aether fuel), `mana_wire` from `wire_works` (copper, cloth, aether fuel), `alchemic_reagent` from `reagent_works` (salt, stone, aether fuel); all three types are new in era 4. Copper, needed by the gear foundry and the cell works, comes from `copper_smelter`, new in era 2.

### 6.3 By family of facility

| Family | Types | Era 1 | Era 2 | Era 3 | Era 4 |
|---|---|---|---|---|---|
| Primary (farms, ranch, lodge, fishery, camp, quarry, pits, mine, salt works, 10 specialty sites) | 21 (+ aether mine from era 3) | aid `hand_tools` | aid `mill_gear` | aid `rune_gears`, no fuel | aid `precision_runetools`, no fuel |
| Secondary processing (mill to iron smelter) | 11 (+ 3 in era 2, 3 in era 3, 5 in era 4) | no aid | aid `mill_gear` | + `aether_fuel` 2 to 4 (none for the refinery), aid `rune_gears` | `aether_cell` 2 (four types new in era 4 take `aether_fuel`; the cell works takes neither), aid `precision_runetools` |
| Tertiary goods and tools (bakery to cartwright, specialty workshops) | 21 (+ 4, 6, 7) | no aid | aid `mill_gear`; seven types add an input | + `aether_fuel` 1 to 3, aid `rune_gears` | `aether_cell` 1 to 3, aid `precision_runetools` |

New facility types by era: era 2 `copper_smelter`, `paper_mill`, `glassworks`, `printing_house`, `glassblower`, `tea_house`, `perfumery`; era 3 `aether_mine`, `aether_refinery`, `gear_foundry`, `oil_press`, `cannery`, `lampworks`, `clockmaker`, `engine_works`, `lapidary`, `elixir_house`; era 4 `reagent_works`, `steelworks`, `wire_works`, `cement_kiln`, `cell_works`, `artifice_works`, `apothecary`, `lathe_works`, `heavy_works`, `mythar_forge`, `filament_works`, `transmutation_works`.

### 6.4 What unlocks what

```
era 2 known ─► toolsmith_e2 (unaided) ─► mill_gear on sale ─► era 2 recipes run aided
           └─► copper_smelter ─► copper ─────────────┐
era 3 known ─► aether_mine (state) ─► aether stone ─► aether_refinery ─► aether_fuel on sale
                                                       │                 └─► any era 3 recipe can run
           └─► gear_foundry (needs copper, fuel; unaided) ─► rune_gears ─► era 3 recipes run aided
era 4 known ─► reagent_works ─► alchemic_reagent ─► steelworks ─► rune_steel ─┐
           ├─► wire_works ─► mana_wire ──────────────────────────────────────┤
           ├─► cell_works ─► aether_cell on sale ─► era 4 recipes can run      │
           └─► lathe_works (unaided) ◄─────────────────────────────────────────┘ ─► precision_runetools ─► era 4 recipes run aided
```

In this tree the "research" is the build-up of the supply chain, not a separate science resource: an era is usable in a market when its fuel (from era 3) is sold there, and fully productive when its aid tool is sold there too. Report pattern 8 (an invention project paid in goods) would sit on top of K1 and is not in this draft.

## 7. Scope, plans in flight, questions

### 7.1 Not in this draft

Invention by private firms and patents or licences (report pattern 7); invention projects paid in goods (pattern 8); a catch-up formula for lagging owners (pattern 10); the screens (menu, era statistic, switch command); values of any kind; changes to `recipes.csv` or `eras.csv`; the fullscale data set.

### 7.2 How it meets the plans in flight

- **Aid Task 2** (habits, mandates, subsidies): this draft reads its habit byte and leaves its policies as they are (N1). A mandate applies to the current recipe's aid, so switching to era 2 makes the 12 unaided necessities reachable by mandates for the first time.
- **Seasons stage 1**: its plan is not on this branch (execution plan section 10 says it is on local `rust-port`, 3278c87d) and was not read. It changes the production job, which R2 and R5 also change; whichever lands second follows the other.
- **Unified stock market**: owners may finance a conversion with private credit on assets (U6, K1 of that design); no state credit. A wave of switching shows up in facility values and the market premium.
- **Plan 4c (credibility, C1 to C4)**: falling prices from productivity change the price level the coin path is judged against. The deflation check of section 2 belongs to the balancing pass after both are built.
- **The aid spec's open item** (11, "grade-up share by era"): it waits for a research tree; this draft is that tree's first form, not an answer to it.

### 7.3 Questions for the user

1. **When does a new era's way of working become known?** At a fixed world year for everyone (K1), or only when some private workshop "invents" it, or a year first and inventions later? *Planner: a year floor now (simplest, no ruler needed); private invention as a later stage, since the monetarist line has the state fund no research.*
2. **Should the old ways of working stay allowed forever?** *Planner: yes (R1, R2); every game the report found that changes recipes keeps the old ones.*
3. **Should switching a workshop to a new way cost a one-off sum, like changing a bankrupt facility's use (half its value) does today?** Without a cost every owner switches at once, because the newer recipes give more for the same inputs. *Planner: yes, paid by the owner, with private credit allowed.*
4. **May a nation order or pay for the switch, as it may for aid tools?** *Planner: no; the state does not pick winners (N1). Aid mandates and subsidies stay as they are.*
5. **Aether mines are state enterprises today, and the era 3 fuel starts there. Keep that, or let private groups own aether mines?** *Planner: the monetarist line points to private ownership or leasing, but it is a data change outside this draft; the user decides.*
6. **Should guilds switch later than other owners, and gain a skill bonus once they do?** *Planner: yes, as a slower threshold only, never a ban (G1).*
7. **Where should the player see the era: per nation, per market, or one world era?** *Planner: per nation and per market as a published statistic, plus the world's (E1).*
8. **Should the player be able to start a world in a later era, as today?** *Planner: yes (K3).*
9. **Should households want new goods (an aether lamp) before anyone in their town sells them?** *Planner: no; demand starts with the first sale there (S3).*

## 8. Not verified by this draft

- The aid Task 2 code: described from the plan only; it is on another branch.
- The seasons stage 1 plan: not on this branch, not read.
- Where `repurpose_cost` is paid to (payee), and whether `facility_gain` can take a recipe other than the type's.
- How household demand, market listings and the start placement would treat goods and facility types loaded but not yet known.
- The deflation effect and every number in section 5: no run was made.
- The research figures marked "search summary only" or "[patch]" in the report, including Victoria 3's switching cost, Mansfield's formula, Rogers' 16% and the Friedman patent summary.
- `data/fullscale/`: only `data/free/` was counted.
