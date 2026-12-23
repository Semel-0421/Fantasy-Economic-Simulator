# Opening Animation Storyboard

Status: approved as a whole by the user on 2026-12-24. Korean copy: `2026-12-24-opening-storyboard.ko.md`. Production plan: `Docs/superpowers/plans/2026-12-24-opening-animation.md`.
Marks: **[User]** is the user's own decision; **[Proposal]** was filled in by Claude and approved with the whole board.

## 1. What it shows

A peddler who starts in a country village with one cart and a few coins becomes a trading house that links five continents. The opening shows the thrill of that growth before the first game starts. **[Proposal]**

- 2D pixel style, a cheerful fantasy trade town **[User]**
- 45 seconds, 8 cuts, no dialogue **[User]**
- The protagonist's face is never shown: only hands, the back, and a hooded side view. **[User]**
- Recurring images are coins, the cart and clothes. The few coins of cut 2 pour in cut 6; the empty handcart of cut 1 becomes a wagon train in cut 7. **[User]**
- The protagonist's clothes change too: rough hemp at the start, fine silk in cut 7. **[User]**
- The start and the end are a pair: the hand in a rough sleeve of cut 2 becomes a hand in a silk sleeve that stamps the company seal on the map in cut 8. **[User]**

## 2. At a glance

![Storyboard rough](2026-12-24-opening-storyboard.svg)

Composition sketches, not game art. Pink marks camera and motion. The labels in the sheet are Korean.

## 3. Common format [Proposal]

| Item | Value | Reason |
|---|---|---|
| Frame | 1600×900 | the size of the existing scene art (market, gate, cart) |
| Colours | about 32 per scene | the existing scene art has 32 |
| Video | 30 frames a second | smooth camera moves |
| Loops | 8 to 12 frames a second | reads as pixel animation |
| Text | none in the video | the game overlays the title and subtitles per language |
| YouTube | 3200×1800, scaled 2× | a whole multiple keeps pixels sharp |

## 4. The cuts

Paths of existing art are relative to `Tools/v44/` on branch `claude/v44-m2-verify`.

### Cut 1 · The empty cart at dawn (0:00–0:04, 4 s)

| | |
|---|---|
| Picture | The edge of a village in a misty dawn. An empty handcart front right, one lit window back left |
| Camera | Slow push-in on the cart |
| Motion | Mist drifts sideways, the window light flickers, the sky brightens a little |
| Sound | Birds and wind. Music starts quietly on one instrument |
| Into next cut | Push in to the wood grain of the cart bed and match it to the background of cut 2 |
| Art needed | sky, sun, far hills, village houses, ground and road, empty handcart, 2 mist layers |
| Existing art | none |

### Cut 2 · A few coins (0:04–0:09, 5 s)

| | |
|---|---|
| Picture | An open palm over the cart bed, three coins |
| Camera | Fixed |
| Motion | The coins glint in turn. The fingers close into a fist |
| Sound | Coins clink; one drum beat as the fist closes |
| Into next cut | The fist covers the frame |
| Art needed | wood grain background, patched rough hemp sleeve, hand (5 frames, open to fist), 3 coins, sparkle |
| Existing art | coin icon `assets/ui/icons/coin.png` (match the coin shape) |

### Cut 3 · The first purchase (0:09–0:14, 5 s)

| | |
|---|---|
| Picture | Morning market. Striped stalls on the left, the cart on the right |
| Camera | Pan left to right; front, middle and back layers move at different speeds |
| Motion | The protagonist (back view) loads crates; the stack grows from 1 to 4 on the beat. Awnings and flags sway |
| Sound | Market noise. The main theme starts |
| Into next cut | Straight cut on the beat |
| Art needed | sky, back buildings, 2 stalls, ground, cart (0 to 4 crates), protagonist's back in hemp (4 loading frames), 1 merchant |
| Existing art | `assets/scenes/market-scene-pixel.png`, `assets/scenes/stall-pixel.png` |

### Cut 4 · Leaving the gate (0:14–0:20, 6 s)

| | |
|---|---|
| Picture | The town gate from the front. Fields and a road beyond it. Luna on the right |
| Camera | Push forward through the gate; the gate frame leaves the picture |
| Motion | The portcullis rises. Luna waves. The cart shrinks into the gate |
| Sound | Chains. Instruments join the music |
| Into next cut | The light beyond the gate brightens the frame |
| Art needed | sky, wall and towers, portcullis, fields beyond the gate, ground, cart from behind, Luna (3 waving frames) |
| Existing art | `assets/scenes/gate-pixel.png`, `art/luna.png` |

### Cut 5 · Four seasons on the road (0:20–0:27, 7 s)

| | |
|---|---|
| Picture | The road from the side. The cart stays in the middle of the frame |
| Camera | Fixed. Only the background flows right to left |
| Motion | The protagonist walks pulling the cart (loop). The background goes spring, summer, autumn, winter (about 1.7 s each). Eyes glint in the autumn wood and pass. Snow falls in winter |
| Sound | Wheels. One low note at the robber shadow |
| Into next cut | Snow covers the frame |
| Art needed | 4 background sets of one composition (sky, far mountains, trees, ground), road, loaded handcart, protagonist's side view in an old hood and cloak (6 walking frames), robber eyes, snowflakes |
| Existing art | none |

### Cut 6 · The first big sale (0:27–0:31, 4 s)

| | |
|---|---|
| Picture | Two quick shots. (1) the cart arrives in a big city (1.5 s) (2) coins pour onto a counter (2.5 s) |
| Camera | (1) tilt up to show the size of the city (2) fixed, a slight shake as the coins land |
| Motion | Coins fall and pile up. The scales tip |
| Sound | Crowd, pouring coins. The first peak of the music |
| Into next cut | The coin pile glints |
| Art needed | city view (sky, tall buildings, ground), full cart, counter, scales, falling coins (4 frames), coin pile (3 stages) |
| Existing art | `art/shop.png`, `assets/scenes/finance-pixel.png` |

### Cut 7 · The growing house (0:31–0:38, 7 s)

| | |
|---|---|
| Picture | The road from the side with a pier at its end. One composition that keeps filling up. In front, the protagonist's back, watching |
| Camera | Very slow pull-back |
| Motion | One thing appears on each beat (about 1.75 s each): (1) one handcart (2) three horse wagons (3) a workshop goes up, chimney smoke (4) a merchant ship arrives at the pier |
| Clothes | Change with a sparkle on the same beats: (1) rough hemp (2) sturdy travelling clothes and a leather vest (3) a finely dyed coat (4) a silk coat with gold embroidery. (1) and (4) are **[User]**, the two in between **[Proposal]** |
| Sound | One percussion hit per stage. Hammering, a ship's bell. The music grows |
| Into next cut | The ship's sail unfurls and covers the frame |
| Art needed | sky, fields and road, sea and pier, handcart, wagon (4 horse-walk frames), workshop, smoke (4 frames), merchant ship, 4 outfits of the protagonist's back, sparkle |
| Existing art | `assets/scenes/cart-pixel.png`, `assets/scenes/workshops.png`, `assets/map/caravans/boat.png` |

The order is that of the game's ranks (peddler, trader, merchant house, company).

### Cut 8 · Five continents (0:38–0:45, 7 s)

| | |
|---|---|
| Picture | Ships sailing out. Then a parchment map with five continents and sea routes. At the end a hand in a silk sleeve stamps the map |
| Camera | Large pull-back from the ships until the whole map shows |
| Motion | 0:38–0:41 three ships recede, the sea turns into the map's colours, dotted routes are drawn. 0:41–0:43 a hand in a silk sleeve enters from the lower right and stamps a seal at the bottom centre of the map. 0:43–0:45 the hand leaves, the red seal mark stays, the frame holds |
| Sound | Gulls. The stamp is the last beat of the music; then the tail |
| Title | The game overlays it from 0:43, right after the stamp. The top centre of the frame is kept clear |
| After the end | The start menu appears over the held last frame |
| Art needed | sea and horizon, 3 ships, parchment map, 5 continents, dotted routes, map border, hand in a silk sleeve holding a seal (3 frames), seal mark |
| Existing art | `assets/map/towns/*.png`, `assets/ui/decor/merchant-seal.png` |

The game builds a new world for every game, so the map is a symbolic picture, not a real world.

## 5. Music [Proposal]

One 45-second piece; the cuts change on the beat.

| Span | Cuts | Feel |
|---|---|---|
| 0:00–0:09 | 1, 2 | one instrument, quiet |
| 0:09–0:20 | 3, 4 | main theme starts, instruments join |
| 0:20–0:27 | 5 | a walking beat, travelling |
| 0:27–0:31 | 6 | first peak |
| 0:31–0:38 | 7 | grows stage by stage |
| 0:38–0:45 | 8 | last peak, tail |

## 6. Amount of art [Proposal]

| Cut | Background layers | Moving art |
|---|---|---|
| 1 | 6 | 2 mist layers |
| 2 | 2 | hand 5 frames, 3 coins, sparkle |
| 3 | 4 | loading 4 frames, cart in 5 states |
| 4 | 5 | waving 3 frames, cart from behind |
| 5 | 4 sets | walking 6 frames, eyes, snowflakes |
| 6 | 5 | falling coins 4 frames, pile in 3 stages |
| 7 | 3 | horse walk 4 frames, smoke 4 frames, handcart, wagon, workshop, ship, 4 outfits |
| 8 | 4 | 3 ships, dotted routes, silk-sleeved hand 3 frames, seal mark |

Codex draws the art (user, 2026-12-22). Claude does camera, motion and compositing.

## 7. Not decided yet

1. **Where the music comes from.** The game has no music files yet.
2. **Luna's look.** The game lets the player switch people's looks between human, elf and furry, but there is one video, so Luna is human in it. The default at first launch is human, so the proposal is to leave it.
3. **Joining the start menu.** Using the last frame of cut 8 as the start menu's background joins them without a break. Changing the start menu is Codex's work.
