# Art of the opening

The art is made by script in Blender (`blender/art/`): flat 2D shapes (`flat.py`, from cut 2 on) or simple 3D models rendered flat (cut 1), written as the PNG layers that `blender/art_manifest.json` lists. Hand-over check, from `Tools/opening`: `python blender/check_art.py --cut <n>` must print `art ok`.

## Files

- A file is `public/art/c<cut>/<name>.png`. The manifest's `w` and `h` are the size of one frame; a sheet has its `frames` side by side, so it is `w × frames` wide.
- PNG with alpha, except skies that fill the frame.
- Every frame of a sheet of sprites keeps 2 transparent pixels at its left and right edges. Smooth scaling would otherwise pull in the neighbouring frame. Layers wider than the picture need no margin, because their edges are never in view.
- If the art needs another size or frame count, change the manifest in the same commit.

## Look

- One art pixel is 2×2 screen pixels, on whole pixels of the layer. No anti-aliasing; steps between colours are dithered.
- About 32 colours per scene, close to the palette of the game's scenes (`Tools/v44/assets/scenes/*.png`). A scene whose light changes has one palette of at most 32 colours per time key, and cut 5 has one per season.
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

## Cel technique

The user asked for cel animation technique (2026-12-24): the way Japanese animation is made, with characters painted flat on cels and laid over painted backgrounds. In this film it means the following.

- Cel and background are two kinds of picture. A cel is anything that acts: a character, a hand, a prop that is handled, an animal. A cel has an ink line, flat fills and no texture or dither at all. A background is painted: it may carry more tones, grain, dither and small detail, and its lines are thinner and coloured (a darker shade of the surface), so that the inked cel stands out in front of it. A background piece that passes in front of a cel (a pillar, a stall post, grass) is a "book": cut it out as its own layer.
- Colour model. Every recurring character has one model, set once and imported by every cut: for each material a normal colour, one shadow colour and, where it shines (eyes, hair, metal), a highlight; a second shadow only for the deepest places (inside a hood, under a chin). The model also fixes the proportions in head heights and the marks that make the character (Luna's crescent, the protagonist's teal patch). A cut in other light (dusk, snow, candle) uses a recoloured copy of the whole model, never a tint laid over it.
- Shadow is a drawn shape. One light direction per cut; the shadow's edge is hard and follows the form (under the fringe and hood on a face, under the chin, the far side of a limb, cloth folds). Highlights are small hard shapes.
- Colour trace. Lines inside a lit area that are not edges of the form (fur tufts, the edge between light and shadow where it needs a line, blush, a highlight's rim) are drawn in a darker shade of their own fill, not in ink. The ink line is kept for the silhouette and for where one form overlaps another.
- Animate from key poses. Write each action as its key poses (the extremes), add a breakdown where the path must curve, and let the in-betweens favour the keys: most of the time is spent near a key, the change between keys is quick. Before a key, a small move the other way; after it, a slight overshoot and a settle. Limbs travel on arcs. Never a straight even drift from one pose to the next.
- Holds are alive. A character that waits keeps a moving hold: breath of one art pixel, a blink (open, half, closed, half, open, about a quarter of a second, every 2 to 4 seconds and not on the beat), ears, hair, scarf or cloak following the last move a few frames late and settling.
- Draw only what moves. Eyes, mouth, an arm, an ear and loose cloth are their own shapes on top of a held body, so that a wave or a blink changes nothing else. A mouth has three shapes (closed, half, open).
- Timing. The film stays at 60 frames a second with gliding camera and layers (decision D6). Characters move smoothly too and do not step in held drawings ("on twos"): the user compared Luna's wave both ways and kept the smooth one (2026-12-24).
- Fast moves may use one smear picture, and speed lines, in the two brightest colours of the thing that moves.
- Finishing light (what the camera department adds to cels): a glow around a light source, one soft gradient from an edge of the frame, a rim of light on the side of a character facing the light. Each is a soft layer in palette colours at a few fixed opacities, as the Look section says.

Numbers and details found in public repositories (edenfunf/reelmimic `.claude/skills/anime-cel`, the one codeable 2D cel skill found; Gamezxz/pixel-art-studio; Cray5TP/anime-satsuei; calesthio/generative-media-skills; read as text, not installed; their authors' tuning, untested here). No source gave studio rules for colour models, colour trace or timing sheets with numbers, so the bullets above remain the lead's own account of the technique.

- Shadow colour from the normal colour: a little darker, more saturated, hue turned a few degrees toward blue-purple. Examples from the anime-cel skill: skin fde9de → f1bda9 (hue −4°, saturation .12 → .30, value −5%); brown hair 94513f → 643230 (value × .67). A ramp rule: shadow hue about 14° toward 240°, highlight about 14° toward 60°, shadow value × 0.6 to 0.9 by material.
- Shadow shape by offset: a form's shadow is the form minus a copy of itself shifted toward the light, which leaves a crescent on the far side; its depth about 5 to 6% of the form's size. The rim of light is the same on the lit side, 2 to 2.5%. Hair or a hood throws a hard shadow on the forehead, the jaw on the neck. The hair's highlight is one blocky band at a fixed height round the skull.
- An anime eye, bottom to top: a cool off-white; the iris with a gradient dark above and light below; the pupil a little high; a lighter glow in the lower iris; the iris rim; a large catch-light on the light's side above and a small one opposite below; a band of lid shadow across the top of the eye; the thick upper lash with a flick, the crease, a thin partial lower lash. Brows are drawn over the fringe. Blush is a flattened oval under the eye.
- Line: heavier on the outer silhouette and on the shadow side; one line colour per character, never pure black; parts of one group share one outline so that joints show no seam.
- Blink: the closed eye sits at the lower lid, not in the middle; only the upper lid moves and the corners stay. Drawings: almost half shut, shut, a slit, more than half open, open; five frames each at 60 a second when stepped; about every 3.3 seconds with a random offset. A change of expression passes through one nearly shut drawing.
- Mouth: closed, half, open; switch at once, never crossfade.
- Order of movement: body, head, arm, hair, cloth. Loose parts follow as a damped spring (the skill uses stiffness 6 and frequency 14 in its own units) or, simply, one drawing late.
- A drawn action: anticipation 4 to 8 frames, the action itself 2 to 4 frames with a smear, a springy overshoot (the skill uses e^(−6t)·sin(18t)), then a hold. An impact picture lasts 1 to 3 frames. Spacing is tight near a stop and wide in the middle; even spacing looks mechanical.
- Stepped timing in a 60-frame film: "twos" of film (12 drawings a second) are 5 frames a drawing exactly; "threes" (8 a second) alternate 7 and 8; "ones" (24 a second) alternate 2 and 3. Camera and particles stay at 60 while only the character's drawings step. The sources differ on whether television's default is twos or threes.
- Backgrounds in the sources are painted without lines. Pixel art at this scale needs edges, so this film keeps thin coloured lines on backgrounds (the lead's choice).
- Finishing light, as one author tuned it (lengths as shares of the frame's height): diffusion as a lightened blur of .012 at .45; glow from the brightest parts, radius .035; vignette .22. With a small palette: grade by swapping the palette per scene, make gradients stepped or dithered, make backlight a hard mask plus glow, and leave out colour fringing and grain.

## Figures, framing and direction

Collected from public agent skills, read as text and not installed (with-pebbly/aseprite-ai-artist `rules/30` to `38` and `91`; wuwangzhang1216/DirectorSKILL `references/`; iart-ai/motion-design-skills; calesthio/generative-media-skills; smixs/visual-skills). They are their authors' claims, untested here until a cut is built by them. Where one disagrees with the game's reference art, the reference art wins.

Figure and pose
- Draw the line of action first: a C curve for effort, an S for ease, a straight diagonal for a reach. Shoulders and hips tilt opposite ways; the side that carries the weight pinches, the free side stretches. A body stacked straight over its feet reads as standing still.
- Keep background showing between an arm and the body, and test every pose as a flat one-colour silhouette. Round shapes read friendly, square sturdy, pointed dangerous.
- Proportions in head heights: 3 to 4 for a game figure, 5 to 6 for a youth, 7.5 to 8 for an adult. The shoulder line sits a third of a head under the chin, the wrists at the crotch, the knees at three quarters of the height down. A hand is about three quarters of a head tall, a foot in side view about one head long.
- On model: the head, shoulder, belt, knee and sole sit on the same rows in every picture of a character; the marks that never change are listed apart from what may vary.
- Hands: block a mitten, then the thumb, fingers only when the hand is large enough. Six hands are enough to reuse: relaxed, fist, open, pointing, gripping, reaching or waving.
- A back view is hair, nape, shoulders and gear; the outline of hair and collar matches the front.

Face (H is the height from the top of the hair to the chin)
- Eye line at 50 to 56% of H, lower (56 to 65%) for a cute face. Brows at 38 to 42%, mouth at 77 to 83%.
- Three-quarter view: shift the face's centre line, narrow the far eye, break the far cheek's outline, show the near ear.
- In a portrait an eye is about a quarter of the face's width, the gap between the eyes 1 to 1.5 eye widths. One catch-light, upper left, in the same place in both eyes.
- An expression is built in this order: brows, lower lid and cheek, pupils. Break the symmetry a little.
- Hair or fur is 3 to 5 masses with one band of highlight. Blink every 2 to 4 seconds; hold a mouth shape for at least 80 ms (5 frames).

Frame
- One focal point per frame: it gets the strongest contrast of light and dark, the sharpest detail and the accent colour. It must still be clear when the frame is turned grey. Keep two steps of value between a character and what is behind it.
- No tangents: forms overlap clearly or leave a gap.
- Room to look and move: none for a front view, about 60/40 for a three-quarter view, up to two thirds of the frame ahead of a profile or a walker. Headroom of 5 to 10% in a medium shot; eyes on the upper third in a close-up.
- Thirds of this frame lie at x 533 and 1067, y 300 and 600; keep what matters 5% (80 and 45 px) inside the edge.
- At most three planes of depth. Farther means lighter, less saturated, nearer the sky's colour, with small shapes dropped. A dark foreground shape on one or two edges frames the subject. Parallax: back 0.1 to 0.3 of the camera's move, middle 0.5 to 0.7, front 1.0 to 1.5.

Shots and cuts
- Shot sizes: extreme wide (the figure an eighth of the height or less), wide, medium, medium close, close, extreme close. From one cut to the next change the size by two steps, or by one step and the angle.
- One camera move per cut, eased. Travel keeps its screen direction across a cut (the protagonist heads the same way through the film unless a turn is shown). Keep the subject within about 15% of the frame's width across a cut, or put it clearly opposite.
- A dissolve of 6 to 10 frames (at 24 a second; 15 to 25 at 60) softens a cut, 12 to 24 (30 to 60) says time has passed, longer says a new place.
- Hold most cuts with a camera move and spend drawn motion on one peak per cut.
- Music: the picture's hit lands on the beat or 1 to 2 frames before it; cut on phrases of 2, 4 or 8 beats; the biggest picture on the strongest beat. Do not give three cuts in a row the same length.

Check before a cut is called done
- The focal point is clear at full size and in grey. The silhouette reads. No tangents. Room to look. Three planes at most.
- Screen direction, the held hand, props and clothes match the cuts before and after. The character matches its model.
- The frames on both sides of each cut boundary have been looked at, and the cut has been watched at speed.

## Characters

- The protagonist's face is never shown: hands, back and a hooded side view only.
- Clothes: rough hemp (cuts 2 and 3), an old hood and cloak (cut 5), then the four outfits of cut 7: hemp, travelling clothes with a leather vest, a finely dyed coat, a silk coat with gold embroidery. The sleeve of cut 8 is the silk of the fourth outfit.
- Luna (cut 4) has her furry look: a white rabbit with red eyes in a purple hood with a gold hem and a crescent moon, a green scarf with a crescent clasp; waist-up, drawn by `c4.py` as a cel close to her portrait (three-quarter head, tall three-tone eyes, tufted fur, hard drawn shadows); her colour model is the table `LUNA` in `c4.py`. Reference: `Tools/v44/native/locals/furry/popup/074.png` on branch `claude/v44-m2-verify`.

## What each cut needs

Paths of existing art are under `Tools/v44/`, on the same branch.

| Cut | Art | Existing art to match |
|---|---|---|
| 1 | sky, far hills, houses, ground and road, empty handcart (each in 4 steps of light), far and near clouds, sun, sun glow, chimney smoke, window glow, 2 mist layers | none |
| 2 | dark desk with the contract, candle glow, candle, hand in a hemp sleeve with a quill, hand pushing coins, signature as the pen draws it (one picture for each of the hand's), coin, sparkle | `assets/ui/icons/coin.png`, `assets/ui/icons/quill.png`, `assets/scenes/ledger-pixel.png` |
| 3 | sky, back buildings, 2 stalls, ground, cart with 0 to 4 crates (cut 1's handcart model at its last light, the one piece not drawn flat), a crate, awning valances and pennants swaying, protagonist's back in hemp, merchant | `assets/scenes/market-scene-pixel.png`, `assets/scenes/stall-pixel.png` |
| 4 | sky, wall and towers, portcullis, fields beyond the gate, ground, cart from behind with its two wheels turning, the protagonist pulling it (cut 3's hemp clothes), Luna raising a paw and waving (the sky and the tower flags are cut 3's) | `assets/scenes/gate-pixel.png`, `native/locals/furry/popup/074.png` |
| 5 | sky, far mountains, trees, ground and near plants in 4 seasons (painted backgrounds, tiling sideways); loaded handcart, wheel and the protagonist walking as cels, one colour model (`MODEL` in `c5.py`) recoloured per season; a cast shade, robber eyes, snow | none |
| 6 | city sky, tall buildings, ground, full cart, counter, scales, falling coin, coin pile in 3 stages | `art/shop.png`, `assets/scenes/finance-pixel.png` |
| 7 | sky, fields and road, sea and pier, wagon with a walking horse, workshop, smoke, merchant ship, protagonist's back in 4 outfits (the handcart is cut 5's, the sparkle cut 2's) | `assets/scenes/cart-pixel.png`, `assets/scenes/workshops.png`, `assets/map/caravans/boat.png` |
| 8 | parchment map with 5 continents, dotted routes, model ship, hand in a silk sleeve with a quill | `assets/map/towns/*.png`, `assets/ui/icons/quill.png` |
