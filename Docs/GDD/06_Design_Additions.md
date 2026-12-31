# Design additions — World map and location exploration

[한국어판](06_Design_Additions.ko.md) · 2026-12-04

## 1. Connection to the core loop

The core loop is to read local prices and news, buy and carry goods to another market, sell, and eventually manage facilities and merchant groups. The world map and its locations give these activities a place. The interface distinguishes the current view, the selected location, and the merchant's actual position. [Game overview](01_Overview.md)

| Stage | Player experience | Existing design connection |
|---|---|---|
| World map, distant view | Read terrain, settlements and routes on the current hex tiles. | Hex terrain, roads, boundaries and markers |
| World map, close view | See the same terrain and settlements become more realistic with zoom, then select a node or tile to visit. | Destination selection and route preview. Visual zoom stages remain open. |
| Local scene | Explore buildings and other targets on a small point-and-click map. | Spatial entry points for markets, guilds, banks, storage and facilities |
| Building actions | Click a building, move there, and choose from the actions available at that site. | Existing workflows for trading, membership, banking and storage |

Hex joins are prior work on terrain continuity at world-map scales. This addition covers local scenes and building interactions. [Hex joins plan](../superpowers/plans/2026-11-23-hex-joins-fixes.md)

## 2. Location viewing and actual travel

- **User direction.** Each node or tile represents an enterable place. Local exploration uses the interactions of a classic point-and-click adventure.
- **Existing rules.** Actual travel takes route turns and is subject to fees, tolls and hazards. The simulation advances through the existing Next week flow. Prices, inventory, money, cargo and action results come from their existing systems. [Travel](systems/SYS_TRAVEL_COSTS.md) · [Route hazards](systems/SYS_ROUTE_HAZARDS.md) · [Web design](../superpowers/specs/2026-11-04-rust-web-port-design.md)
- **Proposed connection.** If remote viewing is available, show viewing and arrival as distinct states. Actions requiring presence or eligibility use their existing conditions, with the current route quote flow for required travel. Entry and movement inside a local scene still need decisions about turn cost, fees and animation.
- **Facilities differ by place.** A visitable tile receives only the facilities and services that apply there. Core towns serve the existing higher-tier market roles. Banking and exchange depend on the applicable branch. [Markets](systems/SYS_MARKETS.md) · [Banking](systems/SYS_BANKING.md)

## 3. Guild and other building actions

**Guild example.** Reach a city from the world map, click the guild building on the local map, move to it, and choose an action from the guild list. Existing guild functions provide candidates for the list. The exact actions and ordering remain open.

| Place | Candidate connections | Existing conditions |
|---|---|---|
| Market | Read prices and stock, buy and sell | Market location, stock, cargo limits and licenses |
| Guild | Membership, insurance, guild hall storage and license recommendations | City, trade, membership fee and benefits |
| Bank | Deposits, loans and exchange at the applicable branch | Branch type, currency and collateral |
| Warehouse or facility | Load or unload, inspect inventory or production, manage the site | Access rights, capacity, facility and storage location |

[Interest groups](systems/SYS_INTEREST_GROUPS.md) · [Licenses](systems/SYS_LICENSES.md) · [Inventory](systems/SYS_INVENTORY.md) · [Production](systems/SYS_PRODUCTION.md) · [Automation](systems/SYS_AUTOMATION.md)

## 4. Existing interface and modes

- **Proposed screen connection.** Building actions can open the existing market, cargo and finance details. Decide how prominently to keep direct tabs for frequent trade and management. Both entry points should show the same state and enforce the same conditions.
- **Proposed mode connection.** Free mode can use the same world from the first peddler trade to larger-scale management. Scenario objectives and arrival events can point to places. Changes to trigger criteria or timing require a separate decision. [Scenario plan](../superpowers/plans/2026-11-10-plan6-scenarios.md)
- **Presentation and input.** Use the approved dark wood, parchment and gold Guild Night interface and the existing 360 px and keyboard access criteria as the starting point. The new scenes take their material and mood direction from the medieval fantasy trade reference. [UI plan](../superpowers/plans/2026-11-09-plan7b-ui.md) · [Pinterest mood reference](https://kr.pinterest.com/search/pins/?q=%EC%A4%91%EC%84%B8%20%ED%8C%90%ED%83%80%EC%A7%80%20%EB%8C%80%EB%AC%B4%EC%97%AD%EC%8B%9C%EB%8C%80&rs=typed)

## 5. Follow-up decisions

1. Define how overlapping nodes and tiles resolve to places, what non-settlement tiles contain, where remote viewing is available, and whether entry or local movement has a cost. **[amended 2026-12-25, approved by the user]** Partly answered, from the tile map on: a tile holds at most one settlement and offices have none, and moving over tiles costs time and carriage, with arrival at a settlement ending the week's movement (tile design, 7.2 and 7.4).
2. Design one representative city with a market and guild as the first proposed example. Review building selection, arrival, available actions and unavailable actions.
3. Design the zoom transitions, return view from a local scene and relation between place-based entry and the existing direct tabs.
4. Decide how far distinct scenes extend across villages, ports and non-settlement tiles, and what can share art or layouts.

## 6. Approved harbor pilot UI conditions

User approval recorded on 2026-12-04. The approval covers the pilot's action visibility and eligibility.

- **Market trades.** Direct trading is available each week. Buying requires stock, cash, and capacity, including cargo space reserved by orders. Selling requires owned cargo and remaining local demand that week.
- **Location actions.** In the pilot, week one offers a choice between the dock's small ship and the guild's bulk order. Each requires enough cash and space. Week-three consignment through the guild requires cargo, freight money, and no shipment already in progress.
- **Exploration.** The market, guild, and dock can be inspected in any order without spending money or advancing the turn. Next week advances the calendar.
- **Integration direction.** The pilot uses fixed weeks for reproducibility. Production integration should use actual arrivals, valid offers, and remaining demand to determine visibility and eligibility. The specific integration scope is a follow-up decision.
