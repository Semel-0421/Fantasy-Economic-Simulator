# Merchant map and location UI concept

2026-12-04 · Screen design draft · [한국어판](07_Merchant_UI_Concept.ko.md)

## Decisions by screen

The world map answers where to travel. The local scene answers whom to visit or what to inspect. The trade sheet answers what it costs and when the goods or payment arrive. Keep current position, selected destination, and travel status distinguishable. Show week, cash, and cargo on both maps.

| State | Main view | Information and controls |
|---|---|---|
| Distant map | Current hex terrain, settlements and major routes | Current position, selected destination, route duration and arrival week. Show the observation week for remote quotes where available. |
| Close map | More detailed depiction of the same coast, roads and settlement | Name and travel conditions of the selected node or tile. Offer local entry at the player's position and the route quote for destinations. |
| Local scene | Market, guild and docks as clickable and keyboard-selectable landmarks | Player position and location names. Selecting a building highlights it and opens its action list. Inspection spends no time or money. |
| Trade detail | Sheet with quotes, orders, delivery and settlement | Keep quantity, cash due now, and delivery or payment week together. Use the existing systems for travel and trade. |

## Representative arrangements

### Desktop · After arriving in port

    Port  ·  Week 3  ·  48 coins  ·  Cargo 8/10                 World map
    ┌────────────────────────────────┬────────────────────────┐
    │ Guild          Market          │ Market trade           │
    │                                │ Stock 2 sacks          │
    │           Merchant position    │ Buy 13 / Sell 12       │
    │                                │ [Buy] [Sell]           │
    │                      Docks     │ Ledger and shipments   │
    └────────────────────────────────┴────────────────────────┘
      Selecting the docks shows actions in the right sheet      [Next week]

The left panel depicts the local scene and shows readable parchment labels for landmarks. The right panel starts with trade. Picking the docks offers a look at the arrival record and applicable transport actions, with direct access back to trading. The Guild Night wood, parchment, and gold palette frames visual differences between coast, masonry, and timber. [Existing UI direction](../superpowers/plans/2026-11-09-plan7b-ui.md)

### Mobile · 360 px

Place the location, week, money, and cargo at the top, then the scene and a collapsible action sheet. The sheet offers the same landmarks as the scene. Keep routine trade and Next week accessible. Support keyboard navigation and return focus to the selected landmark when closing the sheet. Target at least 44 px for touch controls.

## Visibility rules

- **Always visible.** Week, actual location, money, cargo, routine trade and Next week. Indicate the merchant's actual position when viewing another region.
- **Relevant to the current state.** Add clues and actions for a real incoming shipment or a valid order. If an otherwise relevant offer is unavailable because of cash, cargo or capacity, provide the reason next to it.
- **At confirmation.** Show cost now, cargo change, delivery or payment week, and relevant conditions. The ledger and pending shipment list reflect the same transaction.
- **Returning to the world map.** Proposed behavior restores the prior center, scale and selection without advancing the simulation.

## First wireframe review

1. On an ordinary market day, reach the market directly and see stock and cargo update after buying.
2. During a shortage, inspect market, docks, and guild in either order. Read cost and deadline before ordering and find the action again in the ledger.
3. After conditions change, read whether the timber road is open or when the workshop will pay. Distinguish inspecting a location from making a commitment.

The approved pilot rules are in [Design additions, section 6](06_Design_Additions.md). This draft covers arrangement and transitions. The wireframe will test remote viewing scope, the zoom transition and the details of direct tab access.
