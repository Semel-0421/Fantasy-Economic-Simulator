# World map exploration and route ledger

2026-12-15 · The user approved the screen structure. Implementation requires separate approval.

**Open the hex world map in layout A. When the player selects another settlement as a destination, expand the route ledger from layout B on the same map.** Closing the ledger restores the wide exploration view.

| Player action | Screen response |
| --- | --- |
| Open the world map | Show the current location, terrain and trade routes on a wide map with the ledger collapsed. |
| Choose “Enter Naru” at the current location | Open the Naru town scene. The player can interact with local buildings such as the market, bank and production facilities where available. |
| Select another city, Solhang | Keep Naru as the current location. The ledger shows travel time and when the destination price was last observed. The player can choose “Prepare travel”. Selection alone leaves location and week unchanged. |

## Reading the mockups

Use A in the [comparison gallery](../mockups/2026-12-15-world-map-review/index.html) for the map composition and B for the ledger after selection. Both images show Solhang already selected to allow comparison. Leave the destination unset on first entry and avoid duplicating price details across both layouts.

Review the left ledger on desktop and a collapsible bottom sheet on mobile. This decision takes precedence over conflicting persistent panel layouts in the [previous pixel UI design](2026-12-14-pixel-ui-design.md) for the world map only. Preserve the [town entry and building selection flow](../../GDD/07_Merchant_UI_Concept.md).
