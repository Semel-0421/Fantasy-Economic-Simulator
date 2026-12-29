# Question: the mark of goods on a shelf (repair ordered after R3)

The shelf needs one bit in a byte it already saves. Not built; I go on with R5 and wait for the answer. A message to the ordering session was refused by the system, so the question stands here.

## Proposal

- **Byte:** the owner's kind of each shelf lot (`StoredLot::write`, `economy/markets/lots.rs`, `w.write_u8(tag)`; values 0 to 7). The mark becomes bit 0x80 of it, as in the origin byte of a cargo lot. No new saved field, no new section version.
- **Older saves** hold 0 to 7 there, so every lot on a shelf reads as unmarked. Goods that lay on a shelf in such a save come back unmarked. A program from before the change refuses a save with a marked lot (unknown owner).
- **A damaged save:** a flipped bit marks or unmarks the goods of one lot. No coin and no unit changes. The worst case is that the player fills an order with goods bought where they were on order, or cannot fill one with goods that could. An owner's kind above 7 without the bit is still refused.
- **In memory** `StoredLot` and `LotFill` get `on_order`. `consign_cargo` puts it in, `withdraw_cargo` gives it back, and `WithdrawConsignment` asks the board no more.

## To decide with it

1. The weekly joining of an owner's deliveries of one quarter (`lots/join.rs`) would mix marked and unmarked units. I would add the mark to the terms that must be equal. An owner can then have two lots a quarter on a shelf instead of one: a small exception to "one lot for what an owner delivers in a quarter" of the wholesaler design. It only touches lots that came out of a cart or a warehouse.
2. Sold first, and taken back first: the earliest arrival, as today, marked or not. Is that right, or should a taking back prefer one kind?

## Also seen

- `return_shelf` (`production/bankruptcy.rs`): the player loses a facility, its shelf goods go back into its warehouse, and the player may still fetch them. It rebuilds the lots without the mark. I would let it use `withdraw_cargo` in the same commit.
- The hall and the warehouse move the lot itself and keep the mark. The full list comes with the repair.
- `lots.rs` has 1,316 lines. I would move the lot's record (`ShelfCustody`, `LotFill`, `StoredLot`) to `lots/record.rs`; the file gets shorter.
