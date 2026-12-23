<!-- Made by "npm run design" from the Rules page in novifex.fig. Do not edit. -->

# Design rules

## Type

- Pretendard for the interface. Code uses D2Coding if it is installed, then a system font.
- Sizes are 12, 14, 16, 20 and 24. Use 12 only for text that fits on one line.
- No letter-spacing, italics or all capitals. They do not suit Korean.
- Korean breaks between words. Buttons, tabs, badges and labels never wrap.
- Add `overflow-wrap: anywhere` only to chat text, paths and hashes.
- Numbers that change or line up use `font-variant-numeric: tabular-nums`.
- Prose is at most 480px wide. Code and diffs use the full width.

## Space and shape

- Spacing, line heights, control heights and corners are multiples of 4. Only borders and the focus ring are thinner.
- Corners: 4 for small controls and rows, 8 for buttons, fields and banners, 12 for cards, menus and the message box, 16 for dialogs, full for badges.
- Controls are 24, 32 or 40 high. Nothing you can click is smaller than 24 by 24.

## Colour

- Use a role such as `text-muted`, never a raw value. Each role has a light and a dark value.
- Text has a contrast of at least 4.5 to 1. Control edges and focus rings have at least 3 to 1. Disabled controls are exempt, so never use `text-disabled` for anything people need to read.
- Colour is never the only sign. Add a word, an icon, or `+` and `-`.
- Do not put a control on `diff-add-word`, `diff-remove-word` or `text-selection`. Its edge is too faint there.

## States

- Hover uses `hover` on `canvas`, and `active` on `surface` and `raised`.
- A selected row uses `selected` and a 2px accent bar, also while hovered. Its text does not get bolder, because that changes the width.
- Focus is a 2px ring with a 2px gap. On a text field it replaces the border, with no gap. Inside a clipped list, draw it inwards.
- Disabled controls use `text-disabled`, not opacity. If you can, keep the control on and say what is missing.
- Every screen needs its empty, loading, error and offline state.

## Depth and motion

- Panes and cards have a 1px border. Only menus and dialogs have a shadow.
- Use `<dialog>` and `popover` for anything above the page, so `z-index` is rarely needed.
- Motion takes 100 or 200ms and stops when the system asks for less motion.
- Every control keeps a border, even a transparent one. Windows contrast themes make it visible.

## Icons

- Icons come from Lucide, at 16, 20 or 24. The tick in a checkbox is 12.
