# DESIGN.md

Source: searchbrowser.app, opened in headless Chrome (desktop 1440x900, mobile 390x844). Screenshots: `design-ref/desk.png`, `design-ref/mob.png`. Values below come from its two stylesheets. Principles are borrowed. Layout, text and assets are not.

## What I saw
Near-white page, black text, one black pill button. A floating translucent bar at the top. One sentence of headline, one sentence of support, two buttons, one line of fine print. Then a long gap. Everything else sits in soft grey surfaces with very little text.

## Color
Light (the site is light only; it has no dark theme, so Scrap's dark values are my own, kept at the same low contrast steps):
- ink `#0b0b0b`, ink-2 `rgba(0,0,0,.52)` (secondary text), ui `#171717`, ui-2 `#8c8c8c`
- fill `#f5f5f4`, fill-2 `#ecebe9` (hover), page white, stage `#ecebe8`
- Accent colors appear only as pale tints (`#dce8f5` blue, `#dcefe0` green, `#f1dfe3` rose) and small status chips: green `#dff1e5`, amber `#f9eed6`, red `#f6e4e1`, grey `#efeeec`.
- Bar background `#fffc` with blur.
Dark (Scrap): page `#111110`, fill `#1a1a19`, fill-2 `#242423`, ink `#f2f2f0`, ink-2 `rgba(255,255,255,.55)`.

## Type
- Inter 300/400/500/600. System fallbacks. Serif only as an accent.
- Scale in practice: 11, 11.5, 12, 12.5, 13 (most common), 14, 15, 16, 22, 24, 26 px. Display numbers go to 6em at weight 300, letter-spacing -.04em, tabular numerals.
- Body text is small (13px). Headings are not much bigger than body. Weight and gray carry the hierarchy, not size.
- Letter-spacing: -.01em to -.015em on titles. Never tracked capitals.

## Spacing
4, 8, 12, 16, 24, 32, 48, 64, 96, 128. Gutter 24px (16px on phones). Max width 1200px, centered. Sections 128px apart (96px on phones).

## Radii and borders
- Cards 22px (20px on phones), inner 14px, small 8px, pills 999px, bar 16px, rows .8em.
- Almost no borders. Separation comes from fill color and space. Shadows only under big window mockups.

## Motion
- Easings: out `cubic-bezier(.16,1,.3,1)`, in-out `cubic-bezier(.65,0,.35,1)`, morph `cubic-bezier(.7,0,.25,1)`.
- Durations: .18s hover, .45s UI, .8s movement.
- Scenes fade and rise 8px. Nothing bounces.

## The sliding grey highlight
In the browser demo, one row is "live" (`#ffffffd9` on a grey surface, `ui` text; others `ink-2`). Selection changes by moving that one highlight to the new row, over about .45 to .75s with the in-out curve. Rows themselves do not change. Scrap does the same: one absolutely positioned fill that moves to the hovered or focused row.

## Numbers and bars
Numbers are big, light and tabular, with a small gray unit. Comparisons sit in a plain table (13px, 12px on phones) where shorter bars mean lighter. Scrap shows size as a thin bar behind a row, relative to the largest paste on screen.

## Keyboard shortcuts
`kbd`: inherit font, .92em, padding 1px 5px, radius 5px, fill-2 background. Inline in sentences. In the demo, keys are dark tiles (`#1d1d1f`, white text, radius .5em, 0 .15em hard bottom shadow).

## How little text
The first screen is about 40 words. Headline, one sentence, actions. Sections carry a short heading and a line or two. Large blank areas are intentional. Scrap's home has a placeholder, a button and a list. No marketing copy.
