# Game data

`free/` holds the free-mode CSVs (the world the player starts in, copied from Unity's `Assets/StreamingAssets/Data`); `fullscale/` holds the full-scale world's CSVs that scenarios and the turn bench play on; `scenarios/` holds the teaching scenarios (see its README). Unity's copy under `Assets/StreamingAssets/Data` is frozen: nothing reads it any more, so edit only the files here. `web/public/data/` is generated from these folders by `web/scripts/prepare.mjs` and is git-ignored.
