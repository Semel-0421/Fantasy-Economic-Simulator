# Design: transfer journal, national statistics office and group disclosures (2026-12-08)

Korean: `2026-12-08-statistics-office-design.ko.md`.

**Decisions:** DEC-142 (statistics office), DEC-143 item 4 (statistics scopes), and the user's 2026-12-08 additions (group disclosures, player-only accounting fraud).

This is project 1 of 3. The user agreed the order:
1. this spec
2. the wholesaler replaces the float (DEC-143 items 1 and 3)
3. intermediaries: make-or-buy, trading companies, carriers, guild split (DEC-141, DEC-143 item 2)

## 1. Intent

The user wants money movement to be intuitive and observable.

The probe analysis (`.superpowers/sdd/2026-12-06-merchant-algorithm/`) needed a hand-built 8-sector flow tracer, and it still found pieces with no counterparty:
- the float
- `AssetMarkets.idle`, which is not money

The game needs three things:
- **A single source of truth for every movement of money**, with a payer and a payee. Project 2 will then only change payees, not hunt for call sites.
- **A national statistics office.** It publishes macroeconomic tables to the player, modelled on the user's workbooks (`경제주체별_현금흐름표_오늘설정.xlsx`, `업종원장_부가가치_IO_오늘설정.xlsx`; see memory `economy-stats-standard`).
- **Published financial statements of every interest group.** Players can read individual company data.
  - Players may falsify the statements of their own groups.
  - NPC groups never do.

## 2. Goals, non-goals, anti-goals

**Goals**
- Every change of a money balance goes through one function that records it. Balances moved outside it are a test failure.
- With fraud off and before the investor switch (section 7), results are bit-identical: golden hashes unchanged.
- The statistics office publishes yearly and quarterly tables from year 1. Scopes are world (including the rest of the world), continent, nation and region.
- Each group publishes a yearly and quarterly balance sheet, income statement and cash flow statement.
- Investors and lenders judge groups by published statements (section 7).
- The player can falsify their own groups' statements by the six methods of section 8, with build-up, detection and penalties.

**Non-goals**
- No change to who pays whom. That is project 2.
- No new actors. That is project 3.
- No detailed statistics from the office: no per-good or per-facility tables (user, 2026-12-08). Individual detail comes only from groups' own disclosures.
- No NPC fraud algorithm.

**Anti-goals** (failure even if it works)
- Lumping or sampling to save time. Every node and agent is still computed in full (memory `turn-budget-web`). The one-second budget is abolished, so recording is not limited for turn time.
- A journal that can disagree with balances.
- Double books. Fraud lives only in the published layer, as valuation and classification choices. The journal is never falsified.

## 3. Approaches considered

- **A. One transfer function plus a journal.** Chosen by the user.
  - Every money move calls `transfer(payer, payee, amount, kind)`.
  - Recording cannot be skipped.
  - Project 2 becomes a change of payees.
- **B. Record calls beside the existing mutations.** Smaller, but moves and records can drift apart, and project 2 would redo it as A.
- **C. Infer flows from balance snapshots.** No counterparties, so it fails "observe every movement". Rejected.

## 4. Transfer journal

**Accounts (holders of money).** An `Account` enum names every holder of money today:
- households of a node
- a merchant agent
- a facility
- a group (company, guild, state or private enterprise)
- a noble house
- the state treasury and reserve of a nation
- a town
- the float of a node (until project 2)
- a bank: reserve and international reserve
- a venture
- the player
- **rest of world**: a statistics-only sector for cross-continent flows, in the sense of its continent

Each account maps to an SNA sector:
- S.11 non-financial corporations
- S.12 financial corporations
- S.13 government
- S.14 households
- S.15 non-profits: guilds as associations (builder's call whether insurance moves them to S.12)
- S.2 rest of world

It also maps to a node, which gives region, nation and continent.

**Transfer kinds.** Every transfer kind maps to one line of the user's workbooks:
- purchase of goods
- wages
- rent
- taxes
- subsidies
- interest
- dividends
- share issue
- bond issue and redemption
- loans and repayment
- deposits
- insurance premiums and claims
- fees
- seizure
- transfers
- seeding

The builder fixes the full list from the call-site survey. The survey found about 30 files that touch the float alone, among them:
- `production/mod.rs`, `production/job.rs`
- `credit_system.rs`, `bond_desk.rs`
- `trader_loans.rs`, `bank_seizure.rs`
- `contract_system.rs`
- `merchants/*`
- `defense.rs`, `subsidies.rs`
- `labor_market.rs`, `seeding.rs`
- `commands/trade.rs`

**Rules**
- `transfer` moves the money and appends a record in the same call. Money fields become private to the module, or are reached only through it. The builder picks the mechanism.
- Partial payments, such as "pay up to what the float has", return the amount actually moved, and only that amount is recorded.
- Money creation and destruction get explicit kinds: coin minting, seeding, write-offs. The sum of all balances then changes only through them.
- Goods movements are recorded too, with quantity and value at the market price, wherever goods change owner: sale, input delivery, consignment later. This feeds output, intermediate consumption and value added (the IO workbook).

**Storage.** The raw journal lives only within the current quarter. At quarter end it is folded into aggregates:
- by scope (each region, nation, continent, world)
- by sector pair and kind
- per group, for disclosures

The raw records are then dropped. Saves hold only the aggregates:
- the last 4 quarters
- the yearly history

The builder picks the retention length, with at least 10 years of yearly history. This is a new save version.

**Check (test).** For every sector and every turn, in a full run:

opening balance + recorded inflows − recorded outflows = closing balance, exactly.

Today's probe sector list (`flow.rs`, NS=8) is the starting reference. `AssetMarkets.idle` is not an account.

## 5. National statistics office (DEC-142)

**What it publishes.** Macroeconomic tables only, by scope:
- GDP by production (value added by industry group) and by expenditure
- sector cash flow statements and sector financial accounts (6 SNA sectors plus rest of world), with a zero-residual SFC matrix
- money supply and velocity
- prices: a price index from market prices
- employment and wages
- external balance (rest-of-world sector)
- government balance

The table layout follows the user's two workbooks. The builder maps each workbook line to journal kinds and lists any line with no source.

**Cadence.** Quarterly and yearly, from year 1. Quarter 1 is published at the end of the first quarter.

**Who can see it**
- The player can see the tables of a scope whenever they are in contact with a node of village size or larger inside it.
- Contact means the player's party, or a facility the player owns, is at that node.
- The world scope is visible from any such node.

**UI.** A statistics window: pick scope, then period, then table. Turn-loading animation (merchants moving) covers computation. The UI layout is not in this spec. It follows `Docs/GDD/08_Windows_Direction.md`.

## 6. Group disclosures

**Who publishes.** Every interest group: company, guild, state enterprise, private enterprise, and in later projects the wholesaler, trading company and carrier.

**What.** A balance sheet, income statement and cash flow statement, built from the journal aggregates per group plus valuations (inventory, receivables, ventures). The layout matches `가상재무제표_연간_오늘설정.xlsx`.

**Cadence.** Quarterly and yearly, from year 1.

**Who can see it.** The player sees a group's statements when in contact with a node of village size or larger where the group has a facility, branch or seat. The player always sees their own groups.

**Honesty.** NPC statements are always the true figures: the honest valuation of the journal.

## 7. Investors read published statements (user choice "a")

- Every decision that judges a group's finances reads that group's latest published statement, not live balances:
  - households buying shares
  - bond buyers in `bond_desk.rs`
  - bank lending and seizure checks
  - `list_shares` and `raise` pricing
- The builder lists every such reader.
- One read path (`published(group)`) serves all of them, so fraud plugs in without touching readers.
- This changes golden hashes once, because figures are quarterly instead of live. Re-record the fixtures in a commit of its own. Report the economic difference against the probe baseline (seed set as in the 2026-12-08 A/B).

## 8. Player accounting fraud

**Who.** Only groups the player owns. NPC behaviour is unchanged.

**Legal setting.** Double books are illegal and impossible: one journal, always true. Fraud is a misleading valuation or classification in the published layer.

**Methods.** Only those that exist in today's game (checked in code on 2026-12-08):

| Method | What exists today | Distortion |
|---|---|---|
| Overstated input stock | `input_store.rs` | stale or unusable inputs kept at cost |
| Bad bills shown as good | `credit.rs`, `merchants/job_bids.rs` | receivables overstated |
| Early contract revenue | `contracts.rs`, `contract_system.rs` | revenue recognised before payment |
| Financing shown as operating cash | `credit_system.rs`, `bond_desk.rs` | cash flow statement reclassified |
| Understated insurance reserve | guild insurance (`groups.rs`, `merchants/job_trip.rs`) | liabilities understated |
| Failed ventures at cost | `ventures.rs` | assets overstated |

Not possible yet:
- off-balance debt: no group owns a group
- capitalised costs: no depreciation or fixed-asset accounts
- finished-goods stock: goods go straight to market
- related-party trades: no shared ownership

The last two may arrive with projects 2 and 3.

**Command.** Before each disclosure the player sets, per method, an amount, within a cap derived from the true figure (builder's call).

**Build-up.** Each distortion carries to the next statement as a hidden gap between published and true equity. Hidden losses never vanish.

**Detection**
- certain on bankruptcy or seizure
- a yearly audit chance that rises with the gap
- a chance from the mismatch between the group's published figures and the office's macro figures for its region

**Penalties.** On detection the true figures are republished, and the group suffers:
- a fine paid to the state
- a share price crash
- a worse credit and bond rate for some years
- loss of guild membership

The builder proposes rates as config keys.

**Reversible.** A config key turns fraud off. With it off, published equals true, and results are identical to honest disclosure.

## 9. Constraints

- Rust engine, `engine/fes-sim`. Config keys in `fes-data/src/config/*.rs`. Adding fields means re-recording fixtures.
- Golden hashes:
  - unchanged by section 4, and by sections 5 and 6, which only read
  - changed once by section 7
  - section 8 off by default
- Merchant Burst-like jobs: verify against the managed path before recording hashes (memory `burst-stale-job`).
- Refactoring limits enforced by tests (memory `refactoring-standards`).
- Another agent edits `ledger.rs`, `market.rs` and `flow.rs` in the probe. Coordinate commits by path.

## 10. Order of work (proposal for the plan)

1. `Account`, `transfer` and the journal, moving call sites over in groups; hashes unchanged after each group
2. the balance identity test
3. quarterly aggregation and saves
4. office tables
5. group disclosures
6. investor switch (hash change)
7. fraud (off by default)
8. UI windows

## 11. Left to the builder

- the full transfer-kind list
- the encapsulation mechanism
- retention length
- the guild sector code
- fraud caps and penalty rates (as config keys)
- the audit probability shape
- the workbook-line mapping, with gaps listed

## 12. Appendix: projects 2 and 3

Carried from `Docs/GDD/reviews/ECONOMIC_ACTORS_2026-12-08.md` section 6, which they need:
- wholesaler fee and storage rates
- wholesaler owner
- stabilising stock
- bills secured on consigned stock
- the new payee of every float path
- make-or-buy cost basis and review cadence
- trading company and carrier scope
- guild split

## 13. Settled after the builder check (planner's calls unless marked)

1. **Group balance sheet.**
   - Assets:
     - cash
     - input stock at cost (`input_store.rs`)
     - receivables (bills, contracts due) at face, less those already defaulted
     - venture stakes at last market price
     - facilities at their build cost (no depreciation until a later project)
   - Liabilities: bonds, loans, insurance claims due.
   - Equity = assets − liabilities.
   - Seeded money is recorded with a `Seeding` kind from a `Genesis` account and enters equity as opening capital.
2. **Only groups publish.** Households, merchants, nobles, towns, banks and the state are judged on live balances, as today. At turn 0 each group publishes an opening statement, so readers never lack one.
3. **Determinism.**
   - Where `transfer` runs inside parallel or job code, records go to per-worker buffers merged in a fixed order (by account index, then sequence).
   - The journal and its aggregates do not enter the golden hash. Balances do, as today.
4. **Rest of world is a tag, not an account.** Within a continent's scope, flows to or from another continent are shown as the rest-of-world sector. At world scope they cancel. The balance identity is checked per real account.
5. **Region of a group's figures.** Facility-level lines go to the facility's node. Group-level lines (bonds, dividends, head-office cash) go to the group's seat node.
6. **Calendar.** Use the engine clock (`is_quarter_end`, `is_new_year`). It is global, so quarters align across nations. Build on the existing quarterly `FinanceState` records in `finance_system.rs` rather than adding a parallel cycle.
7. **Saves (user, 2026-12-08).** No compatibility with old saves. Break the save format with no migration.
8. **Investor-switch outcome.** A bad economic result from the quarterly lag is reported, not a blocker. Any tuning goes to a separate task. This is the planner's recommended default; the user has not chosen it.
9. **Golden hashes (user, 2026-12-08).** Not verified for now. Explicit payers and payees will change results anyway. This replaces the hash-unchanged goals in sections 2, 7, 8 and 9: fixtures are re-recorded as needed, and the balance identity test is the gate.

## 14. Final review additions (user, 2026-12-08)

Real-economy research for this review:
- [IMF QNA manual](https://www.imf.org/external/pubs/ft/qna/pdf/2017/chapterv2.pdf)
- [UK statutory audit history](https://assets.publishing.service.gov.uk/media/5329db4140f0b60a76000016/development_of_the_statutory_financial_audit.pdf)
- fraud red-flag guides
- [Tadelis and Williamson TCE](https://escholarship.org/content/qt3gs768k8/qt3gs768k8.pdf)

These items replace the matching text of sections 6 to 8.

1. **Who must disclose.** Only groups with shares or bonds outstanding publish statements. This follows history: compulsory audit arrived in 1844, became voluntary in 1856, and was compulsory again in 1900. Other groups publish nothing.
   - The player always sees the true figures of their own groups.
   - Investors judge only these disclosing groups, which matches section 7.
2. **Publication lag.** Office tables and statements appear `statistics.publish_lag_weeks` after the period ends (default 2). The journal is exact, so there are no revisions.
3. **Depreciation.** Published statements depreciate facilities straight-line over `statistics.facility_life_years` (default 20). The journal is untouched.
4. **Ratio red flags.** Each disclosing group's statement carries three flags:
   - receivables growing faster than revenue
   - falling input-stock turnover
   - a quarter-end revenue spike

   NPC investors add a risk premium per raised flag (config key). The player sees the same flags.
5. **No direct fraud penalties.** Section 8's fine, forced share crash, credit penalty and loss of guild membership are removed.
   - Detection keeps its three paths.
   - On detection, the true figures are republished and the press reports it (item 6).
   - The market reacts by itself (user choice "a").
6. **Newspapers.**
   - **Calendar.** Monthly, with quarters split 4-4-5 weeks so that months align with quarters. The engine has weeks only: 52 a year, 13 a quarter.
   - **Three papers per continent:**
     - **Public gazette.** Accurate and late. It reports published office tables, disclosures, confirmed fraud detections and big state decisions.
     - **Two tabloids** with opposite economic leanings:
       - optimistic: plays up good news and plays down bad news
       - pessimistic: the reverse

       They report earlier and from signals: ratio red flags, rumours of fraud (chance rising with a group's hidden gap), big contracts and bankruptcies. Some items are wrong (`news.tabloid_error_permille`).
   - **Readers.** NPC households and investors read all three papers. Gazette items count fully. Tabloid items count with weight `news.tabloid_weight_permille`, which is small by default (user: weak effect at first).
   - **The player** chooses which papers to read.
   - **Visibility.** The same rule as office tables: contact with a node of village size or larger on that continent.
   - Articles are generated from engine events only, never from hidden state, except the fraud-rumour roll. All rolls use the simulation RNG, so results stay deterministic.
7. **Statistical discrepancy.** Real accounts carry one. Ours is zero by construction. This is an intended game convenience.
8. **For project 3.** The make-or-buy rule should weigh asset specificity (hold-up risk), not only cost. Transaction cost economics finds specificity, not cost parity, drives integration.
