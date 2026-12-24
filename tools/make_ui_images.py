#!/usr/bin/env python3
"""設定視窗用的小圖：靜態縮圖（角色卡）與小尺寸預覽動畫。桌面上的人物仍用 packs/goku/clips 的無損原檔。需要 pillow。"""
from pathlib import Path
from PIL import Image
A = Path(__file__).resolve().parent.parent/"assets"; O = A/"ui"; O.mkdir(exist_ok=True)
SHOW = {"happy": 17, "waiting": 20}      # 縮圖用哪一格：挑看得出是什麼狀態的
small = lambda im, n: im.convert("RGBA").convert("RGBa").resize((n, n), Image.LANCZOS).convert("RGBA")
for f in sorted((A/"clips").glob("*.webp")):
    im = Image.open(f); fs = []
    for i in range(im.n_frames):
        im.seek(i); im.load(); d = im.info["duration"]; fs.append(small(im, 424))
        if i == SHOW.get(f.stem, 0): small(im, 160).save(O/f"{f.stem}-thumb.webp", lossless=True)
    fs[0].save(O/f"{f.stem}.webp", save_all=True, append_images=fs[1:], duration=d, loop=0, quality=88, method=4)
im = Image.open(A/"icon.png"); im.resize((256, 256), Image.LANCZOS).save(O/"icon.png", optimize=True)
