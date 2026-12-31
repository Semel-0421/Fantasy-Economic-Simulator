VERDICT: BLOCK

Reviewed by reading only (`.superpowers/sdd/merchant-demand/fable1-review.md`, `run6.diff`, `report.md` section "Cloud run 6", and the touched/adjacent Rust sources under `engine/fes-sim`). No shell command, build, or test was run, and no file was changed.

## Findings (by severity)

### 1. BLOCK — `repledge` rejects valid reservation+pledge overlap: panics on cancel/`ShelfView::after_cancel` and refuses valid saves
`economy/markets/lots/pledges.rs:307` (`LotBook::repledge`), called from `economy/markets/lots.rs:594-595` (`restore_held`), `economy/markets/lots/shelf_view.rs:103` (`with_returned`, `.expect` at `:43`), and `agents/receipts/validation.rs:44` (`can_restore`).

`repledge` checks `units > self.free_units(cell, &lot)`. `free_units` (`reservations.rs:54-57`) subtracts both `reserved_units` and `pledged_in` from `lot.units`. However, an order reservation (`agents/order_system.rs:342`, `reserve_goods` using `quote_owned`/`on_offer`) is explicitly allowed to overlap a pledge (`lots/tests.rs:312-330` tests this state and its save/load).

Reachable normal-play sequence:
1. Lot `s` in cell `c` has 10 units of owner M; M pledges 8 units to bill B (`lot.units = 10, pledged = 8, reserved = 0`).
2. `OrderSystem::reserve_goods` reserves 6 units of lot `s` (`lot.units = 10, pledged = 8, reserved = 6`; `on_offer = 4`, `free_units = 0`).
3. In the open input window, the player runs `BuyGoods` for 4 units (any `1..=4` triggers it, including a partial fill). `hold_owned` calls `liens_on` (`pledges.rs:240`): `free_units = 0`, so `liens = [HeldLien { bill: B, sequence: s, units: 4 }]`. `remove` leaves `lot.units = 6`; `unpledge` leaves `pledged = 4`.
4. Now:
   - `CancelPurchase` -> `restore_held` restores `lot.units = 10`, then `repledge` checks `4 > free_units` (`(10 - (6 + 4)).max(0) = 0`) -> returns `None` -> panics at `lots.rs:595`.
   - `ConsignGoods`, `SellGoods`, or any preview calling `ShelfView::after_cancel` -> `with_returned` -> `repledge` returns `None` -> panics at `shelf_view.rs:43`.
   - Saving and loading (`Simulation::load`) -> `receipts::validate` -> `can_restore` -> `with_returned` -> `repledge` returns `None` -> refuses a valid save with `"Invalid lots of an open purchase."`.

Expected: `repledge` bounds restored units by `lot.units - self.pledged_in(cell, sequence)` (matching `read_pledged_units` at `pledges.rs:403`), not `free_units`, so cancel, `ShelfView::after_cancel`, and reload succeed and restore `pledged = 8`.

### 2. BLOCK (loaded save) — `funds_cover` omits bill lenders (and guarantors), allowing a loaded save to panic in `settle_open`
`agents/receipts/validation.rs:142-171` (`funds_cover`).

`funds_cover` checks `held.checked_add(total)` for `lot.owner`, `custodian`, `buyer`, and `market_operator` so `settle_open` cannot panic on `i64::MAX` overflow (`validation_tests.rs:321`). With run 6, `settle_open` also credits `bill.lender` via `settle_liens` -> `pay_from_proceeds` (`stats/journal.rs:1020-1033`) and, if a guaranteed bill closes, `Account::Group(bill.guarantor)` via `close_bill` -> `guarantee::release` (`private_banks/guarantee.rs:34-40`).

Sequence on a loaded save: take a valid save in the open window whose open purchase holds a lien on bill B (balance 20, unit price 20), set `GroupTable.cash[lender] = i64::MAX`. `Simulation::load` accepts it; `step()` -> `settle_open` panics with `cash balance overflow`.

Expected: `funds_cover` checks `checked_add(total)` for `bill.lender` of every open bill referenced by `book.held_liens()` (and `checked_add(bill.face)` for `Account::Group(bill.guarantor)` when `bill.guarantor >= 0`).

### 3. Medium (loaded save) — `repledge` does not reject agency lots
`economy/markets/lots/pledges.rs:307`.

`read_pledged_units` (`pledges.rs:399`) rejects `f.agency.is_some()`, because agency lots cannot be pledged. `repledge` checks only `lot.owner != self.pledges[&bill].owner`. On a crafted save where an open purchase bought an agency lot of the same owner in the bill's cell and carries a `HeldLien` for it, `Simulation::load` accepts it; cancelling the purchase puts an agency lot into `pledge.fills`, producing a state that fails on the next save/load.

Expected: `repledge` rejects `lot.agency.is_some()`.

### 4. Low — `ReceiptBook::read` does not reject unsupported future versions
`agents/receipts.rs:233`, `agents/receipts/codec.rs:248,357`. Pre-existing pattern, now version-sensitive (`if version >= 3`): unknown versions `> 3` or `< 2` are not rejected upfront.

## Verification of checklist items 1–7

1. **Finding 1 orders (without reservation overlap):** Traced cancel-earlier, cancel-later, cancel-both, settle-both, one purchase over two lots, two purchases over two bills on one lot, and partial fill. Each open receipt owns its exact `HeldLien`s (`hold` -> `unpledge`, `settle` -> `sell_held_liens` -> `claim_liens`, `cancel` -> `repledge`), so all non-overlapping orders settle and cancel accurately. (Partial fill or any buy with overlapping reservation hits Finding 1 above.)
2. **Double/never paid, orphaned units, pledge > bill units:** No third `sold` bucket exists during the open window, so cancelled units return either to their pledge or free stock, never exceeding original pledged units. Each receipt's `escrow` is taken once; `sell_held_liens` + `settle_market_money` drains `pledge.sold` in full (including when `net == 0`).
3. **Bill closing while a purchase is open:** Cannot happen via immediate player commands during the window, and borrowers cannot go bankrupt while owing a secured bill (`merchants/bankrupt.rs:208`). It *can* happen between two open receipts during `settle_open` (H1 pays bill B to 0 -> `close_bill` -> `release_pledge(B)` before H2 settles): `sell_held_liens` and `repledge` both skip bills absent from `lots.pledges`, so H2 pays the owner on settlement and leaves units free on cancel.
4. **Save/load & `sold`:** `MarketStore` is back at v14 (v15 rejected); `Pledge.sold` is private to `pledges.rs` and never serialized. A fully held pledge (`pledge.fills` empty) round-trips cleanly because `Pledge` stays in `lots.pledges` with `n = 0`. Load refusals listed in the report are implemented (`codec.rs:228`, `validation.rs:109-128`, `validation.rs:44`), subject to Findings 1–3.
5. **`service_bills` assert (`credit/secured.rs:641`):** Cannot fire in normal play. `TurnPipeline` always runs `start_systems` -> `settle_open` before any system (`pipeline.rs:150,181,198`), and every non-window buyer path drains `pledge.sold` before `CreditSystem` (foreign household sales cannot touch pledged lots: `secured.rs:117-127`, `relocation.rs:287-305`).
6. **Tests:**
   - Fails without run 6's fix: `lien_tests::cancelling_the_earlier_of_two_purchases_leaves_the_later_ones_lien`, `lots::tests::each_open_purchase_keeps_the_liens_on_its_own_units` (`cancelled == 0`), and `lien_tests::a_save_with_liens_no_purchase_explains_is_refused`.
   - Passes on run 5 (regression guards, not red-before for finding 1): `cancelling_the_later_purchase_...`, `charges_above_the_bills_part_...`, `a_bill_closed_under_an_open_purchase_...`, `a_save_of_an_older_version_with_pledges_loads`, `a_sale_pays_the_principal_before_the_discount`, `weeks_with_an_open_lien_...`, `a_merchant_that_loads_pledged_grain_...`.
   - Weak/untested: `lien_tests.rs:207` (`"the same units twice"`, 9 > 6) duplicates the `taken > fill.units` check in `liens_fit` rather than testing `can_restore`/`repledge`; untested are reservation+pledge overlap with an open purchase, loading `ReceiptBook` v2 with an open escrow, settling both open purchases (including H1 closing the bill before H2 settles), cancelling both, one purchase across two lots, bill-in-another-cell refusal, `can_restore` refusal, and the `service_bills` assert.
7. **Other:** Determinism (`BTreeMap`/`BTreeSet` only), settlement order, and coin conservation hold.

## What I could not check

- Nothing was compiled or executed; the builder's report notes the large filter was not re-run after the last test-only edits, and the full default suite, `fes-golden check`, and long runs were not run.
- Unread: `agents/credit/tests` (none at that path), `views::trade_board`, and pre-run-6 payment sites already audited in `fable1-review.md` except `reprice.rs`, `purses_systems.rs`, `order_system.rs`, `production/job/purchase.rs`, `merchants/job_search.rs`, `flow_job.rs`, and `ventures.rs`.

END OF REVIEW
