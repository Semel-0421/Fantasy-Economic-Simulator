# Stage 3: the causes behind the acceptance run's open points

Model: Opus. Order of 12-27 ("find the causes"). Branch on top of `origin/rust-port` `5324ee71`.

**In short**

| Point | Cause | Year 10 | Kind | State |
|---|---|---:|---|---|
| 1. Second passes of the opening | One employer's hires are each checked against its whole purse, and the quarter's company tax is taken after the check | 4.3 s | who gets hired: a rule | choice A **built** (last part of this file) |
| 2. `keep_facilities_in_cash` | Each bond sale asked every group of the world, although few still have coins | 4.8 s | plain fault | **repaired**, about two fifths gone |
| 3. Hiring survey, `rows_loop` | More lots of different sizes, times more free rows tried for each | 11.6 s | growth of lots and free rows | no repair kept; hangs on point 4 |
| 4. Yearly step of the lots | The price index moves once a year; for about ten weeks each delivery has another price and cannot join | see point 4 | rule (terms of the join) | choice B **built** (last part of this file) |
| 5. `agents.defense` | While a pledged lot in a purchase is unpaid, every settled lot rebuilt the list of all estates | 1.5 s; 2.1 s over all sales | plain fault | **repaired**, about three quarters gone |
| 6. Memory outside the counts | The tax list of the quarter keeps its largest size; the second pass of an opening adds 440 to 490 MiB to the peak | – | none is a growing fault | option below |

- Two repairs, `67cc7119` (point 5) and `e8105c83` (point 2). Year 10 replayed before and after gives the same world hash and the same save, byte for byte.
- **The most useful decision is point 1**: a running total for each employer would have avoided both second passes of year 10.
- **The most far-reaching one is point 4**: it also drives point 3, and so G2 and the hiring survey for each facility.

## How it was done

- Code and the raw files of the acceptance run first. Then replays of single years from its yearly saves, with counting lines in copies outside the repository, and one run of four years each on the tree of stage 0 (`633a6e8d`) and on the acceptance tree. No run was longer than 10 minutes.
- `FES_WORKERS=1`, `probe` on. Seconds marked "year 10" without a remark are those of the acceptance run. The counting lines make a run slower, so seconds from those copies are named as such.
- Files in `stage3-findings/`: `openings.csv` (hires asked, payable and declined at each opening of six years), `hires.csv` (each hire with price, coins and outcome, for years 1 to 4, 7 and 10; "stage2" is the acceptance tree).

## 1. The second passes of the opening

**Who is refused.** Always a hire, never a new merchant. All but the one at 494 are asked by private enterprises (kind 3).

| Turn | Employer | Hires payable | Refused, price | Its coins at the start | Before the hires | Why |
|---|---|---:|---|---:|---:|---|
| 221 | 3227 | 2 | 50,000 | 78,397 | 75,817 | counted twice; 24,183 short |
| 273 | 2893 | 1 | 50,000 | 418,922 | 0 | company tax |
| 325 | 3369 | 2 | 10,000 and 50,000 | 219,930 | 0 | company tax |
| 377 | 2438 | 5 | 180,000 | 2,807,915 | 454,663 | tax, then four hires for 290,000; 15,337 short |
| 481 | 2655 | 1 | 10,000 | 232,843 | 0 | company tax |
| 481 | 3274 | 1 | 10,000 | 100,000 | 0 | company tax |
| 481 | 3574 | 2 | 50,000 | 183,479 | 183,479 | counted twice; 46,521 short |
| 494 | 26 (a company, kind 0) | 2 | 180,000 | 198,246 | 202,393 | counted twice; 157,607 short |
| 533 | 2700 | 2 | 180,000 | 283,548 | 287,137 | counted twice; 72,863 short |

**What takes the coins.** Two things, both inside the opening. Not auctions, mining fees or far owners.

- *Counted twice:* `prepare_hires` (`agents/intermediation/hiring/lifecycle.rs:566`) asks for each hire alone whether the employer can pay. Two hires of 180,000 both pass with 198,246 coins.
- *Company tax:* `apply_opening` calls `settle_continuing_companies` (`lifecycle.rs:359`) after that check and before `complete_hires` (`lifecycle.rs:592`), which pays.

A refused hire makes `open_quarter` (`lifecycle.rs:260`) restore the checkpoint and run the whole opening again without it.

**Why stage 2 made it frequent.** The same four years, turns 26 to 221, on both trees:

| | Stage 0 | Stage 2 |
|---|---:|---:|
| Hires asked | 88 | 117 |
| Of these payable | 62 | 105 |
| Employers with several payable hires in one opening | 0 | 10 |
| Employers with several lots waiting for a hire | 1 | 12 |
| Median hired lot | 5 units | 8 units |

The deliveries of a quarter are now one lot, so lots are larger and more of them are worth a row of their own. In 9 of the 12 cases the lots are two of the same shelf, from different quarters. Commits of stage 2 on this path: `124d2938`, `93b19f0e`, `a8d1938a`. Only these four years could be compared; there are no later saves of stage 0.

**Cost.** Year 10: 2.5 s for the two restores and about 1.9 s for the second `apply_opening`. Turns 494 and 533 took 4.1 and 3.2 s for the opening, turns 507 and 520 took 2.6 and 1.9 s.

**Must it run twice?** Not for the double count: that is known before any costly part. For the tax it needs the tax first. I found no early decision that always gives exactly today's result, because coins can also come in during the opening (refunds, payouts, the sale of own rows).

**Choices** (who is hired can change, so nothing was done):

- **A. Running total** in `prepare_hires`: each paid hire of an employer lowers what is left for its next. Settles 221, 494 and 533, so all of year 10's 4.3 s. In the 113 employer cases of `hires.csv` it would have refused exactly the three hires that were refused, and no other. It differs from today only when coins that arrive during the opening would have covered the rest. I would take this one.
- **B. Settle or compute the company tax before the check.** Settles 273 and 325. With A also 377 and 481. A larger change in the order of the opening.
- **C. Leave it.**

## 2. `credit/keep_facilities_in_cash`

**Cause.** `agents/credit_system.rs:582` tops up each facility short of cash: own group's coins, then shares, then a bond. For each bond, `group_subscribers` (`agents/bond_desk.rs:532`) went over all groups, closed ones too, and `raise_as` (`bond_desk.rs:725`) read the whole bond table even when nobody bought.

**What grew**, year 2 to year 10: facilities still short after their group's coins 121,130 → 174,486 (1.44), because fewer groups have coins to spare (626 → 201); groups in the table 7,680 → 9,534 (1.24). Bond sales without any buyer were the largest part: 93,573 → 118,695 sales, 2.3 → 4.1 s in the counting copy.

**Plain fault, repaired** in `e8105c83`: only groups with coins on offer are asked, and the bond table is read only when somebody buys. Tests: `a_sale_asks_only_the_groups_with_coins_on_offer` (144 asked instead of 3 before), `an_issue_without_a_taker_reads_no_bond`.

**Left:** `list_shares` (`credit_system.rs:663`) that finds no buyer, 0.4 → 1.2 s in the counting copy. It scans the share table again for each facility. It also changes state on the way, so it cannot simply be skipped; not touched.

## 3. The hiring survey's `rows_loop`

**What it looks at** (`agents/facilities/remote_sale/quotes/hiring.rs:215` and `:254`): for each shelf, each different lot size, each free row with room for it, each destination.

| | Year 2 | Year 10 | Factor |
|---|---:|---:|---:|
| Different lot sizes, over all shelves | 431,921 | 662,618 | 1.53 |
| Rows with room tried for each size | | | 1.89 |
| Destinations for each table built | | | 1.07 |
| **Destinations** | 1.86 M | 5.80 M | **3.12** |

The shelves stay level (69,040 and 69,312). More rows are tried because fewer are employed (1,938 → 695 contracts). So the loop follows lot sizes times free rows, not the lots alone.

**A repair I took out again.** 36 % of the tables built in year 10 repeated an earlier one, for lots larger than the vehicle's largest room. Sharing them gave the same world and 36 % fewer destinations, but no time: five alternating runs of turn 494 gave at best 1.94 s without and 1.95 s with it. The repeated tables are the cheap ones. It is not on the branch.

**What would help:** fewer different lot sizes, which is point 4. Besides that, a sample of turn 494 shows 11 % of the loop in the question which tax regime the owner has (`tax/scope.rs:18`), asked again for every load, and about 9 % in the tolls of the way. Keeping these answers would save perhaps 1 to 2 s of year 10. It would make every year faster, not the growth smaller, so I left it for you to order.

## 4. The yearly step of the shelf lots

**Not the harvest.** Nearly all are lots of facilities, first livestock, meat, hides, ore, salt, timber, fibre, clay and fish, then clothes, shoes, cloth and candles.

**Cause.** Once a year the price index of each continent moves (`economy/currency.rs:119`, read as `anchor_mul` in `economy/pricing/mod.rs:341`); in year 10 at turn 521, by −1 to +3 %. Prices then follow in small weekly steps, 0.45 % in the median, for about ten weeks. The join (`economy/markets/lots/join.rs:26`) takes only lots of the same owner, **the same intake price** and the same currency. So for these weeks each delivery stays a lot of its own.

| | Quarter before | First quarter of the year |
|---|---:|---:|
| New lots in a week | 2,500 to 2,900 | 5,500 to 7,800 |
| Shelves whose price did not move | 16,405 of 21,522 | 4,876 of 21,360 |
| Different prices for an owner and shelf in the quarter | about 1.5 | about 3.0 |

Each opening also adds 7,000 to 10,500 lots, because the first delivery of a quarter may not join an older one; normally these are sold within the quarter.

**Why they do not sell.** The shelves hold more than is bought, and older lots go first. At the end of year 10, 456,828 of 533,263 lots (83 % of the units) had arrived more than two quarters before. The 39,259 pairs of owner and shelf hold 13.6 lots each; a tenth of the pairs holds 52 % of the lots.

**Cost.** Not measured for the step alone. The lots as a whole carry most of the growth of the hiring survey (+8.5 s from year 2 to year 10) and of the remote sale (+2.4 s).

**A rule, so only choices.** Counted on the world at the end of year 10, without its later effects:

| Choice | Lots | Different sizes on facilities' shelves | What it changes |
|---|---:|---:|---|
| As today | 533,263 | 175,311 | – |
| **A.** Join at the same price across quarters | 286,940 | 100,532 | An old lot takes in new goods, so the order of arrival between quarters is lost for equal prices |
| **B.** Join within the quarter at any price, with the mean price | 497,446, falling further with time | 165,574 | The intake price: storage and the loan value of pledges (`lots/pledges.rs:49`, `:77`) read it |
| **C.** Both | 39,259 | 17,759 | Both of the above; one lot for each owner and shelf |

B removes the yearly step. A removes more of the old stock. B counts too few: lots older than three quarters were left as they are, because their quarter is not known. None of them makes the goods sell; that stays a matter of balancing. The arrival order between quarters is written in the wholesaler design, section 2, so A and C need that text changed.

## 5. `agents.defense`

**Which count it follows.** Not the lots bought: they stay near 8,500 for each purchase week. Most weeks take 1 to 4 ms for the payment; some take 120 to 330 ms. In those, a pledged lot was in the purchase, and until its lien was paid `settle_liens` (`agents/credit/liens.rs:170`) rebuilt the list of all estates for **every** lot settled. So it followed estates (1,926 → 3,667) times lots settled in such weeks. The same path is used by all sales: 540,865 calls, 2.1 s of year 10 in the counting copy.

**Plain fault, repaired** in `67cc7119`: a sold lot without an unpaid lien of its own returns at once (`has_unpaid_lien`, `economy/markets/lots/pledges.rs:332`). The list was built 166 times in year 10 after that. Test: `a_lot_without_a_lien_is_paid_without_the_bills`.

The rest, `defense/purchase` (0.28 → 0.44 s), follows the lots on the shelves.

## 6. Memory outside the counted lists

**The peak is the second pass.** It always falls in the opening. Ordinary openings of year 10 reach about 1,740 MiB, the two that ran twice 2,213 and 2,278 MiB (these are the figures of the replay, which start from a save). Choice A of point 1 would take them back to the ordinary level.

| Holder | Year 2 → year 10, MiB | Remark |
|---|---|---|
| Company tax of the quarter (`agents/intermediation/tax.rs:78`) | 320 held, all years | The largest single holder. Used 170 to 181 at the end of a quarter of year 10, 92 at the year's end. The list grew by doubling and never gives room back |
| `stats_history` | 65 → 187 | Keeps ten yearly records and four quarters (`stats/aggregate.rs:14`), so it stops growing after year 10 except for new groups |
| `price_evidence` | 96 → 180 | The same limits |
| `economy.markets` | 65 → 102 | Follows the lots |
| Freed memory the allocator keeps after a peak | about 373 at the end of year 10 | Resident size less live size |

Live memory altogether 1,095 → 1,234 MiB, resident 993 → 1,607 MiB. So most of the growth seen from outside is what the allocator keeps after the peaks, then the two histories.

**Option, not done:** give back the unused room of the tax list at the end of each quarter, up to about 140 MiB. It changes no result, but the list then grows again in the next quarter.

## The repairs, checked

On the head `e8105c83`:

- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.
- `cargo nextest run --workspace --all-features`: 3,550 passed, 0 failed, 96 skipped (954 s).
- Each new test failed before its repair and passes after it.
- Year 10 replayed from the acceptance run's save of year 9, with `5324ee71` and with the head, in turns: always the hash `14793034667066056047`, and the final save is the same byte for byte.

| Seconds of year 10 | Before (4 runs) | After (2 runs) |
|---|---|---|
| `credit/keep_facilities_in_cash` | 5.7 to 6.1 | 3.0 and 3.7 |
| `agents.credit` | 6.7 to 7.0 | 4.1 and 4.7 |
| `agents.defense` | 1.5 to 2.0 | 0.4 and 0.5 |
| The whole year | 105.6 to 116.9 | 103.8 and 115.6 |

The container was slower than in the acceptance run, so compare only within the table. The whole year varies by more than the repairs save: about 3.7 s, 3 %, from the two systems. What the sales in other systems save by point 5 is not visible in this noise.

## Open questions for the lead

1. Point 1: decided, choice A (order of 12-28). Built, see "Point 1, choice A, built".
2. Point 4: decided by the user, choice B (12-28). Built, see "Point 4, choice B, built".
3. Point 3: shall the repeated tax and toll questions be kept in a table (perhaps 1 to 2 s of year 10)?
4. Point 6: shall the tax list give back its unused room?

## Not checked

- The gates were not measured again: no ten-year run, as ordered. Whether G2 falls under 1.5 is open. The two repairs hardly touch the opening weeks, so I expect no large change from them.
- The effect of the choices of points 1 and 4 on later turns. The counts are taken from worlds that ran without them.
- Stage 0 after year 4, since there are no saves. So the later second passes are explained by the same mechanism, not by a comparison.
- Seed 2, and more than one worker.
- `list_shares`: which of its scans could be shared.
- Choice A of point 1 at turns 234 to 325 and 390 to 481: there I have the refused hires with their coins, not all the others.

## Point 1, choice A, built

Commit `89c85dea`, on `8b77a910`. Compared on turns 130 to 383, which hold turn 221. **Year 10 was not replayed**: its starting save was deleted after the diagnosis, and making it again takes longer than the 10 minutes allowed.

**In short:** the world hash is the same after each of the 254 weeks compared. Two openings ran twice before, none does now.

**What changed**

- `prepare_hires` (`agents/intermediation/hiring/lifecycle.rs`) keeps for each employer what its accepted hires of this opening cost. The next hire is checked against the rest. The order of the hires is as before.
- The check and the payment now ask for the same price and the same exchange (`hire_cost`, `pay_hire`, `quote_exactly` in `economy/settlement/exchange.rs`).
- Only the employer's coins are lowered. The shared exchange reserve is not, and coins that a group gets from an earlier hire are not counted for it. Both are as before; such a case would still run the opening twice.
- No saved field and no save version changed.

**Tests**

- New: `a_second_hire_beyond_the_employers_coins_is_refused_in_the_first_pass`. It failed before the change (two passes) and passes after it.
- Two older tests produced the second pass by the double count, which no longer happens. They now produce it by the company tax, so the restore stays tested.
- `cargo fmt --check` and clippy with `-D warnings`: clean. `cargo nextest run --workspace --all-features`: 3,551 passed, 0 failed, 96 skipped (1,156 s).

**Same world**

| Turns | Start of the run after the change | Weeks | Hashes that differ | Openings run twice, before | After |
|---|---|---:|---:|---|---|
| 130 to 227 | save before turn 130 | 98 | 0 | 130 | none |
| 228 to 383 | save of year 4 | 156 | 0 | 299 | none |

- Turns 20 to 129 were run only on the base. No opening ran twice there.
- Turn 130: employers 11 (three hires) and 3031 (two hires) were refused. Turn 299: employer 2556 (one hire). All were counted twice. The same hires are refused now, in the first pass.
- Turn 221 ran once on the base too. The world is no longer that of the acceptance run, because the families' investments came in between.
- **The tax cases** you expected to remain did not come up in these years, so I cannot say how often they occur in this world. The mechanism is unchanged and the two tests above still go through it.

**Seconds and memory of the two opening weeks** (three runs each in turns, `FES_WORKERS=1`, nothing else running; peak of the process in that week)

| | Turn 130, before | After | Turn 299, before | After |
|---|---|---|---|---|
| `begin:open_quarter` | 3.0 to 3.3 | 1.4 to 1.5 | 3.0 to 4.0 | 1.2 to 1.3 |
| of it, restore | 1.0 to 1.1 | 0 | 1.0 to 1.4 | 0 |
| The whole week | 10.2 to 11.6 | 9.4 to 11.1 | 8.9 to 14.2 | 7.8 to 8.5 |
| Peak, MiB | 1,140 | 864 | 1,293 | 879 to 880 |

- The whole week varies by more than the saving on this container; the row of the opening is the reliable one.
- Over turns 228 to 383 in one run the peak fell from 1,906 to 1,417 MiB.
- Opening weeks that already ran once take the same path as before. Their times in the long runs differ in both directions, because two runs shared the machine.

## Point 4, choice B, built

Commit `fd24794d`, on `b54d2a08` (`rust-port` with point 1 in it). Compared over years 5 to 7 (turns 228 to 383), from the save of year 4; one run took 7 minutes. The measured copy lacked only the `saturating_sub` line below, which changes a result only where the plain minus would overflow.

**In short**

- The yearly step is gone: 1,300 new lots a week in the first quarter of a year instead of about 6,000. After three years there are 23 % fewer lots.
- **The time saved is not clear yet.** The long runs show a shorter hiring survey, the repeated short runs do not.
- The memory peak of the run rose, because one opening ran twice for the company tax. That is choice B of point 1, which was not ordered.

**What changed**

- `economy/markets/lots/join.rs`: lots join when owner, currency and kind of cost are equal and both have an intake price or both have none. The joined lot takes the mean of the two prices by units, rounded to the nearest coin, a half up, in `i64`.
- A third delivery joins the already rounded mean. So each join can move the price by up to half a coin.
- No saved field and no save version changed.
- `quote_exactly` (`economy/settlement/exchange.rs`) now uses `saturating_sub`, as you asked after the review of point 1.

**Lots**

| | Before | After |
|---|---:|---:|
| New lots a week, last quarter of a year (three years) | 2,690 to 2,856 | 1,230 to 1,290 |
| New lots a week, first quarter of a year (three years) | 5,949 to 6,371 | 1,267 to 1,307 |
| New lots in an opening week | 9,997 to 10,563 | 10,018 to 10,473 |
| Lots at turn 383 | 464,977 | 357,974 |
| Units on the shelves at turn 383 | 12,584,669 | 12,568,698 |

"New" are lots that arrived in the week and still stand alone after the join; the opening week is left out of the first two rows. Ordinary weeks also fall by half, because prices move a little in every quarter.

**World hash:** differs from the first week, turn 228, on.

**Seconds** (`FES_WORKERS=1`)

| | Before | After |
|---|---|---|
| Hiring survey, years 5 to 7, long runs | 81.1 | 73.9 and 63.1 |
| Remote sale, years 5 to 7, long run | 44.3 | 44.4 |
| Hiring survey, one opening of year 6 / 7 / 8 | 3.0 to 4.0 / 3.7 to 4.0 / 2.1 to 3.3 | 3.7 to 5.0 / 3.3 to 3.9 / 2.4 to 3.6 |
| Remote sale, seven weeks of year 6 / 7 / 8 | 2.4 to 3.5 / 1.9 / 1.1 to 1.3 | 2.1 to 2.3 / 1.8 to 3.8 / 1.0 to 1.3 |

- The last two rows are three runs each in turns on a quiet machine. The long runs shared it with another run or with the tests.
- The two worlds also trade differently, so a part of each difference is not the join.
- The difference in lots grows each year (48,600 at turn 279, 107,000 at turn 383). Whether G2 gains from it can only be seen in a longer run.

**Memory peak**

| MiB | Before | After |
|---|---:|---:|
| The whole run | 1,428 | 1,708 |
| Without turn 377 | 1,428 | 1,398 |
| One opening of years 6 to 8, three runs each | 1,256 to 1,353 | 1,247 to 1,347 |

**Turn 377 ran twice after the change.** Employer 3369 had 100,000 coins at the check and one hire to pay. The company tax then took all of them, so the hire was refused at the payment. This is the tax case left open in point 1, now seen in this world too. The join did not cause the mechanism; it only led the world to such a case.

**Who reads the intake price**

| Reader | Effect of the mean |
|---|---|
| Storage charge, `markets/storage.rs:128`, `:131` | Price times units, so the sum stays the same up to the rounding |
| Pledges, `lots/pledges.rs:49` | Only asks whether there is a price; kept by your exception |
| **Loan value, `lots/pledges.rs:77`**, read by `credit/secured.rs:297`, `:937` | **Can rise.** It takes the lower of intake and today's price for each lot. One unit at 8 and one at 12 with today's price at 10 counted 18 and now count 20. It never falls, apart from the rounding |
| Agency's storage estimate, `intermediation/agency/offer.rs:815`, `:970` | None: it uses the list price, not that of a lot |

Not in your list:

- `markets.rs:209` to `:425`, the dealers' bids: they use the shelf price, not that of a lot. No effect.
- `lots/succession.rs:498`, a change of owner: the lot keeps its price, now the mean.
- `lots.rs:1180`, goods returned from an open purchase: they go back to their own lot. A purchase ends within the week and the join runs after it, so prices cannot mix there.
- `agents/receipts/codec.rs`, `validation.rs:81` and the save of the lots: they store the price and check that it is not negative. No effect.
- Units taken out of a joined lot carry the mean, no longer the price of their own delivery.

**Tests**

- New: `deliveries_at_different_prices_join_at_their_mean_price` (rounding down, a half, rounding up, the largest numbers; units and costs; the save reads back to the same bytes). It failed before the change.
- `lots_without_a_price_of_another_currency_or_kind_of_cost_stay_apart` replaces the test that kept other prices apart. A lot at 0 and a priced lot stay two.
- The sums of units and costs are checked by `units_and_costs_of_every_owner_are_equal_before_and_after_a_join`, which already used three prices.
- **One test outside the join had to change:** `a_seized_facilitys_week_stays_in_the_books_of_its_old_group` (`bank_system/handover_tests.rs`). It looks among the first 12 sellers of a small world for one that cannot pay its whole payroll, and in the changed world none of the 12 is one. It now raises the payroll of the facility it tries. What it checks is the same. I first made sure that no cost is lost: the next fitting seller of that world had goods without a recorded cost, and its books agreed.
- `cargo fmt --check` and clippy with `-D warnings`: clean. `cargo nextest run --workspace --all-features`: 3,552 passed, 0 failed, 96 skipped (838 s).
