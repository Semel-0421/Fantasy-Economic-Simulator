# Sovereign lot routes: Task 0 / [User 12-13d] check list for Plan 4m Task 3A

This is the Task 0 / [User 12-13d] check list for Plan 4m Task 3A, read at commit dd2aafb (branch `claude/plan4b-b2-lots`, working tree not touched). It lists every production call site outside `engine/fes-sim/src/economy/markets/lots.rs` and `lots/` (paths below are relative to `engine/fes-sim/src/`) that reads or consumes the lot book. `#[cfg(test)]` modules, `*_tests.rs` files and `#[cfg(feature = "testing")]` shadow asserts are left out of the row count (a few are named in the notes). Classes: **closed** = skips sovereign lots (`is_sovereign` in the predicate, or `has_sovereign` routing a fast path to the slow one); **open** = admits a sovereign lot when the caller's `eligible` closure admits it; **owner-physical** = reads or withdraws by owner or physical total, so it sees sovereign stock only when the caller names a sovereign owner or asks for the physical total; **consume** = removes units that an earlier quote chose (a sovereign unit is consumed only if that quote was open); **refusal** = the form refuses or skips sovereign owners by itself. Where a row says "Yes", the payment column names the route that credits the seller. Anything I could not confirm is marked "unverified". Line numbers are the lines at this commit. Capacity or marker calls (`consign_room`, `reserve_for_foreign_settlement`) are listed last, one row per call site.

Payment route short names used below:
- **PAY-PROD**: `agents/production/job/purchase.rs:161` `pay_seller` (via `buy_input` :211). Noble: `SovereignPurses::noble_cash`; BankReserve: `bank_reserve[nation]`. Then `SovereignPurses::paid` (:226), and `SovereignPurses::restore` (`agents/production/mod.rs:230`) calls `nation_sale_paid`.
- **PAY-FLOW**: `agents/merchants/flow_job.rs:312` `pay_sellers`. Noble: `sovereign.noble_cash`; BankReserve: `national[id]`. Then `sovereign.paid` (:350), and `restore` (`agents/merchants/aggregate.rs:325`) calls `nation_sale_paid`.
- **PAY-REQ**: `agents/merchants/flow_requests.rs:344` `transfer_from_buffer` (escrow to seller), then `nation_sale_paid` at :357 for a BankReserve seller.
- **PAY-PLAYER**: `economy/settlement.rs` `settle_market_money` (:483) to `settle_quote_fills` to `settle_market_fill` (:614) to `cash_market_sale` (`economy/settlement/charges.rs:70`), which calls `nation_sale_paid` (:80) with the net paid (after commission and storage; both are 0 in the shipped config: `market.commission_permille` is not in `data/*/config.csv` and defaults to 0, and `storage_owed` is 0 for sovereign rows). Reached by `clear_direct_order` (immediate) and by `receipts/window.rs` `settle_open` (:96, `settle_held` :128, `settle_market_money` :135) for held purchases.
- **PAY-HOUSE**: `agents/purses_systems.rs:182` `settle_sale`: `cash_market_sale` (commission or storage on) or `transfer_from_buffer` (:218) plus `nation_sale_paid` (:231).

| File:line | Form called | Class | Can it see a sovereign lot? | How a sovereign seller is paid | Note |
|---|---|---|---|---|---|
| `agents/bank_system/pending_titles.rs:116` | `has_title` | owner-physical | Only if asked about a sovereign account (it asks about the prior owner of a title) | n/a | Yes/no on any title of one account; a statistic. |
| `agents/contract_system.rs:596` | `owned_units` | closed | No | n/a | Gap scan for contracts; counts non-sovereign stock only. |
| `agents/contract_system.rs:626` | `owned_units` | closed | No | n/a | Same scan for the target side. |
| `agents/contract_system.rs:644` | `owned_units` | closed | No | n/a | `agree_terms` stock; closed. |
| `agents/contract_system/supply_week.rs:212` | `owned_by(seller)` | owner-physical | No (seller is a company or merchant account) | n/a | The seller's own free units. |
| `agents/contract_system/supply_week.rs:216` | `quote_supply_spot` (→ `quote_settling_shelf`) | closed | No | n/a | `supply_spot = true`, so `quote_settling_shelf` takes arm `(false,false)` (`quote_owned_where`) or `(true,false)` (`quote_shelf`); both closed. |
| `agents/contract_system/supply_week.rs:219` | `eligible_owned_units(\|_\| true)` | closed | No | n/a | `!is_sovereign` in `lots.rs:392`. |
| `agents/contract_system/supply_week.rs:229` | `withdraw_owned_with_basis(seller)` | owner-physical | No | n/a | Withdraws the seller's own lots; `seller` is `account(row.seller)`, never a sovereign account (unverified for every row type, but the seat tables hold no such row). |
| `agents/contract_system/supply_week.rs:237` | `quote_supply_spot` | closed | No | n/a | As :216. |
| `agents/contract_system/supply_week.rs:240` | `clear_supply_spot` (→ `consume_owned`) | consume | No | n/a | Consumes the closed :237 quote. |
| `agents/contract_system/supply_week.rs:269` | `take_purchase` | closed | No | n/a | `quote_owned` (closed) then `consume_owned`. |
| `agents/credit/secured.rs:222` | `collateral_value` | refusal | No | n/a | Returns 0 for a sovereign owner (`pledges.rs:59`). |
| `agents/credit/secured.rs:241` | `pledge` | refusal | No | n/a | `is_sovereign(owner)` returns false (`pledges.rs:73`). |
| `agents/credit/secured.rs:416` | `storage_owed` | owner-physical | No | n/a | Keyed by the borrower; sovereign rows are refused by `validate_storage_owners`. |
| `agents/credit/secured.rs:451` | `pledged_units` | owner-physical | No | n/a | Units under a bill; a pledge can never hold a sovereign lot. |
| `agents/credit/secured.rs:468` | `consume_pledge_with_basis` | consume | No | n/a | Pledged lots are never sovereign. |
| `agents/credit/secured.rs:505` | `release_pledge` | owner-physical | No | n/a | Releases a pledge. |
| `agents/credit/secured.rs:515` | `pledged_units` | owner-physical | No | n/a | As :451. |
| `agents/credit/secured.rs:551` | `pledged_units` | owner-physical | No | n/a | As :451. |
| `agents/credit/secured.rs:564` | `release_pledge` | owner-physical | No | n/a | As :505. |
| `agents/credit/secured.rs:667` | `finance_candidates_in` | refusal | No | n/a | `!is_sovereign` in the filter (`pledges.rs:34`). |
| `agents/credit/secured.rs:670` | `finance_candidates_in` | refusal | No | n/a | Same, for the tail cells. |
| `agents/credit/secured.rs:716` | `collateral_value` | refusal | No | n/a | As :222. |
| `agents/defense.rs:168` | `eligible_owned_units(\|_\| true)` | closed | No | n/a | Defence valuation pass (buyer `BankReserve`); closed, so a nation never buys back its own crown stock. |
| `agents/defense.rs:189` | `take_purchase` | closed | No | n/a | Defence buy; the sellers are the non-sovereign owners the closed quote returns. Paid by `settle_market_purchase` (non-sovereign sellers only). |
| `agents/demand_forecast.rs:280` | `owned_units` | closed | No | n/a | Forecast stock; does not count sovereign supply. |
| `agents/demand_forecast.rs:645` | `ShelfView::owned_by` | owner-physical | No (buyer is a household account) | n/a | The household's own lots. |
| `agents/demand_forecast.rs:794` | `ShelfView::quote_owned_where` | closed | No | n/a | `LotBook::quote_where` is closed. Forecast of the shelf ignores sovereign stock that a real household purchase can buy. |
| `agents/demand_forecast/bid_pass.rs:735` | `owned_by` | owner-physical | No | n/a | Household's own lots. |
| `agents/demand_forecast/bid_pass.rs:804` | `quote_owned_where` | closed | No | n/a | Bid-pass forecast of the shelf; closed. |
| `agents/facilities/remote_sale.rs:200` | `quote_named_lot` | owner-physical | No | n/a | Not closed by itself: it takes `owner` from the caller. The caller passes `self.fill.owner`, a facility (`stock_with` keeps only `Account::Facility`, :393 and :396). |
| `agents/facilities/remote_sale.rs:319` | `withdraw_named_lot` | consume | No | n/a | Withdraws the facility lot just shipped. |
| `agents/facilities/remote_sale.rs:396` | `for_each_named_lot` | owner-physical | No | n/a | `keep` accepts only `Account::Facility` owners (:393); unreachable arm for any other owner. |
| `agents/facilities/remote_sale/opening.rs:785` | `quote_owned_where(\|_\| true)` | closed | No | n/a | Opening: closed. |
| `agents/intermediation/agency.rs:210` | `consign_agency` | refusal | No | n/a | Refuses a sovereign custodian (`lots.rs:313`) and, through `deposit`, a sovereign owner; the caller also rejects a sovereign consignor (:115). |
| `agents/intermediation/agency.rs:276` | `recall_agency` | consume | No | n/a | Selects lots with agency; a sovereign lot cannot have agency. |
| `agents/intermediation/agency.rs:601` | `release_agency` | consume | No | n/a | Custody release only. |
| `agents/intermediation/agency.rs:634` | `release_agency` | consume | No | n/a | As :601. |
| `agents/intermediation/agency.rs:662` | `titled_lots` | owner-physical | Yes (it lists every title) | n/a | Save validation; ignores lots without agency, so a sovereign lot is skipped at :831. |
| `agents/intermediation/agency/offer.rs:860` | `quote_shelf` | closed | No | n/a | `!is_sovereign` in `lots.rs:493`. |
| `agents/intermediation/hiring/valuation.rs:167` | `lots_owned_by(account)` | owner-physical | Only if `account` is sovereign (a seller or recipient of a company, never sovereign) | n/a | Owner walk for a succession valuation. |
| `agents/intermediation/hiring/valuation.rs:221` | `lots_owned_by(owner)` | owner-physical | As above | n/a | Same. |
| `agents/intermediation/relocation.rs:299` | `titled_lots` (`.any(owner == ..)`) | owner-physical | Yes (iterates all) but it asks about one company owner | n/a | Whether the owner still has a title. |
| `agents/intermediation/relocation/assets.rs:64` | `titled_lots` | owner-physical | Iterates all, but `company_title` (:113) returns false for any account other than Group/Merchant/Facility | n/a | A sovereign lot is skipped at :64-68. |
| `agents/intermediation/relocation/assets.rs:70` | `quote_named_lot` | owner-physical | No (after the :65 filter) | n/a | Only company-titled lots. |
| `agents/intermediation/relocation/assets.rs:194` | `withdraw_named_lot` | consume | No | n/a | Withdraws a quote taken at :70. |
| `agents/investment.rs:623` | `owned_units` | closed | No | n/a | Stock statistic. |
| `agents/investment.rs:638` | `owned_units` | closed | No | n/a | Stock statistic. |
| `agents/merchant_vehicles.rs:161` | `eligible_owned_units(\|_\| true)` | closed | No | n/a | Where to buy a load. |
| `agents/merchants/bankrupt/titles.rs:26` | `ShelfOwners::has_title` (index) | owner-physical | Only for a sovereign account | n/a | Not asked for a sovereign account. |
| `agents/merchants/bankrupt/titles.rs:38` | `has_title` | owner-physical | Same | n/a | Bankruptcy title check. |
| `agents/merchants/flow_job.rs:131` | `LotBook::open_units_before` | open | Yes, when `sells_here(owner, coin)` (:124): a sovereign seat on continent `coin` | PAY-FLOW | Domestic flow. Eligible = non-sovereign owner, or sovereign owner whose seat continent equals `coin`. |
| `agents/merchants/flow_job.rs:302` | `LotBook::quote_open_before` | open | Yes, same `sells_here` test | PAY-FLOW | Domestic quote of a carrier. |
| `agents/merchants/flow_job.rs:329` | `LotBook::consume` | consume | Yes, the fills of :302 | PAY-FLOW | `consume` queues one sovereign row per fill (`sovereign.rs:241`). Also consumes the closed import fills. |
| `agents/merchants/flow_job.rs:522` | `LotBook::units_before` | closed | No | n/a | Cross-currency flow; closed. |
| `agents/merchants/flow_job/imports.rs:131` | `LotBook::units_before` | closed | No | n/a | Import cap; closed. |
| `agents/merchants/flow_job/imports.rs:350` | `LotBook::quote_before` | closed | No | n/a | Import fills; closed, then consumed by `owners.pay_sellers` (:187), which can only see non-sovereign owners. |
| `agents/merchants/flow_requests.rs:148` | `quote_open_where` | open | Yes, when the owner's node is on the continent of the request's node (`continents[owner.node(w)] == continents[q.node]`) | PAY-REQ | Posted request. |
| `agents/merchants/flow_requests.rs:160` | `open_units_where` | open | Yes, same test | PAY-REQ | Availability. |
| `agents/merchants/flow_requests.rs:311` | `consume_owned` | consume | Yes, the fills of :148 | PAY-REQ | Pays at :344 and :357. |
| `agents/merchants/job.rs:631` | `owned_units` of cargo | n/a | n/a | n/a | `CargoTable`, not the lot book (listed because the name matches; not counted). |
| `agents/merchants/job_bids.rs:93` | `available_to` wrapper (→ `available_to_lean`) | closed | No | n/a | Merchant bid; closed via `job_search.rs:282`. |
| `agents/merchants/job_bids.rs:98` | `available_to` wrapper | closed | No | n/a | Same. |
| `agents/merchants/job_freight/replacement.rs:174` | `LotBook::quote` | closed | No | n/a | Reads `quote_before` (`!is_sovereign`, `lots.rs:909`). A replacement purchase for a carriage contract. |
| `agents/merchants/job_freight/replacement.rs:230` | `LotBook::quote` | closed | No | n/a | Same; the fills of :174 are re-quoted. |
| `agents/merchants/job_freight/replacement.rs:247` | `LotBook::consume` | consume | No | n/a | Consumes the closed :230 fills, so `queue_sales` writes no sovereign row. |
| `agents/merchants/job_requests.rs:138` | `available_to` wrapper | closed | No | n/a | Closed. |
| `agents/merchants/job_requests.rs:148` | `available_to` wrapper | closed | No | n/a | Closed. |
| `agents/merchants/job_requests.rs:207` | `available_to` wrapper | closed | No | n/a | Closed. |
| `agents/merchants/job_requests.rs:343` | `available_to` wrapper | closed | No | n/a | Closed. |
| `agents/merchants/job_search.rs:273` | `LotBook::units` | closed | No | n/a | `units_of_free_lots` skips sovereign; the fast path is gated by `!has_sovereign` (`queries.rs:107`). |
| `agents/merchants/job_search.rs:282` | `LotBook::available_to_lean` | closed | No | n/a | Falls back to `available_to` when `has_sovereign` (`queries.rs:121`), which skips sovereign lots (`reservations.rs:264`). |
| `agents/merchants/job_search.rs:489` | `LotBook::quote` | closed | No | n/a | `quote_before`; closed. |
| `agents/merchants/job_search.rs:492` | `LotBook::consume` | consume | No | n/a | Consumes the closed :489 fills; no sovereign row. |
| `agents/merchants/needs.rs:34` | `owned_units` | closed | No | n/a | Need estimate. |
| `agents/merchants/needs.rs:42` | `owned_units` | closed | No | n/a | Need estimate. |
| `agents/order_system.rs:276` | `release_order` | owner-physical | No | n/a | Reservation drop; a reservation holds no sovereign lot. |
| `agents/order_system.rs:340` | `quote_owned` | closed | No | n/a | Closed quote, which is why :342 can assert. |
| `agents/order_system.rs:342` | `reserve_order` | refusal | No | n/a | `assert!(!is_sovereign)` (`reservations.rs:68`). |
| `agents/order_system.rs:394` | `move_order` | owner-physical | No | n/a | Renumbers a reservation. |
| `agents/order_system.rs:420` | `release_order` | owner-physical | No | n/a | Gives back the reserved fills. |
| `agents/order_system.rs:430` | `consume_owned` | consume | No | n/a | Consumes reserved (never sovereign) fills; paid by `settle_fills` (non-sovereign only). |
| `agents/production/bankruptcy.rs:91` | `ShelfOwners::has_title` | owner-physical | Only for a sovereign account | n/a | Facility owner check. |
| `agents/production/bankruptcy.rs:92` | `has_title` | owner-physical | Same | n/a | Same. |
| `agents/production/bankruptcy.rs:297` | `has_title(Facility)` | owner-physical | No | n/a | Facility account. |
| `agents/production/job.rs:467` | `quote_open_where` | open | Yes, when `eligible_owner(f, owner)` (:447): a sovereign seat on the facility's continent | PAY-PROD | Input purchase quote. |
| `agents/production/job.rs:481` | `buyable_units` | open | Yes, same test | PAY-PROD | Counts `others` and `own` for the facility. |
| `agents/production/job/purchase.rs:75` | `withdraw_owned_with_basis(Facility f)` | owner-physical | No | n/a | The facility's own lots. |
| `agents/production/job/purchase.rs:104` | `consume_owned` | consume | Yes, the fills of `owned_inputs` | PAY-PROD | `buy_input` pays each fill. |
| `agents/production/job/reach.rs:80` | `owned_by(Facility)` | owner-physical | No | n/a | Own stock for the reach estimate. |
| `agents/purses_systems.rs:306` | `owned_by`, `held_by` | owner-physical | No (household owner) | n/a | Own stock of a household. |
| `agents/receipts/validation.rs:36` | `can_restore` | owner-physical | A sovereign lot among the bought fills could be restored (physical) | n/a | Save check of open receipts; the receipts' fills come from `quote_direct`, so they may be sovereign, and `with_returned` rebuilds them. Unverified: no test names this case. |
| `agents/receipts/validation.rs:172` | `tagged_lots` | owner-physical | No (tags belong to player consignments) | n/a | Receipt-tag consistency. |
| `agents/receipts/window.rs:128` | `settle_held` | consume | Yes, fills held by the player's purchase | PAY-PLAYER | Counts sold and queues one row per sovereign fill; the coins move at :135. |
| `agents/receipts/window.rs:156` | `restore_held` | consume | Yes (a cancelled hold returns a sovereign lot) | n/a (no sale) | Puts the units back at their own place. |
| `agents/requests/post.rs:382` | `owned_units` | closed | No | n/a | Decides whether to post a request. |
| `agents/requests/post.rs:396` | `owned_units` | closed | No | n/a | Same. |
| `agents/requests/town.rs:135` | `owned_units` | closed | No | n/a | Offered stock. |
| `agents/requests/town.rs:163` | `owned_units` | closed | No | n/a | Offered stock. |
| `agents/seeding/opening/opportunities.rs:560` | `eligible_owned_units` | closed | No | n/a | Opening opportunity scan. |
| `agents/seeding/opening/opportunities/survey.rs:243` | `titled_lots_in` | owner-physical | Iterates all; `scan_loads` (:275) keeps `Account::Facility` only | n/a | Opening scan. |
| `agents/seeding/opening/opportunities/survey.rs:263` | `titled_lots` | owner-physical | Same | n/a | Same. |
| `agents/seeding/opening/opportunities/survey.rs:282` | `quote_named_lot` | owner-physical | No (facility owners only) | n/a | Same. |
| `agents/start/balances.rs:117` | `lots.physical_units` | owner-physical | Yes (the physical total) | n/a | Start-up stock value for the money supply; includes sovereign units. Harmless as long as no sovereign lot exists at start (there is no production caller of `consign_sovereign`). |
| `agents/ventures.rs:308` | `eligible_owned_units(\|_\| true)` | closed | No | n/a | Venture outfit. |
| `agents/ventures.rs:322` | `quote_owned` | closed | No | n/a | Venture purchase quote. |
| `agents/ventures.rs:343` | `consume_owned` | consume | No | n/a | Consumes the closed :322 fills. |
| `agents/ventures.rs:429` | `owned_units` | closed | No | n/a | Choice of cell. |
| `commands/trade.rs:131` | `quote_direct` | open | Yes: `direct && local` (`settlement.rs:327`), seller on the market's continent and `spendable` | PAY-PLAYER | Player's direct purchase quote. |
| `commands/trade.rs:157` | `clear_direct_order` | consume | Yes | PAY-PLAYER | Immediate purchase; `consume_owned` at `settlement.rs:475`. |
| `commands/trade.rs:167` | `quote_direct` | open | Yes | PAY-PLAYER | Held purchase. |
| `commands/trade.rs:169` | `hold_owned` | consume | Yes | PAY-PLAYER | Takes the units now; nothing is sold or queued until `settle_open` (`settle_held`, `window.rs:128`). |
| `commands/trade/consignment.rs:94` | `title_units(player)` | owner-physical | No | n/a | Player's consignment. |
| `commands/trade/consignment.rs:117` | `owned_by(player)` | owner-physical | No | n/a | Same. |
| `commands/trade/consignment.rs:152` | `withdraw_cargo(player)` | owner-physical | No | n/a | The player's own withdrawal. |
| `commands/trade/consignment.rs:154` | `title_units(player)` | owner-physical | No | n/a | Same. |
| `economy/markets/storage.rs:112` | `titled_lots` (`assess_storage_week`) | refusal | Iterates all, skips sovereign at :114 | n/a | Storage is charged only to non-sovereign owners; `validate_storage_owners` refuses sovereign rows. |
| `economy/pricing/consumption.rs:128` | `withdraw_owned(buyer household)` | owner-physical | No | n/a | A household takes back its own lots first. |
| `economy/pricing/exchange_setup.rs:143` | `titled_cells_in` | owner-physical | Yes (cells with any lot) | n/a | Cell list for the survey. |
| `economy/pricing/exchange_setup.rs:157` | `survey_cell` | open | Yes (its `shelf_offer` part counts lots whose owner currency equals `home`, sovereign included) | PAY-HOUSE (for the later purchase) | Reads once the same cell counts that `cell_titles` and `shelf_offer` give. Sovereign lots are never foreign (`admits` forces the seat continent to equal the market's), so `note_foreign_lot` skips them. |
| `economy/pricing/foreign.rs:156` | `open_units_where` | open | Yes, `local` = owner's currency equals the market's | PAY-HOUSE | Domestic offer to a non-household buyer. |
| `economy/pricing/foreign.rs:174` | `shelf_offer` | open | Yes, same `local` test | PAY-HOUSE | Offer kept per cell for household buyers. |
| `economy/pricing/foreign.rs:269` | `shelf_fills` | open | Yes: `listed` admits sovereign only when its currency equals the market's (:246) | PAY-HOUSE | Price-step stock in `quote_stock` (foreign or agency mode). |
| `economy/pricing/foreign.rs:289` | `walk_shelf` | open | Yes, same `listed` | PAY-HOUSE | Household purchase walk when a currency or agency is involved. |
| `economy/pricing/foreign.rs:292` | `walk_owned_where` | open | Yes, `local` | PAY-HOUSE | Household purchase walk, home currency. |
| `economy/pricing/foreign.rs:304` | `next_fill` (local walk) | open | Yes | PAY-HOUSE | Reads the walk of :292. |
| `economy/pricing/foreign.rs:307` | `next_fill` (listed walk) | open | Yes | PAY-HOUSE | Reads the walk of :289. |
| `economy/pricing/mod.rs:438` | `owned_units` | closed | No | n/a | Stock read for the cell. |
| `economy/pricing/titles.rs:62` | `cell_titles` | open | Yes: `free` counts every local lot (sovereign too) and `physical` is the shelf total | n/a (statistic) | `free == 0` gates the household walk (`reprice.rs:130`); `owned` is closed; `physical` feeds the spoilage loss. |
| `economy/pricing/reprice.rs:149` | `next_fill` (via `Fx::next_fill`) | open | Yes | PAY-HOUSE | Household buying loop. |
| `economy/pricing/reprice.rs:166` | `titled_lot_count` | owner-physical | Yes (a count) | n/a | Probe counter. |
| `economy/pricing/reprice.rs:168` | `clip_fill` | consume | Yes (fill from the open walk) | PAY-HOUSE | Reduces a fill to the funded units. |
| `economy/pricing/reprice.rs:169` | `consume_owned` | consume | Yes | PAY-HOUSE | Writes a `ConsumptionSale` (seller = fill owner); `settle_sale` pays. |
| `economy/pricing/reprice.rs:446` | `titled_lot_count` | owner-physical | Yes (a count) | n/a | Probe counter. |
| `economy/pricing/reprice.rs:447` | `spoil_with_owners` | owner-physical | Computed from physical stock including sovereign units; removes only non-sovereign units | n/a | See "Spoilage". |
| `economy/pricing/reprice.rs:449` | `owned_by(household)` | owner-physical | No | n/a | Household remaining stock for the loss record. |
| `economy/settlement.rs:74` | `quote_named_lot` | owner-physical | No (it returns `None` unless the seller is `Account::Facility`, :63) | n/a | Wholesale to a trading company. |
| `economy/settlement.rs:104` | `quote_named_lot` | owner-physical | No | n/a | Same. |
| `economy/settlement.rs:148` | `replace_named_lot` | consume | No | n/a | Withdraws the facility lot and deposits it for the company (a sovereign buyer is refused by `deposit`). |
| `economy/settlement.rs:253` | `quote_settling_shelf` | open (only when `direct && local`) | Yes for `direct && local`; no otherwise | PAY-PLAYER | `quote_funded_order` : `(supply_spot, direct)` = (false,false) market order, (true,false) supply spot, (false,true) `quote_direct`. |
| `economy/settlement.rs:326` | `has_agency_stock` | owner-physical | n/a | n/a | Picks the arm. |
| `economy/settlement.rs:329` | `quote_open_shelf` | open | Yes: `listed` = `eligible` (continent of the seller equals the market currency and `spendable`) and `agency::listed_at` | PAY-PLAYER | Direct buy on a cell that has agency stock. |
| `economy/settlement.rs:330` | `quote_shelf` | closed | No | n/a | Non-direct order on an agency cell. |
| `economy/settlement.rs:331` | `quote_open_where` | open | Yes: `eligible` | PAY-PLAYER | Direct buy, no agency stock. |
| `economy/settlement.rs:332` | `quote_owned_where` | closed | No | n/a | Non-direct order: `order_system` (via `quote_with_funds`) and supply spot. |
| `economy/settlement.rs:340` | `owned_units` | closed | No | n/a | `shelf_stock` display. |
| `economy/settlement.rs:341` | `has_agency_stock` | owner-physical | n/a | n/a | Same function. |
| `economy/settlement.rs:346` | `quote_settling_shelf` `(true,false)` | closed | No | n/a | Agency lots of the display stock. |
| `economy/settlement.rs:383` | `storage_owed` | owner-physical | Called for a sovereign seller of a direct fill; returns 0 | PAY-PLAYER | `check_ordinary_receipts` also calls `preview_commission`; both are 0 in the shipped config. |
| `economy/settlement.rs:475` | `consume_owned` | consume | Yes, for a `quote_direct` quote; closed fills otherwise | PAY-PLAYER, or the closed route's own payer | `settle_market_order`. |
| `economy/settlement.rs:583` | `quote_owned` (`take_purchase`) | closed | No | n/a | Closed. |
| `economy/settlement.rs:585` | `consume_owned` (`take_purchase`) | consume | No | n/a | Consumes the closed :583 fills. |
| `economy/settlement/charges.rs:171` | `assess_storage_week` | refusal | Skips sovereign lots | n/a | See `markets/storage.rs:112`. |
| `economy/sovereign_sales.rs:29` | `take_sovereign_fills` | consume | Yes (the queue of sovereign sales) | no coins here | Books the title side once per row; "Moves no coins". |
| `scenario/stock.rs:75` | `quote_owned_where(\|seller\| seller == owner)` | closed | No | n/a | Scenario stock moves one owner's units; closed. |
| `scenario/stock.rs:88` | `LotBook::consume` | consume | No | n/a | Consumes the closed :75 quote. |
| `stats/inventory.rs:131` | `titled_lots` | owner-physical | Iterates all; `owner_group` returns `None` for sovereign (`inventory.rs:117`) | n/a | Inventory report; sovereign lots skipped. |
| `stats/prices.rs:96` | `owned_units` | closed | No | n/a | Price statistic. |
| `views.rs:75` | `pledged_units` | owner-physical | No | n/a | Bill view. |
| `views.rs:85` | `player_consignment_cells` | owner-physical | No | n/a | Player owner only. |
| `views.rs:89` | `title_units(player)` | owner-physical | No | n/a | Player owner. |
| `views.rs:94` | `owned_by(player)` | owner-physical | No | n/a | Player owner. |
| `views.rs:95` | `pledged_by(player)` | owner-physical | No | n/a | Player owner. |
| `agents/bank_seizure.rs:55` | `consign_room` | owner-physical | Yes (counts every lot of the cell) | n/a | Shelf capacity (physical total, sovereign units included on purpose). |
| `agents/contract_system/supply_week.rs:431` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/demand_forecast/bid_pass.rs:473` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/input_store.rs:408` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/intermediation/custody/returns.rs:127` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/intermediation/relocation/assets.rs:411` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/merchants/bankrupt.rs:286` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/merchants/flow_job.rs:594` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/merchants/flow_job/imports.rs:126` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/merchants/job.rs:584` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/merchants/job_freight/intake.rs:231` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/merchants/job_requests.rs:431` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/merchants/job_sales.rs:293` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/production/job.rs:377` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/purses_systems.rs:307` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/requests/settle.rs:171` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/requests/settle.rs:263` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/seeding/opening/opportunities.rs:604` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `commands/trade/resale.rs:199` | `ShelfView::consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `commands/trade/resale.rs:257` | `ShelfView::consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `economy/markets.rs:148` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `economy/markets.rs:162` | `ShelfView::consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `economy/markets/bid_pass.rs:147` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `scenario/stock.rs:83` | `consign_room` | owner-physical | Yes (capacity) | n/a | Capacity. |
| `agents/contract_system/accept.rs:132` | `reserve_for_foreign_settlement` | owner-physical | No | n/a | Marks `(cell, owner)` as paid in another currency. |
| `agents/intermediation/custody/returns.rs:113` | `reserve_for_foreign_settlement` | owner-physical | No | n/a | Same marker. |
| `agents/merchants/job.rs:607` | `reserve_for_foreign_settlement` | owner-physical | No | n/a | Same marker. |
| `agents/merchants/job_freight/intake.rs:331` | `reserve_for_foreign_settlement` | owner-physical | No | n/a | Same marker. |

## Notes on what the table leaves out

- Not lot-book calls despite a matching name: `agents/cargo.rs:321,715,770`, `agents/merchants/job.rs:631,691,694` (`CargoTable`), `WholesaleBids::quote` (`merchants/job_beyond.rs:160`, `job_coins.rs:30`, `job_sales.rs:295`, `commands/trade/resale.rs:170`, `settlement.rs:94`), `commands/bank.rs:166,178`, `agents/asset_markets.rs`, `agents/securities.rs`, `economy/coinage_split.rs`, `agents/production/job.rs:334..616` (`self.units(k, ..)`).
- Test-only or shadow-assert sites not counted: `agents/facilities/remote_sale.rs:448,456` (`stock_with_reference`, `cfg(any(test, feature = "testing"))`), `economy/pricing/exchange_setup.rs:176,212,215` (`serial_*`, `cfg(feature = "testing")`), `economy/pricing/foreign.rs:182,320,323`, `economy/pricing/reprice.rs:139`, `economy/pricing/consumption.rs:140`, `economy/pricing/titles.rs:50`, `agents/defense.rs:216`, `agents/credit/secured.rs:692`.
- Writes into the book are not rows: every deposit goes through `deposit`, which refuses a sovereign owner (`lots.rs:854`), so `consign_owned`, `consign_at`, `consign_cargo`, `consign_with_basis`, `consign_agency` and `replace_named_lot` cannot create a sovereign lot. The only entry is `consign_sovereign` (`lots/sovereign.rs:79`); it has no production caller in `engine/fes-sim/src` at this commit (only test files call it).
- Basis, succession and owner-index calls (`for_each_basis`, `basis_mut`, `holds_basis*` in `agents/intermediation/tax_books/stock.rs:302-316`, `transfer_facility_title`, `refresh_sale_currencies`, `shelf_cells*`, `index_shelf_owners`) read or move lots by owner or touch only the basis; not in scope of the quote/consume forms and not walked line by line.

## Reading the closed forms (verified in the code)

`quote`/`quote_before` (`lots.rs:901,909`), `quote_where` (:924), `quote_owned`, `quote_owned_where` (:469,474), `quote_shelf` (:484), `eligible_owned_units` (:392), `units_before` (`queries.rs:142`) and `units` (`queries.rs:102`) carry `!is_sovereign(lot.owner)` in their predicate. `take_purchase` is `quote_owned` + `consume_owned`, so it is closed. `available_to_lean` and `available_to` skip sovereign lots (`reservations.rs:264`), and both fast paths test `!has_sovereign(cell)` first. None of the closed forms is open by mistake. `quote_named_lot`, `for_each_named_lot`, `withdraw_named_lot` and `titled_lots*` have no sovereign test of their own; each external caller filters by owner (rows above), so this is a caller-side guarantee, not one of the lot book.

## Spoilage

- The only caller of `spoil_with_owners` outside the tests is `economy/pricing/reprice.rs:447` (`apply_step`), after a price step of a cell, when `stepped.loss > 0` (:441).
- The loss exists only when `PriceParams::decay_permille > 0` and the good is raw (`m.good_raw[cell_good] == 1`) (`reprice.rs:408`); `decay_loss` (`economy/pricing/decay.rs:6`) then removes `min(excess, excess × permille × elapsed / 1000)` of the stock above `weekly demand × decay_cover_weeks`.
- Shipped config: `market.decay_permille,0` in `data/free/config.csv:241` and `data/fullscale/config.csv:239` (`market.decay_cover_weeks,8`). The code default is also 0 and the range is 0 to 1000 (`fes-data/src/config/market_decay.rs`). So in the shipped game no spoilage applies: `stepped.loss` is always 0 and `spoil_with_owners` is never reached. The path becomes live only if a scenario or config sets a positive `market.decay_permille`.
- Source of the loss: `stepped(.., titles.physical)` (`reprice.rs:367`) passes `CellTitles::physical`, which is `LotBook::physical_units(cell)` (`cursor.rs:427`) = the cell's total `lots.units`, sovereign units included. `spoil_with_owners` (`lots.rs:665`) then weights each lot by `units × !is_sovereign(owner)`, sets `total` to the non-sovereign sum, clamps `lost = units.clamp(0, total)`, and splits `lost` over the non-sovereign lots by largest remainder (earlier lots win ties). Sovereign lots keep every unit. So the loss is computed from physical stock including sovereign units, then capped at and split over the non-sovereign owners by weight; a large sovereign stock raises the loss that the other owners bear. It also counts reserved and pledged lots (the doc comment says so) and calls `adjust_reservations_after_loss`.
- Related inconsistency found while reading (not a payment bug): in `step_cell` (`reprice.rs:355`) the `available` stock for the price step is `titles.owned` (closed, no sovereign units) in home-currency mode but `quote_stock` (open, sovereign units included when `listed` admits them) when `has_foreign()` or the cell has agency stock. Both feed the same price step.

## Result of the check

Every call site that can see a sovereign lot is one of the five paying routes: production (PAY-PROD), domestic flow (PAY-FLOW), flow requests (PAY-REQ), the player direct purchase and its held-purchase settlement (PAY-PLAYER), and household buying (PAY-HOUSE). Statistic readers that see sovereign stock without paying: `start/balances.rs:117` (physical total), `pricing/titles.rs` and `exchange_setup.rs` (`free`, `physical`, `shelf_offer`), `reprice.rs:447` (spoilage input), `consign_room` (capacity). No call site outside the list can buy or consume a sovereign lot.
