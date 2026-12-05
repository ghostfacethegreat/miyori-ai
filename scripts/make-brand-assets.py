"""Generate Miyori's badge and app icon from the owner-supplied artwork.

The crop deliberately stops above the shirt graphic so no third-party mark
appears in the official branding.
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "docs/assets/miyori-source.jpg"
CROP = (320, 10, 880, 570)  # head, neck and collar only

ROSE = (255, 158, 203)
LILAC = (176, 124, 232)
DEEP = (111, 75, 176)


def gradient(size: int, stops: list[tuple[float, tuple[int, int, int]]]) -> Image.Image:
    image = Image.new("RGB", (size, size))
    draw = ImageDraw.Draw(image)
    for y in range(size):
        t = y / max(1, size - 1)
        for index in range(len(stops) - 1):
            start_t, start_color = stops[index]
            end_t, end_color = stops[index + 1]
            if start_t <= t <= end_t:
                local = (t - start_t) / max(1e-6, end_t - start_t)
                color = tuple(
                    round(start_color[channel] + (end_color[channel] - start_color[channel]) * local)
                    for channel in range(3)
                )
                draw.line([(0, y), (size, y)], fill=color)
                break
    return image


def circular_portrait(diameter: int) -> Image.Image:
    source = Image.open(SOURCE).convert("RGB").crop(CROP).resize((diameter, diameter), Image.LANCZOS)
    mask = Image.new("L", (diameter, diameter), 0)
    ImageDraw.Draw(mask).ellipse((0, 0, diameter - 1, diameter - 1), fill=255)
    portrait = Image.new("RGBA", (diameter, diameter), (0, 0, 0, 0))
    portrait.paste(source, (0, 0), mask)
    return portrait


def badge(size: int) -> Image.Image:
    background = gradient(size, [(0.0, ROSE), (0.55, LILAC), (1.0, DEEP)]).convert("RGBA")
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).ellipse((0, 0, size - 1, size - 1), fill=255)
    canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    canvas.paste(background, (0, 0), mask)

    inset = round(size * 0.075)
    diameter = size - inset * 2
    shadow = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).ellipse(
        (inset, inset + round(size * 0.01), inset + diameter, inset + diameter + round(size * 0.01)),
        fill=(60, 20, 70, 90),
    )
    canvas = Image.alpha_composite(canvas, shadow.filter(ImageFilter.GaussianBlur(size * 0.012)))
    canvas.alpha_composite(circular_portrait(diameter), (inset, inset))

    ring = ImageDraw.Draw(canvas)
    width = max(2, round(size * 0.006))
    ring.ellipse(
        (inset - width, inset - width, inset + diameter + width, inset + diameter + width),
        outline=(255, 240, 250, 170),
        width=width,
    )
    return canvas


def icon(size: int) -> Image.Image:
    radius = round(size * 0.185)
    background = gradient(
        size, [(0.0, (255, 178, 214)), (0.5, LILAC), (1.0, DEEP)]
    ).convert("RGBA")
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size - 1, size - 1), radius=radius, fill=255)
    canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    canvas.paste(background, (0, 0), mask)

    diameter = round(size * 0.70)
    inset = (size - diameter) // 2
    canvas.alpha_composite(circular_portrait(diameter), (inset, inset))
    return canvas


def main() -> None:
    badge(1024).save(ROOT / "docs/assets/miyori-badge.png")
    icon(1024).save(ROOT / "docs/assets/miyori-icon.png")
    badge(256).resize((256, 256), Image.LANCZOS).save(ROOT / "public/brand/miyori-badge.png")
    print("wrote docs/assets/miyori-badge.png, docs/assets/miyori-icon.png, public/brand/miyori-badge.png")


if __name__ == "__main__":
    main()
