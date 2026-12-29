# Task R16: what a name is worth (PN4, PN5, PN7)

**Please look at these first**

1. **The base stands in one place:** `Asked` in `economy/name_demand.rs`, the shelf price with the premium on it. Its `worth(units)` is the one sum the payment, the goods record, the luxury tax, the commissions and the company tax start from. To take tax and commission from the shelf price alone, that is the place to turn back.
2. **Luxury tax on the whole amount.** Ordinary purchases of a week leave the necessities untaxed. A name is bought after them and is never a necessity, so nothing of it is untaxed.
3. **The wish is rounded down.** A place that wants fewer than 10 units of a good a week, all grades together, wants no name of it. Small places buy names only through their noble houses, and there the premium is 0, since it is measured by the same wish. For the balancing.
4. **Ordinary buyers still take named units at the shelf price**, after the unmarked ones (R15). A name earns its premium only on what they leave. The plan says "on top"; I changed nothing in the ordinary pass.
5. **Merchants do not count on the premium** when they search for a trip. They carry a name for its shelf price. For the balancing list, beside the maker's part of R15.

**Built**

- `economy/name_demand.rs`: `premium`, `wish`, `Asked`, `NameShelf` (what names a shelf holds, their stock and premium), `buy_names`.
- **When households buy:** in `HouseholdSpendingSystem`, after the week's ordinary purchases are paid. They spend what their purse holds beyond a week of all other wishes. The cheaper name goes first, with its premium. Several names of one good share one wish and one stock; each has the highest premium of its own guild.
- **In its own region** a name has no wish and no premium.
- **Sellers of another currency** sell names too, through the exchange of the week, as in the ordinary pass. `ExchangeRoom::reserve_fill` is the old `reserve_fill`, moved so that both passes use it.
- **Noble houses** (`house_demand.rs`): in each grade first the named units, the cheaper name first, then the others. A better grade without a name comes before a lower one with a name. No luxury tax, as before.
- `settle_spending` is now `settle_sales` with the part that is taxed as an argument. `weekly_wish` is split out of `weekly_order`; both count as before.
- `SettlementView.names`: region, base good, stock, premium of each name on the shelf. The words are the client's (PN8).
- Data: `name.want_permille` 100, `name.cover_weeks` 4, `name.premium_open_permille` 150, `name.premium_closed_permille` 300 in both `config.csv`.
- No saved section changed.

**Tests**

New: `tests/name_demand.rs` (7) and `pricing/reprice/name_tests.rs` (3). The last holds the lead's rule: what the buyer pays = what the owner gets + tax + commission + storage, one payment, one goods record, and the company tax deducts the luxury tax once; for a seller at home and abroad, and for an agency.

| Older test changed | Why |
|---|---|
| `tests/houses_consume.rs` | its `House` is public, for the new test; no figure changed |
| `reprice/withheld_tax_tests.rs`, `market_tests.rs` | helpers visible to the new file, and its declaration |

**Repair of R15, in a commit of its own:** three tests were red since R15 raised the contract books to version 18, and my R15 report did not name them: `contracts::the_section_round_trips_both_books`, `collection_tests::an_older_save_pays_its_open_quarter_whole`, `old_save::a_contracts_section_before_the_books_is_refused` (this one since R10 already). Only the version numbers in the tests changed.

**Checks**

- The changed places and their neighbours: 278 run, 277 passed; the one that failed was the first of the three above. A wider look at saves, contracts and receipts (403 run) found the other two.
- After the repair: contracts, old saves, merchants, requests, ventures and the new tests, 375 run, 375 passed. `fes-data`: 197 of 197.
- Rules switched off once: tax on the whole amount, the coins kept for other wishes, one stock for all names of a good, the limit of the exchange, the premium a house pays. The five tests of these rules failed, the other five passed; then the rules were put back.
- fmt and clippy (all targets) clean.

**Not run:** the whole suite, the full map. The client follows with the package report.

**Older tests that may turn red:** tests that compare hashes of the sample world over years, and `economy_health`: households now spend savings on names once a guild has one.

**For the next task:** `Tools/v44/native/contract.md` 3.7 lists neither `discontent` (R9) nor `names`; no screen shows them yet. That is for the client's builder.
