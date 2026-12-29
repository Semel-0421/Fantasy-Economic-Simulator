# NPCs found companies, alone or together (design)

**Built right before the balance patch stage, and not before (lead 12-30, told to the user).**

Date: 2026-12-30. Status: **draft, for the user to read and correct.** Korean copy: `2026-12-30-npc-company-founding-design.ko.md`. No plan yet.

It adds to three approved designs: `2026-12-23-merchant-exits-design.md` ("the exits design"), `2026-12-27-participant-dispositions-design.md` ("the dispositions design") and `2026-12-27-regional-guilds-opinion-hedge-design.md` ("the guilds design"). It is built after the plans of the last two.

Marks: **[User date]** the user said it. **[Lead 12-30]** the lead decided it; it stands unless the user corrects it. **[Draft]** proposed here, and the user may want a say. **[Call]** a technical choice made here. Every number is a placeholder in a data file. Code was read at `ab8328d1`; nothing was built or run. Code paths are under `engine/fes-sim/src/`.

## 1. Goal

Today a town that could use a workshop gets one only if the single richest investor open to it can pay. NPC merchants, noble houses and families that have coins cannot join in. With this design one of them founds a company when it can pay alone, and several put their coins together when none can. The founders own the company, live from its profit and answer for its debts. No coin is created, and the state pays nothing.

## 2. Decisions

### 2.1 The user's

- **[User 12-30]** "npc의 회사 설립을 가능하게 하는 기획도 추가해."
- **[User 12-30]** "혼자 세울 수 있으면 세움, 하지만 여럿이 세우는 것도 가능함"

### 2.2 The lead's

| # | [Lead 12-30] | Reason | Kept? |
|---|---|---|---|
| L1 | Only companies that own facilities (`KIND_COMPANY`). Trading companies and carriers stay under V10. | V10 is approved and says how those form. | yes |
| L2 | Founders and members: NPC merchants with coins of their own, the noble house of a place, the family business of a place. Not households, guilds, banks, funds, the wholesaler, the crown or state, or the player. | These three have a purse of their own and a seat in a place. Households come with the joint-stock company. | yes |
| L3 | At the yearly investment: the existing owner builds as today, else one founder who can pay alone, else several together. A founder that has a company invests through it. | The user's order, with no new event in the year. | yes, but it needs NC4 |
| L4 | Capital is only coins the founders hold above a reserve. No charter, no fee for the founding itself. The company pays what any builder pays. | No money is created. Ordinary partnerships of 1450-1800 needed no charter; charters went with monopolies. | yes, except guild "admission", which does not exist (NC16) |
| L5 | After the founding it is an ordinary company. Profit goes to the members by stake, not to households. | The founders carried the risk. | in part: the company row pays no tax and cannot go bankrupt today (section 4; NC9, NC11, NC13) |
| L6 | Unlimited liability, in the order of the exits design. | It is the only kind built now. | yes; a question for houses (13, no. 1) |
| L7 | Its type comes from the founder with the largest stake, fixed for life. | T1 and C2 of the dispositions design. | in part (NC8) |
| L8 | The player is no member. Views show foundings, members and stakes; screens are not part. | Kept small. | yes |
| L9 | Companies of the opening world stay as they are: no owner, payout to households. | Giving them owners would hand out wealth nobody paid for. | yes; open point |
| L10 | Later capital rounds and the other kinds of company are out (section 3). | Each has an owner document. | yes |
| L11 | Built with the other plans of the last stage, after the dispositions and the guilds plans. | It uses both. | yes |

### 2.3 Standing decisions this rests on

- Exits design, line 26 **[User 12-23]**: "The coins a member puts in are its stake, and the company's profit is paid out by stake"; unlimited liability "stays, for the company's debts only, in a stated order, and is booked to the stake. Only the general partnership is built now." Section 5.2 (line 84): "Both attributes are saved now, so the other kinds need no new fields", and "`share_capital` is not reused for the partners." Line 27: "Bankruptcy ends the debts." Line 31: only NPC parties (D5).
- V10, `plans/2026-12-11-intermediation-and-transport.md` line 53: "After opening, a new company forms in two ways", self buy-out and spin-off. It is about the companies of merchants. Not changed.
- Dispositions design: C2 (line 86) "Fixed for the life of the row", C6 (line 90) no rule creates or destroys a coin, T1 (line 234) "The style comes from the founder", O1 (line 227) "No new byte: the aid habit says it", I2 (line 103) the order in which a house uses its purse, W4 (line 198).
- Guilds design: CG1, CG2, CG5, CG6 (lines 98-103), and the non-goal in line 47, "Guilds that block new workshops".
- DEC-152 (`Docs/GDD/03_Decisions.md` line 426) and the stock market design, U6 and U9: "The state lends nothing on assets"; "Credit creates no money." DEC-129 (line 704): a facility's group may let others hold at most 490 of 1000 shares. DEC-134 (line 647). DEC-080 (line 1081): who invests in a town.

## 3. Not in this package

| Left out | Owner |
|---|---|
| Limited partnership (a silent noble or patron) | seasons, manor and patronage design (stage 3, a draft), by the table in 5.2 of the exits design |
| Limited liability company | the era research, by the same table |
| Joint-stock company, households as members | a design of its own on top of the unified stock market, by the same table |
| Later capital rounds, new members, leaving at will, sale of a stake | none yet. The limited partnership is the first that needs them |
| Trading companies and carriers | V10 |
| Player as member, screens | a later client task |

## 4. What the code does today

- **Investment.** Once a year `invest_at` (`agents/investment.rs:309`) asks one group per town, the richest among the town's family and the companies and state enterprise of the nation (`richest_at`, 713). It carries out up to `investment_projects_per_node` (2) projects and stops at the first it cannot. Then each family improves what it holds there.
- **A company has no owner.** `pass_on_dividends` (`agents/production/upkeep.rs:381`) gives `groups.payout_permille` of what a company received to the households of its node. The rest stays with it.
- **Company tax** is paid by each facility on its own profit (`agents/income_tax.rs`). The company row pays none.
- **Only a facility goes bankrupt** (`agents/production/bankruptcy.rs`). A company whose bonds are `company_default_weeks` behind has them written off and goes on (`agents/credit_system.rs:498-509, 555`). Nothing ever closes it. `KIND_CLOSED_COMPANY` is used for trading companies and carriers only.
- **The partnership book cannot hold these stakes.** `agents/intermediation/partnership/records.rs` keys a stake by merchant row: no house or family fits, and a merchant who is a partner in a trading company has no second place.
- **A company of the opening world starts with 2,000,000 and must keep that much** before it helps a facility (`group_start_cash`, `credit_system.rs:620`). A small new company would never get there.

## 5. The company and its book

- **NC1 [Call] An ordinary row.** A founded company is one new `KIND_COMPANY` group: category -1, cash 0, not the player's, seated **at the place where it was founded**, not at the nation's node. The player's company already has such a seat. Because of the seat, `richest_at` never takes it as the investor of another town.
- **NC2 [Call] The member book.** One new saved component, `agents.company_members`, version 1. Per company: the form of its stakes (`StakeForm::Closed`) and a list of members in joining order. Per member: holder (an `Account`: `Merchant`, `Noble` or `Group`), `stake`, `base`, and `Liability::Unlimited`. The two enums, `saved_record!` and `split` are taken from the partnership code. Amounts are in the coins of the company's continent. `stake` is what the member put in, calls included; `base` is the same without calls (S and S0 of the exits design).
  - A company without an entry has no owner and works as today. "Founded company" below means one with an entry.
  - On load it is refused if a company is not of `KIND_COMPANY`, a holder does not exist, a holder is itself a founded company, a holder appears twice in one company, a stake or base is negative, or a company has no member.
  - A save from before this section does not load, as with every such change (dispositions design 7.14).
- **NC3 [Draft] One company at a time.** A purse that has a stake in a founded company founds and joins no other until that one has closed. This is how L3's "invests through it" works, and it keeps the number of open companies below the number of purses.

## 6. The founding

- **NC4 [Lead 12-30, form Draft] Place in the year.** `invest_at` runs in this order for a place. All steps together carry out at most `investment_projects_per_node` new projects, the family step excepted, which keeps its own count.
  1. The town's investor, as today.
  2. Each founded company seated here, lowest id first: `invest_for(company, place, Scope::Town)` until it fails or the places are used up. It borrows within the limit every group has. Without this step a founded company would never invest again, because only the richest is asked. This widens DEC-080.
  3. One founder alone (NC6).
  4. Several together (NC7).
  5. The families improve what they hold, as today.

  Steps 3 and 4 make **at most one founding per place and year**.
- **NC5 [Lead 12-30, limits Draft] Who can found, and with how much.** Only purses seated at the place itself. `spare` is what each could put in:

  | Candidate | Condition | `spare` |
  |---|---|---|
  | Merchant | home is the place; NPC; on its own account (`on_own_account`); not dormant; owes nothing overdue | cash − `company.merchant_keep_permille` of its `capital_start` − all it owes on loans, bills and own debts |
  | Noble house | the house of the place (`NobleState::houses`), never a royal one | cash − `held_back` (its keep and what it has set aside for a work) |
  | Family | the `KIND_PRIVATE_ENTERPRISE` of the place (`family_at_node`), not the player's | cash − its start cash |

  Out are those with a stake already (NC3) and those with `spare` below `company.least_stake`. Order: largest `spare` first; on a tie merchant, house, family; then the lowest id. The order uses no thread and no map order.
- **NC6 [User 12-30] Alone.** The first candidate looks for the best new facility that costs no more than its `spare`, by the tests the town's investor uses: plot, seed, mining right, method known, payback within `investment.payback_years`, the cap of facilities per node (DEC-139). If there is one, it founds alone. If the first cannot, no other can, so only the first is asked.
- **NC7 [User 12-30, form Draft] Together.** Otherwise the first two candidates are taken with the sum of their `spare`, then the first three, up to `company.members_max`. The first number that can pay for a facility founds it.
  - To save time the largest sum is tried once, before NC6. If it finds nothing, the place is done.
  - Each stake is its part of the full cost by `spare` (`split`). Since one member fewer could not pay, even the smallest member gives more than half of its `spare`.
  - **A family is in practice only a partner.** If it could pay alone it would already have been the town's investor, or have lost to a richer one that built.
- **What "costs" means in NC6 and NC7.** The whole sum of `founding_cost`: building, start cash of the facility, plot, first seed, machines and right, and the stake of the town's family where the place has none. Where the place has no family, the family's stake is taken off the coins before the search. No bond is sold for a founding.
- **How it is carried out.** The search is `weigh_new_facilities` with group id -1 (`Founder::Group(-1)`, "an owner without one"). It is not `best_project`, which would also offer extensions of facilities that have no group. Its test whether the place is full (facilities there plus planned land projects) is made in the same way first. When a project is found: work out `founding_cost` again; if it is above the sum of `spare`, nothing happens. Else add the row, move each stake to it (`TransferKind::ShareIssue`), write the book, call `record_founding` and `found_facility`, and publish `CompanyFounded`. The stakes add up to the cost exactly, so the company starts with 0 coins and its facility with its start cash. A stake is no loss: a merchant's tax window is moved by `move_merchant_capital(row, -stake)`, and a house's stake counts as saved, not as spent on living (`is_saved`, `economy/treasure.rs`).
- **NC8 [Draft] Type.** L7 meets O1: a `KIND_COMPANY` has no style byte. Its aid habit is its type, and `Dispositions` refuses a style on such a row (`types_of`, `agents/dispositions.rs`). So: when the member with the largest stake is a family, the company takes over that family's aid habit. Merchants and houses have none; then the habit is drawn by seed and row as today. It is fixed for life either way. On equal stakes the first in the order of NC5 counts.

## 7. Money after the founding

- **NC9 [Lead 12-30, details Draft] From sale to member.** In this order:
  1. The shop withholds luxury tax at the sale.
  2. The facility pays goods, wages, upkeep and its own debts. Once a year it pays company tax on its profit. All as today; the company row pays no tax of its own.
  3. What the facility has above its buffer goes to its shareholders: outside holders by their shares (DEC-129), the rest to the company.
  4. Of what the company received it pays `groups.payout_permille` to its members by `stake` (`split`, `TransferKind::Dividend`), in place of the households. It pays only as far as what is left covers this week's interest and instalments of its bonds, and nothing while a bond is behind.
  5. The rest stays with the company: first for its bonds, then for its facilities, then for new projects.
- **What the member does with it.**
  - Merchant: own coins, not taxed again, since the facility has paid (`move_merchant_capital(row, +part)`). If it works for a trading company by then, they are also its own capital there (`credit_capital`, `merchants/exits/own_debts.rs`).
  - House: income, so it counts for the keep of next year (`earner`, `agents/local_rule.rs`, does this already for `Dividend`).
  - Family, or another group that holds a stake: passes `groups.payout_permille` of its part to the households of its node at once, as with its own dividends. Members cannot be founded companies (NC2), so this ends after one step.
- **NC10 [Call] What it keeps back.** Wherever `group_start_cash(kind)` is asked for a group's reserve (`credit_system.rs:620`, `bond_desk.rs:73`, `asset_markets.rs:672`, `eras/review.rs:195`, `economy/national_credibility.rs:133`), a founded company counts with the start cash of a family (100,000), not of an opening company. One function that takes the group row replaces these calls.
- Borrowing, share listing and help for facilities stay as for every group: bonds up to `credit.company_debt_permille` of its facilities, at most 490 of 1000 shares to others. The lenders give coins they hold. The state gives none.

## 8. Debts

- **NC11 [Lead 12-30, details Draft] The call.** The debts of the company itself are its bonds. When a bond is `company_default_weeks` behind, and before `default_company` runs, a founded company calls its members:
  1. **How much.** For every bond that is behind: its unpaid interest and one instalment, less the coins the company has.
  2. **Who.** Split by `base`, each up to the coins that answer. What is still missing comes from members with coins left, in the order of the book.
  3. **Booking.** `stake` goes up by what was paid, `base` does not. So a call raises a later profit share, but not the part of a later loss. Paid as `ShareIssue`, with the tax window and the savings rule of section 6.
  4. The coins go to the bonds at once, in the order of their rows. If all are current again, the company goes on. If not, the members have nothing left to give, and `default_company` writes the rest off as today ("Bankruptcy ends the debts").
- **Coins that answer:**

  | Member | Answers | Never touched |
  |---|---|---|
  | Merchant on its own account | all coins of its row | escrow, goods, vehicle, coins at a bank, goods of clients |
  | Merchant working for a trading company | only its own capital there (K* of the exits design) | the capital its employer advanced |
  | Noble house | all coins of its purse, also keep and set-aside | fund units, bonds, shares, household money of the place, the crown's purse |
  | Family | the cash of its own row | the cash of its facilities, deposits, household money |
  | Estate or other group (NC14) | nothing | all |

  Coins answer, things do not. That is milder than history, but it needs no forced sale.
- A **facility's** own debts stay with the facility. It is seized and auctioned as today, and members are not called.
- A company without a member who can pay is not a special case: the call brings nothing, and the default follows.

## 9. Members and companies that end

- **NC12 [Draft] Nobody leaves.** Houses, families and merchant rows never disappear in this world, so a stake always has a holder. A new generation of a merchant keeps it. A merchant who becomes a partner or a hired hand elsewhere, or goes dormant, keeps it.
- **NC13 [Draft] A company closes.** No rule for this exists, and L5's "goes bankrupt by the existing rules" covers only its facilities and its bonds. New: a founded company with no working facility is **winding up**. This is read from the facility table, so no new state is saved. It does not invest, buy or deposit, and it pays nothing out. Its deposits end at their date, bonds it holds are paid back or sold, and its goods are sold from the shelf.
  - Once a year, before the first `invest_at`, each company that is winding up is looked at. When it owes nothing and owns nothing but coins, it closes. As long as anything else is left it waits, so nothing is lost. The members share the coins by the rule the exits design uses (`CompanyFigures::parts`): a surplus above all stakes by `stake`, a loss by `base`. A part below 0 counts as 0, and the others bear it by `base`.
  - Paid as `Transfer`, so it is no income of a house, and with `move_merchant_capital(row, +part)`.
  - Its book entry is removed, its row becomes `KIND_CLOSED_COMPANY` and stays, `CompanyClosed` is published. Its members are free for a new founding.
  - A company that still owes on bonds is not closed. The call and the default (NC11) end the debt first.
- **NC14 [Draft] A bankrupt merchant.** Its stake belongs to its creditors, so it goes to its estate (`KIND_MERCHANT_ESTATE`). Payouts are coins of the estate and go through the order of payment of the exits design (6.4). An estate does not end while it holds a stake (one more condition in `end_idle`, `merchants/exits/estate.rs`).
  - When the claims are paid, or `company.estate_years` after the stake came in, the stake passes to the group that owns the merchant row, which also gets an estate's surplus. If the row has no such group, or it is a founded company, the other members take it by `stake`. If there is none, the book entry is removed and the company has no owner, as those of the opening world.
  - The merchant that starts again does not get it back, but may found anew.

## 10. Effects elsewhere

- **NC15 [Call] Users of `KIND_COMPANY` rows.**

  | Place | What happens |
  |---|---|
  | `agents/merchant_membership.rs` | No change. An association is looked for at the nation's node, and a founded company sits in its place (NC1). A test holds this: else its members' coins would support strangers. |
  | `agents/bond_desk.rs`, `agents/private_banks/term.rs` | Buys bonds and makes deposits as any group, above the reserve of NC10. |
  | `agents/dispositions.rs` | No style, as for all companies. |
  | `agents/policy_system.rs` | Lobbies by its habit (O1), in the nation of its seat. |
  | `agents/bank_system/auction_buyers.rs` | Not a buyer; only families are. Neither are the founders. |
  | `agents/subsidies.rs:366` | A company the state stakes has no members and stays as today. |
  | Statistics | The founding and the calls are share issue, the payout is dividend. Houses and merchants appear as receivers. |

  **Growth.** Rows are never removed. At most one founding per place and year can add one, and a purse can found again only after it paid for a facility and lost it. Open companies are bounded by NC3. The passes over all groups grow with the rows; the balancing counts them. If closed rows pile up, a waiting time after a closing is the next step. It is not built now.
- **NC16 [Call] Guilds and rights.** The new facility is a member of the craft guild of its region and trade without a choice (CG2), and the first one of its trade brings the guild into being (CG1). It pays the dues of CG5. A closed guild gives it the first right like every member (CG6). There is no admission and no fee for it: the guilds design made "guilds that block new workshops" a non-goal. If that is ever added, it is one more item of `founding_cost`. A mine pays the first fee of its right within `founding_cost`; with no right to be had, that method drops out. Founders do not bid at auctions of rights or facilities.
- **NC17 [Lead 12-30] What the engine shows.** Events: `CompanyFounded` (company, place, facility, members with stakes), `MembersCalled` (company, sum, paid), `CompanyClosed` (company, coins paid out). One view: for a company its place, state (open, winding up), members, stake and part in permille; for a merchant, house or family the company it has a stake in. The aid habit is not shown (V2 of the dispositions design). No screens.

## 11. Data keys (new, placeholders)

| Key | Value | Rule |
|---|---|---|
| `company.members_max` | 5 | NC7 |
| `company.least_stake` | 50,000 | NC5 |
| `company.merchant_keep_permille` | 1000 | NC5 |
| `company.estate_years` | 10 | NC14 |

Used as they are: `groups.payout_permille` (500), `investment.payback_years` (8), `credit.company_debt_permille` (500), the two investment limits per node.

## 12. Checks, balancing, texts, order

**Mechanical tests, short.** Coins are the same before and after a founding, a payout, a call, a default, a closing and a member's bankruptcy. One who can pay founds alone though others have coins; with three needed, exactly three join. Stakes add up to the cost. No founding by a royal house, a hired or dormant merchant, one with a stake, the player, or from the reserve. Every part of the split vectors: stakes 100 and 100, a call of 50 paid by the first, 100 left at the end gives 75 and 25. An estate with a stake does not end. An ownerless company pays households as before. Same result with 1 and 8 workers; save and load give the same week; bad books are refused.

**Handed to the balancing (long runs, asked for first).** How many foundings a year, alone and together. How many of the openings that nobody could pay for are now taken. How much income households lose because payouts go to members. Whether merchants run short of trading coins. How often members are called for a company's bonds, and how many of them lose all their coins by it. How many closed rows there are after 30 years.

**Texts to change at the build.** `03_Decisions.md`: a new DEC, and DEC-080 (founded companies and founders have a turn). `systems/SYS_INTEREST_GROUPS.md` (line 28: only the player founds companies; who owns a company), `systems/SYS_PRODUCTION.md` (investment), `systems/SYS_BANKING.md` (call before default), `02_Data_Formats.md` (keys, save section). Exits design 5.2: the first row also covers founded companies.

**Build order.** (1) Member book, save, view. (2) Payout, reserve, own turn. (3) Founding alone, then together. (4) Call, closing, estate. Steps 1 to 4 are joined together; without step 4 a stake could be left without a rule.

## 13. Open points

1. **Liability of noble houses.** The exits design sees a noble as a *silent* investor in a limited partnership, which is not built, and G6 calls the lord's farm the first of that kind. Here a house answers with its whole purse. Choices: (a) it joins with unlimited liability now; (b) it stays out until the limited partnership is built; (c) it answers with its stake only, now. Proposed: (a), because the fields are saved and it can be changed later.
2. **Type of the company** (NC8). (a) A family's habit, else drawn; (b) a table from merchant's personality and house's type to habits; (c) a new style, against O1. Proposed: (a).
3. **Companies of the opening world** stay without an owner (L9), so two kinds stand side by side. (a) Leave it; (b) give them owners by a later design. Proposed: (a).
4. **After a default the company keeps its facilities** while its lenders lose the rest, as every company today. With members who own it this looks less fair. (a) Leave it; (b) facilities go to the lenders, for all companies. Proposed: (a) here, (b) as its own topic.
5. **Only at home** (NC1, NC4, NC5). A merchant founds only where its home is. A purse in a rich town cannot found in a poor one. A founded company also invests only in its own place, while the companies of the opening world build in every town of their nation. So a founded company stays a local firm. Lifting this (a second seat, or a turn in other towns) is left for a later design. **[Lead 12-30]**
6. Whether purses reach a founding (350,000 to 1,000,000 before the plot, at today's values) is not measured. Nothing here was simulated.
7. Left to the plan: which securities a company can still hold when it winds up, and by which existing path each is sold (NC13); that coins paid straight into an estate's row are shared out in its next week (NC14).

## 14. Approaches considered

| Approach | For | Against |
|---|---|---|
| **Taken:** ordinary `KIND_COMPANY` row and a small member book | investment, bonds, shares, guilds and tax work without change; companies without an owner stay as they are | one new save section; a payout and a closing rule |
| Trading-company partnership holds facilities too | calls, leaving and closing exist | its stakes hang on merchant rows that work for the company; houses and families do not fit; it would change V10 and the quarterly tax |
| New closed issuer in `share_capital` | one table for all owners | the exits design ruled it out (5.2): its holders are not these, and a closed stake has no price. It is the way for the joint-stock company |
