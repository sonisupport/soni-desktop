"""Draw the Soni Desktop icon in every size the app needs, into brand/icons/<path in the source>."""
import os

from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, 'icons')
RED = (0xa8, 0x0c, 0x0c, 255)
WHITE = (255, 255, 255, 255)
SS = 16  # drawn 16 times larger, then scaled down

SVG = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
       '<rect width="64" height="64" fill="#a80c0c"/>'
       '<rect x="11" y="14" width="42" height="28" fill="none" stroke="#fff" stroke-width="4"/>'
       '<path d="M32 42v9M21 52h22" fill="none" stroke="#fff" stroke-width="4"/>'
       '<path d="M27 21v14l4-3 3 5" fill="none" stroke="#fff" stroke-width="3"/></svg>\n')


def draw(size, back, ink, pad=0.0, radius=0.0, zoom=1.0):
    """back/ink are RGBA; pad = empty border share (Mac icons); zoom enlarges the glyph (tray)."""
    big = max(size * 4, 1024)
    im = Image.new('RGBA', (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    p = big * pad
    if back:
        d.rounded_rectangle([p, p, big - p - 1, big - p - 1], radius=big * radius, fill=back)
    k = (big - 2 * p) / 64 * zoom
    ox = big / 2 - 32 * k
    oy = big / 2 - (32 if zoom == 1 else 34) * k

    def r(x0, y0, x1, y1):
        d.rectangle([ox + x0 * k, oy + y0 * k, ox + x1 * k - 1, oy + y1 * k - 1], fill=ink)

    # screen frame: stroke 4 around x11 y14 42x28
    r(9, 12, 55, 16)
    r(9, 40, 55, 44)
    r(9, 12, 13, 44)
    r(51, 12, 55, 44)
    # stand
    r(30, 42, 34, 51)
    r(21, 50, 43, 54)
    # pointer: 27,21 -> 27,35 -> 31,32 -> 34,37, stroke 3
    pts = [(27, 21), (27, 35), (31, 32), (34, 37)]
    d.line([(ox + x * k, oy + y * k) for x, y in pts], fill=ink, width=round(3 * k), joint='curve')
    return im.resize((size, size), Image.LANCZOS)


def save(im, rel, **kw):
    path = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    im.save(path, **kw)


def app(size):
    return draw(size, RED, WHITE)


def mac(size):
    return draw(size, RED, WHITE, pad=0.098, radius=0.18)


for name, size in (('res/32x32.png', 32), ('res/64x64.png', 64), ('res/128x128.png', 128),
                   ('res/128x128@2x.png', 256), ('res/icon.png', 1024)):
    save(app(size), name)
save(mac(1024), 'res/mac-icon.png')

sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
for name in ('res/icon.ico', 'flutter/windows/runner/resources/app_icon.ico'):
    images = [app(s) for s in sizes]
    save(images[-1], name, sizes=[(s, s) for s in sizes], append_images=images[:-1])
save(app(32), 'res/tray-icon.ico', sizes=[(32, 32)])

black = (0, 0, 0, 255)
save(draw(60, None, black, zoom=1.3), 'res/mac-tray-dark-x2.png')
save(draw(48, None, WHITE, zoom=1.3), 'res/mac-tray-light-x2.png')
save(mac(1024), 'flutter/macos/Runner/AppIcon.icns',
     append_images=[mac(s) for s in (16, 32, 64, 128, 256, 512)])

# Android: a square and a circle for older phones. Newer ones cut the shape themselves and lay the
# white sign over the color; only the middle, 66 of 108 parts, is sure to be seen there.
res = 'flutter/android/app/src/main/res/mipmap-'
for folder, size in (('mdpi', 48), ('hdpi', 72), ('xhdpi', 96), ('xxhdpi', 144), ('xxxhdpi', 192)):
    save(app(size), f'{res}{folder}/ic_launcher.png')
    save(draw(size, RED, WHITE, radius=0.5, zoom=0.78), f'{res}{folder}/ic_launcher_round.png')
    save(draw(size * 9 // 4, None, WHITE, zoom=0.6), f'{res}{folder}/ic_launcher_foreground.png')

# iPhone: Apple rounds the corners and refuses pictures that can be seen through.
apple = 'flutter/ios/Runner/Assets.xcassets/AppIcon.appiconset/Icon-App-'
for size, scales in (('20', (1, 2, 3)), ('29', (1, 2, 3)), ('40', (1, 2, 3)), ('60', (2, 3)), ('76', (1, 2)),
                     ('83.5', (2,)), ('1024', (1,))):
    for scale in scales:
        save(app(round(float(size) * scale)).convert('RGB'), f'{apple}{size}x{size}@{scale}x.png')

for name in ('flutter/assets/icon.svg', 'res/logo.svg', 'res/logo-header.svg', 'res/design.svg',
             'res/scalable.svg'):
    path = os.path.join(OUT, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        f.write(SVG)

# one picture to look at
sheet = Image.new('RGBA', (900, 300), (200, 200, 200, 255))
x = 10
for im in (app(256), mac(256), app(64), app(32), app(16), draw(60, None, black, zoom=1.3),
           draw(48, None, WHITE, zoom=1.3)):
    sheet.alpha_composite(im, (x, 20))
    x += im.width + 12
sheet.save(os.path.join(HERE, 'icon-sheet.png'))
print('icons written')
