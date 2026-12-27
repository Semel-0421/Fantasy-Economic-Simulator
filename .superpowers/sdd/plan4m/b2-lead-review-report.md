# B2 market half: lead review report (both lists)

Branch `claude/plan4b-b2-lots`, dd2aafb..bed730f, pushed. No PR, no merge.

## First list
- Item 1, route list: done, 76ebf62, `.superpowers/sdd/plan4m/sovereign-lot-routes.md`. It has 191 call sites, one row each. Every site that can see a sovereign lot is on one of five paying routes: production, domestic flow, flow requests, player, households. `job_search.rs` and `job_freight/replacement.rs` use closed forms only (`units`, `available_to_lean`, `quote`, `consume`), and their fast paths are gated by `!has_sovereign`. No paying bug was found.
- Item 2, route cases: done, 76ebf62. Each route below finds 0 in a cell of sovereign stock only. With 1 ordinary unit beside 1 sovereign unit at 25, it buys 1 and spends 25.
  - Detailed merchant: `system::sovereign_route_tests::detailed_merchant_never_buys_a_sovereign_lot`.
  - Vehicle replacement: `custody_transit_tests::sovereign_replacement_tests::raid_replacement_never_buys_a_sovereign_lot`. The replacement must buy exactly the units lost, so this case uses the loss L in ordinary units at the fixture price of 9, not 1 unit at 25.
  - Defence: `metals_lots::defence_never_buys_a_sovereign_lot`.
  - Standing order: `metals_lots::standing_order_never_buys_a_sovereign_lot`.
  - Venture: `metals_lots::venture_never_loads_a_sovereign_lot`.
  - Contract spot procurement: `supply_dispatch::contract_procurement_never_buys_a_sovereign_lot`.
  - Partial removal, reload and both preview restores keep (1, 2): `metals_lots` helper `mix_survives_removal_reload_and_previews`.
  - Import at its cutoff: `sovereign_flow_tests::import_at_its_cutoff_never_takes_a_sovereign_lot`. `units_before` and `quote_before` give 1 for 1 ordinary + 1 sovereign. The buying case uses 2 ordinary units, because the fixture flow imports nothing from a single unit even with no sovereign lot present (fixture sizing, checked).
- Item 3, agency case: done, e90e6e0, `household_buys_a_sovereign_lot_beside_an_agency_lot`. At a floor of 100 the sovereign unit sells first and both sellers are paid. At 99 the agency lot is neither counted nor bought. The second exchange pair is left for the join.
- Plan sentence: done, e90e6e0, added to Task 3A in .md and .ko.md.

## Second list
- Fix 1, price step: done, 5e22231, `reprice::tests::sovereign_stock_steps_the_price_as_ordinary_stock`, covering the serial and surveyed paths. `CellTitles.open` is the closed count plus sovereign lots on local sale, used by `step_cell` and `step_survey`. Before the fix a noble-only cell stepped to 16, like an empty cell, against 19 for an ordinary lot.
- Fix 2, one `nation_sale_paid` per nation: done, 843a599. `restore` sums by nation in a BTreeMap and calls in nation order. The flow test asserts two fills of one nation give `[(n, 40)]`. `flow_requests.rs` still calls once per fill at the payment; that route has no purses to restore.
- Fix 3, requests and forecast: done with a deviation, 1e91b5a. Please confirm. The literal `open_units_where(cell, poster, ..)` would also drop the poster's own lots. `grain_farm`, `produce_farm`, `gear_foundry`, `toolsmith` and `lathe_works` take as input a good they also make, so the literal form would change shipped postings and the start fixtures, which is your stop condition. Built instead: `post::fillable_units` = `owned_units` + the sovereign lots that pass flow_requests' continent test (`MarketStore::open_sovereign_units`, 0 at once for a cell without sovereign lots). It is used in `post.rs`, `town.rs` and `demand_forecast.rs`. Without sovereign lots the counts are unchanged, and no fixture was touched. Tests: `requests_post::a_nobles_lot_covers_a_facilitys_input_before_it_posts`, `requests_town::a_nobles_lot_ends_the_towns_shortage_streak`, `forecast_output_market::forecast_stock_counts_a_nobles_lot`.
- Fix 4, one eligibility test: done, 6a91df0, `sovereign_tests::open_count_before_the_cutoff_tests_every_owner_as_the_quote`. It failed first with count 7 against quote 5. The count still takes no buyer, because the carrier is unknown when it is asked. A doc comment says it is an upper bound and that `move_owned` takes the quantity again through the quote.
- Fix 5, write guard: done, 97e0c11. The allowance has its own comment, and the "Version three" comment is back above `agents/purses.rs`.
- Test `unpayable_fill_is_dropped_before_anything_moves`: done, 76ebf62, `production_skips_an_unheld_owner`, a real `ProductionSystem` run. The unheld owner is made by moving the noble's seat after intake, because admission refuses an off-continent owner.
- Test `owner_is_paid_on_every_route_that_asks`: done, 76ebf62, `facility_pays_a_noble_for_its_input` and `sovereign_flow_tests::aggregated_flow_pays_a_noble_once_per_sale`. Each asserts one journal transfer per sale.
- Load refusals: done, 76ebf62, `lots::sovereign_load_tests`. It has `sovereign_lots_consign_sovereign_would_refuse_are_refused_on_load` (off continent, id out of range, other grade, off its capital, in agency), `a_sovereign_custodian_is_refused_on_load` and `a_lawful_sovereign_lot_loads`. Each case checks both `validate_sovereign_lots` and `Simulation::load`. The map has no second capital on a continent: that case asserts `None` and tests "off its own capital" with another market of the continent. The other-continent case now uses `expect`.
- Test `step_records_and_previews_carry_the_queue`: done, 76ebf62. It covers the record after the pricing system, the replay with only pricing ported and with all but pricing ported, and `closed_local_count_skips_sovereign_and_foreign_stock` before and after the reload. The record shows 3 left and 7 queued (rows 3+2+2), not 4 and 6, so the test asserts `(10 - sold, sold)`. Also seen: a foreign lot counts as local until `open_week` or a load refreshes `foreign_sales`. That is not a sovereign issue; please confirm it is intended.
- Test `sovereign_lots_are_saved_and_loaded`: done, 76ebf62, `partly_filled_lot_is_saved_and_loaded` (4 of 10 sold, then save and load; 6 left, still closed).
- Receipts check (report only): it was partly missing and is now added, e5541e4, `receipts::validation_tests::an_open_purchase_holds_only_admitted_sovereign_lots`. `can_settle` already checked the owner range and continent through `lot_owner_currency`. It did not check grade or capital. New `admits_fill` in `lots/sovereign.rs` is shared by `validate_sovereign_lots` and `receipts::validate`.

## Found by the new gate
- `owned_lots::rejects_corrupt_lots_and_loads_old_stock_without_inventing_owners` had been failing since dd2aafb and was outside that gate. Version 14 always writes the agency byte, the receipt tag and the queue count, so the tail is 19 bytes, not 13. Fixed the offset, bed730f.
- Gap, not fixed (outside scope): `agency::validate_shelf` does not refuse a contract whose consignor or custodian is sovereign. The terms check uses `lot_owner_currency`, which now answers for nobles and nations. Such a contract loads while its lots are off the shelf, for example in transit.

## Spoilage
- The only caller of `spoil_with_owners` is `economy/pricing/reprice.rs:447` (`apply_step`), and only when `stepped.loss > 0`.
- The loss exists only for a raw good with `decay_permille > 0`. The shipped value is 0 (`data/free/config.csv:241`, `data/fullscale/config.csv:239`), so the shipped game never reaches it.
- The loss is computed from `CellTitles::physical` = `physical_units`, which includes sovereign units. It falls only on non-sovereign lots, by largest remainder.

## Gate
- `cargo fmt --check`: OK.
- clippy `--workspace --all-targets --all-features -D warnings`: clean.
- nextest: every non-fes-sim package, fes-sim `kind(lib)`, and these integration modules: consignment*, input_reach, output_market, forecast_output_market, metals_lots, requests_*, supply_dispatch, systems_merchants, systems_pricing, systems_production, trader_margin, venture*, replay, stock_decay, preview_equals_applied, owned_lots, household_reach, immediate_trade, deferred_settlement, trade_receipts, receipt_tags, purchase_cancel, order_settlement, wholesaler_settlement.
- Result: 973 run, 957 passed, 16 failed. All 16 come from this environment, not from the branch:
  - 8 `replay::` and `fes-golden::recorded_step_files_equal_the_committed_ones`: the Git LFS step files are pointer files ("invalid gzip header").
  - 7 `fes-data` checks against C# values: data and fes-data are untouched since a448abb.
- Not run: the full suite, the long tests, the bench.
- Follow-up, agency on load: done, e0861d0. `agency::validate_shelf` refuses a contract whose consignor or custodian is `Noble` or `BankReserve`, wherever its lots are. Test: `agency::shelf_tests::a_contract_with_a_sovereign_party_is_refused_on_load_while_its_lots_travel` (each sovereign kind as each party, lots in transit; it failed first because the save loaded).
- Follow-up, plan sentence on fix 3: done, 6c3a5f1, in Task 3A (.md, .ko.md). Gate as before: fmt OK, clippy clean, 974 run, 958 passed, the same 16 environment failures (LFS step files, C# data checks).
