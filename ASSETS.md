# Brand assets and provenance

## Mascot and badge

- **Source artwork:** `docs/assets/miyori-source.jpg`, supplied by the project owner.
- **Ownership:** the owner states that the artwork is theirs or that they have the
  artist's permission to use it. Miyori records that assertion; it is not a legal
  certification.
- **Generated assets:** `docs/assets/miyori-badge.png` (1024px circular badge),
  `docs/assets/miyori-icon.png` (1024px macOS squircle icon master), and
  `public/brand/miyori-badge.png` (256px in-app/favicon badge). All are produced
  from the source by `scripts/make-brand-assets.py`.
- **Deliberate crop:** the portrait is cropped above the shirt graphic, so the
  GitHub mark in the source photograph never appears in Miyori's branding. Miyori
  is not affiliated with, endorsed by, or sponsored by GitHub.
- **Regenerate:** `python3 scripts/make-brand-assets.py` then
  `pnpm tauri icon docs/assets/miyori-icon.png`.
- **README banner:** `docs/assets/miyori-banner.svg` embeds the badge as a PNG
  data URI, so GitHub renders the mascot without depending on a separate asset
  request. The previous text glyph is no longer used anywhere in the app.

## Notes

- `docs/assets/miyori-mascot.webp` was added by an external automation pass and
  decodes to a fully transparent 256x256 image. It is kept for history but is no
  longer referenced by the README.
- Do not commit third-party art without a recorded licence. Do not present a
  mascot as an already-rigged 3D model; the VRM is a separate asset.
