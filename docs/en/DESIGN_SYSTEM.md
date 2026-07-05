# Design System

## Industrial Design Language

Inspired by [pearl-compute.pages.dev](https://pearl-compute.pages.dev/):

- **No border-radius**: `border-radius: 0` globally overridden
- **Monospace font**: IBM Plex Mono / JetBrains Mono, numbers use `tabular-nums`
- **Label style**: `text-[10px] tracking-wider uppercase text-muted`
- **Border separators**: No shadows, pure `border border-border`
- **Compact layout**: High information density, everything visible at a glance

## Color Palette

| Token | Dark | Light | Usage |
|---|---|---|---|
| background | `#0d0d0d` | `#f5f5f5` | Deepest background |
| surface | `#141414` | `#ffffff` | Panels / Cards |
| border | `#222222` | `#e0e0e0` | Borders |
| primary | `#00e5ff` | `#00b8d4` | Accent (cyan) |
| muted | `#666666` | `#888888` | Labels / Secondary text |
| foreground | `#e5e7eb` | `#1a1a1a` | Primary text |
| success | `#10b981` | `#10b981` | Price up / Online / Buy |
| destructive | `#ef4444` | `#ef4444` | Price down / Offline / Sell |
| warning | `#fbbf24` | `#fbbf24` | Warnings |

## Theme Switching

Three modes, toggled via the top bar right-side button group:

- ☀ Light mode
- ☾ Dark mode
- ◉ System (default)

Implementation: `next-themes` + `.dark` class selector + CSS variables

## Frontend Component Guidelines

Consistently use shadcn/ui components, no raw HTML elements:

| Usage | Component |
|---|---|
| Tables | `DataTable` (based on `Table` series) |
| Forms | `Input`, `Select`, `Button`, `Label` |
| Layout | `Card`, `Tabs`, `Dialog`, `Sheet` |
| Display | `Badge` |
| Theme | `ThemeToggle` (3-button side-by-side group) |
