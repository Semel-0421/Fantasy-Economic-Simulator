# NPCs found companies, alone or together (design)

**Built right before the balance patch stage, and not before (lead 12-30, told to the user).**

Date: 2026-12-30. Status: **approved by the user on 2026-12-30**, as it stands after the fourth review. With the approval the points marked [Draft] stand as written, among them the exception to DEC-145 item 8 (section 14, point 13 (a)). Korean copy: `2026-12-30-npc-company-founding-design.ko.md`. Plan: `Docs/superpowers/plans/2026-12-30-npc-company-founding.md`. Revised the same day, and repaired four times after adversarial reviews.

It adds to three approved designs: `2026-12-23-merchant-exits-design.md` ("the exits design"), `2026-12-27-participant-dispositions-design.md` ("the dispositions design") and `2026-12-27-regional-guilds-opinion-hedge-design.md` ("the guilds design"). It is built after the plans of the last two.

Marks: **[User date]** the user said it. **[Lead 12-30]** the lead decided it; it stands unless the user corrects it. **[Lead 12-30, after review]** the lead's call on a finding of those reviews. **[Draft]** proposed here, and the user may want a say. **[Call]** a technical choice made here. Every number is a placeholder in a data file. Code was read at `ab8328d1`; the revision adds legal personality and four kinds of company. Nothing was built or run. Code paths are under `engine/fes-sim/src/`.

## 1. Goal

Today a town that could use a workshop gets one only if the single richest investor open to it can pay. NPC merchants, noble houses and families that have coins cannot join in. With this design one of them founds a company when it can pay alone, several put their coins together when none can. When the place is too poor, workshop owners of the same trade in the region join in, and when even that is not enough, shares are offered to the public.

The company is a person of its own. It owns its facilities, owes its debts, pays its taxes, and goes bankrupt by itself. There are four kinds. They differ in who answers for the debts and in whether the shares are traded. The founders own the company and live from its profit. No coin is created, and the state pays nothing for a founding.

## 2. Decisions

### 2.1 The user's

- **[User 12-30]** "npc의 회사 설립을 가능하게 하는 기획도 추가해."
- **[User 12-30]** "혼자 세울 수 있으면 세움, 하지만 여럿이 세우는 것도 가능함"
- **[User 12-30]** "회사 법인격 도입해서 고쳐" It was said after the lead had named three weak points of the draft: a noble house answered with its whole purse, a company kept its facilities after its bonds were written off, and a company row neither paid tax nor could go bankrupt.
- **[User 12-30]** "합명회사, 주식회사 등 회사 범위 자체는 넓혀, 판타지니까 굳이 중세식 회사만 안해도 돼. 길드가 회사로 넘어간 사례도 확인해서 적용해봐" Guilds: section 11.

### 2.2 The lead's

| # | [Lead 12-30] | Reason | Kept? |
|---|---|---|---|
| L1 | Only companies that own facilities (`KIND_COMPANY`). Trading companies and carriers stay under V10. | V10 is approved and says how those form. | yes |
| L2 | Founders and members: NPC merchants with coins of their own, the noble house of a place, the family business of a place. Not households, guilds, banks, funds, the wholesaler, the crown or state, or the player. | These three have a purse of their own and a seat in a place. Households take part in a joint-stock company, through the funds (NC22). The player founds nothing, but can hold its shares. | yes, widened by the user |
| L3 | At the yearly investment: the existing owner builds as today, else one founder who can pay alone, else several together. A founder that has a company invests through it. | The user's order, with no new event in the year. | yes, but it needs NC4 |
| L4 | Capital is only coins the founders hold above a reserve. No charter, no fee for the founding itself. The company pays what any builder pays. | No money is created. Ordinary partnerships of 1450-1800 needed no charter; charters went with monopolies. | yes, except guild "admission", which does not exist (NC16) |
| L5 | After the founding it is an ordinary company, but a legal person (L12). Profit goes to its owners by stake or share, not to households. | The founders carried the risk. | yes; the rules for tax, bankruptcy and closing are new (NC24, NC11, NC13) |
| L6 | Liability follows the kind of company (NC19). Who is unlimited pays only what is left after the company's own property. | The user widened the kinds. This also answers who is liable. | replaced; it was "unlimited for all" |
| L7 | Its type comes from the founder with the largest stake, fixed for life. | T1 and C2 of the dispositions design. | in part (NC8) |
| L8 | The player is no member. Views show foundings, members and stakes; screens are not part. | Kept small. | yes |
| L9 | Companies of the opening world stay as they are: no owner, payout to households. | Giving them owners would hand out wealth nobody paid for. | yes; open point |
| L10 | All four kinds are in. Later capital comes only by new shares (NC22). New members of a closed company, leaving and selling a stake are out (section 3). | The user widened the kinds; the rest is not needed for them. | changed |
| L11 | Built with the other plans of the last stage, after the dispositions and the guilds plans. | It uses both. | yes |
| L12 | A founded company is a legal person: it owns, owes, is taxed and ends by itself. Its creditors are paid from its property, a member's creditors reach only the stake. | The user's word of 12-30. | yes, with two limits (NC18) |
| L13 | Bankruptcy replaces the write-off of bonds. | "Bankruptcy ends the debts", "Proceeds and assets go to the creditors" (exits design, user 12-23). | yes (NC11) |
| L14 | Only founded companies. | Section 14, no. 3. | yes |
| L15 | Four kinds, told apart by liability and by the form of the stake. None is tied to an era or a charter. | The two attributes of the exits design are enough, and it is fantasy. | yes (NC19) |
| L16 | Guilds: the craft guild's members may found a company together (NC28). The guild itself pays nothing, is no member and is not turned into a company. | What the historical cases show (11.2). | yes; the wish for a conversion is open (14, no. 9) |

### 2.3 Standing decisions this rests on

- Exits design, line 26 **[User 12-23]**: "The coins a member puts in are its stake, and the company's profit is paid out by stake"; unlimited liability "stays, for the company's debts only, in a stated order, and is booked to the stake. Only the general partnership is built now." Section 5.2 (line 84): "Both attributes are saved now, so the other kinds need no new fields", and "`share_capital` is not reused for the partners", but the joint-stock company "fits it: a new issuer kind there, paid through `pay_share_holder`". Line 27: "Bankruptcy ends the debts." Line 31: only NPC parties (D5).
- **Amended by the user on 12-30:** "Only the general partnership is built now" and the column "When" of the table of kinds in 5.2, which sent the other kinds to the manor design, the era research and a design of their own. The two attributes stay. For trading companies and carriers nothing changes.
- V10, `plans/2026-12-11-intermediation-and-transport.md` line 53: "After opening, a new company forms in two ways", self buy-out and spin-off. It is about the companies of merchants. Not changed.
- Dispositions design: C2 (line 86) "Fixed for the life of the row", C6 (line 90) no rule creates or destroys a coin, T1 (line 234) "The style comes from the founder", O1 (line 227) "No new byte: the aid habit says it", I2 (line 103) the order in which a house uses its purse, W4 (line 198).
- Guilds design: CG1, CG2, CG5, CG6 (lines 98-103), and the non-goal in line 47, "Guilds that block new workshops".
- DEC-152 (`Docs/GDD/03_Decisions.md` line 426) and the stock market design, U6 and U9: "The state lends nothing on assets"; "Credit creates no money." DEC-129 (line 704): a facility's group may let others hold at most 490 of 1000 shares. DEC-134 (line 647): groups list or buy back shares of their facilities by the premium. Stock market design M1: shares stay booked in the nation of the issuer; M5: NPC buy only on their own continent. DEC-080 (line 1081): who invests in a town.
- **An exception to a confirmed rule [Draft], for the user:** DEC-145, item 8 (line 494, also line 712), says that in every paid issue the player, if a holder, has the first refusal (K4a). A joint-stock company that issues shares for a project does not give it (NC22). Reason: the right runs until the next turn, and the project needs its coins in the same week. The issue is only allowed at a price that costs no holder value.
- DEC-087 (line 1030): the state grants coins to groups with strategic facilities. It stays as it is for founded companies (NC15).

## 3. Not in this package

| Left out | Owner |
|---|---|
| New members of a closed company, leaving at will, sale of a closed stake | none yet |
| A closed company that becomes a joint-stock company (NC23 of the earlier versions) | none; cut **[Lead 12-30, after review]**. Two reviews found it broken, and it needs more rules than it is worth. A closed company that lacks coins waits. |
| Manor contracts and patronage, which are a partnership between lord and tenant, not a firm | seasons, manor and patronage design (stage 3, a draft) |
| Short sales of company shares, buying back own shares | none yet (NC22) |
| Trading companies and carriers | V10 |
| Legal personality for all other companies | the balancing, with figures (14, no. 3) |
| Player as founder or closed member, screens | a later client task |

## 4. What the code does today

- **Investment.** Once a year `invest_at` (`agents/investment.rs:309`) asks one group per town, the richest among the town's family and the companies and state enterprise of the nation (`richest_at`, 713). It carries out up to `investment_projects_per_node` (2) projects and stops at the first it cannot. Then each family improves what it holds there.
- **A company has no owner.** `pass_on_dividends` (`agents/production/upkeep.rs:381`) gives `groups.payout_permille` of what a company received to the households of its node. The rest stays with it. **A fault of today's code:** the part is taken from the gross sum. `upkeep.rs:115-119` adds the whole dividend of a facility to `group_dividend`, `pay_holders` (295-335) then pays outside holders from the group's coins, and `pass_on_dividends` still counts the whole. With 49% outside, 100 paid out leave the company 51, of which it passes on 50. This holds for every company; NC9 avoids it for founded ones, and the lead passes the rest on.
- **Company tax** is paid by each facility on its own profit (`agents/income_tax.rs`). The company row pays none. The tax is cut to the coins the facility has (`pay`, line 446); the rest is lost to the state. A group that hires merchants itself is instead taxed as a whole, every quarter (V39, `agents/intermediation/tax/scope.rs`).
- **Only a facility goes bankrupt** (`agents/production/bankruptcy.rs`). A company whose bonds are `company_default_weeks` behind has them written off and goes on (`agents/credit_system.rs:498-509, 555`). So the lenders lose and the company keeps everything. Nothing ever closes it. `KIND_CLOSED_COMPANY` is used for trading companies and carriers only.
- **The partnership book cannot hold these stakes.** `agents/intermediation/partnership/records.rs` keys a stake by merchant row: no house or family fits, and a merchant who is a partner in a trading company has no second place.
- **A company of the opening world starts with 2,000,000 and must keep that much** before it helps a facility (`group_start_cash`, `credit_system.rs:620`). A small new company would never get there.
- **A company already helps a facility that cannot pay its wages**, with all its coins and no reserve held back (`refill_as_paid_issue`, `agents/share_capital/companies.rs:905`). It does so only when the facility has no bank loan (`take_over`, `bankruptcy.rs:124`). A loan that is overdue too long leads to seizure without asking the company's coins (`agents/bank_npc.rs:251-267`).
- **The sale of a seized facility already gives the rest back.** Seized without a loan, it is sold by its nation's bank (`seize_facility_in`, `bankruptcy.rs:201`). From the price the loan is repaid first, then holders of its shares get their part, and the company's part goes to its row (`distribute_auction_proceeds`, `agents/bank_system.rs:557`; `write_off_facility`, `share_capital/write_off.rs:50`). If nobody can pay, the auction stays open and its reserve sinks to a floor (300 of 1000 of the first one).
- **Shares** exist for facilities, ventures and banks (`ShareIssuer`, `share_capital.rs:25`). New ones are bought only by the investment funds of the issuer's nation (`share_buyers`, `private_banks/types.rs:98`), in which households, houses and the crown hold units, and by a player who already holds some. Bank shares have a table of their own with holder ids, a price from the books, an issue, a dividend and commands for the player (`private_banks/shares.rs`). That is the pattern for company shares.
- **All companies pay the same interest** (70 of 1000 a year). A place for a spread by issuer exists and is 0 for companies (`BondRate`, `credit_system.rs:293-310`). How much they may borrow is a share of what their facilities are worth (`company_room`, `bond_desk.rs:694`).
- **State help can go to any company.** When the state pays for a missing workshop, `open_producer` (`agents/subsidies.rs:357-409`) gives it to the first NPC group in the nation that already has one of that type (`existing_producer`, 425-436), whoever owns it.
- **Spare coins go into national custody.** Every group entrusts coins above its reserve, and takes all of them out the week after it may no longer do so (`entrusts_at`, `move_custody`, `take_out`, `economy/national_credibility.rs:30, 182, 162`). "May" is the test of who may buy (`group_buys`, `agents/bond_desk.rs:63`), which asks `GroupTable::blocks_new_business` (`agents/groups.rs:133`). Term deposits use the same test and come back at their date.

## 5. The company, its kinds and its book

- **NC1 [Call] An ordinary row.** A founded company is one new `KIND_COMPANY` group: category -1, cash 0, not the player's, seated **at the place where it was founded**, not at the nation's node. The player's company already has such a seat. Some maps have places of their own at the nation's node (`!nodes.absorbed()`, `agents/places.rs:21`); on the others the capital is a city with its own node. Where it can be, a company founded there would sit where `richest_at` (`investment.rs:726`) and the search for an association (NC15) look, and would invest in every town of the nation. So both pass over companies in the book, on every map.
- **NC18 [User 12-30, form Lead] A person of its own.** A founded company owns its facilities, coins, goods and securities, and owes its debts. Members own stakes, not things of the company.
  - Its creditors are paid from its property. Only then, and only where the kind says so, from members (NC11). A member's creditors reach the stake and what is paid on it (NC14), never the company.
  - **Two limits.** Outside holders of a facility's shares (DEC-129) get their part of its sale before the company's lenders, because they own part of that facility, not of the company. And a loan on one facility is owed from that facility: what its sale does not cover is the lender's loss, as today.
- **NC19 [Lead 12-30] The four kinds.**

  | Kind | Who answers for its debts | Stake | Owners are booked in |
  |---|---|---|---|
  | General partnership (합명회사) | all members, without limit | closed | member book |
  | Limited partnership (합자회사) | merchants and families without limit; the house only with its stake | closed | member book |
  | Limited company (유한회사) | nobody beyond the stake | closed | member book |
  | Joint-stock company (주식회사) | nobody beyond the shares | traded | table of company shares |

  All four are legal persons. All other rules hold for each of them.
- **NC2 [Call] The book.** One new saved component, `agents.company_members`, version 1. Per company: its kind (written as `StakeForm`, which gets a second value `Traded`, and the liabilities of the members), its state and the week that state began (NC30), a mark that it is behind on a debt (NC11), and a list of members in joining order. Per member: holder (an `Account`: `Merchant`, `Noble` or `Group`), `stake`, `base` and `Liability`. `Liability` has both values already; `saved_record!` and `split` are taken from the partnership code. Amounts are in the coins of the company's continent. `stake` is what the member put in. `base` is the part by which losses are shared. Both are equal here, because no call raises a stake any more; both are kept so that the rules of the exits design (S and S0) fit without change.
  - For a joint-stock company the entry has no members. Its owners are in the share table (NC22).
  - A company without an entry has no owner and works as today. "Founded company" below means one with an entry.
  - The entry stays as long as the company lives, also if no member is left (NC14). While open it then pays the households of its place, as a company without an owner does.
  - On load it is refused if the company is not of `KIND_COMPANY` (open) or `KIND_STOPPED_COMPANY` (winding up or bankrupt), a holder does not exist, a holder is itself a founded company, a holder appears twice in one company, a stake or base is negative, or the shares of a joint-stock company do not add up to its count.
  - A save from before this section does not load, as with every such change (dispositions design 7.14).
- **NC3 [Draft] One company at a time.** A purse that has a stake or founder's shares in a founded company founds and joins no other until that one has closed. This is how L3's "invests through it" works, and it keeps the number of open companies below the number of purses.
- **NC30 [Lead 12-30, after review] One saved state.** A founded company is *open*, *winding up* (NC13) or *bankrupt* (NC11). The book holds the state and the week in which it stopped. It goes one way only, and a company that goes bankrupt while winding up keeps that week.
  - **One new kind does most of it.** A company that stops becomes `KIND_STOPPED_COMPANY` (12, the next free number), and `blocks_new_business` gets that kind. Investing, buying bonds, deposits, custody, new loans, lobbying, method review, buying back shares and hiring ask that function already. `company_is_open` reads the kind of the row. It never reads the facility table, so a weekly pass stays one step per group.
  - **What each pass does.** This is the list of the cases known today. The guarantee is NC32.

    | Pass | Open | Winding up | Bankrupt |
    |---|---|---|---|
    | Bond service and interest (`service_bonds`, `credit_system.rs:493`) | as today | as today | skipped, no interest; own test |
    | Write-off of bonds (`default_company`) | never; NC31 takes its place | the same | the same |
    | Weekly arrears (`collect_due`; left to the order of payment by `paid_by_rank`, `intermediation/arrears.rs:413`) | as today | as today | skipped; own test |
    | Interest on late debts (`grow_late_debts`, `intermediation/interest.rs:93`) | as today | as today | none, so that all claims stay in proportion; own test |
    | Wages of merchants it hired (`run_payroll`, `intermediation/hiring.rs:419`) | as today | as today | not paid; a week worked is a debt of rank 1; own test |
    | Company tax in advance (`prepay`, `intermediation/tax/weekly.rs:392`) | as today | as today | none; own test |
    | Quarterly tax (`settle_continuing_companies`, `ExitAction::FacilityReturn`; both pass `rank_tax = false`) | as today | as today | `rank_tax = true`: the tax is a debt of rank 1 and is not paid |
    | Yearly tax of its facilities (NC24) | facility, then company | no facility left | not paid; the whole of each part is a debt of rank 1 |
    | Dividend of its facilities, to the company and to outside holders (the test before `pay_dividend`, `production/upkeep.rs:167`; `pay_holders`, 295) | as today | no facility left | none at all until NC11, step 3: the coins stay in the facility, because its lender and its outside holders come first; own test |
    | Seizure of a facility (`go_bankrupt`, `production/bankruptcy.rs:77`; the end of `service_npc_into`, `bank_npc.rs:254-267`) | as today, after the rescue (NC25) | no facility left | both pass it over; only NC11, step 3, seizes it. What it pays on its own loan goes on |
    | Set-off of an overdue facility loan against its custody (`set_off_claim`, `bank_npc.rs:272`) | after the rescue (NC25) | nothing left to take | never; own test. That lender has the facility's coins and price (NC18) |
    | Lobbying, method review, new bonds, investing | as today | no | no |
    | Its vote on policy, and that of its facilities and hired merchants (`owner_speaks`, `gather_merchants`, `gather_groups`, `policy_system.rs:235, 274, 305`) | as today | no; the first two get their own test, the third the new kind in its list | the same |
    | Trade in its own shares (NC22) | as today | none, by anyone | the same |
    | Listing facility shares and buying them back with its coins (`groups_trade`) | as today | no; listing needs its own test | no |
    | Buying facility shares that a player or fund sells (`ShareBuyers::of`, `asset_prices.rs:317`) | as today | no; households may take them all; own test | the same |
    | Buying back with the facility's coins at the quarter's end (`buy_back_facilities`, `companies.rs:849`) | as today | no; own test | no; own test |
    | New loans on goods for its facilities and hired merchants (`finance_consignments`, `cash_short_consignors`, `credit/secured.rs:787`) | as today | no; own test | no; own test |
    | National custody | as today | all taken out in the week it stops | the same |
    | Term deposits | as today | none new; old ones come at their date | the same |
    | Help for facilities (`tops_up`, `take_over`, NC25) | as today | no; own test | no; own test |
    | Payout to owners (NC9) | as today | no | no |
    | A whole workshop from the state (`existing_producer`) | never | never | never |
    | Strategic subsidy (`count_levels`, `strategic_subsidy.rs:94`) | as every owner (NC15) | no; own test | no; own test |

    "Own test" means the pass does not ask `blocks_new_business` today. `tops_up` matters most: the reserve of a stopped company is 0, so without the test it would hand its coins to its facilities.
  - **Custody and deposits: they come out when it stops.** **[Lead 12-30, after review]** Custody in the same step that sets the state, by `take_out` (`national_credibility.rs:162`). A week later would be too late: the bank's work (`LATE`), where `set_off_claim` stands, comes before `move_custody` (`LATE + 1`). Deposits come at their date. Neither the closing nor the final payment comes before both are 0, and the price (NC22) counts both.
  - **Merchants it hired** **[Lead 12-30, after review]**. In the same step each of them gets the mark that forces a release (`mark`, `intermediation/partnership/marks.rs:126`). The next quarter opening then releases them by the path that exists (`release_mandatory`, `release_row`, `intermediation/hiring/`): back to the group they came from, or to the family of their home. One on a trip is released after it. The final payment waits for this.
- **NC31 [Call] One weekly pass over the book.** **[Lead 12-30, after review]** It runs at the end of the week, in `finish_turn` (`pipeline.rs`): right after the late debts of that week were collected (`finish:operating_arrears`), and before the surplus levy and the closing of the books and statistics, which so see its payments. So a company that could pay has paid before it is judged. And "behind" is known before the first pass of the next week can lock its coins up. It reads the facility table once (working facilities of each company), the open debts once and the bond rows once (how long the oldest is behind). Then, for each company in the book, lowest id first:
  1. Open: behind on anything? The mark is set or taken away (NC11).
  2. Open and behind for `company_default_weeks`? It is bankrupt (NC11).
  3. Open and without a working facility? It is winding up (NC13).
  4. Winding up, and nothing left to sell or at its limit? If its coins cover all it owes, it pays all and closes (NC13). If not, it is bankrupt (NC11).
  5. Bankrupt: each facility whose contracts have ended is seized and put up now (NC11, step 3). If everything is ready or the limit is reached, it pays (NC11, step 5).

  One company can take several of these steps in the same week.
- **NC32 [Lead 12-30, after review] The freeze.** From the step that makes a company bankrupt until its final payment, no coin leaves its row or its facilities, except by the steps of NC11 and by what a facility that still works needs. The table of NC30 lists the passes known to break this. This rule also covers those nobody named.
  - **What may be paid.** From the row: only what a sale of its own goods (NC11, step 4) withholds from the price of that sale, which is the market's commission, the storage owed on that shelf and a tax the sale books **[Lead 12-30, after review]**. Any other freight, penalty or fee that falls due on the row is a debt of rank 1. From a facility of its (`OWNER_NPC`): wages, inputs, rent, upkeep, storage, freight, tolls, sales charges, a mine's fee, what its contracts ask for, and interest and repayment of its own loan. Between the two **[Lead 12-30, after review]**: nothing from the row to a facility, and from a facility to the row only in NC11, step 3. Everything else is forbidden, also a kind of payment that is added later: the list names what is allowed.
  - **How it is held.** Every payment leaves a `Record` with payer and kind in the week's journal. Under the `testing` feature one function reads these records and stops the program at a payer that is frozen and a kind that is not allowed. It is called twice: as the first thing in NC31, over the week so far; and just before the statistics close the week (`finish:stats`), over what came after NC31. So the payments of NC31 itself need no exception. Every test and every long run built with that feature then checks each pass; the game itself pays nothing for it.
  - **Why not inside `transfer`** (`stats/journal.rs:1011`). It is not the only way: `transfer_buffered` (516) moves coins for the jobs that run in parallel and has no world, so it cannot ask what state the payer is in. Both write the same record.
  - **Why not an account that no pass reads.** It would be a real barrier, but only for the row. The facilities must keep their coins to work, so the guards on them stay. It also needs a new account in the balances, statistics, saves and price.
  - **What it does not see:** coins set aside without a record (`reserve_order_cash`, 996). Today that is done for bids at auctions, orders of the player and the opening, and a stopped company makes none of these. And it finds a fault only in a run in which it happens.

## 6. The founding and the kind

- **NC4 [Lead 12-30, form Draft] Place in the year.** `invest_at` runs in this order for a place. All steps together carry out at most `investment_projects_per_node` new projects, the family step excepted, which keeps its own count.
  1. The town's investor, as today.
  2. Each open founded company seated here, lowest id first: `invest_for(company, place, Scope::Town)` until it fails or the places are used up. It borrows within the limit every group has. Without this step a founded company would never invest again, because only the richest is asked. This widens DEC-080. A closed company that falls short here waits for the next year.
  3. One founder alone (NC6).
  4. Several together (NC7).
  5. Members of a craft guild together (NC28).
  6. By offering shares (NC21).
  7. The families improve what they hold, as today.

  So the circle widens only as far as needed: one purse, the place, the guild's region, the market. Steps 3 to 6 make **at most one founding per place and year**.
- **NC5 [Lead 12-30, limits Draft] Who can found, and with how much.** Only purses seated at the place itself; NC28 alone also asks families of other places. `spare` is what each could put in:

  | Candidate | Condition | `spare` |
  |---|---|---|
  | Merchant | home is the place; NPC; on its own account (`on_own_account`); not dormant; owes nothing overdue | cash + its free coins in the vault of a trade bank − `company.merchant_keep_permille` of its `capital_start` − all it owes on loans, bills and own debts |
  | Noble house | the house of the place (`NobleState::houses`), never a royal one | cash − its keep − what it has set aside for works, this year's part included (`held_back`, `local_rule.rs:277`) |
  | Family | the `KIND_PRIVATE_ENTERPRISE` of the place (`family_at_node`), not the player's | cash − its start cash |

  Out are those with a stake already (NC3) and those with `spare` below `company.least_stake`. Order: largest `spare` first; on a tie merchant, house, family; then the lowest id. The order uses no thread and no map order.
  - **The vault** **[Lead 12-30, after review]**. By MH2 of the guilds design (8.7, built before this) a merchant leaves in the vault what a trip does not need. Without it hardly any merchant would have `spare`. At the founding the stake is taken from the cash first, the rest out of the vault, whether or not the place has a branch: like every coin of a founding it moves by account.
  - **The house** **[Lead 12-30, after review]**. By I2 its works come before a company. But today it sets coins aside for them only at `LATE + 31` (`local_rule.rs:48-55`), after the investment at `LATE + 21`. So the sum has to be fixed earlier.
    - **What moves:** in the New Year week, `farm::open_built`, `farm::give_up_waiting` and `works::year` run at the start of the investment pass, before the first place. The reviews of toll and relief, and all other weeks, stay where they are. `works::year` reads nothing that those two reviews write.
    - The house already has its taxes (`LATE + 15`) and aid (`LATE + 16`) by then, and its sum is worked out from all it has above the keep. A stake can no longer lower it. An improver so keeps 800 of 1000 for its works.
    - The sum in the book already contains what was set aside before, so it is taken off once.
- **NC6 [User 12-30] Alone.** The first candidate looks for the best new facility that costs no more than its `spare`, by the tests the town's investor uses: plot, seed, mining right, method known, payback within `investment.payback_years`, the cap of facilities per node (DEC-139). If there is one, it founds alone. If the first cannot, no other can, so only the first is asked.
- **NC7 [User 12-30, form Draft] Together.** Otherwise the first two candidates are taken with the sum of their `spare`, then the first three, up to `company.members_max`. The first number that can pay for a facility founds it.
  - To save time the largest sum is tried once, before NC6. If it finds nothing, NC6 and NC7 are skipped, and NC28 and then NC21 are tried.
  - Each stake is its part of the full cost by `spare` (`split`). Since one member fewer could not pay, even the smallest member gives more than half of its `spare`.
  - **A family is in practice only a partner.** If it could pay alone it would already have been the town's investor, or have lost to a richer one that built.
- **What "costs" means in NC6 and NC7.** The whole sum of `founding_cost`: building, start cash of the facility, plot, first seed, machines and right, and the stake of the town's family where the place has none. Where the place has no family, the family's stake is taken off the coins before the search. No bond is sold for a founding.
- **How it is carried out.** The search is `weigh_new_facilities` with group id -1 (`Founder::Group(-1)`, "an owner without one"). It is not `best_project`, which would also offer extensions of facilities that have no group. Its test whether the place is full (facilities there plus planned land projects) is made in the same way first. When a project is found: work out `founding_cost` again; if it is above the sum of `spare`, nothing happens. Else take vault coins out, add the row, move each stake to it (`TransferKind::ShareIssue`), write the book, call `record_founding` and `found_facility`, and publish `CompanyFounded`. The stakes add up to the cost exactly, so the company starts with 0 coins and its facility with its start cash. A stake is no loss: a merchant's tax window is moved by `move_merchant_capital(row, -stake)`, and a house's stake counts as saved, not as spent on living (`is_saved`, `economy/treasure.rs`).
- **NC20 [Draft] Which kind it becomes.** The founders and how the money came together decide:

  | Founding | Kind | Why |
  |---|---|---|
  | Several, merchants and family only | general partnership; if each of them alone would take the limited company, a limited company | they work and trade themselves; full trust from lenders. Several cautious founders should not get more liability than one |
  | Several, with the noble house | limited partnership; the house is limited, the others are not. If each of the others alone would take the limited company, a limited company | the noble as silent investor (exits design, 5.2) |
  | A house alone | limited company | its purse also feeds its household; it does not run a workshop |
  | A merchant alone | bold or normal: general partnership of one. Cautious: limited company | personality (`merchants/traits.rs`; bold is `AGGRESSIVE` there). The bold take more credit, the cautious protect the rest of their purse |
  | A family alone | customary habit: general partnership of one. Calculating or frugal: limited company | its aid habit, the only type it has (O1) |
  | Members of a craft guild, from several places | limited company | they live far apart and do not run the firm together, so none should answer for the others with all its coins |
  | None of these can pay | joint-stock company | NC21 |

  The two "if" clauses are **[Lead 12-30, after review]**. This is one table in the code. It also says which `Liability` each founder gets. The kind stays for life.
- **NC27 [Draft] What limited liability costs.** Lenders of a company in which nobody answers beyond the stake lend it less: bonds up to `credit.limited_debt_permille` (250) of its facilities' value, instead of `credit.company_debt_permille` (500). **[Lead 12-30, after review]** The full limit needs members who answer without limit and together hold at least `company.unlimited_part_permille` (250) of the stakes, by `base`; an estate or a member that answers for nothing does not count. So a house with 950 of 1000 and a small merchant gets the lower limit. The lever is `company_room` (`bond_desk.rs:694`), read through `CompanyRooms::room` (746). A company over its limit repays as agreed and sells no new bonds.
  - Not taken: dearer interest. The place for it exists (`BondRate`), but bond buyers do not look at the rate, so it would cost the company coins without making lenders careful. It can be added later.
- **NC21 [Draft] Founding by shares.** If the first `company.members_max` candidates cannot pay for anything together, and no guild can either (NC28), they look for the best new facility within a larger sum: their `spare` plus the coins of the nation's funds that buy shares now, but at most their `spare` divided by `company.founders_part_permille` (300). So founders always bring at least 300 of 1000.
  - The company has `company.shares` (1000) shares. The price is the cost over that number, rounded up; the few coins too many are the company's first cash. Founders subscribe whole shares by `spare`, as many as they can pay for. The funds take the rest, the one with most coins first, as with new bank shares (`sell_to_funds`, `private_banks/shares.rs:484`).
  - **[Lead 12-30, after review]** Rounding can cost the founders shares: five with 30,450 each and a price of 508 get 59 each, 295 in all. So the founders' whole shares are counted before anything moves; if `founder_shares * 1000` is less than `company.shares * founders_part_permille`, there is no founding.
  - **[Lead 12-30, after review]** Where the place has no family, the stake of one (`founding_cost`, `investment.rs:804-808`) is taken off the sum before the search and is part of the cost that the shares pay, as in NC6 and NC7.
  - **All or nothing, in the same week.** It is worked out first whether every share finds a buyer. If not, no coin moves, no row is made, and the place tries again next year. So no coins have to be kept in trust and sent back.
  - The rest is as in "How it is carried out" above.
- **NC8 [Draft] Type.** L7 meets O1: a `KIND_COMPANY` has no style byte. Its aid habit is its type, and `Dispositions` refuses a style on such a row (`types_of`, `agents/dispositions.rs`). So: when the member with the largest stake is a family, the company takes over that family's aid habit. Merchants and houses have none; then the habit is drawn by seed and row as today. It is fixed for life either way. On equal stakes the first in the order of NC5 counts. For a joint-stock company the founder with most shares counts; later trades do not change it.

## 7. Money and shares after the founding

- **NC9 [Lead 12-30, details Draft] From sale to member.** In this order:
  1. The shop withholds luxury tax at the sale.
  2. The facility pays goods, wages, upkeep and its own debts. Once a year company tax is due on its profit; what the facility cannot pay, the company does (NC24).
  3. What the facility has above its buffer goes to its shareholders: outside holders by their shares (DEC-129), the rest to the company. Only this rest counts as received **[Lead 12-30, after review]**. In a joint-stock company there are no outside holders at this step.
  4. Of what the company received it pays `groups.payout_permille` to its owners, in place of the households: to members by `stake` (`split`), to shareholders by share; what does not divide stays. Both are `TransferKind::Dividend`. It pays nothing while a debt is behind or tax is owed. **[Lead 12-30, after review]** Production pays out before the bonds are served in the same week. So the sum is exactly: the smaller of *the part of what it received net in step 3* and *its coins less this week's interest and instalment* (`weekly_accrual` and the instalment of `service_bond`), and never below 0.
  5. The rest stays with the company: first for its taxes and bonds, then for its facilities, then for new projects.
- **What the owner does with it.** **[Lead 12-30, after review]** The same for a member's part and for a dividend on company shares. `pay_share_holder` (`companies.rs:145-170`) only moves the coins, so for company shares held by a merchant or a family the function below follows it.
  - Merchant: own coins, not taxed again, since the facility has paid (`move_merchant_capital(row, +part)`). If it works for a trading company by then, they are also its own capital there (`credit_capital`, `merchants/exits/own_debts.rs`).
  - House: income, so it counts for the keep of next year (`earner`, `agents/local_rule.rs`, does this already for `Dividend`).
  - Family (`KIND_PRIVATE_ENTERPRISE`): passes `groups.payout_permille` of its part to the households of its node at once, as with its own dividends. **Only families do.** An estate passes on nothing, its coins belong to its creditors (NC14). Members cannot be founded companies (NC2), so this ends after one step.
- **NC24 [Lead 12-30, form Draft] The company is the taxpayer.** Two forms were compared:

  | Form | What changes | What the state receives |
  |---|---|---|
  | **(a) taken:** worked out per facility, owed by the company | the cut at the facility's coins (`income_tax.rs:446`) ends for founded companies: the company's coins pay the gap, and what is still missing becomes its debt, collected weekly by the pass that exists (`collect_arrears`) | somewhat more than today, because unpaid rests are no longer lost |
  | (b) one assessment on the whole company | it would join the quarterly regime of V39 from its founding: a loss in one facility and bond interest lower the tax | less than (a) in years with a losing facility or much debt; paid earlier, by week |

  (a) changes one function. (b) would book every sale and wage of the company in the tax ledger each week, which is heavy, and has not been tried for companies that only make goods. A founded company that hires merchants itself passes to (b) by the rule that exists.
  - **Who gets it** **[Lead 12-30, after review]**. The parts are worked out **once**, for the whole tax of the facility: royal house, city holder, village lord after the seat's relief, and the state (`tax_shares` and `share_at`, as `collect_tax` does, `agents/nobles.rs:208`; `allotted_tax_shares` where a state allotment is set). Then:
    1. In that order each part is paid from the facility's coins, as far as they go.
    2. In the same order what is missing of each part is paid from the company's coins.
    3. What is still missing of a part becomes one `Debt` of kind `Tax` to that receiver, for exactly that sum.

    `collect_tax` is not called twice: the second call would divide the rest anew, ask for the relief a lord has given up, and pay the first receivers twice. **[Lead 12-30, after review]** For a bankrupt company steps 1 and 2 are skipped: the whole of each part becomes a debt.
  - **The lord's income** **[Lead 12-30, after review]**. Arrears are paid as `CompanyTax` (`intermediation/tax/weekly.rs:207`), which `earner` (`local_rule.rs:338`) does not count. It gets that kind for payments that reach a house directly. The quarterly tax reaches houses as `CompanyTaxDistribution`, so nothing counts twice.
  - **Interest** **[Lead 12-30, after review]**. As on other tax debts today: `grow_late_debts`, weekly.
  - **Luxury tax** **[User 12-29]**. The luxury tax a shop withheld is deducted from company tax. In (a) this is so without a rule: the yearly profit is the change of the facility's coins (`facility_profit`, `income_tax.rs:68`), and the shop pays the seller only what is left. In (b) the books note it as a fee (`goods_rows`, `tax_books/postings.rs:488`). An order of households withholds it too (guild package E), by the same two ways. The plan checks this once more against the code of package E.
  - **Outside holders** of a facility keep dividends they got before the assessment; the company bears the whole gap. That is the price of (a), and is accepted.
- **NC10 [Call] What it keeps back.** Wherever `group_start_cash(kind)` is asked for a group's reserve (`credit_system.rs:620`, `bond_desk.rs:73`, `asset_markets.rs:672`, `eras/review.rs:195`, `economy/national_credibility.rs:133`), a founded company counts with the start cash of a family (100,000), not of an opening company. One function that takes the group row replaces these calls. A company that is behind on a debt or has stopped keeps nothing back (NC11, NC30).
- Borrowing, share listing and help for facilities stay as for every group: bonds up to the limit of NC27, with the lower limit of a company without enough liable members; at most 490 of 1000 shares of a facility to others (not for a joint-stock company, NC22). The lenders give coins they hold. The state gives none.
- **NC22 [Lead 12-30, form Draft] Shares of a joint-stock company.**
  - **Where.** `ShareIssuer` gets a fourth kind, `Company(group)`. Holdings are in a new table `agents.company_shares` (company, holder, count), built like the table of bank shares. Holder ids are those of `ShareTable`: funds, a nation's households, houses, groups, the player. Merchants have no id there yet and get one range, read by `holder_purse` (`agents/investing.rs:89`), because founders may be merchants.
  - **Who comes to hold them.** Founders; the funds of the company's nation, and through their units households, houses and the crown; households directly, when a fund sells for coins; the player. The player buys and sells at a bank branch of the continent as with bank shares (`BuyBankShare`, `SellBankShare`). **[Lead 12-30, after review]** An order to buy is filled from the households first and then from the funds, at the same price. It is refused only when it is larger than what both hold together; with bank shares it is refused above what the households hold. No screens.
  - **Only the nation's funds, not the continent's.** The price and the premium are the continent's, but new shares are booked and sold in the nation of the issuer (M1). To change that here would touch facilities and ventures too.
  - **Price.** Value of its facilities at their asking price, less their loans, plus its coins, securities, national custody and term deposits, less its bonds, unpaid interest and all other debts, over the shares; times the continent's premium. **[Lead 12-30, after review]** Never below `LEAST_SHARE_PRICE`, the floor of all shares (`asset_prices.rs:240-256`).
  - **A stopped company's shares are not traded** **[Lead 12-30, after review]**. From the stop, an order to buy or sell them is refused for everyone, the player included. Funds, households and estates neither buy nor sell them, and a holder who must sell passes them over. Else somebody could sell worthless shares to households at the lowest price before they are cancelled. The view shows no price but "not traded". In the books of a holder (value of a fund, the player's collateral) a share then counts with its value from the formula above, without premium and floor, and never below 0.
  - **Its facilities list no shares.** Who wants a part buys the company. `listing_room` is 0 and a paid issue is refused for them, by the test that already does this for a lord's farm (`is_lords_farm`, `companies.rs:95, 328`). DEC-134 therefore passes them over. DEC-129's limit of 490 does not apply to the company itself: nobody has to keep control, because founders do not direct it; its habit does.
  - **Later capital** **[Lead 12-30, after review]**. **Only for a project, never for working cash.** At its turn (NC4, step 2), when a project pays back and its coins and debt room are short, it issues new shares for the gap at the price of the week. A project is what `invest_for` can carry out: a new facility, an extension or a change of use (`investment.rs:414-432`).
    - All or nothing in one week, worked out first, as in NC21. No issue when the value before the premium is not above 0, while it is behind on a debt, or **while the price is below the value per share**, that is while the premium is under 1. So no present holder loses value, the player included.
    - The funds of its nation buy. **[Draft]** A player who holds shares has no first refusal. This departs from DEC-145 K4a (2.3): `issue_shares` (`private_banks/shares.rs:442`) sets a player's part aside until the next turn, and the project would then lack coins. The player's part of the company gets smaller, but not its value, and the player can buy at the bank.
    - The coins land on the company's row (`Account::Group`, `ShareIssue`), not in a facility. They are no profit. The project spends them the same week.
    - A joint-stock company that lacks working cash borrows within its room. If that does not do, NC25 and NC11 apply. So a losing workshop cannot live on the savings of households.
  - Not built: short sales (the limit of lent shares is 0) and buying back.
  - **Rules the table needs** **[Lead 12-30, after review]**:
    - Statements: a joint-stock company is public from its first day (`record_founding`, `stats/statement_history.rs:72`, opens with "not public"; `stats/disclosure.rs:95-120` gets company shares as a reason).
    - When an order needs shares of the funds, the fund with most shares of it sells first; on a tie the lowest bank id.
    - A holder that must sell sells bonds, then facility shares, then company shares (`sell_holdings`), each in the order of the table.
    - No regrouping, as with bank shares (`regroup`, `companies.rs:814`); the floor of the price is enough.
    - The value of the continent's market (`fundamentals`) counts only company shares that households hold, as for the other shares.
  - Other readers to extend: value of funds, the player's collateral and share income tax, the yearly report, statistics.

## 8. Debts and bankruptcy

- **NC25 [Draft] A facility is no person.** Its debts are debts of the company. Before an open company loses a facility for a debt of the facility, the company's coins pay, all of them if needed, with no reserve held back:
  - **Wages and running costs, no loan:** as today (section 4), with the test and the booking below **[Lead 12-30, after review]**. The *fund* here is what the facility lacks for its start cash.
  - **With a loan:** `take_over` no longer refuses. The *fund* is what the facility lacks for its start cash plus the loan's `due`, and the steps below follow. **[Lead 12-30, after review]** The facility's tax books go on: `take_over` calls `restart_facility` (`bankruptcy.rs:108-150`), which would drop the profit of the year so far. For a founded company it is not called, with or without a loan. So the fund must be booked as capital (step 3), or it would be taxed as profit.
  - **Loan overdue too long** **[Lead 12-30, after review]**. In `service_npc_into` (`bank_npc.rs:207-267`) the rescue stands after the test of the grace and **before `set_off_claim`** and the seizure. The names are those of the facility's own repayment there:
    1. Two sums, kept apart **[Lead 12-30, after review]**. *Fund* = `due` of the loan, plus what the facility's cash is below 0. *Cost* = what the remainders cost if consolidating the facility's shares is due, else 0; `Consolidation` (`companies.rs:934`) works it out before anything moves.
    2. If the company's coins do not cover *fund* and *cost* together, nothing moves and the function goes on as today. Only if they do is `refill_as_paid_issue` called, with *fund* alone: it regroups first, which takes *cost* from the company, and then pays *fund* into the facility.
    3. `move_facility_capital(f, +fund)`. The cost went to the holders of the remainders, not into the facility.
    4. `take_repayment` from the facility for `due`; its result is the payment.
    5. `repaid.add` with the payment, `move_facility_capital(f, −payment)`, `reduce_loan` with the payment. These are the same calls as after the facility's own payment. Fund and payment are booked as capital, in and out, so nothing of them is taxed as profit or lost to the tax.
    6. Balance 0: the row of the loan is removed. Else `due` is now 0 and `overdue_weeks` is set to 0. The function returns.

    So the coins cannot be spent on goods in between.
  - Each time it pays the whole gap or nothing. If it cannot, the lender takes the facility and sells it as today; the rest of the price goes to the company. Members are not asked. One facility lost does not make the company bankrupt.
  - The reserve of NC10 still holds for ordinary help (`top_up`).
- **NC11 [Lead 12-30, details Draft] Bankruptcy.** *(Until this revision NC11 was a call on the members before the default. It is dropped.)* The test is part of the weekly pass of NC31, at the end of the week. It replaces the write-off of today (`default_company`).
  1. **When** **[Lead 12-30, after review]**. Two steps, with nothing to work out:
     - **Behind.** From the first week in which a debt of an open company is behind: a bond (`behind_weeks` above 0), or a tax, wage, toll or other debt that is still open after the collection at the end of the week. It then keeps no reserve, its custody comes out at once, and it entrusts, deposits, buys, lobbies, invests, pays out and tops up nothing. So all its coins serve its debts, by the passes that exist. It may still rescue a facility (NC25), since that pays a debt too. When nothing is behind any more, all this ends.
     - **Bankrupt.** When one debt of an open company is `company_default_weeks` (26) behind (for a debt that is not a bond, counted from its `accrual_turn`), after that week's collection. Loans on a facility are not among them; there NC25 holds.

     A company that is winding up goes bankrupt only when its coins are below what it owes, once nothing is left to sell or at the limit (NC13).
  2. **It stops.** The book gets the state *bankrupt*, custody comes out in the same step, and NC30 says what every weekly pass then does. No creditor is paid before step 5, except from a thing in hand and its price (rank 0): the facility for its lender, the goods on a shelf for the keeper of the market. NC32 holds from here.
  3. **Sale of the facilities.** By the auction that exists, with no new estate: the row of the company is the estate. A facility with open contracts waits until it is free (`has_open_commitments`). NC31 asks each week and seizes it in the week it is free; no other pass does. For each **[Lead 12-30, after review]**:
     1. It leaves the board (`leave_board`), so coins set aside for its requests come back first. `seize_facility_in` does this too late, after the coins were counted, and they would go to the buyer.
     2. Its coins pay its loan, up to the whole balance, not only what is due.
     3. Only what is then left goes out as a last dividend by shares, to outside holders and the company.
     4. Its open debts for tolls and fees pass to the company, and `seize_facility_in` puts it up.

     Families and the player bid as at every auction. The buyer pays the price and the start cash, the lender with a pledge is repaid from the price, and the company's part arrives on its row.
  4. **Sale of the rest.** Goods on the shelf, bonds held by the resale that exists. Deposits come at their date. **[Lead 12-30, after review]** The keeper of the market takes its commission and the storage owed on that shelf from the price, as from every seller today (`economy/settlement/charges.rs:48-60`, booked with the seller as payer, `stats/journal.rs:1122`): it has the goods in hand, as the lender has the facility. Only the rest reaches the row.
  5. **Payment,** once, when nothing is left to sell, custody and deposits are 0 and no hired merchant is left, or at the limit of NC26. Nothing is paid before, so that no lender is better off by chance:

     | Rank | Who | From |
     |---|---|---|
     | 0 | the lender with a pledge, then outside holders of that facility | the coins and the price of that facility, already at the auction |
     | 0 | the keeper of a market, for its commission and the storage owed on the shelf | the price of the goods sold there, already at the sale |
     | 1 | wages, clients, taxes, tolls and fees, in the order of `rank_of` (exits design, 6.4) | the company's coins |
     | 2 | bonds, pro rata by face and unpaid interest (`split`, `pay_bond_holder`) | what is left |
     | 3 | owners | a surplus, as at a closing (NC13) |

  6. **Members come second.** Only if ranks 1 and 2 are not paid in full, members with `Liability::Unlimited` pay the gap: by `base`, each up to the coins that answer; what is then missing, from those with coins left, in the order of the book. They pay to the company (`ShareIssue`, with the tax window and savings rule of section 6), and it pays on in the same order. Limited members and shareholders pay nothing. They lose the stake or the shares.
  7. **The end.** What is still unpaid ends, booked as today's default (`BondDefaulted`, the default record, loss of the holders). Shares are cancelled. The entry goes, the row changes from `KIND_STOPPED_COMPANY` to `KIND_CLOSED_COMPANY`, and `CompanyBankrupt` is published.
- **NC26 [Draft; both states Lead 12-30, after review] The time limit.** Winding up and bankruptcy last at most `company.sale_years` (3) from the week in the book. What nobody took by then leaves the company by paths that exist, and the payment (NC11) or the closing (NC13) follows in the same week.
  - **A thing under a hold waits** **[Lead 12-30, after review]**. The limit does not apply to it: a facility with open contracts, goods that are reserved, pledged or with an agent, a hired merchant on a trip. A stopped company makes no new holds (NC30), so they run off, and the payment waits for the last one.
  - What goes, and where:

    | Left over | Where it goes |
    |---|---|
    | A facility at auction | **[Lead 12-30, after review]** It loses its group. A later price goes to the nation's bank that sells it, as for every facility without an owner. |
    | A facility still waiting for its contracts | **[Lead 12-30, after review]** It stays with the company. When it is free it is seized and auctioned like the others. If that is after the limit, it gets one auction (`auction_weeks`) and then loses its group. Without the seizure it would go on working for nobody. |
    | Goods on a shelf, free lots only | **[Lead 12-30, after review]** To the households of its place, by `MarketStore::free_lots` and `move_titled` (`economy/markets/lots/succession.rs:415, 431`), which take any owner. This is how the goods of a closed trading company pass on (`inherit_goods`, `merchants/exits/estate.rs:589`). Storage owed is a fee of rank 1; what is not paid ends with `close_market_fee_account`. `inherit_facility_title` is not used: its seller is always a facility, and it stops the program when a lot is held. |
    | Bonds, also those under `LEAST_BOND_PART` (100), which `sell_bonds` always skips (`private_banks/invest.rs:93-120`) | **[Lead 12-30, after review]** To the households of its place. A bond row with a holder id of 0 or more belongs to the households of that node, and `pay_bond_holder` (`credit_system.rs:429-456`) pays them. The row gets the new holder id **as a whole**, so unpaid interest and weeks behind go with it. `move_holding` is not used: it leaves the interest with the seller. |
    | Deposits and custody | Never left behind: these are coins. Only for them it waits longer, for a deposit in a failed bank until that bank's claims are settled. |

  Creditors and owners lose the left-over things. They were on sale for three years, so little is lost. **[Lead 12-30, after review]** A company that still owes at the limit of its winding up pays all of it and closes, if its coins do (NC13). If not, it is bankrupt and pays out at once; it gets no second three years.
- **Coins that answer** (unlimited members only):

  | Member | Answers | Never touched |
  |---|---|---|
  | Merchant on its own account | all coins of its row, and its free coins in the vault of a trade bank **[Call]**: else MH2 would empty this liability | escrow, goods, vehicle, goods of clients |
  | Merchant working for a trading company | the smaller of its own capital there (K* of the exits design) and the coins it has. **[Lead 12-30, after review]** What it pays is taken off that capital (`book_move`, `Purpose::Levy`, as for a levy in `labor_market.rs:155-160`), so its partners do not bear it | the capital its employer advanced |
  | Noble house | nothing: it is limited in every kind | all |
  | Family, as founder or NC28 member | the cash of its own row | the cash of its facilities, deposits, household money |
  | Family that got its stake by NC14 and was no member before **[Lead 12-30, after review]** | nothing: that stake is limited | all |
  | Estate (NC14) | nothing | all |

  Coins answer, things do not. That is milder than history, but it needs no forced sale.
- **No coin is lost.** Every step is a `transfer` between the row, the buyers, the creditors and the members. What ends in step 7 is a claim, not a coin.

## 9. Members and companies that end

- **NC12 [Draft] Nobody leaves.** Houses, families and merchant rows never disappear in this world, so a stake always has a holder. A new generation of a merchant keeps it. A merchant who becomes a partner or a hired hand elsewhere, or goes dormant, keeps it.
- **NC13 [Draft] A company closes.** No rule for this exists. New: a founded company with no working facility is **winding up**. **[Lead 12-30, after review]** A facility works for it when its `group` is the company, its `owner` is `OWNER_NPC` and its `level` is above 0. One at auction has the owner `OWNER_BANK` and does not count. The weekly pass (NC31) finds these companies, not a yearly one: else a company that lost its last workshop in January could still tie its coins up in deposits for a year. It then does not invest, buy or deposit, and it pays nothing out, but it serves its bonds and debts. Its deposits end at their date, bonds it holds are paid back or sold, and its goods are sold from the shelf.
  - The same pass looks at each company that is winding up. When it owns nothing but coins and has no hired merchant left, it pays what it still owes and closes (below). As long as anything else is left, also a facility of its at auction, it waits, at most until the limit of NC26. The members share the coins by the rule the exits design uses (`CompanyFigures::parts`): a surplus above all stakes by `stake`, a loss by `base`. A part below 0 counts as 0, and the others bear it by `base`. Shareholders get the coins by share, and the shares are cancelled. Without any member the coins go to the households of its place.
  - Paid as `Transfer`, so it is no income of a house, and with `move_merchant_capital(row, +part)`. **[Lead 12-30, after review]** A merchant who works for a trading company by then gets it as its own capital there (`credit_capital`, as in NC9). The same holds for rank 3 of NC11.
  - Its book entry is removed, its row becomes `KIND_CLOSED_COMPANY` and stays, `CompanyClosed` is published. Its members are free for a new founding.
  - **All debts at once** **[Lead 12-30, after review]**. Company bonds run for ten years (`company_bond_weeks`, 520) and are never paid back early today, so a sound company could not end within three. When nothing is left to sell, no custody, deposit or hired merchant is left, and its coins cover everything it owes, it pays all in that week: first the debts of rank 1, then every bond at its face with the interest run up (`pay_bond_holder`, `credit_system.rs:429`, which takes any part of the face). The bond rows go, and the company closes. If its coins are below that, it is bankrupt (NC11). Until then it serves bonds and debts as today.
- **NC14 [Draft] A bankrupt merchant.** Its stake or shares belong to its creditors, so they go to its estate (`KIND_MERCHANT_ESTATE`). Payouts are coins of the estate and go through the order of payment of the exits design (6.4), whole, with no part for households (NC9). An estate does not end while it holds a stake **or company shares** (one more condition in `end_idle`, `merchants/exits/estate.rs:815`) **[Lead 12-30, after review]**. Else later dividends would land on a row nobody visits.
  - When the claims are paid, or `company.estate_years` after the stake came in, the stake passes to the group that owns the merchant row (`agents.group`), **if that is a family** (`KIND_PRIVATE_ENTERPRISE`) **[Lead 12-30, after review]**. A merchant row can also belong to a company of the opening world (`groups.rs:230-254`), which would keep the payouts for itself; it gets no stake.
    - **Already a member:** `stake` and `base` are added to its own, and its liability stays. This is the common case of a family and its own merchant.
    - **Not a member before:** it enters the book with `Liability::Limited`. It did not choose to answer for this company.
    - **Passed over:** every other kind of group, the player's family, and a family with a stake in another founded company (NC3).
    - Then the other members take it by `stake`, except estates. If there is none, the entry stays without members, also in a bankruptcy. An open company then pays the households of its place, and keeps its own turn in the year.
  - Shares are easier than a stake: the estate sells them to the households at the price, as far as these offer coins each week, by the path the player's sale uses. Those of a stopped company it cannot sell (NC22); it keeps them until they are paid out or cancelled. **[Call]** Shares unsold when the claims are paid, or `company.estate_years` after they came in, go to the family that owns the merchant row, else to the households of the merchant's home. NC3 does not bar this, for they are not founder's shares.
  - **No estate** **[Lead 12-30, after review]**. A bankrupt merchant who leaves no unpaid claim, no goods and no debt owed to it gets no estate (`merchants/exits/liquidation.rs:106-114`). Then its stake or shares pass at once, by the same rules as when an estate's claims are paid.
  - An estate answers for nothing (section 8), also where the merchant was an unlimited member.
  - The merchant that starts again does not get it back, but may found anew.

## 10. Effects elsewhere

- **NC15 [Call] Users of `KIND_COMPANY` rows.**

  | Place | What happens |
  |---|---|
  | `agents/merchant_membership.rs` | An association is looked for at the nation's node. On a map where a place can sit there, a founded company could be found (NC1), so companies in the book are passed over. A test holds this: else its members' coins would support strangers. |
  | `agents/bond_desk.rs`, `agents/private_banks/term.rs`, `economy/national_credibility.rs` | Buys bonds, makes deposits and entrusts coins as any group, above the reserve of NC10, while it is open. |
  | `agents/dispositions.rs` | No style, as for all companies. |
  | `agents/policy_system.rs` | Lobbies by its habit (O1), in the nation of its seat. |
  | `agents/bank_system/auction_buyers.rs` | Not a buyer; only families are. Neither are the founders. |
  | All lists of who invests, buys, borrows or helps | **[Lead 12-30, after review]** A stopped company is passed over: by `blocks_new_business`, and by `company_is_open` where NC30 says "own test". Lists that ask for `KIND_COMPANY` by name are gone through once at the build. |
  | `agents/subsidies.rs:366, 425` | **[Lead 12-30, after review]** `existing_producer` passes over every company in the book, open or not. If no other group has such a workshop, the state stakes a new company as today; that one has no members. So the state gives no founded company a workshop. |
  | `agents/strategic_subsidy.rs` (DEC-087) | **[Lead 12-30, after review]** An open founded company gets it like every owner. It is no gift for a founding: it is a rule on the strategic facilities of all NPC owners, by their level, and leaving founded companies out would punish their form. `open_producer` is different, because it hands over a whole facility. A stopped company gets none. |
  | Statistics | The founding, new shares and what members pay in a bankruptcy are share issue, the payout is dividend. Houses and merchants appear as receivers. |

  **Growth.** Rows are never removed. At most one founding per place and year can add one, and a purse can found again only after its company has ended. Open companies are bounded by NC3. The passes over all groups grow with the rows, one step each, and NC31 adds one reading of three tables a week; the balancing counts them. If closed rows pile up, a waiting time after a closing is the next step. It is not built now.
- **NC16 [Call] Guilds and rights.** The new facility is a member of the craft guild of its region and trade without a choice (CG2), and the first one of its trade brings the guild into being (CG1). It pays the dues of CG5. A closed guild gives it the first right like every member (CG6). There is no admission and no fee for it: the guilds design made "guilds that block new workshops" a non-goal. If that is ever added, it is one more item of `founding_cost`. A mine pays the first fee of its right within `founding_cost`; with no right to be had, that method drops out. Founders do not bid at auctions of rights or facilities.
- **NC17 [Lead 12-30] What the engine shows.** Events: `CompanyFounded` (company, kind, place, facility, owners with stakes or shares), `CompanyBankrupt` (company, proceeds, paid to creditors, lost by creditors, paid by members), `CompanyClosed` (company, coins paid out). `MembersCalled` is dropped with the call. One view: for a company its place, kind, state (open, winding up, bankrupt), owners, stake or shares and part in permille, for a joint-stock company also the price, or "not traded" once it has stopped; for a merchant, house or family the company it has a stake in. The aid habit is not shown (V2 of the dispositions design). No screens.

## 11. Guilds that become companies

### 11.1 Rules

No source read shows a guild turning as a whole into a company, with memberships becoming shares. So the game takes what the cases do show **[Lead 12-30]**.

- **NC28 [Lead 12-30, form Draft] The guild's joint stock (조합 출자 회사).** Members of one craft guild found a workshop of their trade together, and the guild goes on beside it. It is step 5 of NC4, when the place cannot pay alone or together.
  - **Which guild.** The craft guild of the project's trade in the region of the place: `guild_region` and `trade_of` (`agents/regional_guilds.rs:19, 30`), then `GuildIndex::craft` (105). A trade that has no guild in the region yet has no members to ask; its first workshop comes by another step.
  - **Who its members are.** Facilities are members, not people (CG2). One pass over all facilities with `GuildIndex::member_of` (130) gives each guild its facilities; `FacilityTable.group` gives the owner of each. Of the owners only **families** (`KIND_PRIVATE_ENTERPRISE`, not the player's) can join, from any place of the region, with `spare` and conditions as in NC5 and NC3.
  - **Who cannot.** Companies, founded or not: otherwise companies would own companies, and each already has its own turn. State enterprises and works held by a bank stand outside the guild. The merchants and the house of the place own no member facility, so they are not asked here.
  - **How.** The search is that of NC7, but what may be spent depends on the trade of the type: the sum of `spare` of the first `company.members_max` families of that guild. Then the fewest that can pay, at least two, found it. Stakes by `spare`, all in the coins of the same nation.
  - **What comes of it.** A limited company, seated at the project's place. Its workshop is a member of the guild like any other. Stakes are closed and never sold, so no outsider gets one. Membership is tested at the founding only: a family that later loses its own workshop keeps its stake. All other rules are those of any founded company.
  - The families of the region are read once a year; who has joined a company drops out at once.
- **The guild puts in nothing and is no member.** It has no hoard (CG5), and coins entrusted to it are not its own (CG4).
- **Membership follows the workshop.** This needs no new rule. By CG2 a place in the guild is bought and sold with the facility, and a company with several workshops holds several places.
- **NC29 [Lead 12-30] Who holds a guild.** Companies can come to own most workshops of a guild. No rule stops it. One view per craft guild shows the part of its member facilities owned by companies and the part of the largest owner, both in permille. A closed guild whose workshops all belong to one company, with its first right to orders and its higher premium (CG6, PN5), goes to the balancing.
- **Not built.**
  - Calls on members before a company fails: 14, no. 10.
  - Shares for work beside shares for money: the game has no managers who could hold them.
  - A successor after a guild is abolished: the game abolishes no guild.
  - A charter: L4.
  - A fellowship whose members trade on their own account is the merchant guild as it stands. Merchants who subscribe to a trading firm belong to V10.

### 11.2 History, checked

This rests on two research notes written for this design, `research/2026-12-30-guilds-to-companies-europe.md` and `-asia.md`. For this design only the notes were read, not the sources. Much of the notes comes from search extracts; those points are marked (extract), and their links should be confirmed before they are cited elsewhere.

- **The guild as a legal person.** London guilds received charters that let them hold property without end ([Livery company](https://en.wikipedia.org/wiki/Livery_company); [British History Online](https://www.british-history.ac.uk/node/55305), extract). There were no shares. That members kept their own shops is unproven.
- **A joint stock inside the guild.** In 1603 the English Stock of the London Stationers got a **royal patent** from James I for almanacs and other books ([Grub Street Project](https://grubstreetproject.net/essays/stationers-company); [Stationers' Hall](https://www.wikipedia.com/wiki/Stationers_Hall), extract). Its shares were held by members and widows ([its records](https://stationers.maxcommunications.co.uk/index.php/records-of-the-english-stock), extract). The guild went on beside it. So its profit rested on a monopoly, which the game's company does not get (L4). Edo wholesalers pooled money for ships after losses at sea ([Nagata 2008](https://cambridge.org/core/services/aop-cambridge-core/content/view/80232105C29B649F36B16ABE1E3F425D/S0020859008003635a.pdf/brotherhoods-and-stock-societies-guilds-in-pre-modern-japan.pdf)). This is the model of NC28. Whether these holders were liable is not known: the limited company is the game's choice.
- **Rich members go their own way.** Leading Hostmen of Newcastle leased coal mines ([Hostmen](https://en.wikipedia.org/wiki/Hostmen_of_Newcastle_upon_Tyne)) and worked them in separate partnerships ([Oxford archive](https://ora.ox.ac.uk/objects/uuid:2b9b90d2-46d0-4a86-8da6-929878f04065/files/mf2a23f671abfaffdc65191df32479520), extract). The guild lost its hold between 1700 and 1750, and the note gives **the rival river Wear and outsiders** as the cause, not one member who held it all. So NC29 is only suggested by this case; one owner holding a guild is the game's own question.
- **Membership as property.** Japanese guild licences were sold, leased, inherited and held several at a time (Nagata 2008). **The sources disagree:** a summary of Wikipedia in the note says they could not be traded. Nagata is followed, and rules differed from society to society. In Istanbul the right to a workplace became an asset too ([Ağır, abstract](https://ehs.org.uk/article/the-rise-and-demise-of-gedik-markets-in-istanbul-1750-1860/)).
- **Shares with a duty to pay** (weakly verified). Holders in German mines had to pay in when the mine called for it, the *Zubuße* ([handbook of companies](https://digi.bib.uni-mannheim.de/~jkamlah/Handbuch_dt_AG/Auflage_15-24/1006345701_191900231/pdf/1006345701_2549.pdf), extract). By a later code creditors reached only the property of the mining association, and members had to contribute ([mining law](https://lexaris.de/book/version/documentflat/head/1328104), extract).
- **Creditors become owners.** In Genoa in 1407 the state's creditors formed the Casa di San Giorgio and lived from public revenue ([Bank of St. George](https://www.wikipedia.org/wiki/Bank_of_St._George), extract). They were creditors of a state, not of a workshop.
- **The game's own step:** that such a company draws its members from a whole region, and builds a workshop. No case of members pooling workshops was found.

## 12. Data keys (new, placeholders)

| Key | Value | Rule |
|---|---|---|
| `company.members_max` | 5 | NC7 |
| `company.least_stake` | 50,000 | NC5 |
| `company.merchant_keep_permille` | 1000 | NC5 |
| `company.estate_years` | 10 | NC14 |
| `company.founders_part_permille` | 300 | NC21 |
| `company.shares` | 1000 | NC21 |
| `company.sale_years` | 3 | NC26, for both states |
| `company.unlimited_part_permille` | 250 | NC27 |
| `credit.limited_debt_permille` | 250 | NC27 |

Used as they are: `groups.payout_permille` (500), `investment.payback_years` (8), `credit.company_debt_permille` (500), `company_default_weeks` (26), the two investment limits per node. Also `LEAST_SHARE_PRICE` and the works shares `lord.work_*_permille`.

## 13. Checks, balancing, texts, order

**Mechanical tests, short.**

- Coins are the same before and after a founding of each kind, a payout, a tax debt, a rescue, a bankruptcy, a closing and a member's bankruptcy.
- One who can pay founds alone though others have coins; with three needed, exactly three join. Stakes add up to the cost. No founding by a royal house, a hired or dormant merchant, one with a stake, the player, or from the reserve.
- Each row of the table of NC20 gives its kind and liabilities. With one coin too few in the funds, no share is sold and no row is made.
- Bankruptcy: the lender with a pledge is paid first; two bonds of 300 and 100 with 200 coins get 150 and 50; the house of a limited partnership pays nothing and the merchant pays the gap; members pay nothing when the property is enough; a surplus goes to the owners; a facility nobody buys ends the wait after its years.
- A company with enough coins keeps a facility whose loan is overdue; without them it loses that facility and lives on.
- Loss at a closing: stakes 150 and 50 with 100 left give 75 and 25.
- A limited company gets half the debt room of a partnership. Facilities of a joint-stock company list no shares.
- Guild: a workshop that the place cannot pay is founded by the fewest families of that trade's guild in the region, and never by one of another trade or region, a company or the player. The guild's cash is unchanged.
- An estate with a stake does not end. An ownerless company pays households and has its bonds written off as before, never those of a company in the book. Same result with 1 and 8 workers; save and load give the same week; bad books are refused.
- After the review:
  - The state pays for a workshop while a founded company has the only one of its type: the new one goes to another row.
  - A company with coins in custody and a deposit stops: both are back on its row before the payment, and no closed row ever has coins, custody, deposits, goods or bonds.
  - A bankrupt company with two facilities, custody, a hired merchant and an overdue loan on the second: the first is sold, and until the end no coin leaves the row, whether a fund or the player sells shares of the second, the quarter ends, or the loan runs past its grace. No old claim grows. The merchant is released at the next quarter opening.
  - Facility with 80 in coins, 20 set aside on the board and a loan of 150: the lender gets 100 before the auction, outside holders and buyer nothing.
  - A rescued loan has `due` 0 and `overdue_weeks` 0 in the same week, and its balance is lower by the payment; the company tax of that year is the same as without the rescue. With one coin too few nothing moves.
  - A rescue with a consolidation due: `due` 30, cost 5. A company with 34 pays nothing, and no share changes. With 35 the loan gets 30, the holders of remainders 5, and the facility's capital is unchanged. A facility helped without a loan pays the same company tax as without the help.
  - A facility with 49% outside pays 100: the owners get half of 51.
  - Tax 100 in a village: royal house 20, city 20, lord 20 less 10 of relief, state 40, so 90 in all. With 50 in the facility and 20 in the company, royal house, city and lord are paid in full, the state gets 20 and one debt of 20 is left. No receiver gets more than its part. The lord's arrears count in the lord's income.
  - Tax alone 26 weeks behind leads to bankruptcy, for a company without any bond. One with enough coins in custody has them back, pays and goes on. At the limit nothing is left on the row, in both states.
  - At the limit: a bond with 50 of unpaid interest goes to the households with it, and later payments reach them. A reserved lot and a facility with a contract wait; then they leave as well.
  - Payout: received 100 net, 500 in coins, 40 for bonds this week: 50 are paid. With 60 in coins: 20.
  - A house has 600 with a keep of 100 and works for up to 1000: an improver sets 400 aside before the investment and can put 100 into a company; at the end of the week the sum is still 400. A merchant with coins only in the vault can found.
  - A merchant of a trading company pays for a founded company: the profit of its employer does not change.
  - Merchant and its family are both members and the merchant goes bankrupt: one member remains with both stakes and its old liability, and the save loads. A family that was no member gets the stake as limited; a company of the opening world and another estate never get one.
  - A company loses its last workshop in the second week of the year: it is winding up in that week and makes no deposit.
  - Founding by shares with 500 shares: the founders need 150 (`founder_shares * 1000 >= company.shares * founders_part_permille`).
  - No issue at a premium of 0.6. An order for 20 shares with 5 at the households takes 15 from the funds.
  - An open founded company with a mine gets the strategic subsidy, a stopped one does not; a stopped one has no vote, nor have its waiting facility and its hired merchant.
  - A company founded at a nation's node, on a map that allows it, is not the investor of another town.
  - The freeze (NC32): a planted payment from the row, by `transfer` and by a job's buffer, stops the test run; so does a dividend or tax from a waiting facility, and the wage of that facility does not.
  - A waiting facility of a bankrupt company with coins above its buffer pays nothing to the row; at its seizure its lender and its outside holders get those coins. A sale of the row's goods on a shelf with storage owed does not stop the run: the keeper gets commission and storage from the price, the row the rest.
  - A bankrupt company's waiting facility has 80 in coins, 20 on the board and an overdue loan of 150. The grace passes: it is not seized. In the week its contract ends the lender gets 100 and it goes to auction. A quarter that ends meanwhile adds the tax to the debts and moves no coin.
  - Winding up with 200 in coins and a bond of 100 with 400 weeks to run: when the last thing is sold, the holder gets 100 and the interest, the members the rest, and it was never bankrupt. With 90 in coins it is bankrupt that week.
  - A tax debt is 26 weeks old, and the company gets the coins in that week: it is paid and not bankrupt. A company newly behind makes no deposit and gives nothing into custody in the next week.
  - An estate with 200 company shares and no buyer lives on and passes on the next dividend. A bankrupt merchant without an estate leaves its stake to its family in the same week.
  - After the stop, orders of the player to buy or sell are refused, and no fund or estate sells.

**Handed to the balancing (long runs, asked for first).** How many foundings a year, of each kind, alone, together and by guild members. How much of a guild companies own, and what a closed guild in one hand does to prices and orders (NC29). How many of the openings that nobody could pay for are now taken. What share issues bring, and whether the funds, that is the households' coins, reach. How much income households lose because payouts go to owners. Whether merchants run short of trading coins. How many bankruptcies there are, how much creditors get back, and what the auctions bring. How often members pay after a bankruptcy, and how many of them lose all their coins by it. How many closed rows there are after 30 years. How often the time limit ends a company, and what is left over then. How often joint-stock companies fail for want of working cash, now that they cannot issue shares for it. Whether houses still found much after their works are set aside.

**Texts to change at the build.** `03_Decisions.md`: a new DEC (legal personality and four kinds), DEC-080 (founded companies and founders have a turn), DEC-129 and DEC-134 (not for facilities of a joint-stock company), DEC-145 item 8 and line 712 (the exception to K4a, if the user agrees), DEC-087 (a stopped company gets no grant), DEC-097 (corporate bonds: the reserve of a founded company, the lower limit of a limited one, bankruptcy in place of the write-off, help also with a loan). `systems/SYS_INTEREST_GROUPS.md` (line 28: only the player founds companies; who owns a company), `systems/SYS_PRODUCTION.md` (investment), `systems/SYS_BANKING.md` (bankruptcy in place of the write-off, the state of a stopped company, bonds paid back early at a closing, statements, company shares, limit for limited companies), the tax text (tax debts, their split by receiver, and that a lord's arrears are income of the house), the text on subsidies (who receives a workshop), `02_Data_Formats.md` (keys, two save sections). The guilds design: section 8.1 (members may found a company, NC28) and V3 (the view of NC29). The dispositions design: in the New Year week a house's works come before the investment (NC5). Exits design 5.2: the sentence "Only the general partnership is built now" and the column "When"; each of the four rows also names founded companies. Stock market design U2: company shares are on the market too.

**Build order.** (1) Book, kinds, state and the new row kind, the passes of NC30, the weekly pass, the check of NC32, save, view, no state help. (2) Payout, reserve, tax debt, own turn, rescue of a facility. (3) Bankruptcy, closing, estate. (4) Founding alone, then together. (5) Founding by guild members, and the guild view. (6) Company shares, founding by shares. Steps 1 to 4 are joined together; without step 3 a stake could be left without a rule. Steps 5 and 6 can each follow on their own.

**For the plan.** Mechanics of the code that the builder must settle. This design does not decide them.

- `service_bonds` starts its scan again after each default, and ends because the bonds are gone. The bonds of a bankrupt founded company stay in the table, so the scan must pass over companies in the book, else it never ends.
- `blocks_new_business` sees only the row's kind. The mark "behind" is in the book, so the passes it stops (custody, deposits, buying, investing, buying back, lobbying, method review, `tops_up`) need a test that reads the book. A reserve of 0 without that test would make some of them spend more.
- `Consolidation` is private to `companies.rs`; the rescue needs its cost from there. `regroup_due` consolidates weekly, so one is seldom due.
- `refill_as_paid_issue` regroups before it looks at the coins and can then still refuse. The test of NC25 comes before the call, so that this cannot happen.
- The list of NC32 must be written by `TransferKind`. Tax on profit and other taxes share the kind `Tax`; if a sale books a tax from the seller's coins, the check must tell the two apart by payee or by the sale. Payments posted after `finish:stats` (events, year end) are outside both calls; whether a company can pay there is to be looked at once.
- In `finish_turn` the collection of late debts runs only where contracts exist and only if the company tax settled without an error. NC31 needs its own call after that block. Its events are sent in the same turn, since it stands before `finish:dispatch`.
- Redeeming bonds early lowers what holders have saved in the same way as an instalment; statistics that expect equal instalments need one look.
- `take_over` runs outside the bank's work. What it repays must be posted there (`NpcRepaid::post`), or the statistics miss it.
- `InvestmentSystem` returns early when `payback_years` is 0; the works of the houses must run before that. The year's sums of tolls and income are closed only at the end of the week (`close_week`), so they are the same at both places.
- A tax debt of today comes from the quarterly ledger, which keeps a second record of arrears by receiver (`tax/allotment.rs`). A debt from the yearly tax has no such record; loading and `grow_arrear` must accept that.
- A founded company in the quarterly tax (it hires merchants) has an open quarter when it ends. It must be assessed before the payment (`assess_closing_company_tax`, `tax/weekly.rs:453`, does this for trading companies).
- A release mark works only at a quarter opening after the week it was set. It needs a cause (`DismissalCause`). When the group that takes the merchant back does not pay for it, `release_row` books severance in the tax ledger.
- No code today makes a bond row for households; they buy through funds. The path of payment is there, and it lowers `saved_year` by the principal. Readers of holder ids need one look.
- Goods of the company in a market of another currency must be kept for settlement there, as `inherit_goods` does.
- Places that name `KIND_COMPANY` must be gone through for the new kind, and saves must accept kind 12.

## 14. Open points

1. **Which kind a founder gets** (the table of NC20). Liability now follows the kind, so the lead's earlier question is answered: a house is never liable beyond its stake. Open is whether merchants and families should be liable at all. (a) As in the table; (b) every closed company a limited company, which changes the table and nothing else. Proposed: (a), so that the kinds differ.
2. **Type of the company** (NC8). (a) A family's habit, else drawn; (b) a table from merchant's personality and house's type to habits; (c) a new style, against O1. Proposed: (a).
3. **All other companies** (opening world, those the state stakes, the player's) keep today's rules, so two sorts stand side by side **[Lead 12-30]**. Reasons: the player's company needs screens and a decision on what the player answers for; and how often company bonds default today is not known (DEC-141, `03_Decisions.md:581-586`, named about 580 a year before the trader float was replaced), so bankruptcy for all could close much of the economy at once. To be decided at the balancing with figures. The rules ask only "has it an entry in the book", so the same path can take them.
   - **The lead's idea, not built now:** the opening companies become joint-stock companies whose shares belong to the households that get their payouts today. No wealth moves, and the payout becomes a dividend.
4. **What a facility brings.** The lead's log of 12-28 counts 419 open auctions after ten years, 286 of them at the lowest price, because no family can pay. If that is still so, creditors get little and bankruptcies and closings last up to three years (NC26). (a) Keep it and measure; (b) let founders and companies bid too; (c) as in Genoa, the lenders take over a facility nobody buys as shareholders of a joint-stock company, instead of NC26. (c) keeps the workshop with those who lost by it, but needs coins to start it again, a holder id for every kind of lender and an order among tax and bonds: more new code, for a workshop nobody wanted at 300 of 1000. It is not less code for the sale as a whole either. Proposed: (a), and (c) if the balancing shows many unsold facilities.
5. **Only at home** (NC1, NC4, NC5). A merchant founds only where its home is. A purse in a rich town cannot found in a poor one; only families of one guild can, within their region (NC28). A founded company also invests only in its own place, while the companies of the opening world build in every town of their nation. So a founded company stays a local firm. Lifting this (a second seat, or a turn in other towns) is left for a later design. **[Lead 12-30]**
6. Whether purses reach a founding (350,000 to 1,000,000 before the plot, at today's values) is not measured. Nothing here was simulated.
7. Whether the funds have the coins for a founding by shares is not measured either. They need them in one week (NC21).
8. **Only families in the guild's joint stock.** A merchant or the house of the place cannot top up a sum that guild members nearly reach. Letting them in would help more foundings, but then stakes lie outside the guild. Proposed: members only, as in the cases.
9. **A guild that turns into a company as a whole.** History does not show it, so it is not built **[Lead 12-30]**. As this is fantasy, the user can still ask for it. It would need: all member facilities brought into one company, with shares by their value; a rule for members who refuse and for the player's workshop; somebody else to receive orders and seal goods (CG3), since the guild would end; and an answer to a trade with one single seller in a region.
10. **Calls before a company fails,** as in the German mines: members pay in to save it, instead of only after its property is used up. It could save workshops, but weakens the separation of NC18. To be weighed at the balancing, when the number of bankruptcies is known.
11. Left to the plan: whether a company can hold anything at its end that NC26 does not name; that coins paid straight into an estate's row are shared out in its next week (NC14); the exact list of kinds of NC32; and the list at the end of section 13.
12. **Cut, or perhaps to be cut.** (a) The change of a closed company into a joint-stock company is cut **[Lead 12-30, after review]**; the user may ask for it. (b) The coins in the vault (NC5): if package F changes how merchants keep coins, the rule falls away.
13. **The player's first refusal** (NC22, 2.3) **[Draft]**. (a) None for company shares, since the price costs no holder value; (b) keep K4a: the player's part is set aside and the project waits a week or takes less. Proposed: (a). It is an exception to a confirmed decision, so the user has the word.

## 15. Approaches considered

| Approach | For | Against |
|---|---|---|
| **Taken:** ordinary `KIND_COMPANY` row, a small member book, and a share table for the joint-stock company only | investment, bonds, guilds and tax work with small changes; companies without an owner stay as they are | two new save sections; bankruptcy, closing and share rules |
| Trading-company partnership holds facilities too | leaving and closing exist | its stakes hang on merchant rows that work for the company; houses and families do not fit; it would change V10 and the quarterly tax |
| All owners of all kinds in `share_capital` | one table for all owners | the exits design ruled it out for closed stakes (5.2): they have no price and are not traded |
| An estate row for a bankrupt company, as for merchants (`merchants/exits/estate.rs`) or trading companies (`KIND_COMPANY_ESTATE`) | separates old debts from new business | both hang on merchant rows; a bankrupt company does no new business, so its own row is enough |

## 16. After the approval: what the plan settled

**[Lead 12-30, with the plan]** The rules stand as approved. What this design left to the plan is settled in the table "Decided in this plan" of `Docs/superpowers/plans/2026-12-30-npc-company-founding.md`. The points below narrow a sentence of this design and hold where the two differ.

- **Exchange fee (NC32).** What a sale of the row's own goods withholds from its price includes the exchange fee of that sale, beside commission, storage owed on that shelf and the tax the sale books. The same holds for the fee on a payment it receives from abroad: the recipient pays it out of what comes in.
- **Input from its own company (NC32).** A waiting facility may buy an input that its company has on a shelf, at the market's price like every purchase. The coins go from the facility to the row in exchange for goods; it is no payout.
- **Guild dues (NC30, NC32).** A facility of a bankrupt company pays none, and no debt arises.
- **Postage and collection fee (NC11, NC32) [Decision 12-30, user].** What a bankrupt company or its workshop cannot be charged is no debt of the company. The members with unlimited liability pay it in the week it arises, by the shares and the order of NC11, step 6; what they cannot pay is not owed. Where nobody has unlimited liability it is waived.
- **Tolls in a facility's own name (NC25, NC31).** They do not make the company "behind". They pass to it at the seizure.
- **Kind (NC2, NC20).** The kind of a company is saved, not worked out from the liabilities (C-b).
- **Waiting facility (NC11, NC26).** It waits while `has_open_commitments` or an open contract holds (C-k).
- **Closing for good (NC30).** A facility of a bankrupt company is not closed for good; it goes through the auction (C-l).

The fault in the dividend sum that section 4 names is repaired in the code. The line numbers in this design are those of its older code state; the plan's are current.
