"""Generate Miyori's badge and app icon from the owner-supplied artwork.

The current mascot is a green-toned portrait. The badge is a circular crop
centred on the face; the macOS icon is a full-bleed squircle so the art stays
legible at 32px. A soft lilac ring ties the green art to the app's lavender UI.
"""

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "docs/assets/miyori-source.jpg"

# Head and shoulders of the current mascot (face, glasses, collar).
CROP = (170, 30, 570, 430)
# Slightly tighter for the full-bleed app icon.
ICON_CROP = (185, 40, 580, 435)

RING = (232, 224, 250)


def quantize(image: Image.Image) -> Image.Image:
    """Reduce colours while preserving the alpha channel.

    The artwork is a grainy scan, so full-colour PNGs are large. A 256-colour
    palette keeps the look and roughly halves every generated asset.
    """
    alpha = image.getchannel("A")
    rgb = (
        image.convert("RGB")
        .quantize(colors=256, method=Image.Quantize.FASTOCTREE)
        .convert("RGB")
    )
    result = rgb.convert("RGBA")
    result.putalpha(alpha)
    return result


def circular_portrait(crop: tuple[int, int, int, int], diameter: int) -> Image.Image:
    source = Image.open(SOURCE).convert("RGB").crop(crop).resize(
        (diameter, diameter), Image.LANCZOS
    )
    mask = Image.new("L", (diameter, diameter), 0)
    ImageDraw.Draw(mask).ellipse((0, 0, diameter - 1, diameter - 1), fill=255)
    portrait = Image.new("RGBA", (diameter, diameter), (0, 0, 0, 0))
    portrait.paste(source, (0, 0), mask)
    return portrait


def badge(size: int) -> Image.Image:
    canvas = circular_portrait(CROP, size)
    draw = ImageDraw.Draw(canvas)
    width = max(2, round(size * 0.008))
    draw.ellipse(
        (width / 2, width / 2, size - 1 - width / 2, size - 1 - width / 2),
        outline=RING + (205,),
        width=width,
    )
    return canvas


def icon(size: int) -> Image.Image:
    source = Image.open(SOURCE).convert("RGB").crop(ICON_CROP).resize(
        (size, size), Image.LANCZOS
    )
    radius = round(size * 0.185)
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, size - 1, size - 1), radius=radius, fill=255
    )
    canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    canvas.paste(source, (0, 0), mask)
    return canvas


def main() -> None:
    quantize(badge(1024)).save(ROOT / "docs/assets/miyori-badge.png")
    quantize(icon(1024)).save(ROOT / "docs/assets/miyori-icon.png")
    quantize(badge(256)).save(ROOT / "public/brand/miyori-badge.png")
    print(
        "wrote docs/assets/miyori-badge.png, "
        "docs/assets/miyori-icon.png, public/brand/miyori-badge.png"
    )


if __name__ == "__main__":
    main()
