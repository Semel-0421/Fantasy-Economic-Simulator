# Participants of the economy and the links between them

Read from the code on 2026-12-27, at `rust-port` `bec48ebe`. Nothing was built, run or measured. Parts 1 and 2 of the order for participant dispositions; the design built on them is `Docs/superpowers/specs/2026-12-27-participant-dispositions-design.md`.

**The user's order (2026-12-27):** "신규 세션 열어서 게임이론식 경제참여자의 분류별로 성향을 분류하여 나누게하는 플랜 기획함. 기획 이후 적용은 밸런스 패치단계 직전에 구현함. 현재 기억하는 바로는 상인, 도매상, 길드, 회사, 은행, 귀족, 왕족 등이 있음. 유기적으로 이어지는 경제 참여자들 중 연결이 이어지지 않는 참여자가 있는지도 같이 체크함."

**How sure.** *Checked*: I read the lines myself. *Reported*: a reading helper gave file and line, I did not read them again. "No caller" means a text search over `engine/` without the tests found none. Paths are under `engine/fes-sim/src/` unless they start with another folder. Line numbers move with the repairs now being joined.

## 1. Short answer

- The user's seven kinds are all in the code. **Eleven more act in it**: trading companies, carriers, private enterprises, state enterprises, facilities, funds, sea ventures, households, the treasury (which is also the national bank), the crown purse and the mint. The player is one more.
- **No kind is cut off on every side.** Five are cut off on one important side: the wholesaler, the crown purse, the noble houses, most guilds, and the household as a deciding party (section 5.1).
- **The larger gap is reaction.** Coins and goods are well connected. Few participants react to what another one chose: merchants (stock already taken, prices), facilities (offers compared), depositors (the better of two banks), noble vassal and lord (aid withheld). Nobody else does (section 5.2).
- **Dispositions exist today for two kinds only**: merchants (nine traits) and facility owners (aid habit).

## 2. Who takes part

`GroupTable` is the table of organisations (`agents/groups.rs:14-27`).

| Participant | Korean | In the code | How many | Owns |
|---|---|---|---|---|
| Merchant | 상인 | row of `AgentTable`, `agents/merchants/` | set by data | coins, cargo, vehicle, goods on consignment, loan, bills; perhaps a stake in a company |
| Wholesaler | 도매상 | group kind 4 | at most one per market, only where opening stock lay | coins (0 at the start), stock |
| Trading company | 무역회사 | kind 5 | founded by merchants, each quarter | coins, stock on shelves of other markets, stakes of partners |
| Carrier | 운송업자 | kind 6 | the same | coins, stakes of partners |
| Company | 회사 | kind 0 | `companies_per_nation` (2) per nation | coins, facilities of the secondary tier, bonds, deposits |
| Private enterprise | 민간기업 | kind 3 | one per place that needs one | coins, the other facilities of its place, bonds, deposits |
| State enterprise | 국영기업 | kind 2 | one per nation | coins, state-owned facilities |
| Guild | 길드 | kind 1 | one per city and category of goods made there | coins, bills, bonds, deposits; no facility |
| Facility | 시설 | row of `FacilityTable` | set by data and founding | coins, inputs, output, debts; has an owner group |
| Postal bank | 우체국 은행 | kind 9 | one per nation | deposits, bills, loans, bonds; half state-owned |
| Trade bank | 무역은행 | kind 10 | one per nation | the same; private |
| Fund | 펀드 | `FundTable`, `agents/private_banks/fund.rs` | one per private bank | coins, bonds, shares, venture shares, short positions |
| Sea venture | 원정대 | `agents/ventures.rs` | up to 3 per continent | coins, cargo at sea |
| Household | 가계 | one purse per place, `HouseholdCash` | one per place | coins, deposits, shares, bonds, fund units, hoards |
| Noble house | 귀족 | `NobleState`, one per city and village | one per place | coins, treasure |
| Royal house | 왕족 | `NobleState`, the row of the nation | one per nation | coins, treasure |
| Crown purse | 왕실 금고 | `Fiscal.crown`, `economy/fiscal.rs` | one per nation | coins, treasure |
| Treasury, also the national bank | 국고·국가은행 | `BankState`, `Account::BankReserve` | one per nation | coins, bullion, loans, its share of the postal bank |
| Mint | 조폐국 | `economy/coinage*.rs` | one per nation | no purse; the bullion is the treasury's |
| Player | 플레이어 | commands under `commands/` | one | anything above through commands |

Closed companies (7) and the estates of companies (8) and merchants (11) settle old claims and decide nothing.

**What "wholesaler" is in the code.** One organisation per market that buys goods for its own money from merchants, estates and banks that sell seized goods, and sells them to households. It is not an agency. An *agency* is a contract by which a trading company sells a facility's goods on a shelf in another market, the facility keeping title (`agents/intermediation/agency.rs`). *Remote sale* is the facility's weekly comparison of selling here, to a trading company, through an agency, by an outside carrier or with its own hired merchant (`agents/facilities/remote_sale/`).

## 3. What each one decides

"Same for all" names what every member of the kind shares today, so what a disposition could vary. "Reacts to" names whose choice it reads.

| Who | Decision | Where | How often | Same for all | Reacts to |
|---|---|---|---|---|---|
| Merchant | where to go, what to buy, how much | `agents/merchants/job_search.rs:89,345,415` | weekly | reserve weeks, routes judged | prices, stock earlier rows left, tolls, danger. Traits: spend share, least margin, range |
| | sell or carry on | `job_sales.rs:28`, `job_carry.rs:22` | weekly | | prices, buyers' coins |
| | take a posted request | `job_requests.rs:115,279` | weekly | | requests |
| | insurance, guards, price cover | `job_trip.rs:262`, `job_sales.rs:151` | per trip | price of each | danger. Trait: loss aversion |
| | join an association | `agents/merchant_membership.rs:44` | yearly | chance 30%, always the richest, never leaves | nobody |
| | better vehicle | `merchant_vehicles.rs:120` | yearly | coins against price | nobody |
| Wholesaler | bid for goods | `economy/markets.rs:160-285` | weekly | least margin | shelf stock, household coins |
| Trading company | offer an agency or a purchase | `intermediation/agency/offer.rs:139-670`, `economy/settlement.rs:56` | weekly | commission is the lowest that still gains, 12 weeks, penalty 20% | stock ahead of it; no rival's offer |
| Carrier | freight quote | `intermediation/carriage/quote.rs:205-320` | per load | the lowest that still gains; no markup | nobody |
| Both | pay out or keep | `intermediation/partnership/quarter.rs:35` | quarter | reserve 13 weeks, all else paid out | nobody |
| | dismiss a member | `partnership/marks.rs:90` | weekly | loss 3, stall 13, idle 26 weeks | the member's result |
| | found, change trade, move seat | `hiring/succession.rs`, `relocation.rs:152` | quarter | highest expected gain | taxes, forecasts |
| Facility | how much to make | `production/`, `demand_forecast.rs:401` | weekly, quarterly plan | same cut for all makers of a good | expected demand, stock |
| | where to sell | `facilities/remote_sale/quotes.rs:501-931` | weekly | highest receipt | every offer made to it |
| | inputs, aids | `production/job.rs:699`, `production/job/aid.rs:30` | weekly | weeks of stock | prices. Habit of the owner, for aids |
| Owner (company, private enterprise) | found, enlarge, change use | `agents/investment.rs` | yearly | payback 8 years; only the richest private enterprise of a place is asked | prices, plans of others at that market |
| | top up a facility | `agents/credit_system.rs:582-660` | weekly | 4 weeks of upkeep and inputs | nobody |
| | issue or buy back shares | `agents/asset_markets.rs:603-690` | weekly | at 130% and 80% of worth | market mood |
| | idle coins into bonds or deposits | `agents/bond_desk.rs:28-112` | weekly | one share of what is above the start sum | better of two banks; news |
| | lobby | `agents/policy_system.rs:321` | yearly | 5% of coins | nobody; the stance comes from its own trade |
| Guild | cover a trip, support a member, buy a bill | `merchants/job_trip.rs:262`, `merchant_membership.rs:142`, `credit/secured.rs:966` | event | fixed premium, share, order | nobody |
| Private bank | loan rate | `agents/finance_system.rs:208` | quarter | one curve | its own reserve only |
| | deposit margin, payout, share invested | `private_banks/shares.rs`, `invest.rs`, `term.rs:588` | week, year | constants; only the player's bank may differ | nobody |
| Fund | what to buy, when to bet on a fall | `asset_prices.rs`, `private_banks/fund_shorts.rs` | weekly | share of coins; no test of price or yield | news, market heat |
| Venture | sail, what to bring | `agents/ventures.rs` | per voyage | best good above a margin | far prices |
| Household | what to buy | `economy/markets`, `demand` | weekly | one demand rule | prices, coins |
| | deposit, custody, hoard, unit | `bond_desk.rs`, `economy/national_credibility.rs`, `hoards.rs`, `fund.rs` | week, year | constants | trust in the state, coin quality, last year's fund growth |
| | move | `agents/migration_system.rs` | yearly | one rule | work and coins elsewhere |
| Noble house | spend, protect, aid the lord, buy treasure, pay a town's request | `agents/nobles.rs:285-380`, `economy/treasure_demand.rs`, `requests/town.rs` | week, year | 2%, 50%, 20%, 10% | aid withheld for a year when the lord did not pay |
| Royal house | the same rule as a noble house | the same | the same | the same | the same |
| Crown | help the treasury | `economy/fiscal.rs:493`, `economy/emergency.rs:183` | weekly, and in an emergency | gives all the treasury lacks to its target, plus arrears | the treasury's need |
| | buy treasure | `treasure_demand.rs:26` | weekly | 5% of the purse, state first | nobody |
| Treasury | wages, projects, subsidies, defence, mining rights, tariffs, licences | `state_spending.rs`, `state_projects.rs:196`, `subsidies.rs`, `defense.rs:62`, `mining_rights.rs`, `policy_system.rs:429` | week, year | each a fixed share of the same excess | own prices and own lobby; no other nation |
| Mint, bonds, recoinage | money path, strike, debasement, bond sale | `economy/coinage.rs`, `debasement.rs:31`, `recoinage.rs:36`, `credit_system.rs:211` | year, week | **rules, not choices** | |

## 4. The web of flows

The row gives to the column. **g** goods, **c** coins, **w** work, **k** credit, **s** shares, bonds or deposits, **·** nothing found. Owners are companies and private enterprises. Built from the code reading; *reported* except where section 5 says otherwise.

| gives \ to | House-hold | Mer-chant | Whole-saler | Trading co., carrier | Facil-ity | Owner | Guild | Banks, funds | Ven-ture | Noble, royal | Crown | Trea-sury |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **Household** | moves | c | c | c w | c w | c | · | c s | c | c | · | c s |
| **Merchant** | g c | g | g | w c g | g w | c | c | c | g | c | g | c |
| **Wholesaler** | g | c | · | c | g | · | · | c | · | · | · | · |
| **Trading co., carrier** | g c | c | g | c | c w | · | c | c | · | c | · | c |
| **Facility** | g c | c | g | g c | g c | c | c | c | g | c | g | c g |
| **Owner** | c | c | · | · | c | · | · | s c | · | · | c (state enterprise) | c s |
| **Guild** | · | c k | · | c k | c k | s | · | s | · | · | · | c s |
| **Banks, funds** | c | k | · | k | k | k | c | s | c k | · | c (postal) | k c |
| **Venture** | c | c | · | · | c | · | · | c | · | · | · | c |
| **Noble, royal** | c | c | · | · | c | · | · | · | · | c | · | · |
| **Crown** | · | c | · | · | c | · | · | · | · | · | · | c |
| **Treasury** | c | c | · | · | c | c | · | k c | · | c | c | through the reserve between nations |

How to read it:

- **Wholesaler**: the row and the column hold trade only. No tax, wage, dividend, vote or saving.
- **Guild**: no entry with households, and none with the makers whose trade gives it its name, except insurance and bills.
- **Noble, royal** and **crown**: no entry with banks, owners, ventures. The two royal purses, royal house and crown, have no entry with each other.
- **Information**: prices are read by nearly all. News is read by buyers of securities and by the queue for NPC loans. Statistics reach participants only through news. The harvest forecast is read by screens only.

## 5. What is not connected

### 5.1 Participants cut off on one side

| # | Finding | Evidence | Sure |
|---|---|---|---|
| L1 | **The wholesaler is a place where coins stop.** It earns by resale and only ever buys goods. Nobody owns it, it pays no tax, wage or dividend, buys no bond, holds no deposit, has no vote. Its gains pile up. Nothing competes with it and no new one can start; a market without opening stock never has one. Its fees are 0 in the data. DEC-143 and the statistics design leave its owner open. | `groups.rs:141-150`; `bond_desk.rs:59-68`; `policy_system.rs:304-308`; `intermediation/tax/scope.rs:36-60`; `income_tax.rs:374-388` taxes households, facilities, merchants; `start/balances.rs:134`; `fes-data/src/config/mod.rs:181`; `specs/2026-12-08-statistics-office-design.md:259` | checked; how much piles up is not measured |
| L2 | **Two royal purses that never meet.** The royal house has tax income and spends it like any noble. The crown purse gets the mint's gain, the state enterprises' levy and the postal bank's dividend, fills each week what the treasury lacks to its target plus its arrears (a free gift, the stopgap of 12-23 "until the rules of character exist"), helps in an emergency, and spends 5% a week on treasure while the state is well off. Nothing passes between it and the royal house, and nothing in it is a choice. | `nobles.rs:285-330`; `fiscal.rs:493-537`; `emergency.rs:183`; `treasure_demand.rs:26-49`; every use of `CrownPurse` | checked |
| L3 | **Noble houses stand outside capital and politics.** No deposit, bond, loan, share, facility or harvest; no vote although they are lords. The user's word of 12-22 (houses lend to the state by character) and the manor stage are not built. | no use of `Account::Noble` in any bank, bond, share or policy file | checked |
| L4 | **Most guilds do little.** The guild that insures is the first row of its city whatever its trade; members go to the richest guild of the city. A guild that is neither gets no premium and no fee, and lives on its start sum, bills and deposits. The split into craft and merchant guilds (DEC-143) is not built: no quality, no entry rule, no tie to the makers of its trade. | `groups.rs:292-300`; `merchant_membership.rs:108-130` | checked; which guilds are idle is not measured |
| L5 | **Households save by one rule and never trade for gain.** Each week they put part of their idle money into a term deposit and into fund units, and take it out only when short (`private_banks/fund.rs`, `step`). They never sell because a price is high, and never post a request. A hungry town asks only if a noble house up the chain has coins; with an empty purse nobody asks. No political voice. | `requests/town.rs:196-262`; `asset_prices.rs`; `policy_system.rs:304` | checked (requests), reported (securities) |

### 5.2 Decisions that react to nobody

| # | Finding | Evidence | Sure |
|---|---|---|---|
| R1 | Two private banks of a nation never look at each other's loan rate; each reads its own reserve. The borrower takes the cheaper one, but the rate changes neither whether nor how much it borrows. Depositors do choose the better rate. | `finance_system.rs:208-214`; `bank_npc.rs:82,504`; `term.rs:646` | checked, reported (borrower) |
| R2 | Funds all take the same fee; households choose by last year's growth and then by row. Funds buy new issues without looking at price or yield. | `fund.rs` `chosen_fund`; `asset_prices.rs:486` | checked, reported |
| R3 | Carriers and trading companies ask the lowest price that still gains, so competition cannot lower it and a good name cannot raise it. The place where a carrier's past faults would enter the quote is always empty. | `quotes.rs:480` passes `CarriageFaultForecast::default()`; `offer.rs:541-543` | checked |
| R4 | Supply contracts are signed for both sides by rule; the seller has no yes or no. | `contract_system.rs:642-700` | checked |
| R5 | No nation reads another nation's tariff, tax, subsidy, defence or coin. They meet only through formulas of the continent (money path, bids for metal, standard coin). There is no war or treaty. | search over `engine/`; `policy_system.rs:192-354` | reported |
| R6 | Each year about 5% of the merchants draw a new type whatever their own result; only the average of a type counts. | `merchant_generation.rs:60-73` | checked |
| R7 | Guilds, companies and private enterprises lobby with the same 5% whatever others spend; nobody rides free on purpose. | `policy_system.rs:321` | checked |
| R8 | Wages: one weekly wage for every employer, so no bargaining. | `labor.weekly_wage` | reported |

### 5.3 Built, but switched off or without effect in the shipped data

| # | What | Evidence | Sure |
|---|---|---|---|
| S1 | The yearly vote on the company tax is counted and thrown away: its step is 0. | `policy_system.rs:610-619` | reported |
| S2 | The licence price moves by lobbying, but only the player pays it; NPC licences are a draw. | `commands/licenses.rs:76` | reported |
| S3 | Merchants' rumours and shared price memory: `merchants.rumors` is in no data file. | `fes-data/src/config/defaults.rs:413` | checked |
| S4 | Closing of loss-making facilities: 999 years. Random finance events: 0. Known and decided (DEC-065 follow-up). | `data/*/config.csv` | checked |
| S5 | `credit.bill_sale_discount_permille` is read from the data and used by nothing. | `fes-data/src/config/credit.rs:14` | checked |
| S6 | Guidance signals of the player's deeds are stored, faded and saved; nothing reads them. | `agents/guidance.rs:90-97` | checked |
| S7 | A broken noble contract raises an event that nobody but the record reads. | `nobles.rs:354`; `event_record.rs:140` | checked |

### 5.4 Named in documents, missing in code

Nobles and the crown placing money with the treasury by character (user 12-22, 12-24); harvest and corvée between village and lord (seasons, manor and patronage plan, stages 2 and 3); two kinds of guild (DEC-143); an owner of the wholesaler (statistics design section 12); every kind of group may invest (DEC-065; guilds do not); profit-share bargaining between employer and merchant; a merchant bank, a broker, a separate insurer (all "later" in the review of 12-08); war (P19). All but the first are planned elsewhere or set aside, so the design does not take them up.

## 6. For the lead: faults and leftovers

Nothing was repaired here. **A** looks like a plain fault, **B** is a rule somebody should decide, **C** is dead code or data.

| # | What | Class |
|---|---|---|
| F1 | The insurer of a city is the first guild row, so its trade is an accident of the order goods were read in, and one guild carries every claim of the city (the open claims noted in the log on 12-26 sit there). | B |
| F2 | The wholesaler's coins have no way out (L1). Worth one measurement: sum of wholesalers' coins by year. | B, measure first |
| F3 | Fitness of merchant types counts a member's own coins, which may be the company's money, and leaves out pooled rows and yet redraws them. | B |
| F4 | A fund counts its venture shares in its value but can never sell them, so a large redemption may not be payable. DEC-145 names the limit; F4 is here because the size is unknown. | B |
| F5 | A consignor can never take goods back from an agency: `agency::recall` has no caller. | B |
| F6 | `private_banks/invest.rs:1` says a bank buys new shares through `list_shares`; `take_issue` says a bank buys none (`asset_prices.rs:486`). One of the two is wrong. | A, text or code |
| F7 | `credit.state_debt_permille` works only as on or off. | B |
| F8 | No caller: `record_cash_settled_units`, `queue_quarter_hire`, `queue_quarter_release`, `queue_quarter_role`, `queue_quarter_company_exit`, `opening_employment`, `select_carriage`, `place_buy_order`, `cancel_buy_order`; used by tests only: `choose_lender`, `issue_bill`, `place_shelf`. Some may wait for player commands. | C |
| F9 | Written and saved, read by nothing: merchants' `negative_cash_weeks`, `last_influence`, `defense_spent`, `GuidanceState`. `merchants.risk_aversion` has no effect while the three `loss_aversion` keys are set. | C |
| F10 | `SYS_INTEREST_GROUPS.md:107` says group coins do nothing yet; they do. | C, text |

F8 and F9 are *checked* by search except `place_shelf` (*reported*).

## 7. Not checked

- No run was made, so nothing here says how large a flow is or how often a decision is taken.
- Warehouse custody claims, seat relocation and the closing of partnerships were read by heading only.
- The web and native clients were not read; a "screen only" reading comes from `views/`.
- The cells of the table in section 4 were not each traced by me.
- Work still outside `rust-port` (orders H, M, R, S, T, U, W2, W8) may move lines and close some findings.

## 8. Checked again on `208abbc6` (12-27, later the same day)

The user asked for the links to be checked once more. Two questions: do the findings above hold on the newest `rust-port`, and does any participant or payment stay cut off once the design and the plan are built. Read in the code, not run; the figures of the first row are a hand calculation with one tax payment a year and 2% spending a week.

**Still true:** L1 to L5, and R3, S5 and F5. The commits since then (interest on late debts, a player's shares sold to households, mining rights) add no participant.

**Connected, now read in the code:** companies and private enterprises pass 80% of their dividends to the households of their place (`production/upkeep.rs`, `pass_on_dividends`), state enterprises pay the crown, merchants pay households a weekly levy on coins above a buffer (`labor_market.rs`, `levy_surplus`), guilds spend on claims, members and lobbying and put spare coins into bonds and deposits.

**Gaps in the design and the plan, all corrected in both:**

| # | Gap | Corrected in |
|---|---|---|
| K1 | A house gets its household tax once a year, in the first week (`income_tax.rs`, `is_new_year`). With one line for buying and selling it would place about 41% of a year's tax in units and sell 31% back in the same year, every year. With the falling line it places about 25% and sells nothing | plan P-q, design I2 |
| K2 | The full map starts houses with an empty purse (`start.noble_purse_weeks` 0), and the year was to close just before the first tax. The keep would have been 0 for the first two years | plan P-n, P-r, Task 2 |
| K3 | A safe king (3 in 10) would have left both his purses out of every market | plan Task 3, design I6: company bonds |
| K4 | The crown purse would have sold units to refill itself while it spends 5% a week on treasure, so units would have turned into treasure | plan Task 3 |
| K5 | The player's tolls are booked as `Tax` (`commands/travel.rs`, `commands/walk.rs`), so no territory and no lord would have seen them | plan P-p, Task 7 |
| K6 | The player's premium and claim each look the guild up; with competing guilds they could be two different ones | plan Task 12 |
| K7 | After a load two places rebuild the tolls from the nation's step alone; the lord's step would have been lost | plan Task 7 |
| K8 | A town's request may spend the coins a house has set aside for a work | plan Task 9 |
| K9 | What villagers pay for their freedom, and the houses' part of the quarterly company tax (off in today's data), were missing from a house's income | plan P-e |

**Open, left as it is:** a hungry town posts no request when no house up its chain has coins; households have no say in policy; guilds have no tie to the makers of their trade (DEC-143); merchants hold working money only, no deposits, bonds or units. **For the balancing:** whether coins pile up in the funds, and how many markets have no dealer.
