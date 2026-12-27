# Stage 2, part B: the fee check of the mining rights, auctions that never close, lapsed mines

Model: Opus. Order S2-B of 12-27 with its amendment. Base: `a22c4b22` (`claude/m3-view-fields` with `origin/rust-port` merged). Large set = `data/fullscale`, seed 1, game build.

**In short**

1. The fee check now reads the production lines from the shared weekly cache. World hash and save of year 5 are the same; `economy.mining_rights` falls from 36.8 s to 0.16 s in five years.
2. Auctions: only shelf lots block them. A seized facility keeps producing by design, so its shelf never empties and the auction can never close. The documents say when an auction closes and are silent on the shelf. Repair I would build: **the lots stay the facility's and pass to the buyer with it.**
3. That repair does not empty the table. The next obstacle is that the only allowed buyer, the family of the node, has no money. This wait is in the design and can last for ever: **a question for the user.**
4. The two lapsed mines could not pay in week 261: 1.52 and 1.57 million against a fee of 1.664 million. Both had the fee months before, were refused because of the dividend buffer, and then paid the money out as dividends.

## Part 1: the fee check

`can_spare_fee` built the table of all production lines for each mine that asked. The pass now takes `shared_lines` (`agents/production/lines_cache.rs`) once, when the first mine asks. This is the cache that production and the requests already use, keyed on every input of `lines_of`. During the pass only coins and rights change. Builds with `testing` compare the table with a fresh `lines_of` at the end of the pass.

Five years, one worker, both programs side by side on the same machine:

| | before | after |
|---|---|---|
| `economy.mining_rights`, five years | 36.83 s | 0.16 s |
| of it year 4 / year 5 | 32.58 / 4.23 s | 0.06 / 0.08 s |
| slowest week of the system | 4.53 s (turn 215) | 0.03 s (turn 257) |
| whole week, turn 212 | 5.61 s | 1.67 s |
| all weeks | 933.6 s | 895.0 s |
| hash at the end of year 5 (turn 280) | `14160262651055463828` | `14160262651055463828` |
| the same with four workers | | `14160262651055463828` (0.15 s for the system) |

The hashes at the ends of years 1 to 5 are equal before and after and equal to those of B1; the three saves of year 5 are equal byte for byte. The seconds are higher than in B1 (26.9 s in ten years) because other work ran on the machine; both programs had the same load.

fmt and clippy (`-D warnings`, all targets and features) clean. 183 tests on mining rights, metals and rights: all passed. The present code decides correctly; no result changed.

## Part 2 (a): auctions that never close

### What holds them

Only shelf lots.

- B1, all ten years: every refusal for a pending title is a lot (`lot_hits` = `fail_pending_title`, for example 159,232 in year 10). `first` stops at the first source, so I also looked behind the lots: in the saves of years 2, 3 and 5 **no** seized facility has a secured bill or a request flight; in the twelve weeks after year 2 none owed storage. It cannot get new ones: it posts no requests (`requests/post.rs:247`), and only facilities with an NPC owner may draw bills (`credit/secured.rs:810`).
- One year has 52 checks, and the rows stay:

| end of year | auctions | due | median time past due | over a year past due | lots per facility (median) | without a lot |
|---|---|---|---|---|---|---|
| 2 | 1,192 | 1,175 | 42 weeks | 433 | 98 | 8 |
| 3 | 1,718 | 1,709 | 78 weeks | 1,161 | 131 | 32 |
| 5 | 2,272 | 2,267 | 158 weeks | 2,015 | 181 | 54 |

An auction is meant to take 2 weeks (`bank.auction_weeks`).

### Does it go on producing? Yes, so the shelf never empties

Twelve weeks from the save of year 2, 1,192 facilities:

- 1,097 of them put new lots on the shelf; at 987 the shelf grew, at 74 it shrank. 14 of the 1,319 facilities seen were without a lot at the end of some week.
- About 0.5 % of the lots leave the shelf in a week.
- The 95 that deposited nothing went from 2,410 to 2,370 lots. **So stopping production would not free them either, not within years.**

### What it costs

- At the end of year 5 the bank holds 2,272 of 12,648 open facilities (18 %) and their lots are 368,718 of 1,257,599 shelf lots (**29 %**). The growth of the shelves in B1 comes in good part from here.
- 173.8 million coins lie in these facilities, which pay no dividend, and goods worth 979 million at list price.
- **The player is blocked too:** `close` tests the title before the bid (`bank_system.rs:409`), so a winning bid on a producing facility never closes.

### What the documents say

| Subject | Text |
|---|---|
| When it closes | `SYS_BANKING.md`: "A winning bid is paid when the auction closes …; without a winning bid an NPC buys at the reserve price." DEC-039: "with no winning bid it is sold to a new NPC operator." No text lets goods delay it. |
| Production | `SYS_BANKING.md:360`: "belongs to `OwnerIds.Bank` until its auction closes; it keeps producing like an NPC facility." |
| Its shelf lots | **Silent.** |
| Its other goods and cash | DEC-125, facilities taken over at an auction: "the warehouse, cash and books stay as they were." Spec 2026-11-15, 6.8: when a facility "is seized or changes owner, the store goes with the facility like its warehouse". Both go with the facility. DEC-052 keeps only the player's lost warehouse apart, for eight weeks. |
| Arrears | DEC-109: "its sale settles any arrears." |
| Bills, requests | Silent for a seized facility. |
| Other changes of owner | They differ. In `BuyFacilityCommand` (code only) the seller's group keeps the lots. When a facility closes for good, its goods go to its owner (DEC-120, user 12-23). |
| What is left of the value | Spec 4a, K9 [User]: goes to the holders of the shares. |
| The code | `close`: "Keep a seized facility in custody until a bidder can pay." That names the money, not the goods. |

"Keeps producing" and "closes when the shelf is empty" cannot both hold. The second stands only in the code.

On 12-17 the user put a repair of the same fault off to the balancing pass, because it changes the golden files and leaves the question of the missing buyer (`2026-12-17-engine-speedup-integrated.md`, section 15). The code of then is commit `7e20d096`, with five tests; it is still on GitHub.

### The possible repairs

| | What happens | What it touches | Facts |
|---|---|---|---|
| **1. The lots pass with the facility** | They stay in the facility's name; the buyer owns the facility | `pending_titles.rs`, `close`. No coin, lot, cost basis or save field moves | The buyer gets the goods for nothing: the median shelf is worth 396,049 at list price (year 5), the most common reserve price is 240,001. At 1,209 of 2,272 the goods are worth more than the reserve |
| 2. The lots go to the old group | As in `BuyFacilityCommand` and DEC-120 | `close`, a transfer as in `inherit_facility_title` (`lots/succession.rs`), storage debts | Nearest to K9. Every row has an old group on the same continent. A lot reserved for a buyer blocks the transfer: 126 of 1,319 facilities had one, 103 of them in all twelve weeks |
| 3. Custody without deposits, the lender sells the lots | A new sale by the bank | Production, `bank_seizure.rs`, the lender's accounts | Contradicts "keeps producing". The dealers' cash and the demand limit the sale. No lender needs it: no loan is larger than its reserve price |

**I would build 1**, with one difference from the parked commit: a reserved lot does not hold the sale either. The reservation names the lot, and its seller is the facility before and after. Bills and flights keep blocking as today; both end by themselves, and none was found. Whether the goods should be in the price is a value for the balancing and does not stop the repair.

### What repair 1 does not solve: nobody can buy

I ran the parked rule in a throwaway build for twelve weeks from the save of year 2:

| | now | parked rule |
|---|---|---|
| closed | 0 | 99, 66 of them in the first week |
| open auctions after 12 weeks | 1,333 | 1,232, and rising again after the first week |
| checks free of a title | – | 12,741 |
| of these refused because the family lacks the cash | – | 12,540 (98 %) |
| refused because of the asking price | – | 102 |

Only one buyer is allowed, the family of the facility's own node, and it needs the reserve price plus the missing starting cash at once. At the end of year 5:

- 638 nodes have auctions; the families of 291 have no coin; those of 87 can pay for the cheapest one.
- All auctions together need 1,140 million; these families have 109 million.
- Taken one by one, each of the 2,272 facilities has some group on its continent with the money. The old group itself could pay for 397.

**This is the conflict for the user (point 3 of the amendment).** Spec 4a, K9: "the family of the node buys at the reserve price once it can pay." The design asks for the wait, and for most rows nothing ends it. DEC-039 and `SYS_BANKING.md` read as if there were always a buyer. What could end it: other groups of the nation or continent may buy; the reserve price falls each week; the old group may buy back; after some time the facility closes for good. This was R3 in the plan of 12-17 and is still open.

## Part 2 (b): the two lapsed mines

Flat start on `data/free`, seed 1, 265 weeks. B2's case came up again: `argen_mine` 194 (nation 1) and 196 (nation 0) lapse at turn 260, the 261st week. The other four mines renewed at turns 212 to 214.

### Which condition refuses

| Condition | Can it refuse a mine that can pay? |
|---|---|
| Dividend buffer (`can_spare_fee`) | **Yes, before the last week:** cash − fee must be at least 26 weeks of costs at full capacity |
| Cash (`if_affordable`, `NoFunds`) | Only if cash is under the fee. In the last week and after a lapse it is the only test that counts |
| Quota | No. The renewal does not read it; it only sets the fee |
| The nation's offer | No. It fails only for a facility that is no mine or lies in no nation |

### The two cases (fee 1,664,000)

| | mine 194 | mine 196 |
|---|---|---|
| weeks with the fee in cash | 13 (turns 211 to 223) | 24 (turns 211 to 234) |
| highest cash | 2,111,182 (turn 213) | 2,843,563 (turn 215) |
| buffer asked in that week | 1,226,862 | 1,271,270 |
| short of fee + buffer | 779,680 | **91,707** |
| cash at turn 260 | 1,524,199 | 1,570,748 |
| short of the fee | **139,801** | **93,252** |

So "1.5 million in cash" was not enough. But both could have paid for months.

**Why the money went.** The renewal and the dividend use different buffers.

- The renewal counts a week at full capacity: about 47,000 of costs, so a buffer of 1.2 million.
- The dividend counts the week as it was. From about turn 214 the mines dug 5 units a week instead of 50, so that buffer is small. On top it keeps only the part of the fee for the passed weeks (at turn 215, 83 %).
- Everything above is paid out at 10 % a week (`upkeep.rs`). I did not read the dividends themselves, but the fall of the cash fits: 66,493 in the week after turn 213. The cash slid down to the saved part. At turn 240 that part is 1,536,000 and mine 194 had 1,547,159. In the last 20 weeks the mines earned less than their wages, so the last 8 % of the fee never came.

No emergency had suspended the purchases of either nation. I did not look into why the mines dug so little.

**After the lapse** the cash does not move any more: an idle mine pays no wages and earns nothing, and the fee stays the same. Both ask again every week and miss by the same amount for ever.

**For the decision:** the user's rule of 12-26 is that the mine saves the fee and renews in its last year. The buffer was added in the review of W4, so that a renewal does not take the working cash. Together they can refuse a mine that has the fee and then let it pay the fee out. Ways out: the dividend keeps the whole fee in the last year; or both use the same buffer; or a lapsed mine may pay in parts. Nothing was changed.

## Not done

- No repair of the auctions or of the renewal, as ordered.
- The twelve-week trial used the parked rule, not repair 1 as I would build it. The difference is the 126 facilities with reserved lots.
- One seed. The trial programs and the changed copy of the engine were never committed.
