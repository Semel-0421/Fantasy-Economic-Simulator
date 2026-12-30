# Task 17 report: the use from abroad

Commit `859ed285`, parent `0df69cef`. Model: Opus.

## What was built

- `agents/research/abroad.rs`: `Offer`, what the use of a node costs an owner from one seller (`of`), the best of all sellers (`best`), and the purchase
  (`buy`: the whole fee or nothing).
- `Rights.abroad`: by group and node the nation whose right it bought the use of. It is saved after the royalty books (the section stays at version 1),
  checked at loading, and forgotten when the group ends or, at a new year, when every nation has finished the node.
- `economy/settlement/across.rs`: `CoinRoute`, a payment to somebody who may hold another coin; the payer bears the exchange's fee. Task 21 can use it.
- The look of an owner: a method whose node its nation has not finished joins the choices with the best offer. `MethodChange.entry` counts in `total()`, so
  payback, money check and bonds see it; `carry_out` pays it first.
- `Dues` knows where the workshop stands beside whose right it is. At home the right of the place counts, else the bought one.
- Command `BuyUse { nation, tech }` for the player's company, paid from its cash.

## Names and lines that differ from the plan

| Plan | Now |
|---|---|
| `best_offer(world, services, group, tech, value)`, `buy_use(ctx, group, &offer)` | `Offer::best(…)`, `Offer::buy(self, world, services, group)`; `Offer::of` asks one seller, for the player |
| `Offer { nation, tech, fee, cost, royalties }` | and `is_one_coin`, which settles a tie |
| `pay_across(world, (nodes, config), payment, how) -> i64` | `CoinRoute::between(…)` and `.pay(world, (amount, kind), how) -> ExchangeFill`. The quote and the payment share one route and one formula, and the books need what left the payer, what arrived and the fee |
| place of `pay_across` not named | `economy/settlement/across.rs` |
| `production/mod.rs` | no change: only `upkeep.rs` hands the nodes and the config to `Dues::pay` |

Helpers of `method_review.rs` moved to `tests/common/place.rs`, since both files use them. `research_houses.rs`: the section of a world of eras (1, 1) is 40
bytes of zero instead of 36.

## The questions of the order

- **What a group can spare.** The look: `Owner.own`, the group's coins above its opening reserve, and bonds as for any change; no bond is sold when the
  exchange cannot change the whole fee. The player's company: `Account::Group(g).spendable`. A royalty: what the workshop holds after its wages.
- **Entry of a guild, plots, licences.** A bought use only answers `may_use`. Founding and changing ask the guild, the plot, the licence and the local rule
  as before.

## Decisions

1. **Who uses a right free of charge does so abroad too**, the holder and whoever gave a tenth: no fee, no royalty, also when the right is kept. The rules
   say what others pay; nobody buys from itself.
2. **A workshop that runs the method and comes to an owner without the use** (R12: it may go on and pays) pays under a right abroad that is free for the new
   owner (then nothing), else under the first one that sells, by number. If nobody sells, nothing is owed.
3. The entry fee stands in the books of the two groups, not in those of the nations; the weekly royalty stands in both. The exchange's fee is in the
   buyer's book for the entry only.
4. The exchange's fee on the royalties counts when sellers are compared, as both payments go through the exchange, but not in the weekly gain of the look.
5. The fee is no part of what the building cost.
6. **R8 beside a bought use:** an owner that has the use from abroad gains by its own research only the royalty it saves.
7. A state enterprise may buy a use; a workshop without a group may not.
8. A place outside every nation: what it pays stands in no nation's book.
9. The player may buy without having a workshop for it.

## Seen on the way

`production/upkeep.rs`, `pay_owner` (older code) hands a dividend over one to one if a workshop and its owner have different coins; the coins then leave one
currency and join the other. A first version of a test had put such a workshop there by hand. I found no way in the game to that state: investors sit in
the workshop's nation, an auction sells within the continent, only trading companies move to another currency, and I found no way for one to hold a
workshop. So I count it as no fault and changed nothing, but **a rule that lets an owner hold a workshop under another coin must change this line.**

## Checks

| Check | Result |
|---|---|
| New: `research_abroad` (23), one unit test each in `research/abroad.rs`, `eras/review/tests/abroad.rs` and `tax/weekly/fx_fee_tests.rs` | run together with the tests of research, eras and the method review: 157 run, 157 passed |
| The first 20 of them on the bare field, before the code | 20 run, 18 failed; the two that passed expect that nothing happens |
| With the neighbours (research, eras, methods, founding, save, fiscal, macro, accounts, player commands, preview, credibility, exchange, investment, tax, settlement), before three tests were added and two tightened; the code is the same | 1281 run, 1280 passed, 1 failed (below) |
| 23 rules broken on purpose, one at a time | each caught by a test, five of them only by tests written or tightened during this check (below) |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` | clean |

The one failure is the known one of guild package G: `cash_fields_have_no_direct_runtime_writes` at `agents/regional_guilds/names/carrying.rs:73`. Its
repair `82b45551` is on `rust-port` by now, but not on this branch.

The five: the fee in a wish for machines, the exchange's fee in the compared royalties, the exchange's fee in the tax books (three new tests), and two
rules of the command (no second purchase, nothing to buy where the node is free). The test of the command had passed for a wrong reason: the exchange was
empty, so the purchase was refused anyway.
