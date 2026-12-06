# Brand assets and provenance

## Mascot and badge

- **Current artwork:** `docs/assets/miyori-source.jpg`, a green-toned portrait
  supplied by the project owner on 2026-12-05. It replaced an earlier
  owner-supplied portrait; the earlier version remains in git history.
- **Ownership:** the owner states that each supplied artwork is theirs or that
  they have the artist's permission to use it. Miyori records that assertion; it
  is not a legal certification.
- **Generated assets:** `docs/assets/miyori-badge.png` (1024px circular badge),
  `docs/assets/miyori-icon.png` (1024px macOS squircle icon master), and
  `public/brand/miyori-badge.png` (256px in-app/favicon badge). All are produced
  from the source by `scripts/make-brand-assets.py`.
- **Crop:** the badge is a circular crop of the head and shoulders; the app icon
  is a full-bleed squircle of the same area so the face stays legible at 32px.
- **Colour:** the art is quantised to a 256-colour palette with alpha preserved,
  which roughly halves every generated file without a visible change.
- **Regenerate:** `python3 scripts/make-brand-assets.py` then
  `pnpm tauri icon docs/assets/miyori-icon.png`.
- **README banner:** `docs/assets/miyori-banner.svg` embeds the badge as a PNG
  data URI, so GitHub renders the mascot without depending on a separate asset
  request. No text glyph is used anywhere in the app.

## Notes

- `docs/assets/miyori-mascot.webp` was added by an external automation pass and
  decodes to a fully transparent 256x256 image. It is kept for history but is no
  longer referenced by the README.
- Do not commit third-party art without a recorded licence. Do not present a
  mascot as an already-rigged 3D model; the VRM is a separate asset.
