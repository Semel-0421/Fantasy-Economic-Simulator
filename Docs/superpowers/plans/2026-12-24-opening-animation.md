# Opening Animation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Produce the approved 45-second, 8-cut opening as a WebM the game plays at first launch, plus a 2× master for YouTube and the Steam page.

**Architecture:** Blender, driven headless by Python, builds one 2D scene of 2700 frames at 1600×900 and 60 fps: an orthographic camera in which one scene unit is one pixel, and every picture a flat, unlit plane the size of its image. Pure-Python modules hold the timeline and one camera function per cut; a builder script bakes what they return into the scene, one constant keyframe per frame, and renders a lossless file; FFmpeg turns that into the game's WebM and the 2× masters. One JSON manifest lists every art file with its size and frame count; a check script and the builder both read it. The client only plays the finished file, in a separate task after its M3 fit.

**Tech Stack:** Blender 5.2.1 LTS (`blender` on PATH, bundled Python 3.13 and numpy), system Python 3 with Pillow and numpy for checks, stdlib `unittest`, FFmpeg/ffprobe, Node 24 with `playwright-core` only for the playback check, Git LFS. Art is PNG; the game video is VP9 + Opus in WebM.

**Spec:** `Docs/superpowers/specs/2026-12-24-opening-storyboard.md` (Korean copy and the sketch sheet `.svg` beside it). Read it first; "cut N" below is its section 4.

**State (2026-12-27):** Tasks 1, 2 and 2B are done, and the user approved the animatic's rhythm (the cut lengths are final), chose Blender, confirmed the hand-over (Blender renders the film; the game's file and the promo video are each converted from it) and raised the film to 60 frames a second with smoother motion (D6); every frame number below is a 60 fps one. **Cuts 1 to 8 are built and joined as one 45 s film of 2700 frames** at 60 fps, and all art is verified (`check_art.py --verified --cut N` passes for all eight). Verification of cuts 6 to 8: cut 6 had two verifier rounds and a last small round passed on the lead's look; cut 7 two rounds each by two verifiers (the protagonist, sails, mill and land by one, the other layers by the other), with the hands redrawn in between (the hand at the brow, the hands behind the back, the rise of the arm led by the elbow); cut 8 two rounds. A preview with the Korean lines laid over it as stand-ins is `Tools/opening/out/opening-preview.mp4` (not in git). **Sound is built** (Task 6): the music and the effects are mixed onto the film's frames, and the levels pass on the mix and on a preview, `Tools/opening/out/opening-preview-sound.mp4` (not in git). **The user called the film final on 2026-12-25**, after cut 1 and the handcart were redrawn flat like the other cuts and a preview with sound was sent; they said nothing about the sound itself. The art and the audio files then went into git through LFS, and **the final files are made** (Task 7): the game's `out/opening.webm`, the English master `out/opening-master-en.mp4` and the lossless original `out/opening-original.mkv` (none of them in git). **On 2026-12-26 the user decided that promotion is in English only and that the promo video ends with the game's name.** The master now has the title logo (a balance that tips to the gold side), its last picture held 3 s longer (48 s in all), and the last line drawn as pixel handwriting (Task 7, "The title and the handwriting"); the film and the game's `opening.webm` were unchanged by that. **Later that day the user dropped the walker's teal cloak** (cuts 5 and 6): they now wear the hemp clothes of the cuts around them with the hood up, and all files were made again (Task 7, "The walker's clothes"). **Then the user corrected the hands and the ear in cut 7's back view**; both are redrawn and all files were made again (Task 7, "Hands and ear from behind"). **Then the user asked for Luna alone to be refined, at the lead's judgement**; she is redrawn and all files were made again (Task 7, "Luna refined"). **The user confirmed the opening on 2026-12-26. Asked on 2026-12-27 which 48 s promo is the official one, they answered that the latest version on GitHub is the final decision:** the promo is R5 (`Tools/opening/promo/`, made by Codex, commit `3bb5c69b`), and the game keeps the 45 s film (Task 7, "Final version"). **Next:** playing the opening in the client (Task 8). The user ruled out stepping on twos and asked for smooth motion: the figures of cuts 3, 4 and 5 who carry, pull and walk have one picture for every frame, and some loops and hands change every 2 frames. The user also asked that the opening watch like one film, like a fun Japanese anime opening, and allowed the lead to split cuts into shots. Sound came after the video (the user's order). Claude makes the art in Blender; each cut's look still needs the user's approval.

## Who does what

| Work | Builder | Reviewer |
|---|---|---|
| Blender pipeline, compositing, renders (Tasks 2B, 3, 5, 6, 7) | Claude, on Opus or cheaper (not Fable) | Codex |
| Art layers (Task 4) | Claude, in Blender (user, 2026-12-24: "make all of it yourself for now; model it and make the assets in Blender too"). This replaces Codex for the opening's art; the rule of 2026-12-22 still holds for the game's own assets | the user approves the look |
| Playing it in the client (Task 8) | Codex (the client is Codex's) | Claude |

## Decisions the user still owes

| # | Decision | Blocks |
|---|---|---|
| D1 | **Music decided (user, 2026-12-24): Google Flow Music** on the user's paid Google AI plan. Google's help pages list commercial use for Flow Music on AI Plus, Pro and Ultra; the full terms were not read. The user generated it from the brief in Task 6 and chose cut A of the take "Merchant Adventure (1)" (2026-12-24); the files and the recipe are in Task 6. Steam's content survey must name it as AI-made. **Effects decided (user, 2026-12-24): free assets.** CC0 files first; a file that needs a credit line is allowed with it. Each file's source address and licence go into `Tools/opening/public/audio/sfx/CREDITS.md`; the user approves each download | decided |
| D2 | **Decided (user, 2026-12-27): the opening plays at its own level.** It does not follow the game's music level, which defaults to 0 | decided |
| D3 | **Decided (user, 2026-12-24): Luna appears in her furry look**, a white rabbit in a purple hood with a crescent moon (reference `Tools/v44/native/locals/furry/popup/074.png` on `claude/v44-m2-verify`). The game's own looks may differ from the video; the user said this does not matter: scenarios will use a fixed mix of looks and the random-seed free mode will offer random looks or one fixed species (a client design the user stated on 2026-12-24) | decided |
| D4 | **Decided (user, 2026-12-27): yes.** The last frame becomes the start menu's background (spec section 7) | decided |
| D5 | The two lines in each release language, the English wording first, and the font they are set in (the client and the masters use the same one) (spec section 7). English, decided by the user on 2026-12-25 (`blender/lines/en.json`): "The beginning is as a grain of mustard seed." and "The end shall be great.", both in the written register of the King James Bible, so that the two lines answer each other as the Korean ones do. The lead's first draft of the first line ("It begins as a grain of mustard seed.") read as everyday speech beside the last line and was dropped. English fonts, chosen by the user on 2026-12-25 from a sheet of twelve OFL fonts: the first line in a Gothic with the feel of a Bible, Grenze Gotisch at weight 500; the last line in a hand that looks written by the protagonist, who has written the legend of their own success, La Belle Aurore. The font file and its OFL.txt are in `Tools/opening/public/fonts/` (from github.com/google/fonts, `ofl/`). **Changed by the user on 2026-12-26:** the last line is drawn as pixel art that looks written by hand (`blender/handwriting.py`), so La Belle Aurore is no longer used and its files are removed. **Promotion is in English only** (user, 2026-12-26): there is no Korean master and no Korean font to choose. Open: the lines and the title in the client's other languages | Task 8 |
| D6 | **Decided (user, 2026-12-24): 60 frames a second, and smoother animation** ("60 frames, only make the animation smoother still"). The film keeps its 45 seconds and cut times, so every frame number doubles; light crossfades, positions glide, sprites run at 30 pictures a second or more, and starts and stops are eased (Staging rules 2, 4, 7 and 9 to 11) | decided |

## Global Constraints

- Frame 1600×900, 60 fps, 2700 frames. Cut start frames: 0, 240, 540, 840, 1200, 1620, 1860, 2280. Cut 8: model ships and pull-back 2280–2429, the hand and its writing 2430–2628 (the line itself 2450–2580), hold to 2699; the title is the game's overlay from frame 2610. The master alone holds the last picture 180 frames longer (2880 in all) with the title over it from frame 2588.
- No text is baked into the game's video file. The two lines (cut 1 and cut 8) and the title are drawn by the client in the player's language; the lines and the title are put into the picture only for the YouTube master. No face of the protagonist.
- At most 32 opaque colours, with outlines: per cut, per time key in cut 1, per season in cut 5, per shot in cuts 3 and 6. One art pixel is 2×2 screen pixels. Match the palette of `Tools/v44/assets/scenes/*.png` (branch `claude/v44-m2-verify`, Git LFS).
- A layer that neither moves nor changes size in a cut sits on whole pixels at its own size and is sampled with `Closest`. A layer that moves or is scaled in a cut (drifts, pans, rises, scrolls, and the push-ins and pull-backs of cuts 1, 4, 7 and 8) is sampled with `Linear` for that cut; it sits on fractional pixels while it moves or its scale is not 1, and on whole pixels when it is held at scale 1. Pixelated scaling shimmered in the test clip (it changed 66% more of the picture per frame for the same move, 3.6 times as unevenly; lead's call, 2026-12-24, the user can overrule it from the clip). At scale 1 on whole pixels both samplings give the source's exact colours. Two exceptions keep `Closest` while scaled: cut 2's black pictures with a round opening (the edge stays hard) and cut 3's 2× shot (a whole-number enlargement on whole pixels).
- Render settings proven by the spike; none may change without re-running Task 2B's exactness check: view transform `Raw` with images loaded as `Non-Color`, `render.filter_size = 0`, one render sample, `render.dither_intensity = 0`, material `surface_render_method = 'BLENDED'` with transparent and emission shaders mixed by the image's alpha, texture extension `EXTEND`, orthographic camera with `ortho_scale = 1600` and horizontal sensor fit, no world (black behind everything).
- Blender is always run as `blender -b --factory-startup --python-exit-code 1 -P <script> -- <args>`, so the user's add-ons and settings cannot change a render and a script error fails the command.
- Blender 5.x API names differ from older ones (for example an `Action` has no `fcurves`; the sequencer uses `strips`). Check a name in this Blender before using it; `Tools/opening/blender/testclip.py` shows the calls that work.
- Sprite loops show 30 pictures a second or more (each picture for at most 2 video frames) and last at least 2 seconds where they repeat in view. No sheet is wider than 16,384 px.
- Art, audio and video files go through Git LFS. `*.png`, `*.ogg`, `*.wav`, `*.mp4` are already LFS in `.gitattributes`; Task 7 adds `*.webm`.
- Never stage `node_modules`, `Tools/opening/out` or a `.blend`. Commit by path (`git commit -- <paths>`).
- Drive C: is nearly full: run Blender, FFmpeg, Python and Node with `TEMP=D:/cache/temp TMP=D:/cache/temp`.
- Tests and single-cut renders take under 10 minutes and need no approval. The spike rendered 0.38 s a frame, so the whole film of 2700 frames is about 17 minutes or more, and its lossless file about twice what 1350 frames would take: run it in the background.
- The game makes no network calls at runtime: the video is a local file.

## Staging rules

From the research of 2026-12-24 (`Docs/superpowers/research/2026-12-24-opening-staging-basics.ko.md`, Korean). "Sourced" has a cited source there; "estimate" is the researcher's proposal and is settled by a test render, not by argument. The report's own cut lengths and its "the sun rises in cut 7" do not apply: the storyboard is fixed.

1. **Things change in order, never all on one frame** (estimate): from the horizon to the ground, and inside the sky from the horizon up. Each layer starts 10 frames (1/6 s) after the one before. Entrances of separate things are 6 to 10 frames apart, and nothing new enters in a cut's last 60 frames.
2. **Light changes are crossfades** (user, D6): a layer whose light changes is a set of pictures rendered under a different sun, and it crosses from one hour's picture to the next over 20 frames (1/3 s) with a smoothstep ease. No hard picture cut for light anywhere in the film. The next picture fades in over the current one; where a layer is see-through (a glow, a shadow), the current picture fades out as well, by 1 − share², so that the two do not add up and jump back (`SEE_THROUGH` in `camera.py`). The light's in-between colours outside the 32-colour palette appear only during a crossfade; held pictures stay on the palette. No full-frame tint: it colours the shadows too and flattens the picture.
3. **A lamp does not dim; its surroundings brighten** (sourced: ambient light rises about a hundredfold from civil twilight to sunrise). A lit window or a candle keeps its own colour, while its glow and the light it throws fade (estimate: glow 100% in the dark, 75%, 40%, 10%, 0% in full daylight).
4. **A visible sunrise is time compression** (sourced: the real sun moves a quarter of a degree a minute, under a pixel in 4 s). The disc glides up half to one of its diameters in a short shot, slightly sideways; its glow is rings of palette colours, and each wider picture crosses in over the one before; once it is out, nothing in the frame is brighter (estimate).
5. **Light colour follows the sun's height** (from a third-party Blender reference, not re-measured here): sunrise at 1 degree RGB 1.00 0.22 0.00 with sky light 17 times the direct light; golden hour at 6 degrees 1.00 0.55 0.16; morning at 20 degrees 1.00 0.78 0.49. Candle and fire 1800 to 1900 K; a lamp bulb 2700 K.
6. **Far is slow** (sourced: the multiplane principle; Godot's example factors sky 0.1, high clouds 0.2, low clouds 0.3, hills 0.5, trees 0.7, stage 1.0). Anything that touches the ground uses the ground's factor, or it slides.
7. **Positions glide on every frame** (user, D6): drifts, pans, rises and scrolls are computed as fractions of a pixel on every frame, and a moving layer is sampled smoothly while it moves. A layer that is not moving and not scaled sits on whole pixels at its own size, pixel-exact. Speeds (estimate): clouds 3.75 to 15 px/s, far mist 5 to 7.5 px/s at 20 to 35% opacity, near mist 10 to 15 px/s the other way at 10 to 20%.
8. **Smoke swells, thins and breaks up; it does not fade through transparency** (sourced). 60 drawings at 30 a second, a 2-second loop, is the starting loop.
9. **Sprite loops run at 30 pictures a second or more** (user, D6): each picture stays for at most 2 frames, and a loop lasts at least 2 seconds where it repeats in view. A step on each beat is a walk of 30 drawings a pair of steps, at 2 frames each. The camera, parallax and falling things move every frame.
10. **A push-in differs per layer** (estimate): far layers barely grow, near ones most; about 1% a second on the main layer reads as slow, over 3% as a deliberate zoom. Every start and stop is eased, sine or smoothstep in and out, for this and every other motion (user, D6); no motion starts or ends at full speed, except a continuous drift that runs through the whole cut. Flicker is a smooth curve, not steps. A cut that ends on a held picture ends it with every scaled layer at scale 1 on whole pixels, so that it is sharp; cuts 1, 4 and 7 end on a camera move under black, white or cream and need not.
11. **Text stays long enough to read twice** (sourced: Netflix's Korean limit is 12 characters a second): a line holds at least 120 frames after it is fully shown.

## Review Focus

1. **An art file is missing or has the wrong size**: the build stops with the file's name, never a blank layer. Test: Task 3, `check_art` cases.
2. **The render no longer matches the art's pixels** after a settings or Blender change, or a held layer lands on half pixels. Test: Task 2B, `check_exact.py`; Task 5, the per-cut whole-pixel test.
3. **Cut times drift from the storyboard** while cuts are tuned. Test: Task 2B, `test_cuts.py` pins the eight start frames and 2700.
4. **The final file has no sound or is nearly silent** (four promo recordings were silent on 2026-12-22). Test: Task 7, audio stream and level check.
5. **The file does not play in the game window** (codec, autoplay, content security policy). Test: Task 7 plays the file in Edge; Task 8 plays it in the real client.

---

### Task 1 (done): Timeline, pixel helpers and a test clip in Remotion

Built in commit 9d9621ce. It gave the cut timeline and its tests, the playback check `Tools/opening/scripts/play-check.mjs` (plays a file in installed Edge with the client's autoplay flag and asserts the width, the `ended` event and decoded audio), and the test clip that settled smooth scaling for zooms. Its Remotion code is replaced in Task 2B.

### Task 2 (done): Animatic

Built in commit eab42d1d: the sketch panels held for each cut's frames with the chosen music. **Gate passed 2026-12-24: the user approved the rhythm.** The file is `Tools/opening/out/animatic.mp4` (not in git).

### Spike (done): Blender 2D test clip

Commit c4bef541, `Tools/opening/blender/testclip.py`, `pixel.py`, `test_pixel.py`. Results: a still at scale 1 equals the source picture (maximum difference 0, 0 pixels differ; the lead re-rendered and re-compared it); a whole-pixel move is exact; `Closest` keeps the source's 32 colours and `Linear` blends; a 4-frame sheet steps exactly every 3 frames; the WebM has VP9 and Opus and plays in Edge; 200 frames rendered in 76 s. Blender's own WebM was 20.7 MB for 6.7 s, which is why Task 7 encodes with FFmpeg.

### Task 2B (done): Move the project to Blender

Built in commit 1fe60495. As built, where it differs from the text below: `Placement` lives in `pixel.py`, so that `camera.py` can import it without Blender, and its `x` and `y` are numbers; `render_video` picks the codec from the suffix (`.webm`: VP9 and Opus; `.mkv`: FFV1 and FLAC) and includes both `start` and `end`; **`bake` holds its last value**, so a frame that is not baked repeats the one before it; `scene.py` stops on an image whose size differs from what it was told, a sheet frame out of range, a depth outside 0..49 and a missing sound file; `cut_at` raises `ValueError` outside 0..2699. `check_exact.py` fails as it should: with the 1.5 px filter it reports a difference of 78, with the AgX view 101. A 3-frame `.mkv` decoded equal to its stills. The task was built at 30 fps; the constants and the test below carry D6's numbers, and the 6.7 s of Step 7 is the 200-frame clip at the old rate.

**Files:**
- Create: `Tools/opening/blender/cuts.py`, `blender/scene.py`, `blender/check_exact.py`
- Test: `Tools/opening/blender/test_cuts.py`
- Modify: `Tools/opening/blender/testclip.py` (use `scene.py`), `Tools/opening/package.json` (keep only `playwright-core` and a `play-check` script), `Tools/opening/.gitignore` (add `*.blend`)
- Delete: `Tools/opening/src/`, `remotion.config.ts`, `tsconfig.json`, `public/board.svg`; regenerate `package-lock.json`

**Interfaces:**
- Produces, in `blender/cuts.py` (no Blender import): `FPS = 60`, `WIDTH = 1600`, `HEIGHT = 900`, `TOTAL = 2700`, `CUTS: tuple[Cut, ...]` with `Cut(id: int, start: int, frames: int)`, and `cut_at(frame: int) -> Cut`.
- Already there, in `blender/pixel.py`: `snap(v: float) -> int`, `sprite_frame(frame: int, frames: int, every: int, loop: bool) -> int`.
- Produces, in `blender/scene.py` (imports `bpy`): `new_scene(frames: int) -> bpy.types.Scene` (applies every render setting of Global Constraints); `add_layer(scene, name: str, image_path: Path, depth: int, frame_w: int, frame_h: int, frames: int = 1, smooth: bool = False) -> Layer`; `add_fill(scene, name: str, rgba: tuple[float, float, float, float], depth: int) -> Layer` (a frame-sized colour plane for overlays); `bake(layer: Layer, frame: int, p: Placement | None)` (`None` hides the layer on that frame); `add_sound(scene, path: Path, frame: int, volume: float = 1.0)`; `render_stills(scene, frames: list[int], folder: Path)`; `render_video(scene, path: Path, start: int, end: int)`.
- Produces: `Placement(x: int, y: int, scale: float = 1.0, frame: int = 0, alpha: float = 1.0, reveal: float = 1.0)`: top-left corner in pixels with y down, the sheet frame shown, opacity, and the share of the width shown from the left (for signatures, routes and wiped-in lines).

- [ ] **Step 1: Write the failing test** `test_cuts.py`:

```python
self.assertEqual([c.start for c in CUTS], [0, 240, 540, 840, 1200, 1620, 1860, 2280])
self.assertEqual(sum(c.frames for c in CUTS), 2700)
self.assertEqual([cut_at(f).id for f in (0, 239, 240, 2279, 2280, 2699)], [1, 1, 2, 7, 8, 8])
```

- [ ] **Step 2: Run** `python -m unittest discover -s blender -p "test_*.py"` in `Tools/opening`. Expected: FAIL, no module `cuts`.
- [ ] **Step 3: Implement `cuts.py`; run again.** Expected: PASS (cuts and pixel tests).
- [ ] **Step 4: Move the proven Blender calls from `testclip.py` into `scene.py`** behind the interfaces above, and make `testclip.py` use them. `alpha` and `reveal` are new: `alpha` multiplies the image's alpha; `reveal` hides everything right of that share of the layer's width.
- [ ] **Step 5: Write `check_exact.py`**, run under Blender. It makes a 1600×900 picture of random blocks in 32 colours with numpy, adds it as a layer, and renders three stills: at (0, 0), at (−100, 40), and at (0, 0) with `smooth=True`. It exits 1 unless each equals what the picture should give with a maximum difference of 0, and prints `exact: 3 stills, max difference 0`. It also renders one still at `alpha=0.5` over a second picture and one at `reveal=0.5`, and checks the first within 1 level of the sRGB mix and the second exactly.
- [ ] **Step 6: Run** `blender -b --factory-startup --python-exit-code 1 -P blender/check_exact.py`. Expected: `exact: 3 stills, max difference 0`, then `alpha ok`, `reveal ok`.
- [ ] **Step 7: Re-render the test clip through `scene.py`** and run `node scripts/play-check.mjs out/test-blender.webm`. Expected: `played 6.7 s, audio decoded`, `videoWidth 1600`.
- [ ] **Step 8: Delete the Remotion files** listed above, cut `package.json` down, run `npm install --cache D:/cache/npm`, and run Step 7's play check once more.
- [ ] **Step 9: Commit** by path, one commit.

### Task 3: Art manifest, check and the art rules

**Files:**
- Create: `Tools/opening/blender/art_manifest.json`, `Tools/opening/blender/check_art.py`, `Tools/opening/ART.md`
- Test: `Tools/opening/blender/test_check_art.py`

**Interfaces:**
- Produces: `art_manifest.json` = `{"<key>": {"file": str, "w": int, "h": int, "frames": int}}`; `key` is `c<cut>/<name>`, `file` is under `Tools/opening/public/art/`, `w`×`h` is one frame, a sheet is `w × frames` wide.
- Produces: `python blender/check_art.py [--verified] [--cut N]` exits 0 and prints `art ok: <n> files`, or exits 1 and prints one line per fault: `missing <file>`, `size <file>: want WxH, got WxH`, `no alpha <file>`, `not a PNG <file>`, `not in manifest <file>`, and with `--verified` also `unverified <file>` and `changed <file>`. `--cut N` checks that cut's files and the other cuts' layers it shows. `check(manifest: dict, art_dir: Path, cut: int | None, verified: dict | None) -> list[str]` returns those lines.
- Built: **every PNG is verified once before it counts as done.** `python blender/verify_art.py --cut N` makes contact sheets in `out/verify/cN/`; a reviewer looks and records the passes with `python blender/verify_art.py --pass cN/name …` (or `--pass-cut N`) into `blender/art_verified.json`, keyed by the file's hash, so a changed PNG is unverified again. `check_art.py --verified [--cut N]` fails on any unverified or changed file. `--cut` and `--pass` cannot be combined.
- Built: **body proportions.** Figures are 6 to 7 heads tall (the protagonist 6.5); every figure script calls `flat.check_figure`, which stops the build otherwise (`ART.md`, "Body proportions"). The protagonist's face is never shown.

The manifest (frame size; `×n` = frames; all PNG with alpha except full-frame skies). Cuts 1 to 5 are as built; for cuts 6 to 8 see the table "What each cut needs" in `ART.md`:

| Cut | Keys |
|---|---|
| c1 (push-in, 1760×990) | `sky` 1632×990 ×10; `hills`, `houses`, `ground`, `handcart_empty` ×4; `clouds_far`, `clouds_near` 2400×990 ×4; `sun` 200×200; `sun_glow` 600×600 ×4; `smoke_0` to `smoke_3` 240×400 ×60; `window_glow` 320×320 ×3; `window_halo` 320×320; `window_pane` 52×60; `fog_a`, `fog_b` 2400×990 |
| c2 (1600×900) | `desk`, `glow`; `dark` 900×900, `dark_1`, `dark_2` 2800×2800; `candle` 160×320 ×60; `hand_quill_0` to `hand_quill_3` 900×700 ×16; `hand_push_0` to `hand_push_2` 700×900 ×12; `signature_0` 400×120 ×25, `signature_1` ×24; `coin` 96×96; `coin_shadows` 320×192; `sparkle` 64×64 ×12 |
| c3 (three shots) | `counter_top` 1616×916; `crate_top` 616×660; `hand_trade` 700×900 ×21; `sky` 1680×900, `buildings` 1840×900, `stalls`, `ground` 2080×900; `cart` 520×400 ×5, `cart_wobble` ×9; `hero_load_0`, `hero_load_1` 300×360 ×30, `hero_load_2` to `hero_load_4` ×45, `hero_load_5` 360×360 ×45; `merchant` 320×340 ×47; `crate` 84×96; `valance_red`, `valance_teal` 208×64 ×60; `pennant` 160×100 ×60 |
| c4 | `sky`, `portcullis` 1600×900; `wall`, `ground` 1616×920; `field` 1760×990; `cart_back` 360×320; `wheel_back` 48×184 ×60; `hero_pull_0` to `hero_pull_4` 200×420 ×72; `luna_0` to `luna_4` 760×600 ×21; `sparkle` 136×136 ×20 |
| c5 (scroll; tiles sideways) | for each of `spring`, `summer`, `autumn`, `winter`: `sky_<s>` 1600×900, `far_<s>` 1820×900, `trees_<s>` 2440×900, `ground_<s>` 3280×900, `near_<s>` 4120×220, `handcart_<s>` 520×400 ×30, `wheel_<s>` 200×200 ×60, `hero_walk_<s>_0`, `hero_walk_<s>_1` 268×360 ×60; `shade` 640×40; `eyes` 96×48 ×3; `petals_spring`, `leaves_summer`, `leaves_autumn` 2000×1400; `snow` 2000×1800, `snow_near` 2400×2360, `snow_close` 2440×2420; `wipe_trunk` 520×900 |
| c6, c7, c8 | as built; the layers are listed in `ART.md`, "What each cut needs", and their sizes in the manifest |

That is 200 files: 18, 18, 20, 18, 45, 27, 41 and 13 for cuts 1 to 8. Sheets that end in `_0`, `_1` and so on are one sheet split up, because it would be wider than 16,384 px: cut 1's smoke by hour, the others into consecutive parts played in number order. A repeating action (a wave, a walk, a flicker) is drawn several times over in its sheet, so that the loop lasts at least 2 seconds while one action keeps its length. Every picture's width and height are even, and a sheet is at most 16,384 px wide; a unit test checks both.

Cut 6 reuses cut 5's spring walker, cart, wheel and shade and `c4/sparkle`; cuts 7 and 8 reuse `c4/sparkle`. The sail that covers the frame at the end of cut 7 is its own pictures (`c7/sail_0` to `_4`).

- [ ] **Step 1: Write the failing tests** for `check()` on temporary folders: a complete set returns no lines; a deleted file gives `missing`; a 1600×900 file where 1760×990 is wanted gives `size`; an opaque sprite gives `no alpha`; an extra PNG gives `not in manifest`. Read width, height and colour type from the PNG header (bytes 16 to 25); no image library.
- [ ] **Step 2: Run the unit tests.** Expected: FAIL.
- [ ] **Step 3: Write `art_manifest.json` from the table and implement `check_art.py`.**
- [ ] **Step 4: Run the unit tests.** Expected: PASS.
- [ ] **Step 5: Write `ART.md`**, the rules the art follows: the spec's "Art needed" and "Existing art" rows per cut, the manifest rules above, the protagonist's rules (no face; hemp, hood and cloak, then the four outfits of cut 7; the silk sleeve of cut 8 matches outfit 4), Luna's furry look (D3), the palette rule, the sheet rule (every frame of a sheet keeps 2 transparent pixels at its left and right edges, so that smooth scaling cannot pull in the neighbouring frame), and the hand-over check `python blender/check_art.py --cut <n>`.
- [ ] **Step 6: Commit.**

### Task 4: Art, drawn by script in Blender (Claude)

The user's instruction of 2026-12-24: Claude makes all of it for now, models included, in Blender. The art is drawn by script into the manifest's 2D layers; the manifest, the checks and the compositing stay as they are. Cut 1 began as 3D models rendered flat, the first look trial. On 2026-12-25 the user saw two styles in the film, cut 1 against cuts 2 to 8, and asked to simplify cut 1 and the handcart and to unify the whole: cut 1 and the cart are since drawn flat like the rest (`c1.py` uses cut 3's houses, cobbles, clouds and handcart, cut 4's hills and trees, cut 5's grass and fence, and shows that one drawing in the colours of four hours), and the 3D renderer is removed. Look (user, 2026-12-24, after rejecting cut 2's lit 3D hands): anime-style 2D pixel art that matches the game's own art (Luna's portrait, the ledger scene, the coin and quill icons) and cut 1; `Tools/opening/ART.md`, section Style, holds the rules. Hands, sleeves and props close to the viewer are therefore drawn as flat 2D shapes on a 2D skeleton (`blender/art/flat.py`), with chosen tones and outlines and no computed lighting; cut 2 is built this way.

**Files:**
- Create: `Tools/opening/blender/art/pixelart.py`, `blender/art/flat.py`, `blender/art/c1.py` … `c8.py`
- Create: `Tools/opening/public/art/c1/` … `c8/` as the manifest lists them

**Interfaces:**
- Produces, in `art/flat.py`: `Flat(width, height)`, on which a cut draws its parts in art pixels, and `Flat.paint(palette, bold=False, swap=None)`, which gives the picture in palette colours (`swap`: the same drawing in another hour's colours). In `art/pixelart.py`: `save_sheet(path, pictures)` doubles the pictures with nearest-neighbour sampling and saves them side by side as one PNG. One art pixel is 2×2 screen pixels. (Until 2026-12-25 `pixelart.py` also held `render_layer`, the 3D renderer of cut 1.)
- Produces: `blender -b --factory-startup --python-exit-code 1 -P blender/art/cN.py` draws cut N and writes all of its layers. Each `cN.py` holds its cut's palette of at most 32 colours.

- [ ] **Step 1: Look trial, cut 1.** Build `pixelart.py` and `c1.py`, render cut 1's layers, and stack them into two stills, the cut's first and last frame. (Done as nine single-picture layers in commit bc7dda2a; the user then asked for moving clouds, smoke and sun and for light that changes with the sunrise, which gives the cut the layers of the manifest above.) **Gate:** the user approves the look, or changes its direction (pixel size, palette, shading, amount of detail), before any other cut is made.
- [ ] **Step 2:** The other cuts, one commit per cut (scripts, and the PNGs through LFS). All eight cuts are drawn by their scripts into PNG sheets:
  - Cut 1 (18 files): the dawn layers in steps of light, clouds, sun, smoke, mist, the window's glow, and the pane and halo that stay over the dark.
  - Cut 2 (18 files): the desk and candle light, three black pictures with a round opening, the candle, the quill hand, the pushing hand, the signature, the coin, its shadows and the glint. The sleeve is flat tones with a few sparse weave threads that ride on the arm (dense weave is banned on cels). The teal patch on the outer side of the right forearm's sleeve, a third of the way from cuff to elbow, identifies the protagonist in every cut.
  - Cut 3 (20 files): the counter seen from above, the crate and the merchant's hand (tanned, broader, gold ring, cream cuff); the market's sky, buildings, stalls, ground, awning cloth and pennants; the cart and its wobbling load; the crate, the protagonist in six sheets and the merchant. The handcart is the same flat drawing as in cut 1.
  - Cut 4 (18 files): sky (cut 3's drawing), wall, portcullis, ground, field; the cart from behind, its wheel, the protagonist pulling (360 pictures in five sheets); Luna, the furry-mode rabbit guide, as a rig of 105 pictures in five sheets of 21, and her sparkle.
  - Cut 5 (45 files): four seasons of sky, far mountains, trees, ground, near plants, handcart, wheel and walker; the cast shade, the robbers' eyes, petals, leaves, three snows and the passing tree trunk. Its palette and the cottage and windmill come from cut 4's module.
  - Cut 6 (27 files): the city's painted layers, flags and far walkers; the wall, counter, balance, bag and coins.
  - Cut 7 (41 files): the road to the pier, the protagonist's back in four outfits, the handcart, three wagons, the workshop, the ship and its sail.
  - Cut 8 (13 files): the map, three routes, three model ships and the hand in the silk sleeve.
- [ ] **Step 3:** After each cut, run `python blender/check_art.py --cut <n>`. Expected: `art ok`.
- [ ] **Step 4: Gate.** The user approves the look of each cut from a still that Task 5 renders; a rejected layer is remade before the next cut is composited.
- A size the art needs changed: change `art_manifest.json` in the same commit and say so in the report.
- What to expect: the art is built by script from simple shapes, not drawn by hand, so they are plainer than the existing painted scenes. The protagonist's face is never shown, which avoids the hardest part.

### Task 5: Compositing, one cut at a time

**Files:**
- Create: `Tools/opening/blender/camera.py`, `blender/build.py`, `blender/captions.json`, `blender/lines/ko.json`
- Test: `Tools/opening/blender/test_camera.py`, `blender/test_captions.py`

**Interfaces:**
- Consumes: `CUTS`, `cut_at`, `snap`, `sprite_frame`, `Placement`, `scene.py`, the manifest keys, `check()`.
- Produces, in `blender/camera.py` (no Blender import): `camera(cut: int, f: int) -> dict[str, Placement]`, from the cut-local frame to the placement of each visible layer. Keys are manifest keys or `fill/<name>` for overlays, and a key may end in `#…` to draw the same art more than once (`#next`, `#left`, `#close0`). `DEPTH: dict[int, list[str]]` gives each cut's layers from back to front, `SCALED: dict[int, set[str]]` the layers sampled with `Linear` in that cut, and `SHOTS: dict[int, tuple[int, ...]]` the first frame of each shot of a cut. **A cut holds at most 50 layers; cut 5 uses exactly 50.** Closer shots enlarge the same layers by a whole number (2×).
- Produces: `blender -b --factory-startup --python-exit-code 1 -P blender/build.py -- [--cut N] [--stills F ...] [--video PATH] [--blend PATH]`. It runs `check()` first and stops on any fault for the cuts it builds; it builds the layers of the chosen cuts from `DEPTH`, bakes `camera()` for every frame of each cut (and `None` on the frame before the cut and the frame after it, because `bake` holds its last value and a layer would otherwise show in other cuts), and writes stills (`out/stills/<frame>.png`, global frame numbers), a video, or the scene as a `.blend` the user can open and scrub. There is one frame rate, 60 fps, and no option for another. Without `--cut` it builds the whole film. A cut whose art is not in yet is left black, so the whole always builds. It draws no text: the client lays the lines over the film (Task 8), and `encode.py` does so for the masters (Task 7).
- Produces: `blender/captions.json` (global frames; `box` = x, y, width, height): `[{"id":"begin","from":60,"to":210,"box":[400,240,800,80],"reveal":"fade"},{"id":"end","from":2450,"to":2699,"box":[520,640,560,120],"reveal":"wipe","revealUntil":2580}]`. The client reads the same file in Task 8. The last line's box is 120 high since 2026-12-25, still centred on y 700 where the quill writes: the English script font is 84 high at the width the line must fill.
- Produces: `blender/lines/<lang>.json` = `{"begin": str, "end": str}` (`ko`: "첫 시작은 겨자씨 같은 한 알.", "끝은 창대하리라").

Shots: cut 3 has three, `SHOTS[3] = (0, 60, 120)`; cut 6 has two, `SHOTS[6] = (0, 90)`; cuts 1, 2, 4, 5, 7 and 8 have one. All cuts below are as built.

**Motion is checked from stills**, because the lead cannot watch video: `python blender/verify_motion.py --cut N [--film PATH] [--from A] [--to B] [--step S] [--crop x0,y0,x1,y1] [--zoom Z]` writes strips, `frames.csv`, `flicker.png` and `curves.png` into `out/motion/cN/` and prints pops, holds, flicker cells and layer speeds (`ART.md`, "Verification").

`captions.json`, `test_captions.py` and `lines/ko.json` are made.

Per-cut numbers (cut-local frames, counted from 0, so a cut of N frames ends on frame N − 1; ranges include both ends; positions in pixels; "every 2" means a new picture every 2 frames). Every move, fade and reveal is eased in and out, except a drift or scroll that runs through the whole cut:

| Cut | Motion |
|---|---|
| 1 | Light: the changes begin at frames 32, 82 and 132, and each layer crosses to its next picture over 20 frames. Lags: `sky` 0 (its three bands at 0, 16, 32, from the horizon up), clouds 10, `hills` 20, smoke 20, `houses` 30, `ground` 40, `handcart_empty` 50; so the handcart's last change runs on frames 182–202 and the full morning light is held from frame 202. `sun` rises 60 px and drifts 12 px sideways over the cut, gliding; `sun_glow` crosses to a wider picture at frames 42, 92, 142. `clouds_far` drifts 7.5 px/s and `clouds_near` 15 px/s to the left, the way the smoke leans, gliding. Smoke: 60 pictures, every 2 (a 2 s loop at 30 pictures a second), from the sheet of the hour. `fog_b` drifts −7.5 px/s and fades 35% → 15%; `fog_a` drifts +15 px/s and fades 20% → 10%; both glide. `window_glow` fades 100% → 40%; its two shrinks cross at frames 88 and 160 over 20 frames, with a ±10% flicker as a smooth curve through one value per 20 frames; the pane itself stays lit. Push-in over frames 0–222, sine ease-in-out, about the handcart: start scales 0.990 for `sky`, `sun` and clouds, 0.980 for `hills`, 0.952 for `houses`, `ground`, `handcart_empty`, `fog_b`, smoke and `window_glow`, 0.909 for `fog_a`; every layer is at 1.0 there. Caption `begin` shows on frames 60–210. **The last second (180–240)** leaves the cart for the lit window and goes closer: zoom 1.14 at 210, 1.42 at 220, 1.77 at 229, 2.00 at 239. The picture darkens (4% at 200, 22% at 210, 56% at 220, 95% at 229, black from 234); the window pane fades over 217–229; its glow draws together into a point over 229–239 |
| 2 | Frame 0 is pixel-identical to cut 1's last frame. The candle's light spreads from that point through a hard-edged round opening in a black layer (`dark`, `dark_1`, `dark_2`, sampled nearest, never enlarged more than about 2.9×): radius 7 px at frame 1, 26 at 10, 60 at 16, 100 at 20, 300 at 30, about 976 at 45, 1600 at 60. `candle` (every 2) and `glow` are there from frame 1; the rest of the desk and the three coins from 20. The writing hand glides into place by frame 78; `hand_quill_0` to `hand_quill_3` run once over frames 60–179 (64 pictures). The signature is drawn from frame 81 and is full at 171 (`signature_0`, `signature_1`, one picture for each of the hand's, on the one pen path `camera.pen`); the hand leaves over 171–200. **The coins are pushed with an open palm** (the user's direction), fingertips on the near third of each coin: `hand_push_0` to `hand_push_2` once from frame 200 (36 pictures, every 2); the coins slide 180 px up the desk, away from the signer, over 223–258; the hand draws back from 262 and uncovers them; `sparkle` (every 2) at 264, 268, 272. From 276 `fill/amber`, then `fill/white` over it, 0 → 100% |
| 3 | Three shots. **3a (0–60):** from white, the counter seen from above like cut 2's desk. The same hand pushes the coins, the merchant's hand pushes a crate, which stops on beat 1 (30) with a shake; then each hand draws its goods home. **3b (60–120):** the market wide, the camera passing along the stalls; the protagonist carries the first crate to the cart. **3c (120–300):** a hard cut on the first crate's landing to the same layers at 2× round the cart. Crates 2, 3 and 4 land on 180, 210 and 240, each with a shake (the first on 120); the merchant waves; on 270 the protagonist slaps the load, which wobbles and settles; from 285 the protagonist turns toward the shafts, steps and bends, head down with the face unseen, with a hand on the near shaft from 294. Cloth and pennants sway (every 2). Hard cut to cut 4 on the beat |
| 4 | One shot, three accents on the beat. The portcullis rises 426 px and reaches the top on beat 2 (60), with an overshoot and a shake. Luna, lit from the right, is in the picture on frames 75–269: ears first from the lower right, a bounce, she raises the paw and waves, and on beat 5 (150) her eyes close in a smile with one sparkle. The protagonist pulls the cart away from the first frame, a step on every beat, and `hero_pull_*` has a picture for every frame; the steps are tied to the distance covered, so that a planted foot holds (at most about 2 px of slide over the cut, guarded by a test); the cart shrinks from 1 to 0.26. From 150 the camera goes through the gate (wall, ground, portcullis and cut 3's flags 1 → 2.3×, `field` 0.909 → 1.0); Luna's paw and face leave the frame together by 270. White over 320–359 |
| 5 | One travelling shot through four seasons. The road scrolls 240 px/s (4 px a frame); `far_*` 0.125 of that, `trees_*` 0.5, `near_*` 1.5, `sky_*` 0. The walker has a picture for every frame, the wheel too, the handcart every 2. **Each season changes behind a tree trunk** that passes close to the camera (`wipe_trunk`), in the middle of the frame on 120, 210 and 330; the layers are cut at the trunk's middle with `reveal`, with no dissolve inside the cut. Petals in spring, leaves in summer and autumn, snow in winter; `eyes` blink among the autumn trees. It ends in thickening snow (`snow_near` gets denser and faster, `snow_close` with large flakes from 352) until `fill/white` covers the frame over 398–414. White clears over 0–23 |
| 6 | Built (`ART.md`, "One film"): the walk into the spring city and the tilt up to the guild hall; from 90 the balance, which slams down on beat 6 (180) as the coins pour in |
| 7 | Built: one view that draws back while the clothes change on 120, 240 and 360, the wagons, workshop and ship arrive, and the sail covers the screen |
| 8 | Built: the map eases back from twice its size, three ships sail their routes, and the hand in silk writes and ends with a sparkle on 300 |

- [ ] **Step 1: Write the failing tests.** `test_captions.py`: every caption's box lies inside 1600×900, `from < to <= 2699`, and `end.revealUntil` is 2580, the frame the quill's tip reaches x 1080. `test_camera.py`: for every cut and every frame of it, every `x` and `y` of `camera(cut, f)` is a whole number, except for a layer in `SCALED` on a frame where it moves or its scale is not 1; every key (without its `#n`) is a manifest key or starts with `fill/`, and is in that cut's `DEPTH`; a layer that moves or has a scale other than 1 on any frame is in `SCALED`; and `camera()` of each cut's last frame equals the end values in the table (pinned as literals).
- [ ] **Step 2: Run the unit tests.** Expected: FAIL.
- [ ] **Step 3: Implement `camera.py` and `build.py`, one cut per commit**, in the order the art arrives.
- [ ] **Step 4: After each cut:** the unit tests and `check_exact.py` pass; render the cut (`build.py -- --cut N --video out/film/cutN.mkv`, where `verify_motion.py` looks for it; then `ffmpeg -i out/film/cutN.mkv -c:v libx264 -crf 14 -pix_fmt yuv420p out/cutN.mp4` for viewing) and two stills, and send them to the user for Task 4's gate. Watch the scaled layers for shimmer when they shrink (cut 4's `cart_back`, cut 8's `map`): one sample was proven only at scale 1 and enlarging; if they shimmer, say so and propose the fix before changing a render setting.
- [ ] **Step 5: Commit** each cut by path.

### Task 6: Sound (music from Flow Music; effects from free assets)

**Files:**
- Create: `Tools/opening/public/audio/music.ogg`, `public/audio/sfx/*.ogg`, `public/audio/sfx/CREDITS.md`, `Tools/opening/blender/sound.py`, `blender/test_sound.py`
- Modify: `Tools/opening/.gitignore` (it no longer ignores `public/audio`). `build.py` is not modified and still writes a silent track.

**Interfaces:**
- `blender/sound.py` is the mixer (numpy and ffmpeg, no Blender): `Cue(file, frame, peak, skip, frames, fade_in, fade_out, note)`, `CUES`, `mix`, `report`. One frame is 800 samples at 48 kHz. The music is the cue at frame 0.
- `python blender/sound.py --out out/film/sound.flac` prints one line a cue and the mix's peak. It refuses to write a mix whose peak is above −1 dBFS; there is no limiter, so the cue's level is fixed instead.
- The cues take their frames from `camera.py`'s constants, so a picture that is moved takes its sound along.
- `blender/test_sound.py` has 9 tests; the one that mixes the real cues is skipped when the audio files are absent.

**Effects.** 63 cues: the music and 62 effects from 29 files, all CC0 (21 from bigsoundbank.com, 8 from Kenney's Impact Sounds 1.0), each logged in `sfx/CREDITS.md`. The user approved the downloads on 2026-12-24. The list is `CUES` in `sound.py`; what sounds where, in film frames:

- 0–270: dawn birds and wind, giving way as the lute comes in at 180; the candle catches about 250.
- Cut 2: the quill signs at 300; the coins are pushed at 463.
- Cut 3 (540–840): the market; crates land at 660, 720, 750, 780; the hand on the load at 810.
- Cut 4: the portcullis from 852, its stop at 900; a chime for Luna at 914.
- 930–1560: cart wheels; a whoosh as each trunk passes (1320, 1410, 1530).
- 1534–1660: the snow gust.
- Cut 6: the city (1620–1715); a clink for each coin that lands in the pan (1740–1825); the slam at 1800 (metal, bell and wood together).
- Cut 7: a chime on each change of clothes (1860, 1980, 2100, 2220); the wagons' trot (1985–2090) and a snort; the workshop at 2100 and two hammer blows on the beats (2130, 2160); the ship's bell at 2190; the sail at 2218 and 2233, and a whoosh as it covers the view at 2259.
- Cut 8: paper for the three model ships (2310, 2340, 2370); the quill's three words (2450, 2494, 2542); chimes that rise to their brightest stroke on the last chord (2580).

**Stand-ins.** A pencil on paper stands for the quill, a small hand bell for the ship's bell, a hand truck on a path for the cart's wheels, and a flea market recording (French voices, kept low) for the market and the city. Left out on purpose: a low note for the robbers' eyes (a pitched note against the music), footsteps, the sea, and a sound for the three glints on the coins.

**Music brief (used).** The user pasted this into Flow Music and picked a take. At 120 BPM a beat is 0.5 s (30 frames), so every cut start, a whole second, falls on a beat.

```text
Instrumental only, no vocals. A cheerful medieval-fantasy merchant adventure theme for the opening of a pixel-art trading game. 120 BPM, 4/4, major key, hand-played acoustic folk ensemble, no electronic sounds, no modern drum kit.
Structure: (1) the first 8 seconds are almost silent, one solo lute playing a small, humble motif; (2) the warm main melody enters on flute and fiddle with light hand percussion; (3) a walking, travelling rhythm with tambourine and plucked strings; (4) a first bright peak with the full ensemble and small bells; (5) then it grows step by step, adding horns and drums, into a grand, hopeful finale that ends on one strong final chord with a short ringing tail.
The same small motif from the start returns, big and triumphant, at the end. Length about 60 seconds.
```

**Chosen music (user, 2026-12-24).** Source `D:/FES-promo/opening/music-source.wav` (59.2 s, 120 BPM, 28 bars of 2 s, final chord on the downbeat of bar 28). The 45-second cut A, `D:/FES-promo/opening/music-45s.wav`, was built as: silence, then the music; source bars 14 to 20 (27.96–41.96 s) removed with a 30 ms equal-power crossfade that ends 30 ms before the downbeat; gain −2.5 dB; 0.5 s fade-out to end at 45.0 s. It ran 95 ms behind the beat grid, because the source's first downbeat had been read as 1.96 s, 95 ms too early. Measured on 81 beats, 77 with a clear attack: median +94.5 ms, quartiles +93.5 to +96.5, first sound at 3.090 s.

The film uses `D:/FES-promo/opening/music-45s-onbeat.wav`, the same cut moved 95 ms earlier: its first 4560 samples (all silence) are dropped and added at the end; `music-45s.wav` is untouched. Measured: median −0.5 ms, quartiles −1.5 to +1.5, 68 of the 77 beats within one frame (16.7 ms); first sound at 2.995 s; −16.4 LUFS, true peak −2.4 dBFS. Every cut still starts on a whole second, so nothing else of the cut changed. All these files stay outside git (over 5 MB). `public/audio/music.ogg` is encoded from the on-beat file (`ffmpeg -i music-45s-onbeat.wav -c:a libvorbis -q:a 7`). The take has no peak of its own at 27 s; the coin effects carry cut 6.

**Levels, measured on the mix.** Integrated −16.2 LUFS (target −17 to −15), true peak −1.1 dBTP (target under −1); on the preview's AAC track −16.2 LUFS and −1.2 dBTP. Per second the effects are mostly 8 to 20 dB under the music. The attacks of the impacts fall within one frame of their picture's frame (measured on the difference between the mix and the music). The final file of Task 7 is not measured yet.

- [x] **Step 1:** Place the music and the free effect files. No effect file goes in without a licence that allows commercial use in a game, and each is logged in `sfx/CREDITS.md`; the user approves each download. The cut times do not move for the sound.
- [x] **Step 2: Level check.** Done on the mix and on the preview (numbers above). Repeat it on Task 7's file: `ffmpeg -i out/opening.webm -af ebur128=peak=true -f null -`, expected integrated loudness between −17 and −15 LUFS and true peak under −1 dBTP.
- [ ] **Step 3: Commit** the code and `CREDITS.md`; the audio files wait for the user's approval and then go in through LFS.

### Task 7 (built; the user's look at the final files is open): Final renders and checks

**Files:**
- Create: `Tools/opening/blender/encode.py`, `blender/check_output.py`, `blender/make_captions.py`, `blender/fonts.json`, `blender/test_delivery.py`
- Modify: `.gitattributes` (`*.webm lfs` beside `*.mp4`)

**Interfaces:**
- Produces: `out/opening-lossless.mkv` from `build.py -- --video out/opening-lossless.mkv`: FFV1 video from Blender, rendered in one piece; its audio track is silent, and `out/film/sound.flac` (Task 6) is muxed in when the final files are made. The game's opening and the promo video are separate conversions of it (user, 2026-12-24). `out/opening-original.mkv` is the same picture with `sound.flac` beside it, copied without re-encoding (`ffmpeg -i out/opening-lossless.mkv -i out/film/sound.flac -map 0:v:0 -map 1:a:0 -c copy -t 45 out/opening-original.mkv`): the file handed over for any conversion of the user's own.
- Produces: `python blender/encode.py` writes `out/opening.webm` (1600×900, no text, `libvpx-vp9` in two passes with `-crf 39 -b:v 0 -g 240`, yuv420p, `libopus` 128k) and, with `--master <lang>`, `out/opening-master-<lang>.mp4` (3200×1800 by `scale=3200:1800:flags=neighbor`, the two lines laid over after the enlarging, `libx264 -crf 14 -preset slow`, AAC 256k). Both stamp frame n at n/60 s themselves and convert the colours with the BT.709 matrix in limited range, with the stream tagged so. Options: `--film`, `--sound`, `--out`, `--crf N`, and `--first-frame N` to try a single cut as the film.
- Produces: `python blender/make_captions.py --lang en [--scale 2]` (Pillow) writes one picture per frame of each caption into `out/captions/en/` (`begin_0000.png` and on, `end_0000.png` and on), each the size of its caption box times the scale with the line shrunk to fit; the fade and the wipe of `captions.json` are in the pictures. Font file, size, weight, colour and outline for each language and caption are in `blender/fonts.json`, which the client reads too (Task 8). `encode.py --master` makes the pictures at scale 2 when they are missing or older than what they are made from.
- Produces: `python blender/check_output.py FILE [--frames 2700] [--size 1600x900] [--max-mb 20] [--against LOSSLESS] [--first-frame N]` prints `output ok` or one line per fault.

- [x] **Step 1: `check_output.py`** with ffprobe and ffmpeg: length of frames/60 s ± 0.05; size; frame count; every frame n within 2 ms of n/60 s; one audio stream; `volumedetect` mean above −40 dB; the sound ends no more than 0.1 s before the film; file under 20 MB (`--max-mb 0` for a master); colour tags BT.709. With `--against`, frames 30, 700, 1500, 2300 and 2690 are compared with the lossless film over blocks of 20×20 pixels, at most 1.0 of 255 apart: a right encode measures 0.3 to 0.7, one converted with the BT.601 matrix 1.1 to 2.3. For a master it also wants each caption's box to differ from the film on a frame that shows the whole line, by 3 of 255 or more on average (measured: 11 and 32 with the lines, 0.4 without).
- [x] **Step 2: Build and encode** the film without text: `python blender/check_output.py out/opening.webm --against out/opening-lossless.mkv && node scripts/play-check.mjs out/opening.webm` gave `output ok`, then `played 45.0 s, audio decoded` (2026-12-25, crf 39 in two passes; see the result below for why not crf 30 in one).
- [x] **Step 3: Master.** English: made and checked (result below), and made again on 2026-12-26 with the title. Promotion is in English only (D5), so there is no other.
- [ ] **Step 4: Gate.** The user watches the final files. Codex reviews the project; the pre-push review reads the code.
- [x] **Step 5: Commit** the scripts and `.gitattributes`; the rendered files are handed over, not committed here (Task 8 places the WebM in the client).

**Result (2026-12-25):**
- The render in one piece took 11 minutes (1.19 GB). Each of its 2700 frames has the hash of the same frame of the per-cut renders the user called final, and its frame times are exact (off by 0.02 of a frame at most), so the join's fault of earlier previews cannot occur.
- `out/opening.webm`: 18.9 MB. `output ok` against the lossless film; Edge played 45.0 s and decoded the sound; of 24 frames spread over the eight cuts, the 19 that move are each nearest to the lossless frame of their own number (5 are too still to tell); −16.2 LUFS, peak −1.0 dBFS.
- Why two passes: one pass at the crf 30 first written here gave 41.3 MB against the 20 of the check. One pass small enough needed crf 42 (18.8 MB) and was visibly softer in the dithered skies and on the outlines: 3.83 of 255 mean difference from the lossless film over eight frames, against 2.85 at crf 30. Two passes at crf 34 measured 2.82 at 24.3 MB, at crf 37 2.94 at 20.9 MB, and at crf 39 3.03 at 18.9 MB.
- `out/opening-master-en.mp4`: 115 MB, 3200×1800, H.264 High at level 5.2. `output ok` (`--size 3200x1800 --max-mb 0 --against`), the same 19 moving frames are their own; stills of frames 130, 2520 and 2680 show the first line with its outline in its box, the last line written as far as the nib, and the whole last line inside its box; −16.3 LUFS, peak −1.4 dBFS.
- The pictures `make_captions.py` draws at scale 1 equal the stand-in of the previews the user approved, pixel for pixel (401 pictures).
- `out/opening-original.mkv`: 1.19 GB; its 2700 frames and its sound have the hashes of the lossless render and of `sound.flac`.
- Unit tests: 156 pass, 20 of them new (`test_delivery.py`); those that need ffmpeg skip without it.
- Review: the automatic reviewer did not run on `f298b351` (the local bot that asks for it had stopped), so an Opus subagent reviewed the commit as the last fallback. It blocked on two defects and named two lesser ones: ffmpeg read the terminal's input, so a typed `q` ended an encode early without an error and the cut file replaced the older one; a file whose sound ends early passed the check; a master without its text passed; a target held open by another program lost the finished encode. All four are fixed with tests, and the final files pass the stricter check.
- The user has said nothing about the sound itself.

**The title and the handwriting (2026-12-26):**
- The user asked for the game's name at the end of the promo video as a pixel logo that also suits the game's start screen, chose the third of three drafts (the balance: the world on the left pan, coins on the right), and confirmed it after three reviewers who were told nothing had read every word of it. It reads "Why Save the World When You Can Buy It?" with "A Fantasy Economic Sandbox" on a ribbon (DEC-157).
- `blender/title.py` draws the logo and its motion on the film's art pixels; `picture(f)` is the title on film frame f. The balance comes down with the world the heavier (2588), "Why Save the World" rises word by word (2612), 14 coins fall into the other pan until it tips (2646 to 2700), "When You Can" and "Buy It?" rise as it does (2684, 2700), the last coin becomes the question mark's dot (2736), the ribbon opens (2732) and a light runs over the gold (2764). It stands still from frame 2806. Nothing stamps or slams.
- `python blender/title.py` writes the logo for the client: `public/title/logo.png` (373×143, for light ground) and `logo-edge.png` (380×151, with one dark edge, for the start screen). Since 2026-12-27 both show the same logo as the last picture of the final R5 promo. The letters are Grenze Gotisch with its alternates (OpenType `ss01`), taken with fontTools, a new Python dependency of these scripts.
- `blender/handwriting.py` draws the last line: the way of a pen for each letter it needs, drawn as hard art pixels in two inks of the film's palette, each pixel with the moment at which the quill reaches it, so that every letter appears stroke by stroke beside the nib. It knows only the letters of "The end shall be great."; another text ends the script with a message. `python blender/handwriting.py` writes the whole line for the client, `public/title/end-en.png`.
- `make_captions.overlays()` is what the master has over the film: the two lines of `captions.json` and the title. `captions.json` itself is unchanged, because the client reads it.
- `python blender/sound.py --master --out out/film/sound-master.flac` mixes the film's sound with the title's effects over 48 s, from files that were already here and credited; `encode.py --master en` uses it when `--sound` is left out.
- Result: `out/opening-master-en.mp4`, 48.0 s, 2880 frames, 3200×1800, 115.9 MB. `output ok` with `--frames 2880 --size 3200x1800 --max-mb 0 --against out/opening-lossless.mkv` (the held frames are compared with the film's last picture, and the title's box must differ from it); −16.4 LUFS, peak −1.4 dBFS. Stills of the made file show the line growing at the nib and the title at each of its steps. 165 unit tests pass, 9 of them new. Nobody has heard the title's effects; they were set by measured levels.

**The walker's clothes (2026-12-26):**
- The user found that the robe weakened the link between the walker and the same person in the cuts before and after, and proposed the colour of the ragged clothes for it. Of two versions (A: the robe in that colour; B: no robe) they chose B: the hemp tunic with belt, strap, bag and teal patch of cuts 3, 4 and 7, its own hood up, brown hair at its front. The face stays hidden.
- `art/c5.py` draws it in the same 120 pictures a season; legs, hand and steps are the old ones. The skirt is pushed ahead by the forward thigh and covers it, the strap runs across the chest to the bag, and the bag moves by whole art pixels, so that its clasp does not flicker. `trimmed()` cuts away single pixels that stick out of an outline.
- The hemp has the colours of cuts 3 and 7 in spring, summer and winter; before, winter made it grey and summer cream. Autumn is one tone lighter (Claude's decision), because its fields have the colour of the hemp. The sack on the cart follows. Each season keeps to its 32 colours.
- Verified by someone who did not draw it, in three rounds: the first failed all eight walking sheets (among the defects the thigh outside the closed tunic, a strap that led nowhere, a dotted line along the arm, the grey winter), the second passed all twelve sheets with small notes, the third passed them after those notes were done.
- The film was rendered again in one piece. 479 of its 2700 frames differ from the film before, all between 1200 and 1687 (cut 5 and the start of cut 6); the other 2221 have the same hash. Around the walker the pixels that blink for one frame are as many as before (at most 3% more in the median).
- Three small findings of the review of `412f0724` (PASS) are fixed: fontTools is loaded only when the title is drawn, the last coin has its outline as soon as it lies still, and the title's sound cues are listed in the order of their frames. The title's sound is the same, sample for sample.
- Result: `out/opening.webm` 18.9 MB and `out/opening-master-en.mp4` 116.0 MB (48.0 s, 2880 frames, 3200×1800), both `output ok` against the new lossless film; −16.4 LUFS, peak −1.4 dBFS on the master. `play-check.mjs` passes. 165 unit tests pass.

**Hands and ear from behind (2026-12-26):**
- The user found two faults in cut 7 (31 to 38 s): seen from behind, a hanging arm shows the palm, with the thumb on the inner side, but the hands were drawn as backs of hands with a thumb on the inner side; and once the head turns, an ink line cut the ear off from the face. They asked for a comparison with real pictures of a person from behind. Photos of standing, clasped, hip and saluting poses were looked at on the web; none was saved or copied.
- `art/c7.py` draws the hands anew: fists and the open hand from the palm side; the left hand on the hip with only its thumb on the back; the hands behind the back both palm out, the right one around the left wrist with its thumb over it and its fingertips at the far side; at the brow the thumb along the lower edge. The left arm of outfits 2 and 3 and both arms of outfit 4 turn a few degrees, so that the hands lie where they hold; the straps of the bedroll and the gold belt move 3 to 4 art px to stay clear of them. Ear, cheek and jaw are one piece of skin without a line between them. `ART.md` has both rules.
- The small hands of cut 3 were checked too. They reach forward onto the crates, so that their backs are right, and they stay.
- Verified by someone who did not draw it, in four rounds. The first found the user's two faults gone, but failed six of the ten sheets: the thumb on the hip ended on the bedroll's strap, light specks blinked at the brow, cream pixels stuck out beside the clasp, and its right hand could not be read. The second passed eight sheets and failed the clasp, because the right cuff almost touched the emblem on the back; the third found the thumb too close to the left cuff; the fourth passed.
- The film was rendered again in one piece. 406 of its 2700 frames differ from the film before, all between 1860 and 2266 (cut 7); the other 2294 have the same hash. Pixels that blink for one frame stay at the level of before in every outfit.
- Result: `out/opening.webm` 18.9 MB and `out/opening-master-en.mp4` 116.0 MB (48.0 s, 2880 frames, 3200×1800), both `output ok` against the new lossless film; −16.4 LUFS, peak −1.4 dBFS on the master. `play-check.mjs` passes. 165 unit tests pass.

**Luna refined (2026-12-26):**
- The user asked for a little more polish on Luna alone and left the choice of what to the lead. She was compared with her portrait once more, and Claude (lead) decided on these changes in `art/c4.py`: her shirt is cream linen instead of the fur's colour, so that the arm reads as a sleeve; soft mauve brows instead of dark ones that looked cross; slightly larger irises and lights; long hairs and a peach rim in the ears instead of a zigzag; the clasp an open crescent with the scarf drawn through it; the scarf's end frayed cloth; a corner of the cape hanging from the raised arm; the hood's shadow on her cheek; a rounder paw.
- The paw now waves about 10 art px lower and 3 degrees further out. Its toes lay on the base lines of the house and the windmill behind it, as they had before. The wide sleeve hangs 9 art px under the bent elbow, so that the frame's lower edge crops it clearly (by 11 px or more).
- Verified by someone who did not draw it, in three rounds. The first failed all five sheets: the closed far eye ran into the nose, one pixel stuck out of the ear's tip, a dotted line ran along the far ear's rim, and the toes touched the house and windmill lines. The second found those gone, but red strips in the ears that came and went, and the elbow on the frame's edge. The third passed all five.
- Pixels that change for one picture only: 343 in the median of the wave against 254 before, most of them in the sleeve's folds, which now have more contrast; 444 against 460 while the arm goes up. The folds were made fewer and wider for this (365 at first).
- The film was rendered again in one piece. 183 of its 2700 frames differ from the film before, all between 916 and 1098 (cut 4, where Luna is); the other 2517 have the same hash.
- The review of `3d5a202d` (PASS) named two small points. The header's date is corrected. The division by the thigh's height in `art/c5.py` stays as it is: over all 120 fixed poses that height is at least 26.7 art px, so it cannot be 0.
- Result: `out/opening.webm` 18.9 MB and `out/opening-master-en.mp4` 116.1 MB (48.0 s, 2880 frames, 3200×1800), both `output ok` against the new lossless film; −16.4 LUFS, peak −1.4 dBFS on the master. `play-check.mjs` passes. 165 unit tests pass.

**In-game update (2026-12-31, user decision)**

V44 now uses the complete 48-second R5 MP4 for the game as well as the promo. The film contains its English lettering, title and sound. The client adds Korean subtitles for Korean players and takes the menu map at frame 2430, before the quill and title. This supersedes the 45-second game selection and text overlays below. See [the client instructions](../../../Tools/v44/native/README.md).

**Final version (2026-12-27):**
- The user's decision: the latest version on GitHub is final. The official 48 s promo is R5 from `Tools/opening/promo/`; the 3200×1800 English master stays in the pipeline but is not the one to publish. The game's 45 s film is the one merged with PR 47 (`7e9fe2dc`).
- R5 was made again from the repository, cut by cut: all 2880 frames and the sound are identical to the finished file (`FES-opening-48s-R5.mp4`, 1600×900, 76.8 MB, sha256 `fafdfdc8cc0f291a…`). `check_output.py` passes; −16.5 LUFS, peak −1.8 dBFS.

### Task 8: Playing it in the client (Codex, after the client's M3 fit; D2 and D4 first)

The client changes at M3, so file and function names are read at that time; this task fixes the behaviour.

- The file ships as a local asset; the client's build copies it (today `Tools/v44/native/build.cjs` copies only PNG).
- At the first launch of a profile it plays once before the start menu, full window, letterboxed to 16:9.
- Any key or click skips to the held last frame and the start menu.
- With the motion setting off, it does not play: the last frame is shown as a still.
- The client draws the two lines from `captions.json` in the player's language: `begin` fades in and out; `end` is wiped in from the left in step with the quill and stays. A line too long for its box is scaled down to fit, never wrapped or cut.
- From 0:43.5 (frame 2610) the client overlays the title in the player's language in the top centre. In English it is the logo: `Tools/opening/public/title/logo.png` over the opening's last picture, `logo-edge.png` on the start screen, always at a whole multiple of its size with hard pixels. Tried on the start screen of `claude/v44-m2-verify` at twice the size: stage left 180, top 8, 760×302. The title in other languages is open.
- In English the last line is the picture `Tools/opening/public/title/end-en.png` (280×60, drawn at twice the size into the caption's box) under the wipe of `captions.json`; `fonts.json` marks it with `"hand": true`.
- Volume follows D2.
- [ ] **Check:** the client's Windows smoke script gains four cases: the video's `ended` fires and the start menu shows; a key press before the end shows the start menu at once; with motion off no `<video>` plays; in every release language both lines stay inside their boxes.

## Lead's calls

Lead's calls, reported to the user at the hand-over:

- The teal patch sits on the forearm.
- The merchant pushes the crates.
- Luna's light comes from the right.
- Cut 1's last second goes to the window instead of the cart.
- Cut 3 opens with a counter-top insert with new art and a merchant's hand.
- Closer shots are 2× enlargements.
- Colours are counted per shot.
- Dense weave is banned on cels.
- Cut 5's seasons change by a trunk wipe instead of a dissolve.
- Cut 4 stays one shot with three accents instead of three shots.
- Cut 2's light got three extra pictures for a clean edge.
- Cut 3 to cut 4 is a hard cut on the beat.
- Cut 5 ends in thickening snow instead of an even fade.
- The silk is crimson with gold embroidery and a teal emblem, so that the patch stays the protagonist's sign through all four outfits.
- Cut 6's second shot is a front view of a balance that slams down on beat 6, because the first big sale needs one clear impact on a beat.
- Cut 7's last small fixes (`ship`, `sign`, `wagon_1`, `wagon_1_stop`, the three `_rest` sheets, `front`) passed on the lead's own look at enlarged stills, without a third verifier round.
- Three tiny leftovers that the verifier called optional stay, because each is one to three frames or a natural overlap: a skin-coloured fleck on the blue collar on frames 358 and 359, a gold sliver under the cuff on 363 to 365, and the sleeve and hem lines 2 px apart in the hemp outfit.
- The cuts' renders are reproducible (a second render of each cut, one after another, gave the same frames), so after one collision they were not rendered in parallel again.
- Cut 7's clothes change on the bar lines 0, 120, 240 and 360 instead of every 1.75 s, because changes on the music's bars read as rhythm.
- Three joins (the snow thinning into the spring city, the coins' glint becoming the sparkle on the clothes, the sail's cream becoming the parchment), so that something carries over every cut.
- In cut 7 the protagonist has a pose for each outfit and the windmill, hair and cloth move, because a figure that only changes clothes reads as a doll.
- Cut 8's view eases back from twice the size, to match the sail swelling towards us.
- The client lays the two lines of text over the film from `captions.json` instead of baking them in: twenty languages, one film.
- The last five small fixes of cut 6 (`far`, `mid`, `quay`, `folk_0`, `folk_1`) passed on the lead's own look at enlarged stills, without a third round with the verifier.
- Effects are mixed outside Blender, because a new mix takes seconds and needs no render of the 2700 frames; the picture is still rendered by Blender, as the user decided.
- The music was moved by the measured 95 ms without asking, because it was a measured fault and the cut itself is unchanged.
- The effects were chosen and levelled without being heard. They are kept under the music, and the three loudest coincidences (the hand on the load at 810, the slam at 1800, the last chord at 2580) were lowered until the mix's peak was under −1 dBFS, instead of adding a limiter.
- The masters' lines are laid over by ffmpeg after the film is enlarged, from one picture per frame, instead of being added as layers in Blender (`build.py --lang` was not built): the text is drawn at the master's own size, not doubled pixel by pixel, and the film is rendered once for every language.
- The game's file is made in two passes at crf 39 with a keyframe every 4 s at most, not in one pass at crf 30: the same picture in under 20 MB (numbers in Task 7).
- `out/opening-original.mkv`, the lossless picture with the finished sound, was added as the file to hand over, because the lossless render's own sound track is silent.
- The art and the sound files went into the repository through LFS (commit eff1109f: 200 PNG, the music and 29 effects, about 43 MB) as soon as the user called the film final.

## Self-review notes

- Spec coverage: section 3 → Global Constraints; cuts 1 to 8 → Tasks 3 to 5; music (section 5) → Task 6; art amount (section 6) → Task 3's manifest; open items 1, 2 (section 7) → D5, D4; Luna's look (D3), the music and the effects (D1) are decided. D2 is new: the spec did not say what the default music level of 0 means for the opening.
- The saved `.blend` is for looking and scrubbing: its motion is one baked key per frame, so a change is made in `camera.py` and rebuilt, not by hand in Blender.
- Not checked yet: FFV1 from Blender being lossless over the whole film (3 frames were equal; Task 7 has the fallback), smooth scaling below 100% with one sample (Task 5 Step 4), and build time with about 90 layers.
- Not in this plan: a "watch the opening again" menu entry, subtitles, and a trailer cut; none was asked for.
