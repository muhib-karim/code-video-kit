---
version: alpha
name: code-video-kit — Broadcast Darkroom Gallery
description: >
  Broadcast darkroom and frame studio gallery on deep matte ink (#0A0B0D) with
  crisp 1px-framed 16:9 composition cards, tabular frame/timing telemetry,
  quiet asymmetric hero rhythm, and zero glow or badge slop.

colors:
  primary: "#8F84FF"
  on-primary: "#0A0B0D"
  focus: "#B3ABFF"
  canvas: "#0A0B0D"
  surface: "#111317"
  surface-elevated: "#171A20"
  hairline: "rgba(255, 255, 255, 0.09)"
  hairline-strong: "rgba(255, 255, 255, 0.17)"
  ink: "#EEF0F4"
  ink-secondary: "#A4AAB6"
  ink-muted: "#7D8494"
  status-copied: "#34D399"

typography:
  hero-display:
    fontFamily: "Inter, 'SF Pro Text', 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif"
    fontSize: 48px
    fontWeight: 600
    lineHeight: 1.06
    letterSpacing: -0.03em
  eyebrow-mono:
    fontFamily: "'JetBrains Mono', 'SF Mono', 'Fira Code', Menlo, Consolas, monospace"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 1.2
    letterSpacing: 0.02em
  lead:
    fontFamily: "Inter, 'SF Pro Text', 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif"
    fontSize: 17px
    fontWeight: 400
    lineHeight: 1.55
  card-title:
    fontFamily: "Inter, 'SF Pro Text', 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif"
    fontSize: 16px
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: -0.01em
  body-sm:
    fontFamily: "Inter, 'SF Pro Text', 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 1.5
  meta-mono:
    fontFamily: "'JetBrains Mono', 'SF Mono', 'Fira Code', Menlo, Consolas, monospace"
    fontSize: 12px
    fontWeight: 400
    lineHeight: 1.4
    fontFeature: "'tnum' on"

rounded:
  sm: 6px
  md: 8px
  lg: 10px
  full: 9999px

spacing:
  xxs: 4px
  xs: 8px
  sm: 12px
  md: 16px
  lg: 24px
  xl: 32px
  xxl: 48px
  section: 64px

motion:
  state-change:
    duration: 140ms
    delay: 0ms
    timingFunction: cubic-bezier(0.23, 1, 0.32, 1)
  press-feedback:
    duration: 120ms
    delay: 0ms
    timingFunction: cubic-bezier(0.23, 1, 0.32, 1)
  media-reveal:
    duration: 160ms
    delay: 0ms
    timingFunction: cubic-bezier(0.23, 1, 0.32, 1)

components:
  site-header:
    backgroundColor: "{colors.canvas}"
    textColor: "{colors.ink}"
    height: 56px
  install-bar:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "4px 4px 4px 16px"
  filter-chip:
    backgroundColor: "transparent"
    textColor: "{colors.ink-secondary}"
    rounded: "{rounded.full}"
    padding: "8px 12px"
  component-card:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
  site-footer:
    backgroundColor: "{colors.canvas}"
    textColor: "{colors.ink-muted}"
    padding: "24px 0"
---

# DESIGN.md — code-video-kit Gallery

## Overview

`code-video-kit` is presented as a **broadcast darkroom and studio frame gallery**: calm deep matte ink (`#0A0B0D`) surrounding crisp `1px`-framed `16:9` Remotion composition previews (`#111317`). The hero stays asymmetrically left-aligned inside a `1200px` frame so the right edge stays open and calm, while all `34` typed video components read like a calibrated reference reel with tabular frame counts, resolution, and CI render timings.

## Colors

- **Darkroom Ink (`#0A0B0D`)**: Page ground, sticky filter bar, code snippet well, and footer.
- **Frame Slate (`#111317`)**: Component cards, install command bar, and search input.
- **Control Recessed (`#171A20`)**: Secondary copy buttons and `16:9` media stage backdrop.
- **Hairlines (`rgba(255,255,255,0.09)` / `0.17`)**: `1px` studio borders between frames, header, sticky toolbar, and footer.
- **Primary Ink (`#EEF0F4`) / Secondary (`#A4AAB6`) / Muted (`#7D8494`)**: Crisp hierarchy with `>= 4.8:1` contrast across all active text and metadata.
- **Studio Violet Accent (`#8F84FF`)**: Reserved strictly for the bracket mark, active filter chip highlight, and `#B3ABFF` keyboard focus ring (`<= 10%`).

## Typography

- **Interface & Headings (`Inter`, system sans)**: Display hero at `clamp(28px, 4.4vw, 44px)`, weight `600` ceiling, `-0.03em` tracking, sentence-case headlines so the top row of cards including tabular metadata fits above the `1440×900` fold.
- **Telemetry & Usage Code (`JetBrains Mono`, system mono)**: `12px` metadata (`duration · frames`, `1280×720 @ 30`, `ms/frame`), component counts, and usage JSX snippets with `tabular-nums`.

## Layout

- **Container**: `1200px` max width (`24px` desktop gutter, `16px` mobile gutter `<= 560px`).
- **Hero**: Left-aligned `760px` editorial column inside `.wrap` with eyebrow, concise title, lead summary, `$ npm i` copy box, and live registry telemetry line.
- **Sticky Filter Bar**: Group filter chips (`All` + component groups with tabular counts) and `/` keyboard-shortcut search input on solid `#0A0B0D` with `1px` bottom rule.
- **Gallery Grid**: Responsive `auto-fill` `minmax(320px, 1fr)` (`16px` gaps) on desktop collapsing cleanly to `1fr` on `<= 560px` mobile without horizontal overflow.

## Elevation & Depth

Strictly flat darkroom planes (`#0A0B0D` -> `#111317` -> `#171A20`) separated by `1px` hairline borders. Zero glowing cards, zero blurred ambient blobs, zero colored shadows.

## Shapes

`6px` buttons and search input, `8px` install command strip and usage code pre block, `10px` gallery frame cards, `9999px` filter chips.

## Motion & Micro-interaction

- Static skeleton frame placeholders (zero looping shimmer animations).
- Button press feedback (`transform: scale(0.97)` on `:active`), `140–160ms` `cubic-bezier(0.23, 1, 0.32, 1)` transitions for borders, colors, disclosure caret, and hover/click video opacity crossfade.
- Hover video previews and hover color shifts gated behind `@media (hover: hover) and (pointer: fine)` and disabled under `@media (prefers-reduced-motion: reduce)`.

## Voice & Content Strategy

Concise technical studio copy: period-terminated hero statement, explicit frame metrics (`1280×720 @ 30`), zero emojis, zero bright marketing banners.

## Components

- **Header (`site-header`)**: Wordmark + quiet navigation links (`GitHub`, `Releases`, `Author`).
- **Component Frame Card (`card`)**: `16:9` poster/video stage (hiding the interactive `Play` pill when `data-no-media="true"` so unrendered CI placeholders remain non-deceptive), title + group tag row, single-sentence description, tabular timing line, and collapsible JSX `Usage` snippet with a dedicated `Remotion TSX` + `Copy` top bar so code lines never collide with controls.
- **Colophon Footer (`site-footer`)**: Quiet darkroom strip with license/measured-runner line and understated links to `https://muhibkarim.me/`, GitHub, Releases, and `https://buymeacoffee.com/muhib.karim`.

## Do's and Don'ts

- Do preserve all `gallery.js` DOM hooks (`#grid`, `#chips`, `#empty`, `#stats`, `#measured`, `#search`, `#live`, `#install-cmd`, `[data-copy-target]`) and all 34 Remotion component previews.
- Do use `tabular-nums` for frame counts, render timings, and group counters.
- Don't add bright yellow CTA bars, `shields.io` badge strips, looping shimmer keyframes, or glowing card shadows.
