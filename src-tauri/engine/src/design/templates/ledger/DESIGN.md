# Design: Ledger

For tools people use all day: tables, lists, forms, settings. Calm and dense. The data is the loudest thing on the page.

## Rules

- All values come from `tokens.css`. Never write a raw colour, size or font.
- Text is 14px. Headings are 16 or 20px and bold, never larger. Numbers use `font-variant-numeric: tabular-nums` and stand on the right.
- Lines (`--line`) part things. No shadows, no gradients, no cards inside cards.
- Rows are 36px high. Space between groups is 24px, inside a group 8 or 12px.
- One `--accent` button in a view: the thing people came for. All other buttons are plain.
- A state is a word with a colour (`--good`, `--warn`, `--bad`), never a colour alone.
- Every table has an empty text, every form an error text next to the field.
- Korean breaks between words: `word-break: keep-all` on `body`.

## Page

A bar on top with the name and the main button. Below it filters in one row, then the table over the full width. Details
open on the right (320px) and go below the table on a phone.

## Parts

```css
.button { height: var(--control-height); padding: 0 var(--space-12); border: 1px solid var(--control); border-radius: var(--radius); background: var(--raised); color: var(--text); font: inherit; }
.button:hover { background: var(--surface); }
.button.main { border-color: transparent; background: var(--accent); color: var(--on-accent); }
.button.main:hover { background: var(--accent-hover); }
.field { height: var(--control-height); padding: 0 var(--space-8); border: 1px solid var(--control); border-radius: var(--radius); background: var(--bg); color: var(--text); font: inherit; }
:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
th { color: var(--muted); font-weight: 600; text-align: start; }
th, td { height: 36px; padding: 0 var(--space-12); border-bottom: 1px solid var(--line); }
tr[aria-selected='true'] { background: var(--accent-soft); }
```
