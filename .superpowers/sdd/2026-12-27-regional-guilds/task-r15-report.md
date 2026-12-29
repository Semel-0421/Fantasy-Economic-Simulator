# Task R15: names and seals (PN1-PN3, PN6, PN8)

**Please look at these first**

1. **Sealed ale will be rare at the start.** A workshop's output is capped by its lowest input, barrels included, and the cooperage of era 1 makes Mid barrels at best. So High and Best goods that need barrels hardly exist until better barrels do. Raw specialties get seals from the start. No rule is changed; it is a fact for the balancing.
2. **The mark lies in the lot itself**, not in a map beside the shelf: name row and maker, six bytes; the lot keeps its size. What moves a lot moves the mark.
3. **Who pays the maker's part:** the owner of the goods; if they have no title of their own, the group that carries them. It is reckoned from what the goods were bought for (their book cost; without a book, units times the nearest shelf price). It is taken from coins at hand, and no debt stays: who has nothing carries the goods all the same.
4. **Nothing is due** for the maker's own load, for the units on the carrier's own order, for goods that go back to their owner (custody, estates), and for a workshop's direct loads. Each leaving of the region is due again.
5. **For the balancing list:** neither the trip search of the merchants nor the way search of the player counts the maker's part; the quote of a trip and of a walk shows it.

**Built**

- `regional_guilds/names.rs`: `may_be_named`, the yearly review, the grant by exports, the fee, the loss. `names/law.rs`: what proves an origin, the seals of a batch, the part of the maker. `names/carrying.rs`: what a load owes. `names/seals.rs`: every seal in the world, for the loss of a name and the check of a save.
- `economy/markets/lots/mark.rs`: `LotMark`. A quote gives unmarked units first. Lots with different marks do not merge; a split keeps the mark on both parts.
- `production/job/seals.rs`: counts each ingredient by proven origin. Fuel, the aid and the workshop's own seed do not count. Unused inputs a workshop lists itself and takes back count as its own.
- `TransferKind::MakersPart` and `TaxEntryKind::NameRevenue`: income of the maker, cost of the carrier.
- Data: `name.export_permille` 200, `name.per_region` 2, `name.charter_fee` 0, `name.maker_permille` 100 in both `config.csv`.
- What members made in the current week is saved with the guild books, so that a week played again gives the same names.

**The ways a lot can go, all looked at**

| Way | How the mark goes |
|---|---|
| Output to shelf, warehouse or own store | sealed where the goods come out |
| Shelf to a merchant, the player, a workshop's store, a guild hall | with the lot |
| Merchants' holds, detailed and by flow; imports; carriage for others; replacement loads | with the lot |
| Orders on the board: taken, in flight, landed, given back; a maker's own load | in the flight and in the lot |
| Shelf mark of wholesalers (`on_order`) | beside it, both stay |
| Loads of supply contracts, procurement, passing of title | with the lot |
| Agencies: arrival, shelf, return, change of dealer | with the lot |
| Seizure by the bank, auction, pledges, liens, reservations | with the lot |
| Bankruptcy, estates, sale to a dealer, liquidation, partners' shares | with the lot; estates save it |
| Moving house, relocation, custody and its return | with the lot |
| Direct loads of a workshop, opening stock of a shop | with the lot |
| Ventures over sea | kept aboard by name and maker; unmarked goods go ashore first |
| The player: purchase, cancelled purchase, resale, consignment, warehouse, walk, trip | with the lot; the receipt names it too |
| Goods bought by sites, by households, by the army, for treasure; inputs; eaten, spoiled, robbed | used up or lost: the mark ends |
| Scenario deliveries | units only, no mark |

**Saves:** markets 16, receipts 4, input stores 3, orders on the board 7, contract books 18, guild books 2. A load refuses a seal of a name that is not in force, on another good, or of a workshop that does not exist; a trade named twice in the week's output; a currency that does not fit.

**Tests**

New: `tests/protected_names.rs` (16), `merchants/system/maker_tests.rs` (2), `lots/mark_tests.rs`, `lots/restore_tests.rs`. The twelve of the plan are there by name, `ordinary_buyers_take_unmarked_units_first` in `mark_tests.rs`.

| Older test changed | Why |
|---|---|
| `lots/tests.rs`, `receipts/lien_tests.rs` | version numbers; the old versions are written without the seal byte |
| `detailed_freight_tests`, `carriage_tests` | one more argument |
| `flow_capacity`, `systems_merchants`, `input_reach`, `production/job/tests.rs`, `web_fixtures`, `trip_quote` | one more field |
| `hiring/rollback_tests.rs`, `tax_books/stock.rs` | the flight has a mark |
| `cash_tables_tests.rs` | the new kind of payment |

No expected figure of an older test changed but the version numbers.

**Checks**

- The changed places and their neighbours: 957 run, 957 passed.
- Rules switched off once, all together: 7 of 18 failed, each on its own rule (origin from a dealer, lost name, maker's part of a merchant, own order, order on the shelf, lowest grade of a closed guild, two weak years).
- After that the rules were put back: the names, the shelf and the guilds again 123 run, 123 passed. fmt and clippy (all targets) clean.

**Not run:** the whole suite, the full map. The client comes with the package report. `web/src/sim/types.ts` and its fixture mirror `TripQuote` and do not have its new field `makers`; web builds have stopped, so I left them.

**Older tests that may turn red:** tests that compare whole saves or hashes of the sample world, and `economy_health`.

**For R16:** `testing::names` puts sealed goods into any store. A seal on a shelf is always of a name in force.
