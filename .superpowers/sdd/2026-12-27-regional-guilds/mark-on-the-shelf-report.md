# The mark of the player's goods on a shelf

Commits: `b7524e7e` (the record of a shelf lot moves to `lots/record.rs`, nothing else), `82e41d91` (the repair).

## Please look at these first

1. **`return_shelf` cannot bring a mark back; my question said so wrongly.** The shelf lots of a facility stand under `Facility(f)`, and only the facility's own output comes there: the player consigns from the cart, always as `Player(c)`. So no marked lot can rightly belong to another account, and your condition 2 holds without an exception. `return_shelf` now uses `withdraw_cargo` as you asked, but a test "the mark comes back to the warehouse" has no case. Instead `only_the_players_own_lot_on_the_lost_shelf_is_marked` shows that the facility's goods come back unmarked and that the player's own lot on the same shelf stays the player's, marked.
2. **The known currency of a shelf lot takes four bytes instead of eight** (`KnownCurrency`, -1 for none, as in the save). A test holds the record at 112 bytes, and the mark did not fit otherwise.

## Built

- The mark is bit 0x80 of the byte with the owner's kind. `StoredLot::read_owner` is the only reader of that byte; it refuses every other bit and a mark on a lot that is not the player's.
- `consign_cargo` puts the mark on the lot, `withdraw_cargo` gives it back, `restore` (a sale undone) keeps it. `WithdrawConsignment` asks the board no more.
- `StoredLot::terms` holds the mark, so a quarter joins marked goods only with marked ones: at most two lots of the player for a good and quarter on a shelf, for equal kinds of cost and currency.

## Readers of an owner's kind byte

| Reader | Byte | Change |
|---|---|---|
| `CellLots::read` | the lot's owner | goes through `read_owner` |
| `ShelfCustody::read_lot`, `storage.rs` (seller and payer of a storage debt), `commissions.rs`, `sovereign.rs`, `pledges.rs` | a custodian, a debtor, a seller, a pledge's owner: other records with a byte of their own, never marked | none; they refuse the bit as an unknown kind |
| `receipts/codec.rs` | the seller of an open purchase, in an account code of its own | none; the loader already refuses a purchase of the player from the player, so its lots are never marked |

The client under `Tools/v44/native` does not read the byte. No check or view counts lots by quarter: the loader wants rising arrivals only, and the views sum units.

## Ways a lot on a shelf passes to another owner

A lot of the player leaves the shelf only by a sale (the buyer's goods are a new lot, unmarked) or by taking it back. The lender's seizure takes the cart, the hall and the warehouses, not the shelf.
All other ways start at another owner: the title of a sold or closed facility, a company's stock at a departure, an estate, a partner who leaves, goods paid and left on the shelf. They end in `retitle_lot` or a new deposit. `retitle_lot` drops the mark for every owner but the player, and `consign_cargo` never sets it for another owner (a closing facility uses it).

## Ways goods leave a hold and come back to the same owner

| Way | Mark | By what |
|---|---|---|
| Consigned and taken back | kept | the bit of the shelf lot (new) |
| Own warehouse, in and out; also out of a lost facility's warehouse | kept | the lot itself moves |
| Guild hall, in and out | kept | the lot itself moves |
| A sale of a consigned lot undone within the week | kept | `LotFill.on_order`, `restore` |
| Shelf of a lost facility back to its warehouse | none to keep | the facility's own output |
| A cancelled purchase | none to keep | the goods go back to the seller |
| A delivery the poster cannot take | kept | only delivered units leave the cart |
| The store of a facility | does not occur | no command puts the player's goods there |
| Seizure, theft on the road, an expired claim, a sale to a dealer | do not come back | |
| Loads, agencies, relocations, estates of others that come back | none to keep | only goods the player bought are marked |

Sold first and taken back first: the earliest arrival, marked or not.

## Tests

New: `tests/mark_on_the_shelf.rs` (3: marked goods taken back where nobody orders them, unmarked ones where they are on order, a mixed shelf), `lots/record_tests.rs` (5: the mark comes back, the quarter at the bound, a sale undone, other owners, the byte with all 256 values), one in `lost_shelf_tests.rs`.
Red before the change: 7 of 9. The other two (a sale undone, other owners) could not fail while nothing was marked; with their rules switched off they fail, as do the tests of the quarter and of the byte.

Older tests touched: `requests_reward.rs`, only `pub(crate)` on seven helpers.

## Checks

- The new tests, the rest of `lost_shelf_tests.rs` and `stored_lot_fits_the_pre_agency_layout`: 15 run, 15 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: other tests of the shelves, the client (nothing it calls has changed).

## Older tests that may turn red

None that I know of: without marked goods no byte of a save and no order of lots changes.
