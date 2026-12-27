# Player commands · source audit

2026-12-15 · Working files at rust-port 817874a. The lines below identify a TypeScript schema key, its Rust conversion and the first direct UI construction site. They do not establish runtime eligibility or release scope.

**39 schema keys, 39 Rust conversion branches, 13 UI constructors, 26 without a direct UI match.** All keys are in PlayerCommand. A missing constructor does not classify the command as NPC-only, unusable or requested for release.

TS = web/src/sim/types.ts. Rust = engine/fes-sim/src/commands/player_command.rs (into_command). UI paths start at web/src/ui/. The last column is a proposed verification target. A dash means no matching identifier in the UI TypeScript source.

| Command | TS | Rust | UI | Path | Action / check |
|---|---:|---:|---|---|---|
| `BankTransfer` | 8 | 184 | — | — | Bank transfer / bank, deposit change |
| `Exchange` | 9 | 185 | — | — | Exchange / currency pair, amounts and fees |
| `TakeLoan` | 10 | 194 | — | — | Borrow / lender, principal and due date |
| `RepayLoan` | 11 | 195 | — | — | Repay / principal and charges applied |
| `Bid` | 12 | 196 | — | — | Bid / facility, amount and outcome |
| `BuyBond` | 13 | 197 | finance.ts:176 | F | Buy bond / issuer, face and cash |
| `SellBond` | 14 | 198 | — | — | Sell bond / issuer and proceeds |
| `MoveFacilityCash` | 15 | 199 | — | — | Transfer funds / owner and site accounts |
| `SetFacilityControl` | 16 | 202 | — | — | Change control / effective mode |
| `BuyFacility` | 17 | 205 | — | — | Purchase facility / owner and cost |
| `FoundCompany` | 18 | 214 | — | — | Found company / headquarters and capital |
| `ExpandFacility` | 19 | 223 | — | — | Expand facility / capacity and cost |
| `RepurposeFacility` | 20 | 224 | — | — | Convert facility / recipe and cost |
| `JoinGuild` | 21 | 227 | — | — | Join guild / membership and dues |
| `MoveGuildHallCargo` | 22 | 228 | — | — | Move goods / hall and cart quantities |
| `BuyPlot` | 23 | 239 | — | — | Acquire plot / title and cost |
| `SellPlot` | 24 | 240 | — | — | Dispose of plot / title and proceeds |
| `BuyLicense` | 25 | 241 | finance.ts:235 | F | Product licence / good, area and expiry |
| `BuyTradeLicense` | 26 | 242 | finance.ts:231 | F | Trade licence / scope and expiry |
| `BuyShip` | 27 | 243 | — | — | Acquire ship / ownership and berth |
| `SellShip` | 28 | 244 | — | — | Sell ship / proceeds and cargo |
| `Lobby` | 29 | 245 | — | — | Lobby / nation, policy and expense |
| `BuildRoad` | 30 | 265 | — | — | Build road / endpoints and cost |
| `BuyShare` | 31 | 266 | finance.ts:120 | F | Buy shares / facility and holding |
| `SellShare` | 32 | 267 | finance.ts:120 | F | Sell shares / holding and proceeds |
| `BuyShortLicence` | 33 | 268 | — | — | Short licence / permissions and fee |
| `SellShort` | 34 | 269 | — | — | Short sale / position and margin |
| `CoverShort` | 35 | 278 | — | — | Cover / remaining position and cash |
| `BuyGoods` | 36 | 287 | market.ts:127 | M | Purchase / filled units and payment source |
| `SellGoods` | 37 | 296 | market.ts:128 | M | Sale / filled units and proceeds |
| `ConsignGoods` | 38 | 297 | market.ts:129 | M | Consign / custody and pending quantity |
| `WithdrawConsignment` | 39 | 298 | market.ts:130 | M | Withdraw / returned and pledged quantities |
| `MoveCargo` | 40 | 301 | — | — | Move stock / warehouse and cart quantities |
| `Travel` | 41 | 312 | travel.ts:55 | T | Depart / route, costs and arrival week |
| `BuyVentureShare` | 42 | 321 | — | — | Buy venture shares / holding and cost |
| `SellVentureShare` | 43 | 322 | — | — | Sell venture shares / holding and proceeds |
| `TakeRequest` | 44 | 323 | requests.ts:28 | R | Accept lot / quantity, deadline and bond |
| `SetDisclosure` | 45 | 324 | reports.ts:186 | F | Disclosure / company and effective method |
| `SetFacilityRequests` | 46 | 333 | requests.ts:31 | S | Request posting / site and resulting switch |

## From click to queue

- **M** market.ts 185–204 uses previewOrder and queues after confirmation. Check GoodsTraded separately from ConsignmentChanged and later PlayerConsignmentSettled.
- **F** finance.ts 48–86 shares a preview and confirmation form with reports.ts. Verify the next purse, share, licence or filing view. The exchange view lists shares. Currency exchange is the distinct Exchange command.
- **T** travel.ts 55–61 checks preview before queuing. Arrival requires a later location check. **R** requests.ts 60–63 checks a lot before queuing. Acceptance does not prove delivery. **S** requests.ts 90–93 queues a switch directly. Confirm its final value after repeated input.

Check the mapping by extracting keys from playerCommandSchema, matching P:: variants inside into_command and searching whole identifiers in web/src/ui TypeScript. Inspect constructor context to exclude comments and generated text. Reconcile both clients against the integrated revision before scheduling screens.

[Outcome and recovery checks](2026-12-15-ui-order-recovery.md)
