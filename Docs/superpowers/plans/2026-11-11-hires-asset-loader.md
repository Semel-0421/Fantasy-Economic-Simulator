# Plan 7E: High-resolution asset contract (4x files, smooth downscaling) — Implementation Plan

> **For agents:** Roles and rules: `AGENTS.md`, `Docs/superpowers/agent-rules.md`. Claude plans and reviews; Codex builds (one commit, `git commit -- <paths>`); Copilot gates before the push; the user approves the push. Korean copy: `2026-11-11-hires-asset-loader.ko.md`.

**Why (2026-11-11):** the user chose "pixel-look" art from a local image model instead of native pixel art (asset session, `Docs/superpowers/plans/2026-11-11-ui-assets.md`). Such art is delivered at 4x and shown downscaled. A Pixi 8.10.2 test at 24 px showed nearest scaling is jagged; linear with mipmaps is cleanest. The asset session will not deliver PNGs until this lands, so `check:assets` stays green.

**Goal:** the loader, map and UI accept 4x RGBA files with soft edges and draw them at the unchanged logical size, smoothly, at devicePixelRatio 1 and 2. Nothing changes while no asset is present (all current visuals are code-drawn fallbacks).

## Contract (adopted as requested)
| Asset | File size | Display size |
| --- | --- | --- |
| `goods/*.png` | 96x96 | 24x24 |
| `map/towns/*.png`, `map/caravans/*.png` | 128x128 | 32x32 |
| `map/markers/player.png` | 64x64 | 16x16 |
| `ui/frame.png` | 128x128, nine-slice border 16 px, transparent centre | border shown at 4 px |
| `map/terrain/*.png` (incl. road overlay) | 112x128 pointy-top hex, transparent outside | 28x32 |

All RGBA, soft anti-aliased edges allowed, no palette limit, each file < 200 KB. Audio is unchanged.

## Task 1 (Codex, gpt-6.1-sol, medium)
1. `web/src/assets/manifest.json` (and its type): each image entry gets `size` (file) and `display` (logical), e.g. `"size": "96x96", "display": "24x24"`. Update `web/public/assets/README.md`, `Docs/assets/art-list.md` (+ `.ko.md`) tables to the same numbers, only the size columns (the asset session owns the rest of those docs; coordinate through the Planner if more is needed).
2. `web/src/assets/loader.ts`: load images with `scaleMode: 'linear'`, `autoGenerateMipmaps: true`, mipmap filter linear (Pixi 8 `TextureSource` options); drop the forced `'nearest'`. Every user of a texture draws at the manifest `display` size (`sprite.width/height`), never the file size: town and caravan sprites, the player marker, terrain sprites baked into the map texture (`hex_draw.ts`; the bake already renders at up to 2x, so 4x files give enough detail).
3. Goods icons (DOM): show the image at 24x24 CSS px on the parchment chip (`#E4D4AE` token), never on the dark frame colour; `image-rendering: auto` for these images.
4. `ui/frame.png`: CSS `border-image` with `slice: 16` and `border-width: 4px` (so the 16 px source border is shown at 4 px), `image-rendering: auto`.
5. `web/scripts/check-assets.mjs` + `scripts/lib/png.mjs`: validate the new file sizes from the manifest; for these PNGs allow semi-transparent edge pixels (soft edges), keep the RGBA, size cap and terrain transparency-outside-hex checks. Update the script's positive/negative fixtures.
6. Tests: loader uses linear + mipmaps; sprites are sized to `display`; check-assets accepts a 96x96 soft-edged fixture and rejects a wrong size; a production test with generated 4x fixture assets renders at DPR 1 and DPR 2 without errors and with sprites at logical size (screenshot both to `web/test-results/hires/`).
7. Gates in `web/`: lint, typecheck, test, build, smoke, test:ui. English and every language unchanged with no assets present. **Commit.**

## Review Focus
- Any sprite drawn at file size (4x too large) or blurry from linear scaling without mipmaps.
- Frame border width wrong (16 px instead of 4 px on screen).
- Asset check too lenient (wrong size passes) or rejecting valid soft-edged files.
- A visual change while no asset is present.
