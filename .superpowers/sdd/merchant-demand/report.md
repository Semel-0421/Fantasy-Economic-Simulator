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
