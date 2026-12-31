> **Built right before the balance patch stage, and not before (lead 12-30, the user was told; approved with the design 2026-12-30).** Until then this is a document only.

# Companies founded by NPCs: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Roles, reviews and gates: `AGENTS.md`, `Docs/superpowers/agent-rules.md`.

**Goal:** merchants, noble houses and families found companies that own workshops, alone, together, by guild or by shares; such a company answers for its own debts, pays its owners, and can close or go bankrupt.

**Architecture:** a founded company is an ordinary `KIND_COMPANY` row with one entry in a new book. The book holds its kind, state and members. One pass at the end of the week judges every company in the book; a stopped one changes its row kind, which most passes ask for already. A check under the `testing` feature reads the week's journal and stops the run when a bankrupt company pays what it may not. Founding is a new part of the yearly investment. Coins move only by `transfer`.

**Tech stack:** Rust, `engine/` (fes-data for keys, fes-sim for rules). No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-30-npc-company-founding-design.md` (approved 2026-12-30). Rule names such as NC2 are its names. The spec holds the rule; this plan holds files, names, values left open there, and tests. Read both.

Korean copy: `2026-12-30-npc-company-founding.ko.md`.

## Global constraints

- The global constraints of `Docs/superpowers/plans/2026-12-27-participant-dispositions.md` ("the dispositions plan") hold here too: names looked up before the first task, placeholders in both `config.csv`, reactions read only stored figures, fixed point and ordered maps, no coin made or lost, no style for rows of the player, limits of `engine/clippy.toml`, a failing test first, short tests, one commit a task, one pull request a package.
- Written against commit `c5679352`. Line numbers are of that commit. Paths without another root are under `engine/fes-sim/src/`; `tests/` is `engine/fes-sim/tests/`; `fes-data/` is `engine/fes-data/`.
- "In the book" means the group has an entry in `Companies`. A company without an entry works as today in every rule below.
- Every pass over companies goes by ascending group id, over members in the order of the book, over facilities and bond rows by ascending row. Nothing here runs in a parallel job, so the number of workers cannot matter. Where a parallel job must know a state, the state is read before the fork.
- `agents.company_members` and `agents.company_shares` have version 1 and keep it until their package is joined. A save from before a section does not load.
- Every test file is a module of one binary: add `mod <name>;` to `tests/main.rs`. Tests plant a small world with `tests/common/companies.rs` (CF2). They compare coins and states with each other or with numbers they planted, never with a recorded figure of the economy. No long run, no bench.

**Gates** as in the dispositions plan. A task's own run is `cargo nextest run -p fes-sim --all-features <name>` from `engine/`, with the name of its test file. Tests that state an old rule are changed in the task that changes the rule, and named in its report. **A package goes to review when** its own test files, the neighbour files named in its tasks, `tests/coin_conservation.rs`, `tests/save_continuation.rs` and `tests/serde_roundtrip.rs` are green, with formatting and Clippy clean.

## Packages

| Package | Tasks | Spec | Needs |
|---|---|---|---|
| A Book, state, weekly pass, freeze | CF1-CF6 | NC1-NC3, NC12, NC15, NC17-NC19, NC30-NC32 | dispositions, guild, splendour and building race plans joined |
| B Money | CF7-CF11 | NC4 (step 2), NC9, NC10, NC24, NC25 | A |
| C Ends | CF12-CF16 | NC11, NC13, NC14, NC26 | B |
| D Founding | CF17-CF20 | NC3-NC8, NC16, NC20, NC27 | C |
| E Guild | CF21, CF22 | NC28, NC29 | D joined |
| F Shares | CF23-CF27 | NC21, NC22 | D joined; not E |

A to D are four pull requests on one branch and are joined to the main line together: before D nobody founds, and before C a stopped company would never end. E and F each follow on their own.

## New files and shared state

| File | Holds |
|---|---|
| `fes-data/src/config/company.rs` | `CompanyRules`, the keys of section 12 |
| `agents/companies.rs` | the questions other passes ask, the reserve, the step that stops a company, events |
| `agents/companies/book.rs` | `Companies`, section `agents.company_members` |
| `agents/companies/week.rs` | the weekly pass (NC31) |
| `agents/companies/freeze.rs` | the check of NC32, `testing` feature only |
| `agents/companies/money.rs` | payout, what an owner does with it, tax debt, rescue |
| `agents/companies/ends.rs` | sale, payment, closing, limit |
| `agents/companies/estates.rs` | a bankrupt merchant's stake |
| `agents/companies/founding.rs` | candidates, table of kinds, carrying out |
| `agents/companies/shares.rs` | `CompanyShareTable`, section `agents.company_shares` (F) |
| `agents/investment/companies.rs` | turns and searches inside `Investor`, which is private to `investment.rs` |
| `views/companies.rs` | the view of NC17 |
| `testing/companies.rs`, `tests/common/companies.rs` | crate-private functions for tests; the planted company |
| `tests/company_{book,passes,freeze,week,view,money,tax,rescue,bankruptcy,limit,closing,estates,founding,kinds,world,guilds,shares,share_founding}.rs` | tests |

| Struct | Column | Index | Task |
|---|---|---|---|
| `Companies` | `entries: BTreeMap<i32, Company>` | group | CF2 |
| `Company` | `kind: CompanyKind`, `form: StakeForm`, `state: CompanyState`, `since: i32`, `behind: bool`, `shares: i64` (0 but for a joint-stock company), `members: Vec<Member>` | - | CF2 |
| `Member` | `holder: Account`, `stake: i64`, `base: i64`, `liability: Liability`, `estate_since: i32` | joining order | CF2 |
| `GroupTable` | `kind` may be 12, `KIND_STOPPED_COMPANY` | group | CF3 |
| `DismissalCause` | one more value, last: `CompanyStopped` | - | CF5 |
| `CompanyShareTable` | `company`, `holder`, `count`, `since` | row | CF23 |

## Decided in this plan

The spec left these to the builder, or they came up while reading the code. Where two ways were open, the smaller one is taken.

| # | Point | Decision |
|---|---|---|
| C-a | How other passes ask | two functions. `company_is_open(world, group)` reads the kind of the row only. `keeps_out(world, group)` is true for a stopped company and for one that is behind; it reads the book. A pass gets the narrower one that its rule needs (table in CF3) |
| C-b | Kind for life | `CompanyKind` is saved beside `StakeForm` and the liabilities. Worked out from liabilities alone, a general partnership would turn into a limited one when a family inherits a limited stake (NC14), against "the kind stays for life" (NC20) |
| C-c | `service_bonds` never ends | the second scan (`agents/credit_system.rs:508`) starts again after each default and ends because the bonds are gone. It passes over every issuer in the book; the first loop (493) passes over bankrupt ones |
| C-d | Where NC31 runs | its own call in `pipeline.rs` after line 347, outside the block that needs contracts and after `tax?`. Its events are sent the same turn (`finish:dispatch`, 358) |
| C-e | `finish:bond_evidence` | moves from line 310 to right after NC31. `stats/bond_evidence.rs:311` compares closing balances with the changes recorded in the quarter, so custody taken out and bonds paid at a closing must come before it. Nothing between the two places writes bonds or custody except NC31 |
| C-f | What counts as behind | a bond with `behind_weeks > 0`; else a debt whose debtor is the row itself (`Account::Group`): `Debt`, linked toll, custody claim, capital debt, that a collection has asked for (`accrual_turn < week`, tolls also of the same week, as `intermediation/arrears.rs:74`). A toll that a facility owes in its own name is not counted: no pass lets the company pay it, so counting would bankrupt a rich company. It passes to the company at the seizure (NC11, step 3) |
| C-g | Payments after `finish:stats` | none found: `economy/fiscal_year.rs` has no transfer; the only one in `economy/mining_rights.rs` (655) is not reached from `close_year`. Two calls of the check are enough |
| C-h | Tax on a sale and tax on profit share `TransferKind::Tax` | the withheld part has its own mark: `journal.withheld_tax(index)` (`stats/journal.rs:369`), with the seller as payer. The check allows `Tax` up to the sum withheld from that payer's sales of the week, and nothing above it |
| C-i | Luxury tax (NC24) | checked against guild package E. A shop: withheld at the sale. An order: paid out of the escrow of the order (`agents/requests/settle.rs:52-65`). In both the seller gets only the rest, so `facility_profit` is already net. No rule is needed; CF9 has the test |
| C-j | Coins in the vault (NC5, open point 12 b) | the rule stays. Merchants do leave coins there: `ready_coins` (`agents/merchants/coins_at_bank.rs:129`) counts cash and free claims, `draw` (145) fetches them |
| C-k | Facility "with open contracts" | `has_open_commitments` (`agents/production/bankruptcy.rs:303`) sees bills owed and requests, not contracts. The wait of NC11 and NC26 asks also `has_open_contract` (`agents/facilities/closing.rs:62`, made `pub(crate)`) |
| C-l | Other ways to lose a facility while bankrupt | permanent closing (`can_close`, `agents/facilities/closing.rs:41`, used by `close_after_losses` and `close_harvested`) is refused for a facility of a bankrupt company: it must go through the auction |
| C-m | Guild dues | `collect_dues` (`agents/regional_guilds/books.rs:222`) passes over facilities of a bankrupt company, without a debt: dues are no kind that NC32 allows. `heir_of` (`agents/facilities/closing.rs:28`) sends a refund for a closed company to the households of the facility's place, so no closed row gets coins |
| C-n | Cost of a consolidation | `Consolidation` stays private; `agents/share_capital/companies.rs` gets one reader, `consolidation_cost(world, f) -> i64`, 0 when none is due |
| C-o | Repayment outside the bank's work | `take_over` runs in production. What a rescue there repays is posted by `NpcRepaid::post`, else the statistics miss it |
| C-p | Yearly tax debt and the ledger of arrears | accepted without an entry: `SettlementKey::from_debt` (`agents/intermediation/tax/allotment.rs:243`) is `None` for a house; for the treasury `grow_arrear` (148) does nothing and `record_company_tax_payment` returns early (474). A company in its first quarter of the quarterly tax can hold both sorts under one key; there the ledger takes at most its own open sum, and the assertion (495) is made on that sum |
| C-q | Rank 1 | `settle_memberless_estate` (`agents/intermediation/custody/close.rs:101`) pays wages, clients, taxes, operating debts and tolls of a group from its own coins in the order of `rank_of`. It is used as it is. A capital debt of the row (`PayRank::Capital`) comes after the bonds, as there |
| C-r | Open quarter at the end | `assess_closing_company_tax` (`agents/intermediation/tax/weekly.rs:486`) with final inventory and `rank_tax = true`, before what is owed is added up |
| C-s | Bond rows of households | the row gets the node id as holder and stays one row. `pay_bond_holder` (429) pays it. Readers of holder ids were looked at; `holder_nation` must know the node's nation, tested in CF14 |
| C-t | Bonds paid early | `pay_bond_holder` lowers `saved_year` by the principal as for an instalment. No statistic read expects equal instalments; the evidence takes the difference of the balances (C-e) |
| C-u | Works of the houses first | `local_rule::year_of_works(ctx)` runs at the top of `InvestmentSystem::execute`, before the early return for `payback_years` 0 (`agents/investment.rs:164`), in the New Year week after turn 0. `LocalRuleSystem` then does only the reviews of toll and relief in that week, and `open_built` in all others |
| C-v | What else a company can hold at its end (open point 11) | table in CF14. Rights that turn into coins by themselves are waited for; what is left at the limit goes to the households of the place, facility and venture shares to those of the nation, because their holder ids know no smaller unit |
| C-w | Coins paid straight into an estate's row | shared out by the next `pay_estates` (`agents/merchants/exits/estate.rs:741`), which reads the row's coins each time. No rule needed |
| C-x | "Owes nothing overdue" (NC5) | no loan with `overdue_weeks > 0`, no recourse bill past `due`, `debt_ages` 0 (`agents/merchants/exits/own_debts.rs:26`). Stricter than `Refusals`, which waits for the limits |
| C-y | Search for guild members | `weigh_new_facilities` gets an optional trade. It is called once per craft guild of the region with that guild's sum; the `best` it already carries compares them. No budget per type is needed |
| C-z | First quarter after the stop | the release mark works at the next quarter opening after the week it was set. When the group that takes a merchant back does not pay, `release_row` books severance as a debt of the company, which is rank 1 |
| C-aa | Research and rights (era package D, joined 12-30) | the plan was written before that join. The design does not name them, so its rule "proceeds and assets go to the creditors" decides: the research houses of a stopped company close at the stop, because they pay wages every week; its rights to a technology stay on the row until the end and their fee goes on coming in; at the end `research::group_ended` gives them to the state, as for every closed group. They are not sold first: a later rule, if wanted |
| C-ab | Tax and payout on rights | `Taxer::collect_on_rights` taxes the row, not a facility. What the row cannot pay is a tax debt like any other (CF9); what is left goes to the owners, not to the households (CF8) |
| C-ac | Show of the owners (splendour package B) | a founded company counts as every private firm there. While it is stopped or behind its owners show nothing |
| C-ad | Postage and collection fee **[Decision 12-30, user]** | what a bankrupt company or its workshop cannot be charged falls on the members with unlimited liability, by the shares and the order of NC11, step 6; where nobody has unlimited liability it is waived. Charged in the week it arises, from the members to the post as `TransferKind::Fee`: by `base`, each up to `answers_with`, the missing part from those with coins left in the order of the book; what they cannot pay is not owed, so nothing new is saved. Built with CF13 (`collect_postage` and `charge_collection` call the same division); until then nobody pays it |

## Review focus

Inputs the spec implies and that would hurt most. Each has its test in the task named.

1. A bankrupt company with bonds: the week must end (C-c), and no pass, also none that nobody listed, takes its coins (CF3, CF4).
2. A company gets the coins for its oldest debt in the very week it would go bankrupt: it pays and lives (CF5).
3. A rescue with one coin too few: nothing at all moves, no share is consolidated (CF11).
4. A merchant and its own family are both members and the merchant goes bankrupt: one member remains and the save loads (CF16).
5. A founding whose cost changed between search and payment, or whose last share finds no buyer: no coin moves, no row is made (CF18, CF25).

---

## A. Book, state, weekly pass, freeze

### Task CF1: Keys (section 12)

**Files:** create `fes-data/src/config/company.rs`; modify `fes-data/src/config/{mod,fields,defaults,parity,credit}.rs`, both `config.csv`; the config test of `engine/fes-data/tests` that lists the keys.

**Interfaces, produced:**

```rust
pub struct CompanyRules { pub members_max: i64, pub least_stake: i64, pub merchant_keep_permille: i64, pub estate_years: i64,
    pub founders_part_permille: i64, pub shares: i64, pub sale_years: i64, pub unlimited_part_permille: i64 }   // config.company
pub limited_debt_share: Fx                                                                    // config, credit.limited_debt_permille
```

Values as in section 12 of the spec. Refused: `members_max` under 2, `least_stake` under 1, `estate_years` or `sale_years` under 1, `shares` under 1, `founders_part_permille` outside 1 to 1000 (the spec divides by it), `merchant_keep_permille` under 0, the other `_permille` outside 0 to 1000. The pattern is `DispositionRules::read` in `fes-data/src/config/dispositions.rs`.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_company_keys_have_the_values_of_the_design()   // each of the nine keys, both data sets
#[test] fn a_company_key_out_of_range_is_refused()            // each bound above, one step outside
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, `cargo nextest run -p fes-data`. **Step 5:** commit "Add the keys of founded companies".

### Task CF2: The book (NC2, NC12, NC18, NC19)

**Files:** create `agents/companies.rs`, `agents/companies/book.rs`, `testing/companies.rs`, `tests/common/companies.rs`, `tests/company_book.rs`; modify `agents/mod.rs`, `agents/module.rs`, `lib.rs` (`TURN0_KEYS`, line 58, alphabetical), `testing.rs`, `tests/common/mod.rs`, `world/mod.rs` (check at load, beside `styles_are_sound`, 738).

**Interfaces, produced:**

```rust
saved_enum! { CompanyKind { 0 => General, 1 => LimitedPartnership, 2 => LimitedCompany, 3 => JointStock } }
saved_enum! { CompanyState { 0 => Open, 1 => WindingUp, 2 => Bankrupt } }
impl Companies { pub fn get(&self, group: i32) -> Option<&Company>; pub(crate) fn get_mut(&mut self, group: i32) -> Option<&mut Company>;
    pub fn iter(&self) -> impl Iterator<Item = (i32, &Company)>;            // ascending group id
    pub(crate) fn insert(&mut self, group: i32, company: Company); pub(crate) fn remove(&mut self, group: i32) -> Option<Company>;
    pub fn stake_of(&self, holder: Account) -> Option<i32>; }               // the company the purse is in (NC3)
pub(crate) fn companies_are_sound(world: &WorldState) -> bool;
// tests/common/companies.rs
pub struct Plant { pub kind: CompanyKind, pub members: Vec<(Account, i64, Liability)>, pub cash: i64, pub facilities: usize }
pub fn plant(sim: &mut Simulation, node: i32, plant: Plant) -> i32;         // group id; coins come from the households of the node
```

- `StakeForm` and `Liability` are those of `agents/intermediation/partnership/records.rs`; `StakeForm::Traded` exists there already. `saved_record!` for `Company` and `Member`.
- Load is refused for: an entry whose row is not `KIND_COMPANY` when open or `KIND_STOPPED_COMPANY` when stopped, or belongs to the player; a row of kind 12 without an entry; a holder that does not exist, is not `Merchant`, `Noble` or `Group`, or is in the book itself; a holder twice in one company; a negative stake or base; `JointStock` with a form other than `Traded` or with members, or the reverse; `shares` above 0 for another kind, or 0 for `JointStock`; an unlimited member of a `LimitedCompany`; a house or an estate that is unlimited. A limited member of a `General` company is allowed: it inherited (C-b). Until package F every `Traded` entry is refused.
- Nobody leaves (NC12): there is no function that takes a member out except those of CF13, CF15 and CF16.
- `estate_since` is the week a stake came to an estate, else -1.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn a_book_comes_back_from_a_save_as_it_was()          // four members of three sorts, all states, order of members kept
#[test] fn a_bad_book_is_refused()                            // one case for each refusal above, pattern of tests/old_save.rs
#[test] fn a_save_without_the_book_is_refused()
#[test] fn a_dormant_or_hired_merchant_keeps_its_stake()      // NC12: state changes, entry unchanged
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `old_save`, `serde_roundtrip`. **Step 5:** commit "Keep a book of founded companies".

### Task CF3: The new row kind and every pass (NC1, NC3, NC15, NC30)

**Files:** create `tests/company_passes.rs`; modify `agents/groups.rs` and every file of the table.

**Interfaces, produced:**

```rust
pub const KIND_STOPPED_COMPANY: u8 = 12;                                    // agents/groups.rs; in blocks_new_business (133)
pub(crate) fn company_is_open(world: &WorldState, group: i32) -> bool;      // false only for kind 12
pub(crate) fn is_bankrupt(world: &WorldState, group: i32) -> bool;          // book
pub(crate) fn keeps_out(world: &WorldState, group: i32) -> bool;            // stopped or behind
pub(crate) fn owner_stopped(world: &WorldState, f: usize) -> Option<CompanyState>;  // of the facility's group, OWNER_NPC only
```

| Pass | Where | Test added |
|---|---|---|
| Bond service | `agents/credit_system.rs` `service_bonds` 493, second scan 508 | bankrupt skipped; second scan passes over the book (C-c) |
| Weekly arrears | `agents/intermediation/arrears.rs` `paid_by_rank` 413 | true for a bankrupt company |
| Interest on late debts | `agents/intermediation/interest.rs` `grow_late_debts` 93 | bankrupt debtor skipped |
| Wages of hired merchants | `agents/intermediation/hiring.rs` `run_payroll` 400 | bankrupt: the whole wage becomes a `Debt` of kind `Wage` |
| Company tax in advance | `agents/intermediation/tax/weekly.rs` `prepay` 425 | bankrupt skipped |
| Quarterly tax | `assess_continuing_company_tax` 503 and `ExitAction::FacilityReturn` | `rank_tax = true` for a bankrupt company |
| Dividend of a facility | `agents/production/upkeep.rs` 167 (before `pay_dividend`), `pay_holders` 286 | none while the owner is bankrupt; the state is read before the fork |
| Seizure | `agents/production/bankruptcy.rs` `go_bankrupt` 77; `agents/bank_npc.rs` 262 | both pass over a bankrupt owner |
| Set-off | `agents/bank_npc.rs` `set_off_claim`, call at 256 | never for a bankrupt owner |
| Permanent closing | `agents/facilities/closing.rs` `can_close` 41 | false while the owner is bankrupt (C-l) |
| Vote | `agents/policy_system.rs` `owner_speaks` 238, `gather_merchants` 277, `gather_groups` 308 (list 329) | `company_is_open`; kind 12 not in the list |
| Listing shares, buying back | `agents/asset_markets.rs` `groups_trade` 611, `list` 641, `buy_back` 658 | `keeps_out` in both |
| Shares a player or fund sells | `agents/asset_prices.rs` `ShareBuyers::of` 317 | company part 0 when `keeps_out` |
| Buying back with the facility's coins | `agents/share_capital/companies.rs` `buy_back_facilities` 849 | `owner_stopped` |
| Loans on goods | `agents/credit/secured.rs` `cash_short_consignors` 789 and `finance_consignments` | `company_is_open` of the owner, for facilities and hired merchants |
| Custody, deposits, buying bonds | `economy/national_credibility.rs` `entrusts_at` 30; `agents/private_banks/term.rs` `npc_deposits` 667; `agents/bond_desk.rs` `group_buys` 63 | `keeps_out` |
| Investing, new bonds, lobbying, method review | `agents/investment.rs`; `agents/bond_desk.rs` `raise` 478; `agents/policy_system.rs`; `agents/eras/review.rs` 181 | `keeps_out` |
| Help for facilities | `agents/credit_system.rs` `tops_up` 596; `agents/production/bankruptcy.rs` `take_over` 113 | `tops_up`: `keeps_out`; `take_over`: `company_is_open`, since a company behind may still rescue |
| State workshop | `agents/subsidies.rs` `existing_producer` 428 | every company in the book passed over |
| Strategic subsidy | `agents/strategic_subsidy.rs` `count_levels` 94 | `owner_stopped` |
| Guild dues | `agents/regional_guilds/books.rs` `collect_dues` 222 | facility of a bankrupt company skipped (C-m) |
| New research houses and projects | `agents/research/choice.rs` `looks` 218 | `keeps_out` |
| Show of the owners | `agents/splendour/owners.rs` `may_show` 33 | false when `keeps_out` (C-ac) |
| Tax on rights | `agents/income_tax.rs` `collect_on_rights` 452 | a closed company passed over: its last year is assessed at its end (C-r) |
| Hiring | `agents/intermediation/hiring/lifecycle.rs` 656, `same_owner` 920 | kind 12 like the other ended kinds |
| Association | `agents/merchant_membership.rs` `find` 110, `list_open_groups` 124 | companies in the book passed over (NC15) |
| Town's investor from the nation's node | `agents/investment.rs` `richest_at` 726 | companies in the book passed over (NC1) |

- The other places that name `KIND_COMPANY` or `KIND_CLOSED_COMPANY`, found by search: `agents/contract_system.rs:730,780`, `agents/contract_system/signing.rs:86`, `agents/dispositions.rs:88`, `agents/intermediation/hiring/succession.rs:968,984`, `agents/intermediation/relocation.rs:160`, `agents/private_banks/invest.rs:301`, `agents/trade_books.rs:327`, `commands/facility.rs:319`, `economy/markets.rs:227,275`, `economy/markets/bid_pass.rs:96,136`, `probe/census.rs:114`, `world/mod.rs:345`. Kind 12 is treated there as `KIND_COMPANY` where the line keeps books, titles or goods that exist, and as `KIND_CLOSED_COMPANY` where it starts something new. The task's report lists each line with the choice.
- `types_of` in `agents/dispositions.rs` refuses a style on kind 12 as on a company.
- Not in the table because it needs nothing: `levy_surplus` pays only from merchant rows.
- The write-off (`default_company`, 555) is reached only for issuers without an entry.

- [ ] **Step 1: failing tests** (each plants the same company open, behind, winding up and bankrupt, and runs the one system):

```rust
#[test] fn a_bankrupt_company_with_bonds_does_not_hold_up_the_week()   // service_bonds returns; the bonds stay; no interest
#[test] fn a_company_without_an_entry_is_written_off_as_before()
#[test] fn no_claim_on_a_bankrupt_company_is_paid_or_grows()           // tax, wage and toll debt, bond: outstanding unchanged after a week
#[test] fn a_wage_worked_for_a_bankrupt_company_is_a_debt()
#[test] fn a_waiting_facility_pays_no_dividend_and_is_not_seized_or_closed()
#[test] fn a_stopped_company_does_not_vote()                            // nor its facility, nor its hired merchant
#[test] fn a_company_behind_buys_deposits_entrusts_and_tops_up_nothing()
#[test] fn households_take_all_shares_a_stopped_company_would_have_bought()
#[test] fn the_state_gives_no_workshop_to_a_founded_company()          // it has the only one of its type: the new one goes to another row
#[test] fn an_open_company_gets_the_strategic_subsidy_a_stopped_one_does_not()
#[test] fn a_company_at_the_nation_node_is_no_association_and_no_investor_of_other_towns()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `systems_credit`, `systems_production`, `systems_finance_a`, `systems_finance_b`, `systems_finance_c`, `royal_vote`, `guild_dues`, `stock_market`. **Step 5:** commit "Stop the business of a stopped company in every pass".

### Task CF4: The freeze (NC32)

**Files:** create `agents/companies/freeze.rs`, `tests/company_freeze.rs`; modify `pipeline.rs` (before `finish:stats`, 357), `agents/companies/week.rs` once CF5 makes it (first call; until then the test calls the function).

**Interfaces, produced:**

```rust
#[cfg(feature = "testing")] pub(crate) fn check(world: &WorldState, from: usize) -> usize;   // records of this turn from index `from`; next index
```

- It reads `journal.records()` of this turn in order, once. A payer is frozen when it is the row of a bankrupt company or a facility with `OWNER_NPC` whose group is one. It panics with payer, payee, kind, amount and turn.
- First call: first thing in NC31, over the whole week, for companies that were bankrupt when the week began. Second: directly before `finish:stats`, from the index NC31 returned.

| Payer | Kinds allowed |
|---|---|
| The row | `MarketCommission`, `StorageFee`; `Tax` up to the sum withheld from its own sales of the week (C-h); `FxFee` on what it receives in another currency (a sale of its own goods, a payment owed to it from abroad). To one of its own facilities: nothing |
| A facility | `Purchase`, `Wage`, `WeeklyWage`, `Rent`, `Upkeep`, `StorageFee`, `StorageReimbursement`, `MarketCommission`, `FxFee`, `CarriageFreight`, `RoadToll`, `ShipperToll`, `RouteFee`, `EscortFee`, `MiningRight`, `AgencyCommission`, `AgencyPenalty`, `CarriageDamages`, `DelayPenalty`, `Premium`, `Claim`, `MakersPart`, `Royalty`, `Interest`, `Repay`; `Tax` up to the sum withheld from its sales. To the row: only `Purchase` |

- `FxFee` of a facility is a charge of a sale or of an input bought abroad, both of which NC32 allows it.
- `FxFee` of the row belongs to a sale when the record directly before it is a `Purchase` paid to the row out of the same `InternationalReserve` (`post_fill`, `economy/settlement/exchange.rs:372-387`, posts them back to back). The fee on a payment owed to it from abroad is allowed too: there the recipient pays it (`FeePayer::Recipient`, `agents/contract_system/payment.rs:72-85`), so the check allows the `FxFee` of an `ExchangePayment` whose payee is the row; the builder reads how those two records stand to each other before writing the test of this second case. Any other `FxFee` of the row stops the run (answer 1).
- `Purchase` from a facility to the row is an input from the company's own shelf, at the market's price (answer 2). The answers stand in "Open for the lead", part 1.
- `match` over `TransferKind` without a wildcard arm: a kind added later does not compile until somebody decides.

- [ ] **Step 1: failing tests:**

```rust
#[test] #[should_panic(expected = "frozen")] fn a_payment_from_the_row_stops_the_run()
#[test] #[should_panic(expected = "frozen")] fn a_payment_by_a_job_buffer_stops_the_run()        // transfer_buffered
#[test] #[should_panic(expected = "frozen")] fn a_dividend_of_a_waiting_facility_stops_the_run()
#[test] #[should_panic(expected = "frozen")] fn a_tax_on_profit_of_a_waiting_facility_stops_the_run()
#[test] fn wage_inputs_and_loan_of_a_waiting_facility_pass()
#[test] fn the_exchange_fee_of_a_sale_of_the_row_passes()              // the same fee without a sale before it stops the run
#[test] fn an_input_bought_from_the_companys_own_shelf_passes()       // Purchase, facility to row
#[test] fn an_open_company_is_not_looked_at()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `pipeline`. **Step 5:** commit "Stop a test run when a bankrupt company pays". From here every later task runs under it.

### Task CF5: The weekly pass and the stop (NC30, NC31; NC11 step 1; NC13 first part)

**Files:** create `agents/companies/week.rs`, `tests/company_week.rs`; modify `pipeline.rs` (new call `finish:companies` after 347; `finish:bond_evidence` from 310 to right after it, C-e), `economy/national_credibility.rs` (`take_out` 162 → `pub(crate)`), `agents/intermediation/state.rs` (`DismissalCause` 271: `6 => CompanyStopped`).

**Interfaces, produced:**

```rust
pub(crate) fn close_week(ctx: &mut SimContext) -> usize;                                      // journal index after it, for CF4
struct Standing { working: u32, oldest_debt: i32, behind_weeks: i32 }                         // per company; built in one read of each table
pub(crate) fn stop(ctx: &mut SimContext, group: i32, state: CompanyState);                    // the one door to WindingUp and Bankrupt
```

- `close_week` reads facilities, open debts and bond rows once each, then goes through the book by ascending id: steps 1 to 5 of NC31. Steps 4 and 5 call `ends::step`, which does nothing until package C.
- Behind and the age of a debt: C-f. Bankrupt: `week - accrual_turn >= company_default_weeks`, for a bond the comparison `service_bonds` makes today (508).
- When the mark is set, all custody comes out at once (`take_out`), by the same call as at a stop.
- `stop`: sets state and `since` (kept when it was winding up), row kind 12, custody out, and `mark(..., DismissalCause::CompanyStopped)` on every merchant the row employs, ascending row. Never back to open.
- `stop` also closes the company's research houses: `research::houses_ended(world, group)`, the part of `group_ended` (`agents/research.rs` 194) that removes them. `group_ended` calls it too. Rights and points stay until the end (C-aa).
- A working facility: `group` is the company, `owner == OWNER_NPC`, `level > 0`.
- A world without contracts runs the same pass; debts are then empty.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn tax_alone_26_weeks_behind_leads_to_bankruptcy()                // no bond; 25 weeks do not
#[test] fn a_debt_paid_in_its_last_week_saves_the_company()
#[test] fn a_company_newly_behind_gets_its_custody_back_pays_and_goes_on()  // mark set, custody 0, next week debt 0, mark gone
#[test] fn a_company_newly_behind_deposits_and_entrusts_nothing_next_week()
#[test] fn the_last_workshop_lost_in_january_ends_the_deposits_that_week()  // winding up in the week itself
#[test] fn custody_and_deposit_come_back_after_a_stop()                   // custody in the step, the deposit at its date
#[test] fn a_hired_merchant_goes_home_at_the_next_quarter()               // and one on a trip after it
#[test] fn a_winding_up_company_that_goes_bankrupt_keeps_its_week()
#[test] fn the_bond_evidence_still_agrees_in_a_quarter_with_a_stop()
#[test] fn the_pass_runs_without_contracts()
#[test] fn research_houses_close_at_the_stop_and_the_fee_of_a_right_goes_on()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `pipeline`, `credibility_custody`, `merchant_exits`, `company_freeze`. **Step 5:** commit "Judge every founded company once a week".

### Task CF6: Events, view and texts (NC17)

**Files:** create `views/companies.rs`, `tests/company_view.rs`; modify `views.rs`, `event_record.rs`, `tests/web_fixtures.rs` (every event has a sample there), `Docs/GDD/03_Decisions.md` (new DEC-160: legal personality and the four kinds; DEC-087: no grant for a stopped company), `Docs/GDD/02_Data_Formats.md` (keys, section `agents.company_members`), `Docs/GDD/systems/SYS_INTEREST_GROUPS.md` (line 28 and who owns a company), `Docs/GDD/systems/SYS_BANKING.md` (state of a stopped company), `Docs/GDD/systems/SYS_STATE_ECONOMY.md` (who receives a workshop). None of these has a Korean copy.

**Interfaces, produced:**

```rust
pub struct CompanyFounded { pub company: i32, pub kind: CompanyKind, pub node: i32, pub facility: i32, pub owners: Vec<(Account, i64)> }
pub struct CompanyBankrupt { pub company: i32, pub proceeds: i64, pub paid: i64, pub lost: i64, pub by_members: i64 }
pub struct CompanyClosed { pub company: i32, pub paid_out: i64 }
pub struct CompanyView { pub node: i32, pub kind: CompanyKind, pub state: CompanyState, pub owners: Vec<OwnerView>, pub price: Option<i64> }
pub struct OwnerView { pub holder: Account, pub amount: i64, pub permille: i64 }
impl CompanyView { pub fn of(ctx: &SimContext, company: i32) -> Option<Self>; pub fn company_of(ctx: &SimContext, holder: Account) -> Option<i32>; }
```

The aid habit is not in the view. `price` is `None` until F, and after F for a stopped company, which reads as "not traded".

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_view_shows_owners_with_parts_that_add_up()        // 1000 permille by split
#[test] fn the_view_shows_the_company_of_a_house_a_family_and_a_merchant()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement, then the texts. **Step 4:** passes, with `web_fixtures`. **Step 5:** commit "Show founded companies and write down their form".

## B. Money

### Task CF7: The reserve (NC10)

**Files:** create `tests/company_money.rs`; modify `agents/companies.rs`, `agents/credit_system.rs` 620, `agents/bond_desk.rs` 72, `agents/asset_markets.rs` 672, `agents/eras/review.rs` 195, `agents/research/choice.rs` 207, `economy/national_credibility.rs` 133.

**Interfaces, produced:** `pub(crate) fn reserve_of(world: &WorldState, config: &SimulationConfig, group: i32) -> i64;`

In the book: 0 when `keeps_out`, else `group_start_cash(config, KIND_PRIVATE_ENTERPRISE)`. All others: `group_start_cash` of their kind. The five places and `Owner::choose` (`agents/research/choice.rs` 207) call it.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn a_founded_company_keeps_the_start_cash_of_a_family()   // each of the five places, 100,000 planted by key
#[test] fn a_company_behind_or_stopped_keeps_nothing_back()
#[test] fn research_leaves_the_reserve_of_a_family()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `systems_credit`, `credibility_custody`. **Step 5:** commit "Give a founded company the reserve of a family".

### Task CF8: The payout (NC9)

**Files:** create `agents/companies/money.rs`; modify `agents/production/mod.rs` (690-701), `agents/production/upkeep.rs` (`pass_on_dividends` 389), `agents/credit_system.rs` (one reader), `agents/merchants/exits/own_debts.rs` (`credit_capital` 244 → `pub(crate)`).

**Interfaces, produced:**

```rust
pub(crate) fn pay_owners(world: &mut WorldState, config: &SimulationConfig, group: i32, received: i64);    // step 4 of NC9
pub(crate) fn pay_owner(world: &mut WorldState, config: &SimulationConfig, from: i32, owner: Account, part: i64, kind: TransferKind);
pub(crate) fn due_this_week(world: &WorldState, config: &SimulationConfig, group: i32) -> i64;             // credit_system.rs: interest and instalment
```

- `received` is what reached the row in this week's dividends after outside holders; `pay_holders` (286) and the subtraction (698-700) already give it net.
- Paid: `min(payout_permille of received, coins - due_this_week)`, at least 0. Nothing when `keeps_out`, or while any tax debt of the row is open. Members by `stake` with `split`; no member: households of the seat, as today. What does not divide stays.
- The fork stands in `upkeep::pay_out` (421), which both `pass_on_dividends` and `collect_on_rights` call: a group in the book goes to `pay_owners`, every other group as today. So the gain on rights reaches the owners by the same rule, and nothing is paid while `keeps_out`.
- `pay_owner` moves the coins (`Dividend`; `Transfer` in CF15) and books them: merchant on its own account `move_merchant_capital(row, +part)`; merchant of a trading company `credit_capital`; house nothing more, `earner` counts `Dividend`; family passes `payout_permille` of its part to the households of its node. An estate (`KIND_MERCHANT_ESTATE`) passes on nothing.
- Companies are visited by ascending id after all facilities have paid.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_payout_leaves_what_the_bonds_need_this_week()        // net 100, coins 500, bonds 40: 50. coins 60: 20
#[test] fn outside_holders_come_first_and_half_of_the_rest_goes_on() // 49% outside, 100 paid: half of 51
#[test] fn a_family_passes_on_its_part_and_an_estate_does_not()
#[test] fn a_dividend_changes_no_profit_of_the_member_or_its_employer()
#[test] fn nothing_is_paid_while_a_debt_is_behind_or_tax_is_owed()
#[test] fn a_company_without_members_pays_the_households_of_its_place()
#[test] fn the_gain_on_a_right_goes_to_the_owners_by_the_same_rule()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `systems_production`, `share_capital`. **Step 5:** commit "Pay the owners of a founded company".

### Task CF9: The tax debt (NC24)

**Files:** create `tests/company_tax.rs`; modify `agents/income_tax.rs` (`pay` 447), `agents/nobles.rs` (`tax_shares` 59 → `pub(crate)`), `agents/local_rule.rs` (`earner` 346), `agents/intermediation/tax/allotment.rs` (C-p).

**Interfaces, produced:**

```rust
pub(crate) struct TaxPart { pub to: Account, pub due: i64 }
pub(crate) fn tax_parts(world: &WorldState, services: &Services, node: i32, due: i64) -> Vec<TaxPart>;     // houses, then the state; after collected_at and share_at
pub(crate) fn pay_company_tax(world: &mut WorldState, services: &Services, payer: Account, node: i32, due: i64);   // money.rs; a facility of the company, or its row
```

- `pay` calls `pay_company_tax` for a facility whose group is in the book, before the cut at its coins (453).
- `pay` calls it for the row too (tax on rights, 460): there is no facility's purse, so the parts come from the company's coins and the rest is a debt. The cut at the payer's coins no longer applies to a company in the book.
- The parts are worked out once, in the order `collect_tax` or `collect_allotted_tax` uses. First every part from the facility's coins, then every rest from the company's coins, then one `Debt { kind: Tax, debtor: Group, creditor }` per receiver for what is missing. Bankrupt: all of each part is a debt.
- `earner` counts `CompanyTax` when a house is the direct payee.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_tax_of_a_village_is_shared_once()       // 100: 20, 20, 20 less 10, 40 = 90. Facility 50, company 20: state gets 20, one debt of 20
#[test] fn no_receiver_gets_more_than_its_part_when_the_debt_is_collected_later()
#[test] fn arrears_count_as_income_of_the_lord()
#[test] fn a_bankrupt_company_owes_the_whole_tax_and_pays_none()
#[test] fn a_yearly_tax_debt_loads_and_grows()         // no ledger entry
#[test] fn a_company_that_starts_the_quarterly_tax_keeps_both_debts_apart()   // C-p, same nation and week
#[test] fn luxury_tax_withheld_is_not_taxed_again()    // C-i: shop and order
#[test] fn a_tax_on_rights_the_row_cannot_pay_becomes_a_debt()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `tax_collection`, `order_tax`, `lord_relief`. **Step 5:** commit "Let a founded company owe the tax its facility cannot pay".

### Task CF10: Its own turn in the year (NC4, step 2)

**Files:** create `agents/investment/companies.rs`; modify `agents/investment.rs` (`invest_at` 309, `list_new_groups` 258). Tests in `tests/company_money.rs`.

After the town's investor, each open company in the book seated at the place, ascending id: `invest_for(company, place, Scope::Town)` until it returns false or `investment_projects_per_node` is used up. The list is taken before the first turn of the place, so a company founded this year waits. `invest_for` uses `reserve_of` for it (386), and returns false when `keeps_out`.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn a_founded_company_invests_though_a_richer_group_is_there()
#[test] fn the_place_carries_out_no_more_projects_than_its_limit()    // investor and two companies together
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `investment_cap`, `era_founding`. **Step 5:** commit "Give founded companies a turn in the yearly investment".

### Task CF11: The rescue of a facility (NC25), texts of B

**Files:** create `tests/company_rescue.rs`; modify `agents/companies/money.rs`, `agents/bank_npc.rs` (`service_npc_into`, between 255 and 256), `agents/production/bankruptcy.rs` (`take_over` 113), `agents/share_capital/companies.rs` (C-n), `Docs/GDD/03_Decisions.md` (DEC-080: turn of founded companies; DEC-097: reserve, help also with a loan), `Docs/GDD/systems/SYS_STATE_ECONOMY.md` (tax debts, split by receiver, a lord's arrears are income), `Docs/GDD/systems/SYS_PRODUCTION.md` (investment).

**Interfaces, produced:** `pub(crate) fn rescue(world: &mut WorldState, config: &SimulationConfig, f: usize, fund: i64) -> bool;`

- `rescue` asks for `fund + consolidation_cost(f)` in the row's coins before anything moves; then `refill_as_paid_issue` with `fund`, then `move_facility_capital(f, fund)`. No reserve is held back. False: nothing changed.
- In `service_npc_into`: `fund` = `due` plus what the cash is below 0; after it the steps 4 to 6 of the spec, with the calls of the facility's own repayment (228-242), then return. A company that is bankrupt is not asked (CF3).
- `take_over` for a company in the book: with or without a loan, `fund` = what is missing to the start cash plus the loan's `due`; no `restart_facility`; the repayment is posted (C-o). Other groups: as today.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn a_company_with_the_coins_keeps_a_facility_whose_loan_is_overdue()   // due 0, overdue_weeks 0, balance less the payment, same week
#[test] fn without_them_it_loses_that_facility_and_lives_on()
#[test] fn a_rescue_with_a_consolidation_pays_both_or_nothing()     // due 30, cost 5: 34 moves nothing, 35 pays 30 and 5
#[test] fn a_rescue_changes_no_company_tax_of_the_year()            // with a loan and without
#[test] fn a_rescue_in_production_is_in_the_bank_statistics()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement, then the texts. **Step 4:** passes, with `systems_banks`, `share_capital`, `facility_closing`. **Step 5:** commit "Let a founded company save its facility".

## C. Ends

### Task CF12: Sale of everything (NC11, steps 2 to 4)

**Files:** create `agents/companies/ends.rs`, `tests/company_bankruptcy.rs`; modify `agents/production/bankruptcy.rs` (`seize_facility_in` 201), `agents/facilities/closing.rs` (`has_open_contract`, `heir_of`), `agents/private_banks/invest.rs` (`Seller` 41 takes a stopped company).

**Interfaces, produced:**

```rust
pub(crate) fn step(ctx: &mut SimContext, group: i32);                  // steps 4 and 5 of NC31
fn seize(ctx: &mut SimContext, group: i32, f: usize) -> bool;          // false while it waits
fn sell_rest(ctx: &mut SimContext, group: i32);
```

- `seize`, in the order of the spec: wait while `has_open_commitments` or `has_open_contract`; `leave_board`; coins to the loan up to its whole balance (`reduce_loan`, `NpcRepaid::post`); the rest as the last dividend by shares (`pay_holders`); debts and linked tolls of the facility get the company as debtor; `seize_facility_in`. A facility's debt is moved by changing the debtor, never by paying.
- `sell_rest`: goods stay on the shelf and sell as any seller's, also to the company's own waiting facilities and into another currency (CF4); bonds by `resell` through `sell_bonds`, household buyers and funds as there. It runs for winding up and bankrupt companies.
- The auction, the start cash of the buyer and `distribute_auction_proceeds` (`agents/bank_system.rs:557`) are unchanged: the company's part lands on its row.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_lender_gets_the_coins_and_the_board_money_first()     // 80 and 20 on the board, loan 150: 100 before the auction, holders and buyer 0
#[test] fn a_waiting_facility_is_seized_in_the_week_its_contract_ends()  // grace passed before: not seized; a quarter in between adds tax to the debts, moves no coin
#[test] fn its_coins_above_the_buffer_go_to_lender_and_outside_holders_at_the_seizure()
#[test] fn no_coin_leaves_the_row_until_the_payment()                // two facilities, custody, hired merchant, second loan overdue; a fund and the player sell shares; a quarter ends
#[test] fn the_keeper_takes_commission_and_storage_from_the_price_of_the_goods()
#[test] fn a_toll_the_facility_owed_is_owed_by_the_company_after_the_seizure()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `systems_banks`, `private_banks_invest`, `company_freeze`. **Step 5:** commit "Sell what a bankrupt company owns".

### Task CF13: Payment, members, end (NC11, steps 5 to 7; coins that answer)

**Files:** modify `agents/companies/ends.rs`, `agents/credit_system.rs` (`pay_bond_holder` 429 → `pub(crate)`), `economy/treasure.rs` (`is_saved` 386: `ShareIssue`), `agents/intermediation/partnership/assets.rs` (one reader of K* for a row).

**Interfaces, produced:**

```rust
fn ready(ctx: &SimContext, group: i32) -> bool;                        // nothing to sell, custody, deposits, hired merchants 0
fn pay_all(ctx: &mut SimContext, group: i32) -> Paid;                  // Paid { ranks: i64, bonds: i64, open: i64 }
pub(crate) fn answers_with(world: &WorldState, config: &SimulationConfig, member: &Member) -> i64;
fn finish(ctx: &mut SimContext, group: i32, end: CompanyState);        // claims end, entry goes, kind 7, event
```

- Order: `assess_closing_company_tax` (C-r); rank 1 by `settle_memberless_estate` (C-q); bonds by `split` over face plus unpaid interest; capital debts; then members, if `open > 0`; the members' coins are paid on by the same calls; a surplus by CF15's division.
- Members: first round by `base`, each at most `answers_with`; what is missing from those with coins left, in book order. `ShareIssue` to the row; `move_merchant_capital(row, -paid)`; for a merchant of a trading company `min(K*, coins)` and `book_move(..., Purpose::Levy)`, as `agents/labor_market.rs:163`. Vault coins by `draw` after cash.
- `answers_with` is 0 for limited members, houses and estates.
- `assess_closing_company_tax` is followed by the tax on the running year's gain on rights (`rights.books.gains`), rank 1 like it. `finish` calls `research::group_ended`: rights to the state, points in nobody's name (C-aa).
- What is unpaid ends as today's default: rows gone, `BondDefaulted`, `record_default`, `BillRoom::note_default`, `discard_company_tax_allotment`; `CompanyBankrupt`.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn bonds_share_what_is_left_by_face_and_interest()             // 300 and 100 with 200: 150 and 50
#[test] fn the_merchant_of_a_limited_partnership_pays_and_the_house_does_not()
#[test] fn members_pay_nothing_when_the_property_is_enough_and_get_the_surplus()
#[test] fn a_member_short_of_coins_is_made_up_by_the_others_in_order()
#[test] fn a_merchant_of_a_trading_company_pays_from_its_own_capital_only()   // the employer's profit is unchanged
#[test] fn coins_in_the_vault_answer_too()
#[test] fn every_coin_is_there_after_a_bankruptcy()
#[test] fn a_closed_row_owes_and_owns_nothing()
#[test] fn the_rights_of_an_ended_company_are_the_states_and_their_last_year_is_taxed()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `systems_credit`, `merchant_exits`, `merchant_vaults`. **Step 5:** commit "Pay the creditors of a bankrupt company, then ask its members".

### Task CF14: The time limit and what is left (NC26, open point 11)

**Files:** create `tests/company_limit.rs`; modify `agents/companies/ends.rs`, `agents/asset_prices.rs` (`holder_nation` 39 for a node id, C-s), `economy/markets/lots/succession.rs` and `economy/markets/storage.rs` (visibility only).

At `week - since >= sale_years * 52`, for both states, in this order:

| Held | Before the limit | At the limit |
|---|---|---|
| Facility at auction | waits | `set_facility_title(world, f, OWNER_BANK, -1)` |
| Facility waiting for contracts | waits | waits; when free, seized, one auction of `auction_weeks`, then as above |
| Free goods, also abroad and with carriers | sold; abroad `reserve_for_foreign_settlement` as `settle_abroad` (`agents/merchants/exits/estate.rs:561`) | `take_company_stock` (`agents/cargo/tax.rs:171`), then `free_lots` and `move_titled` to the households of the place |
| Reserved, pledged or consigned goods | wait | wait, then as above |
| Bonds | sold | whole row to holder id = node of the place |
| Deposits, custody | wait for the coins | wait |
| Money orders, escrow, estate claims in payment, land projects under way | wait: they end as coins or as a facility | wait |
| Debts others owe it, claims on an estate, client goods | collected as they fall due | to the households of the place (`pass_estate_rights` 693, `inherit_client_goods` 655) |
| Facility shares held by the row, venture shares, fund units | sold by the paths of `sell_holdings` | to the nation's households by the holder id, no coins |
| Mining rights | go with the facility | none can be left |
| Rights to a technology | their fee comes in | to the state at the end (CF13); they hold up nothing |
| Storage owed | rank 1 | `close_market_fee_account` (`economy/markets/storage.rs:289`) |

`ready` is true at the limit as soon as nothing in a "waits" cell is left. Then payment (bankrupt) or closing (winding up). A later price of a facility without a group goes to the nation's bank, as today. The lists go by ascending row; goods by market node, then lot id.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn a_facility_nobody_buys_ends_the_wait_after_its_years()
#[test] fn at_the_limit_nothing_is_left_on_the_row()                   // both states: coins, custody, deposits, goods, bonds, claims, shares
#[test] fn a_bond_goes_to_the_households_with_its_unpaid_interest()     // 50 of interest; the next payment reaches them
#[test] fn a_reserved_lot_and_a_facility_with_a_contract_wait_then_leave()
#[test] fn goods_in_another_currency_are_settled_there()                // the exchange fee of the sale does not stop the run
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `merchant_exits`, `stock_market`. **Step 5:** commit "End a stopped company after its years".

### Task CF15: Closing (NC13)

**Files:** create `tests/company_closing.rs`; modify `agents/companies/ends.rs`, `agents/intermediation/partnership/figures.rs` (`parts` 106 over stake and base alone).

**Interfaces, produced:** `fn shares_at_end(coins: i64, members: &[Member]) -> Vec<i64>;` and `fn owed(ctx: &mut SimContext, group: i32) -> i64;` (rank 1, capital debts and every bond at face with interest, in the row's coins).

- When `ready`: assess the tax, then `coins >= owed`: `pay_all`, divide, `finish`. Else `stop(..., Bankrupt)`, and the payment in the same week.
- `shares_at_end` uses the rule of `CompanyFigures::parts`: surplus by `stake`, loss by `base`; a part below 0 is 0 and the others bear it by `base`. Paid by `pay_owner` with `Transfer`, so it is no income. No member: households of the place.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn a_loss_is_shared_by_base()                      // stakes 150 and 50, 100 left: 75 and 25
#[test] fn a_long_bond_is_paid_at_once_at_the_closing()     // coins 200, bond 100 with 400 weeks: 100 and interest; members the rest; never bankrupt
#[test] fn with_too_few_coins_it_is_bankrupt_that_week()    // 90
#[test] fn the_members_may_found_again_after_the_end()      // stake_of is None
#[test] fn the_open_quarter_is_taxed_before_the_payment()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `company_bankruptcy`, `merchant_exits`. **Step 5:** commit "Close a founded company and divide its coins".

### Task CF16: A bankrupt merchant's stake (NC14, NC12), texts of C

**Files:** create `agents/companies/estates.rs`, `tests/company_estates.rs`; modify `agents/merchants/exits/liquidation.rs` (`settle_bankruptcy` 36, no-estate test 107), `agents/merchants/exits/estate.rs` (`end_idle` 837), `Docs/GDD/03_Decisions.md` (DEC-097: bankruptcy in place of the write-off), `Docs/GDD/systems/SYS_BANKING.md` (bankruptcy, bonds paid back early at a closing, statements), `Docs/superpowers/specs/2026-12-23-merchant-exits-design.md` and its `.ko.md` (5.2).

**Interfaces, produced:**

```rust
pub(crate) fn to_estate(world: &mut WorldState, merchant: i32, estate: Option<i32>);   // None: passes on at once
pub(crate) fn pass_on(world: &mut WorldState, estate: i32);                            // claims paid, or estate_years over
```

- `to_estate`: holder becomes `Account::Group(estate)`, `Liability::Limited`, `estate_since` the week. The weekly estate pass calls `pass_on` before `end_idle`, ascending row.
- The heir is `agents.group` of the merchant row if it is `KIND_PRIVATE_ENTERPRISE`, not the player's, and in no other company. Already a member: stake and base added, liability kept. Else a new member at the end of the list, `Limited`. No heir: the other members by `stake` (`split`), except estates; none: the entry stays empty.
- `end_idle` gets one more condition: no stake in the book.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn an_estate_with_a_stake_does_not_end_and_shares_its_dividend()     // coins reach creditors by rank
#[test] fn the_family_that_is_a_member_already_gets_the_stake_added()       // one member, old liability, the save loads
#[test] fn a_family_that_was_no_member_enters_limited()
#[test] fn a_company_of_the_opening_world_and_another_estate_get_none()      // others take it by stake
#[test] fn without_an_estate_the_stake_passes_in_the_same_week()
#[test] fn a_company_whose_last_member_is_gone_pays_the_households()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement, then the texts in both languages where a copy exists. **Step 4:** passes, with `merchant_exits`. **Step 5:** commit "Pass on the stake of a bankrupt merchant".

## D. Founding

### Task CF17: Who can found (NC3, NC5)

**Files:** create `agents/companies/founding.rs`, `tests/company_founding.rs`; modify `agents/investment.rs` (`execute` 162), `agents/local_rule.rs` (`execute` 48, `held_back` 290), `agents/local_rule/farm.rs` (275, 283 → `pub(crate)`). `tests/lord_works.rs`, `tests/lord_farm.rs` and `tests/dispositions_world.rs` run `LocalRuleSystem` alone and must also call `year_of_works` through `testing/companies.rs`.

**Interfaces, produced:**

```rust
pub(crate) fn year_of_works(ctx: &mut SimContext);                                   // local_rule.rs (C-u)
pub(crate) struct Founder { pub purse: Account, pub spare: i64 }
pub(crate) fn candidates(world: &WorldState, services: &Services, node: i32) -> Vec<Founder>;   // sorted; at least least_stake
```

- Conditions and `spare` as in the table of NC5; "overdue": C-x. A merchant's debts: loans, bills with recourse, own debts, each at what is open.
- The house: `held_back` after `year_of_works` holds this year's part.
- Merchants of all places are grouped by home once a year, ascending row; the sort is by `spare` descending, then merchant, house, family, then id.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn an_improver_sets_its_works_aside_before_it_founds()       // 600, keep 100: 400 set aside, spare 100; still 400 at the week's end
#[test] fn a_merchant_with_coins_only_in_the_vault_is_a_candidate()
#[test] fn who_may_not_found()                                       // royal house, hired, dormant, overdue, with a stake, the player's family, under the least stake
#[test] fn the_order_is_spare_then_sort_then_id()
#[test] fn the_works_run_though_the_payback_key_is_zero()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `lord_works`, `lord_farm`, `lord_relief`, `lord_toll`, `dispositions_world`. **Step 5:** commit "Find who can found a company, after the works of the houses".

### Task CF18: Alone and together (NC4, NC6, NC7, NC8, NC16, NC20)

**Files:** create `tests/company_kinds.rs`; modify `agents/investment/companies.rs`, `agents/companies/founding.rs`, `agents/investment.rs` (`invest_at`, `weigh_new_facilities` 531 usable with group -1).

**Interfaces, produced:**

```rust
pub(crate) fn kind_for(world: &WorldState, founders: &[Founder], guild: bool) -> (CompanyKind, Vec<Liability>);   // the table of NC20
impl Investor<'_> { fn found_companies(&mut self, node: i32, left: &mut i32) -> bool;                             // steps 3 to 6, at most one
    fn best_new(&mut self, node: i32, cash: i64, trade: Option<i32>) -> Option<Project>; }                       // group -1
pub(crate) fn carry_out(ctx, node: i32, project: &Project, founders: &[Founder]) -> Option<i32>;
```

- `best_new`: first the test whether the place is full, as `best_project` (371); then takes the family's stake off the coins where the place has none; then `weigh_new_facilities` with -1. It never offers an extension.
- Order: largest sum of up to `members_max`; if nothing, go to steps 5 and 6. Else the first alone, then 2, 3, … The first number that finds a project founds.
- `carry_out`: works out `founding_cost` again with `Founder::Group(-1)` and stops when it is above the sum. Stakes by `split(cost, spare)`. Vault coins by `draw` for what cash does not cover. Then row (`node` = place, category -1, cash 0), stakes as `ShareIssue`, `move_merchant_capital(row, -stake)`, book, `record_founding`, `found_facility` with the new group, `CompanyFounded`. The new facility is added to `facilities_at` and `read_uses`, the group by `list_new_groups`.
- Habit (NC8): if the largest stake is a family's, `aid_habit` of the row is set to its habit; else it stays undrawn and `draw_habits` draws it.
- Guild (NC16): nothing is done; membership follows from `GuildIndex`. A mine pays its first fee in `founding_cost`.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn who_can_pay_founds_alone_though_others_have_coins()
#[test] fn with_three_needed_exactly_three_join()                  // stakes add up to the cost; row 0 coins, facility its start cash
#[test] fn a_cost_above_the_sum_moves_nothing()                    // no row, no coin
#[test] fn at_most_one_founding_per_place_and_year()
#[test] fn a_place_that_is_full_founds_nothing()
#[test] fn each_founding_gets_its_kind_and_liabilities()            // every row of the table of NC20 and both "if" clauses
#[test] fn a_company_takes_the_habit_of_its_largest_family()        // else the drawn one, the same after a load
#[test] fn the_new_workshop_is_in_the_guild_of_its_trade()
#[test] fn a_stake_is_no_loss_and_no_living_of_a_house()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `investment_cap`, `era_founding`, `regional_guilds`, `metals_rights`. **Step 5:** commit "Found companies alone or together".

### Task CF19: What limited liability costs (NC27)

**Files:** modify `agents/bond_desk.rs` (`CompanyRooms::room` 746, `company_room` 694), `agents/companies.rs`. Tests in `tests/company_kinds.rs`.

**Interfaces, produced:** `pub(crate) fn debt_share(world: &WorldState, config: &SimulationConfig, group: i32) -> Fx;`

In the book: `company_debt_share` if unlimited members, estates not counted, hold at least `unlimited_part_permille` of all `base`; else `limited_debt_share`. A company without members gets the lower one. Not in the book: as today.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn a_limited_company_gets_half_the_room_of_a_partnership()
#[test] fn a_house_with_950_and_a_merchant_with_50_gets_the_lower_room()
#[test] fn a_company_over_its_limit_sells_no_new_bond_and_repays_as_agreed()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `systems_credit`. **Step 5:** commit "Lend less where nobody answers".

### Task CF20: The whole world of steps 1 to 4, texts of D

**Files:** create `tests/company_world.rs`; modify `Docs/GDD/03_Decisions.md` (DEC-080: founders have a turn; DEC-097: lower limit), `Docs/GDD/systems/SYS_BANKING.md` (limit for limited companies), `Docs/GDD/systems/SYS_PRODUCTION.md`, `Docs/superpowers/specs/2026-12-27-participant-dispositions-design.md` and its `.ko.md` (works before the investment in the New Year week).

- [ ] **Step 1: tests on the small sample world** (`build_sample`, a few weeks around a New Year, companies planted in each state):

```rust
#[test] fn coins_are_the_same_through_every_step_of_a_company()     // founding of each kind, payout, tax debt, rescue, bankruptcy, closing, member's bankruptcy
#[test] fn one_worker_and_eight_give_the_same_week()
#[test] fn a_save_in_each_state_continues_the_same()
#[test] fn no_closed_row_has_coins_custody_deposits_goods_or_bonds()
```

- [ ] **Step 2:** repair what they find, then the texts. **Step 3:** the whole suite once, as before every join. **Step 4:** commit "Check founded companies in the whole world". Then A to D are joined together.

## E. Guild

### Task CF21: The guild's joint stock (NC28)

**Files:** create `tests/company_guilds.rs`; modify `agents/investment/companies.rs`, `agents/companies/founding.rs`.

**Interfaces, produced:** `struct GuildPurses { families: BTreeMap<i32, Vec<Founder>> }` (craft guild → its families, sorted by `spare`, then id), built once a year by one pass over the facilities with `GuildIndex::member_of` (`agents/regional_guilds.rs:133`).

- For the place: every craft guild of `guild_region(place)`, ascending id. Largest sum first; if one finds a project, then n = 2, 3, … `members_max`: `best_new` with each guild's trade and the sum of its first n; the first n with a project founds. An own trade is `trade_of`; a trade without a guild has no search (C-y).
- Families as in NC5 and NC3, of the nation of the place. Who joined a company this year is passed over.
- `kind_for(..., guild = true)`: limited company. The guild's row pays nothing.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_fewest_families_of_the_guild_found_what_the_place_cannot()   // two of four, stakes by spare
#[test] fn never_a_family_of_another_trade_or_region_a_company_or_the_player()
#[test] fn the_guilds_coins_are_unchanged()
#[test] fn a_place_that_can_pay_itself_does_not_ask_the_guild()
#[test] fn a_member_who_loses_its_workshop_keeps_its_stake()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `regional_guilds`, `company_founding`. **Step 5:** commit "Let families of one guild found a workshop".

### Task CF22: Who holds a guild (NC29), texts of E

**Files:** modify `views/guilds.rs` (`GuildFacts` 14, `facts` 61), `Docs/GDD/systems/SYS_INTEREST_GROUPS.md`, `Docs/superpowers/specs/2026-12-27-regional-guilds-opinion-hedge-design.md` and its `.ko.md` (8.1 and V3). Tests in `tests/company_guilds.rs`.

**Interfaces, produced:** `GuildFacts` gets `companies_permille: i64` and `largest_owner_permille: i64`, over its member facilities. An owner is a group; facilities of the player are one owner. Company: `KIND_COMPANY` or kind 12.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_view_shows_the_part_of_companies_and_of_the_largest_owner()   // 4 workshops: 3 of companies, 2 of one: 750 and 500
#[test] fn a_guild_without_a_member_shows_zero()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement, then the texts. **Step 4:** passes, with `regional_guilds`. **Step 5:** commit "Show who holds a guild".

## F. Shares

### Task CF23: The table and the price (NC22)

**Files:** create `agents/companies/shares.rs`, `tests/company_shares.rs`; modify `lib.rs` (`TURN0_KEYS`), `agents/share_capital.rs` (`ShareIssuer` 22: `Company(i32)`), `agents/share_capital/companies.rs` (`listing_room` 95, `paid_issue_facility` 339: 0 and refused as for `is_lords_farm`), `agents/investing.rs` (`holder_purse` 89, `holders_are_sound` 95), `agents/companies/book.rs` (`Traded` accepted), `agents/companies/money.rs` (payout by shares), `agents/companies/ends.rs` (shares cancelled).

**Interfaces, produced:**

```rust
native_table! CompanyShareTable "agents.company_shares", 1 { company: i32, holder: i32, count: i64, since: i32 }   // since: week an estate got them, else -1
pub fn merchant_holder(row: i32) -> i32;                                  // HOUSE_HOLDER_BASE + HOLDERS + row
pub(crate) fn net_worth(world: &WorldState, services: &Services, company: i32) -> i64;
pub(crate) fn share_price(world, services, company: i32) -> Option<i64>;  // None once stopped
pub(crate) fn share_value(world, services, company: i32) -> i64;          // no premium, no floor, at least 0: for holders' books
```

- Built like `agents/private_banks/shares.rs`. Price as in NC22: facilities at `asking_price` less loans, coins, securities, custody, deposits, less bonds, unpaid interest and all debts; over the shares; times the continent's premium; at least `LEAST_SHARE_PRICE`.
- `merchant_holder` takes the free range above the houses (`agents/investing.rs:63-84`). `holder_purse` must know it, else `holder_nation` reads the id as a nation.
- Load refuses: holder twice in one company, a count under 1, a sum other than `Company.shares`, a company that is not `JointStock`, an unknown holder. `Company.shares` starts at `company.shares` and rises with every issue of CF26.
- Payout by `count`; the owner's booking is `pay_owner`; at the end coins by share, then the rows go. No member pays (NC11, step 6).
- Tenders of facilities (DEC-134) pass over these companies by `listing_room` 0.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_shares_come_back_from_a_save_and_bad_ones_are_refused()
#[test] fn the_price_is_what_the_company_is_worth_per_share()       // each term planted once; the floor; none once stopped
#[test] fn a_joint_stock_company_lists_no_shares_of_its_facilities()
#[test] fn a_dividend_goes_by_shares_and_a_family_passes_on_its_part()
#[test] fn shareholders_pay_nothing_in_a_bankruptcy_and_lose_their_shares()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `share_capital`, `private_banks_ownership`, `company_book`. **Step 5:** commit "Keep the shares of joint-stock companies".

### Task CF24: Trade and readers (NC22, NC14)

**Files:** modify `agents/companies/shares.rs`, `agents/companies/estates.rs`, `commands/private_bank.rs` (beside `BuyBankShare` 325), `commands/player_command.rs` (263, 504, 654), `agents/private_banks/{fund,invest}.rs`, `agents/asset_markets.rs` (`fundamentals` 363), `stats/disclosure.rs`, `stats/statement_history.rs`, `views/companies.rs`, `views/private_banks.rs` (248, the player's shares), `agents/share_income.rs` (share income tax and yearly report), `agents/balance_sheet.rs` (142, the player's collateral) and `agents/bank_seizure.rs` (148, what a bank takes from the player).

**Interfaces, produced:** `BuyCompanyShare { company: i32, count: i64 }`, `SellCompanyShare { company: i32, count: i64 }`: at a bank branch of the continent, as bank shares.

- A purchase is filled from the households, then the fund with most shares, ties by lowest bank id; refused only above what both hold. A sale goes to the households.
- `sell_holdings` sells bonds, facility shares, then company shares, in table order; it passes over stopped companies. Buyers do too.
- A joint-stock company is public from its first day. `fundamentals` counts only shares that households hold. No regrouping, no short sale, no buying back.
- Estate: `to_estate` moves shares as it moves stakes; it sells to the households each week as far as they have coins; what is unsold when the claims are paid or after `estate_years` goes to the family, else to the households of the merchant's home. `end_idle` also asks for company shares.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn an_order_larger_than_the_households_hold_takes_the_rest_from_the_funds()   // 20 with 5: 15 from the fund with most
#[test] fn after_the_stop_nobody_trades()                         // player's orders refused; no fund, household or estate buys or sells
#[test] fn a_stopped_share_counts_at_its_value_in_a_funds_books()
#[test] fn an_estate_with_200_shares_and_no_buyer_lives_on_and_passes_on_the_dividend()
#[test] fn unsold_shares_of_an_estate_go_to_the_family_or_the_households()
#[test] fn a_joint_stock_company_is_public_from_the_first_day()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `stock_market`, `private_banks_fund`, `private_banks_invest`, `merchant_exits`. **Step 5:** commit "Trade the shares of joint-stock companies".

### Task CF25: Founding by shares (NC21)

**Files:** create `tests/company_share_founding.rs`; modify `agents/investment/companies.rs`, `agents/companies/founding.rs`.

**Interfaces, produced:** `struct ShareOffer { price: i64, founders: Vec<i64>, funds: Vec<(i32, i64)> }` and `fn plan_offer(world, services, cost: i64, founders: &[Founder], nation: i32) -> Option<ShareOffer>;` (pure; `None` when not every share finds a buyer or the founders have too few).

- Step 6 of the year, when 3 to 5 founded nothing. Search sum: `min(spare + funds' coins that buy now, spare * 1000 / founders_part_permille)`, less the family's stake where there is none.
- Price: cost over `company.shares`, rounded up. Founders: whole shares by `spare`, each at most what it can pay. Funds: coins as `sell_to_funds` counts them (`agents/private_banks/shares.rs:484`), most coins first, ties by lowest bank id; `fund_waits` as there.
- Only a complete offer is carried out, by `carry_out` with shares in place of stakes. Rounding leaves its coins on the row.
- Habit: the founder with most shares, if a family.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn with_one_coin_too_few_in_the_funds_nothing_happens()         // no share, no row, no coin
#[test] fn the_founders_need_their_part_in_whole_shares()               // 500 shares: 150; 1000 shares, five with 30,450 at 508: 295, no founding
#[test] fn the_coins_too_many_are_the_first_cash_of_the_company()
#[test] fn a_guild_that_can_pay_comes_before_the_market()               // written by whichever of E and F is built second
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `company_founding`, `private_banks_ownership`. **Step 5:** commit "Found companies by offering shares".

### Task CF26: Later capital (NC22)

**Files:** modify `agents/investment.rs` (`invest_for` 390-401), `agents/investment/companies.rs`, `agents/companies/shares.rs`. Tests in `tests/company_shares.rs`.

**Interfaces, produced:** `fn issue_for(world, services, company: i32, gap: i64) -> bool;`

At its own turn, when the best project pays back and coins and room do not reach: new shares for the gap at this week's price, rounded up, all or nothing, to the funds of its nation. Never while `keeps_out`, when `net_worth <= 0`, or when the price is below `share_value` (premium under 1). `ShareIssue` to the row, no profit; the project is carried out in the same call. No part is set aside for the player.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn no_issue_at_a_premium_of_600_permille()
#[test] fn an_issue_pays_for_the_project_in_the_same_week_or_does_not_happen()
#[test] fn no_issue_for_working_cash_or_while_behind()
#[test] fn an_issue_lowers_the_players_part_but_not_its_value()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `company_money`, `stock_market`. **Step 5:** commit "Let a joint-stock company raise capital for a project".

### Task CF27: Whole world with shares, texts of F

**Files:** modify `tests/company_world.rs` (a joint-stock company in each state in all four tests), `Docs/GDD/03_Decisions.md` (DEC-129, DEC-134, DEC-145 item 8 and the text of K4a at line 756), `Docs/GDD/02_Data_Formats.md` (section `agents.company_shares`), `Docs/GDD/systems/SYS_BANKING.md` and `Docs/GDD/systems/SYS_MARKETS.md` (company shares), `Docs/superpowers/specs/2026-12-20-unified-stock-market-design.md` and its `.ko.md` (U2).

- [ ] **Step 1:** extend the four tests; the run fails where a pass does not know the shares. **Step 2:** repair, then the texts. **Step 3:** the whole suite once, as before every join. **Step 4:** commit "Check joint-stock companies in the whole world".

## Handed to the balancing

The list of section 13 of the spec, unchanged. From this plan also: how often a facility's own toll debts are left at a seizure (C-f), and how many weeks a company waits for contracts after its stop (C-k).

## Where each rule is built

| Rule | Task |
|---|---|
| NC1 | CF3, CF18 |
| NC2 | CF2 |
| NC3 | CF2, CF17 |
| NC4 | CF10, CF18, CF21, CF25 |
| NC5 | CF17 |
| NC6 | CF18 |
| NC7 | CF18 |
| NC8 | CF18, CF25 |
| NC9 | CF8, CF23 |
| NC10 | CF7 |
| NC11 | CF5, CF12, CF13 |
| NC12 | CF2, CF16 |
| NC13 | CF5, CF15 |
| NC14 | CF16, CF24 |
| NC15 | CF3 |
| NC16 | CF18 |
| NC17 | CF6, CF24 |
| NC18 | CF2, CF12, CF13 |
| NC19 | CF2, CF18 |
| NC20 | CF18, CF21, CF25 |
| NC21 | CF25 |
| NC22 | CF23, CF24, CF26 |
| NC24 | CF9 |
| NC25 | CF11 |
| NC26 | CF14 |
| NC27 | CF19 |
| NC28 | CF21 |
| NC29 | CF22 |
| NC30 | CF3, CF5 |
| NC31 | CF5, CF12, CF15 |
| NC32 | CF4 |

NC23 is cut in the spec.

| "For the plan" (section 13) | Settled in |
|---|---|
| `service_bonds` never ends | C-c, CF3 |
| A test for "behind" | C-a, CF3 |
| Cost of a consolidation | C-n, CF11 |
| `refill_as_paid_issue` refuses late | CF11 |
| Kinds of NC32, payments after the statistics | C-g, C-h, CF4 |
| NC31 needs its own call | C-d, CF5 |
| Bonds redeemed early | C-e, C-t, CF5 |
| `take_over` outside the bank's work | C-o, CF11 |
| Early return of the investment | C-u, CF17 |
| Tax debt without a ledger entry | C-p, CF9 |
| Open quarter at the end | C-r, CF13, CF15 |
| Release mark, cause, severance | C-z, CF5 |
| Bond rows of households | C-s, CF14 |
| Goods in another currency | CF14 |
| Places that name `KIND_COMPANY`, saves with kind 12 | CF2, CF3 |
| Open point 11 | C-v, C-w, CF14 |

## Open for the lead

**1. Answered by the lead (12-30).** The answers hold where the spec's sentence differs (section 16 of the spec).

| # | Point | Shown by | Answer |
|---|---|---|---|
| 1 | Goods the row sells into another currency: the seller pays the exchange fee as a record of its own, `FxFee`, which NC32 does not name | `economy/settlement/exchange.rs:383`, `economy/pricing/foreign.rs:439, 504` | what a sale of the row's own goods withholds from its price includes the exchange fee of that sale, beside commission, storage owed on that shelf and the tax the sale books; the same holds for the fee on a payment it receives from abroad, which the recipient pays (`agents/contract_system/payment.rs:81`) (CF4, CF12, CF14) |
| 2 | A waiting facility may buy an input that its own company has on the shelf. NC32 allows inputs to a facility but nothing from a facility to the row | NC32, "between the two"; `Purchase` names no shelf | `Purchase` from the facility to the row is allowed, at the market's price like every purchase: it is an exchange for goods, not a payout (CF4, CF12) |
| 3 | Guild dues of a waiting facility are in neither list | `agents/regional_guilds/books.rs:222` | C-m stands: none from a facility of a bankrupt company, and no debt (CF3) |
| 4 | NC25 calls a facility's debts debts of the company, but a toll owed in the facility's name is paid only from the facility | `agents/intermediation/arrears.rs:190` | C-f stands: such tolls do not make the company "behind"; they pass to it at the seizure (CF5, CF12) |

**2. Corrections the spec needs.**

- The kind must be saved (C-b): "written as `StakeForm` and the liabilities" does not keep it for life once a limited stake is inherited.
- `StakeForm::Traded` exists already (NC2 says it is added).
- The fault in the dividend sum that section 4 and NC9 mention is repaired: `agents/production/upkeep.rs` `pay_holders` 286, `pass_on_dividends` 389.
- `has_open_commitments` does not see open contracts (NC11, step 3; C-k).
- The table of NC30 lacks permanent closing and guild dues (C-l, C-m).
- NC24, luxury tax: checked, no rule (C-i). Open point 12 (b): settled, the vault rule stays (C-j).
- `03_Decisions.md` line 712 for K4a is now line 756.
- Lines that moved, in `agents/`: `bank_npc.rs` `service_npc_into` 208; `local_rule.rs` `held_back` 290, `earner` 346; `policy_system.rs` 238, 277, 308; `subsidies.rs` `open_producer` 343, `existing_producer` 428; `regional_guilds.rs` 22, 33, 108, 133; `intermediation/tax/weekly.rs` 425, 486; `intermediation/hiring.rs` 400; `merchants/exits/estate.rs` `inherit_goods` 610, `end_idle` 837; `nobles.rs` `collect_tax` 210; `income_tax.rs` `pay` 447; `credit/secured.rs` 789.

**3. Not checked.** Nothing was built or run. The data files and `engine/fes-data/tests` were not in the checkout, so the name of the config test in CF1 must be looked up. No event handler that pays after `finish:stats` was found, by search only.
