# Scan A: `agents/merchants/` and `agents/intermediation/`

Checkout `D:/FES-work/m3-scan` at 9021eb8e, read only; nothing built or run. All pass counts below are worked out from the code, none is measured. Paths are relative to `engine/fes-sim/src/agents/` unless they start with `economy/`.

## Listed sites (34)

| `file:line` | function | what bounds the passes | class | cost of one pass |
|---|---|---|---|---|
| `intermediation/agency/offer.rs:659` | `minimum_floor` (also behind `minimum_commission`, 0..1000) | binary search | bits | cheap valuation of a computed sale |
| `intermediation/agency/offer.rs:721` | `MarketTerms::sales` | clearances until the contract ends | rows | cheap |
| `intermediation/carriage.rs:94` | `AggregateRoute::between` | road hops, a `seen` set stops a cycle | rows | cheap |
| `intermediation/custody/returns.rs:116` | `place` | shelves and warehouses with room; each pass fills one or ends | rows | touches tables |
| `intermediation/expected_profit.rs:286` | `marginal_bid` | binary search | bits | cheap, maps the alternatives |
| `intermediation/expected_profit.rs:389` | `minimum_freight` | binary search | bits | cheap |
| `intermediation/hiring/succession.rs:321` | `buyout_payment` | binary search | bits | cheap |
| `intermediation/partnership/quarter.rs:210` | `pay_profit` | the surplus, one silver a pass in the bad case | **amount / stall (KNOWN)** | full valuation, binary search, transfer |
| `intermediation/partnership/quarter.rs:278` | `largest_payout` | binary search | bits | a split over the partners |
| `intermediation/relocation/forecast.rs:49` | `has_tax_saving` | tax-rate intervals in a year; `announced_rate` always returns an end after `week` | rows | up to one taxpayer lookup a week |
| `intermediation/relocation/forecast.rs:333` | `Pricing::period` | quarters and rate intervals; same progress | rows | cheap |
| `intermediation/tax/allotment.rs:351` | `offset_treasury_balances` | each pass uses up a debit or a credit | rows | cheap |
| `intermediation/tax_books/postings.rs:163` | `Ascending::at` | iterator walk | rows | cheap |
| `merchants/exits/estate.rs:786` | `end_idle` | each estate is popped once | rows | cheap |
| `merchants/flow_job.rs:483` | `move_cell` | routes out of the node | rows | touches lots |
| `merchants/flow_job.rs:502` | `find_cell` | binary search over cells | bits | cheap |
| `merchants/job.rs:508` | cargo walk | cargo rows of a group | rows | cheap |
| `merchants/job.rs:521` | insertion sort | cargo rows of a group | rows | cheap |
| `merchants/job.rs:556` | cargo walk | cargo rows of a group | rows | touches lots |
| `merchants/job.rs:607` | cargo walk | cargo rows of a group | rows | cheap |
| `merchants/job.rs:618` | cargo walk | cargo rows of a group | rows | cheap |
| `merchants/job.rs:702` | cargo walk | cargo rows of a group | rows | cheap |
| `merchants/job.rs:717` | cargo walk | cargo rows of a group | rows | cheap |
| `merchants/job.rs:761` | parent chain | depth of the node tree | rows | cheap |
| `merchants/job.rs:769` | parent chain | depth of the node tree | rows | cheap |
| `merchants/job.rs:813` | parent chain | depth of the node tree | rows | cheap |
| `merchants/job_freight/intake.rs:34` | cargo walk | cargo rows of a group | rows | cheap |
| `merchants/job_requests.rs:254` | `walk` | at most 16 hops | rows | cheap |
| `merchants/job_requests.rs:475` | `cargo_of` | cargo rows of a group | rows | cheap |
| `merchants/job_requests.rs:492` | `remove_cargo` | cargo rows of a group | rows | cheap |
| `merchants/job_sales.rs:275` | `sell_to_dealer` | price bands of the dealer's bids, plus one for a cash rest | **per-unit-rows (mild, F3)** | transfer, goods records, a new lot |
| `merchants/job_search.rs:224` | `new_search` | cargo rows of a group | rows | cheap |
| `merchants/job_search.rs:560` | `affordable_units` | binary search | bits | cheap |
| `merchants/statics.rs:114` | `ways_toward` | breadth-first search, each node once | rows | scans all routes, at start only |

## Extra sites

| `file:line` | function | what bounds the passes | class | cost of one pass |
|---|---|---|---|---|
| `merchants/exits/estate/payout.rs:219` | `pay_claim` (loop at 230) | all who bore the loan's loss, per receipt | **per-unit-rows (F1)** | conversion quote and transfer |
| `intermediation/partnership/call.rs:125` | `draws`, `own_parts` (161), paid out in `call_members` (198) and `call_holders` (249) | members with any coin, per debt | **per-unit-rows (F2)** | transfer and account booking |
| `intermediation/hiring/lifecycle.rs:259` | `open_quarter` replay | each replay drops at least one hire or role | rows | FULL opening and a checkpoint restore |
| `merchants/bankrupt/titles.rs:23` | title index | 2 passes at most | rows | may walk the shelf |
| `merchants/exits/estate/payout.rs:291` | `affordable` | 3 tries | bits | cheap |
| `merchants/exits/estate/payout.rs:156` | `pay_batches` | batches and ranks, per receipt | rows | prices every payee of each claim |
| `intermediation/partnership/split.rs:20` | rest of a split | fewer than the weights | rows | cheap |
| `intermediation/carriage.rs:217` | raid-loss rest | fewer than the contracts | rows | cheap |
| `intermediation/carriage.rs:232` | `expected_raid_loss` | distinct rates | rows | cheap |
| `intermediation/carriage/quote/role.rs:200` | trips of a role | goods units over capacity, cut to a quarter | rows | cheap |
| `intermediation/relocation.rs:356` | `batches`, `estimate_weeks` | closed form | bits | cheap |
| `intermediation/relocation/schedule.rs:285` | `portions_for` | manifest items | rows | cheap |
| `intermediation/tax/allotment.rs:306` | `distribute` | three noble titles at most | rows | transfer |
| `intermediation/arrears.rs:88` | `collect_arrears` | open debts | rows | goes into F2 |
| `merchants/flow_requests.rs:121` | `fill` | carriers at the node | rows | transfers |
| `merchants/flow_requests.rs:231` | `road` | 17 hops | rows | cheap |
| `merchants/flow_job.rs:612` | `move_owned` | carriers at the node | rows | transfers |
| `merchants/job_bids.rs:139` | `most_paid_nearby`, calls itself | `judge_hops` deep, routes wide | rows | cheap |
| `merchants/job_beyond.rs:442` | `beyond_walked`, calls itself | `judge_hops` deep | rows | cheap |
| `merchants/job_search.rs:670` | `beyond`, calls itself | `judge_hops` deep | rows | cheap |

Relocation trips are value over a weekly cap. The caps were raised by 100 with the unit (`fes-data/src/config/defaults.rs:317`: 150,000 / 300,000 / 600,000; formerly 1,500 / 3,000 / 6,000), so the number of trips did not grow.

No new `amount`, `stall` or `step-search` site was found.

## Findings

### Known: `quarter.rs:210` `pay_profit`
Not reported again. Two notes.
- No sibling repeats: the other pay-outs of `partnership/` (`settle_row`, `pay_held`, `pay_capital_debts`, `week.rs`, `leaving.rs`, `closing.rs`) make one pass.
- An amplifier: `open_quarter` (`hiring/lifecycle.rs:259`) replays the whole opening once for each round of declined hires or roles, and the opening contains `pay_profit`. Three rounds pay the 6,538 passes three times. Read and certain as to the path; how often rounds repeat was not measured (`Counter::OpeningApplyRounds` counts them).

### F1: `merchants/exits/estate/payout.rs:219` `pay_claim`, per-unit-rows
**Path.** A lost loan of a private bank is borne by its capital and by its time depositors. `private_banks/lender.rs:397` `book_loss` splits the loss and keeps every share above 0 (line 412). `liquidation.rs` `end_loan` puts those bearers on the claim (`borne_by`). Each estate receipt then runs `pay_claim`, which splits the coins over all bearers and makes one `EstateRecovery` payment for each (lines 222-240). `need` and `cost` also price every bearer again for each receipt (lines 148-212).

**Scene.** Assume 40 depositors of like size, a loss of 12 gold and a receipt of 5 gold. Before: at most 12 bearers had a share of a whole gold, and at most 5 were paid. Now: the loss is 1,200 silver, so all 40 are bearers, and the receipt of 500 silver makes 40 payments. That repeats for each receipt until the claim is paid.

**How sure.** Mechanism read and certain. The number of depositors of a bank was not established, so the size is a guess.

**Repair.** Gather an estate's receipts of one opening into one payment for each bearer, or let a claim wait until its share is worth a gold for each bearer (or the estate ends).

### F2: `intermediation/partnership/call.rs:125` `draws` and `:161` `own_parts`, per-unit-rows
**Path.** A company that lacks coins for a wage, toll, tax or running cost calls its members, debt by debt (`call_members`, lines 185-206; `call_holders`, 237-250). `members` takes every row with cash above 0 (line 88). `draws` takes any part above 0 from each (line 132). `own_parts` splits what is missing over all partners by stake (line 163). Each draw is a transfer and an account booking. When a member has own coins, each call also builds an `AssetReader` (line 97).

**Scene.** A toll of 3 gold, eight equal partners, nothing left but their own coins. Before: 3 transfers of 1 gold. Now: 300 silver, 8 transfers of 37 or 38 silver. Also, a member with 40 silver in its purse, which was 0 before, is now drawn for each debt that reaches it.

**How sure.** Mechanism read and certain. Bounded by members times debts, so mild. How often companies come this far was not measured.

**Repair.** Call once for the sum of a company's debts of one currency and rank instead of once for each debt; or skip a purse below one gold unless it is needed to complete the payment.

### F3: `merchants/job_sales.rs:275` `sell_to_dealer`, per-unit-rows (small)
**Path.** One pass for each price band of the dealer's bids. `economy/markets.rs:394` joins neighbouring bands of equal price, and prices now differ by silver where they were equal in gold. Each pass makes a transfer, goods records and a new lot (lots never join, `economy/markets/lots.rs` `insert`). `proceeds` (`economy/markets.rs:324`) walks the same bands for route valuations.

**Scene.** Produce at 6 gold spoils by 80 per mille a week; one clearance a week and a queue of ten weeks. Before: bids 5, 4, 3, 2 gold, 4 bands. Now: 500 for the first three weeks, then a different price each week, 8 bands. It does not grow for grain and flour (the dealer's margin of one gold hides the loss for about 100 weeks), nor for fish and meat (their bids already differed by a gold each week).

**How sure.** Mechanism certain; the scene is worked out by hand and a ten-week queue is likely rare. Expect at most about twice the passes, for one good.

**Repair.** None needed for speed now. If it shows in a profile, round the band price down to a tenth of a gold.

**Side note (behaviour, not speed).** `quote_after` (`economy/markets.rs:346`) lowers the price to the cash a dealer has left. A dealer with 1,037 silver and a bid of 1,000 buys one unit for 1,000 and a second for 37. The rule is old, but the least such price was one gold and is now one silver. Worth a look before balancing.

## What was not looked at
- Nothing was run, so no frequency or time is known for F1 to F3.
- The loop, range and recursion greps covered all non-test files of both folders. The recursion grep is textual and can miss a call through another function.
- Read only through those greps and the payment-helper grep, not in full: `tax_books/stock.rs`; `tax/{severance,scope}.rs` and most of `tax/weekly.rs`; `custody/freight.rs`; `carriage/{dispatch,market_load,facility_direct,settlement,utilisation}.rs` and `carriage/quote.rs` with its inputs; most of `agency.rs` and of `hiring/{succession,valuation,mandatory}.rs`; `partnership/assets.rs`; `merchants/{job_beyond,job_carry,job_facility,job_trip,system,needs}.rs`, `job_freight/*` except the intake loop, `flow_job/imports.rs`, `aggregate*`; `exits/{waits,dormancy}.rs`.
- Iterator chains that make payments inside closures would show only through the payment-helper grep.
- Test files and `rig.rs` files were skipped.
