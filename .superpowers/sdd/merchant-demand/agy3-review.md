VERDICT: PASS

Reviewed by reading only (`.superpowers/sdd/merchant-demand/agy2-review.md`, `run8.diff`, `report.md` section "Cloud run 8", and the touched/adjacent Rust sources under `engine/fes-sim` and `engine/fixtures/runs/Default_Seed1_ThirtyYears/turn0.json`). No shell command, build, or test was run, and no file was changed.

## Findings (by severity)

None. No blocking or non-blocking defect was found in `run8.diff`.

## Verification of checklist items (a)–(f)

**(a) All four findings of `agy2-review.md` fixed at root, with red-before tests:**
1. **Reservation+pledge overlap (`economy/markets/lots/pledges.rs:307-310`):** `repledge` now bounds by `lot.units - self.pledged_in(cell, sequence)` instead of `free_units`, matching `read_pledged_units` (`pledges.rs:403`). Both `lien_tests::a_purchase_of_reserved_and_pledged_stock_goes_back` (`lien_tests.rs:288-306`) and `lots::tests::a_held_purchase_of_reserved_pledged_units_goes_back_under_its_pledge` (`lots/tests.rs:334-350`) build the exact 10-unit / 8-pledged / 6-reserved / 4-bought state and exercise reload (`can_restore`), `player_consign_room` (`ShelfView::after_cancel`), and `CancelPurchase` (`restore_held`); without the fix `free_units` is 0 and every one of those paths fails/panics.
2. **Lender and guarantor overflow (`agents/receipts/validation.rs:161-175`):** `funds_cover` now collects open secured bills referenced by `book.held_liens()`, adds `bill.face` of each guaranteed bill (once per distinct bill ID via `BTreeSet<u64>`) into `total`, and checks `spendable(world)?.checked_add(total)?` for every `bill.lender` and `Account::Group(bill.guarantor)` as well as for all existing payees and the buyer. Because `total` covers the sum of all open purchase grosses plus all released guarantee reserves, any overlap among seller, operator, custodian, lender, and guarantor is safe. `lien_tests::a_save_whose_lender_or_guarantor_has_no_room_is_refused` (`lien_tests.rs:363-391`) uses a `Facility` seller, a distinct wholesaler operator, a `KIND_GUILD` lender, and a `trade` bank guarantor, and checks both `i64::MAX` and `most + 1`; without the fix both accounts would load instead of returning `FUNDS`.
3. **Agency lots in `repledge` (`economy/markets/lots/pledges.rs:308`):** `repledge` now rejects `lot.agency.is_some()`. `LotBook::restore` (`lots.rs:1111-1116`) restores `fill.agency` into `self.custody` even when the whole agency lot was bought, so `self.lot(cell, sequence)` inside `repledge` always sees `Some(custody)` during both `can_restore` and `restore_held`. `lots::tests::liens_go_back_only_on_the_bills_own_lots_within_their_units` (`lots/tests.rs:353-378`) places an agency lot (`lot = 1`) of the same owner in the bill's cell; without the check `can_restore` returns `true` instead of `false`.
4. **Receipt book version check (`agents/receipts/codec.rs:359-361`):** `read_book` now rejects `!(2..=3).contains(&version)`. `lien_tests::a_book_is_read_in_its_known_versions_only` (`lien_tests.rs:406-426`) asserts `read(&bytes, 4).is_err()` and `read(&old, 1).is_err()` (and also tests a valid version 2 open escrow); without the fix both version 4 and version 1 loaded as `Ok`.

**(b) `repledge` bound across all orders of hold, reserve, cancel, and settle:**
- Invariant: on any lot `(c, s)`, `reserved <= lot.units` and `pledged_in <= lot.units` (while `reserved + pledged_in` may exceed `lot.units`).
- On `hold(q)` (`lots.rs:953-966`, `pledges.rs:230-250`): `q <= lot.units - reserved`; `free_units = (lot.units - reserved - pledged_in).max(0)`; total unpledged `U = min(max(0, q - free_units), pledged_in)` satisfies both `U <= q` and `lot.units - q >= pledged_in - U` in both the non-overlapping (`lot.units - q - (pledged_in - U) >= reserved >= 0`) and overlapping (`lot.units - q - (pledged_in - U) >= lot.units - pledged_in >= 0`, or `0 <= lot.units - q`) cases.
- `reserve_order` / `release_order` do not touch `lot.units` or `pledged_in`; `settle` (`sell_held_liens` + `claim_liens`) consumes the receipt's escrow once and never re-adds to `pledge.fills`.
- On `cancel` (`restore` + `repledge`) of any open purchase `(q_k, {u_{k,i}})` in any order: `restore` raises `lot.units` by `q_k`, so `lot.units_after - pledged_in_cur >= q_k >= sum_i u_{k,i}`. Each lien restores at most the exact `u_{k,i}` previously unpledged from that bill (0 if closed), keeping `pledged_in <= lot.units` and never exceeding a bill's original units or overflowing `i32`.
- On a loaded save, `read_lien` rejects `units <= 0`, `liens_fit` requires every lien's lot to appear in `quote.fills` with sum `<= fill.units`, and `can_restore` runs `repledge` across all open receipts together, rejecting any save whose restored liens would exceed `lot.units`, touch another owner, or touch an agency lot.

**(c) Stricter `funds_cover` on normal-play saves:**
In normal play, every account checked in `funds_cover` (`bill.lender`, `bill.guarantor`, `buyer`, `lot.owner`, `custodian`, `market_operator`) holds balances disjoint from parked `escrow.coins`, custody deposits (`NationalCustody` / `BankVault`), and guarantee reserves (`BillRoom.reserve` / `BankGuarantee`). Thus `account.spendable + sum(escrow.quote.gross) + sum(distinct guaranteed bill.face)` is bounded by total world money supply (~10 orders of magnitude below `i64::MAX`), and `spendable` is `Some` for every valid account (closed bills are skipped by `bills()`). It cannot refuse a save produced by normal play.

**(d) Refusing `ReceiptBook` version 1 vs current writer and committed fixtures:**
- The current writer emits `ReceiptBook::version() == 3` (`agents/receipts.rs:226`), accepted by `2..=3`.
- `agents.receipts` moved from v1 (nation `i32`) to v2 (`Account` code) with Plan 4a (`agents.custody` / `agents.private_banks`). `engine/fixtures/runs/Default_Seed1_ThirtyYears/turn0.json` already contains Plan 4a (`agents.custody`, `agents.private_banks`, `agents.term_buckets`, `agents.money_orders`) and Plan 4m (`economy.coinage`) sections, indicating the committed run fixtures were recorded after v2. `tests/data/old_start.save` fails earlier at outer save format 1 (`tests/old_save.rs:21`).

**(e) Consistency of "a purchase that settles after its bill closed pays the owner in full":**
Consistent with the lien rule ("proceeds pay the bill first, never above the balance; the rest goes to the owner") and with queued-purchase parity (`tests/deferred_settlement.rs`). No immediate player command can close a bill during the open window, so in normal play a bill only closes while another open purchase holds its lien when an earlier open receipt pays the bill to 0 during `settle_open` and `close_bill` releases its pledge. Skipping closed bills in `sell_held_liens` (`pledges.rs:263-267`) pays the owner the full net proceeds (after normal operator charges and any other still-open bill's lien), matching sequential queued settlement (`lien_tests.rs:309-320`).

**(f) Other defects in `run8.diff`:**
None found. Ordering (`BTreeSet`/`BTreeMap`), coin conservation, and error handling (out-of-bounds `bill.lender`/`bill.guarantor` before `validate_secured_bills` cleanly return `None` via `spendable`) all hold.

## What I could not check

- Nothing was compiled or executed. The builder ran the 723-test package filter, `cargo fmt`, and `cargo clippy`, but did not run the full default suite, `tests/build.rs`, `tests/replay.rs`, `tests/old_save.rs`, `fes-golden check`, or long-gate tests.
- Binary contents of `engine/fixtures/runs/*/start.save` and `steps/turn_*.bin.gz` could not be inspected read-only without a shell command to directly confirm their recorded `agents.receipts` version byte (inferred as >= 2 from `turn0.json` containing Plan 4a sections).

END OF REVIEW
