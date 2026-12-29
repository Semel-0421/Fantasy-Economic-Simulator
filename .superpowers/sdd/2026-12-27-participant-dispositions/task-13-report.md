# Task 13: Carriers' markup and record (T1, T2)

`agents.trade_books` stays version 1 with two more columns, so a save made before this commit does not load.

## Built

- **`intermediation/carriage/ask.rs`** (new): `marked_up`, `fault_forecast`, and `FreightAsk { least, asked }`, the pair every caller now carries instead of one freight. It finds the price both sides agree on.
- **`carriage/quote.rs`:** `CarriageQuote::least`, `come_down_to`. The agency leg moved to `quote/agency_leg.rs`, which settles the freight with the agent's own test.
- **Callers that settle:** agency offers, remote sale (`remote_sale/quotes/outside.rs`, new), the opening plan, signing a supply contract, the weekly supply load.
- **`agents/trade_books.rs`:** `loads` and `faults`, counted at the week's close, halved at the year's. A load refuses a record with more faults than loads or a negative one.

## Decisions

- **Only firms of the kinds carrier and trading company mark up.** The style number of another kind says nothing about freight. One's own vehicle is priced at cost, without markup and record.
- **Who comes down:** the customer first tests the lowest price asked. If that gains nothing, the firm with the lowest least comes down, to the highest whole coin that still gains.
- **A load under contract is never dropped for its price.** Its size is worked out at the least freight, as before; then the markup gives way to the supplier's or buyer's purse and gain, down to the least.
- The price asked never exceeds what the shipper can pay.
- **Fault:** a carriage that ended late by the carrier's weeks, had a replacement for anything but a raid, or misses units. No fault: raids, losses inside the agreed allowance, goods handed back unharmed. A company's own goods are not counted.
- The expected damages are in the price a carrier asks, as `CarriageFaultForecast` has always worked. A faulty firm therefore asks more; it is not only ranked lower.
- **Not changed:** `quote/role.rs` (whether to become a carrier) reckons with the least freight and a clean record; hiring directly is compared with the price asked, not with what the firm would come down to.

## Tests touched

- `carriage_plan/pass.rs`: `the_lazy_outside_row_is_the_first_priced_option_with_room` is now `the_lazy_outside_price_is_the_lowest_of_the_options_with_room`. Signing needs two prices, which can come from two firms, and no longer one row.
- `carriage_plan.rs`, `remote_sale/quotes_tests.rs`: the new type; the reference quote takes the record.
- `remote_sale_tests.rs`: `quarterly_facility_sale_freight_changes_the_winning_destination` moved unchanged to `remote_sale_tests/carriers.rs`, so that the file does not grow. `contract_system_tests.rs`: `with_signer` is visible to the signing tests.

## Checks

- `cargo nextest run -p fes-sim --all-features` with `carrier_record`, `carriage`, `remote_sale`, `contract`, `trade_books`, `carrier_ask`: 241 tests run, 241 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.
- The tests of `tests/carrier_record.rs` first failed by not compiling. The nine tests of the callers were written after the code. To see them fail, coming down and the record were switched off in the finished code: eight failed. The ninth, `no_pair_loses_its_contract_to_a_markup`, passed, because a side that agrees on nothing falls back to the least. It and the two unit tests in `ask.rs` are not shown to fail.

Not run: the whole suite, the neighbours' suites, the full map, any long run, the client (a search finds none of the changed functions in it). Not measured: the time of the extra quotes; a customer that gains nothing at the price asked now searches for the agreed one.

**Older tests likely to fail:** those with a recorded freight or a recorded profit of a sale by an outside firm, since a drawn founder asks 0, 5 or 10 percent more.

## For the next task

`TradeBooks::carriage_record(carrier)` gives loads and faults for a view. Nothing shows them yet. Task 14 is not started.
