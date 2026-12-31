# English opening and promotional film · R5

The 48-second film runs at 60 fps. From `Tools/opening`, use Python with NumPy, OpenCV and Pillow, plus FFmpeg with libx264 and ffprobe on PATH. Fetch the Git LFS files first. The cels are ready to use. Blender and an earlier video export are optional.

```powershell
python -B promo/film.py
python -B blender/check_output.py out/FES-opening-48s-R5.mp4 --frames 2880 --size 1600x900 --max-mb 0
```

The render writes a new 1600×900 MP4 in `out/` and refuses to overwrite it. V44 uses this R5 file for its [in-game opening](../../v44/native/README.md). The earlier 45-second film and 3200×1800 master retain their own export commands.

## Animation

- `art/` supplies the replacement cels and the title sheet. Other layers, fonts and sound cues come from the opening. The title sheet has 16 cells per row, each 400×170, starting at frame 2588.
- `gate.py` holds the gate on Luna as the cart recedes. At 20–27 seconds the walker keeps the same stride and screen position as the seasons pass. `film.verify()` checks these shots and the glint at 31 seconds.
- `quill.json` pairs each frame of the map hand with its cel number and top-left coordinates. The first row belongs to frame 150 of the last cut. The writing follows the English words.

## Mobile copy

Use PowerShell in the same directory. The 800×450 copy keeps all 2,880 frames and copies the AAC stream.

```powershell
$video = @('-n', '-i', 'out/FES-opening-48s-R5.mp4', '-vf', 'scale=800:450:flags=area,setsar=1',
           '-c:v', 'libx264', '-preset', 'medium', '-threads', '6', '-profile:v', 'high',
           '-level:v', '3.2', '-pix_fmt', 'yuv420p', '-colorspace', 'bt709', '-color_trc', 'bt709',
           '-color_primaries', 'bt709', '-b:v', '1280k', '-maxrate', '2600k', '-bufsize', '3900k',
           '-g', '120', '-passlogfile', 'out/promo-rate')
ffmpeg @video -pass 1 -an -f null -
if ($LASTEXITCODE -eq 0) { ffmpeg @video -pass 2 -c:a copy -movflags +faststart out/FES-R5-mobile.mp4 }
```
