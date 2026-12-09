# Generated for the AFRAIM72 Inno installer (R2-04): the wizard "sidebar" image and
# the small top-right corner image + a real multi-size .ico. Colors are taken from the
# approved kit's favicon (linear gradient #6FC6FF -> #1466D8, the A72 triangle mark).
from PIL import Image, ImageDraw, ImageFont

GRAD_TOP = (111, 198, 255)   # 6FC6FF
GRAD_BOT = (20, 102, 216)    # 1466D8
BG_TOP = (10, 17, 33)        # 0A1121 dark navy
BG_BOT = (16, 27, 51)        # 101B33


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def triangle_gradient(w, h):
    """The A72 mark: a triangle filled with the kit's blue gradient."""
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    px = img.load()
    grad = Image.new("RGBA", (w, h))
    gpx = grad.load()
    for y in range(h):
        row = lerp(GRAD_TOP, GRAD_BOT, y / max(1, h - 1))
        for x in range(w):
            gpx[x, y] = row + (255,)
    mask = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(mask)
    # same path shape as the kit favicon: outer triangle + the two inner cuts
    s = w  # normalized scale factor
    def poly(pts):
        d.polygon(pts, fill=255)
    # normalized coordinates copied from the favicon svg (48x48 viewBox)
    N = [(24, 2.5), (45.5, 45.5), (36.4, 45.5), (24, 18.9), (11.6, 45.5), (2.5, 45.5)]
    C1 = [(21.8, 20), (26.2, 20), (26.2, 30.2), (21.8, 30.2)]
    C2 = [(24, 39.5), (17.4, 32), (37.2, 32)]
    f = w / 48.0
    poly([(x * f, y * f) for x, y in N])
    d.polygon([(x * f, y * f) for x, y in C1], fill=0)
    d.polygon([(x * f, y * f) for x, y in C2], fill=0)
    img = Image.composite(grad, img, mask)
    return img


def make_sidebar(path, w, h):
    img = Image.new("RGBA", (w, h))
    px = img.load()
    for y in range(h):
        row = lerp(BG_TOP, BG_BOT, y / max(1, h - 1)) + (255,)
        for x in range(w):
            px[x, y] = row
    d = ImageDraw.Draw(img)
    mark = triangle_gradient(int(w * 0.56), int(w * 0.56))
    img.alpha_composite(mark, (int(w * 0.22), int(h * 0.24)))
    # wordmark
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", max(14, int(w * 0.115)))
    except Exception:
        font = ImageFont.load_default()
    d.text((w * 0.12, h * 0.78), "AFRAIM72", font=font, fill=(168, 224, 255, 255))  # A8E0FF
    d.text((w * 0.12, h * 0.84), "Download Manager", font=font, fill=(111, 198, 255, 180))
    img.save(path, "PNG")
    print(path, img.size)


def make_small(path, w, h):
    img = Image.new("RGBA", (w, h))
    px = img.load()
    for y in range(h):
        row = lerp(BG_TOP, BG_BOT, y / max(1, h - 1)) + (255,)
        for x in range(w):
            px[x, y] = row
    mark = triangle_gradient(int(w * 0.66), int(w * 0.66))
    img.alpha_composite(mark, (int(w * 0.17), int(h * 0.17)))
    img.save(path, "PNG")
    print(path, img.size)


def make_ico(path):
    base = triangle_gradient(256, 256)
    img = Image.new("RGBA", (256, 256), lerp(BG_TOP, BG_BOT, 0.5) + (255,))
    img.alpha_composite(base, (0, 0))
    img.save(path, format="ICO", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    print(path, "multi-size ico")


A = "/home/z/my-project/afraim/RUST/installer/assets"
make_sidebar(f"{A}/sidebar.png", 246, 500)      # wizard left "sidebar" (modern style)
make_small(f"{A}/sidebar-small.png", 55, 58)    # wizard top-right small image
make_ico(f"{A}/afraim72.ico")
