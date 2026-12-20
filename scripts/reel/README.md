# Sekans in 21 seconds

[Watch the reel](../../docs/media/sekans.mp4) · 1080 × 1350 · 60 fps · stereo

The [reference post](https://x.com/0xCarrera/status/2134327983762440643) pairs a sequence of animated objects with numbered captions. This version follows one review through six actions and a closing shot. The player, code example and robot are illustrations. The renderer uses no downloaded footage or music.

## Render on macOS

Use a Metal-capable Mac with Xcode command line tools, Python 3.9 or newer, and the standard macOS fonts. The renderer prefers SF Pro Display when it is installed in your user fonts and falls back to Helvetica Neue. Run these commands from the repository root.

```sh
python3 -m venv /tmp/sekans-reel
/tmp/sekans-reel/bin/python -m pip install numpy Pillow imageio-ffmpeg
/tmp/sekans-reel/bin/python scripts/reel/make.py
```

The default render replaces `docs/media/sekans.mp4`. Set `FFMPEG` to select a specific executable. Otherwise the script looks on PATH and then uses imageio-ffmpeg.

```sh
# Review just the pin shot with sound
/tmp/sekans-reel/bin/python scripts/reel/make.py --start 6 --end 9 --width 640 --samples 2 --out /tmp/pin.mp4

# Save two PNG frames to an existing directory
/tmp/sekans-reel/bin/python scripts/reel/make.py --stills 7.5 13.2 --out /tmp
```

## Edit the reel

- [art.py](art.py) draws the album art, decals and captions. Edit `CHAPTERS` to change the colors and copy.
- [scene.py](scene.py) builds each shot from the absolute time in seconds. Shots start at 0, 3, 6, 9, 12, 15 and 18 seconds.
- [studio.metal](studio.metal) renders the geometry, lights, shadows and floor reflections. [render.mm](render.mm) submits the frames to the GPU.
- [music.py](music.py) synthesizes the score and effects at 48 kHz. Each three-second shot spans six beats at 120 BPM.
- [make.py](make.py) builds the local renderer and pipes the frames to FFmpeg.

