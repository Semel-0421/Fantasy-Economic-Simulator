# Decisions and patch log (from 2026-12-22)

Reference for the balancing research. Kept by the lead session; a new entry is added and pushed whenever a decision is made or a patch joins. Not reviewed (reference document, user 2026-12-23). Korean copy: `2026-12-23-decisions-and-patch-log.ko.md`.

Marks: **[User]** decided by the user. **[Lead]** decided by the lead session and reported to the user; stands unless the user objects. **[Finding]** measured or read from code, not a decision.

## 1. State of the branches

| Item | Branch | State on 2026-12-23 |
|---|---|---|
| Integration | `claude/plan4a-impl` | `6e50253c` |
| Seed founding fix | joined | in `64f948b9` |
| Plan 4c C1 (Tasks 0-2) | joined | `50378375`; full default suite 1970 passed on `a2f8606e` |
| Integer math (`fxmath`) | joined | `6e50253c`; full default suite 1911 passed on the branch |
| Merchant facility demand | joined | Joined 12-23. Three reviews found defects, the fourth passed (Antigravity); full default suite 2043 passed on `78f5c0b9`, and the joined tree has the same engine code |
| State bonds C1b | `claude/state-bond-c1b` | plan approved, build started in a cloud session |
| Statistics history and GDP | `claude/stats-history-build` | plan approved, build started in a cloud session |
| Hex trails | `claude/hex-trails-design` | design and plan; build after the merchant join |

Plans and designs: `claude/state-bond-plan`, `claude/stats-history-plan`, `claude/stats-formulas-design` (formulas design and the bond amendment, sections 8a and 8b).

## 2. Decisions

### Money unit and statistics
- **[User 12-22]** The engine counts in silver pieces, 1 gold = 100 silver, for accuracy. **[Lead]** The data move is proposed for the M3 join; the timing is not confirmed.
- **[User 12-22]** Purpose of the statistics office: NPCs decide from the published figures, and the player sees the same figures at the same time and can foresee and use the NPCs' moves.
- **[User 12-22]** The formulas design is approved; the user checks the arithmetic later.
- **[User 12-23]** GDP by expenditure is a later package of its own. The first package builds GDP by production and by income, real GDP, the deflator and the money figures, with no plug line.
- **[User 12-23]** Every wage the national wallet pays to households is government output, also the share of the wallet's excess and the wages paid out of a bond issue. No transfer reclassification. A memo line splits government output by source. (The accounts balance either way: the bond is a financial transaction, the wage is the income flow.)
- **[Lead]** The road toll gets a transfer kind of its own (a relabel; no coin moves differently). M1 and M2 by seat, M0 by currency. Dividends by account. A linked foreign flow is counted once, on the payer's leg.

### State bonds (package C1b)
- **[User 12-22]** A state bond is expected tax receipts drawn forward: the limit follows the expected tax. Debt service comes first. Default and moratorium do not exist in this game.
- **[User 12-22]** Crown businesses and the mint are crown assets, not tax.
- **[User 12-22]** Crown and noble funds stay in separate accounts. Nobles and royals may grant or lend to the treasury according to character; the royal house puts the state first, nobles their manor first. This raises or lowers their say in policy.
- **[User 12-23]** Privy purse: a crown purse beside the wallet. Mint profit and crown business income go in; it pays the court; it grants or lends to the wallet when the wallet is short.
- **[User 12-23]** Mining right to the state, minting right to the crown. History is a reference, not a binding model (it is a fantasy world).
- **[User 12-23]** Sale coins go to the account of whoever sells. Pieces the court bought from the purse are the crown's and their sale pays the purse; metal and pieces the state holds are the state's and their sale is plain wallet money (the decision of 12-13 stands for state sales). No coin carries a tag. So the stock of pieces is kept per holder.
- **[Lead]** `MiningRight`, `Fee`, `LobbyFee` are tax; interest on national-bank loans is crown income. Unpaid interest bears interest. A shortfall is shared among holders in proportion (largest remainder). Until character rules exist, the purse grants the wallet's shortfall to target every week, and while the state is behind the grant also covers arrears. The court's budget is a share of the purse and the court buys nothing while the wallet is under its target. A finished project of a held nation is kept across a new year and opens after the hold.

### Markets and merchants
- **[User 12-22]** A price above every facility's cap in a near-empty market is a balancing matter, handled in the last balancing pass.
- **[Lead 12-22]** A pledge is a lien, not a lock: goods pledged for a secured bill stay on sale, the proceeds pay the bill first (principal before discount, never above the balance), the rest goes to the owner. Face cap (50%), recourse, maturity and the price rule are unchanged.
- **[User 12-23]** Why merchant groups have no coins is traced first (measurement only); consignment or credit for such groups is not decided until the cause is known.

### Process
- **[User 12-23]** Decisions and patch history of this session and its sub-sessions are written down and pushed (this document). Balancing values are set in the last balancing pass.

## 3. Patches

### Joined
- **Seed founding** (`64f948b9`): the seed purchase of a founding.
- **Plan 4c C1** (`50378375`): Tasks 0-2 of the credibility plan. After the fourth review: claim columns follow the group table after every pipeline step. Four low points left for C2 (`finish:dispatch` is a bare call; the replay test does not exercise `run_system`; a weak `is_err()` in the no-drop test; test helpers bypass `run_step`).
- **`fxmath`** (`6e50253c`): `isqrt`, `sqrt`, `ln`, `log2`, `exp`, `pow`, `powi`, `normal_cdf`, `ew_update` in fes-core. `demand.rs` uses `Fx::sqrt`. The old `log2` in `demand.rs` is left in place (it differs by one raw step); the switch waits for M3 with the fixtures.

### In work: merchant facility demand
- Part A: each facility records the input units it could not buy within its price cap (`LackBook`, published as `FacilityDemand`); merchants count that demand when choosing a load. A shelf unit is counted for one facility only. The seed purchase has its own book.
- Part B: the lien rule above. Run 6: each open purchase of the player owns its liens; market store back at version 14, receipts at version 3.
- Reviews: run 5 BLOCK (cancelling the earlier of two held purchases paid the owner; fixed in run 6). Run 6 BLOCK (`repledge` bounded by free units, so a cancel on a lot that is both reserved and pledged panics; `funds_cover` does not cover the lender). Fixes ordered as run 8.

## 4. Findings for balancing

All from one run (data/free, seed 1) and one town unless stated; columns of different runs are separate runs, not isolated effects.

- **Merchant groups without coins.** In 44 of 56 weeks with a grain lack at the probed town, the groups at the neighbouring town had a budget below one unit (mostly 0). The grain was there (about 2,200 units at price 3), the lack was known and the trip paid (a unit worth 12-68 there against a cost of 5-9). Across the map 16-34 merchant rows a week (28 on average) stood at a trip choice with 0 coins. The cause is being traced (run 7).
- **Load capped at the lack.** A merchant's load for facility demand is cut to the week's lack (`merchants/job_search.rs`), so a trip carries tens of units. It bound in 4 of 6 loads and made the grain trip lose against another trip in at least 4 weeks.
- **Price above every cap.** 31 of 57 weeks with a lack at the probed town. It stops the facilities' buying, not the merchants' trip.
- **After the lien rule** the shelf of the probed town was nearly empty (1-24 units; before, 73-150 units of which most were pledged and off sale). Facilities bought 396 units against 468 before; weeks with a bill open on the cell fell from 69 to 7. The published lack is smaller where pledged goods are on the shelf, because they now count as on offer.
- **Bond arrears.** Arrears arise at the service of a week, the purse's grant comes at the week's close and payment a week later. In week 51 this sets the year's "behind" flag and the fiscal score is 0 although the purse could pay. Recorded as a known effect in the bond plan.
- **Government output.** A bond issue that pays wages raises nominal GDP by the same amount on both sides; the memo line by source shows the part.
- **`powi` drift.** Within its stated bound; up to about 3.5e-14 relative for a base very near one with a long exponent.
- **History volatility series.** Weekly moves under about 0.4% would have stored as 0 or 1 at the first scale; the plan stores the moments at a finer scale.

### Why merchant groups stand at 0 coins (run 7, 2026-12-23) [Finding]
data/free, 86 weeks, 128 merchant rows, seeds 1 and 2 (seed 2 in brackets). Full tables: `.superpowers/sdd/merchant-demand/report.md`, "Cloud run 7", on `claude/merchant-facility-demand`.
- **How wide.** Rows at 0 coins: 24 at week 4, 59 at week 13, 90 at week 86 of 128 (19, 57, 76). It starts in the first weeks; the growth is mostly employed rows.
- **Structure 1: employed rows.** About 90 of 128 rows are employed. They pay upkeep from their own coins first; after that the employer pays upkeep, tolls and fees and nothing refills the row. `try_start_trip` returns at `cash <= 0` (`merchants/job_search.rs:95`) before any trip or carriage request is weighed, so the row stands idle while its employer has coins (median 489-2,647). 1,301 of 2,129 trip choices at 0 coins are of this kind.
- **Structure 2: bankruptcy blocks itself.** The first attempt lists the row's cart on a shelf; the week's unpaid wages are then financed by a bill on that cart; nobody buys carts (no demand in 1,219 of 1,234 lot-weeks); the bill has recourse and is never written off; an open bill refuses bankruptcy. Bankruptcy was tried 923 times on 45 rows and completed 0 times (723, 41, 2).
- **Structure 3: a loan on cargo with no bid.** The bank takes cargo only at home's continent and only what has a bid there; the rest stays with the row and so does the loan; a row with a loan gets no second one and cannot go bankrupt. 23 of 26 loans lasted 13 weeks or more.
- **Values: why coins reach 0 at all.** Rows on their own account paid out 228,145 and took in 178,106 (203,726 / 193,566). Tolls and route fees are 101,534 of the outflow (87,274), more than the goods bought (56,554). In weeks 1-26 the road cost more than all goods sold. A start of 100 coins lasts 2-10 weeks of upkeep (10-50 a week): 40 of 43 such rows reach 0. Some rows load nearly all coins into one cargo (7,840 of 9,500 before a first sale). Surplus levy 15,851 (31,263).
- **Ways back that work:** selling cargo (the main one), association support (own-account members only). **That do not:** a new trip or a carriage request at 0 coins; a secured bill (needs a free lot on a shelf); a bank loan (only cargo is collateral: 808 of 834 requests had limit 0).
- Not known: how much each cause would free if removed alone; whether employed rows would find paying trips if they could look.

### Merchant exits (design, 2026-12-23)
Design draft: `Docs/superpowers/specs/2026-12-23-merchant-exits-design.md` on `claude/merchant-exits-design` (not yet approved, not built).
- **[User 12-23]** The three structures that keep merchant rows at 0 coins get a design of their own; the values (tolls, fees, starting coins, levy) stay for the balancing pass.
- **[User 12-23]** An employed row trades on its employer's capital: the employer keeps it in working cash and takes a share of the profit above it; the share is a term of the contract between the two. With it: the employer's capital comes back before anything is shared (a loss is carried forward); the capital put in has a limit and a row past it is dismissed; the share is a contract field now (config default by kind of employer), bargaining is a later stage.
- **[Lead]** Bankruptcy and loans follow the documents already approved and not built (a bankrupt leaves its loan unpaid; proceeds repay, the rest is written off; the lender bears the loss): an open loan or bill no longer refuses bankruptcy. Unsold assets pass to the row's owning group. A loan overdue past a limit puts the row into bankruptcy. Consignment or credit for a row without coins is dropped.
- **[User 12-23]** Bankruptcy ends the debts. Two approved rules are amended: "an open loan defers bankruptcy" (intermediation plan 12-11, R3) and the residual claim of a recourse bill (2026-12-09). A merchant loan overdue past a limit causes bankruptcy; proceeds and assets go to the creditors; what is still unpaid ends as the creditor's loss; a recourse bill also ends there. Until bankruptcy, recourse stands as today.
- **[Lead, after the design review]** Withdrawn: "a row's coins at hire are its own capital" (the opening sweep stays, since a company is funded only by it) and "unsold assets pass to the owning group" (it would turn the creditor's loss into the owner's gain; assets go to creditors, the owner gets only a surplus). Part E applies to trading-company members and carrier rows, not to direct hires, whose company already holds title and proceeds. Restart is funded by the owning group only; a row whose group is short is dormant. The design is being rewritten.
- **[User 12-23]** Kinds of company are told apart by two attributes: liability (unlimited or limited, recorded per member's stake) and the form of the stake (closed among members, or traded shares). General partnership: all unlimited, closed. Limited partnership: working partners unlimited, silent investors limited, closed. Limited liability company: all limited, closed. Joint-stock company: all limited, traded shares.
- **[User 12-23]** The trading companies and carriers of today are general partnerships. Coins a member puts in at formation are its stake; the company's profit is paid out by stake; the draw of member coins for the company's debts is unlimited liability and stays, booked. Only this kind is built in the merchant exits package; both attributes are stored so the other kinds need no save change. Later: joint-stock with the unified stock market, limited partnership with the manor and patronage design, kinds by era with the era research after M3.
- **[Finding]** At the world opening every merchant row gets its starting coins by class; companies are formed with 0 coins and funded only by each member moving its coins above working cash into the company (`seeding/opening.rs`, `fund_opening_roles`); no stake is recorded and nothing flows back to the row, which must buy cargo with its own coins. The same holds for companies formed at a quarter.
- **[User 12-23]** The surplus levy reaches a company member's own capital: the part of its own coins above the buffer, never the coins the company put in. V04 (employed rows are exempt) is amended; the rate stays for the balancing pass.
- **[Lead, after the second design review]** A member that takes no trip or request for a set number of weeks is marked for dismissal and leaves as a partner (it would otherwise draw its wage for ever). A call for the company's debts reaches a member's unshared profit; a partner that paid a call does not bear a larger part of a later loss; stock is counted at the lower of cost and market value when a partner leaves.
- **[Finding]** Merchant facility demand: the review of run 8 is PASS (Antigravity); the join waits for the full suite after the merge with the integration branch.

- **[Finding]** Merchant facility demand, full suite after the merge (run 9): 2043 run, 2042 passed, 1 failed: `stock_market::funds_sell_short_while_heated_and_cover_after`. Not from the merge; it fails since "pledged goods stay on sale". After 30 weeks the fund holds 24 coins and not 53, enough margin for one share only, and a sale of one share never succeeds because `take_for_security_above` (`bond_desk.rs`) rounds each town's part down, so the parts add up to less than one share price. **[Lead]** The test gets its own issued coins (a gate checks the mechanism, not an incidental number); the rounding is fixed as its own small change after the state bond build is joined, since that build rewrites the same file. That pledged goods on sale leave funds with fewer coins is a changed flow, noted for balancing.
- **[Finding]** Merchant facility demand is joined (12-23). Run 10: the short-selling test gets its own issued coins; full default suite 2043 run, 2043 passed. Open after the join: the rounding in `take_for_security_above`, after the state bond build.
- **[Finding]** A decision of 2026-12-06 (merchant algorithm plan, decision 3: travelling merchants and traders pay no wage levy, only the yearly income tax) was never built: `labor_market.rs` still takes the levy from merchants. Found while the merchant exits design was reworked; put to the user.
- **[User 12-23]** The wage levy on merchants stays. The decision of 2026-12-06 (merchants pay no wage levy, only the yearly income tax), which was never built, is amended by the later ones; whether the rate is too high is for the balancing pass. (In the run-7 measurement the levy was about 2% of the merchants' outflow.)
- **[Lead 12-23, state bond build]** The credibility figure fixed at the new year's turn applies from the next debt service (the second week of the year); in the turn of the fixing the service still uses last year's spread, because debt service runs first in the week. Two tests of package 4a now put the wallet short by more than the privy purse can grant, since the grant fills a smaller shortfall before the year-end snapshot (as approved).
- **[Finding, state bond build, sample world, seed 42, each nation with a bond]** At both year ends the privy purse is empty: the weekly grant to the wallet takes all of it (granted in year 1: 23,799 and 18,001; in year 2: 92,771 and 45,731).
- **[Lead 12-23, statistics build]** In the input matrix, goods from outside the scope get a row of their own (the import row), apart from the households' own output. The plan's bound for the mean of an alternating price was wrong (the mean settles at about 0.0185 with l = 0.948); the rule stands, the test's bound follows the arithmetic.
- **[User 12-23]** The merchant exits design is approved (`claude/merchant-exits-design`, third rework, `7e8a35f4`); the plan is being written (`claude/merchant-exits-plan`). Three reading reviews each found faults where the per-member figures interact; the gate was then changed to a model script (`2026-12-23-merchant-exits-model.py`: 18 worked examples, 27 properties over 6,000 random sequences, each rule removed in turn must fail a check), which found two more faults the reviews had missed. Run by the lead locally: all pass. Not covered by it: more than one currency, relocation, old saves, aggregate mode, the real order of weekly steps.
- **[Review]** State bonds C1b: build finished (13 tasks, package gate 967 passed by the builder's report). Final review by Antigravity: PASS WITH FIXES (`claude/state-bond-c1b`, `.superpowers/sdd/state-bond/final-review-1.md`). Must-fix: the pledge loses the remainder of a division when the wallet is short; `largest_face` overflows at `i64::MAX`; a save with negative interest loads. Should-fix: debt service ran after the player's commands in the week, so a loan or a new issue could come before service; the allotment could exceed a buyer's offer; a refund before the first bond lowered later pledges; three test gaps. **[Lead]** The rule "service first" wins over the plan's placement of the system in the week; the builder moves it before the commands, or makes the commands refuse what leaves this week's service uncovered. Fix order sent; join after the full suite.
- **[User 12-23]** Merchant exits, gap F15 of the plan: what a leaving partner owes beyond what it holds is the leaver's own debt to the company (collected like its other debts, bankruptcy after the limit, the unpaid rest then a loss of the partners who stay). A partner cannot shed a deficit by leaving. **[Lead]** on the plan's other gaps: no migration of old saves (no whole save loads after the joins; an older contracts section is refused); a company without members pays its debts weekly; a spin-off claim at the last partner's closure is paid from company coins after the ranked debts and the rest written off; the plan's readings F1, F2, F4, F8 confirmed. Step 0 of the plan found 14 places where the model script and the design text differ; the text is followed.
- **[Join]** State bonds C1b joined into `claude/plan4a-impl` (`b25438b5`). All eight findings of the final review fixed; package gate 989 passed; full default suite on the branch 2147 run, 2145 passed, 2 failed, both tests of the system order (repaired, or left out until the fixtures are recorded at M3: `quarterly_facility_sales_registered`). Behaviour to know for balancing: debt service runs before the player's commands; a bond bought by the player is first served in the next week; a refund before a nation's first bond no longer lowers later pledges; the desk's room ends at what buyers offer. Next: rounding of the desk's split (`claude/bond-desk-rounding`).
- **[User 12-23]** The merchant exits plan is approved (`claude/merchant-exits-plan`, 19 tasks; model script now 19 examples and 29 properties, run by the lead: all pass). Build starts after the statistics build joins.
- **[Review]** Statistics history and GDP: build finished (16 tasks). Final review by Antigravity: REVISE (`claude/stats-history-build`, `.superpowers/sdd/stats-history/final-review-1.md`). Must-fix: an index out of range when a listed facility is founded at a quarter end (a panic in normal play); save validators that let a damaged section load and panic later. Should-fix: reference prices taken from an incomplete year 2; negative velocity when a scope's nominal GDP is below 0; weekly rescans of bank tables; untested idle reasons and units. **[Lead]** all taken except: the web client is not touched before M3; state building and plot costs stay outside the construction line (the goods are their producers' output, land is no output); seller and demand records keep the region scope (section grows about 10 percent; looked at again at M3); velocity is not published for a scope with negative nominal GDP. Sizes: `stats.history` 73.6 MB to 80.9 MB at full scale, turn 0. Bond desk rounding (`claude/bond-desk-rounding`): largest remainder only for the towns' split of whole units; the subscription of bonds keeps rounding down, because the bond room of A3 needs parts that never fall as the amount grows. Share purchases by households, fund shorts and bank share issues now sell all that is offered and wanted.
### Bond desk rounding joined (12-23)

- Joined `claude/bond-desk-rounding` (95eeb2b1). A sale of whole units to the towns' households (`take_for_security_above`) is split by largest remainder (`coinage_split::split_by_remainder`): a one-share sale is no longer 0 where the towns together offer enough. Balancing-relevant: such sales now take the full amount offered and wanted, where before they could be a share or a few coins short.
- Lead's decision: the state bond subscription keeps rounding down. Largest remainder is not monotone, and the bond room (A3) searches on "no part falls as the amount grows" (a sale of 3,929 against a room of 3,932 passed the pledge by one coin in the first version).
- Review: Antigravity, PASS WITH FIXES (overflow of summed offers, nodes that share a town's account, unit price 0, a test that missed the remainder path); all fixed; second review PASS, notes only (not taken: clamp order under negative sentiment at sums near i64::MAX, a debug assertion for a payee no caller passes, a non-empty check in one test).
- Found on the way: a node that shares a town's account holds 0 coins and 0 offer in every run (104 weeks, two worlds); a save is not checked for it, the split now leaves such nodes out.
- Not run: the full default suite after this change (package gate 995 and 299 focused tests passed); it runs with the statistics join.
- Gemini CLI as a second reviewer failed (free tier of the API key; Google login for individuals closed). Reviews stay in Antigravity, split over its Gemini and Claude models (user 12-23).

### Plan 4c C2 built; reviews and decisions (12-23)

- C2 (emergency spending, debasement and reminting, C1's four low points) is built on `claude/plan4c-c2`; not joined yet. Reviews: Gemini through the user (REVISE, two must-fix: ledger fineness unchecked at load, overflow in the remint) and an independent Opus reviewer (PASS WITH FIXES). Fix order sent.
- User decision: a nation with room to borrow whose bonds find no buyer may debase ("악화 허용"). A year in which coins were asked of the desk and not raised for lack of buyers stands in for the debt-ratio condition of D1 and D1a; a nation behind on its debt is not covered.
- Lead's calls: the builder's Q1-Q4 stand as built (a held nation drops its bill; the offer is sized on the wallet's excess alone; the gain of a debased mint goes to the purse; the state's stock is offered before the crown's). With state bonds off, or with a pledge cap of 0, the emergency rule D1a gets the same stand-in as D1 (amendment A8: a small tax base reaches debasement sooner).
- Balancing list: metal is sold in an emergency although the crown purse holds coins (X3a as written); the first offer at the draw is sized before the year's mint steps the target; how often a nation debases unaided over 30 years is not measured.
- Review rule (user): Antigravity Gemini (Neon, Helium for small reviews; one shared quota), then a Claude model in Antigravity, then a Claude Code Opus reviewer; no metered API key. A reviewer can also be handed a brief on GitHub (`claude/review-briefs`). On 12-23 the Gemini quota was used up and the Claude model in Antigravity gave no output in read-only mode, so two reviews ran on the Claude Code reviewer.
- Statistics: the scratch comparison runs once before the join (user). Second review found a validator refusing a state the engine writes; every validator rule was then asked "can the engine break it?", six were dropped or widened. Third review running.

### Hex trails built; two road questions go to M3 (12-23)

- Hex trails are built on `claude/hex-trails-build` (28 trail pairs on free, 2175 on fullscale; mean ways out of a place 1.83 to 4.73 on fullscale); not joined. Review 1 by Gemini through the user: REVISE.
- User decision: two faults against the design's rule "a road is never made worse" are checked at M3 and designed anew, not patched now: (a) `share_capacity` divides a node's capacity over all ways out, so a road keeps about 40% of its weekly budget on fullscale; (b) a request by road is refused where the shortest way is now a trail out of the group's range (1649 of about 46500 node pairs at region range, the builder's reviewer's count). Until then the join carries both.
- Fixed now: terrain modifiers applied to a trail after its turn limit and charge floor; out-of-range terrain values; a memo for the merchant search (only if bit-equal); trip quote and travel command disagreeing on insurance; tile header checks.
- Seasons stage 1: the lead confirmed the spike's answers (K1-K13). Lead's calls: no change of use while a crop stands; the opening crop has a known cost of 0; food groups are split in whole units, not by permille. Balancing list: home produce covers the whole need in 20 villages of the free set; grain is grown for capacity against sales of about 45 a week (price 14 to 3 after harvest).
- All four cloud sessions stopped at about 09:50 UTC on the 5-hour usage limit and were resumed at 11:10 UTC.

### Seasons: the two three-year runs are approved; C2 fix round (12-23)

- User decision: the baseline re-measure and `three_years_of_seasons_hold_together` (156 turns, both data sets) run once each in the cloud when stage 1 is built, not at M3. Values are not tuned to pass; a failure is reported with its cause.
- C2 fix round is on `claude/plan4c-c2` (8cf0556): unsold bonds counted in `sell_for_state` (towns' weekly sale included), `COIN_LIMIT` 2^50 on a continent's supply, `economy.credibility` version 3. Lead's call: in an emergency the unsold-bonds rule needs no deep deficit (one deficit year, metal under the bill, figure above 0). Balancing list: one week of unsold town bonds marks the whole year.

### Statistics history and GDP joined (12-23)

- Joined as fe77cc7a (branch `claude/stats-history-build` d47b1d3d). Three reviews (Antigravity twice, an Opus reviewer once), each with fixes. Closing checks: package tests 495 passed; scratch comparison to week 53 matches on both runs against a base recorded from the integration branch; full default suite 2343 passed, 1 failed, 113 skipped.
- The one failure is not from this package: `bank_system ... foreign_foreclosure_requires_funded_exchange_for_each_sale` (venture funding 3 against 2) fails since the bond desk rounding join (5d17ab3), which had run its package filter only. Sent to that package's builder: say whether the rounding or the scene is wrong, repair that side. Lesson: a join runs the full default suite, also for a small package.
- Found by review 3, not changed here: the share desk can consolidate a company to 0 shares (holders who all hold fewer than the ratio); the statistics treat it as a new listing. Whether the desk may do that is open for the stock market package.
- New config limits: `labor.base_/min_/max_employment_permille` and `labor.response_permille` within 0 to 1000, min not above max.
- Balancing list: a facility whose capacity rounds to 0 reads 1000 permille utilisation. Docs owed: spec corrections C1 to C18.
- Next on this base: merchant exits (build), then C3.

### 2026-12-23: C2 joined; reviews by Gemini through pull requests

- **Joined:** Plan 4c C2 (emergency spending, debasement, reminting) at `332af1c7` from `claude/plan4c-c2` 83435ae1. Three reviews (Gemini, Opus subagent, Gemini), last verdict PASS. Full default suite on the merged tree: 2418 of 2419 passed; the one failure was a test scene of the package (owner tag 7 is now the crown purse), repaired and run alone. Also joined earlier and not yet logged: the foreclosure test scene fix `c6842c43`.
- **User decision:** a nation with room to borrow whose bonds find no buyer may debase. Built as `Credibility::unsold_bonds`, the largest lack of one state bond sale in the year (lead's call on the form: a maximum, not a sum, so two sales of one week cannot count the same room twice).
- **Lead's calls:** in an emergency the unsold-bonds rule needs no deep deficit; a save with a negative national wallet is refused on load (no step of the engine writes one); at the coin ceiling a remint row that does not fit is skipped whole.
- **Review rule (user):** Antigravity's weekly quota is used up. Gemini reviews a pull request automatically when it is opened, pushed to or reopened, and posts the report as a comment (PASS or BLOCKED). The lead opens a review-only draft pull request with the whole brief in its body, watches it for the comment, and closes it after. Builders keep no pull request open during a build.
- **For balancing at M3:** how often one bad week of bond sales sets the unsold figure for a year; fewer bond issuers with trails in the first year (three seeds, cause not looked for); vehicle and paving factors in the config have no bounds.
- **Hex trails:** third review PASS; the two road faults (capacity shared over more ways out, requests refused by an out-of-range trail) are redesigned by the user at M3.

### 2026-12-24: closed facilities, seasons shortage to balancing, review pull request bodies

- **User decision (closed facilities, 12-23):** the unsold goods of a closed facility pass to its owner, and so does its cash. DEC-120 (cash paid out to households) is amended. Found by the full suite on hex trails: `close_facility` left goods on the market in the closed facility's name. Goods change built at `1ea872c9` on `claude/hex-trails-build`; review (Gemini, pull request 41) BLOCKED with six findings (flights that land after the closing, negative cash and bills owed to the facility, other owners' lots in its warehouse, storage debts, zero-unit lots, weak tests); fixes in work, not joined.
- **Lead's calls (closing):** a closing waits while anything is still tied to the facility's row (an open flight, a bill, another owner's lot); negative cash goes to the same owner or the closing waits.
- **Taken back:** pricing the trade forecast by the direct route (hex trails closing) changed behaviour; review BLOCKED (pull request 39); restored to the 394b4bba state with a note for M3.
- **User decision (seasons, 12-24):** the food shortage of the three-year runs is a balancing task for M3 and does not block the package. Measured once, before the review fixes: staple markets sold out for more than 8 weeks, baseline against seasons: free data 8 and 9, fullscale 1,311 and 1,330; no coin, stock or crop fault in 156 turns. The same 150 flour markets are sold out in both runs. One new case (free data, flour, market 12, 30 weeks), cause not traced.
- **The aim for that balancing (user):** seasons exist to make a price difference over time between supply and demand. Makers turn the plenty into preserved food when supply is high; warehouses stock it so that spoilage stays small.
- **Seasons reviews:** review 1 BLOCKED (7 findings, fixed in `aa25e45a`; a farm with a standing crop really changes owner by purchase and by auction); review 2 (pull request 42) BLOCKED with one must-fix (luxury demand between fresh and preserved food falls to one side before prices and shelves are read) and three small ones; fixes ordered.
- **Review rule (user, 12-23):** the reviewer reads only the diff and the body reliably, so the body of a review pull request quotes the code outside the diff that the change depends on, with path and line numbers, and a summary of a known red CI. First used on pull request 42: every finding came with lines and inputs, none as a guess.
- **For balancing at M3 (added):** facilities that never close; the one-year wait of `can_close`; an owner on another continent; licence by direct route against price by shortest path; wall time of the fullscale three-year run (58.6 min with seasons, 69.8 min without, near the 3,600 s limit of the long profile).
- **Not done:** all three cloud builds (seasons, hex trails, merchant exits) stopped on the usage limit on 12-23 about 15:00 UTC and were restarted on 12-24.

## 5. Open
- Timing of the silver unit move (M3 proposed).
- Noble loans and character rules (manor and patronage design).
- Consignment or credit for a merchant group without coins: after run 7.
- At M3: benches, 10- and 30-year runs, fixtures re-recorded, the `log2` switch, the balancing pass.
