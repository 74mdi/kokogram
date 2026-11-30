# Kokogram design

One design on web, desktop (iced), Android (Compose) and the site. It is the Scrap design (see `scrap/SCRAP-DESIGN.md` and the two reference screenshots in `scrap/`), extended for chat and set in Paper Mono. `tokens.json` is the single source. `python3 design/tools/gen.py` emits the CSS, the iced theme and the Compose theme. `gen.py --check` fails CI if a generated file is stale or a contrast rule breaks.

## Where the rules come from
- Scrap's own rules (observed on searchbrowser.app, principles only, no assets copied): near-white page, one ink, soft grey fills with almost no borders, 13 px body, weight and grey for hierarchy, radii 8/14/22, three easings, 0.18 / 0.45 / 0.8 s, one sliding highlight, very little text.
- The brief's notes: Paper Mono as the UI font, list-style rows, icons and structure over words, morph motion, works at every size.
- Where they differ: Scrap uses Inter. The brief asks for Paper Mono, so the type is Paper Mono. Scrap is light only. Kokogram ships dark (default), light, AMOLED and high contrast, derived from Scrap's steps. Those dark values are an extension, not something Scrap defines.

## Principles
1. Identity is a username. No avatars, no initials circles, no profile cards. Color is derived from the username (12 hues, contrast checked at build). A server is a tint plus one of 8 glyphs, both derived from its name.
2. Rows, not cards. Everything is a list row. Surfaces separate by fill and space, not borders or shadows. Shadows exist only under menus and dialogs.
3. State over words. Icons carry actions and every icon-only control has an accessible name and a tooltip. Words appear where an icon would be ambiguous (Sign in, Join) and in content.
4. One highlight. Selection and hover are one fill that moves to the new row. Rows do not repaint.
5. Morph, don't cut. A state change animates the same element: the connection dot grows into a pill, the selected server tile goes round to a pill, the composer gains a context strip.
6. Quiet by default. Nothing animates at rest. No bounce, no blur, no gradients, no glass.

## Type
- Paper Mono (SIL OFL 1.1, Copyright 2025 Lost Coast Labs, Inc. (Paper Design); the OFL has no Reserved Font Name). Source: https://github.com/paper-design/paper-mono, release v1.000, archive SHA-256 `8642652985dc87bf4cfd07c89942899e611c3c774fc25284c0dd4fe86a993a13`.
- Shipped as a Latin subset (ASCII, Latin-1, common punctuation, arrows): variable woff2 for web (20 KB), static Regular and Medium TTF for iced and Android (29 KB each). `fonts/OFL.txt` ships with every client.
- Sizes 11, 12, 13 (default), 14, 16, 22, 26. Weights 400 and 500. Title letter-spacing -0.01em. Tabular, slashed-zero digits.
- Fallback: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace.
- Mono is wider than a proportional face. Long prose runs about 15 percent more lines. Message text wraps at the pane width and never truncates.

## Color
Four themes, same roles: bg, surface, surface2, highlight, ink, ink2, ink3, line, accent, onAccent, ok, warn, danger, mention, scrim.
- Dark is the default. Light follows Scrap's palette. AMOLED is true black. High contrast is black and white with a yellow accent and 60 percent lines.
- Contrast: ink, ink2, accent, ok, warn, danger, mention and all 12 username colors are at least 4.5:1 on bg and surface in every theme, enforced by the generator. ink3 is for timestamps and placeholders and is not used for information that matters.
- Mention is amber everywhere: badge, row edge, tint.

## Space, radius, size
Space 4, 8, 12, 16, 24, 32, 48, 64. Radius: 8 small, 10 row, 14 control, 22 panel, pill. Touch target 44. Row height 36 on pointer devices, 44 on touch. Icon 18.

## Layout
- Desktop (1080 and up): server rail 56, channel list 232, messages, members 216.
- Tablet (720 to 1079): rail, channel list, messages. Members open as a sheet.
- Phone: one pane. A drawer holds servers and channels, swipe from the left edge. Members and actions are bottom sheets. Back returns up the stack.
- Max content width in messages: none. The pane is the width.

## Message row
Three columns: time (5ch), username (12ch, right aligned, truncates with an ellipsis, full name in the tooltip), text. Consecutive messages from one user hide the gutter. Mentions get a 2 px amber edge and an 8 percent tint. A message in the outbox shows at 55 percent opacity and a clock icon. Phone: username line, then text, time at the end.

## Motion
- Easings: out (0.16, 1, 0.3, 1), in-out (0.65, 0, 0.35, 1), morph (0.7, 0, 0.25, 1). Durations: hover 180 ms, ui 450 ms, move 800 ms.
- Web: CSS transitions and the View Transitions API for screen changes, with a plain fade fallback. Android: animate*AsState and SharedTransitionLayout. Desktop: a small tween driver in kokogram-ui.
- Reduced motion: every duration becomes 0 and the 8 px rise goes away. Only opacity may change.
- Budget: transform and opacity only where possible, no blur, no large shadows. Target 60 fps on a low-end phone (measured on device in D6 when one is available, otherwise stated as unmeasured).

## Connection state
A 32 px icon in the header. Online: a quiet green wifi icon. Connecting, offline and error expand into a pill with a short label ("offline, sending later", "sign in again") and collapse when it clears. It is `aria-live=polite`. The full-width banner is gone.

## Copy
Short, plain, human. Lowercase labels, sentence case for sentences. No exclamation marks, no emoji as icons, no "Oops". Say what happened and what to do: "Can't reach the server." not "Something went wrong". Errors from the server are shown as written by the server's error code mapping.

## Accessibility
AA contrast, visible 2 px accent focus ring offset 2, text scales to 200 percent without clipping (rows grow), screen reader name on every icon-only control, reduced motion honored, 44 px targets, keyboard path for every action (context menu on Shift+F10 or the Menu key, quick switcher on Ctrl+K).

## Do and don't
- Do: reuse a component and a token. Do add a state to the gallery when you add a component.
- Don't: add a border to separate things, add a color outside the tokens, show a username twice, use words where an icon is clear, copy Discord's or Material's shapes or ripples.

## Files
- `tokens.json` source. `icons/*.svg` 37 icons, 24 px grid, 1.75 stroke, round caps, `currentColor`.
- `generated/tokens.css`, `icons-sprite.svg`, `tokens_iced.rs`, `KokogramTokens.kt` (palette, spacing, motion and icon path data plus `kokogramIcon()` for Compose ImageVectors).
- `gallery/` template, styles and script. `python3 design/tools/build_gallery.py` builds `gallery/dist/`, a static page with every component and state, usable in all four themes (`?theme=amoled`).
- `fonts/` subset fonts and the OFL text.
