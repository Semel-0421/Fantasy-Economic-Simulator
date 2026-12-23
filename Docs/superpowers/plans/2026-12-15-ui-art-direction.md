# Art direction and asset production · Steam PC

[Master plan](2026-12-15-ui-masterplan.md) · M0–M5 below refer to UI-M0–UI-M5.
Revision 4 · 2026-12-15. The sample scope remains unchanged.

**Master plan appendix · draft 2.** The [approved baseline](../research/2026-12-15-ui-design-baseline.md) sets the cheerful fantasy trade setting, Market Day B palette, map A → route ledger B, local entry and remote information limits. All production choices and acceptance targets below are proposals. See [open decisions](../research/2026-12-15-ui-open-decisions.md). No art selection, implementation or product validation is claimed.

## 1. A day at the port

Keep the dark wood header stable. Read location and week first, then wallet and cargo, then the action. Use pale timber behind windows and quiet parchment under figures. Reserve gold for coins and one primary action in the active context. Use teal and red awnings to identify places. Keep warnings distinct with a triangle and a reason. Try upper-left sunlight, a one-dot dark contour and two shadow tones on props. Drop the darkest contour on distant roofs so stalls stand out.

- **Map, back to front.** Bright water and terrain → coastal joins and roads → settlements and caravans → selection and routes → live labels. At low zoom suppress minor decorations before names. Protect current and inspected locations from overlap. Pair a solid pin with “Here”, an open ring with “Viewing”, and a stamped row with the actual order status. Use a dashed preview and label confirmed travel separately. Closing B restores A and its camera.
- **Town.** Frame a harbor skyline above a clear street. Put a stall under an awning, a loaded cart beside the street and the gate at its end. Give each active facility a silhouette, live label and matching keyboard list entry. Keep foreground crates outside the hit areas. In short windows crop sky and foreground first, then switch to the list if signs collide. Keep unavailable buildings inert and explain restrictions in the list.
- **Market.** Reuse the stall sign in the window title. Anchor the product silhouette and name beside aligned local prices. Group quantity, currency total and action together. Show remote quotes only with last-visit age or an explicit unknown. Omit remote stock, demand and estimated profit even from tooltips and accessible names. Separate draft, pending, settled and rejected states with words and shapes. Show actual amounts only from results.

## 2. Interaction and legibility

PixiJS paints scenery. HTML/CSS carries legible text, controls and focus. Use a 4 CSS px spacing rhythm. Try Galmuri11 at 24/36 px and Pixelify Sans at 24/32 px for headings. Use Korean system text and English Atkinson at 16 px minimum with 1.5 line height for controls and tables. Right-align tabular figures with currency names. Check fallback digits separately because the current Pixelify profile excludes numbers. Compare offline rendering with the intended fonts loaded and with loading blocked. Fall back to Atkinson then system digits, and a Korean-capable system font for Hangul. At each proposed product scale (100%, 125%, 150%), check mixed scripts, minus signs, grouped large amounts and unknown values. Record the actual faces and fix missing glyphs, misaligned totals and clipped text or focus rings.

Target 4.5:1 text contrast and 3:1 for control outlines and focus. Use targets at least 24×24 CSS px. Darken hover edges, inset pressed edges, retain a 4 px selection bar and draw an independent 2 px focus ring with 2 px clearance. Check focused selection in grayscale and keyboard return after closing. A disabled action needs a visible reason without hover.

Try a four-frame pennant at 4 fps and a single 120 ms receipt stamp after settlement. Freeze ambient loops and display the final state immediately with reduced motion. Never delay input, advance time, imply stock with changing piles or replay a settlement on restore. Check the same order with motion on and off.

## 3. Source and display review

Use the [inventory](../research/2026-12-15-ui-asset-inventory.md) as the M0 snapshot. Of 231 paths, 151 exist. The 80 gaps comprise 46 goods, 28 facilities and 6 audio files. Review the 53 supplied goods and 53 facilities for reuse. Track audio separately. Count a unique master once per ID, with frames, states, language variants and exports in separate columns. Count shared UI states once across screens. Mark each reachable ID reuse, revise or create, and record deferred IDs with an era or scope reason. Remaining art work equals distinct reachable revisions plus creations, including new IDs outside the manifest. Record rights holds separately.

1. Preserve editable sources. Label native logical-grid originals, converted pixel art, downsampled illustrations and code-drawn UI separately. Trial native icons first. For a grid-preserving 4× export verify every 4×4 RGBA block against its source dot. Compare goods 24→96, towns and carts 32→128, player 16→64 and terrain 28×32→112×128. Keep existing file contracts during comparison.
2. At identical camera and display size compare nearest sampling with the existing linear/mipmap path at 100/125/150/200% scaling. Reserve 200% for magnified art inspection of edges and seams. Inspect opaque and transparent edges on light and dark backgrounds, all six hex edges, moving camera seams and stationary shimmer. Reject halos, gaps, clipped labels or indistinguishable goods. Redraw failed silhouettes before approving any documented downsample exception. A 4× file alone proves no drawing technique.

### M2 sample to fix in [UI-M0](2026-12-15-ui-m0.md)

The art owner selects one local town and one connected route. Together with the integrator, record the reference save’s town, route and product identifiers, camera and visible assets per screen. These candidate keys exist in `web/src/assets/manifest.json`. Replace or supplement them with what actually appears on the chosen path. Expand after sample acceptance.

| Scene | Candidates | Fallback when art is unavailable |
|---|---|---|
| Map and route | `terrain-plains`, `terrain-road-overlay`, `town-village`, `player-marker`, `caravan-cart` | Flat tiles, route line, town name and labeled location and caravan markers |
| Local market | `good-grain`, `ui-frame` | Product name and CSS border |
| Town and results | Track the town backdrop, stall, cart, gate and receipt states separately outside the manifest | Facility list and text for pending, full fill, partial fill, no fill and rejection |

Record screen, fallback, owner and rights evidence per ID. Use cleared items within their permitted scope. Hold undocumented items and replace prohibited ones. In either case exclude the original at M2 and log the fallback and remaining work. At M5 retain only adopted text and shape treatments and remove temporary substitutes.

## 4. Batch exits and evidence

Reference paths below are relative to Docs/superpowers/mockups/ unless prefixed with a repository-root path. These are comparison inputs identified by the inventory. Capture the product separately.

- **M0** Reconcile manifest, reachable screens and rights ledger. Compare both tile families in 2026-12-15-hex-tiles/comparison.png and seven scene candidates in repository-root .superpowers/mockups/windows-scene/Art-v2/. Record one disposition per sample ID above and unresolved choices.
- **M1** Trial one terrain join, one product, one frame, one button state sheet and a bilingual type sheet in the desktop shell. Attach the scale comparison and verify that the canvas and keyboard focus point to the same target.
- **M2** Compare 2026-12-15-world-map-review/index.html with A → B → A, then local town → market → town → A. Supply one reusable town scene, stall, cart and gate plus the map and product IDs fixed in M0. M2 does not require filling all 80 gaps. Record the same week, location and camera on return after browsing. Include one purchase receipt, its no-fill state and keyboard focus return before expanding to M3.
- **M2 evidence** Label the simulated zero fill separately from a real refusal. Show the reason and zero debit even without audio. For each of the six audio gaps record a visual equivalent or mark ambient sound as optional. No action may depend on an unavailable sound.
- **M3** Compare 2026-12-14-market-day/ at its three sizes. Reuse one order row across states. Capture quote age, travel preview, rejection, receipt and save recovery under the chosen persistence policy. Verify each status against the engine result.
- **M4** Reuse currency columns, facility signs and history rows. Add only supported finance and production states after their dependencies land. Check that a bank layout never implies a working entry point and that unavailable production has no active control.
- **M5** Audit the offline package for missing reachable assets, placeholder art, missing glyphs and unresolved rights. Require zero in each category. Clear rights for packaged files outside the sample too or exclude them. Repeat affected visual checks on the release candidate after overlay return and window resizing.

Assign one art owner per source set and one integration owner for shared styles and loading. The art owner adds origin, creator, tools, edits, source hash, permitted uses, license evidence and credit text to Docs/assets/asset-log.md or its linked records. Include fonts and audio. Hold unclear items for replacement or clearance. Keep external references out of production and model inputs. The integrator attaches build, viewport, scale, locale, input, motion setting, paired captures and failures by ID. Planner reviews evidence and records exceptions. Submit art choices to the user before expanding a batch. Release gates remain separate.
