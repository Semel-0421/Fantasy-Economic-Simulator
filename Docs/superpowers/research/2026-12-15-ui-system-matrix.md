# Web UI and economic systems · 2026-12-15

This review separates the local web contract at rust-port (HEAD 817874a, working files included) from branch work. A schema entry proves a data shape only. Button availability, engine acceptance and rendered layouts require separate checks.

## 1. Reading the plans

Under Docs/superpowers/plans/, the November Rust port series covers the engine (11-04 Plan 1), world generation and economic systems (11-07 Plans 2–3), agents and finance (11-08 Plan 4), web shell (11-09 Plan 5), scenarios (11-10 Plan 6) and UI (11-09 Plan 7b). Use the December dates below to distinguish reused numbers. Plan names omit the year and extension.

## 2. Player decisions and data boundaries

The middle column lists web/src/sim/types.ts contracts. Actual UI construction is flagged separately. Both preview operations run earlier queued orders (web/src/sim/host.ts 45–52). Rechecking after edits is a proposal.

[39 commands](2026-12-15-ui-command-audit.md) · [Settlement and recovery](2026-12-15-ui-order-recovery.md)

| Decision and source | View, command or schema | Display goal and gap |
|---|---|---|
| Trade · market.ts · 11-22-bulk-trade | market.quotes, BuyGoods, SellGoods, preview.trades | Divide raw price by 65,536. The offer is already in coins per unit. Use fills for quantity and proceeds. A quote has no visit date. |
| Custody · cargo.ts and market.ts | consignments, playerBills. ConsignGoods and WithdrawConsignment originate in market.ts 129–130. No direct MoveCargo UI found. | Separate cart, warehouse and pledged units. Do not add pledged stock twice. A bill needs its own identity if market and item do not uniquely identify it. |
| Production · **[GAP] no management screen** · sim/types.ts L15–20 · 11-19-forecast-output-market, 11-22-stock-decay | Schema only · BuyFacility, ExpandFacility, RepurposeFacility, SetFacilityControl, MoveFacilityCash | A facility order does not supply a production forecast. A margin breakdown needs recipe quantities per batch, actual input costs, losses and output sold for the same period. Missing costs remain unknown. |
| Travel · travel.ts · 12-06-vehicle-capacity-spread | map.routes, caravans, cargo, Travel | Show route turns, arrival turn, guards and insurance separately. Caravan rows expose endpoints and arrival only. Fleet capacity, cargo ownership and carrier quotes need other evidence. |
| Delivery · requests.ts · 11-15-economy-flow | requests, TakeRequest, SetFacilityRequests, contracts | Compare open units, minimum grade, reward per unit, travel time and deadline. Show the accepted lot and its bond separately. Contract rows give terms, without a settlement history. |
| Finance · purse.ts, finance.ts | Shares, bond purchases and licences have UI paths. No direct UI found for BankTransfer, Exchange, TakeLoan or RepayLoan. The exchange view lists shares. | purse.ts 20–23 and finance.ts 199 sum nominal amounts. Show deposits, debts and bonds by currency and institution before conversion. |
| Statistics · reports.ts · 12-08-statistics-office | statement, companyFilings, newspapers, SetDisclosure | Label publication year, reporting quarter or year and geography. Preserve null for the three optional warning flags and missing valuations (inputs, ventures, facilities, equity). Display unknown and distinguish it from false or zero. News tone cannot establish a financial result. Check can_adjust before offering edits. |
| Scenario · results.ts · November Plan 6 | scenario, objectives, scenario_contracts, results | Net profit in starting-continent coins equals ending coins plus holdings less starting coins. Shares use exchange prices and bonds use face value. Free mode has no results object. |

In `web/src/ui/growth.ts`, gainsOf and presentGrowth animate weekly gains. The SetFacilityRequests toggle in requests.ts controls postings only. For the town counter, verify site identity, ownership, labor, input stock, output destination, cash, action eligibility and result data separately. Do not infer a complete facility list from the player’s requests.

## 3. Reconciliation before display

For one group, currency and quarter, compare closing less opening cash with the sum of operating, investing, financing and unclassified flows on the same basis. Keep accruals separate. Check assets = liabilities + equity only with complete valuations. Preserve unknown_units, missing_basis and unmatched separately. Inventory cost strings require exact handling. Never total raw coins across continents. See 12-08-statistics-office, account map and review checks, and the filing schema.

## 4. Integration order and approval limits

- 12-14-pixel-ui, goal and status, is a draft. For a remembered selling opportunity, save the observed offer with town, good, currency and visit turn. Age equals current turn minus visit turn. Show unvisited towns as unknown. Keep observations separate across saves. A historical spread excludes freight and execution risk.
- 12-11-intermediation-and-transport on codex/plan3-impl, D5 and steps 11–14. Supply dispatch and settlement f6b080d, quarterly entry and exit aa11298 and opening 2cd2ed6 precede f26bd28. These commits are on a separate branch. New contracts, company tax and relocation concern NPCs. Retain the existing player rules.
- In that worktree, .superpowers/sdd/plan3/task-14-report.ko.md records pre-approval measurements at f26bd28 and a separate R-80 experiment. Five of 486 registered vehicle rows were immediately available at headquarters across two seed-1 snapshots. Registration alone cannot establish availability. Step 14 acceptance is unconfirmed. The local 12-15-request-board-repair plan (817874a) also waits for acceptance and reserves rule changes for user selection in step 5.
- At origin/rust-port d32552d, 12-14-plan4-execution §§3–5, 8 governs 12-13-finance-ui. After Plan 3 approval, U1 needs A2 view structs and samples. U2 follows A6 (privateBanks), U3 follows B4 and U4 follows C4 (credibility). Engine packages own Wasm views, schemas and fixtures. B2 also waits for the aid redesign merge. Bank commands use previewOrder and currency cards are read-only. Separate preparation commits 10fae3e, dba3151, ece3d23 and bdfa4ab do not establish UI readiness.
## 5. World, actors and historical assumptions

GDD references in this table refer to `Docs/GDD/03_Decisions.md` and `Docs/GDD/systems/`. These describe rules to check against the target branch. No new player controls are authorized by these entries.

| Evidence | Player-facing interpretation | Boundary |
|---|---|---|
| DEC-010, 116, 137 · 11-14-goods-and-tags-design §5 | Nation, continent, local license, specialty and grade belong to different filters. Distinguish map labels from sale stock. | A site tag cannot prove a profitable route or supply this week. |
| DEC-050, 070, 077, 082, 091 · SYS_PRODUCTION Rules | Show households, wages, employment, material shortages and actual output at the correct settlement and week. | Confirm whether a missed batch came from inputs, workers or financing. No hiring control inferred. |
| DEC-072, 135, 143 · SYS_STATE_ECONOMY, SYS_INFRASTRUCTURE | Separate public facilities, state spending, taxes and private balances. Show the paying entity and receiving jurisdiction. | Never treat national funds as the player's liquid cash. |
| DEC-132–134 · SYS_LICENSES, SYS_INTEREST_GROUPS | Separate company and owner, investment position and cash, licence and actual authority to sell short. | Differentiate proposals, accepted orders and settlements. Check restrictions in preview. |
| DEC-139 · 11-16-living-start-design §§5.3–5.5 | Keep prehistory, current news, price observations and personal receipts separate. Cite market and effective week for disruptions. | Prehistory is not the player's trading record. |
| DEC-144 · 12-13-finance-4a/4b/4c/4m designs at d32552d | Bank deposits, loan terms and security belong to a counter. Coin issuance, metal supply and national credibility explain money conditions. | Keep bank liquidity separate from money supply and metal inventory. The money card supplies context. |
| SYS_AUTOMATION, SYS_PROGRESSION, SYS_ROUTE_HAZARDS, SYS_TRAVEL_COSTS | Investigate delegated work, unlock criteria, route exposure, fees and insurance separately. | Historical system references. Do not invent hazards, probabilities or unlocks absent from current views. |

Unity references at `Assets/_Game/Unity/SimulationRunner.cs` and `Assets/_Game/Simulation/SimulationView.cs` are useful for the simulation boundary. DEC-136 pins the port reference to 4bf3804. The system notes under Unity implementation notes do not establish finished Unity screens or parity with the current Rust branch.
