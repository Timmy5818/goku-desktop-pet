#!/usr/bin/env python3
"""用悟空的頭做程式圖示（icon.png / icon.ico / icon.icns）和選單列小圖。需要 pillow；icns 要在 macOS 上做。"""
import subprocess, tempfile
from pathlib import Path
from PIL import Image, ImageDraw
R = Path(__file__).resolve().parent.parent; A = R/"assets"
im = Image.open(A/"clips/idle.webp").convert("RGBA")
a = im.getchannel("A").point(lambda v: max(0, min(255, (v-160)*255//95)))      # 去掉影子
clean = Image.new("RGBA", im.size); clean.paste(im, (0, 0), a)
head = clean.crop((190, 150, 610, 477)); head = head.crop(head.getbbox())
S = 1024; icon = Image.new("RGBA", (S, S)); m = Image.new("L", (S, S))
ImageDraw.Draw(m).rounded_rectangle((90, 90, 934, 934), 190, fill=255)
bg = Image.new("RGBA", (S, S))
for y in range(S):
    t = y / S; ImageDraw.Draw(bg).line((0, y, S, y), fill=(255, int(205 - 75*t), int(70 - 50*t), 255))
icon.paste(bg, (0, 0), m)
w = 760; h = head.resize((w, round(head.height*w/head.width)), Image.LANCZOS)
icon.alpha_composite(h, ((S-w)//2, (S-h.height)//2 + 10)); icon.save(A/"icon.png")
icon.save(A/"icon.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
t = Image.new("RGBA", (head.width, head.width)); t.paste(head, (0, (head.width-head.height)//2))
t.resize((64, 64), Image.LANCZOS).save(A/"tray.webp", lossless=True)
with tempfile.TemporaryDirectory() as d:
    d = Path(d)/"i.iconset"; d.mkdir()
    for n in (16, 32, 128, 256, 512):
        icon.resize((n, n), Image.LANCZOS).save(d/f"icon_{n}x{n}.png"); icon.resize((2*n, 2*n), Image.LANCZOS).save(d/f"icon_{n}x{n}@2x.png")
    subprocess.run(["iconutil", "-c", "icns", str(d), "-o", str(A/"icon.icns")], check=True)
