# Plan 4a design: full-reserve banking, the national bank and private banks

**Amended 2026-12-23** (approved by the user): section 4 of the [merchant exits design](2026-12-23-merchant-exits-design.md) changes the rules marked below. The last section lists them.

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
- The share count of a bank, a facility or a venture changes only by a paid issue, a bonus issue, a consolidation or a cancellation, each a separate event.

Non-goals (later work)
- National coins, minting rules, exchange and the international bank: 4b. The international bank and the exchange command stay as they are.
- Credibility, debasement, recoinage, newspapers on money: 4c.
- New insurance products beyond the existing price cover. Guild trip insurance is unchanged.
- Shares of a whole company or group and a right of earlier holders to take up new shares.
- Founding, merging or closing banks by the player. **[User]**: this changes only with a later finance update.
- Repair of the six baseline test failures and 81 Clippy errors left by Plan 2. **[User]**: re-checked after Plan 4 is complete, so after 4c.

Anti-goals
- A waiting line for deposits. If a depositor can be told "your coins are not here yet" for money that was promised on a date, the design has failed, whatever it is called.
- Coins created or destroyed by a banking rule. Only minting creates coins (DEC-061).
- A guarantee by the state or a bank of a time deposit's principal or of a fund's value.

## 3. Constraints

- Built on the finished Plan 3 code (branch `codex/plan3-impl` and what follows it), not on `rust-port` at `33c60bb`. Line references in section 9 were re-checked at cc94211 (`claude/clippy-limits`) on 2026-12-19; Task 0 checks them once more at the base.
- Golden-hash equality is not a gate (user decision 2026-12-08). Fixtures are re-recorded where a step says so. Gates are the balance identity test, coin conservation, each step's tests, and "no new failures beyond the known baseline list, no new Clippy diagnostics" (Planner rulings R-4, R-6 of Plan 3).
- The web turn budget is abolished; the full computation is still required. The bench is run only when the user asks (agent rule 16).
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
- **[Proposal]** At the start each bank has 10,000 shares (`bank.shares`). The nation's households hold all of the trade bank's and half of the postal bank's, as one holder per nation (the existing nation-households holder), and receive dividends by population as they do for facility shares. The treasury holds the other half of the postal bank's shares and never sells them; their dividends go to the national wallet.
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
- D3 **[Proposal]** NPCs hold no demand deposits in 4a. An NPC's cash in its own account already behaves like fully reserved money, so a deposit would add bookkeeping and change nothing. **[Changed, DEC-159]** Merchants are the first NPCs with coins in the vault of a private bank, on the player's terms: robbers cannot take what lies there.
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

- L1 **[Proposal]** Borrowers: the player (as an individual or a company), NPC facilities, NPC merchant rows, and households on margin. Collateral, loan-to-value, term, grace, seizure and auction rules are today's. **[Amended 12-23: A27]**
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
- P3b **[User 12-14]** New shares are taken up by the funds. Where O7, B2, K4, K5 and K4a say that the households take the new shares of a paid issue, the funds take them, with the money the households put into them; a fund holds them for its unit holders. **[Proposal]** Each fund takes as far as its coins go, the fund with more coins first; a bank's own fund may take its bank's shares, because a fund's assets belong to the unit holders (P3a). The households' own holdings still grow in two cases only: a sale by I2a, and shares sold short to them (DEC-133).
- P3a **[Proposal]** A unit's value is the fund's coins plus its bonds at remaining face value plus its shares at the exchange price, over the units outstanding, taken once a week before that week's purchases and redemptions. The fund's assets belong to the unit holders alone; the bank takes only the fee.
- P4 **[Proposal]** Redemption: a household node redeems when its cash falls below its keep level. The fund pays from its coins; when short it sells holdings by the existing sale paths and pays as far as coins come in that week. The unit holder bears the price; nothing is promised.
- P5 **[Proposal]** The bank takes a yearly fee on the fund's value (`bank.fund_fee_permille`), paid weekly into its capital.
- P6 **[Proposal]** The player may buy and redeem units at a branch.

### 6.7 Price cover

- C1 **[Proposal]** Price cover for merchants (DEC-099) is sold by the private banks from their own capital: premiums in, claims out. A merchant uses a bank of its home nation that has room; the lower-numbered one on a tie. Weekly room is a share of the bank's capital, as it is a share of the reserve today.

### 6.8 Ownership and the player

- O1 **[User]** The player gains control of a bank only by buying its shares, and receives its profits as a shareholder.
- O2 **[User]** A bank's shares are small units, so that a holding can be built up in steps. **[Proposal]** A bank starts with 10,000 shares (`bank.shares`), all tradable; with a capital of about 500,000 one share is about 50 coins, a tenth of the player's starting cash. The price of a share is the bank's book capital over its shares outstanding, times the premium of the nation's stock exchange; it is a fraction, not a whole number of coins. The player buys from and sells to the nation's households at a branch of that bank, with a new pair of commands. A sale by the player is filled only as far as the households' idle money goes that week; the rest is refused. Facility shares keep their own count (`facility.shares`, 100).
- O3 **[Proposal]** A bank pays out a share of each quarter's profit as dividends by share (`bank.dividend_permille`).
- O4 **[Proposal]** With more than half of a bank's shares outstanding the player controls the bank and may set, within config bounds: the time-deposit margin, an offset on the loan rate, the dividend share and the investing share. Without a controlling player a trade bank follows the policy of its type (DEC-158, B1): expander, prudent or matcher. The postal bank keeps the config defaults.
- O5 **[User]** The player uses the national bank only after founding a company. Before that, national-bank commands are refused.
- O6 **[User]** The number of a bank's shares changes in three ways, which are kept apart: an issue, a consolidation and a cancellation. An issue is either a paid issue or a bonus issue. Each is its own event and is shown to the player. The same holds for ordinary companies (6.14).
- O7 **[Proposal]** Paid issue. The bank sells new shares for coins, and the coins enter its capital. Earlier holders keep their shares; their part of the bank shrinks. In 4a a bank's paid issue happens only under B2. The player's first refusal follows K4a.
- O7a **[Proposal]** Bonus issue. Every holder receives new shares without payment: `share.regroup_ratio` − 1 (9) for each share held. No coins move and no holder's part changes; the price of a share falls to a tenth. A bank makes one in the week its price without the premium reaches `share.regroup_ratio` (10) times its price at founding.
- O8 **[Proposal]** Consolidation. For every holder at once, `share.regroup_ratio` (10) shares become one. No holder's part changes. A remainder under one new share is paid to its holder in coins from the bank's capital, at the price without the exchange premium. In 4a it happens only under B2.
- O9 **[Proposal]** Cancellation. Shares cease to exist, in one of two ways.
  - Buy-back: at the end of a quarter, after dividends, a trade bank whose book capital is above `bank.buyback_above_permille` (1500 **[Draft]**) of its start capital spends `bank.buyback_permille` (200 **[Draft]**) of the quarter's profit, as far as its cash above the liquidity floor goes, on shares of the nation's households at the price with the premium, and cancels them. The remaining holders' parts rise. The postal bank never buys back, because that would lift a holder over N7's half.
  - Write-off: under B2, when the capital is gone, every share is cancelled without payment.

### 6.9 A bank in trouble

- B1 **[Proposal]** A bank whose book capital is below a floor (`bank.min_capital_permille` of its start capital, 100) stops new loans, new investing and new price cover. Customers' accounts are untouched: deposits can be withdrawn, buckets pay out, the fund redeems.
- B2 **[Proposal]** After `bank.resolution_weeks` below the floor the bank is recapitalised, in the mildest way that works. Group rows are never removed, so the bank continues under the same number.
  - Book capital above zero: if the price of a share without the premium is under a tenth of its price at founding, the shares are consolidated first (O8). Then the bank issues (O7), at that price, as many shares as bring its book capital back to the start capital; the nation's households take them as far as their idle money goes. A player who held shares keeps them, with a smaller part.
  - Book capital zero or less: every share is cancelled without payment (O9), the player's included, and 10,000 new shares are issued to the households for the start capital, as far as their idle money goes.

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
- N7 **[Proposal]** The player can hold at most half of the postal bank's shares outstanding and so cannot control it (O4 does not apply to it). The config defaults set its policy.
- N8 **[Proposal]** When the postal bank is recapitalised (B2), the national wallet and the households each take half of the new shares and pay for them, as far as the wallet's excess and the households' idle money go.

### 6.13 The trade bank and bill guarantees

- G1 **[User]** The trade bank takes on the burden of paying promissory bills and receives a fee. It guarantees only as much as the capital it has set aside.
- G2 **[Proposal]** Only the trade bank guarantees bills. At the issuer's request it guarantees a bill for a commission paid at issue (`bills.guarantee_fee_permille`, a range; the rate rises with the issuer's past defaults and falls with collateral cover).
- G3 **[Proposal]** For each guaranteed bill the bank moves the full face from its capital into a guarantee reserve. That reserve is not lent, invested or counted when the bank's lending money is worked out. A test asserts every turn that the reserve is at least the face of all guaranteed bills outstanding.
- G4 **[Proposal]** When the issuer pays on the due date, the reserved amount returns to the bank's capital. When the issuer does not, the bank pays the holder the face from the reserve on the due date and takes over the claim on the issuer with its recourse and collateral (DEC-143, user approval of 2026-12-09). What it cannot recover is a loss of its capital.
- G5 **[Proposal]** Large bills go through the bank. A bill whose face is above a threshold (`bills.guarantee_required_face`) may be issued only with a guarantee. Smaller bills may still be issued without one, with recourse, as today.
- G6 **[Proposal]** A guaranteed bill is discounted without the borrower's own collateral check, at the lender's ordinary discount; the guarantee stands in its place.
- G7 The player's bills stay closed (DEC-102). The player takes part as a shareholder of the trade bank.

### 6.14 Share capital of ordinary companies

- K1 **[User]** The changes of a share count (issue, consolidation, cancellation) hold for ordinary companies as they do for banks, and a paid issue is kept apart from a bonus issue.
- K2 **[Proposal]** The ordinary companies are the two kinds whose shares the exchanges trade today: a facility (DEC-129) and a venture (DEC-132). Each gets a count of shares outstanding, which starts at today's fixed 100 (`facility.shares`, `venture.shares`). A facility's group still holds the shares no one else does. No share of a whole company or group is introduced.
- K3 **[Proposal]** Reference price. For a facility it is its price without the premium when its shares are first counted (at the start of the world, or when it is founded). For a venture it is `venture.capital` over `venture.shares`. It never changes afterwards.
- K3a **[User]** A facility's share is priced on what belongs to its holders. The price without the premium is the facility's asking price (DEC-114: the building's value, the earnings asked and its cash) less the loans outstanding against the facility (an NPC facility's bank loan, a player's loan secured on it), over the shares outstanding, and at least 1. Today the loans are not taken off, so a facility close to seizure is priced far above the residual of K9: a short sale of it is a near-certain gain and a paid issue sells at a swollen price. The asking price itself, at which a whole facility is bought and from which an auction's reserve comes, does not change. A venture has no debt.
- K4 **[Proposal]** Paid issue of a facility. Today a group feeding a facility short of working cash lists shares to the nation's households, and the coins go to the facility. That becomes a paid issue: new shares are created and sold through the same offers at the price; the group's own shares are not sold. At a premium of one, the price without the premium is the same before and after. Holders other than the group may hold at most `facility.max_outside_permille` (490) of the shares outstanding, which replaces the count of 49. Two things stay trades in existing shares and change no count: a group selling its own shares when the exchange premium is high and buying them back when it is low (DEC-131), and the player buying from the group and selling back to it (DEC-129).
- K5 **[Proposal]** Paid issue of a venture. Today a venture in port fills its capital up from the households' idle money and gives no shares for it. From 4a it issues shares for those coins, at the price, to the households of its port's nation. The player's shares stay and their part shrinks, so a wreck is borne by every holder in proportion.
- K4a **[User]** First refusal. In every paid issue (O7, K4, K5) the player, if a holder, may buy new shares in proportion to the shares held, rounded down, at the issue price. **[Proposal]** That part is set aside as a right until the end of the next turn, and the rest is sold at once as before. Taking the right up pays the issuer as the issue does. What is not taken up by then is offered to the funds (P3b) at that week's price, as a paid issue. No other holder gets a right: the funds are the buyers already, and a group or a treasury holds what the issue leaves it.
- K6 **[Proposal]** Bonus issue and consolidation. In the week a facility's or venture's price without the premium reaches `share.regroup_ratio` (10) times its reference price, every holder, the group included, receives 9 new shares for each share held. In the week it is a tenth of the reference price or less, 10 shares become one; the same check is made before a paid issue. No holder's part changes. A remainder under one new share is bought by the facility's group (for a venture, by the venture) at the price without the premium; a consolidation waits for a week in which every remainder can be paid. The new count outstanding is the sum of the new holdings; a remainder of the group's own shares is dropped without payment, so every part holds to within one new share.
- K7 **[Proposal]** What follows a count. Every holder's row and every short position change by the same ratio; a short's remainder is settled in coins from its deposit at the price without the premium. Dividends and payouts go by shares held over shares outstanding. A limit given as a number of shares (`short.max_lent_shares`) is read as a part of the starting count. The households' row already holds the shares sold short to them (DEC-133), so today the facility's owner pays dividends on shares that do not exist; from 4a the dividend on shares sold short is paid by the short seller from the deposit.
- K8 **[Proposal]** Cancellation by buy-back. At the end of a quarter a facility with outside holders whose cash is above `share.buyback_cash_permille` (2000 **[Draft]**) of the working cash asked of it (DEC-097) spends `share.buyback_permille` (500 **[Draft]**) of that excess on the nation's households' shares at the price, and cancels them. The coins come from the facility, as the coins of a paid issue go to it. A venture pays its whole profit out and never buys back.
- K9 **[User]** When a facility is lost in bankruptcy, what is left of its value is paid to its holders and then every share is cancelled. This replaces DEC-129's rule that shares stay with a facility through bankruptcy and auction. **[Proposal]** The three cases of today's code:
  - Seized by the bank and sold at auction. The loan is repaid from the proceeds as today. The rest, which today goes wholly to the previous group, is the residual: it is paid to every holder by shares held over shares outstanding, the group for the shares it holds itself. A remainder from rounding goes to the largest holder. Then every share is cancelled, and the facility starts again with `facility.shares` shares, all held by the buyer; its reference price (K3) is set anew.
  - A player's facility that goes bankrupt. **[User]** Today a family of its node takes it for the cost of refilling its cash and pays nothing for the building. From 4a it goes to the same auction as a seized facility, with a loan to repay only if one is secured on it; the residual is paid and the shares are cancelled as in the first case, the player being paid for the shares they hold themselves. As in today's auctions, when no bid reaches the reserve price the family of the node buys at the reserve price once it can pay.
  - An NPC facility that its own group refills. The facility is not lost. The coins the group pays in become a paid issue to the group at the price, after a consolidation if K6 asks for one; nothing is cancelled, and the other holders' part shrinks.
- K9a **[User]** Where shares were sold short, the holders' loss is a gain of the short seller. **[Proposal]** The households' count already holds the shares sold short to them, so they are paid the residual on those too; that part is paid by the short seller from the deposit, not by the proceeds. This closes the short position. The short seller's gain is the price at the start of the week of the bankruptcy less the residual per share, times the shares sold short; the holders of those shares lose the same amount, and both figures are recorded together. The residual per share is the residual over the shares outstanding. If the deposit cannot pay, the bank lends the rest as in today's forced buy-back. The price is the one at the start of the week of the seizure or takeover and is kept until the write-off; a facility waiting for its auction keeps its shares until it is sold. In the record the holders' loss counts the shares outstanding and the shares sold short together, so that loss less the short seller's gain is the loss on the shares outstanding. The coins a short sale brought in are kept with the position, and reduced in proportion when part of it is bought back, so the record also gives the realised gain: those coins less what was paid to close.
- K9b **[Proposal]** Debt secured on cancelled shares. The households' margin debt and the player's loans are called by today's rules in the same week. What a lender cannot collect is a write-off against its capital with the creditor named (L7).
- K10 **[Proposal]** Each change is recorded as an event that names the company and the kind, and the coins it paid to or took from the player. The player's shares view gives, for each holding, the shares outstanding and the latest change this year.
- K11 **[User]** A loss by cancellation and a gain by short sale can be traced in what is published. **[Proposal]**
  - A group's filing lists the changes of the share counts of its facilities in the quarter: the kind, the shares, the coins raised or paid, and for a write-off the proceeds, the loan repaid, the residual paid, the holders' loss at the price of K9a, the shares that were sold short, the short seller's gain against the price of K9a and the realised gain.
  - A filing's balance shows, beside equity, the part of it that belongs to holders outside the group (their shares, without those sold short, at the price without the premium). Today there is no such line, so that part is counted both in the group's equity and in the holders' wealth.
  - A group whose facility's shares were written off publishes for the four quarters after it, even with no shares or bonds outstanding, so the loss cannot leave the record with the shares.

## 7. Statistics

- New accounts for national custody and for each bank's demand vault, term book and fund, in the financial sector (S12). A private bank's capital is its group account; the kind maps to S12.
- The coin-conservation total and the balance identity test count the new accounts.
- Evidence series are added next to bonds, deposits and loans: time deposits by bank, fund units, custody deposits, loans by lender. The existing per-nation series keep their place and meaning (the nation's total); the split by lender is extra.
- Write-offs name the creditor: the bank's capital or a term bucket's depositors.
- Published statistics per nation: loans by lender, time deposits, fund value, bank capital.

## 8. What done looks like

- F2 holds every turn in the 30-year runs on three seeds.
- For every bank, facility and venture the holdings sum to the shares outstanding on every turn, and every change of a count is one of the five kinds (paid issue, bonus issue, consolidation, buy-back, write-off).
- For every write-off the residual paid equals the proceeds less the loan repaid, the short seller's gain equals the loss on the shares sold short, and coins are conserved.
- Coin conservation and the balance identity hold every turn.
- A focused test for each rule group in section 6, written first.
- A 30-year report on three seeds, as observations and not as pass marks: loans by lender, time-deposit and fund balances, bank capital paths, recapitalisations, facility bankruptcies, household consumption met, write-offs by bearer. The same figures from the base commit are shown beside them.
- Fixtures re-recorded once at the end, with the reason.
- `Docs/GDD/03_Decisions.md` gets a new decision that records the user's choices here and amends DEC-131 (lender of margin credit) and the banking rules it replaces; `SYS_BANKING.md` and `02_Data_Formats.md` follow.

## 9. Where the code stands today (cc94211, 2026-12-19)

- `agents/banks.rs:11-21`: `BankState` holds `reserve` and `player_deposit` per nation. `spendable = reserve − player_deposit` (`:125`). Only the player has a deposit.
- `money_ledger.rs:64-71`: the state's account is `Account::BankReserve(nation)`. There is no separate treasury.
- Loans out of the reserve: player loan `commands/bank.rs:258`; NPC loans `bank_npc.rs:70-107`; margin credit `asset_markets.rs:357-400`; bill advances `credit/secured.rs:200-246`; short buy-back `shorts.rs:120-165`.
- Deposit interest: `bank_system.rs:160-175`. Bank run drain: `finance_system.rs:265-275`.
- Price cover: `merchants/job_sales.rs:105`.
- Group kinds are `u8` constants at `agents/groups.rs:14`; `group_start_cash` has four entries; kinds are matched at `stats/account.rs:65`, `bond_desk.rs:43-48`.
- Shares: `ShareTable` (`securities.rs:10-18`); a group holder is paid but nothing writes such a row yet (`production/upkeep.rs:277`).
- Bonds: `BondTable` (`credit.rs:34-43`); offers in `bond_desk.rs`.
- One bank per nation is assumed everywhere: the nation index is the lender id in `LoanTable`, `NpcLoanTable`, secured bills and `AssetMarkets.debt`.
- The merchant, production and market-subsidy jobs take the whole `reserve` column into buffers (`merchants/state.rs:113`, `production/mod.rs:188`, `production/job/output.rs:284`).
- `Account` variants and their wire tags: `stats/account.rs:11-30`, `agents/intermediation/state.rs:60-105`, `stats/save.rs:994-999`.
- Tests that pin today's bytes: `tests/build.rs` (`build_matches_turn0_world_hash`, `load_then_save_is_identity`).

## 10. Order of work (for the plan)

1. Wallet split: national custody apart from the wallet, deposit interest and bank run removed, national-bank commands gated on the player's company.
2. Private banks: the group kind, seeding and start capital, branches, demand deposits, lender ids that are no longer the nation index.
3. Loans, margin credit, bills and price cover moved to the private banks, funded from capital only.
4. Time deposits with maturity matching, and their use in loans.
5. The bank's own investing, then public funds.
6. Bank shares, dividends, control and recapitalisation; player commands and views. Then the share counts of facilities and ventures (6.14).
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

## Amendments of 2026-12-23: merchant exits

| # | Old text | New rule |
|---|---|---|
| A27 | "Collateral, loan-to-value, term, grace, seizure and auction rules are today's."; "NPC facilities and merchant groups whose cash ended a week below zero borrow the shortfall" | For merchant rows: seizure also on another continent (7.1), an end to the overdue loan (7.2), no loan on the list of bankrupts, while dormant or in the wait after a write-off (6.1, 6.6, 7.3). The rest stands. |

Section numbers are those of the design.
