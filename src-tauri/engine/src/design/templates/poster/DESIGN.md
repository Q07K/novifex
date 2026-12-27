# Design: Poster

For pages that announce one thing: an event, a launch, a campaign, a shop that opens. Loud and simple. It must work from
across the street.

## Rules

- All values come from `tokens.css`. Never write a raw colour, size or font.
- One message fills the first screen: at most eight words in `--text-2xl`, set tight (`line-height: 1`), to the left.
- One field in `--surface` (yellow) with `--on-surface` on it. Everything else is black and white. No other colours, no gradients, no shadows.
- Corners are square. Lines are 3px and in `--line`. Blocks touch each other or stand far apart, nothing in between.
- Facts stand in a table with thick lines: when, where, how much. People look for these first.
- One button, 56px high, repeated at the end of the page. No second choice next to it.
- Headings use `--font-head` with `font-weight: 900`. Text is 18px.
- Korean breaks between words: `word-break: keep-all` on `body`.

## Page

The message on the yellow field over the full width. Then the facts. Then at most three short blocks that answer: what
happens, who is there, how do I get in. Then the button again.

## Parts

```css
.loud { background: var(--surface); color: var(--on-surface); padding: var(--space-48) var(--space-24); }
h1 { font: 900 var(--text-2xl)/1 var(--font-head); }
.button { display: inline-flex; align-items: center; height: var(--control-height); padding: 0 var(--space-32); border: 3px solid var(--accent); background: var(--accent); color: var(--on-accent); font: 700 var(--text-m)/1 var(--font); text-decoration: none; }
.button:hover { border-color: var(--accent-hover); background: var(--accent-hover); }
.facts div { display: grid; grid-template-columns: minmax(80px, 1fr) 3fr; padding: var(--space-16) 0; border-top: 3px solid var(--line); }
:focus-visible { outline: 3px solid var(--accent); outline-offset: 3px; }
.loud :focus-visible { outline-color: var(--on-surface); }
```
