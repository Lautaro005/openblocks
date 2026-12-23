# OpenBlocks: design

One idea runs the app and the website: **blocks, pieces that stack**. A page is a pile of blocks 6px apart: the title,
its properties, the text, what links to it. The start screen is the same pile. So is the website.

OpenBlocks is one of six apps that share a studio (AI WorkStudio, brain, OpenCue, Lumina, OpenBlocks, Spaces). They
share the desk, the ink and the letters; each one has its own object and its own color.

## Color

| Token | Light | Dark | Use |
|---|---|---|---|
| `--desk` | `#ececea` | `#131312` | What everything rests on |
| `--side` | `#f7f7f5` | `#191918` | Bars |
| `--card` | `#ffffff` | `#1c1c1b` | A block |
| `--ink` | `#111111` | `#f2f2ef` | Text, primary button, selection |
| `--ink-2`, `--ink-3` | `#3d3d3b`, `#5a5a58` | `#cfcfca`, `#a3a39f` | Secondary text. Nothing lighter carries text |
| `--line` | `#cfcfcc` | `#343432` | Inner dividers |
| `--edge` | `#111111` | `#5c5c58` | The outline of a block |
| `--accent` | `#0f9d63` | same | The green of the family, always as a fill with ink on top |
| `--mint` | `#b9f0d3` | `#14462f` | Links between pages |
| `--marker` | `#ffd21f` | same | Highlighter and "watch out" notes |
| `--red` | `#c4281c` | `#ff7a6e` | Errors and destructive actions only |

- Green is a fill, never text or a thin line. Inside the app it marks one thing per screen; on the website it fills the
  cover.
- Selected means ink fill. A state is a filled or empty circle plus a word, never color alone.
- People can still pick another palette or accent in Settings → Appearance; `--on-accent` picks a readable text color.

## Type

Archivo for everything (self-hosted, variable). Titles use its wide cut, `font-stretch: 122%`, weight 800, letter
spacing `-0.03em`. Text is 14 to 16px in the app and 17 to 20px on the website. JetBrains Mono is only for commands,
paths and code.

## Shape

Corners 10px, outline 1.5px (2px on the website's large blocks), gap between blocks 6px. Borders separate things;
shadows are only for what floats (menus, windows). No gradients, no glass, no glow.

Primary button: ink with light text. Secondary: white with an ink outline. 36px tall in the app, 44px on the website and
on touch.

## Motion

`cubic-bezier(.23, 1, .32, 1)`, 120 to 220ms, `transform` and `opacity` only. A press shrinks to `.97`. Whatever opens
from the keyboard (palette, `/` menu) does not animate. Menus grow from their button. With reduced motion everything is
simply in place.

## Words

Short titles that say what the thing does. No small label above a title, no 01/02/03, no long dashes, no invented
numbers, customers or quotes. Every text exists in Spanish and in English.
