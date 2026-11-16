# Asset style guide

Approved by the user on 2026-11-16 from the style sample (ui-assets plan, Task 3). Plan: `Docs/superpowers/plans/2026-11-11-ui-assets.md`. What to draw: `Docs/assets/asset-worklist.md`.

## Look

"Pixel-look" game icons, not true pixel art: chunky simple shapes, a bold dark outline, flat two-tone shading, a limited earthy palette, one object, front view. Files are 4x the display size and are shown downscaled with linear filtering and mipmaps (Plan 7E), so edges are soft.

## Tool

FLUX.2 klein 4B (Apache 2.0) with the `qwen_3_4b_fp4_flux2` text encoder and `flux2-vae`, in a local ComfyUI 0.41.0; 4 steps, euler, CFG 1, 768x768, six seeds per asset. No other image tool is used. The rules file and scripts live outside the repo in `D:\AI\pixelgen` (`rules.json`, `rules.py`, `gen.py`, `post.py`, `post2.py`, `sample.py`).

## Prompt

Positive prompt = `pixel art sprite, <subject>, <style list>, <background>, 16-bit retro game asset`, then every negative as a "no …" clause (klein ignores a negative prompt at CFG 1).

- **Style (every icon):** single centered object; simple chunky shapes; bold dark outline; flat two-tone shading; limited earthy colour palette; game inventory icon; front view.
- **Background:** isolated on a plain flat solid magenta background (removed in post-processing).
- **Negatives (every icon):** text, letters, watermark, drop shadow, ground, floor, multiple objects, sprite sheet, frame, border, photo, 3d render, gradient background.
- **Per family** (`rules.json` → `families`):
  - goods and facility icons: "readable at 24 pixels", "large clear silhouette"; facilities add "one small building", "its product shown as a sign above the door", no people, landscape or isometric view.
  - towns: "map symbol"; no isometric or top-down view.
  - caravans: "side view facing right"; no people or horses.
  - event icons, badges, grades, heraldry parts, loading art: see `rules.json`; drafted, not yet sampled.
- **Per asset:** subject lines and extra negatives in `rules.json` → `items` win over the family.

## Post-processing

1. Background cut: flood fill from the border by colour and hue (also removes vignettes and soft shadows). Enclosed magenta becomes transparent when small and parchment when large.
2. `node web/scripts/pixel-fit.mjs <cut.png> <asset-id> --hires --fill <f> [--area <a>] --rim <px>`:
   - goods and facilities: fit by visible area (0.72 and 0.75), long side capped at 0.95, no rim;
   - towns: fit by long side, village 0.8, city 0.8, region 0.85, nation and continent 0.9, 4 px light rim;
   - caravans 0.85 and player marker 0.9, 4 px rim.

## Display rules

- Goods, facility and event icons always sit on the parchment chip (`#E4D4AE`), never directly on the dark frame (`#2B2118`).
- Map symbols carry a 4 px (1 logical px) light rim (`#F3E9D2`) so the dark outline survives on dark and green ground.
- Town level is shown by shape first (huts, walled town, market tents, shield with tower, compass rose), size second.
- Iron and other metal items are medium gray with light highlights, never black.
- Colours stay muted; a saturated outlier (bright yellow cheese) is regenerated.

## Approved style sample (2026-11-16)

`town-village` #2, `town-city` #1, `town-region` round 3 #2, `town-nation` #2, `town-continent` #4, `caravan-cart` #3, `caravan-boat` #3, `player-marker` #3; goods `malt` round 3 #1, `bread` #1, `cheese` round 2 #0, `cookware` round 2 #0, `salt_fish` round 2 #1, `cart` round 2 #0. Fitted files: `D:\AI\pixelgen\sample\`; sheets `sheets/style-sample.png` and `sheets/style-sample-in-context.png`. They are delivered to `web/public/assets/` only after Plan 7E is committed.

## Rejected, and why

| Rejected | Why | Now |
|---|---|---|
| SpriteCook | the user dropped the tool award; unlimited local generation instead | klein 4B, local |
| SDXL + pixel-art-xl + LCM | wrong subjects, no clean backdrop | not used |
| klein pixel-art LoRA | no gain over plain klein | not used |
| native 12-colour pixel art | too little detail at 24 px | 4x hi-res, soft edges |
| generated UI frame | empty or hairline borders | drawn by `web/scripts/draw-frame.mjs` |
| isometric region symbol | the only isometric view; long flat strip | front-view tent cluster |
| bowls, sacks and sheaves for several goods | same silhouette at 24 px | one distinct shape per good |
| dark iron | vanishes at 24 px and on the dark frame | medium gray with highlights |
| fit by long side for goods | flat and thin goods look smaller | fit by visible area |

## Known limits

- The village is still the smallest town symbol (two wide huts); level reads by shape.
- Thin goods (the hanging fish) stay small because the long-side cap wins over the area fit.
- The nation symbol is a shield; noble-house heraldry shields must carry no building so the two are not confused.
- Every new finding goes into `rules.json` → `findings` and into a rule before the next round.
