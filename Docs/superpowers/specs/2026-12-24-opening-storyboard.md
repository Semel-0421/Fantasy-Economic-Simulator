# Opening Animation Storyboard

Status: approved as a whole by the user on 2026-12-24. Korean copy: `2026-12-24-opening-storyboard.ko.md`. Production plan: `Docs/superpowers/plans/2026-12-24-opening-animation.md`.
Marks: **[User]** is the user's own decision; **[Proposal]** was filled in by Claude and approved with the whole board.

## 1. What it shows

A peddler who starts in a country village with one cart and a few coins becomes a trading house that links five continents. The opening shows the thrill of that growth before the first game starts. **[Proposal]**

- 2D pixel style, a cheerful fantasy trade town **[User]**
- 45 seconds, 8 cuts, no dialogue **[User]**
- The protagonist's face is never shown: only hands, the back, and a hooded side view. **[User]**
- Recurring images are coins, the cart and clothes. The few coins offered in cut 2 pour back in cut 6; the empty handcart of cut 1 becomes a wagon train in cut 7. **[User]**
- The protagonist's clothes change too: rough hemp at the start, fine silk in cut 7. **[User]**
- The start and the end are a pair: in cut 2 a hand in a rough sleeve signs a contract with a quill by candlelight; in cut 8 a hand in a silk sleeve writes a line on the map with a quill. **[User]**
- Two lines of text appear: "첫 시작은 겨자씨 같은 한 알." in cut 1 and "끝은 창대하리라" in cut 8. They borrow from the Bible: the mustard seed (Matthew 13:31–32) and "thy latter end should greatly increase" (Job 8:7). Working English: "It begins as one grain, small as a mustard seed." and "Its end shall be great." **[User]** (the English wording is a working translation)

## 2. At a glance

![Storyboard rough](2026-12-24-opening-storyboard.svg)

Composition sketches, not game art. Pink marks camera and motion. The labels in the sheet are Korean.

## 3. Common format [Proposal]

| Item | Value | Reason |
|---|---|---|
| Frame | 1600×900 | the size of the existing scene art (market, gate, cart) |
| Colours | about 32 per scene | the existing scene art has 32 |
| Video | 60 frames a second, 2700 frames | smooth motion (user, 2026-12-24) |
| Loops | 30 pictures a second or more, at least 2 seconds long | smooth motion (user, 2026-12-24) |
| Text | none baked into the game's video file | the game overlays the two lines and the title in the player's language; the YouTube master has the lines and the title in English only (user, 2026-12-26) |
| YouTube | 3200×1800, scaled 2× | a whole multiple keeps pixels sharp |

## 4. The cuts

Paths of existing art are relative to `Tools/v44/` on branch `claude/v44-m2-verify`.

### Cut 1 · The empty cart at dawn (0:00–0:04, 4 s)

| | |
|---|---|
| Picture | The edge of a village in a misty dawn. An empty handcart front right, one lit window back left |
| Camera | Slow push-in on the cart; near layers grow more than far ones |
| Motion | The sun rises a little and its light grows. Clouds drift, chimney smoke rises, mist drifts and thins. The light changes gradually, layer by layer, from the horizon to the ground: sky, clouds, hills, houses, ground. The window's glow fades as the day takes over, while the pane stays lit (user, 2026-12-24) |
| Sound | Birds and wind. Music starts quietly on one instrument |
| Line | From 0:01 to 0:03.5 "첫 시작은 겨자씨 같은 한 알." fades in and out in the middle of the sky |
| Into next cut | The frame darkens into the black background of cut 2 |
| Art needed | sky, far hills, village houses, ground and road, empty handcart (each in 4 pictures of light), far and near clouds, sun, sun glow, chimney smoke (60 frames in each light), window glow, 2 mist layers |
| Existing art | none |

### Cut 2 · A contract by candlelight (0:04–0:09, 5 s)

| | |
|---|---|
| Picture | Black background. A candle flares up and shows a contract on a desk and a hand in a rough hemp sleeve |
| Camera | Fixed |
| Motion | 0:04–0:05 the candle flares in the dark and its light spreads. 0:05–0:07 the hand signs the contract with a quill. 0:07–0:09 the hand pushes three coins toward the viewer; they glint in the candlelight |
| Sound | The candle catching, the quill scratching, coins sliding |
| Into next cut | The candlelight fills the frame and becomes the morning of cut 3 |
| Art needed | dark desk with the contract, spreading candle glow, candle (60 frames), hand in a hemp sleeve holding a quill (64 frames), hand pushing coins (36 frames), signature, 3 coins, sparkle |
| Existing art | `assets/ui/icons/coin.png`, `assets/ui/icons/quill.png`, `assets/scenes/ledger-pixel.png` |

The writing and the signature on the contract are unreadable strokes, so they belong to no language. **[Proposal]**

### Cut 3 · The first purchase (0:09–0:14, 5 s)

| | |
|---|---|
| Picture | Morning market. Striped stalls on the left, the cart on the right |
| Camera | Pan left to right; front, middle and back layers move at different speeds |
| Motion | The protagonist (back view) loads crates; the stack grows from 1 to 4 on the beat. Awnings and flags sway |
| Sound | Market noise. The main theme starts |
| Into next cut | Straight cut on the beat |
| Art needed | sky, back buildings, 2 stalls, ground, cart (0 to 4 crates), protagonist's back in hemp (64 loading frames), 1 merchant |
| Existing art | `assets/scenes/market-scene-pixel.png`, `assets/scenes/stall-pixel.png` |

### Cut 4 · Leaving the gate (0:14–0:20, 6 s)

| | |
|---|---|
| Picture | The town gate from the front. Fields and a road beyond it. Luna on the right, in her furry look (a white rabbit in a purple hood with a crescent moon) |
| Camera | Push forward through the gate; the gate frame leaves the picture |
| Motion | The portcullis rises. Luna waves. The cart shrinks into the gate |
| Sound | Chains. Instruments join the music |
| Into next cut | The light beyond the gate brightens the frame |
| Art needed | sky, wall and towers, portcullis, fields beyond the gate, ground, cart from behind, Luna in her furry look (60 waving frames) |
| Existing art | `assets/scenes/gate-pixel.png`, `native/locals/furry/popup/074.png` |

### Cut 5 · Four seasons on the road (0:20–0:27, 7 s)

| | |
|---|---|
| Picture | The road from the side. The cart stays in the middle of the frame |
| Camera | Fixed. Only the background flows right to left |
| Motion | The protagonist walks pulling the cart (loop). The background goes spring, summer, autumn, winter (about 1.7 s each). Eyes glint in the autumn wood and pass. Snow falls in winter |
| Sound | Wheels. One low note at the robber shadow |
| Into next cut | Snow covers the frame |
| Art needed | 4 background sets of one composition (sky, far mountains, trees, ground), road, loaded handcart, protagonist's side view in the hemp clothes of cuts 3 and 7 with the hood up (120 walking frames; the user dropped the teal cloak on 2026-12-26, because it broke the link with the cuts around it), robber eyes, snowflakes |
| Existing art | none |

### Cut 6 · The first big sale (0:27–0:31, 4 s)

| | |
|---|---|
| Picture | Two quick shots. (1) the cart arrives in a big city (1.5 s) (2) coins pour onto a counter (2.5 s) |
| Camera | (1) tilt up to show the size of the city (2) fixed, a slight shake as the coins land |
| Motion | Coins fall and pile up. The scales tip |
| Sound | Crowd, pouring coins. The first peak of the music |
| Into next cut | The coin pile glints |
| Art needed | city view (sky, tall buildings, ground), full cart, counter, scales, falling coins (60 frames), coin pile (3 stages) |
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
| Art needed | sky, fields and road, sea and pier, handcart, wagon (60 horse-walk frames), workshop, smoke (60 frames), merchant ship, 4 outfits of the protagonist's back, sparkle |
| Existing art | `assets/scenes/cart-pixel.png`, `assets/scenes/workshops.png`, `assets/map/caravans/boat.png` |

The order is that of the game's ranks (peddler, trader, merchant house, company).

### Cut 8 · Five continents (0:38–0:45, 7 s)

| | |
|---|---|
| Picture | Five continents on a parchment map. Model ships move as if setting sail. A hand in a silk sleeve writes a line with a quill |
| Camera | Pull back from close on the model ships until the whole map shows |
| Motion | 0:38–0:40.5 three model ships slide outward from the middle continent and dotted routes are drawn behind them. 0:40.5–0:43.5 a hand in a silk sleeve writes the line on the lower part of the map with a quill. 0:43.5–0:45 the hand leaves; the frame holds |
| Line | "끝은 창대하리라", appearing from the left where the quill has passed |
| Sound | Wooden model ships sliding, the quill scratching. The quill's last stroke is the last beat of the music |
| Title | The game overlays it from 0:43.5, once the line is written. The top centre of the frame is kept clear |
| After the end | The start menu appears over the held last frame |
| Art needed | parchment map (5 continents and the border), dotted routes, 3 model ships, hand in a silk sleeve holding a quill (64 frames) |
| Existing art | `assets/map/towns/*.png`, `assets/ui/icons/quill.png` |

The game builds a new world for every game, so the map is a symbolic picture, not a real world.
The user dropped the seal stamp on 2026-12-24.

## 5. Music [Proposal]

One 45-second piece; the cuts change on the beat. Chosen by the user on 2026-12-24: a Google Flow Music take at 120 BPM, cut to 45 s (the plan's Task 6 has the files). Sound effects come from free assets (user, 2026-12-24).

| Span | Cuts | Feel |
|---|---|---|
| 0:00–0:09 | 1, 2 | the first 3 s are birds and wind only; from 0:03 a solo lute, quiet |
| 0:09–0:20 | 3, 4 | main theme starts, instruments join |
| 0:20–0:27 | 5 | a walking beat, travelling |
| 0:27–0:31 | 6 | the music carries on; the coin effects make the peak |
| 0:31–0:38 | 7 | grows stage by stage |
| 0:38–0:45 | 8 | last peak; the final chord at 0:43 with the quill's last stroke, then the tail |

## 6. Amount of art [Proposal]

| Cut | Background layers | Moving art |
|---|---|---|
| 1 | 5 in 4 pictures of light | clouds 2 layers, sun and its glow, smoke 60 frames in each light, window glow, 2 mist layers |
| 2 | 2 | candle 60 frames, quill hand 64 frames, coin-pushing hand 36 frames, signature, 3 coins, sparkle |
| 3 | 4 | loading 64 frames, cart in 5 states |
| 4 | 5 | waving 60 frames, cart from behind |
| 5 | 4 sets | walking 120 frames, eyes, snowflakes |
| 6 | 5 | falling coins 60 frames, pile in 3 stages |
| 7 | 3 | horse walk 60 frames, smoke 60 frames, handcart, wagon, workshop, ship, 4 outfits |
| 8 | 2 | 3 model ships, silk-sleeved quill hand 64 frames |

Claude makes the art in Blender (user, 2026-12-24, for the opening) and does camera, motion and compositing.

## 7. Not decided yet

Luna is furry in the video (user, 2026-12-24). That the game's own looks may differ is not a problem (user): scenarios will use a fixed mix of looks, and the random-seed free mode will let the player pick random looks or one fixed species.

1. **The two lines in other languages.** Each release language needs both lines. They borrow from scripture rather than quote it, so the proposal is to translate the meaning per language.
2. **Joining the start menu.** Using the last frame of cut 8 as the start menu's background joins them without a break. Changing the start menu is Codex's work.
