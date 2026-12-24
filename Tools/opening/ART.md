# Art of the opening

The art is made by script in Blender (`blender/art/`): flat 2D shapes (`flat.py`, from cut 2 on) or simple 3D models rendered flat (cut 1), written as the PNG layers that `blender/art_manifest.json` lists. Hand-over check, from `Tools/opening`: `python blender/check_art.py --cut <n>` must print `art ok`.

## Files

- A file is `public/art/c<cut>/<name>.png`. The manifest's `w` and `h` are the size of one frame; a sheet has its `frames` side by side, so it is `w × frames` wide.
- PNG with alpha, except skies that fill the frame.
- Every frame of a sheet of sprites keeps 2 transparent pixels at its left and right edges. Smooth scaling would otherwise pull in the neighbouring frame. Layers wider than the picture need no margin, because their edges are never in view.
- If the art needs another size or frame count, change the manifest in the same commit.

## Look

- One art pixel is 2×2 screen pixels, on whole pixels of the layer. No anti-aliasing; steps between colours are dithered.
- About 32 colours per scene, close to the palette of the game's scenes (`Tools/v44/assets/scenes/*.png`). A scene whose light changes has one palette of at most 32 colours per time key.
- Soft layers (mist, glow, shadow) use palette colours at a few fixed opacities. A shadow on the ground is baked into the ground's picture: a solid layer whose light changes has only clear and solid pixels.
- Light that changes is a sheet of time keys: the same models under another sun. A lamp or a candle keeps its own colour in every key; only its glow changes. The film crossfades from one key to the next. When all keys do not fit in the 16,384 pixels a texture can be wide, each key gets a sheet of its own (`smoke_0` to `smoke_3`).
- No text and no readable writing in any picture. The contract, the signature and the map carry strokes, not letters.

## Style

The opening must look like the game itself. References to match, never to copy: Luna's portrait (`074.png`), the ledger scene (`assets/scenes/ledger-pixel.png`), the icons `assets/ui/icons/coin.png` and `quill.png`, and cut 1. Before a cut's sheets are rendered, put crops of its new art beside crops of cut 1, the ledger scene and Luna, all enlarged 2× with nearest neighbour, and compare. Where a rule below and the reference art disagree, the reference art wins.

- Anime-style 2D: flat fills in chosen tones. No interpolated or computed lighting, no modelled gradients.
- At most three tones per material (light, base, one shadow) besides the outline and a line colour for creases. Wood under a lamp may use more steps of one ramp, because the light falls off across it.
- A dark outline around every form and between forms: fingers, cuff, folds, planks, coins, paper. It is the shared darkest colour, a deep purple-blue, never black. One art pixel wide. A figure close to the viewer gets two on its outer silhouette only (`paint(bold="outer")`); its inner lines stay at one, so that they match the props.
- Simple, rounded, slightly chunky shapes that read as one-colour silhouettes. Features at least 2 art pixels wide; parts overlap or leave a gap.
- Hands: palm first, then thumb, then fingers of unequal length, each a tapering shape on a flat skeleton. One flat skin tone, one shadow, a small highlight, one short line per joint, the nail a small lighter patch. No tendons, no knuckle modelling.
- Cloth: flat tones, a regular weave of pixels that keeps still within its sheet, a few outlined folds, an outlined cuff with stitches.
- Small outlined detail on surfaces: plank gaps, nails, knots, trim, stitches.
- One light direction per scene; the shadow follows the light, not the outline. Shadows lean to purple, highlights to yellow. Few large clusters of each tone.
- Ordered dither only between neighbouring tones, and only on large still surfaces (wood, paper) and soft light. Never on a hand, a coin or anything that moves.
- Warm, saturated and cheerful, also at night: honey and red-brown wood, cream paper, gold, with teal and purple accents. The dark is deep brown and purple, not grey or black. Prefer the colours of cut 1 and of the ledger scene.
- Motion: move the 2D joints, do not redraw. Eased spacing, a small gathering before a push, loose ends (the feather) a few frames late.

The rules on outline width and colour, silhouettes, clusters, dither, hands and motion draw on public pixel-art guides (with-pebbly/aseprite-ai-artist `rules/`, mankidev/codixel).

## Characters

- The protagonist's face is never shown: hands, back and a hooded side view only.
- Clothes: rough hemp (cuts 2 and 3), an old hood and cloak (cut 5), then the four outfits of cut 7: hemp, travelling clothes with a leather vest, a finely dyed coat, a silk coat with gold embroidery. The sleeve of cut 8 is the silk of the fourth outfit.
- Luna (cut 4) has her furry look: a white rabbit with red eyes in a purple hood with a gold hem and a crescent moon, a green scarf with a crescent clasp; waist-up, drawn flat by `c4.py`, her eyes, nose and mouth set pixel by pixel. Reference: `Tools/v44/native/locals/furry/popup/074.png` on branch `claude/v44-m2-verify`.

## What each cut needs

Paths of existing art are under `Tools/v44/`, on the same branch.

| Cut | Art | Existing art to match |
|---|---|---|
| 1 | sky, far hills, houses, ground and road, empty handcart (each in 4 steps of light), far and near clouds, sun, sun glow, chimney smoke, window glow, 2 mist layers | none |
| 2 | dark desk with the contract, candle glow, candle, hand in a hemp sleeve with a quill, hand pushing coins, signature as the pen draws it (one picture for each of the hand's), coin, sparkle | `assets/ui/icons/coin.png`, `assets/ui/icons/quill.png`, `assets/scenes/ledger-pixel.png` |
| 3 | sky, back buildings, 2 stalls, ground, cart with 0 to 4 crates (cut 1's handcart model at its last light, the one piece not drawn flat), a crate, awning valances and pennants swaying, protagonist's back in hemp, merchant | `assets/scenes/market-scene-pixel.png`, `assets/scenes/stall-pixel.png` |
| 4 | sky, wall and towers, portcullis, fields beyond the gate, ground, cart from behind with its two wheels turning, the protagonist pulling it (cut 3's hemp clothes), Luna raising a paw and waving (the sky and the tower flags are cut 3's) | `assets/scenes/gate-pixel.png`, `native/locals/furry/popup/074.png` |
| 5 | sky, far mountains, trees and ground in 4 seasons (one composition, tiling sideways), loaded handcart, wheel, protagonist walking, robber eyes, snowflakes | none |
| 6 | city sky, tall buildings, ground, full cart, counter, scales, falling coin, coin pile in 3 stages | `art/shop.png`, `assets/scenes/finance-pixel.png` |
| 7 | sky, fields and road, sea and pier, wagon with a walking horse, workshop, smoke, merchant ship, protagonist's back in 4 outfits (the handcart is cut 5's, the sparkle cut 2's) | `assets/scenes/cart-pixel.png`, `assets/scenes/workshops.png`, `assets/map/caravans/boat.png` |
| 8 | parchment map with 5 continents, dotted routes, model ship, hand in a silk sleeve with a quill | `assets/map/towns/*.png`, `assets/ui/icons/quill.png` |
