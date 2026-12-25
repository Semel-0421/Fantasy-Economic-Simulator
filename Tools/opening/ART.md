# Art of the opening

The art is made by script in Blender (`blender/art/`): flat 2D shapes (`flat.py`), written as the PNG layers that `blender/art_manifest.json` lists. Hand-over check, from `Tools/opening`: `python blender/check_art.py --cut <n>` must print `art ok`.

## Files

- `python blender/verify_art.py --cut N` writes the contact sheets (`--pass` records what was verified); `python blender/check_art.py --verified [--cut N]` lists what is not.
- A file is `public/art/c<cut>/<name>.png`. The manifest's `w` and `h` are the size of one frame; a sheet has its `frames` side by side, so it is `w × frames` wide.
- PNG with alpha, except skies that fill the frame.
- Every frame of a sheet of sprites keeps 2 transparent pixels at its left and right edges. Smooth scaling would otherwise pull in the neighbouring frame. Layers wider than the picture need no margin, because their edges are never in view.
- If the art needs another size or frame count, change the manifest in the same commit.
- A frame-sized flat colour is not a file: `fill/<name>` layers are defined in `blender/build.py` (`FILLS`); `fill/cream` (ffe8c3) joins cut 7's sail to cut 8's parchment.

## Look

- One art pixel is 2×2 screen pixels, on whole pixels of the layer. No anti-aliasing; steps between colours are dithered.
- About 32 colours per scene, close to the palette of the game's scenes (`Tools/v44/assets/scenes/*.png`). A scene whose light changes has one palette of at most 32 colours per time key, and cut 5 has one per season. A cut split into shots has one palette of at most 32 colours per shot; what appears in two shots keeps its colours.
- Soft layers (mist, glow, shadow) use palette colours at a few fixed opacities. A shadow on the ground is baked into the ground's picture: a solid layer whose light changes has only clear and solid pixels.
- Light that changes is a sheet of time keys: one drawing, shown in the colours of each hour (`HOURS` in `c1.py`; the last hour is cut 3's morning). A flat shadow may join it once the sun is up. A lamp or a candle keeps its own colour in every key; only its glow changes. The film crossfades from one key to the next. When all keys do not fit in the 16,384 pixels a texture can be wide, each key gets a sheet of its own (`smoke_0` to `smoke_3`).
- No text and no readable writing in any picture. The contract, the signature and the map carry strokes, not letters.

## Style

The opening must look like the game itself. References to match, never to copy: Luna's portrait (`074.png`), the ledger scene (`assets/scenes/ledger-pixel.png`), the icons `assets/ui/icons/coin.png` and `quill.png`, and cut 1. Before a cut's sheets are rendered, put crops of its new art beside crops of cut 1, the ledger scene and Luna, all enlarged 2× with nearest neighbour, and compare. Where a rule below and the reference art disagree, the reference art wins.

- Anime-style 2D: flat fills in chosen tones. No interpolated or computed lighting, no modelled gradients.
- At most three tones per material (light, base, one shadow) besides the outline and a line colour for creases. Wood under a lamp may use more steps of one ramp, because the light falls off across it.
- A dark outline around every form and between forms: fingers, cuff, folds, planks, coins, paper. It is the shared darkest colour, a deep purple-blue, never black. One art pixel wide. A figure close to the viewer gets two on its outer silhouette only (`paint(bold="outer")`); its inner lines stay at one, so that they match the props.
- Simple, rounded, slightly chunky shapes that read as one-colour silhouettes. Features at least 2 art pixels wide; parts overlap or leave a gap.
- Hands: palm first, then thumb, then fingers of unequal length, each a tapering shape on a flat skeleton. One flat skin tone, one shadow, a small highlight, one short line per joint, the nail a small lighter patch. No tendons, no knuckle modelling.
- Cloth: flat tones, a few sparse weave threads that ride on the form (see Cel technique), a few outlined folds, an outlined cuff with stitches.
- Small outlined detail on surfaces: plank gaps, nails, knots, trim, stitches.
- One light direction per scene; the shadow follows the light, not the outline. Shadows lean to purple, highlights to yellow. Few large clusters of each tone.
- Ordered dither only between neighbouring tones, and only on large still surfaces (wood, paper) and soft light. Never on a hand, a coin or anything that moves.
- Warm, saturated and cheerful, also at night: honey and red-brown wood, cream paper, gold, with teal and purple accents. The dark is deep brown and purple, not grey or black. Prefer the colours of cut 1 and of the ledger scene.
- Motion: move the 2D joints, do not redraw. Eased spacing, a small gathering before a push, loose ends (the feather) a few frames late.

The rules on outline width and colour, silhouettes, clusters, dither, hands and motion draw on public pixel-art guides (with-pebbly/aseprite-ai-artist `rules/`, mankidev/codixel).

## Cel technique

The user asked for cel animation technique (2026-12-24): the way Japanese animation is made, with characters painted flat on cels and laid over painted backgrounds. In this film it means the following.

- Cel and background are two kinds of picture. A cel is anything that acts: a character, a hand, a prop that is handled, an animal. A cel has an ink line, flat fills and no dither or noise texture; lines that belong to its design (a cloth's weave strokes, stitches, a patch) are drawn as colour trace. Such marks are sparse (under about 8% of the surface), at least 2 art px long, and placed in the form's own coordinates so that they move with it; a dense or regular pattern of dots or checks is dither and shimmers when the cel moves (cut 2's sleeve, found by the motion check, 2026-12-24). A background is painted: it may carry more tones, grain, dither and small detail, and its lines are thinner and coloured (a darker shade of the surface), so that the inked cel stands out in front of it. A background piece that passes in front of a cel (a pillar, a stall post, grass) is a "book": cut it out as its own layer.
- Colour model. Every recurring character has one model, set once and imported by every cut: for each material a normal colour, one shadow colour and, where it shines (eyes, hair, metal), a highlight; a second shadow only for the deepest places (inside a hood, under a chin). The model also fixes the proportions in head heights and the marks that make the character (Luna's crescent, the protagonist's teal patch). A cut in other light (dusk, snow, candle) uses a recoloured copy of the whole model, never a tint laid over it.
- Shadow is a drawn shape. One light direction per cut; the shadow's edge is hard and follows the form (under the fringe and hood on a face, under the chin, the far side of a limb, cloth folds). Highlights are small hard shapes.
- Colour trace. Lines inside a lit area that are not edges of the form (fur tufts, the edge between light and shadow where it needs a line, blush, a highlight's rim) are drawn in a darker shade of their own fill, not in ink. The ink line is kept for the silhouette and for where one form overlaps another.
- Animate from key poses. Write each action as its key poses (the extremes), add a breakdown where the path must curve, and let the in-betweens favour the keys: most of the time is spent near a key, the change between keys is quick. Before a key, a small move the other way; after it, a slight overshoot and a settle. Limbs travel on arcs. Never a straight even drift from one pose to the next.
- Holds are alive. A character that waits keeps a moving hold: breath of one art pixel, a blink (open, half, closed, half, open, about a quarter of a second, every 2 to 4 seconds and not on the beat), ears, hair, scarf or cloak following the last move a few frames late and settling.
- Draw only what moves. Eyes, mouth, an arm, an ear and loose cloth are their own shapes on top of a held body, so that a wave or a blink changes nothing else. A mouth has three shapes (closed, half, open).
- Timing. The film stays at 60 frames a second with gliding camera and layers (decision D6). Characters move smoothly too and do not step in held drawings ("on twos"): the user compared Luna's wave both ways and kept the smooth one (2026-12-24). A character's own picture changes on every frame where a limb travels fast or a foot must hold on the ground, and at least on every second frame (30 pictures a second) elsewhere; its layer moves on every frame either way, and where the picture changes on every second frame the layer makes up the difference, so that no part stands still for a frame and then jumps.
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
- A hand seen from behind the figure: with the arm hanging, the thumb is on the inner side and the palm is turned to the viewer, so draw the palm (the ball of the thumb, the crease around it, fingertips folded in), not the knuckles. On the hip only the thumb lies on the back, pointing to the spine. Hands clasped behind the back both show the palm. At the brow the thumb is along the lower edge. Compare with photos of a person from behind (user, 2026-12-26).
- Cheek, ear and jaw are one piece of skin: no ink line between them, only a skin-toned shadow and the ear's own mark (user, 2026-12-26).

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

## One film: shots and continuity

The opening must watch like one animation, like a Japanese anime opening, and not like eight pictures in a row (user, 2026-12-24). The storyboard's eight cuts, what they show, the 45 s and the beat grid stay; inside a cut the lead splits the time into shots. `camera.SHOTS[cut]` lists the first frame of each shot of a cut (it always starts with 0); the continuity tests and `verify_motion.py` do not treat a shot's first frame as a jump.

- A shot lasts 1 to 3 s (2 to 6 beats). Longer only for cut 1's opening view, the one travelling shot of cut 5, cut 7's held view (the view must not change, so that only the clothes and the trade change) and cut 8's map (the film's closing picture).
- Every shot change and every main action lands on a beat (a multiple of 30 frames in the cut); smaller accents fall on the half beat.
- Something carries over every cut: the same gesture finished in the next place (match on action), the same shape in the same place on screen (coin, wheel, sun, a light), or an object passing close to the camera that wipes the picture. Inside a cut there is no dissolve between shots. White and black come only where the storyboard has them. Cut 7's cream is not a fade: it is the ship's sail passing close to the camera, which then is cut 8's parchment.
- The journey moves left to right or away into the picture, never right to left.
- What the shot is about is large: in a shot of a person or a hand at work the subject takes at least a third of the frame's height. A wide view establishes a place for 2 s at most, then the film goes closer.
- A closer view of art that exists is a whole-number enlargement (2×) of all its layers; a close-up that would need more is drawn new on the 2×2 grid.
- Accents: an impact shakes the camera 4 to 6 px and settles within 6 frames; a main move has its gathering, its overshoot and its settling; cloth, ears and pennants trail by 4 to 8 frames.

Frames below count from the start of the cut.

| Cut | Shot | What is seen | Into the next |
|---|---|---|---|
| 1 | 1a, 0–180 | The dawn view as built, the camera going toward the cart. The line of text lies over the sky until 210 | |
| 1 | 1b, 180–240 | The camera leaves the cart for the lit window and goes closer (most of the move after 210); the picture darkens round the window's glow | The glow stays on black and is the candle's glow of cut 2: same place on screen, same colour |
| 2 | 2a, 0–60 | The candle flares where the window's glow was | |
| 2 | 2b, 60–180 | The signing as built | |
| 2 | 2c, 180–300 | The push. The fingertips rest on the near third of each coin, so that the coins are seen while they move; the hand draws back from 262 and uncovers them; the glints are on uncovered metal (264, 268, 272); white from 276 | The push is finished in cut 3 |
| 3 | 3a, 0–60 | From white, seen from above like cut 2's desk: the same hand from the same angle (cut 2's pushing hand) slides the three coins on over a market counter in daylight, under the awning's striped shadow, while the merchant's hand slides a crate in from the top; the crate stops on beat 1 (30) with a shake; from 31 the hands swap goods, the merchant's hand on the coins, the protagonist's on the crate, and each draws its goods home | Cut on the beat |
| 3 | 3b, 60–120 | The market, wide, moving left to right as built; the protagonist carries the first crate to the cart; it lands on beat 4 | |
| 3 | 3c, 120–300 | A hard cut on the first crate's landing to the same layers at 2× round the cart, the protagonist and the merchant: crates 2, 3 and 4 land on 180, 210 and 240, each with a shake, the camera arriving with each crate; the merchant waves; on 270 the protagonist slaps the load, which wobbles and settles; on 285 he turns toward the shafts | Cut on the beat; cut 4 opens with the cart rolling |
| 4 | 0–360, one shot with three accents | The gate as built, the camera going forward through it. Accents on the beat: the portcullis reaches the top on beat 2 (60) with an overshoot and a shake; Luna comes into the frame from the lower right between 75 and 100, ears first, with a bounce and her ears trailing; she looks after the cart, raises the paw and waves, and on beat 5 (150) her eyes close in a wide smile with one sparkle; from 150 the camera goes through the gate, Luna's face and paw leaving the frame together by 270; the cart grows small on the road; white at the end | White: the open road |
| 5 | 0–420, one travelling shot | As built, through four seasons: each season changes behind a tree trunk that passes close to the camera, right to left, over the whole height of the frame (at the frame's centre on beats 4, 7 and 11: 120, 210, 330), the layers cut at the trunk's middle (`reveal`), with no dissolve. Petals in spring, leaves in summer and autumn, snow in winter | The snow thickens (`snow_near` denser, `snow_close` with large flakes from 352) and a white fill covers the frame over 398–414; the white clears on the city of cut 6 |
| 6 | 6a, 0–90 | From cut 5's white (`fill/white`, gone by 17), the great trading city in spring; the last snow (`c6/flakes`) thins out until 60; the protagonist walks the full handcart along the quay (`c5/handcart_spring`, `c5/wheel_spring`, `c5/hero_walk_spring_0`, `_1`, `c5/shade#spring`); from 30 to 85 the camera tilts up over the tiers of roofs to the guild hall and its clock | A hard cut on beat 3 (90) |
| 6 | 6b, 90–240 | A balance seen from the front on a counter (`c6/counter`), shelves of ledgers behind (`c6/wall`). A bag (`c6/bag_0`, `_1`) pours coins (`c6/coin#0` to `#5`) into the left pan, the coins leaving it from 105 to 186; the beam (`c6/beam_0` to `_3`) steps down on 120 and on the half beat after 146, and slams down on beat 6 (180) with a shake. Coins jump over the pan's rim and roll out on the counter (`c6/coin#spill9` to `#spill11`, `c6/coin_roll`, 180 to about 215), each with its contact shadow (`c6/coin_shade#0` to `#3`). A glint on the heap on 230–239 (`c4/sparkle#close`: the first ten pictures, twice as large, centred on screen (430, 520)) | The glint's last ten pictures play on frames 0–9 of cut 7 in the same place, now on the protagonist's back |
| 7 | 0–420, one held view that slowly draws back | The protagonist's back (`c7/hero_0` to `_9`) on a rise (`c7/rise`) above the road to the pier. The clothes change on the bar lines 120, 240 and 360 (from the first outfit at 0) through a flat cream silhouette and a sparkle (`c4/sparkle#close`, `#shoulder`): hemp with the fists at the sides; leather and green with the left hand on the hip; the blue coat, the right hand rising to the brow as the ship comes in; crimson silk with gold, the hands clasped behind the back. Meanwhile the handcart (`c7/handcart`) stands by the road, three wagons (`c7/wagon_0` to `_2`) arrive and stop one behind the other, the workshop (`c7/workshop`) goes up on 240 with dust and then smokes, the ship (`c7/ship`) comes in from 294 and is at the pier on 360, its flag (`c7/flag`) flying; the windmill (`c7/mill`) turns throughout | The ship's mainsail unfurls at 372, swells towards the camera from 386 and covers the screen (`c7/sail_0` to `_4`); its cream (`fill/cream`, ffe8c3) holds on 414–419 and is the parchment of cut 8 |
| 8 | 0–420, one shot | From the cream (`fill/cream`, gone by 13) the parchment map (`c8/map`) appears at twice its size and the view eases back to the whole map by 150. Three model ships (`c8/ship_red`, `_teal`, `_amber`) set out on beats 1, 2 and 3 (30, 60, 90) along dotted routes drawn as they sail (`c8/route_red` to the snow continent, `_teal` to the woods, `_amber` to the desert; the volcano continent has no route). The hand in the silk sleeve comes in with the quill on 150–168 (`c8/hand_quill_0` to `_5`), writes, and ends with a flourish and a sparkle (`c4/sparkle`) on the film's last chord (frame 300 of the cut); it has left by 349 and the picture holds to 419 | The end of the film. The two lines of text are not in the film: the client lays them over it from `blender/captions.json` |

## Characters

- The protagonist's face is never shown: hands, back and a hooded side view only.
- His mark is a teal patch on the outer side of the right forearm's sleeve, about a third of the way from the cuff to the elbow, where the close-up of cut 2 shows it. It is in view in every picture in which that part of the sleeve is.
- Clothes: rough hemp (cuts 2 to 6 and the start of cut 7), with a belt, a strap across the chest and a bag at the right hip where the body is seen. In cuts 5 and 6 the tunic's own hood is up and brown hair shows at its front: no cloak, so that the viewer knows them again (user, 2026-12-26). The hemp keeps its colours in every season; only in autumn it is one tone lighter, because the fields behind it have its colour. Then the four outfits of cut 7: hemp, travelling clothes with a leather vest, a finely dyed coat, a silk coat with gold embroidery. The sleeve of cut 8 is the silk of the fourth outfit.
- The silk's colour model (cuts 7 and 8): crimson c23f45, shadow 75404a; gold f9cd83 with ffb84d and ad632f; lining cream ffe8c3; emblem teal 39637a and 50879c. On the silk the teal patch of the right forearm is an embroidered emblem with a gold edge.
- Luna (cut 4) has her furry look: a white rabbit with red eyes in a purple hood with a gold hem and a crescent moon, a green scarf with a crescent clasp; waist-up, drawn by `c4.py` as a cel close to her portrait (three-quarter head, tall three-tone eyes under soft brows, tufted fur, the hood's shadow on her cheek, hard drawn shadows); her shirt is cream linen, as in the portrait, so that it never reads as fur; the hood's cape hangs from the raised arm; her colour model is the table `LUNA` in `c4.py`. Reference: `Tools/v44/native/locals/furry/popup/074.png` on branch `claude/v44-m2-verify`.

## Body proportions

The user asked for natural human proportions (2026-12-24). People in this film are anime-style adults, not chibi. A figure is measured along its limbs, so that a bent pose measures the same as a standing one; the head is the skull from crown to chin, without hood, hat, hair or ears.

- Height (head + chin to hip joint + thigh + shin down to the sole): 6 to 7 heads; the protagonist 6.5 in every cut. A hood or hat adds at most a quarter of a head above the crown.
- Legs (hip joint to sole) are 46 to 52% of the height; thigh and shin are about equal (0.9 to 1.15).
- Arm without the hand (shoulder to wrist) is 30 to 36% of the height; upper arm and forearm about equal (0.9 to 1.2). With the arm hanging, the elbow is at the waist and the wrist at the hip joint.
- A hand is 0.65 to 0.85 of a head long, a foot in side view 0.9 to 1.15.
- Shoulders, seen from the front or back, are 1.5 to 2.1 heads wide; the neck is visible (0.2 to 0.35 of a head) unless a hood or scarf covers it.
- Luna is drawn after her portrait: a large head on a slight body, about 5.5 heads if she stood. Her arm and hand follow the same shares of that height.
- A far figure of less than 40 art pixels keeps the height and the leg share and may drop the rest.

Every figure script lists these landmarks for each key pose and calls `flat.check_figure`, which stops the build when a share is out of range.

## Verification

Every asset is verified once after it is drawn or redrawn, by someone who did not draw it (user, 2026-12-24). A cut is not done while one of its assets is unverified.

- `blender/verify_art.py` makes one contact sheet per asset in `out/verify/` (pictures spread over the sheet's length, enlarged, over a mid grey; the last picture beside the first for a loop, the right edge beside the left for a tiling layer) and keeps `blender/art_verified.json`: asset, the hash of the PNG that was passed, the date. A redrawn asset has a new hash and counts as unverified again. `check_art.py --verified` lists what is not verified.
- The verifier looks at each contact sheet and checks: the silhouette reads; nothing is cut off at the sheet's edge that should not be; no stray or orphan pixels, no broken outline; line, fill and shadow follow the Style and Cel sections; the light comes from the cut's one direction; a figure matches Body proportions and its colour model, the same marks and clothes in every picture; a loop closes without a jump; a tiling layer shows no seam; it sits in its cut without a tangent and stands out from what is behind it.
- A defect goes back to the drawer with the asset's name, the picture's number and what is wrong; the fixed asset is verified again.
- A preview's lines of text are stand-ins made from `blender/captions.json` and `blender/lines/ko.json`; the last line is wiped in from x 520 to 1080 over film frames 2450 to 2580, so that it follows the quill's nib (`camera.LINE`, `camera.wiped`).
- Motion is verified from frames, because nobody in this pipeline can watch a clip at speed (user, 2026-12-24). `blender/verify_motion.py --cut N` (1 to 8) writes into `out/motion/cN/`: strips of consecutive frames (`--from`, `--to`, `--step`, `--crop`, `--zoom` follow one hand, foot or chimney frame by frame), `frames.csv` with the pixels that change in each frame and the pixels that blink for one frame, `flicker.png` showing where the blinking is, `curves.png` with each moving layer's speed. After a cut is rendered, and again after any change to its motion, the lead looks at every action frame by frame (entry, gathering, main move, overshoot, settling, and the cut's first and last 12 frames) and checks: the steps between frames grow and shrink smoothly, with no jump and no dead stop; nothing blinks for one frame; contacts hold (a foot on its ground, a hand on what it moves); what the shot is about is not hidden by what moves it; every pop and hold the report lists is either meant or a defect.

## What each cut needs

Paths of existing art are under `Tools/v44/`, on the same branch.

| Cut | Art | Existing art to match |
|---|---|---|
| 1 | in 4 steps of light: `c1/hills`, `c1/houses`, `c1/ground`, `c1/handcart_empty`; `c1/sky` (10 pictures); clouds `c1/clouds_far`, `c1/clouds_near`; `c1/sun`, `c1/sun_glow`; chimney smoke `c1/smoke_0`, `c1/smoke_1`, `c1/smoke_2`, `c1/smoke_3`; the window's `c1/window_glow`, `c1/window_pane`, `c1/window_halo`; mist `c1/fog_a`, `c1/fog_b` | none |
| 2 | the desk with the contract `c2/desk`; candle light `c2/glow`, `c2/candle`; black with a round opening `c2/dark`, `c2/dark_1`, `c2/dark_2`; the hand in a hemp sleeve with a quill `c2/hand_quill_0`, `c2/hand_quill_1`, `c2/hand_quill_2`, `c2/hand_quill_3`; the hand pushing coins `c2/hand_push_0`, `c2/hand_push_1`, `c2/hand_push_2`; the signature, one picture for each of the hand's, `c2/signature_0`, `c2/signature_1`; `c2/coin`, `c2/coin_shadows`, `c2/sparkle` | `assets/ui/icons/coin.png`, `assets/ui/icons/quill.png`, `assets/scenes/ledger-pixel.png` |
| 3 | from above: `c3/counter_top`, `c3/crate_top`, `c3/hand_trade` (with cut 2's coins and pushing hand); the market `c3/sky`, `c3/buildings`, `c3/stalls`, `c3/ground`; cloth `c3/valance_red`, `c3/valance_teal`, `c3/pennant`; `c3/cart`, `c3/cart_wobble` (the handcart, which cut 1 shows too); `c3/crate`; the protagonist in hemp `c3/hero_load_0`, `c3/hero_load_1`, `c3/hero_load_2`, `c3/hero_load_3`, `c3/hero_load_4`, `c3/hero_load_5`; `c3/merchant` | `assets/scenes/market-scene-pixel.png`, `assets/scenes/stall-pixel.png` |
| 4 | `c4/sky` (cut 3's drawing), `c4/wall`, `c4/portcullis`, `c4/ground`, `c4/field`; the cart from behind `c4/cart_back`, `c4/wheel_back`; the protagonist pulling it in cut 3's hemp clothes `c4/hero_pull_0`, `c4/hero_pull_1`, `c4/hero_pull_2`, `c4/hero_pull_3`, `c4/hero_pull_4`; Luna `c4/luna_0`, `c4/luna_1`, `c4/luna_2`, `c4/luna_3`, `c4/luna_4`, `c4/sparkle` (the tower flags are cut 3's pennant) | `assets/scenes/gate-pixel.png`, `native/locals/furry/popup/074.png` |
| 5 | for each season `<s>` (spring, summer, autumn, winter), painted backgrounds that tile sideways `c5/sky_<s>`, `c5/far_<s>`, `c5/trees_<s>`, `c5/ground_<s>`, `c5/near_<s>`, and cels `c5/handcart_<s>`, `c5/wheel_<s>`, `c5/hero_walk_<s>_0`, `c5/hero_walk_<s>_1` in one colour model (`MODEL` in `c5.py`) recoloured per season; `c5/shade`, `c5/eyes`; in the air `c5/petals_spring`, `c5/leaves_summer`, `c5/leaves_autumn`, `c5/snow`, `c5/snow_near`, `c5/snow_close`; the passing tree `c5/wipe_trunk` | none |
| 6 | painted backgrounds: the city `c6/sky`, `c6/far`, `c6/mid`, `c6/near`, `c6/quay`, behind the balance `c6/wall`, `c6/counter`; cels: `c6/pennant_far`, `c6/banner_red`, `c6/banner_teal`, `c6/folk_0`, `c6/folk_1`, `c6/flakes`; the balance `c6/pillar`, `c6/beam_0`, `c6/beam_1`, `c6/beam_2`, `c6/beam_3`, `c6/pan_back`, `c6/pan_front`, `c6/weight`; `c6/bag_0`, `c6/bag_1`, `c6/coin`, `c6/coin_shade`, `c6/coin_roll`, `c6/heap` (cut 5's spring walker, cart, wheel and shade and `c4/sparkle` are used again) | `art/shop.png`, `assets/scenes/finance-pixel.png` |
| 7 | painted backgrounds `c7/sky`, `c7/clouds`, `c7/far`, `c7/land`, `c7/front`, `c7/rise`; cels: the protagonist's back in 4 outfits `c7/hero_0`, `c7/hero_1`, `c7/hero_2`, `c7/hero_3`, `c7/hero_4`, `c7/hero_5`, `c7/hero_6`, `c7/hero_7`, `c7/hero_8`, `c7/hero_9`; `c7/handcart`; the wagons `c7/wagon_0`, `c7/wagon_0_stop`, `c7/wagon_0_rest`, `c7/wagon_1`, `c7/wagon_1_stop`, `c7/wagon_1_rest`, `c7/wagon_2`, `c7/wagon_2_stop`, `c7/wagon_2_rest`; `c7/workshop`, `c7/sign`, `c7/smoke`, `c7/dust`, `c7/mill`, `c7/ship`, `c7/flag`, `c7/foam_0`, `c7/foam_1`, `c7/waves`; the sail that covers the screen `c7/sail_0`, `c7/sail_1`, `c7/sail_2`, `c7/sail_3`, `c7/sail_4` (`c4/sparkle` is used again) | `assets/scenes/cart-pixel.png`, `assets/scenes/workshops.png`, `assets/map/caravans/boat.png` |
| 8 | the parchment map with 5 continents, a painted background, `c8/map`; cels: dotted routes `c8/route_red`, `c8/route_teal`, `c8/route_amber`; model ships `c8/ship_red`, `c8/ship_teal`, `c8/ship_amber`; the hand in a silk sleeve with a quill `c8/hand_quill_0`, `c8/hand_quill_1`, `c8/hand_quill_2`, `c8/hand_quill_3`, `c8/hand_quill_4`, `c8/hand_quill_5` (modelled on cut 2's quill hand; `c4/sparkle` is used again) | `assets/map/towns/*.png`, `assets/ui/icons/quill.png` |
