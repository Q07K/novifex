<!-- Made by "npm run design" from the Rules page in novifex.fig. Do not edit. -->

# Design rules

## Type

- Pretendard for the interface. Code uses D2Coding if it is installed, then a system font.
- Sizes are 12, 14, 16, 20 and 24. Use 12 only for text that fits on one line.
- No letter-spacing, italics or all capitals. They do not suit Korean.
- Korean breaks between words. Buttons, tabs, badges and labels never wrap.
- Add `overflow-wrap: anywhere` only to chat text, paths and hashes.
- Numbers that change or line up use `font-variant-numeric: tabular-nums`.
- Paragraphs are at most 480px wide. A short explanation in a row, banner or question can use the width it has. Code and diffs use the full width.

## Space and shape

- Line heights, control heights and corners are multiples of 4. So is spacing, which may also be 2 or 6. Only borders and the focus ring are thinner.
- A 1px line round a box is drawn inside it and takes no room, so no padding is odd. Spacing is counted from the edge of the box. A divider does not count.
- A curve that goes round a corner shares its centre: its radius is the corner's plus the space between them. The foot of the shown tab is 14, the fold button's 8 plus 6.
- A pane is a sheet with four corners of 12. 6 lie between two panes, and between a pane and the edge of the window.
- Corners: 4 for small controls and rows, 8 for buttons, fields and banners, 12 for cards, menus and the message box, 16 for dialogs, full for switches, pins and the To the end button.
- Controls are 24, 32 or 40 high. Nothing you can click is smaller than 24 by 24.

## Colour

- Use a role such as `text-muted`, never a raw value. Each role has a light and a dark value.
- Text has a contrast of at least 4.5 to 1. Control edges and focus rings have at least 3 to 1. Disabled controls are exempt, so never use `text-disabled` for anything people need to read.
- Colour is never the only sign. Add a word, an icon, or `+` and `-`. Show a status only when it differs from normal, as an icon and a word without a pill.
- Do not put a control on `diff-add-word`, `diff-remove-word` or `text-selection`. Its edge is too faint there.

## States

- Hover uses `hover` on `canvas`, and `active` on `surface` and `raised`.
- A selected row, tab or card uses `selected` or `canvas` and semibold text, also while hovered. No accent edge. Rows and tabs keep their width, so nothing moves.
- Focus is a 2px ring with a 2px gap. On a text field it replaces the border, with no gap. Inside a clipped list, draw it inwards.
- Disabled controls use `text-disabled`, not opacity. If you can, keep the control on and say what is missing.
- Every screen needs its empty, loading, error and offline state.

## Depth and motion

- Group with space and a line first. Boxes are for messages, code, and things you pick, answer or type in. Inside a box, only code and text fields have a box of their own. Only things that float have a shadow: menus, dialogs, toasts, the selection bar, the To the end button and a tab you drag.
- Use `<dialog>` and `popover` for anything above the page, so `z-index` is rarely needed.
- Motion takes 100 or 200ms and stops when the system asks for less motion. Only the signs that something is at work go on for longer: the turning arc, and the three dots where a chat works.
- Every control keeps a border, even a transparent one. Windows contrast themes make it visible.

## Icons

- Icons come from Lucide, at 16, 20 or 24. The tick in a checkbox is 12.

## Not used

- No coloured edge on a row, tab, card or banner. Only a quote has a line on its left.
- No box around steps, to-do items, results or settings that people only read.
- No badge, dot or pill for a normal state, and no cards for numbers. Show only the name and the value.
- No text that repeats the title, no small label above a title, and no icon that only decorates.
- No gradients, glass effects or emoji as icons. The one exception: the colour of a project on a shown tab. In the pane in use it fades out into the row below, in the others within the tab.
