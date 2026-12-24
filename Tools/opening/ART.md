# Art of the opening

The art is made by script in Blender (`blender/art/`): simple 3D models, rendered flat into the PNG layers that `blender/art_manifest.json` lists. Hand-over check, from `Tools/opening`: `python blender/check_art.py --cut <n>` must print `art ok`.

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

## Characters

- The protagonist's face is never shown: hands, back and a hooded side view only.
- Clothes: rough hemp (cuts 2 and 3), an old hood and cloak (cut 5), then the four outfits of cut 7: hemp, travelling clothes with a leather vest, a finely dyed coat, a silk coat with gold embroidery. The sleeve of cut 8 is the silk of the fourth outfit.
- Luna (cut 4) has her furry look: a white rabbit in a purple hood with a crescent moon. Reference: `Tools/v44/native/locals/furry/popup/074.png` on branch `claude/v44-m2-verify`.

## What each cut needs

Paths of existing art are under `Tools/v44/`, on the same branch.

| Cut | Art | Existing art to match |
|---|---|---|
| 1 | sky, far hills, houses, ground and road, empty handcart (each in 4 steps of light), far and near clouds, sun, sun glow, chimney smoke, window glow, 2 mist layers | none |
| 2 | dark desk with the contract, candle glow, candle, hand in a hemp sleeve with a quill, hand pushing coins, signature, coin, sparkle | `assets/ui/icons/coin.png`, `assets/ui/icons/quill.png`, `assets/scenes/ledger-pixel.png` |
| 3 | sky, back buildings, 2 stalls, ground, cart with 0 to 4 crates, protagonist's back in hemp, merchant | `assets/scenes/market-scene-pixel.png`, `assets/scenes/stall-pixel.png` |
| 4 | sky, wall and towers, portcullis, fields beyond the gate, ground, cart from behind, Luna waving | `assets/scenes/gate-pixel.png`, `native/locals/furry/popup/074.png` |
| 5 | sky, far mountains, trees and ground in 4 seasons (one composition, tiling sideways), loaded handcart, wheel, protagonist walking, robber eyes, snowflakes | none |
| 6 | city sky, tall buildings, ground, full cart, counter, scales, falling coin, coin pile in 3 stages | `art/shop.png`, `assets/scenes/finance-pixel.png` |
| 7 | sky, fields and road, sea and pier, wagon with a walking horse, workshop, smoke, merchant ship, protagonist's back in 4 outfits (the handcart is cut 5's, the sparkle cut 2's) | `assets/scenes/cart-pixel.png`, `assets/scenes/workshops.png`, `assets/map/caravans/boat.png` |
| 8 | parchment map with 5 continents, dotted routes, model ship, hand in a silk sleeve with a quill | `assets/map/towns/*.png`, `assets/ui/icons/quill.png` |
