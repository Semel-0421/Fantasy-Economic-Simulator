# UI Asset Inventory (2026-12-15)

Scope: read-only inventory of the current checkout at `D:/Fantasy Economic Simulator`. File counts come from `web/src/assets/manifest.json` compared with `web/public/assets/`; dimensions were read from PNG headers. No files outside this repository were validated.

## Summary

- Manifest: 231 entries; 151 referenced files exist and 80 are missing. All present PNG files with declared dimensions match; no dimension mismatches were found.
- Present web asset image files: 151 (150 PNG + 1 WebP), grouped by folder: `badges/` 4, `facilities/` 53, `goods/` 53, `grades/` 3, `heraldry/charges/` 12, `heraldry/shields/` 4, `history/` 4, `map/caravans/` 2, `map/markers/` 1, `map/terrain/` 8, `map/towns/` 5, `ui/` 2. The two UI files include `ui/loading_key.webp`. A separate fixture set exists under `web/tests/fixtures/` and is not production content.
- Unity `Assets/`: no PNG, JPG, JPEG or WebP art files. It contains code and project settings; the web assets are not thereby proven loaded into Unity.

## Manifest coverage and file paths

The manifest is `web/src/assets/manifest.json`; runtime asset loader source is under `web/src/assets/`. Its `path`, `size`, and `display` values describe the intended web files and display sizes. Comparison found 151/231 paths present. All present PNG headers agree with manifest `size`; this does not verify visual quality, runtime loading, or WebP dimensions.

Current content groups and representative exact paths:

- Goods: `web/public/assets/goods/*.png` (53 present; manifest has 99 goods icons). Example: `web/public/assets/goods/grain.png`.
- Facilities: `web/public/assets/facilities/*.png` (53 present).
- Map: `web/public/assets/map/terrain/*.png` (8), `towns/*.png` (5), `caravans/*.png` (2), `markers/*.png` (1).
- Interface and history: `web/public/assets/ui/frame.png`, `web/public/assets/ui/loading_key.webp`, `web/public/assets/history/*.png` (4).
- Heraldry, grades, badges: `web/public/assets/heraldry/charges/*.png` (12), `heraldry/shields/*.png` (4), `grades/*.png` (3), `badges/*` (4).

The loader manifest is a contract, not proof every entry loads in every screen. `web/public/assets/present.json` and `web/public/assets/README.md` are additional inventory/contract files; consult them for the project’s intended publication workflow.

## Mockups and concepts

- Pixel UI menu mockups: `.superpowers/mockups/tile-ui/` (`index.html`, `menu.html`, and PNG screens including `menu-home.png`, `menu-new-game.png`, `menu-saves.png`, `menu-settings.png`, `menu-mobile.png`, `menu-mobile-choices.png`). These are design mockups, not game asset packs.
- Windows scene trade validation: `.superpowers/mockups/windows-scene/trade-ux-validation.ko.md`.
- Existing merchant UI concept: `Docs/GDD/07_Merchant_UI_Concept.ko.md` (wireframes and interaction intent).
- Pixel UI references: `Docs/superpowers/research/2026-12-14-pixel-ui-references.ko.md` and `...-references.md`; UX research: `.../2026-12-14-pixel-ui-ux-research.ko.md` and English companion.

The reference note says images were not downloaded or used as model input and should not be copied. Screenshots were not inspected during this inventory; some pages are marked unverified. Lospec license details were not recorded. Treat these links as inspiration pointers, not cleared source assets.

## Art versus high-resolution assets

The project asset log is `Docs/assets/asset-log.md`; specifications and planned work are in `Docs/assets/asset-worklist.md`, `Docs/assets/style-guide.md`, and `Docs/superpowers/plans/2026-11-11-hires-asset-loader.md`. The worklist documents the 4x target contract (goods 96x96 / display 24x24; towns and caravans 128x128 / display 32x32; player 64x64 / display 16x16; frame 128x128; terrain 112x128 / display 28x32). These declared source dimensions are not the on-screen display dimensions. The manifest comparison confirms dimensions only for files actually present.

Some art is generated or edited and logged in `Docs/assets/asset-log.md`, with evidence paths such as `Docs/assets/evidence/...`; entries include tool/model, prompts, edits, date and hashes. A log entry is provenance evidence, not by itself a third-party license grant. No complete legal audit of every external tool/model or source is made here.

## Reuse gaps and limits

- 80 manifest paths are absent, so mockup imagery cannot be assumed to fill those slots. The exact missing paths are recoverable by comparing the manifest `path` fields with `web/public/assets/`.
- `Assets/` contains no bitmap art; Unity loading/reuse is therefore unverified and would need a separate integration path.
- Mockups can guide layout and interaction. Their embedded imagery, if any, was not individually provenance-reviewed for reuse.
- D: external folders and downloads were not inspected. No license evidence for those sources is established by this report.
- Read-only inventory only; no builds, tests, or runtime checks were run.
## Scene reference captures

Additional exact scene references in this checkout: `.superpowers/mockups/tile-ui/tile-ui-harbor.png`; `.superpowers/mockups/windows-desktop/proof-plan2-final-full/` (5 files); and `web/test-results/harbor-pilot/` (6 files). These are mockup/proof captures, not source art assets. This inventory records their presence only; it does not establish that their embedded artwork is cleared for reuse.
## Town art and reuse decisions

- `.superpowers/mockups/windows-scene/handover.md` (§ Pixel-art revision, Six category backgrounds, Replacement pixel-art review) identifies the local WPF town. Compare `Art/market-scene.png` with the ImageGen edit `Art/market-scene-pixel.png`. `Art-v2/` has seven PNG files covering the scene, stall, cart, gate, guild, finance and ledger. The 1672×941 images were review candidates on 5 December. `proof-final/town-scene.png` shows the interaction setting. `proof-trade/` contains 17 captures. Reuse as interaction references pending provenance and scale review.
- `Docs/superpowers/mockups/` contains the 12-14 market-day comparison, order, queued and receipt states at three sizes. On 12-15, world-map-review/index.html shows A/B, hex-tiles/comparison.png compares two sets of SVG and 1x/4x exports, and antigravity contains alternative HTML. A small raster export alone cannot prove hand-pixelled art. See the document index for all 92 files.
- `web/src/assets/loader.ts` uses linear filtering and mipmaps. Treat 4x art as downsampled. The opening summary of `Docs/assets/asset-log.md` covers 14 samples and eight tiles. Its Delivered table records 151 entries, 150 citing FLUX.2 and one code-drawn frame (`ui-frame`). It does not establish native pixel authorship of the full set. Check the frame, button, tab, table and tooltip states against `web/src/ui/` CSS before commissioning sprites. No separate portrait, NPC, river, border or animation sheet category occurs in this manifest. The road overlay and coast are separate files. Verify geometry and CSS before treating absence as a production order.
- `web/src/ui/fonts.css` excludes digits from Pixelify Sans. Check fallback numerals and Korean glyph coverage together. `web/public/licenses/` holds Atkinson Hyperlegible, Galmuri, Pixelify Sans and Pixi notices. Preserve these notices and verify distributed versions. Per-file commercial clearance is unconfirmed. The reference register and Chroma disclosure log alone cannot settle that question.

## Missing paths by directory

Relative to `web/public/assets/`. These are manifest gaps. Later eras may be intentionally deferred.

- `goods/` (46) `aether_cell.png`, `aether_conduit.png`, `aether_dynamo.png`, `aether_engine.png`, `aether_fuel.png`, `aether_lamp.png`, `aether_stone.png`, `aether_stove.png`, `alchemic_cement.png`, `alchemic_reagent.png`, `argen_fittings.png`, `books.png`, `canned_food.png`, `copper.png`, `dravine_filament.png`, `elowen_elixir.png`, `fine_clothes.png`, `gear_cycle.png`, `glass.png`, `glassware.png`, `herald_sheet.png`, `keshite_bearings.png`, `mana_wire.png`, `mill_gear.png`, `millstone.png`, `mirel_tea.png`, `mirrors.png`, `mythar_alloy.png`, `paper.png`, `pastries.png`, `precision_runetools.png`, `resonance_horn.png`, `rune_clock.png`, `rune_cutlery.png`, `rune_frame.png`, `rune_gears.png`, `rune_lathe.png`, `rune_steel.png`, `saffra_perfume.png`, `soap.png`, `spirits.png`, `stitching_engine.png`, `sunseed_oil.png`, `trade_crate.png`, `vigor_tonic.png`, `wagon.png`

- `facilities/` (28) `aether_mine.png`, `aether_refinery.png`, `apothecary.png`, `artifice_works.png`, `cannery.png`, `cell_works.png`, `cement_kiln.png`, `clockmaker.png`, `copper_smelter.png`, `elixir_house.png`, `engine_works.png`, `filament_works.png`, `gear_foundry.png`, `glassblower.png`, `glassworks.png`, `heavy_works.png`, `lampworks.png`, `lapidary.png`, `lathe_works.png`, `mythar_forge.png`, `oil_press.png`, `paper_mill.png`, `perfumery.png`, `printing_house.png`, `reagent_works.png`, `steelworks.png`, `tea_house.png`, `wire_works.png`

- `audio/` (6) `music/game_loop.ogg`, `music/menu_loop.ogg`, `sfx/button.ogg`, `sfx/coin.ogg`, `sfx/event_alert.ogg`, `sfx/results_fanfare.ogg`
