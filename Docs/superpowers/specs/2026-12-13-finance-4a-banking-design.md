# Plan 4a design: full-reserve banking, the national bank and private banks

Status: approved by the user, 2026-12-13. Korean copy: `2026-12-13-finance-4a-banking-design.ko.md`.
Base decision: DEC-144 (money and finance). This design covers items 1 and 2 of DEC-144 and the user's additions of 2026-12-13.

Marks used below: **[User]** is a decision the user made; **[Proposal]** is the Planner's call, open to correction; **[Builder]** is left to the builder.

## 1. Intent

The project follows a Chicago-school monetarist model and aims to remove credit bubbles (DEC-144, project 2 design). Today one pile of coins per nation (`BankState.reserve`) is at once the state's cash, the bank's lending money and the player's deposit. A deposit is only a claim inside that pile, so the same coins back both the depositor's claim and a borrower's loan.

Plan 4a ends that. After it, no bank ever owes more coins on demand than it holds, the state's cash is separate from anyone's deposit, and commercial finance belongs to private banks that compete, can be owned through shares and can fail without losing their customers' money.

Plan 4 is split in three **[User]**: 4a (this design), 4b (national coins, the k% path, the bullion reserve; DEC-144 items 3 and 4) and 4c (credibility, standard coin, debasement, Gresham's law, recoinage, newspapers; items 5 to 9).

## 2. Goals, non-goals, anti-goals

Goals
- Full reserve for every bank, checked by a test every turn.
- The treasury and the national bank share one wallet; deposits kept at the national bank sit outside it.
- Two private banks per nation, a new kind of interest group, with branches in every city.
- Private-bank products: demand deposits, maturity-matched time deposits, loans, household margin loans, bill discounting, public funds, price cover, and the bank's own investing in shares and bonds.
- The player can buy bank shares, take control with a majority and receive dividends. The player cannot found a bank.

Non-goals (later work)
- National coins, minting rules, exchange and the international bank: 4b. The international bank and the exchange command stay as they are.
- Credibility, debasement, recoinage, newspapers on money: 4c.
- New insurance products beyond the existing price cover. Guild trip insurance is unchanged.
- Founding, merging or closing banks by the player. **[User]**: this changes only with a later finance update.
- Repair of the six baseline test failures and 81 Clippy errors left by Plan 2. **[User]**: re-checked after Plan 4 is complete, so after 4c.

Anti-goals
- A waiting line for deposits. If a depositor can be told "your coins are not here yet" for money that was promised on a date, the design has failed, whatever it is called.
- Coins created or destroyed by a banking rule. Only minting creates coins (DEC-061).
- A guarantee by the state or a bank of a time deposit's principal or of a fund's value.

## 3. Constraints

- Built on the finished Plan 3 code (branch `codex/plan3-impl` and what follows it), not on `rust-port` at `33c60bb`. Line references in section 9 are from `codex/plan3-impl` on 2026-12-13 and must be re-checked.
- Golden-hash equality is not a gate (user decision 2026-12-08). Fixtures are re-recorded where a step says so. Gates are the balance identity test, coin conservation, each step's tests, and "no new failures beyond the known baseline list, no new Clippy diagnostics" (Planner rulings R-4, R-6 of Plan 3).
- The web turn budget is abolished; the full computation is still required. Each engine step reports the bench figures.
- Plan 3 rules are not changed. Plan 3's shared seams (node currency lookup, currency-pair exchange budget) are used, not bypassed.
- Agent rules: `AGENTS.md`, `Docs/superpowers/agent-rules.md`.

## 4. Approaches considered

How time deposits fund loans:

1. **Maturity matching (chosen) [User].** A time deposit has a fixed term. A loan may use a time deposit only if the loan's last instalment falls before that deposit matures. On the maturity date the coins that are due are in the bank, less any loss. Smallest lending capacity; per-maturity bookkeeping; no state in which the bank owes coins it lacks.
2. **Single pool with shares.** One pool per bank, loans of any term, redemptions wait for repayments when the pool is short. More lending and simpler rules, but it brings back a waiting line, which is a bank run under another name. Rejected: it is the anti-goal.
3. **Deposit tied to one loan.** The same thing as the existing bonds. Rejected as a duplicate.

Who bears a loss on a loan funded by time deposits: the depositors, in proportion **[User]**. The alternative, the bank's wallet first, was rejected because a guaranteed principal is a promise beyond the coins held.

Who may deal with the national bank: collective actors keep custody deposits and policy loans there **[User]**. The alternative, a national bank that deals only with the state and the private banks, was rejected because it would overturn DEC-144 item 2.

How a bank stands behind a bill: it sets aside its own capital for the full face of every bill it guarantees **[User]**. The alternative, guarantees of several times the capital, was rejected because several defaults at once would leave the bank unable to keep its word, which is a promise beyond the coins held.

## 5. Actors and their money

### 5.1 Treasury and national bank (one per nation)

- **[User]** The national bank is the mint and the state's vault. It and the treasury share one wallet. This is today's `Account::BankReserve(nation)`, which already receives taxes, tolls and fees and pays state spending.
- **[User]** Only collective actors use it: companies, guilds and other groups. Households and individuals do not. The player uses it only after founding a company (DEC-056).
- **[User]** It offers collective actors a custody deposit without interest, payment from that deposit at its branches, and policy loans from the treasury's surplus.
- **[Proposal]** Custody coins are kept in a separate account per nation and are never counted as the wallet's. `spendable` becomes simply the wallet balance.
- **[Proposal]** Its branches are today's bank branches (`NodeBanks`), unchanged. Custody payments and policy loans happen there.
- **[Proposal]** Policy loans are open to the player's company, NPC facilities and NPC merchant rows. All of these belong to groups, so they are collective actors. The player as an individual and households cannot take one.
- **[Proposal]** A policy loan may use only the wallet's excess over the state reserve target (today's `state_excess`), up to a config share of it. Collateral, term, grace and seizure rules are those of today's loans.
- It keeps: state bonds, state spending, subsidies, state projects, the minted-coin distribution and the top-up of the international bank.
- It gives up: household margin credit, bill discounting, price cover, deposit interest. Deposit interest is abolished **[Proposal]**: coins that are not lent earn nothing.

### 5.2 Private banks (two per nation)

- **[User]** A private bank is an economic actor and a kind of interest group. Two are founded in each nation so that they compete. Each has a branch in every city of its nation. They sell financial products: insurance, public funds, high-interest deposits and savings.
- **[User]** The two are a **postal bank**, about half national in character, and a **trade bank**, funded mainly by private investors. Both are chosen so that private bills can be trusted. The postal bank grows its capital through its monopoly of the nation's postal network (6.12). The trade bank takes on the burden of paying promissory bills and is paid a fee for it (6.13).
- **[Proposal]** Apart from 6.12 and 6.13, both banks sell every product in this section and compete.
- **[User]** Households may use private banks.
- **[Proposal]** New group kind `KIND_BANK`. A bank's own capital is its group cash. It holds three further accounts whose coins are its customers', not its own:
  - the demand vault (demand deposits),
  - the term book (time deposits, by maturity),
  - the fund (the public fund's coins).
- **[Proposal]** A branch exists at every city-level node of the nation. Villages have none, so DEC-040 (a new player cannot borrow at first) still holds.
- **[Proposal]** Start capital: the national wallet keeps today's start share (10% of the continent's coin supply, split over its nations). The private banks of a continent together start with the same amount again (`bank.private_start_capital_permille`, 100), split evenly over the banks. The trade bank's capital and half of the postal bank's are taken from the part that today goes to households; the other half of the postal bank's comes from the national wallet's start share. So lending money at the start is about what the reserve offers today, and it is a number to tune from the measurement in section 8. Total coins at world start are unchanged.
- **[Proposal]** At the start the nation's households hold all 100 shares of the trade bank and 50 of the postal bank, as one holder per nation (the existing nation-households holder), and receive dividends by population as they do for facility shares. The treasury holds the other 50 shares of the postal bank and never sells them; their dividends go to the national wallet.
- **[Proposal]** A bank's **book capital** is its cash, plus the outstanding principal of loans, bills and margin debt it funded itself, plus its bonds at remaining face value, plus its shares at their fundamental price (no exchange premium). A change in the exchange premium alone never changes it.
- **[Proposal]** A bank is not an ordinary group in these respects: it owns no facilities and founds none; it does not follow the groups' rule for buying bonds (rule I2 replaces it); it issues no bonds and lists no shares for working cash; it does not lobby and receives no subsidy or state project; it is no merchant guild or member. Its start cash is the start capital above, not `group_start_cash`. Its profit is taxed by the existing company tax rule.

## 6. Rules

### 6.1 Full reserve

- F1 **[User]** No bank creates money by lending. A loan moves existing coins.
- F2 **[Proposal]** For each custody account (national custody, each bank's demand vault, each term bucket, each fund's cash) the coins in it equal the sum of its holders' claims on coins, every turn. A test asserts this every turn in the long runs.
- F3 **[Proposal]** A bank's own capital and its customers' accounts never pay for each other, except by an explicit rule below (fees and the interest margin, which are income of the bank).

### 6.2 Demand deposits

- D1 **[Proposal]** Demand deposits pay no interest and are never lent or invested.
- D2 **[Proposal]** National custody is open to groups and to the player's company. A private bank's demand vault is open to the player from the start.
- D3 **[Proposal]** NPCs hold no demand deposits in 4a. An NPC's cash in its own account already behaves like fully reserved money, so a deposit would add bookkeeping and change nothing.
- D4 **[Proposal]** Payments that today credit the player's national deposit (dividends, coupons, rent on plots) go to the player's account in that nation: national custody when the player has a company, otherwise the player's deposit at the private bank they chose as their main bank there (default: the lower-numbered bank). With neither, they are paid in coins to the player.
- D5 The player can still pay for goods from a deposit at a node with a branch of the bank that holds it.

### 6.3 Time deposits

- T1 **[User]** A time deposit has a fixed term, and money in it funds loans only when the loan ends before the deposit matures.
- T2 **[Proposal]** Terms are 26, 52 and 104 weeks (`bank.term_weeks`). Deposits are grouped in buckets by bank and maturity week.
- T3a **[Proposal]** Coins repaid into a bucket may be lent again under T3. Coins that find no eligible loan stay idle and earn nothing.
- T3 **[Proposal]** A loan whose last instalment is due in week E may draw on buckets that mature in week E + M or later, where M is the grace period plus the auction length (`bank.term_safety_weeks`, derived by default). It draws on the earliest eligible bucket first. Instalments and recoveries return to the bucket they came from.
- T4 **[User]** Depositors bear losses in proportion. A written-off amount reduces each depositor's principal in that bucket pro rata.
- T5 **[Proposal]** Interest is what the bucket's loans actually paid, less the bank's margin (`bank.term_margin_permille`, income of the bank). The rate a bank advertises is an estimate, not a promise.
- T6 **[Proposal]** At maturity the bucket pays out its coins to its depositors pro rata. If a loan it funded is still unresolved (overdue, in seizure or at auction), the bucket stays open for that claim alone and pays each recovery on receipt. The bank owes nothing beyond the coins received.
- T7 **[Proposal]** No early withdrawal.
- T8 **[Proposal]** Depositors: the player; NPC groups, by the rule that today makes them buy bonds (a share of cash beyond twice their starting cash); households, per node, from idle money (cash beyond `bond_keep_weeks` of wishes). A depositor picks the bank with the higher advertised rate; on a tie the lower-numbered bank. The advertised rate for a term is the bank's current loan rate, less the margin, times the share of that bank's time-deposit money of that term that was out on loan on average over the last quarter (the full share for a bank with no history).
- T9 Time deposits exist only at private banks.

### 6.4 Loans by private banks

- L1 **[Proposal]** Borrowers: the player (as an individual or a company), NPC facilities, NPC merchant rows, and households on margin. Collateral, loan-to-value, term, grace, seizure and auction rules are today's.
- L2 **[Proposal]** A term loan is funded from eligible time-deposit buckets first, then from the bank's own capital. Interest and losses are split in the proportion each source funded.
- L3 **[Proposal]** Household margin credit (DEC-131) moves from the national bank to the private banks. Margin debt has no fixed end, so it cannot be matched to a maturity; it is funded from the bank's own capital only. A market's margin debt is split between the nation's two banks by what each lent.
- L4 **[Proposal]** Bill discounting moves to the private banks. A bill has a due date, so it may be funded like a term loan.
- L5 **[Proposal]** Each lender has its own loan rate: today's formula, with the ratio taken as lendable money over lendable money plus loans outstanding, per lender. A borrower takes the cheapest lender that has the money and whose branch it can reach; on a tie the lower-numbered bank, and a private bank before the national bank.
- L6 **[Proposal]** One loan per borrower per lender, as today. The player names the lender in the loan command; NPCs follow L5. Loans are repaid in equal weekly instalments, as today.
- L7 **[Proposal]** A loss that falls on the bank's own share is a loss of its capital. Losses are booked as write-offs with the creditor named, never as coins.

### 6.5 The bank's own investing

- I1 **[User]** A bank is an investor in the share and bond markets and can grow its own capital.
- I2 **[Proposal]** Each week a bank offers, for new shares and bonds, a config share of its capital above a liquidity floor (`bank.invest_share_permille`, `bank.liquidity_floor_permille` of start capital). It takes part through the existing offers (the same path as households and groups) and holds what it buys as a group holder. Dividends and coupons go to its capital.
- I2a **[Proposal]** A bank or a fund sells shares by the path forced sales use today (back to the issuing group as far as its cash goes, then to the nation's households' idle money) and bonds by the path the player's bond sale uses. There is no other secondary market, and none is added. A bank sells only when its cash is under the liquidity floor.
- I3 **[Proposal]** A bank does not buy its own shares, its rival's shares, or bonds it issued. It never invests customers' accounts.

### 6.6 Public funds

- P1 **[User]** Rules are added that gather household investors: public funds.
- P2 **[Proposal]** Each private bank runs one fund. An investor buys units at the fund's net value per unit; the fund buys shares and bonds through the existing offers.
- P3 **[Proposal]** From 4a on, households' new buying of shares and bonds goes through the funds instead of directly. Holdings they already have stay where they are. The households' rule for how much to buy stays (idle money per node); only the destination changes, and units are held per node. Households split between the two funds by the lower fee, then the higher value growth over the last year. Companies' offers of shares and bonds are then met by the funds, the banks, the groups and the player.
- P3a **[Proposal]** A unit's value is the fund's coins plus its bonds at remaining face value plus its shares at the exchange price, over the units outstanding, taken once a week before that week's purchases and redemptions. The fund's assets belong to the unit holders alone; the bank takes only the fee.
- P4 **[Proposal]** Redemption: a household node redeems when its cash falls below its keep level. The fund pays from its coins; when short it sells holdings by the existing sale paths and pays as far as coins come in that week. The unit holder bears the price; nothing is promised.
- P5 **[Proposal]** The bank takes a yearly fee on the fund's value (`bank.fund_fee_permille`), paid weekly into its capital.
- P6 **[Proposal]** The player may buy and redeem units at a branch.

### 6.7 Price cover

- C1 **[Proposal]** Price cover for merchants (DEC-099) is sold by the private banks from their own capital: premiums in, claims out. A merchant uses a bank of its home nation that has room; the lower-numbered one on a tie. Weekly room is a share of the bank's capital, as it is a share of the reserve today.

### 6.8 Ownership and the player

- O1 **[User]** The player gains control of a bank only by buying its shares, and receives its profits as a shareholder.
- O2 **[Proposal]** A bank has 100 shares, all tradable. The price is the bank's book capital per share times the premium of the nation's stock exchange. The player buys from and sells to the nation's households at a branch of that bank, with a new pair of commands. A sale by the player is filled only as far as the households' idle money goes that week; the rest is refused.
- O3 **[Proposal]** A bank pays out a share of each quarter's profit as dividends by share (`bank.dividend_permille`).
- O4 **[Proposal]** With more than 50 shares the player controls the bank and may set, within config bounds: the time-deposit margin, an offset on the loan rate, the dividend share and the investing share. Without a controlling player the config defaults apply.
- O5 **[User]** The player uses the national bank only after founding a company. Before that, national-bank commands are refused.

### 6.9 A bank in trouble

- B1 **[Proposal]** A bank whose book capital is below a floor (`bank.min_capital_permille` of its start capital, 100) stops new loans, new investing and new price cover. Customers' accounts are untouched: deposits can be withdrawn, buckets pay out, the fund redeems.
- B2 **[Proposal]** After `bank.resolution_weeks` below the floor the bank is recapitalised: its shares are cancelled, the nation's households pay in the start capital (as far as their idle money goes) and receive the new shares. Group rows are never removed, so the bank continues under the same number. A player who held shares loses them.

### 6.10 Financial events

- E1 **[Proposal]** The bank run is removed: demand deposits are fully held and time deposits cannot be withdrawn early. The withdrawal limit and the reserve drain go with it. A save with a run in progress ends it at load.
- E2 **[Proposal]** A credit crunch still follows a stock burst and stops new loans, margin credit, bills and state bond sales in that nation, at both private banks and at the national bank.
- E3 **[Proposal]** The rate spike is kept. Published figures per nation become the totals over its three lenders.
- E4 **[Proposal]** The burst trigger "bank cover under its floor" (`finance.run_cover_permille`, off in shipped data) is removed. Tests that pin it are rewritten.

### 6.11 Saves

- M1 Saves from before 4a do not load, and no migration is written. The engine already refuses a save whose data hash differs (`simulation.rs`, `tests/old_save.rs`), and 4a changes the data. This is today's behaviour for every data change.
- M3 New state may live in new sections, because M1 already refuses older saves. An existing section whose layout changes gets a new version number.

### 6.12 The postal bank and the postal network

- N1 **[User]** The postal bank holds the monopoly of the nation's postal network and grows its capital from it.
- N2 **[Proposal]** There is a post office at every populated node of the nation, villages included. A village post office does postal business only (N3, N4); deposits, loans and funds stay at city branches, so DEC-040 holds.
- N3 **[Proposal]** Postage. Each week the households of every node and every group based in the nation pay postage to the postal bank's capital: a config amount per head for households and per facility or merchant row for groups (`post.postage_*`). The income follows the territory and population the network serves.
- N4 **[Proposal]** Postal money order. Anyone, the player included, may hand coins in at one post office and have them paid out at another post office of the same nation, for a fee (`post.order_fee_permille`) that is income of the postal bank. The coins are held in full in a postal transit account until paid out (F2 applies). An order across nations or continents is not offered in 4a.
- N5 **[Proposal]** Bills payable at the post. A bill may name a post office as its place of payment; the postal bank collects from the issuer there on the due date and pays the holder at the holder's post office, for the money-order fee. It collects only; it does not guarantee.
- N6 **[Proposal]** When the postal bank invests its own capital (I2) it takes state bonds of its own nation first.
- N7 **[Proposal]** The player can hold at most 50 shares of the postal bank and so cannot control it (O4 does not apply to it). The config defaults set its policy.
- N8 **[Proposal]** When the postal bank is recapitalised (B2), the national wallet and the households each pay in half, as far as the wallet's excess and the households' idle money go.

### 6.13 The trade bank and bill guarantees

- G1 **[User]** The trade bank takes on the burden of paying promissory bills and receives a fee. It guarantees only as much as the capital it has set aside.
- G2 **[Proposal]** Only the trade bank guarantees bills. At the issuer's request it guarantees a bill for a commission paid at issue (`bills.guarantee_fee_permille`, a range; the rate rises with the issuer's past defaults and falls with collateral cover).
- G3 **[Proposal]** For each guaranteed bill the bank moves the full face from its capital into a guarantee reserve. That reserve is not lent, invested or counted when the bank's lending money is worked out. A test asserts every turn that the reserve is at least the face of all guaranteed bills outstanding.
- G4 **[Proposal]** When the issuer pays on the due date, the reserved amount returns to the bank's capital. When the issuer does not, the bank pays the holder the face from the reserve on the due date and takes over the claim on the issuer with its recourse and collateral (DEC-143, user approval of 2026-12-09). What it cannot recover is a loss of its capital.
- G5 **[Proposal]** Large bills go through the bank. A bill whose face is above a threshold (`bills.guarantee_required_face`) may be issued only with a guarantee. Smaller bills may still be issued without one, with recourse, as today.
- G6 **[Proposal]** A guaranteed bill is discounted without the borrower's own collateral check, at the lender's ordinary discount; the guarantee stands in its place.
- G7 The player's bills stay closed (DEC-102). The player takes part as a shareholder of the trade bank.

## 7. Statistics

- New accounts for national custody and for each bank's demand vault, term book and fund, in the financial sector (S12). A private bank's capital is its group account; the kind maps to S12.
- The coin-conservation total and the balance identity test count the new accounts.
- Evidence series are added next to bonds, deposits and loans: time deposits by bank, fund units, custody deposits, loans by lender. The existing per-nation series keep their place and meaning (the nation's total); the split by lender is extra.
- Write-offs name the creditor: the bank's capital or a term bucket's depositors.
- Published statistics per nation: loans by lender, time deposits, fund value, bank capital.

## 8. What done looks like

- F2 holds every turn in the 30-year runs on three seeds.
- Coin conservation and the balance identity hold every turn.
- A focused test for each rule group in section 6, written first.
- A 30-year report on three seeds, as observations and not as pass marks: loans by lender, time-deposit and fund balances, bank capital paths, recapitalisations, facility bankruptcies, household consumption met, write-offs by bearer. The same figures from the base commit are shown beside them.
- Fixtures re-recorded once at the end, with the reason.
- `Docs/GDD/03_Decisions.md` gets a new decision that records the user's choices here and amends DEC-131 (lender of margin credit) and the banking rules it replaces; `SYS_BANKING.md` and `02_Data_Formats.md` follow.

## 9. Where the code stands today (branch `codex/plan3-impl`, 2026-12-13)

- `agents/banks.rs:11-21`: `BankState` holds `reserve` and `player_deposit` per nation. `spendable = reserve − player_deposit` (`:125`). Only the player has a deposit.
- `money_ledger.rs:64-71`: the state's account is `Account::BankReserve(nation)`. There is no separate treasury.
- Loans out of the reserve: player loan `commands/bank.rs:255-272`; NPC loans `bank_npc.rs:70-107`; margin credit `asset_markets.rs:364-390`; bill advances `credit/secured.rs:240-246`; short buy-back `shorts.rs:154-165`.
- Deposit interest: `bank_system.rs:162-175`. Bank run drain: `finance_system.rs:265-275`.
- Price cover: `merchants/job_sales.rs:97-158`.
- Group kinds are `u8` constants at `agents/groups.rs:13-20`; `group_start_cash` has four entries; kinds are matched at `stats/account.rs:38-44`, `bond_desk.rs:43-48`.
- Shares: `ShareTable` (`securities.rs:10-18`); a group holder is paid but nothing writes such a row yet (`production/upkeep.rs:294-299`).
- Bonds: `BondTable` (`credit.rs:34-43`); offers in `bond_desk.rs`.
- One bank per nation is assumed everywhere: the nation index is the lender id in `LoanTable`, `NpcLoanTable`, secured bills and `AssetMarkets.debt`.
- The merchant, production and market-subsidy jobs take the whole `reserve` column into buffers (`merchants/state.rs:50`, `production/mod.rs:162`, `production/job/output.rs:226`).
- `Account` variants and their wire tags: `stats/account.rs:10-25`, `stats/save.rs:688-693`.
- Tests that pin today's bytes: `tests/agents_finance.rs:144-147`, `tests/build.rs:125`.

## 10. Order of work (for the plan)

1. Wallet split: national custody apart from the wallet, deposit interest and bank run removed, national-bank commands gated on the player's company.
2. Private banks: the group kind, seeding and start capital, branches, demand deposits, lender ids that are no longer the nation index.
3. Loans, margin credit, bills and price cover moved to the private banks, funded from capital only.
4. Time deposits with maturity matching, and their use in loans.
5. The bank's own investing, then public funds.
6. Bank shares, dividends, control and recapitalisation; player commands and views.
7. Statistics, measurement report, fixtures, GDD.

Steps 1 to 3 each leave a working game. The economy may change at each step; the change is measured and reported, not held to the old figures. The web screens for the new commands are part of step 6; their layout is settled with the user when that step is planned.

The postal network (6.12) joins step 2. Bill guarantees (6.13) join step 3.

## 11. Left to the builder

- Names of types, accounts, config keys and files.
- How lender ids are encoded, and how the buffered jobs carry the wallet.
- The representation of term buckets and fund units, under the save rule M3; where bank shares are stored.
- Rounding, with remainders going to a named account so that F2 and coin conservation hold.

## 12. Historical cases behind 6.12 and 6.13

Looked up on 2026-12-13. They are models for the rules, not claims about the game world.

| Case | What happened | Rule it supports |
|---|---|---|
| Thurn und Taxis imperial post (monopoly confirmed 1595, hereditary 1615, ended with the Empire in 1806; private until 1867) | A family ran the post under an imperial monopoly; postage was its main income and fell as districts were lost. | N1, N3: a postal monopoly as a source of capital that follows the territory served |
| Post Office Savings Bank, Britain (1861) | Small savers' deposits, with yearly and total caps, were handed to the National Debt Commissioners and invested in government securities. | The half-national character; N6 |
| Japanese postal service (money orders January 1875, savings May 1875) | Remittance and savings were added to the mail; from 1878 the deposits went to the Ministry of Finance. | N4; the half-national character |
| Austrian Postal Savings Bank (opened 1883; postal cheque 1887) | Payments were made between accounts across the post-office network. | N4, N5 |
| Bank of Amsterdam (1609) | A full-reserve exchange bank; the city required bills of 600 guilders or more to be paid through it. | F1, G5 |
| London accepting houses (from the eighteenth century) | A house accepted a merchant's bill, so guaranteeing it against default, for a commission of about one to five per cent that reflected the merchant's standing. | G1, G2 |

Sources: Wikipedia, "Thurn-und-Taxis Post" and "Kaiserliche Reichspost"; Post Office Savings Bank Act 1861 (Irish Statute Book); Grace's Guide, "Post Office Savings Bank"; Japan Post Bank company history; Wikipedia, "Österreichische Postsparkasse"; Quinn and Roberds, Federal Reserve Bank of Atlanta working papers on the Bank of Amsterdam; Wikipedia, "Accepting house"; Bank of England Quarterly Bulletin 1961, "Commercial bills". The Austrian cheque date differs between sources (1883 or 1887). No revenue figures were found for the Thurn und Taxis post.
