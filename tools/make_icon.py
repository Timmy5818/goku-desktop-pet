#!/usr/bin/env python3
"""畫筋斗雲，產生全部圖示：程式圖示、選單列小圖、Flutter 設定視窗的圖示。

只需要 pillow。icns 直接寫檔案格式，所以 Windows 也能跑，不必 macOS 的 iconutil。
形狀全部是整數座標、4 倍超取樣後縮小，重跑結果完全一樣。
"""
import io, struct, sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

S, K = 1024, 4
W = S * K
PAD, N = 100, 4.6                               # 1024 畫布裡圖形佔 824；n=4.6 的超橢圓

SKY_T, SKY_B = (108, 178, 244), (28, 88, 186)
GOLD_T, GOLD_B = (255, 233, 158), (240, 168, 44)

LOBES = [(392, 566, 96), (486, 486, 132), (616, 512, 112), (690, 580, 88)]
FOOT = [(356, 612, 74), (486, 628, 84), (622, 622, 78)]
BASE = (338, 566, 700, 648)


def vgrad(top, bot):
    g = Image.new("RGB", (1, W))
    for y in range(W):
        f = y / (W - 1)
        g.putpixel((0, y), tuple(round(a + (b - a) * f) for a, b in zip(top, bot)))
    return g.resize((W, W), Image.BILINEAR)


def squircle(inset=0.0):
    """連續曲率超橢圓：|x/a|^n + |y/a|^n = 1，逐列解出半寬"""
    a = (S / 2 - PAD - inset) * K
    cx = cy = W / 2
    m = Image.new("L", (W, W), 0)
    d = ImageDraw.Draw(m)
    for py in range(W):
        t = abs((py + 0.5 - cy) / a)
        if t >= 1.0:
            continue
        hw = a * (1.0 - t ** N) ** (1.0 / N)
        d.line((cx - hw, py, cx + hw, py), fill=255)
    return m


def cloudmask(dy=0):
    m = Image.new("L", (W, W), 0)
    d = ImageDraw.Draw(m)
    for x, y, r in LOBES + FOOT:
        x, y, r = x * K, (y + dy) * K, r * K
        d.ellipse((x - r, y - r, x + r, y + r), fill=255)
    a, b, c, e = BASE
    d.rounded_rectangle((a * K, (b + dy) * K, c * K, (e + dy) * K), 40 * K, fill=255)
    return m


def radial(cx, cy, r):
    m = Image.new("L", (W, W), 0)
    d = ImageDraw.Draw(m)
    steps = 160
    for i in range(steps, 0, -1):
        rr = r * K * i / steps
        d.ellipse((cx * K - rr, cy * K - rr, cx * K + rr, cy * K + rr),
                  fill=round(255 * (1 - i / steps) ** 2))
    return m.filter(ImageFilter.GaussianBlur(6 * K))


def build():
    sq, cloud = squircle(), cloudmask()
    tile = Image.new("RGBA", (W, W))
    tile.paste(vgrad(SKY_T, SKY_B), (0, 0))
    tile.paste(Image.new("RGBA", (W, W), (190, 226, 255, 255)), (0, 0),
               radial(512, 540, 330).point(lambda v: v * 78 // 255))
    tile.paste(Image.new("RGBA", (W, W), (10, 44, 112, 255)), (0, 0),
               radial(512, 512, 760).point(lambda v: (255 - v) * 62 // 255))

    csh = Image.new("RGBA", (W, W), (10, 46, 104, 0))
    csh.putalpha(cloud.filter(ImageFilter.GaussianBlur(15 * K)).point(lambda v: v * 104 // 255))
    tile = Image.alpha_composite(
        tile, csh.transform((W, W), Image.AFFINE, (1, 0, 0, 0, 1, -20 * K), Image.BILINEAR))

    tile.paste(vgrad(GOLD_T, GOLD_B), (0, 0), cloud)
    rim = Image.composite(cloud.point(lambda v: 255 - v), Image.new("L", (W, W), 0), cloudmask(dy=13))
    tile.paste(Image.new("RGBA", (W, W), (255, 252, 226, 255)), (0, 0), rim.point(lambda v: v * 180 // 255))

    ring = Image.composite(sq.point(lambda v: 255 - v), Image.new("L", (W, W), 0), squircle(inset=-3.5))
    fade = Image.linear_gradient("L").resize((W, W)).point(lambda v: max(0, 255 - v * 3))
    tile.paste(Image.new("RGBA", (W, W), (255, 255, 255, 255)), (0, 0),
               Image.composite(fade, Image.new("L", (W, W), 0), ring).point(lambda v: v * 165 // 255))

    art = Image.new("RGBA", (W, W))
    art.paste(tile, (0, 0), sq)
    osh = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    osh.putalpha(sq.filter(ImageFilter.GaussianBlur(12 * K)).point(lambda v: v * 78 // 255))
    osh = osh.transform((W, W), Image.AFFINE, (1, 0, 0, 0, 1, -10 * K), Image.BILINEAR)

    icon = Image.alpha_composite(osh, art).resize((S, S), Image.LANCZOS)

    tray = Image.new("RGBA", (W, W))
    tray.paste(vgrad(GOLD_T, GOLD_B), (0, 0), cloud)
    tray = tray.crop(tray.getbbox())
    return icon, tray


def write_icns(img, path):
    """ICNS 容器：'icns' + 總長 + 一串 (型別, 長度, PNG)。macOS 10.7 之後認得內嵌 PNG，
    所以不需要 iconutil。"""
    kinds = [(b"ic07", 128), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024),
             (b"ic11", 32), (b"ic12", 64), (b"ic13", 256), (b"ic14", 512)]
    chunks = b""
    for tag, n in kinds:
        buf = io.BytesIO()
        img.resize((n, n), Image.LANCZOS).save(buf, "PNG", optimize=True)
        b = buf.getvalue()
        chunks += tag + struct.pack(">I", len(b) + 8) + b
    path.write_bytes(b"icns" + struct.pack(">I", len(chunks) + 8) + chunks)


if __name__ == "__main__":
    R = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent
    A = R / "assets"
    icon, tray = build()

    icon.save(A / "icon.png")
    icon.save(A / "icon.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
    write_icns(icon, A / "icon.icns")
    icon.resize((256, 256), Image.LANCZOS).save(A / "ui" / "icon.png")
    tray.resize((64, 64), Image.LANCZOS).save(A / "tray.webp", lossless=True)

    icon.resize((256, 256), Image.LANCZOS).save(R / "app" / "assets" / "icon.png")
    ap = R / "app" / "macos" / "Runner" / "Assets.xcassets" / "AppIcon.appiconset"
    for n in (16, 32, 64, 128, 256, 512, 1024):
        icon.resize((n, n), Image.LANCZOS).save(ap / f"app_icon_{n}.png")
    icon.save(R / "app" / "windows" / "runner" / "resources" / "app_icon.ico",
              sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
    print("圖示全部產生完畢")
