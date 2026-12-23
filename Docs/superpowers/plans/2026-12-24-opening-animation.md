# Opening Animation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Produce the approved 45-second, 8-cut opening as a WebM the game plays at first launch, plus a 2× master for YouTube and the Steam page.

**Architecture:** A Remotion project in `Tools/opening/` holds one 1600×900, 30 fps composition of 1350 frames; each cut is one component that places layered pixel art with whole-pixel camera moves. One JSON manifest lists every art file with its size and frame count; a check script and the components both read it. The client only plays the finished file, in a separate task after its M3 fit.

**Tech Stack:** Remotion 4 (React, TypeScript), Vitest, Node 24, FFmpeg/ffprobe, Git LFS. Art is PNG; the game video is VP9 + Opus in WebM.

**Spec:** `Docs/superpowers/specs/2026-12-24-opening-storyboard.md` (Korean copy and the sketch sheet `.svg` beside it). Read it first; "cut N" below is its section 4.

**State (2026-12-24):** Tasks 1 and 2 are built (commits 9d9621ce and eab42d1d). **The user approved the animatic's rhythm: Task 2's gate is passed and the cut lengths are final.** **Tool change (user, 2026-12-24): the video is made and rendered in Blender as a 2D scene, not in Remotion.** Blender 5.2.1 LTS is installed (`D:/Blender`); it has the WebM container with VP9 video and Opus audio, and its default view transform (AgX) and 1.5 px film filter must be turned off for pixel art. A spike proves the Blender pipeline first: a pixel-exact render, a pan, a zoom, stepped sprites, sound, and playback in Edge. Until it passes, **Architecture, Tech Stack and Tasks 1, 5 and 7 below still describe Remotion and are to be rewritten**; the cut numbers, the art manifest and Tasks 3, 4, 6 and 8 do not depend on the tool. Codex reviews the plan after that rewrite, before any art is ordered.

## Who does what

| Work | Builder | Reviewer |
|---|---|---|
| Remotion project, compositing, renders (Tasks 1, 2, 3, 5, 6, 7) | Claude, on Opus or cheaper (not Fable) | Codex |
| Art layers (Task 4) | Codex only (user, 2026-12-22) | the user approves the look |
| Playing it in the client (Task 8) | Codex (the client is Codex's) | Claude |

Remotion is free for teams of up to 3 people, commercial use included (remotion.dev/docs/license, read 2026-12-24).

## Decisions the user still owes

| # | Decision | Blocks |
|---|---|---|
| D1 | **Music decided (user, 2026-12-24): Google Flow Music** on the user's paid Google AI plan. Google's help pages list commercial use for Flow Music on AI Plus, Pro and Ultra; the full terms were not read. The user generated it from the brief in Task 6 and chose cut A of the take "Merchant Adventure (1)" (2026-12-24); the files and the recipe are in Task 6. Steam's content survey must name it as AI-made. **Effects decided (user, 2026-12-24): free assets.** CC0 files first; a file that needs a credit line is allowed with it. Each file's source address and licence go into `Tools/opening/public/audio/sfx/CREDITS.md`; the user approves each download | decided |
| D2 | The game's music level defaults to 0. Does the opening follow it (silent by default) or play at its own level? | Task 8 |
| D3 | **Decided (user, 2026-12-24): Luna appears in her furry look**, a white rabbit in a purple hood with a crescent moon (reference `Tools/v44/native/locals/furry/popup/074.png` on `claude/v44-m2-verify`). The game's own looks may differ from the video; the user said this does not matter: scenarios will use a fixed mix of looks and the random-seed free mode will offer random looks or one fixed species (a client design the user stated on 2026-12-24) | decided |
| D4 | The last frame becomes the start menu's background (spec section 7) | Task 8 |
| D5 | The two lines in each release language, the English wording first (spec section 7) | Task 7's English master, Task 8 |

## Global Constraints

- Frame 1600×900, 30 fps, 1350 frames. Cut start frames: 0, 120, 270, 420, 600, 810, 930, 1140. Cut 8: model ships and pull-back 1140–1214, writing 1215–1304, hold 1305–1349; the title is the game's overlay from frame 1305.
- No text is baked into the game's video file. The two lines (cut 1 and cut 8) and the title are drawn by the client in the player's language; Remotion draws the lines only for the YouTube masters. No face of the protagonist.
- About 32 colours per scene; match the palette of `Tools/v44/assets/scenes/*.png` (branch `claude/v44-m2-verify`, Git LFS).
- Every layer position is a whole pixel on every frame. A layer shown at its own size, moving or still, is drawn with `image-rendering: pixelated`. While a layer is being scaled (the push-ins and pull-backs of cuts 1, 4, 7 and 8) it is scaled smoothly: in Task 1's test clip pixelated scaling changed 66% more of the picture per frame for the same move and 3.6 times as unevenly, which reads as shimmer (lead's call, 2026-12-24; the user can overrule it from the clip).
- Loops step at 8 to 12 frames a second (every 3rd or 4th video frame), never tweened.
- Art, audio and video files go through Git LFS. `*.png`, `*.ogg`, `*.wav`, `*.mp4` are already LFS in `.gitattributes`; Task 7 adds `*.webm`.
- Never stage `node_modules` or `Tools/opening/out`. Commit by path (`git commit -- <paths>`).
- Local test and render commands here take under 10 minutes; they need no approval.
- The game makes no network calls at runtime: the video is a local file.

## Review Focus

1. **An art file is missing or has the wrong size**: the render stops with the file's name, never a blank layer. Test: Task 3, `check-art` cases.
2. **A camera move lands on half pixels** and the picture shimmers. Test: Task 1, `snap` test; Task 5, the per-cut whole-pixel test.
3. **Cut times drift from the storyboard** while cuts are tuned. Test: Task 1, `cuts.test.ts` pins the eight start frames and 1350.
4. **The final file has no sound or is nearly silent** (four promo recordings were silent on 2026-12-22). Test: Task 7, audio stream and level check.
5. **The file does not play in the game window** (codec, autoplay, content security policy). Test: Task 1 plays the test clip in Edge; Task 8 plays it in the real client.

---

### Task 1: Project, timeline, pixel helpers and a test clip

**Files:**
- Create: `Tools/opening/package.json`, `tsconfig.json`, `remotion.config.ts`, `.gitignore` (`node_modules`, `out`, `public/test`)
- Create: `Tools/opening/src/index.ts`, `src/Root.tsx`, `src/cuts.ts`, `src/pixel.ts`, `src/Layer.tsx`, `src/Sprite.tsx`, `src/TestClip.tsx`
- Test: `Tools/opening/src/cuts.test.ts`, `src/pixel.test.ts`, `scripts/play-check.mjs`

**Interfaces:**
- Produces, in `src/cuts.ts`: `FPS = 30`, `WIDTH = 1600`, `HEIGHT = 900`, `TOTAL = 1350`, `CUTS: readonly {id: 1|2|3|4|5|6|7|8; start: number; frames: number}[]`.
- Produces, in `src/pixel.ts`: `snap(v: number): number` (nearest whole pixel), `spriteFrame(frame: number, frames: number, every: number, loop: boolean): number` (index of the sheet frame shown at a video frame).
- Produces: `<Layer src x y scale? />` (an image at a snapped position; `src` is a manifest key from Task 3, a path under `public/` until then) and `<Sprite src frames every loop x y />` (a horizontal sheet, one frame visible).
- Produces npm scripts: `studio`, `test`, `render:test`.

- [ ] **Step 1: Scaffold.** Create the project from Remotion's blank template with the `remotion:remotion-create` skill; pin the exact installed versions in `package.json`; add Vitest.
- [ ] **Step 2: Write the failing tests.**

```ts
// cuts.test.ts
expect(CUTS.map(c => c.start)).toEqual([0, 120, 270, 420, 600, 810, 930, 1140])
expect(CUTS.reduce((n, c) => n + c.frames, 0)).toBe(1350)
CUTS.forEach((c, i) => expect(c.start).toBe(i ? CUTS[i - 1].start + CUTS[i - 1].frames : 0))
// pixel.test.ts
expect(snap(10.49)).toBe(10); expect(snap(-0.5)).toBe(-0); expect(Number.isInteger(snap(3.7))).toBe(true)
expect(spriteFrame(0, 4, 3, true)).toBe(0); expect(spriteFrame(11, 4, 3, true)).toBe(3)
expect(spriteFrame(12, 4, 3, true)).toBe(0); expect(spriteFrame(99, 4, 3, false)).toBe(3)
```

- [ ] **Step 3: Run `npm test` in `Tools/opening`.** Expected: FAIL, modules not found.
- [ ] **Step 4: Implement `cuts.ts`, `pixel.ts`, `Layer.tsx`, `Sprite.tsx`.**
- [ ] **Step 5: Run `npm test`.** Expected: PASS.
- [ ] **Step 6: Test clip.** `TestClip` (150 frames): the existing market scene (`git show origin/claude/v44-m2-verify:Tools/v44/assets/scenes/market-scene-pixel.png | git lfs smudge > public/test/market.png`, not committed) with a 240 px pan, then a 10% push-in shown twice, once `pixelated` and once smooth, and a 440 Hz tone. `render:test` = `remotion render TestClip out/test.webm --codec=vp9`.
- [ ] **Step 7: Playback check.** `scripts/play-check.mjs <file>` opens a page with `<video autoplay>` in installed Edge (Playwright, channel `msedge`, launched with `--autoplay-policy=no-user-gesture-required`, the flag the client's webview sets) and asserts `videoWidth === 1600`, the `ended` event fires, and `webkitAudioDecodedByteCount > 0`. Run: `node scripts/play-check.mjs out/test.webm`. Expected: `played 5.0 s, audio decoded`.
- [ ] **Step 8: Report the zoom look.** Send `out/test.webm` to the lead with one line: which push-in (pixelated or smooth) holds up. The lead decides; if neither does, push-ins in cuts 1 and 7 become slow pans and the spec is amended. **Result (2026-12-24): smooth scaling; see Global Constraints.**
- [ ] **Step 9: Commit** the files above by path.

### Task 2: Animatic

**Files:**
- Create: `Tools/opening/src/Animatic.tsx`, `Tools/opening/public/board.svg` (a copy of the spec's sketch sheet)
- Modify: `Tools/opening/src/Root.tsx`, `package.json` (script `render:animatic`)

**Interfaces:**
- Consumes: `CUTS`, `FPS`, `TOTAL`.
- Produces: `out/animatic.mp4`, 45.0 s, each sketch panel held for its cut's frames with the cut number and a running timecode.

- [ ] **Step 1: Implement.** Panel `i` (0-based) of the sheet is the 400×225 rectangle at x = 24 + (i mod 4) × 424, y = 56 + floor(i / 4) × 300; show it scaled 4×.
- [ ] **Step 2: Render and check.** Run `npm run render:animatic`, then `ffprobe -v error -show_entries format=duration -of csv=p=0 out/animatic.mp4`. Expected: the video stream is 45.000 s with 1350 frames (with the AAC music the file reports 45.013).
- [ ] **Step 3: Gate.** The user watches the animatic and approves the rhythm, or changes cut lengths. A change edits the spec (both languages), `cuts.ts` and its test in one commit. Art is not ordered before this gate. **Passed 2026-12-24: the user approved the rhythm.**
- [ ] **Step 4: Commit.**

### Task 3: Art manifest, check and the art brief

**Files:**
- Create: `Tools/opening/src/art-manifest.json`, `Tools/opening/scripts/check-art.mjs`, `Tools/opening/ART.md`
- Test: `Tools/opening/scripts/check-art.test.mjs`
- Modify: `Tools/opening/package.json` (scripts `check:art`; `render*` scripts run it first)

**Interfaces:**
- Produces: `art-manifest.json` = `{[key: string]: {file: string; w: number; h: number; frames: number}}`; `key` is `c<cut>/<name>`, `file` is under `public/art/`, `w`×`h` is one frame, a sheet is `w × frames` wide.
- Produces: `node scripts/check-art.mjs` exits 0 and prints `art ok: <n> files`, or exits 1 and prints one line per fault: `missing <file>`, `size <file>: want WxH, got WxH`, `no alpha <file>`, `not in manifest <file>`. `--cut <n>` checks only the keys of that cut.

The manifest (frame size; `×n` = frames; all PNG with alpha except full-frame skies):

| Cut | Keys |
|---|---|
| c1 (push-in, 1760×990) | `sky`, `sun`, `hills`, `houses`, `ground`, `handcart_empty`; `fog_a`, `fog_b` 2400×990 |
| c2 (1600×900) | `desk`, `glow`; `candle` 160×320 ×4; `hand_quill` 900×700 ×4; `hand_push` 900×700 ×3; `signature` 400×120; `coin` 96×96; `sparkle` 64×64 ×4 |
| c3 (pan) | `sky` 1680×900, `buildings` 1840×900, `stalls` 2080×900, `ground` 2080×900; `cart` 520×400 ×5; `hero_load` 260×360 ×4; `merchant` 220×340 |
| c4 | `sky`, `wall`, `portcullis`, `ground` 1600×900; `field` 1760×990; `cart_back` 360×320; `luna_wave` 300×420 ×3 |
| c5 (scroll; tiles horizontally) | for each of `spring`, `summer`, `autumn`, `winter`: `sky_<s>`, `far_<s>`, `trees_<s>`, `ground_<s>` 1600×900; `handcart_loaded` 520×400; `wheel` 120×120 ×4; `hero_walk` 240×360 ×6; `eyes` 96×48 ×2; `snow` 400×400 |
| c6 | `city_sky`, `city_ground`, `counter` 1600×900; `city_buildings` 1600×1300; `cart_full` 520×440; `scales` 260×260 ×3; `coin_fall` 96×96 ×4; `pile` 520×360 ×3 |
| c7 (pull-back, 1680×945) | `sky`, `land`, `sea_pier`; `wagon` 620×400 ×4; `workshop` 520×520; `smoke` 160×200 ×4; `ship` 620×640; `hero_back` 300×460 ×4 (one outfit per frame, in the spec's order) |
| c8 | `map`, `routes` 2080×1170; `model_ship` 200×200; `hand_quill` 1100×900 ×4 |

Cut 7 reuses `c5/handcart_loaded` and `c2/sparkle`; the sail that covers the frame at the end of cut 7 is `c7/ship` scaled in fast motion.

- [ ] **Step 1: Write the failing tests** for `check-art.mjs` on temporary folders: a complete set passes; a deleted file prints `missing`; a 1600×900 file where 1760×990 is wanted prints `size`; an opaque sprite prints `no alpha`; an extra PNG prints `not in manifest`. Read width, height and colour type from the PNG header (bytes 16 to 25); no image library.
- [ ] **Step 2: Run `node --test scripts/`.** Expected: FAIL.
- [ ] **Step 3: Write `art-manifest.json` from the table and implement `check-art.mjs`.**
- [ ] **Step 4: Run `node --test scripts/`.** Expected: PASS.
- [ ] **Step 5: Write `ART.md`**, the brief for Codex: the spec's "Art needed" and "Existing art" rows per cut, the manifest rules above, the protagonist's rules (no face; hemp, hood and cloak, then the four outfits of cut 7; the silk sleeve of cut 8 matches outfit 4), Luna's furry look (D3), the palette rule, and the hand-over check `npm run check:art`.
- [ ] **Step 6: Commit.**

### Task 4: Art (Codex)

**Files:**
- Create: `Tools/opening/public/art/c1/` … `c8/` as the manifest lists them

- [ ] **Step 1:** Draw in this order, one commit per cut, so that compositing can start early and the character stays consistent: cut 2 and cut 8's hand (the pair), cut 7's outfits, then cuts 3, 5, 1, 4, 6 and the rest of cuts 7 and 8.
- [ ] **Step 2:** After each cut, run `npm run check:art -- --cut <n>` (checks only keys of that cut). Expected: `art ok`.
- [ ] **Step 3: Gate.** The user approves the look of each cut from a still that Task 5's component renders; a rejected layer is redrawn before the next cut is composited.
- A size the art needs changed: change `art-manifest.json` in the same commit and say so in the report.

### Task 5: Compositing, one cut at a time

**Files:**
- Create: `Tools/opening/src/cuts/Cut1.tsx` … `Cut8.tsx`, `src/Opening.tsx`, `src/camera.ts`, `src/captions.json`, `src/Captions.tsx`, `src/lines/ko.json`
- Test: `Tools/opening/src/camera.test.ts`, `src/captions.test.ts`
- Modify: `Tools/opening/src/Root.tsx`, `package.json` (script `still`: one frame of `Opening` to `out/still-<frame>.png`)

**Interfaces:**
- Consumes: `CUTS`, `snap`, `spriteFrame`, `Layer`, `Sprite`, the manifest keys.
- Produces, in `src/camera.ts`: one pure function per cut, `cameraN(f: number): Record<string, {x: number; y: number; scale: number}>`, from the cut-local frame to each layer's placement. Components only draw what it returns.
- Produces: composition `Opening` (1350 frames) that mounts `CutN` in a `Sequence` at `CUTS[N-1].start`. It contains no text.
- Produces: `src/captions.json` (global frames; `box` = x, y, width, height): `[{"id": "begin", "from": 30, "to": 105, "box": [400, 240, 800, 80], "reveal": "fade"}, {"id": "end", "from": 1225, "to": 1349, "box": [520, 660, 560, 80], "reveal": "wipe", "revealUntil": 1290}]`. The client reads the same file in Task 8.
- Produces: `src/lines/<lang>.json` = `{"begin": string, "end": string}` (`ko`: "첫 시작은 겨자씨 같은 한 알.", "끝은 창대하리라"), `<Captions lang />`, and composition `OpeningMaster` = `Opening` + `Captions`.

Per-cut numbers (cut-local frames; positions in pixels):

| Cut | Motion |
|---|---|
| 1 | All layers scale 0.909 → 1.0 over 120 frames (ease-out). `fog_a` drifts +120 px, `fog_b` −80 px. A dark blue overlay fades 35% → 0%. The window light toggles every 10 frames. Caption `begin` shows on frames 30–105. Last 8 frames: fade to black |
| 2 | Frames 0–9 black. `candle` lights at frame 10 (every 3); `glow` fades in over frames 10–30 and shows `desk`. `hand_quill` writes on frames 30–89 (every 4); `signature` is revealed left to right over frames 40–85; the hand leaves by frame 100. `hand_push` frames 0→2 over frames 100–135 slides the three coins 220 px toward the viewer; they glint (`sparkle`) at frames 125, 130, 135. Frames 138–149: a warm white overlay 0 → 100% |
| 3 | Pan over 150 frames: `sky` −80, `buildings` −240, `stalls` and `ground` −480. `cart` frame advances at frames 30, 60, 90, 120; `hero_load` every 4 |
| 4 | `portcullis` rises 300 px over frames 0–60. `luna_wave` every 5 from frame 30. `wall` scales 1 → 1.8 and `field` 0.909 → 1.0 over frames 60–180; `cart_back` scales 1 → 0.4. White overlay 0 → 100% over frames 160–180 |
| 5 | `ground_*` scrolls 16 px a frame, `trees_*` 8, `far_*` 2, `sky_*` 0. Seasons change at frames 52, 105, 157 by a soft wipe that travels with the tree layer. `hero_walk` and `wheel` every 3. `eyes` at frames 120–150. `snow` falls from frame 157; white overlay 0 → 100% over frames 195–210 |
| 6 | Frames 0–44: `city_buildings` tilts up 400 px. Frames 45–119: `counter`; `coin_fall` every 3, 12 coins staggered; `pile` stage at frames 60, 80, 100; 4 px shake at each stage; `scales` tips with the pile |
| 7 | Beats at frames 0, 52, 105, 157: handcart, 3 wagons (each 30 frames apart, rolling in from the left), workshop (rises 40 px with `smoke`), ship (slides in from the right). `hero_back` frame = beat index, with `sparkle` at each change. All layers scale 1.0 → 0.952. Frames 195–209: `ship` scales to cover the frame |
| 8 | Frames 0–74: `map` scales 1.0 → 0.769 (from its 2080 px width down to 1600); three `model_ship` slide 300 px outward from the middle continent and `routes` is revealed behind them. Frames 75–164: `hand_quill` enters from the lower right by frame 80 and writes on frames 85–150 (every 4), its tip moving from x 520 to x 1080 at y 700. Frames 165–209: the hand leaves by frame 175; hold |

- [ ] **Step 1: Write the failing tests.** `captions.test.ts`: every caption's box lies inside 1600×900, `from < to <= 1349`, and `end.revealUntil` is 1290, the frame the quill's tip reaches x 1080. `camera.test.ts`: for every cut N and every frame of it, every `x` and `y` of `cameraN(f)` is a whole number, and `cameraN` of the cut's last frame equals the end values in the table (pinned as literals).
- [ ] **Step 2: Run `npm test`.** Expected: FAIL.
- [ ] **Step 3: Implement `camera.ts`, then `CutN.tsx`, one cut per commit**, in the order the art arrives. A cut whose art is not in yet draws its sketch panel (Task 2) so `Opening` always renders.
- [ ] **Step 4: After each cut:** `npm test` passes; render the cut (`remotion render Opening out/cutN.mp4 --frames=<start>-<end>`) and send it to the user with the still for Task 4's gate.
- [ ] **Step 5: Commit** each cut by path.

### Task 6: Sound (music from Flow Music; effects from free assets)

**Files:**
- Create: `Tools/opening/public/audio/music.ogg`, `public/audio/sfx/*.wav`, `Tools/opening/src/Sound.tsx`
- Modify: `Tools/opening/src/Opening.tsx`

**Interfaces:**
- Produces: `<Sound />`, which places the music at frame 0 and each effect at its frame.

Effects and their frames (global): birds and wind 0; candle catching 130; quill scratch 150; coins sliding 220; coin clink 245, 250, 255; market 270; chains 420; wheels 600; low note 720; crowd 810; coin pour 855; percussion 930, 982, 1035, 1087; hammer 1035; ship's bell 1087; model ships sliding 1140; quill scratch 1225.

**Music brief.** The user pastes this into Flow Music, makes three or four takes and picks one. At 120 BPM a beat is 0.5 s (15 frames), so every cut start, a whole second, falls on a beat. Generators do not keep exact times, so the take is about 60 s and Claude cuts it to 45 s on beats. Mood takes can be made at once; the final fit waits for Task 2's gate, because cut lengths may still change.

```text
Instrumental only, no vocals. A cheerful medieval-fantasy merchant adventure theme for the opening of a pixel-art trading game. 120 BPM, 4/4, major key, hand-played acoustic folk ensemble, no electronic sounds, no modern drum kit.
Structure: (1) the first 8 seconds are almost silent, one solo lute playing a small, humble motif; (2) the warm main melody enters on flute and fiddle with light hand percussion; (3) a walking, travelling rhythm with tambourine and plucked strings; (4) a first bright peak with the full ensemble and small bells; (5) then it grows step by step, adding horns and drums, into a grand, hopeful finale that ends on one strong final chord with a short ringing tail.
The same small motif from the start returns, big and triumphant, at the end. Length about 60 seconds.
```

**Chosen music (user, 2026-12-24).** Source `D:/FES-promo/opening/music-source.wav` (59.2 s, 120 BPM, first downbeat at 1.96 s, 28 bars of 2 s, final chord on the downbeat of bar 28). The 45-second cut `D:/FES-promo/opening/music-45s.wav` is cut A; both stay outside git (over 5 MB). Recipe, to repeat if Task 2's gate changes cut lengths: silence until 3.0 s of video; the source's first downbeat at 3.0 s; source bars 14 to 20 (27.96–41.96 s) removed with a 30 ms equal-power crossfade that ends 30 ms before the downbeat, which puts the splice at 29.0 s of video; gain −2.5 dB; 0.5 s fade-out to end at 45.0 s. Measured: beats on the video's half-seconds (median offset +6 ms), the main melody enters at 9.0 s, the level steps up at 31.0 s, the final chord lands at 43.0 s (frame 1290), −16.4 LUFS, true peak −2.4 dBFS. `public/audio/music.ogg` is encoded from this cut. The take has no peak of its own at 27 s; the coin effects carry cut 6.

- [ ] **Step 1:** Place the music and the free effect files. No effect file goes in without a licence that allows commercial use in a game, and each is logged in `sfx/CREDITS.md` (file, source address, licence, credit line if one is required); the music's beats fall on the cut starts and the last beat, the final chord, on frame 1290 with the quill's last stroke. A piece that does not fit is cut to fit or sent back; the cut times do not move for the music.
- Tasks 1 and 2 left the music uncommitted and ignored: take `public/audio` out of `Tools/opening/.gitignore` when this task commits the audio.
- [ ] **Step 2: Level check.** Render, then `ffmpeg -i out/opening.webm -af ebur128 -f null -`. Expected: integrated loudness between −17 and −15 LUFS, true peak under −1 dBTP.
- [ ] **Step 3: Commit.**

### Task 7: Final renders and checks

**Files:**
- Create: `Tools/opening/scripts/check-output.mjs`
- Modify: `.gitattributes` (add `*.webm lfs` beside `*.mp4`), `Tools/opening/package.json` (scripts `render`, `render:master`)

**Interfaces:**
- Produces: `out/opening.webm` (composition `Opening`, 1600×900, VP9, Opus, no text) and `out/opening-master-<lang>.mp4` for `ko`, and for `en` once D5 gives the wording (composition `OpeningMaster`, 3200×1800, H.264, `--scale=2`).
- Produces: `node scripts/check-output.mjs out/opening.webm` prints `output ok` or one line per fault.

- [ ] **Step 1: Implement `check-output.mjs`** with ffprobe and ffmpeg: duration 45.0 s ± 0.05; 1600×900; 1350 video frames; one audio stream; `volumedetect` mean above −40 dB; file under 20 MB.
- [ ] **Step 2: Run** `npm run render && node scripts/check-output.mjs out/opening.webm && node scripts/play-check.mjs out/opening.webm`. Expected: `output ok`, then `played 45.0 s, audio decoded`.
- [ ] **Step 3: Run** `npm run render:master -- --lang=ko`; ffprobe shows 3200×1800 and 45.0 s, and a still of frame 1340 shows the line inside its box.
- [ ] **Step 4: Gate.** The user watches the final file. Codex reviews the project; the pre-push review reads the code.
- [ ] **Step 5: Commit** the scripts and `.gitattributes`; the two rendered files are handed over, not committed here (Task 8 places the WebM in the client).

### Task 8: Playing it in the client (Codex, after the client's M3 fit; D2 and D4 first)

The client changes at M3, so file and function names are read at that time; this task fixes the behaviour.

- The file ships as a local asset; the client's build copies it (today `Tools/v44/native/build.cjs` copies only PNG).
- At the first launch of a profile it plays once before the start menu, full window, letterboxed to 16:9.
- Any key or click skips to the held last frame and the start menu.
- With the motion setting off, it does not play: the last frame is shown as a still.
- The client draws the two lines from `captions.json` in the player's language: `begin` fades in and out; `end` is wiped in from the left in step with the quill and stays. A line too long for its box is scaled down to fit, never wrapped or cut.
- From 0:43.5 (frame 1305) the client overlays the title in the player's language in the top centre.
- Volume follows D2.
- [ ] **Check:** the client's Windows smoke script gains four cases: the video's `ended` fires and the start menu shows; a key press before the end shows the start menu at once; with motion off no `<video>` plays; in every release language both lines stay inside their boxes.

## Self-review notes

- Spec coverage: section 3 → Global Constraints; cuts 1 to 8 → Tasks 3 to 5; music (section 5) → Task 6; art amount (section 6) → Task 3's manifest; open items 1, 2 (section 7) → D5, D4; Luna's look (D3), the music and the effects (D1) are decided. D2 is new: the spec did not say what the default music level of 0 means for the opening.
- Not in this plan: a "watch the opening again" menu entry, subtitles, and a trailer cut; none was asked for.
