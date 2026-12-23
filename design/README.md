# Design

The look of Novifex: one set of values, a few components and wireframes. The app is still an empty
window, so the wireframes are proposals to discuss, not a promise of features.

| File | What it is |
|---|---|
| [`tokens.json`](tokens.json) | Every colour, size and font of the app. Change them here first. Icon sizes, line widths and font names are also typed in `novifex.pen` |
| [`novifex.pen`](novifex.pen) | The design file: Foundations, Components and Wireframes |
| [`previews/`](previews) | A picture of each page, so you can review a change on GitHub |

[Foundations](previews/foundations.png) · [Components](previews/components.png) · [Wireframes](previews/wireframes.png)

![Buttons, fields, badges, a diff, an approval and a dialog in light and dark](previews/components.png)

## Rules

**Type**

- Pretendard for the interface. Code uses D2Coding if it is installed, then a system font.
- Sizes are 12, 14, 16, 20 and 24. Use 12 only for text that fits on one line.
- No letter-spacing, italics or all capitals. They do not suit Korean.
- Korean breaks between words. Buttons, tabs, badges and labels never wrap.
- Add `overflow-wrap: anywhere` only to chat text, paths and hashes.
- Numbers that change or line up use `font-variant-numeric: tabular-nums`.
- Prose is at most 480px wide. Code and diffs use the full width.

**Space and shape**

- Spacing, line heights, control heights and corners are multiples of 4. Only borders and the focus ring are thinner.
- Corners: 4 for small controls and rows, 8 for buttons, fields and banners, 12 for cards, menus and the
  message box, 16 for dialogs, full for badges.
- Controls are 24, 32 or 40 high. Nothing you can click is smaller than 24 by 24.

**Colour**

- Use a role such as `text-muted`, never a raw value. Each role has a light and a dark value.
- Text has a contrast of at least 4.5 to 1. Control edges and focus rings have at least 3 to 1.
  Disabled controls are exempt, so never use `text-disabled` for anything people need to read.
- Colour is never the only sign. Add a word, an icon, or `+` and `-`.
- Do not put a control on `diff-add-word`, `diff-remove-word` or `text-selection`. Its edge is too faint there.

**States**

- Hover uses `hover` on `canvas`, and `active` on `surface` and `raised`.
- A selected row uses `selected` and a 2px accent bar, also while hovered. Its text does not get bolder,
  because that changes the width.
- Focus is a 2px ring with a 2px gap. On a text field it replaces the border, with no gap. Inside a clipped
  list, draw it inwards.
- Disabled controls use `text-disabled`, not opacity. If you can, keep the control on and say what is missing.
- Every screen needs its empty, loading, error and offline state.

**Depth and motion**

- Panes and cards have a 1px border. Only menus and dialogs have a shadow.
- Use `<dialog>` and `popover` for anything above the page, so `z-index` is rarely needed.
- Motion takes 100 or 200ms and stops when the system asks for less motion.
- Every control keeps a border, even a transparent one. Windows contrast themes make it visible.

**Icons** come from [Lucide](https://lucide.dev/), at 16, 20 or 24. The tick in a checkbox is 12.

`npm test` checks the contrast, the 4px grid in `tokens.json` and `style.css`, and that the variables in
`novifex.pen` match. Sizes typed into `novifex.pen`, the pictures and the rest are up to reviewers.

## Open the design

The previews need no tool. To look inside, open `novifex.pen` in
[OpenPencil](https://github.com/open-pencil/open-pencil), a free and open source editor for Windows, macOS,
Linux and the web. An unrelated project, now called OP Studio, used the same name.

**OpenPencil can open a `.pen` file but not save one.** It saves `.fig`, which Git cannot compare. Use it to look
around and try ideas. If you made a change there, attach a screenshot or the `.fig` file to an issue, and we will
move it into `novifex.pen`.

## Change the design

1. Edit `tokens.json` for a value, or the JSON in `novifex.pen` for a layout. An AI tool does this well.
2. Run `npm run tokens`. It writes `src/tokens.css` and the variables in `novifex.pen`.
3. Run `npm test`.
4. Export each page you changed, or all three if you changed `tokens.json`, then look at the pictures:

   ```sh
   npx --yes --ignore-scripts @open-pencil/cli@0.18.0 export design/novifex.pen --page Components --font-policy strict -o design/previews/components.png
   ```

5. Commit the pictures with the change.

Do not run `openpencil eval -w` on the file. It replaces the text with a binary `.fig`.

## License

Design files are under [Apache-2.0](../LICENSE), like the code. The icons are from Lucide, under the
[ISC and MIT licenses](LICENSE-lucide.txt). Pretendard is under the
[SIL Open Font License](../src/fonts/pretendard/LICENSE.txt). Do not add an icon, font or picture without a
license that allows this.
