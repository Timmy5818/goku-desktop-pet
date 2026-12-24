#!/usr/bin/env python3
"""透明影片（ProRes 4444 .mov）→ 動態 WebP，給程式內嵌。需要 ffmpeg 與 pillow。
用法：make_clips.py <放 goku-*.mov 的資料夾>"""
import subprocess, sys
from pathlib import Path
from PIL import Image
OUT = Path(__file__).resolve().parent.parent / "packs/goku/clips"
FPS = {"idle": 14, "waiting": 14, "happy": 16, "sleeping": 10, "working": 16}
S = 800
for st, fps in FPS.items():
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(Path(sys.argv[1]) / f"goku-{st}.mov"),
                          "-vf", "format=rgba", "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
    n = S * S * 4
    fs = [Image.frombytes("RGBA", (S, S), raw[i:i + n]) for i in range(0, len(raw), n)]
    out = OUT / f"{st}.webp"
    # 一定要用無損：有損 WebP 就算品質 100，顏色邊緣也會跟原片不同（實測 PSNR 只有 38 dB）
    fs[0].save(out, save_all=True, append_images=fs[1:], duration=round(1000 / fps), loop=0,
               lossless=True, quality=100, method=6, minimize_size=True)
    im = Image.open(out); assert im.n_frames == len(fs)
    for i, f in enumerate(fs):           # 逐格核對：看得見的像素必須完全相同
        im.seek(i); g = im.convert("RGBA")
        assert g.convert("RGBa").tobytes() == f.convert("RGBa").tobytes(), f"{st} 第 {i} 格與原片不同"
    print(out.name, len(fs), "格", out.stat().st_size // 1024, "KB", flush=True)
