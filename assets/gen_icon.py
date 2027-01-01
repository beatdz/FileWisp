"""Draws assets/app.ico and docs/icon.png. Needs Pillow: python assets/gen_icon.py"""
import math
import os
from PIL import Image, ImageChops, ImageDraw

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
TOP, BOTTOM = (92, 140, 255), (52, 88, 232)


def icon(size):
    n = size * (8 if size < 128 else 4)
    small = size <= 24
    im = Image.new("RGBA", (n, n))
    d = ImageDraw.Draw(im)
    for y in range(n):
        k = y / n
        d.line((0, y, n, y), fill=tuple(round(a + (b - a) * k) for a, b in zip(TOP, BOTTOM)) + (255,))
    mask = Image.new("L", (n, n))
    pad = 0 if small else n * 0.03
    ImageDraw.Draw(mask).rounded_rectangle((pad, pad, n - 1 - pad, n - 1 - pad), n * 0.24, fill=255)

    # The magnifier: a ring and a handle with round ends.
    cx, cy, r = n * 0.44, n * 0.43, n * (0.255 if small else 0.235)
    t = n * (0.105 if small else 0.072)
    a = math.radians(45)
    p = [(cx + math.cos(a) * k * n, cy + math.sin(a) * k * n) for k in (0.27, 0.475)]
    white = (255, 255, 255, 255)
    d.line(p, fill=white, width=round(t * 1.35))
    for x, y in p:
        q = t * 0.675
        d.ellipse((x - q, y - q, x + q, y + q), fill=white)
    d.ellipse((cx - r - t / 2, cy - r - t / 2, cx + r + t / 2, cy + r + t / 2), fill=white)
    d.ellipse((cx - r + t / 2, cy - r + t / 2, cx + r - t / 2, cy + r - t / 2), fill=tuple((a * 3 + b) // 4 for a, b in zip(BOTTOM, TOP)) + (255,))
    if size >= 64:
        # The wisp: two drops of light, one chasing the other.
        for turn, big in ((0, 1.0), (math.pi, 0.72)):
            for i in range(160):
                k = i / 159
                ang, rad = turn + 0.5 + k * 2.3, r * 0.44
                q = n * 0.034 * big * math.sin(math.pi * min(1, k * 0.55 + 0.45)) * (0.25 + 0.75 * k)
                x, y = cx + math.cos(ang) * rad, cy + math.sin(ang) * rad
                d.ellipse((x - q, y - q, x + q, y + q), fill=white)
    im.putalpha(ImageChops.multiply(im.getchannel("A"), mask))
    return im.resize((size, size), Image.LANCZOS)


if __name__ == "__main__":
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    v = [icon(s) for s in sizes]
    v[-1].save(os.path.join(ROOT, "assets", "app.ico"), sizes=[(s, s) for s in sizes], append_images=v[:-1])
    os.makedirs(os.path.join(ROOT, "docs"), exist_ok=True)
    v[-1].save(os.path.join(ROOT, "docs", "icon.png"))
