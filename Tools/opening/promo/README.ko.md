# 48초 영문 오프닝 겸 홍보 영상 · R5

Git LFS 파일을 먼저 내려받고 `Tools/opening`에서 실행합니다. Python과 NumPy, OpenCV, Pillow가 필요합니다. PATH에 libx264를 지원하는 FFmpeg와 ffprobe가 있어야 합니다. 저장소의 원화로 바로 출력할 수 있어 Blender와 이전 영상은 필요하지 않습니다.

```powershell
python -B promo/film.py
python -B blender/check_output.py out/FES-opening-48s-R5.mp4 --frames 2880 --size 1600x900 --max-mb 0
```

초당 60프레임인 1600×900 MP4가 `out/`에 생성됩니다. 같은 이름의 파일이 있으면 중단합니다. V44는 [게임 오프닝](../../v44/native/README.ko.md)에도 이 R5 파일을 사용합니다. 이전 45초 영상과 3200×1800 마스터의 출력 명령은 유지합니다.

## 장면 구성

- `art/`에 홍보판 전용 원화와 타이틀 시트를 담았습니다. 나머지 레이어와 글꼴, 음원은 기존 오프닝과 공유합니다. 타이틀은 2588프레임부터 나오며 시트 한 줄에 400×170 그림 16장이 들어갑니다.
- `gate.py`에서 수레가 멀어질 때도 루나 쪽에 구도를 고정합니다. 20~27초에는 계절이 바뀌어도 상인의 걸음과 화면 내 위치를 유지합니다. `film.verify()`에서 이 두 장면과 31초의 반짝임을 검사합니다.
- `quill.json`에 지도 위 손의 그림 번호와 왼쪽 위 좌표를 프레임별로 담았습니다. 첫 행은 마지막 장면의 150프레임에 해당합니다. 펜촉은 영문 문구의 획을 따라 움직입니다.

## 모바일 저용량판

같은 폴더에서 PowerShell로 실행합니다. 800×450으로 줄이면서 2,880프레임과 AAC 음원을 유지합니다.

```powershell
$video = @('-n', '-i', 'out/FES-opening-48s-R5.mp4', '-vf', 'scale=800:450:flags=area,setsar=1',
           '-c:v', 'libx264', '-preset', 'medium', '-threads', '6', '-profile:v', 'high',
           '-level:v', '3.2', '-pix_fmt', 'yuv420p', '-colorspace', 'bt709', '-color_trc', 'bt709',
           '-color_primaries', 'bt709', '-b:v', '1280k', '-maxrate', '2600k', '-bufsize', '3900k',
           '-g', '120', '-passlogfile', 'out/promo-rate')
ffmpeg @video -pass 1 -an -f null -
if ($LASTEXITCODE -eq 0) { ffmpeg @video -pass 2 -c:a copy -movflags +faststart out/FES-R5-mobile.mp4 }
```
