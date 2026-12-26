# Reference board: cheerful pixel-art market town ("Market day")

2026-12-14 · For the pixel UI plan (`Docs/superpowers/plans/2026-12-14-pixel-ui.md`, Tasks 8 and 9) · Korean copy: `2026-12-14-pixel-ui-references.ko.md`

## How to use this board

- Links and notes only. No image from these pages is downloaded into the repository, used as image-model input, or traced.
- Borrow principles (palette warmth, light direction, outlines, frame habits, icon sizes). Never copy characters, logos, tiles, building designs or UI frames. The Chroma rules accept original work only.
- Collected by two research helpers on 2026-12-14 from page text. They could not view images: the visual notes on games come from general knowledge. Open each page's screenshots to confirm before relying on a note. "Not verified" means the page did not open.
- Lospec palettes state no licence; hex values are facts, and the game uses its own palette chosen from them, not a whole palette.

## 1. Games: cheerful pixel towns and shops

| Game | Page | Borrow | Do not copy |
|---|---|---|---|
| Moonlighter | https://store.steampowered.com/app/606150/Moonlighter/ | Shop counter as the readable core; chunky goods; clear price tags | Characters, shop layout, item sprites, logo |
| Potion Permit | https://store.steampowered.com/app/1337760/Potion_Permit/ | Soft saturated daylight; storybook roofs and signs; rounded shapes | Buildings, characters, icons |
| Fields of Mistria | https://store.steampowered.com/app/2142790/Fields_of_Mistria | Bright, clean daylight; light outlines; lush props | Layout, portraits, tiles |
| Kynseed | https://store.steampowered.com/app/758870 | Warm handmade village and shop fronts | Characters, signs, tiles |
| Sea of Stars | https://store.steampowered.com/app/1244090/ | One light direction; stalls and lanterns that read at a distance | Characters, UI frames, logo |
| Eastward | https://store.steampowered.com/app/977880/Eastward/ | Dense small props; strong silhouettes; warm town scenes | Characters, town layout, logo |
| Sun Haven | https://store.steampowered.com/app/1432860/Sun_Haven/ (not fetched) | Fantasy market colours; clear shop signs | Characters, layout, tiles |
| Littlewood | https://store.steampowered.com/app/894940 (not fetched) | Small readable tiles; bright greens, warm roofs | Characters, buildings, logo |
| Roots of Pacha | https://store.steampowered.com/app/1245560/Roots_of_Pacha (not fetched) | Cheerful village palette; barter trade | Characters, huts, tiles |
| Mineko's Night Market | https://store.steampowered.com/app/762940 (not fetched) | Stall and lantern clusters; stall-sign readability | Its night palette, characters |
| Stardew Valley | https://store.steampowered.com/app/413150/ | Warm wood menus with cream interiors; clear item icons | Menu frames, characters, tiles |
| Kingdom Two Crowns | https://store.steampowered.com/app/701160/ | Banners and coins as clear iconography | Its moodier palette, characters |
| Coromon | https://store.steampowered.com/app/1218210/ | Bright palette, readable icons | Monsters, UI skin |
| Chained Echoes | https://store.steampowered.com/app/1229240/ | Town and shop interior composition | Characters, tiles |
| Songs of Syx | https://store.steampowered.com/app/1162750/ (not fetched) | Dense but readable panel hierarchy | Panel art, logo |

Dropped: Ocean's Heart (little market content), Merchant of the Six Kingdoms (not pixel art), Recettear (low-resolution sprites with portraits).

## 2. Palettes (Lospec)

| Palette | Page | Colours | Useful hexes |
|---|---|---|---|
| AAP-64 | https://lospec.com/palette-list/aap-64 | 64 | wood #71413b #bb7547 #dba463; parchment #f4d29c #fef3c0; gold #f9a31b #ffd541; red #b4202a; teal #477d85 |
| Resurrect 64 | https://lospec.com/palette-list/resurrect-64 | 64 | teal ramp #0b5e65 #0b8a8f #0eaf9b; red #b33831; gold #f9c22b |
| Endesga 32 | https://lospec.com/palette-list/endesga-32 | 32 | wood #733e39 #b86f50; parchment #ead4aa; gold #feae34; red #a22633 #e43b44 |
| Fantasy 24 | https://lospec.com/palette-list/fantasy-24 | 24 | wood #45230d #684c3c #a56243; parchment #efd8a1; teal #276468 #3c9f9c |
| Apollo | https://lospec.com/palette-list/apollo | 46 | wood #7a4841 #ad7757; parchment #e7d5b3; red #a53030 |
| Lospec500 | https://lospec.com/palette-list/lospec500 | 42 | wood #a26d3f #ce9248; teal #008b8b #6dead6 |
| Sweetie 16 | https://lospec.com/palette-list/sweetie-16 | 16 | red #b13e53; gold #ffcd75; teal #257179 (too few browns alone) |

AAP-64 and Resurrect 64 cover wood, parchment, gold, red and teal together; a hand-picked subset of about 24 colours keeps the look strict.

## 3. UI kits (structure only, never their files)

| Kit | Page | Licence as stated | Principle |
|---|---|---|---|
| Wooden Pixel Art GUI 32x32 | https://soulofkiran.itch.io/pixel-art-wooden-gui | CC0 | 32×32 element grid, three wood tones |
| Pixel UI Fantasy Free | https://godotengine.org/asset-library/asset/5492 | CC BY 4.0 | Parchment nine-slice windows and buttons |
| Pixel Brown Asset Pack | https://renship.itch.io/pixel-brown-asset-pack | not stated; no generative AI | One 14-shade brown–beige ramp covers dark wood to parchment |
| Wood theme game GUI | https://gamedeveloperstudio.itch.io/wood-theme-game-gui | paid; terms not stated | Plank panels with nails; tiling awning strip (not pixel art) |
| Pixel UI Kit, 3 styles | https://gegx.itch.io/pixel-ui-kit | paid; listed as AI-assisted | All button states scripted from one base sprite; fixed decorated corners |
| Parchment GUI (OpenGameArt) | https://opengameart.org/content/parchment-gui | not verified | 16×16 parchment buttons and slots |
| Medieval Market tileset | https://sloppyjoestudios.itch.io/medieval-market | CC0 per listing, not verified | Stall composition at 48×48 |

## 4. Technique rules

| Source | Rule adopted |
|---|---|
| Lospec, outlines part 2 — https://lospec.com/articles/pixel-art-outlines-part-2-using-color | Outline darker than both the object and the background; a dark shade of the object's own hue; check at 1×. |
| Slynyrd, Pixelblog 1 — https://www.slynyrd.com/blog/2018/1/10/pixelblog-1-color-palettes | Ramps by brightness; hue shifts warmer as it lightens; less saturation at the light end; at most 9 steps. |
| Saint11 tutorials — https://saint11.art/blog/pixel-art-tutorials/ | Silhouette first, then one light direction (inferred from titles). |

## 5. What the board settles for this game

- One light direction, top left, for every picture and chrome piece. Highlights shift warm, shadows shift cool toward teal.
- Outlines one shade darker than the object's own colour, never pure black. Check every icon at 1× (24 or 16 px).
- Awnings and banners carry the two accents; wood and parchment carry the surfaces; gold only for coins and the primary action.
- Chrome: one base sprite per button with states derived by script; nine-slice frames with fixed corners (matches Task 7).

### Draft "Market day" additions (Planner, measured 2026-12-14; final values in the Task 9 brief)

| Role | Hex | Source | Contrast |
|---|---|---|---|
| Page background (light wood) | #DBA463 | AAP-64 | ink #2B2118 on it 7.13; cards on it need a wood edge: `--wood` #6B5135 on it 3.33 (passes 3:1 for edges), parchment-dark on it only 1.51 |
| Map sea, lighter | #3C9F9C | Fantasy 24 | ink on it 4.97 (map labels keep their outline) |
| Teal awning accent | #0B5E65 | Resurrect 64 | parchment text on it 6.21 |
| Red awning accent | #A22633 | Endesga 32 | parchment text on it 6.08 |

Rejected: #0B8A8F teal (parchment text 3.45), #B33831 red (4.93, too close to the limit when anti-aliased).
