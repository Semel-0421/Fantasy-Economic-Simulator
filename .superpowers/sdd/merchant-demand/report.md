# Merchants see facility input demand — report (builder: Claude Opus 5.5)

Branch `claude/merchant-facility-demand`, base 49ee4eed. **Sections 1-3 and the question describe the state before
answer 1; the current state is in `## After answer 1` and `## Hand-over`.** Work had stopped at
step 1's escape clause: the verified cause differs from the brief's, and the only fix that reaches the city
needs a rule the user has not decided (see the end).

## 1. Cause as verified (temporary probe, data/free seed 1, turns 26-86, removed afterwards)

Probe printed every 10 weeks for `bor_n1_r1_c1` (node 12) and `bor_n1_r1_c2` (node 13), both LOD detailed (1):

| turn | c1 Mid grain price | c1 shelf | c1 facility lacks (units, cap) | c2 Mid grain price / shelf |
|---|---|---|---|---|
| 26 | 29 | 0 | (27, 26), (8, 8) | 3 / 1,984 |
| 36 | 49 | 0 | (25, 48), (20, 20), (9, 8) | 3 / 2,130 |
| 46 | 53 | 0 | (19, 48), (23, 47), (10, 8) | 3 / 2,221 |
| 56 | 68 | 0 | (17, 61), (18, 42), (9, 8) | 3 / 2,360 |
| 66 | 68 | 0 | (15, 65), (17, 49), (10, 8) | 3 / 2,543 |
| 76 | 67 | 0 | (8, 63), (19, 59), (7, 4) | 3 / 2,497 |
| 86 | 67 | 0 | (7, 62), (17, 55), (10, 8) | 3 / 2,434 |

(lacks = what the mill, malthouse and porridge kitchen miss in reach that week; cap = the highest grain price
at which each one's run still passes `input_cost < output_value` and `input_cost <= cash`; see section 2.)

- **There is no wholesale dealer at c1, nor at c2** (`KIND_WHOLESALER` group at the node: none; the merchant
  cache `dealer[node] = -1`). Dealers are only founded where opening stock was placed
  (`agents/start/balances.rs::distribute_opening_stock`) or by `bank_npc`/`bond_desk`; these cities got none.
- So a detailed merchant has **no buyer at all** for grain in c1: `sell_here` sells only to households
  (grain has no household class) and to the node's dealer (none). `stop_value`: `sale = offer_at = 0`;
  `traders_pay` is false (`trader_cash = 0`, no household need). The trip is never worth anything.
  The brief's reading (value = only a wholesale bid) is right, but the deeper cause is that no dealer
  exists to bid, so making a dealer bid for facility demand cannot help this city.
- The facilities could pay a lot: their caps follow the rising prices of their outputs (mill/malthouse
  cap 42-65 by t56-86, porridge kitchen 4-8). Grain at c2 costs 3. A trip would pay many times over.
- Facility requests (the existing funded bid) barely appear: one request, porridge kitchen f227, 1 unit at
  reward 70, open at t76 and t86. The seed-founding report found why (`spendable` uses the inflated own-cell
  price). No merchant took it in the window.
- Facilities ran: output changes in t27-86 for flour (Low, Mid) and malt (Low, Mid) in 1 week each; porridge 0.
- Price signal: `input_bid` reads 0 after each step (reprice clears it), so the probe cannot split the rise
  among bidders; the seed-founding report attributes it to the facilities' bids while their guard passed.
  Not changed.

## 2. What is built (uncommitted, compiles; unit tests running at the time of writing)

Kept in the tree because it is right for every market that does have a dealer, and its production half is
needed by any of the options below:

1. `agents/production/job/lack.rs` (new): `FacilityLack {cell, units, cap}` and `guard_cap`. Called from
   `bid_for_inputs` (serial job) and `bid_from_plan` (survey job) before their guard, for each short input
   line (aids excluded): units = need less everything on offer in reach (store already netted by
   `market_need`); cap = highest unit price with `rest + units_line * p < output_value` and `<= cash`
   (other inputs at their current prices). Only recorded, no behaviour change in production.
2. `agents/production/demand.rs` (new): `FacilityDemand` service, replaced each week by the production
   system (Production phase), read by the merchants (Agents phase) in the same turn; never saved, so loads
   are unaffected.
3. `economy/markets.rs`: `WholesaleBids::with_facility_lacks` + pure `facility_bands`: after the households'
   bands, one band per lack (dearest cap first), price = `marginal_bid` of reselling at the cap a week later
   (storage when not its own shelf, company tax), units within the lack and the shelf room.
4. `agents/merchants/system.rs::facility_bids`: merges those bands into the job's dealer schedules
   (`prepare_wholesale_bids`). Every merchant valuation that reads the dealer schedule then counts facility
   demand with no further change: `stop_value`/`sale_unit_price`, `beyond`/`beyond_with`, `value_here`,
   `sell_here` (`sell_to_dealer`), `prepare_bid_bounds`. Memo: the facility part enters through the schedule,
   which `stop_value` already reads and whose fills call `invalidate_stop`; no new key input was needed.
   Path to the facility: merchant sells to the dealer in the cell, the dealer's lot is on the shelf, the
   facility buys it in its weekly run (existing paths; no new money).
5. Tests written: `lack.rs` (exact cap; property test with `DetRandom`: the cap passes the guard, cap+1 does
   not), `markets.rs` `facility_bands_never_bid_above_the_cap_nor_for_more_than_the_lack` (property test with
   `DetRandom`), `tests/merchant_facility_demand.rs` (two-city end-to-end; NOT run, and it will need the
   destination to have a dealer — it currently picks any grain-using facility).
6. `ProductionJob` got a field `facility_lack`; the three constructions were updated
   (`production/mod.rs`, `production/job/tests.rs`, `tests/input_reach.rs`).

Determinism: no random draw added or moved. Behaviour changes only where a dealer exists and facilities lack
inputs, so recorded fixtures there may change (not measured).

## 3. Not done because of the block
Step 2 for dealer-less markets, step 4's end-to-end tests, the red run, step 5's 60-week probe with the fix,
commits. The flow (aggregate) job and requests were not changed (flow already sells merchant-owned lots at
the shelf price; requests: see option C).

## Decisions taken on my own
1. Destination cell of a lack = the line's own cell (`lines.cell[k]`), the cell the facility bids in.
2. Cap uses facility cash, as the production guard does (not `requests::spendable`).
3. Aid lines are left out (they are optional and have their own profit test).
4. Kept the dealer half although it does not reach c1 (why: correct where dealers exist, and harmless).

## FOR THE CLOUD
Not run here: clippy; the default suite; `production::*` and `merchants::*` neighbouring tests; replay/golden
(`fes-golden check`), `build::*` hashes — expected to differ where dealers meet facility lacks (dealers now buy
for facilities). The 52-week data/free check was not written.

## Not checked
Whether the dealer half changes recorded fixtures; the unit-test results if the run below did not finish;
the flow job; the request board.

## Question for the user (needed to go on)
c1 (and many cities) has no wholesale dealer, so a merchant who brings grain has nobody to sell it to.
Which existing-path option should carry facility demand there?
- **A. The merchant consigns its own load in the cell** (as aggregate flows already do) and is paid when a
  facility buys it in its weekly run at the shelf price; it values the trip at the facilities' cap. New for
  detailed merchants: they are paid later, and unsold units stay on the shelf under their title.
- **B. Found a wholesale dealer in every market** (or wherever facilities lack inputs), so the dealer bids
  built here reach every city.
- **C. Let facility requests price `spendable` at the cap instead of the inflated own-cell price**, so the
  existing request board (escrowed reward, merchants already weigh it) carries the demand.

(Answered: option A, see answer-1.md.)

## After answer 1

Built option A (consign), on top of the dealer half:
- `merchants/consign.rs` (new) `ConsignRooms`: per cell, the facilities' lacks as bands (units, unit value), dearest
  first. Unit value = cap less a week's operator commission and storage (`MarketStore::consign_charge`, only where the
  node has an operator) and a raw good's spoilage. Units past the lack are worth 0.
- `system.rs::fill_consign_rooms` fills it each week from `FacilityDemand`, before the merchant job.
- `job_sales.rs::consign_for_facilities`: after households, before the dealer, when a consigned unit is worth more than
  the dealer's offer: cargo goes to a shelf lot under the merchant's title at the cell's price; no coins move. The
  facility pays the merchant in its ordinary weekly purchase. `value_here` counts the same.
- Valuation: `consign_value` in `sale_unit_price`, `stop_value`, `traders_pay`; `consign_top` per node in the bid bounds
  and `most_paid_nearby`. The memo key of `StopValue` has the open units (`consign`). Only on the merchant's continent.
- Unsold stock (item 5): a lack already nets every unit on offer in the facility's reach, any title, and
  `ConsignRooms::take` removes units consigned during the job.

### Tests (this PC)
- 5 lib unit/property tests passed (guard cap x2, facility_bands, consign rooms x2): `5 passed, 602 skipped`.
- `a_merchant_consigns_grain_for_a_facility_without_a_dealer`: passed, `1 passed, 1251 skipped`. That run had a trace in
  the test; the committed file is the same scene with the trace removed, and it was compile-checked, not rerun.
- `no_trip_for_a_facility_that_cannot_pay`: passed on an earlier scene in which local farms still made grain. It was NOT
  rerun after the farms were closed, so that pass proves little (there was no lack at all). Rerun it.
- The first version of the carrying scene failed because farms at the destination made about 90 grain a week, so nothing
  was lacking. The test now closes every grain maker. This was a fault of the scene, not of the engine.
- `cargo fmt --all --check` clean; `cargo check -p fes-sim --all-features --tests` finished without warnings.

### Trace of the passing scene (facility node 8, grain market node 16; the trace is from the test, 10 weeks)
t0 lack 45 at cap 13, merchant leaves with 400; t1 consigns 46; t2 shelf 4 left; t3 lacks 43+40+26, consigns to 113;
t4 shelf 2 left; t9 consigns again, shelf 112. Facilities bought what was consigned.

### Open points seen in the trace (not resolved)
1. Item 3 of the answer: the shelf price does pass the cap at times: t5 price 11 against caps 10/8/8, t6 price 13 against
   11/8/8, with 2 units on the shelf. It fell back to 10 at t7 (best cap 12). The larger consigned lots did sell. At c1
   the old numbers are price 67 against best cap 62-63, so this must be measured by the 60-week probe before calling
   it fine; if it blocks the purchases, stop with the question, do not change the price rule.
2. t4-t7: the merchant stood at node 16 with 245 grain and no destination while lacks of about 113 were open at node 8.
   Not explained. Look at the trip decision for cargo already on board.
3. Possible double count: a lack enters both the dealer's bands and `ConsignRooms`. A sale to the dealer does not take
   units off the consign room, and a consignment does not shrink the dealer's bands, so in a cell with a dealer more than
   the lack might be delivered in one week. Read from the code, not tested.
4. Grain already on the road with other merchants is not counted against a lack.

### Decisions taken on my own (builder, Claude Opus)
- Consign only when it beats the dealer's offer; a tie goes to the dealer (paid at once).
- One week of storage and spoilage is charged in the value (facilities buy weekly).
- The test closes the grain makers and gives `here` its own dealer as seller, to have a clean lack.
- Option C (request `spendable` uses the inflated own-cell price) is noted as found and left to the request-board lane.

## Hand-over

**Done:** cause verified; production lack record; `FacilityDemand`; dealer bands; consign path; unit and property tests;
the carrying test green. Everything compiles; nothing is known not to compile.

**Left of the order:**
1. Rerun both integration tests as committed (see Tests).
2. One test shown red without the change (e.g. skip `fill_consign_rooms`).
3. End-to-end checks still missing from the brief's step 4: a destination that has a dealer; units carried <= lack end to end.
4. The open points 1-3 above.
5. The 60-week probe on data/free seed 1 with the change, turns 26-86. Source: `probe_c1_tests.rs.txt` in this folder;
   copy to `engine/fes-sim/src/agents/merchants/probe_c1_tests.rs`, add `#[cfg(test)] #[path = "probe_c1_tests.rs"] mod
   probe_c1_tests;` to `merchants/mod.rs`, delete both afterwards. It was rebuilt from the session log and has not been
   compiled in this form. Compare with the table in section 1.
6. FOR THE CLOUD: clippy, the default suite, neighbouring merchants/production tests, replay/golden. None was run.
7. Split into sensible commits if wanted (this is one WIP commit), then the opposite side's review.

**Commands used** (from `engine/`, under the PC's build lock, `CARGO_TARGET_DIR` on D:):
```
cargo fmt --all --check
cargo check -p fes-sim --all-features --tests -j 4
cargo nextest run -p fes-sim --lib --all-features -j 1 --build-jobs 1 -E "test(the_cap_passes) | test(no_cap_lets) | test(facility_bands_never) | test(value_never_exceeds_the_caps) | test(dearest_band_first)"
cargo nextest run -p fes-sim --test integration --all-features -j 1 --build-jobs 1 --no-capture -E "test(/merchant_facility_demand/)"
cargo nextest run -p fes-sim --lib --all-features --run-ignored only --no-capture -E 'test(probe_c1_grain)'
```

HANDED OVER

## Cloud run 1

Cloud session, 2026-12-22, on `claude/merchant-facility-demand` (head before: ffbb3f22). Code commit: `e3506fe`; this
report is the commit after it. Scope was narrowed by the lead during the run: fmt, clippy, the tests of the change and the
neighbouring merchants/production tests, and the one 60-week probe. **The full default suite (step 6) was not run**, nor
replay/golden, the long gate, or any bench. So the three failure lists of step 6 are empty for lack of a run, not because
nothing fails.

### 1. Committed tests rerun as they were (ffbb3f22)
- 5 lib tests: `5 tests run: 5 passed, 602 skipped`.
- Integration: `2 tests run: 1 passed, 1 failed, 1250 skipped`.
  `no_trip_for_a_facility_that_cannot_pay` failed: `left: (0, 15) right: (0, 0)`. Fault of the scene: only the chosen
  facility got cash 0; two other grain users at the node could pay and 15 units were consigned for them.

### 2. Red without the change
The carrying test as committed did **not** go red with `fill_consign_rooms` skipped: it passed (`1 passed`). The sample
world's request board carried the grain (facility request, 180 units delivered straight to facility 226 at 11 a unit), so
the test never proved the consign path. The scene now posts no facility request
(`request.facility_upkeep_floor_weeks,1000000`) and asserts that grain was consigned. With that, and
`fill_consign_rooms` commented out: `4 tests run: 2 passed, 2 failed` (`a_merchant_consigns_grain_for_a_facility_without_a_dealer`:
"grain was consigned"; `with_a_dealer_there_...`: the dealer half alone sold 122 of a lack of 122 to the dealer, nothing
consigned). Restored: `4 tests run: 4 passed, 1250 skipped`.

### 3. End-to-end tests added (`tests/merchant_facility_demand.rs`)
`Scene::play` now checks every turn: coins kept; grain the merchant loaded <= the facilities' lack at their market that
week; grain it consigned plus grain it sold to the dealer there <= that lack.
- `a_merchant_consigns_grain_for_a_facility_without_a_dealer` (10 turns): consigned > 0, facilities bought, no grain made.
- `with_a_dealer_there_the_facilities_still_get_no_more_than_they_lack`: a funded dealer at the facilities' market, the
  merchant arrives with 300 grain: turn 0 lack 122, consigned 122, 0 to the dealer; facilities bought 114 the next week.
  (A merchant sent from the grain market did not work as a scene: the funded dealer drew it into other goods.)
- `no_trip_for_facilities_that_cannot_pay`: every grain user at cash 0: no lack counted, nothing loaded.
- `a_merchant_adds_nothing_to_grain_lying_unsold_there`: 300 grain there under another merchant's title: nothing loaded.
- Unit: `units_consigned_for_facilities_come_off_the_dealers_facility_bands` (exact case and 500 seeded cases:
  units to the dealer for facilities = lack less consigned).
`FacilityDemand::lacked(cell)` is public for these tests.

### 4. Open points
1. **Shelf price against the caps: measured, not changed; question below.**
2. **Explained and fixed.** `carry_worth` (a load already on board) valued the next market by `local_sale_value`, which
   knew households and the dealer only, so a consign-only market was worth 0 and the merchant stood still. It now counts
   the consign room as `value_here` does (trace after the fix: with 178 aboard the merchant goes back and consigns 91).
3. **Fixed.** `WholesaleBids` remembers where its facility bands begin. Units consigned shrink those bands
   (`yield_facility`); units the dealer takes in them come off the consign room (`facility_part`). `value_here` and
   `carry_worth` value the dealer's part after the consigned units.
4. Not done (was not in the order): grain on the road with other merchants is not counted against a lack. Two merchants
   that weigh the same lack in the same week both load for it.

Found on the way and fixed, as a fault of the change against the brief ("never more than the lack"):
- The trip search bought as much as fit (400 for a lack of 45) because it prices one unit. A load whose unit value rests
  on consigning is now capped at the units lacked in the destination cell (`units_worth_there`, in `weigh_route` and
  `weigh_bid`).

Decisions taken on my own (cloud):
- The value of a **further hop** (`beyond`, `node_value`) no longer counts consigning: the units could not be bounded
  through a second hop. A facility's lack is seen from the neighbouring market and by a load already on board. The bid
  bound (`consign_top` in `most_paid_nearby`) is unchanged.
- The load cap applies when the unit value equals the direct consign value; units past the lack that the dealer or a
  further market would also pay for are left out (smaller loads, never larger).

### 5. Probe, data/free seed 1, turns 26-86 (probe deleted afterwards)
`cargo nextest run -p fes-sim --lib --all-features --run-ignored only --no-capture -E 'test(probe_c1_grain)'`:
`1 test run: 1 passed` (8 s). The hand-over's probe compiled as it was; a weekly line was added for the second run.

| turn | c1 Mid grain price (before: section 1) | c1 shelf (before) | of it merchants' consigned | c1 facility lacks (units, cap) | c2 price / shelf |
|---|---|---|---|---|---|
| 26 | 16 (29) | 110 (0) | 5 | - | 3 / 1,845 |
| 36 | 11 (49) | 105 (0) | 0 | (12, 13), (3, 9), (9, 8) | 3 / 2,186 |
| 46 | 16 (53) | 105 (0) | 0 | (24, 16), (26, 11), (25, 8) | 3 / 2,258 |
| 56 | 18 (68) | 9 (0) | 9 | (13, 16), (15, 8) | 3 / 2,319 |
| 66 | 22 (68) | 24 (0) | 24 | (8, 24), (16, 8) | 3 / 2,529 |
| 76 | 25 (67) | 5 (0) | 5 | (21, 29), (6, 18), (17, 4) | 3 / 2,403 |
| 86 | 43 (67) | 1 (0) | 1 | (23, 40), (8, 23), (24, 8) | 3 / 2,338 |

- **Grain reaches c1.** Merchants 2, 26 and 123 consigned there; the mill (219), malthouse (221) and porridge kitchen
  (227) bought grain in 25 of the 61 weeks, 657 units in all (shelf lots and filled requests together).
- **The three facilities run:** weeks with an output change, t27-86: flour 23 (before 1), malt 5 (before 1), porridge 11
  (before 0).
- Still no dealer at c1 or c2. About 105 units lay on c1's shelf through t26-t49 under a title the facilities did not
  buy from (not a merchant's; the lacks stayed open beside them); not looked into.
- The price is rising again at the end (25 -> 43 over t76-86) with the shelf nearly empty.

### 6. Gates
```
cargo fmt --all --check                                                    clean
cargo clippy --workspace --all-features --all-targets -- -D warnings      clean (exit 0)
cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/merchant/) | test(/production/) | test(/input_reach/) | test(/wholesale/) | test(/consign/) | test(/markets::/) | test(/requests/) | test(/facility/) | test(/input_/) | test(/dealer/) | test(/lack::/)'
     Summary [  41.559s] 445 tests run: 445 passed, 1417 skipped
```
Clippy first failed on the WIP commit (9 findings: nesting in two tests, `filter_map` with `bool::then`, three functions
one line over the limit after the new job field); all fixed without `allow`.
- Technical errors of the change: none left in what was run.
- Recorded values changed by the rule change: not measured (default suite, replay and golden not run). Expected to
  differ wherever facilities lack inputs: merchants now consign, dealers bid for facilities, loads are capped.
- Failing already on base 49ee4eed: not measured.

### Open questions for the lead
1. **Price rule of a near-empty cell (answer 1, item 3).** In the probe the shelf price was above every facility's cap in
   22 of the 59 weeks with a lack (t28, 30, 35, 37, 38, 42-44, 47, 49, 53, 55, 56, 69, 73, 75, 80, 81, 83-86), for
   example t84 price 33 against the best cap 19, t86 43 against 40. Merchant lots lay unsold beside an open lack in 45
   weeks; in 15 of them the price was above every cap (9 units of merchant 123 through t53-65, 5 units of merchant 26
   through t67-82). Large lots did sell (t50: 105 consigned at price 15, 80 bought the next week). So the rule does not
   stop the supply, but it leaves small remainders unsold and lets the price climb again when the shelf is nearly empty.
   Should a consigned lot be offered at no more than the cap it was brought for, or should the price of a cell stop
   following bids above what its buyers can pay? Not changed here.
2. In 30 of those 45 weeks the price was at or below the best cap and the lot still did not sell while a lack was
   recorded (for example t58: 9 units at price 16, mill lack 10 at cap 19). Not explained; it may be a facility that
   buys only a full run, or a lack that counts units it then cannot buy. Wanted: a look at the production side?
3. With loads capped at the lack, a lack of 10-25 units may not pay a trip (fee, upkeep for 2 turns). No trip was made
   in t56-65 and t74-86 although lacks stayed open. Is "never more than the lack" meant per trip, or may a merchant
   bring several weeks of a standing lack?
4. Open point 4 above (grain on the road is not counted): leave, or reserve the room when a merchant loads for it
   (needs state that is saved)?
5. Option C (request `spendable` priced at the inflated own-cell price) is still only noted. In the sample world the
   request board already carries this demand, which is why the first carrying test could not go red.

END OF CLOUD RUN 1

## Cloud run 2

Order 2 of the lead (answers to the five open questions of Cloud run 1). Base 96ae619b. Code commit ec5f135.
**Four neighbouring tests are red on this head** (section 4): they are a consequence of the Q3 decision and were
not edited. Read section 4 first.

### 1. Q2: why a lot at or below the best cap lay unsold beside an open lack
Concrete week (temporary log in `note_lack`, job turn 57 = printed week t58 of the run-1 probe; c1 cell 849, shelf
9 units of Merchant 123, price 14):

| facility | week's need | held | on offer in reach | run guard at price 14 | recorded lack (units, cap) |
|---|---|---|---|---|---|
| mill 219 | 23 (25 less 2 held) | 2 | 9 | cost 350 >= value 348: fails | (14, 13) |
| malthouse 221 | 25 | 0 | 9 | fails, cash 596 | (16, 8) |
| porridge kitchen 227 | 19 | 0 | 9 | cost 266 < value 370: passes | (10, 19) |

Two causes, both in production:
1. **A run is all or nothing** (`inputs_in_stock`): a facility buys nothing unless every input line's whole need
   is in reach. The kitchen could pay 19 for the 9 units at 14 but needed 19 units, so it bought none. This is the
   rule of a run, not changed.
2. **Defect: the same shelf unit was netted from the lack of every facility in reach.** The three lacks were
   10 + 14 + 16 = 40, the real shortfall 67 - 9 = 58. A merchant that delivered the recorded lack in full still left
   a facility short of its run, and the lot then lay unsold: the 30 "at or below the best cap" weeks.

Fix (shared code, `production/job/lack.rs`): `LackBook` holds the week's lacks and, per cell, the units already
counted for a facility; `claim` counts a unit on offer for one facility only, in the order the facilities run (the
order they buy). A recorded lack is now what the facility still needs for its run after the units it can really
take. `ProductionJob::facility_lack` is a `&mut LackBook`.

Red before (claim switched off, then restored):
`cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/merchant_facility_demand/) | test(/lack::/)'`
-> `8 tests run: 6 passed, 2 failed`: unit test `lack::tests::a_unit_on_offer_is_counted_for_one_facility_only`
(left 9, right 0) and integration test `a_unit_on_the_shelf_covers_the_lack_of_one_facility_only` (two scenes, 0 and
9 units unsold there: the lacks differed by 27, three facilities, instead of 9). Green with the fix: `8 passed`.

Not covered by the fix, left as they are: the price side (a lack whose cap is below the shelf price is still
recorded; the lot is then unsold because of Q1), and the all-or-nothing run.

### 2. Q3: the load cap is the facilities' room
`FacilityLack` got `room`: `max(week's need, input store cap - held) - units on offer counted for this facility`,
store cap = `units(k, capacity_output(f)) * store_cap_weeks`, all grades of the input. Only facilities that lack
this week and can pay (cap > 0) have a lack, hence a room. `FacilityDemand::room(cell)` sums it.
- `ConsignRooms::add` takes `lack.room` as a band's units: what a merchant may consign in a cell and
  `units_worth_there` (the load cap of `weigh_route`/`weigh_bid`) are now the room, never above it.
- Everything else stays "smaller, never larger": the dealer's facility bands (`with_facility_lacks`) keep the
  week's lack (`units`), the cap of a unit is unchanged.
- `tests/merchant_facility_demand.rs`: `play` now asserts every turn `lacked <= room`, `bought <= room`,
  `consigned + to_dealer <= room` and `to_dealer <= lacked`.

### 3. The 105 units on c1's shelf t26-t49
Five lots of Merchant(26) (9 + 40 + 12 + 13 + 31), all **pledged** (`pledged_by` 105, `owned_by` 0): collateral
of a secured bill (`agents/credit/secured.rs`, released after `bill_weeks`). Pledged units are not for sale, and
`buyable_units` does not count them, so the lacks rightly stayed open. Released at t50, 80 bought at t51. Not the Q2
defect; nothing changed.

### 4. RED: four request-board tests, consequence of Q3 (not edited, question for the lead)
`requests_merchants::{delivery_pays_escrow_and_returns_bond, late_delivery_forfeits_bond_to_poster,
bankrupt_merchant_releases_its_lot, save_mid_delivery_resumes_identically}` fail at "took a lot": the merchant no
longer takes the request. Scene numbers (temporary log): facility 0 needs 40 a week, store cap 320, holds 0, nothing
on offer, cap 31, source price 18; the request is 20 units at 4 x price. Before, the consign trip was worth 40 units;
with the room it is worth 320 units at up to 31, and it outscores the 20-unit request. The tests assert the
mechanics of a taken lot (escrow, bond, bankruptcy, save); their premise is that the request is the best deal.
I did not touch them (a test of a rule, and the request-board lane's). Options, lead's call:
- A. keep Q3, the request lane adapts the scenes (larger reward or a facility without store room);
- B. value only the week's lack at the cap and the rest of the room lower (each later week of waiting bears
  another week's commission, storage and spoilage); with these numbers the trip still beats the request;
- C. cap the load at the room but score the trip on the week's lack only (the rest is carried only when the hold
  is free);
- D. back to the week's lack as the cap (Cloud run 1 behaviour, request tests green).

### 5. Probe after the change (data/free seed 1, t26-86, same table; probe deleted again)
`cargo nextest run -p fes-sim --lib --all-features --run-ignored only --no-capture -E 'test(probe_c1_grain)'`:
`1 test run: 1 passed`. Run 1 in brackets.

| turn | c1 Mid grain price | c1 shelf | c1 facility lacks (units, cap) | c2 price / shelf |
|---|---|---|---|---|
| 26 | 15 (16) | 228, 205 of it pledged (110) | (29, 16), (11, 14), (23, 10) | 3 / 1,898 |
| 36 | 17 (11) | 227 (105) | (21, 16), (17, 15), (24, 14) | 3 / 2,267 |
| 46 | 33 (16) | 227 (105) | (14, 31), (25, 13), (23, 12) | 3 / 2,395 |
| 56 | 39 (18) | 164 (9) | - | 3 / 2,515 |
| 66 | 43 (22) | 16 (24) | (7, 41), (21, 15), (26, 13) | 3 / 2,654 |
| 76 | 46 (25) | 16 (5) | (15, 46), (10, 45), (23, 16) | 3 / 2,605 |
| 86 | 51 (43) | 59 (1) | - | 3 / 2,416 |

| over t26-86 | run 2 | run 1 |
|---|---|---|
| weeks with a lack | 54 | 59 |
| of them, price above every cap | 36 | 22 |
| weeks facilities bought from the shelf / units | 12 / 419 | 25 / 657 |
| output-change weeks: flour / malt / porridge | 13 / 4 / 12 | 23 / 5 / 11 |

**This seed is not better with the change; flour is worse.** What the trace of `weigh_route` towards cell 849
showed (temporary, removed):
- The room of the cell is 580-950 units. Before t26 Merchant 26 loaded 205 units in one trip (run 1: 105) and
  consigned them; all 205 were then pledged for a secured bill and off sale until t55. When they were released the
  three facilities bought every week (t56-60).
- From t26 to t82 almost no group at c2 could load: the groups that weighed the trip had budget 0 (Merchants 27, 2,
  30, 71, 74: `budget 0 q 0` week after week) while the trip was worth 14-62 a unit against a cost of 6-9. The next
  load came at t83 (Merchant 2, 132 units). So the limit in this run is merchants' coins and the pledge, not the cap.
- Lots of Merchant 123 (9) and Merchant 30 (6) lay the whole run; the mill bought around them (t60: 6 units of
  Merchant 28 behind them) and they are not netted from the lacks either (t61: lack 22 of a need of about 23), so
  count and purchase agree; why these two owners' lots are not buyable was not established.
- One seed, one cell: the starting state at t26 already differs from run 1, so the table shows the two runs, not
  the effect of one change.

### 6. Answers kept as ordered
- **Q1** price rule: not changed. Numbers above (price above every cap in 36 of 54 lack weeks; run 1: 22 of 59).
- **Q4** known limit: grain on the road is not counted against a lack or a room (no new saved state); two groups
  can load for the same room in the same weeks, and the second finds less room on arrival and carries the rest on.
- **Q5** option C: nothing here.

### 7. Gates
```
cargo fmt --all --check                                                    clean
cargo clippy --workspace --all-features --all-targets -- -D warnings      clean (exit 0)
cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/merchant/) | test(/production/) | test(/input_reach/) | test(/wholesale/) | test(/consign/) | test(/markets::/) | test(/requests/) | test(/facility/) | test(/input_/) | test(/dealer/) | test(/lack::/)'
     Summary [  43.081s] 447 tests run: 443 passed, 4 failed, 1417 skipped     (the four of section 4)
```
Full default suite, replay, golden, long runs: not run (lead's order). No fixture re-recorded.

### New questions for the lead
1. Section 4: which of A-D for the request tests?
2. A consigned load can be pledged by its owner for a secured bill and is then off sale for the bill's term while
   the facilities it was carried for go without (205 units, 30 weeks here). Should units consigned for facilities be
   barred from pledging, or is that the owner's right?
3. With the room as the cap a group can sink its whole budget into one cell's shelf and sit at budget 0 until the
   facilities buy it week by week. Is that wanted?

END OF CLOUD RUN 2

## Cloud run 3

Order 3 of the lead: option D. Base 1c682279. Code commit 45210ad.

### 1. What changed
- The room is out again: `FacilityLack` is `{cell, units, cap}`, `FacilityDemand::room` is gone, `ConsignRooms`,
  `markets.rs` and `demand.rs` are as at 96ae619b. The load cap (`units_worth_there`) and what a merchant may
  consign are the week's lack. No field or helper that only served the room is left.
- Kept: `LackBook` (a unit on offer counted for one facility only, in the order the facilities run) and its two
  tests (`lack::tests::a_unit_on_offer_is_counted_for_one_facility_only`,
  `merchant_facility_demand::a_unit_on_the_shelf_covers_the_lack_of_one_facility_only`).
- `tests/merchant_facility_demand.rs` `play` asserts per turn, as in run 1: coins kept, `bought <= lacked`,
  `consigned + to_dealer <= lacked` (which holds `to_dealer <= lacked`). Against 96ae619b the file differs only by
  the new test.
- The request-board tests were not edited and are green.
- Price rule, all-or-nothing run, pledged lots: untouched.

### 2. Gates
```
cargo fmt --all --check                                                    clean
cargo clippy --workspace --all-features --all-targets -- -D warnings      clean (exit 0)
cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/merchant/) | test(/production/) | test(/input_reach/) | test(/wholesale/) | test(/consign/) | test(/markets::/) | test(/requests/) | test(/facility/) | test(/input_/) | test(/dealer/) | test(/lack::/)'
     Summary [  42.846s] 447 tests run: 447 passed, 1417 skipped
```
Full default suite, replay, golden, long runs: not run. No fixture re-recorded.

### 3. Probe (data/free seed 1, t26-86; probe deleted again)
`cargo nextest run -p fes-sim --lib --all-features --run-ignored only --no-capture -E 'test(probe_c1_grain)'`:
`1 test run: 1 passed`.

| turn | c1 price: run 3 / run 2 / run 1 | c1 shelf (of it pledged): run 3 / run 2 / run 1 | run 3 lacks (units, cap) | c2 price / shelf, run 3 |
|---|---|---|---|---|
| 26 | 10 / 15 / 16 | 150 (144) / 228 (205) / 110 (105) | (20, 11), (17, 8) | 3 / 1,819 |
| 36 | 16 / 17 / 11 | 90 (80) / 227 (205) / 105 (105) | (13, 15), (29, 12), (24, 8) | 3 / 2,188 |
| 46 | 17 / 33 / 16 | 81 (74) / 227 (205) / 105 (105) | (11, 16), (25, 16), (25, 8) | 3 / 2,297 |
| 56 | 42 / 39 / 18 | 76 (73) / 164 (0) / 9 | (5, 37), (21, 17), (24, 8) | 3 / 2,333 |
| 66 | 31 / 43 / 22 | 90 (73) / 16 (0) / 24 | (20, 26), (8, 8) | 3 / 2,374 |
| 76 | 54 / 46 / 25 | 73 (73) / 16 (0) / 5 | (15, 54), (3, 41), (22, 4) | 3 / 2,226 |
| 86 | 61 / 51 / 43 | 73 (73) / 59 (0) / 1 | (12, 61), (16, 42), (25, 8) | 3 / 2,188 |

(Run 1's pledged column: 105 for t26-46 as found in run 2, section 3; not measured for its later rows.)

| over t26-86 | run 3 | run 2 | run 1 |
|---|---|---|---|
| weeks with a lack | 60 | 54 | 59 |
| of them, price above every cap | 34 | 36 | 22 |
| weeks facilities bought from the shelf / units | 18 / 468 | 12 / 419 | 25 / 657 |
| output-change weeks: flour / malt / porridge | 16 / 5 / 10 | 13 / 4 / 12 | 23 / 5 / 11 |

Reading: run 3 lies between run 2 and run 1, and is still below run 1 on purchases and flour although the only
difference to run 1 is the Q2 fix. Seen in the run-3 lines:
- 73 units of Merchant 123 (five lots) were pledged for the whole run, 144 units of the shelf at t26; the shelf that
  facilities could buy was 0-17 units in most weeks.
- The price is above every cap in 34 weeks (run 1: 22) and climbs to 61 at t86 (run 1: 43): with the Q2 fix the
  recorded lacks are larger (the true shortfall), and the price of the near-empty cell rises faster. This is the
  Q1 matter, left as ordered.
- One seed and one cell; the runs differ from before t26, so the columns show three runs, not isolated effects.

### 4. CI of PR 22 (not fixed here, lead's call)
- On head 1c682279 the `engine` job fails to compile the merge with the base: the base `claude/plan4a-impl` (now
  64f948b, 10 commits ahead of this branch's base 49ee4eed) has a new `agents/production/seed.rs` that builds a
  `ProductionJob` without `facility_lack`. The fix is one line there (`facility_lack: &mut Default::default()`)
  after merging the base into this branch. I did not merge the base unasked: it would move the review head by ten
  foreign commits.
- On head 96ae619b the job failed in `fes-data/tests/config.rs` (recorded C# config values); this branch changes
  nothing under `fes-data` or `data`.

Question: shall I merge `claude/plan4a-impl` into this branch and add the field in `seed.rs`?

END OF CLOUD RUN 3

## Cloud run 4

Order 4 of the lead. Base c640df0e. Merge commit 0e0330c (`origin/claude/plan4a-impl` at 64f948b9, no conflict),
code commit 9c5907a.

### 1. Merge and the seed purchase
- `agents/production/seed.rs::with_job` builds a `ProductionJob` over one facility's lines to run `buy_seed`. It now
  gets `facility_lack: &mut LackBook::default()`, a book of its own that is dropped with the job.
- Why: `buy_seed` -> `buy_seed_line` -> `owned_inputs` / `buy_input` never reaches `note_lacks` (only
  `bid_for_inputs` and `bid_from_plan` call it, in the weekly run), so a seed purchase records no lack; and with a
  book of its own it cannot count a unit against the week's book either. The week's book lives in
  `ProductionSystem`'s `Week` and is moved out at `FacilityDemand::publish`; nothing outside the weekly job can reach
  it.
- Where the two changes meet: the same shelf, at different times in the turn. The pipeline sorts by (phase, order):
  production (phase Production, publishes the demand) -> merchants (phase Agents) -> subsidies, investment and state
  projects (phase Finance); the last three call `buy_seed`. **Merchants read the demand published in the same turn,
  not last week's.** (Corrected in run 6, finding 5: the first version took the registration order for the run order.)
  A seed purchase comes after the merchants have read the week's demand, so it changes no lack they read; the next
  weekly job sees the smaller shelf and records the full lack. Left as it is, no state added.
- A standing founded facility's seed line is an ordinary input line in the weekly job and records a lack like any
  other; that is wanted (merchants bring its seed good).

### 2. Pledged lots (read-only; nothing changed)
Code path:
1. `credit::secured::finance_consignments` (weekly): every NPC merchant with a working-cash shortfall
   (`cash_short_consignors`) tenders "its own available domestic lots" (`finance_candidates`), whatever they were
   brought for; `finance_lot` -> `draw_bill` pledges the units (`MarketStore::pledge`) for a bill due in
   `credit.bill_weeks` (8).
2. Pledged units are off sale: `buyable_units` leaves them out, so a facility cannot buy them and its lack rightly
   stays open.
3. `service_bills` (weekly): at the due date a recourse bill takes what the borrower's cash holds (`pay_bill`);
   while a balance is left, `settle_collateral` sells the pledge **only to a dealer's bid** (`dealer_bid`); then
   `miss_payment`. `close_bill` (the only caller of `release_pledge`) runs when the balance is 0, or, without
   recourse only, when the pledge is gone. There is no rollover and no new bill: a mature recourse bill with a
   balance simply stays, with its pledge.
4. So in a market without a dealer, a pledge is released only when the borrower has the coins.

Numbers (probe line of the bills on cell 849, c1 Mid grain; run 3 and run 4 are identical):

| bill | borrower | lender | face | pledged units | first seen | due | end |
|---|---|---|---|---|---|---|---|
| 17 | Merchant 26 | Group 91 | 54 | 71 | t18 | t25 | balance 18 at t33, closed t34 (9 weeks late) |
| 18 | Merchant 123 | Group 91 | 6 | 5 | t19 | t26 | open at t86, balance 6 |
| 19 | Merchant 123 | Group 91 | 4 | 5 | t20 | t27 | open at t86, balance 4 |
| 20 | Merchant 123 | Group 91 | 6 | 38 | t21 | t28 | open at t86, balance 6 |
| 21 | Merchant 123 | Group 91 | 4 | 25 | t22 | t29 | open at t86, balance 4 |
| 26 | Merchant 2 | Group 91, then 92 | 50 | 7 | t34 | t41 | closed t46 |
| 34 | Merchant 26 | Group 91 | 4 | 1 | t45 | t52 | closed t53 |

- Merchant 123: cash 0 from t23 to t86. Its 73 units are held for 20 coins of debt, 57 to 60 weeks past due at t86;
  at the shelf price (10 at t26, 61 at t86) they are worth 730 to 4,453 coins, and the facilities beside them had
  an open lack in 60 of the 61 weeks with caps up to 61. One sale of two units at the end would pay all four bills.
- At t26 the pledged 144 of 150 units are bills 17-21 (71 + 73).
- The lots are merchants' own-title lots on a shelf without a dealer. Before the fix that shelf held 0 units in
  every probed week (section 1 of this report), so they are lots consigned for the facilities' lack; the probe does
  not record a lot's purpose, so this is inferred, not read from the lot.

**Question for the lead.** A lot consigned for a facility's lack can be pledged by its carrier the week it runs
short of cash, and in a market without a dealer it then stays off sale until the carrier has coins, which it cannot
earn from that lot. Here: 73 units, 20 coins, the whole run. The secured-bill rules were not touched. Possible
directions, none chosen: (a) a pledged unit stays buyable by a facility and the sale pays the bill first
(`fill_pledged` already does this for a collateral order); (b) units consigned for a lack are not finance
candidates; (c) `settle_collateral` may sell a mature bill's pledge to a facility with a lack, not only to a dealer.

### 3. Gates
```
cargo fmt --all --check                                                    clean
cargo clippy --workspace --all-features --all-targets -- -D warnings      clean (exit 0)
cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/merchant/) | test(/production/) | test(/input_reach/) | test(/wholesale/) | test(/consign/) | test(/markets::/) | test(/requests/) | test(/facility/) | test(/input_/) | test(/dealer/) | test(/lack::/) | test(/seed/)'
     Summary [  52.108s] 493 tests run: 493 passed, 1405 skipped
```
Full default suite, replay, golden, long runs: not run. No fixture re-recorded. The known red
`fes-data/tests/config.rs` of the base was left.

### 4. Probe, fourth column (data/free seed 1, t26-86; probe deleted again)
`1 test run: 1 passed`. Run 4 gave the same lines as run 3 in every probed week: the merged base changes nothing
on this seed and cell.

| turn | c1 price: run 4 / 3 / 2 / 1 | c1 shelf (of it pledged): run 4 / 3 / 2 / 1 | run 4 lacks (units, cap) | c2 price / shelf, run 4 |
|---|---|---|---|---|
| 26 | 10 / 10 / 15 / 16 | 150 (144) / 150 (144) / 228 (205) / 110 (105) | (20, 11), (17, 8) | 3 / 1,819 |
| 36 | 16 / 16 / 17 / 11 | 90 (80) / 90 (80) / 227 (205) / 105 (105) | (13, 15), (29, 12), (24, 8) | 3 / 2,188 |
| 46 | 17 / 17 / 33 / 16 | 81 (74) / 81 (74) / 227 (205) / 105 (105) | (11, 16), (25, 16), (25, 8) | 3 / 2,297 |
| 56 | 42 / 42 / 39 / 18 | 76 (73) / 76 (73) / 164 (0) / 9 | (5, 37), (21, 17), (24, 8) | 3 / 2,333 |
| 66 | 31 / 31 / 43 / 22 | 90 (73) / 90 (73) / 16 (0) / 24 | (20, 26), (8, 8) | 3 / 2,374 |
| 76 | 54 / 54 / 46 / 25 | 73 (73) / 73 (73) / 16 (0) / 5 | (15, 54), (3, 41), (22, 4) | 3 / 2,226 |
| 86 | 61 / 61 / 51 / 43 | 73 (73) / 73 (73) / 59 (0) / 1 | (12, 61), (16, 42), (25, 8) | 3 / 2,188 |

| over t26-86 | run 4 | run 3 | run 2 | run 1 |
|---|---|---|---|---|
| weeks with a lack | 60 | 60 | 54 | 59 |
| of them, price above every cap | 34 | 34 | 36 | 22 |
| weeks facilities bought from the shelf / units | 18 / 468 | 18 / 468 | 12 / 419 | 25 / 657 |
| output-change weeks: flour / malt / porridge | 16 / 5 / 10 | 16 / 5 / 10 | 13 / 4 / 12 | 23 / 5 / 11 |

END OF CLOUD RUN 4

## Cloud run 5

Order 5 of the lead. Base 0ad3ea11, code commit dbc39ba. A pledge is a lien, not a lock.

### 1. What was built
- **Lot book** (`economy/markets/lots`). Two readings of a lot: *on offer* (units less reservations) for buyers, *free*
  (units less reservations and pledges, at least 0) for the owner. `Pledge` has a new `sold`: pledged units a buyer took
  whose proceeds have not reached the bill yet. `take` moves them there; the payment of the seller claims them once;
  a cancelled purchase of the player's input window puts them back under the pledge.
- **Money** (`agents/credit/liens.rs`). `Liens` holds the bills while a job has the columns, takes the bill's part out of
  the seller's proceeds and gives the bills back; bills at balance 0 then go through `close_bill` as before.
  `fill_pledged` / `fill_collateral` use the same `Liens::pay`; there is no second waterfall.
- **Payment sites**, each right after the seller is credited: the shared cash sale (`settlement/charges.rs`: spot and
  standing orders, supply, treasure, metal, defence, the player's window and trade), household consumption, facility
  inputs and seed, merchants' purchases and replacements, the aggregate flow and imports, facility requests, ventures.
  Household consumption had its own copy of the cash sale for markets without charges; it now takes the shared one.

### 2. Checked and stated
- **Which units go first.** Lots keep today's order. Inside a lot the free units go first, then the pledged ones, the
  oldest bill first. While free units go, the bill's cover (units and balance) is unchanged and the owner keeps those
  proceeds. An older lot that is pledged is still sold before a younger free one.
- **How much a bill gets.** The price of its own units, capped by the balance and by what the seller received. In a sale
  that mixes free and pledged units of one lot, market charges fall on the free part first.
- **Never more than the balance**; the rest goes to the owner. A seller with negative cash still pays: the bill is paid
  out of the proceeds, not out of the wallet.
- **Order of the two legs.** The order says "interest, then balance". The existing path books principal (`Repay`)
  first and the discount (`Interest`) last, and `check_sale_journal` asserts it. I kept it, so all payments of a bill
  book alike. The coins per sale are the same either way; only the split of a *partial* payment differs.
  **Question: keep it, or turn it round for every bill payment?**
- **50% face cap** and all drawing rules: unchanged. An owner cannot draw a second bill on pledged units, nor withdraw them.
- **`settle_collateral` at maturity** sells what is left. It skips pledged units that an order has reserved.
- **Without recourse:** sales pay it the same way; at maturity only the balance still open is written off (test).
- **Save and load.** Market store version 15 writes `sold`; versions 1-14 still load. A save with sold units that no open
  purchase explains is refused.
- **Statistics.** `CreditStats.bills_paid` counts sale payments at the next credit pass; until then the sum is not saved.

### 3. Who sees what now
Buyer readings, pledged units now **in**:
- Lack book and reach of the facilities (`production/job.rs` `buyable_units`, others' part), seed (`production/seed.rs`).
  The published lack is therefore smaller by the pledged units on the shelf.
- Price rule's stock (`pricing/mod.rs` `owned_units`), the pricing surveys and shelf offers, `stats/prices.rs`. The rule
  itself is unchanged; it reads a larger stock than before where goods are pledged.
- Merchants' reading of a cell: `available_to` (search, bids, requests), `needs.rs`, aggregate flow, imports,
  `flow_requests.rs`.
- `contract_system.rs`, `supply_week.rs` spot stock, `merchant_vehicles.rs`, `order_system.rs`, `ventures.rs`,
  `defense.rs`, `metal_purchases.rs`, `investment.rs`, `requests/post.rs`, `agency/offer.rs`, `opportunities.rs`, the
  forecasts (`bid_pass.rs`, `demand_forecast.rs`) and `settlement.rs` quotes and shelf stock.

Owner readings, pledged units still **out**: `owned_by`, `buyable_units` own part, `withdraw_owned*`, named lots,
`finance_candidates`, `collateral_value`, `pledge`, title transfer.

Two owner paths read the shelf through a buyer's quote and would have taken pledged units; both now read free units:
`scenario/stock.rs` (starting shelf, with a test) and `remote_sale/opening.rs` (a firm's own shelf input, no test of its own).

### 4. Tests
Red on the old rule, green now (7 of 7; run with the old `src` and the new tests):
- `lien_sales`: a sale pays the bill to the coin; a sale larger than the balance; free units first; a seller in debt;
  without recourse; half-sold pledge after a reload.
- `merchant_facility_demand`: the review's scene (carrier with cash 0, two bills due, no dealer): the facility buys
  the 20 pledged units, the lender gets 70 = both faces, both bills close, coins kept every turn.

Not red before: `lien_sales::a_mixed_run_of_weeks_keeps_every_coin`. It passed on the old rule in its first form, which sold
no pledged unit; it now sells some every week and asserts that. The new lot-book unit tests (cancel, claim once, overlap
with a reservation) were not run on the old code.

Changed because the rule changed (no recorded fixture among them, none re-recorded):
- `owned_lots::pledged_units_keep_their_owner_and_intake_price_through_loss_and_reload`: a buyer's quote finds the 8
  pledged units (was: none).
- `lots::tests::one_reading_of_a_cell_...`: 14 buyable units, one of them pledged (was 13).
- `lots::tests::custody_survives_...`: store version 15 (was 14).

### 5. Gates
```
cargo fmt --all --check                                                    clean
cargo clippy --workspace --all-features --all-targets -- -D warnings      clean (exit 0)
cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/merchant/) | test(/production/) | test(/input_reach/) | test(/wholesale/) | test(/consign/) | test(/markets::/) | test(/requests/) | test(/facility/) | test(/input_/) | test(/dealer/) | test(/lack::/) | test(/seed/) | test(/secured/) | test(/bill/) | test(/credit/) | test(/lien/) | test(/scenario/) | test(/opening/)'
     Summary [ 285.039s] 611 tests run: 611 passed (2 slow), 1299 skipped
```
Full default suite, replay, golden, long runs: not run.

### 6. Probe, fifth column (data/free seed 1, t26-86; probe deleted again)
`1 test run: 1 passed`.

| turn | c1 price: run 5 / 4 / 2 / 1 | c1 shelf (of it pledged): run 5 / 4 / 2 / 1 | run 5 lacks (units, cap) | c2 price / shelf, run 5 |
|---|---|---|---|---|
| 26 | 10 / 10 / 15 / 16 | 9 (0) / 150 (144) / 228 (205) / 110 (105) | (30, 9), (14, 8) | 3 / 2,019 |
| 36 | 19 / 16 / 17 / 11 | 15 (0) / 90 (80) / 227 (205) / 105 (105) | (14, 16) | 3 / 2,066 |
| 46 | 17 / 17 / 33 / 16 | 2 (0) / 81 (74) / 227 (205) / 105 (105) | (25, 18), (27, 18), (25, 8) | 3 / 2,193 |
| 56 | 38 / 42 / 39 / 18 | 1 (0) / 76 (73) / 164 (0) / 9 | (22, 41), (21, 25), (24, 6) | 3 / 2,292 |
| 66 | 64 / 31 / 43 / 22 | 1 (0) / 90 (73) / 16 (0) / 24 | (20, 62), (9, 43), (25, 8) | 3 / 2,452 |
| 76 | 58 / 54 / 46 / 25 | 24 (0) / 73 (73) / 16 (0) / 5 | none | 3 / 2,307 |
| 86 | 39 / 61 / 51 / 43 | 2 (0) / 73 (73) / 59 (0) / 1 | (10, 17), (22, 13) | 3 / 2,184 |

(Run 3 is left out: it equals run 4.)

| over t26-86 | run 5 | run 4 | run 2 | run 1 |
|---|---|---|---|---|
| weeks with a lack | 57 | 60 | 54 | 59 |
| of them, price above every cap | 31 | 34 | 36 | 22 |
| weeks facilities bought from the shelf / units | 16 / 396 | 18 / 468 | 12 / 419 | 25 / 657 |
| output-change weeks: flour / malt / porridge | 14 / 6 / 10 | 16 / 5 / 10 | 13 / 4 / 12 | 23 / 5 / 11 |
| weeks (whole run) with a bill open on the cell at the week's end | 7 | 69 | - | - |

Reading:
- The defect is gone on this cell: five bills were seen at a week's end (all Merchant 26), all closed, the last by t36, each
  before its due week. No lot stays off sale; at the probed weeks nothing is pledged.
- **The facilities did not get more grain: 396 units against 468, flour 14 weeks against 16.** The shelf is now nearly
  empty (1-24 units), so in this run the cell is short of deliveries, not of released stock, while c2 still holds
  about 2,200 units at price 3. The price still passes every cap in 31 of 57 weeks. I did not trace why merchants do
  not bring more; it is the matter of Q1 and the trip rules, not of the bills.
- One seed and one cell; the runs part before t26, so the columns show separate runs, not isolated effects.

END OF CLOUD RUN 5

## Cloud run 6

Order 6, on 4f03db8a. The question of run 5 is answered: every payment on a bill goes to the principal (`Repay`) before
the discount (`Interest`); kept, now tested.

### 1. Finding 1 (blocker): fixed
- Test first: `receipts::lien_tests::cancelling_the_earlier_of_two_purchases_leaves_the_later_ones_lien` plays the
  review's sequence with player commands. Red on 4f03db8a: 7 units pledged after the cancel, 4 expected.
- Cause: `Pledge.sold` was shared by all purchases of a lot.
- Fix: an open purchase owns its liens. `hold_owned` returns them (`HeldLien { bill, sequence, units }`), the escrow of
  the receipt keeps them, `cancel_receipt` puts back exactly those (`repledge`), and the settlement hands exactly
  those to `claim_liens` (`sell_held_liens`). `Pledge.sold` now lives only from the taking or settlement of a sale to
  its payment.
- A bill closed while a purchase is open claims nothing from it and takes no unit back.
- Save: `agents.receipts` version 3 holds the liens; a version 2 receipt loads without any (a pledged unit was not for
  sale then). `Pledge.sold` is no longer saved, so `economy.markets` is back at version 14, the version of the
  base. **A save made by this branch at version 15 (runs 5 to 6) does not load any more**; none is in the repository.
- Refused at load: liens above the units the purchase took, on a lot it did not take, on a bill never drawn or in
  another cell, without units, or that do not fit back under the bill. Not detectable: a save from which a lien was
  left out (the pledge is then only smaller).

### 2. Tests added
| Asked for | Test |
|---|---|
| charges above the bill's part, with and without recourse | `receipts::lien_tests::charges_above_the_bills_part_...`: rent 180 of 200, the bill gets 20, 0 units pledged, 80 left; at due it stays (recourse) or is written off |
| a facility buys pledged units inside a job | there since run 5: `merchant_facility_demand::a_facility_buys_pledged_grain_...` (the review lists the file as unread) |
| a merchant buys pledged units inside a job | `merchant_facility_demand::a_merchant_that_loads_pledged_grain_pays_the_bill_on_it` |
| old save with pledges | `lots::tests::a_save_of_an_older_version_with_pledges_loads`: the lot book, versions 8-14. Not version 7 (the writer cannot write it), not a whole save; versions 1-6 have no pledges |
| principal before discount on a sale | `lien_sales::a_sale_pays_the_principal_before_the_discount`: 80 + 18 `Repay`, then 2 `Interest` |
| 1 against 4 workers | `lien_sales::weeks_with_an_open_lien_are_the_same_for_any_worker_count`: 3 weeks, equal saves |
| finding 1, both orders | `lien_tests` (also with a reload before and after the cancel) and `lots::tests::each_open_purchase_keeps_...` |
| unexplained liens | `lien_tests::a_save_with_liens_no_purchase_explains_is_refused` (five cases) |

Finding 4: `service_bills` asserts that no sale of pledged units is unpaid and no open purchase holds a lien.
Three lot-book tests of run 5 that split one purchase into partial cancels or claims were replaced by tests on whole
purchases, because the record they checked is gone. Not added: a foreign buyer of a pledged lot, the 50% face cap.

### 3. Finding 5
Corrected in "Cloud run 4", section 1.

### 4. Diagnosis: why merchants bring no more grain (nothing changed; probe deleted)
Same run as before (data/free seed 1), t27-86, cell 849 (c1). Logged every trip choice at a neighbour of c1. All 72
weighings of grain for c1 were at c2 (node 13), at buying price 3.

**Cause 6, the budget, binds in 44 of the 56 weeks with a lack.** The group's coins less two weeks of upkeep are 0 or a
few coins.

| Weeks | What happened at c2 |
|---|---|
| 34 | the groups that weighed grain for c1 had a budget below one unit (nearly always 0) |
| 8 | every group that chose there had 0 coins, so it weighed nothing |
| 2 | budget 26 and 23: 3 units, profit -40 and -13 |
| 6 | a group could load grain and took a better trip |
| 6 | a group loaded grain: 45, 54, 61, 48, 51, 51 units |
| 4 | no lack (not among the 56) |

The six causes of the review:
1. Load capped at the lack: 4 of the 6 loads (t33, 73, 74, 82). In the 6 weeks of a better trip the cap made the
   grain trip smaller in at least t31, 67, 69 and 77 (12-48 units, budget 338-3,002), so it helped the other trip win.
2. Small load does not pay: 2 weeks, and there the budget made it small, not the lack.
3. Value 0 because of the cap: 0 weeks; with a lack the unit was always worth 12-68 against a cost of 5-9 (buying, toll, road). (The price
   above the caps stops the facilities' buying, not the trip.)
4. Lack smaller after Part B: not the limit; 12-82 units were lacking in every week with a lack. Not measured apart.
5. Consigning refused or a dealer paying as much: 0 weeks (never abroad, dealer's offer always 0).
6. Budget: 44 weeks.

- Across the whole map 16-34 merchant rows a week (28 on average) stood at a trip choice with 0 coins, so the
  shortage of coins is not special to c2.
- One seed, one cell. I did not trace why the groups are without coins.

**For the lead to decide:** the grain is there, the lack is known and the trip pays (a unit is worth 12-68 there for a cost of 5-9), but the
groups at c2 have no coins to buy with. Raising the load above the lack would not help in those 44 weeks. Should a
group without coins get a way to load (for instance the c2 owner's grain on consignment or credit), or is its poverty to
be looked at first? No rule was changed.

### 5. Gates
```
cargo fmt --all --check                                                  clean
cargo clippy --workspace --all-features --all-targets -- -D warnings    clean (exit 0)
package filter of run 5 | test(/receipt/) | test(/purchase_cancel/) | test(/trade/)
     Summary [ 271.450s] 714 tests run: 713 passed (3 slow), 1 failed, 1204 skipped
```
The one failure was the new test for old saves, which asked the writer for a format it cannot write (version 7). After
it only test code changed (that test and a clippy fix in `lien_tests.rs`); then
`test(/lien/) | test(/receipts/) | test(/lots::/) | test(/merchant_facility_demand/) | test(/purchase_cancel/) | test(/secured/)`:
`129 tests run: 129 passed`. The large filter was not run again. Full default suite, replay, golden, long runs: not run.

END OF CLOUD RUN 6

## Cloud run 8

The Antigravity review of run 6 (`agy2-review.md`). All four findings are correct. For each, a test failed first for the
stated reason and passes now.

| Finding | Fix | Test that failed first |
|---|---|---|
| 1. A cancel after a purchase of units both reserved and pledged | `repledge` (`lots/pledges.rs`) bounds by the lot's units less what is pledged, and no longer by `free_units` | `lien_tests::a_purchase_of_reserved_and_pledged_stock_goes_back` (8 pledged, 6 reserved by the order system, 4 bought: preview, cancel, with and without save and load); `lots::tests::a_held_purchase_of_reserved_pledged_units_...` |
| 2. The lender and guarantor could overflow | `funds_cover` (`receipts/validation.rs`) also checks the lender and guarantor of every bill with a held lien | `lien_tests::a_save_whose_lender_or_guarantor_has_no_room_is_refused` |
| 3. `repledge` took an agency lot | It refuses one | `lots::tests::liens_go_back_only_on_the_bills_own_lots_within_their_units` |
| 4. Unknown receipt versions were read | `read_book` accepts versions 2 and 3 only | `lien_tests::a_book_is_read_in_its_known_versions_only` |

- Finding 2: every payee must have room for all open purchases together **plus** the faces of the guaranteed bills they
  name. This is a little stricter than needed, so accounts that coincide are safe. It matters only within a few
  coins of `i64::MAX`.
- Finding 4: version 1 is refused too. It saved a deposit's bank as a nation, and the reader has taken that number as an
  account code since version 2, so it was misread. No test or fixture in the filter below used version 1.

**Rule, stated by a test:** when two open purchases hold liens of one bill and the first closes it, the second pays the
owner in full (`a_purchase_that_settles_after_its_bill_closed_pays_the_owner`).

Other tests added (they passed at once): cancel both purchases in either order; one purchase over two lots and two
bills, cancelled and settled; an open escrow in a version 2 book (written without liens); the `can_restore` refusal, in
the lot book and at load (`a_lien_on_a_lot_its_bill_cannot_hold_is_refused`).

### Gates
```
cargo fmt --all --check                                                clean
cargo clippy --workspace --all-features --all-targets -- -D warnings   clean (exit 0)
large package filter of run 6, after the last code edit
     Summary [ 271.167s] 723 tests run: 723 passed (2 slow), 1204 skipped
```
Full default suite, replay, golden, long runs: not run.

END OF CLOUD RUN 8

## Cloud run 7

Why merchant groups stand at a trip choice with 0 coins. Diagnosis only: no rule, value or fixture changed, and the
probe is deleted. data/free, 86 weeks, whole map (128 merchant rows), seed 1; seed 2 for comparison. "Row" is one
merchant group. Goods are valued at the market price where they are.

### Answer
There are three separate causes. Only the first loss of coins is about values; staying at 0 is mostly structure.

1. **Employed rows (about 90 of 128) end at 0 coins as their normal state.** They pay upkeep from their own
   coins first; once these are gone the employer pays upkeep, tolls and fees, and nothing refills the row. But `try_start_trip` returns at `cash <= 0` (`merchants/job_search.rs:95`) before it weighs a trip or a carriage
   request, so they stand idle.
2. **Bankruptcy blocks itself with a cart.** The first attempt puts the row's cart on the shelf. The next unpaid
   wages are financed by a bill on that cart. Nobody buys the cart, the bill stays open, and an open bill refuses bankruptcy.
3. **A bank loan on cargo nobody here buys.** The row cannot sell where it stands, often cannot leave, gets no second loan, and the
   open loan refuses bankruptcy.

### 1. The life of the coins
By the start rule (`capital_start`) a row has 100 (43 rows), 500 (32), 1,800 (42) or 9,500 (11) coins. Seed 2: 47, 27, 39,
15. Rows on their own account hold exactly that at t0; some employed rows hold less (from 72 in seed 1, 69 in seed 2).

| Start rule | Rows that reach 0 (seed 1) | Seed 2 |
|---|---|---|
| 100 | 40 of 43 | 42 of 47 |
| 500 | 29 of 32 | 23 of 27 |
| 1,800 | 25 of 42 | 19 of 39 |
| 9,500 | 8 of 11 | 6 of 15 |

Most reach 0 between t2 and t11. 26 rows never do (38 in seed 2).

Rows on their own account, all 86 weeks:

| Out | Seed 1 | Seed 2 |
|---|---|---|
| goods bought | 56,554 | 40,003 |
| tolls (`Tax`) | 55,406 | 39,003 |
| route fees (`Fee`) | 46,128 | 48,271 |
| upkeep (`Wage`) | 32,630 | 27,786 |
| surplus levy | 15,851 | 31,263 |
| cover premiums | 11,518 | 11,690 |
| loan repayment | 4,981 | 1,739 |
| stolen (`Seizure`) | 4,593 | 1,036 |
| **all out / all in** | **228,145 / 178,106** | **203,726 / 193,566** |

- Income in seed 1: households 99,571, facilities 50,163, association support 13,298, loans 6,538, cover claims 4,271.
- In weeks 1-26 of seed 1 they bought goods for 41,842 and sold for 30,194, and paid 43,967 in fees and tolls. The road cost more than
  all the goods sold.
- Dividends and storage charges are not listed apart; they were not among the large items.

**The 13 rows that stood at a trip choice at c2 with no coins (seed 1).** The last column covers the ten weeks up to the first 0.

| Row | Start | First 0 | Weeks at 0 of 87 | Spent on |
|---|---|---|---|---|
| 2 | 1,800 | t26 | 39 | tolls 531, upkeep 450, goods 415, fees 370, stolen 278; sold 1,094 |
| 3 | 100 | t2 | 83 | upkeep 96 |
| 25 | 9,500 | t6 | 79 | goods 7,840, fees 913, tolls 884 (1,390 more unpaid); sold nothing |
| 26 | 9,500 | t15 | 32 | goods 1,901, fees 1,769, tolls 1,481; sold 551 |
| 27 | 100 | t37 | 50 | upkeep 38 (226 more unpaid) |
| 28 | 1,800 | t11 | 22 | fees 1,542, goods 987, tolls 582; sold 434 |
| 30 | 1,800 | t9 | 72 | fees 881, goods 702, tolls 252; sold nothing |
| 31 | 1,800 | t8 | 47 | goods 1,200, fees 347, tolls 292; sold nothing |
| 7, 24, 36, 75, 80 (employed from t0) | 500-1,800 by the rule; 221-395 in fact | t10-t31 | 43-76 | nearly all upkeep (54-300), week by week until it is gone |

### 2. Where the wealth is at 0 coins
**Employed rows** (4,900 row-weeks at 0; seed 2 4,664): 4,216 of them (3,761) hold no goods at all. Their employer has coins:
the median was 489-2,647 over the run, although a few employers were also at 0 at t86.

**Rows on their own account:**

| What the row has | Seed 1, row-weeks | Seed 2 | At t86 (seed 1 / 2) |
|---|---|---|---|
| a bank loan and cargo on board | 538 | 207 | 6 / 3 |
| a cart on the shelf, pledged to a bill | 352 | 313 | 12 / 4 |
| nothing | 221 | 118 | 3 / 0 |
| a cart on the shelf, no bill | 0 | 67 | 0 / 2 |
| other | 20 | 8 | 0 / 0 |
| **all** | **1,131** | **713** | **21 / 9** |

- Goods less debts are worth 300 coins or more in 470 of 1,131 row-weeks (204 of 713), less than 300 in 383 (334), and
  nothing or negative in 278 (175). So about 40% (29%) are rich in goods and the rest are poor.
- The cargo is on board, not on a shelf: median 1,344 coins (1,404). Free shelf goods are negligible.
- 292 trip choices at 0 coins had cargo and stayed (66 in seed 2). After its sales here the rest was worth 0 at that
  place: no household need, dealer offer or consigning room was left. I did not separate these three.
  - 245 (62) had no route with a gain.
  - 42 (3) had a paying route, but `lasts_the_trip` (`job_sales.rs:198`) refused it: no coins for the cost, and too many
    weeks below zero.
- The rest of the own-account choices at 0 were empty rows: 534 (411).

### 3. Is there a way back?
| Way | At 0 coins |
|---|---|
| Selling the cargo | Works, and is the main way: 42,408 (15,678) coins came in from purchases in the week after a week at 0 |
| Consigned goods | Same path; needs a facility that lacks the good |
| Carriage requests, a new trip | Refused before they are weighed (`job_search.rs:95`), employed or not |
| Upkeep and route fee | The unpaid part is only noted, never collected later |
| Tolls | The unpaid part is a debt and takes later coins first (`intermediation/arrears.rs:37`) |
| Association support | Own-account members only; 1,797 (245) coins after a week at 0 |
| Secured bill | Only for this week's unpaid wages and only on a free lot on a shelf. 1,025 row-weeks short: 964 had no lot, 61 drew, none was refused. Seed 2: 615, 575, 40 |
| Bank loan | 834 requests: 808 had limit 0, because only cargo is collateral (`bank_npc.rs:427-428`); 26 lent. Seed 2: 816, 797, 19. A row with a loan gets no second (`:422`) |
| Bankruptcy | Tried 923 times on 45 rows, completed 0 times. Seed 2: 723 times on 41 rows, completed 2 |

Why bankruptcy did not complete (`merchants/bankrupt.rs`):

| Reason | Seed 1 | Seed 2 |
|---|---|---|
| open bill (`:210`) | 309 | 252 |
| open bank loan (`:205`) | 307 | 85 |
| both | 51 | 11 |
| the owner group lacks the starting coins (`:129`) | 96 | 9 |
| goods, a vehicle or a shelf lot left (`:99`, `:219`) | 160 | 364 |

**The cart (cause 2), step by step.** Rows 1 and 3 in seed 1 show it at t6, rows 16, 18 and 33 at t8:
1. After five weeks below zero, `list_remaining_assets` puts the cart on the nearest shelf (`:249`) and that attempt ends.
2. By the end of that week the lot is already pledged to a bill for its unpaid wages (25 of 26 lots; 26 of 27 in seed 2). The row
   then has at most 49 coins, and is soon at 0 again.
3. Those markets had no weekly demand for carts in 1,219 of 1,234 lot-weeks (1,373 of 1,405), and no facility ever lacked one, while
   1-17 carts stood there.
4. The bill has recourse, so it is never written off (`credit/secured.rs:666`). It blocks every later attempt.

26 rows got such a cart lot in seed 1 and 23 still have it at t86 (27 and 23 in seed 2).

**The loan (cause 3).** After the grace period the bank takes cargo only while the row stands at home's continent, and only what has a
bid there (`bank_npc.rs:220-246`). What has no bid stays with the row, and so does the loan. 23 of 26 loans lasted 13
weeks or more (17 of 19), the longest 80 (82). Row 126 owed 15-19 coins on cargo worth 36 for 60 weeks, 55 of them at 0.

### 4. How wide
| Turn | 4 | 13 | 26 | 39 | 52 | 65 | 78 | 86 |
|---|---|---|---|---|---|---|---|---|
| Seed 1, all rows at 0 (of 128) | 24 | 59 | 69 | 80 | 79 | 77 | 84 | 90 |
| of them on own account | 5 | 15 | 16 | 15 | 12 | 11 | 15 | 21 |
| Seed 2, all rows at 0 | 19 | 57 | 63 | 69 | 72 | 69 | 74 | 76 |
| of them on own account | 8 | 14 | 11 | 7 | 10 | 11 | 7 | 9 |

- It starts in the first weeks and grows to 70% (59%) of all rows. The growth is mostly in employed rows.
- There were 153 (131) spells at 0, and 90 (76) are still open at t86. Of those, 56 + 21 (45 + 25) have lasted 13 weeks or more
  (employed + own account at their start).
- Of the trip choices at 0 coins, 1,301 of 2,129 (1,298 of about 1,778) are employed rows without cargo that stay. In
  number this is the largest cause.

### 5. Reading
**Structure with no exit (or almost none):**
- The `cash <= 0` return for employed rows, whose costs somebody else pays.
- A cart listed by bankruptcy, then pledged: the attempt creates its own obstacle.
- A loan whose cargo has no bid here, together with `lasts_the_trip`.
- Bankruptcy needs every debt closed first, and nothing closes a recourse bill or a merchant loan of a row without coins.

**Values to balance (why coins reach 0 in the first place):**
- Fees and tolls against the margin: over the run they are 101,534 of 228,145 coins paid out (87,274 of 203,726).
- 100 starting coins against 10-50 upkeep a week, which last 2-10 weeks.
- Loading nearly all coins into one cargo (row 25: 7,840 of 9,500 before its first sale).
- The surplus levy (15,851 and 31,263).

**Not known:** how much each cause would free if it were removed alone; which of need, dealer and consigning room fails
for the unsold cargo; whether employed rows would find paying trips if they were allowed to look. Two seeds, 86 weeks.

**On the question of run 6** (goods on consignment or credit for a group without coins): it would not reach employed
rows, which return before any purchase is weighed. For rows of causes 2 and 3 it would add a claim to those
that already block them.

END OF CLOUD RUN 7

## Cloud run 9

`origin/claude/plan4a-impl` (14e4a1d) is merged: merge commit **a9b69a2**. **No conflicts**; git joined
`tests/common/mod.rs` and `tests/main.rs` by itself. No rule, value, test or fixture was changed.

```
cargo fmt --all --check                                                clean
cargo clippy --workspace --all-features --all-targets -- -D warnings   clean (exit 0)
cargo nextest run --workspace --all-features --no-fail-fast
     Summary [ 465.784s] 2043 tests run: 2042 passed (4 slow), 1 failed, 112 skipped
```
**The suite is not green.** GitHub CI on a9b69a2 fails only in the four known C# parity tests, and stops there. Long gate,
replay, golden and benches: not run.

### The failure
`stock_market::funds_sell_short_while_heated_and_cover_after`, line 686: "the funds sold short".

**It does not come from the merge.** It comes from this branch, since order 4 (a bisect of the branch names dbc39ba, pledged
goods stay on sale). It was missed because no earlier run used the full suite.

| Commit | Result |
|---|---|
| `origin/claude/plan4a-impl` | passes |
| cd5f632 (this branch before the merge) | fails |
| parent of dbc39ba / dbc39ba | passes / fails |

**Cause: the test's starting state, as far as I can see, and not the short-selling rule.**
- The branch does not touch `fund_shorts.rs` or this test. The test runs a real world for 30 weeks and then relies on
  the coins the fund happens to hold. Those are 24 coins on dbc39ba and 53 on its parent.
- With 53 coins the margin allows 2 shares of the first facility. With 24 it allows 1 share at most of any.
- A sale of 1 share never succeeds here: `take_for_security_above` (`bond_desk.rs:260-268`) rounds each town's part down, so the
  parts add up to less than one share price and the sale is 0. That rounding is older than this branch.
- Tried in a throwaway copy: with 300 or 1,000 more coins in the fund (booked in `coin_supply`), the whole test passes on the merged
  code, including the buy-back and coin conservation.
- Not traced: why pledged goods on sale leave this fund with 29 fewer coins after 30 weeks.

### For the lead to decide
1. The test: may I give the fund 1,000 issued coins before the market heats, as `short_world` already does for the towns? No
   assertion changes. I left it alone because order 9 allows a fix only for a failure the merge caused.
2. The rounding: should a fund with room for one share be able to sell it? That is a rule, so it is only noted here.

END OF CLOUD RUN 9

## Cloud run 10

Run on Claude Opus. Commit **78f5c0b**. **The full default suite is green.**

`stock_market::funds_sell_short_while_heated_and_cover_after` now gives the fund 1,000 issued coins before the market heats, booked in
`coin_supply` as `short_world` does for the towns, with one comment line on why. No assertion, rule or other file changed;
`bond_desk.rs`, `fund_shorts.rs` and `asset_prices.rs` are untouched.

```
cargo fmt --all --check                                                clean
cargo clippy --workspace --all-features --all-targets -- -D warnings   clean (exit 0)
stock_market tests
     Summary [ 187.831s] 27 tests run: 27 passed (4 slow), 1992 skipped
cargo nextest run --workspace --all-features --no-fail-fast
     Summary [ 498.218s] 2043 tests run: 2043 passed (4 slow), 112 skipped
```
Failures: none. GitHub CI on 78f5c0b still fails in the four known C# parity tests, which the default profile leaves out,
and stops there. Long gate, replay, golden and benches: not run.

Left open, as ordered: the rounding in `bond_desk.rs` (a sale of one share can come to 0), and why the fund holds fewer coins since
order 4 (for the balancing pass).

END OF CLOUD RUN 10
