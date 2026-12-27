# Design: Pocket

For apps people open many times a day, with one hand, on a phone. Soft and clear. The next thing to do is always in reach
of the thumb.

## Rules

- All values come from `tokens.css`. Never write a raw colour, size or font.
- White rounded cards (`--surface`, `--radius-large`) on a tinted page (`--bg`). Inside a card nothing has a frame of its own.
- Everything people press is at least 48px high and wide. The main button spans the whole width at the bottom.
- One question or one task on a screen. The title says it in a whole sentence, in 24px.
- Text is 16px. `--muted` in 13px only for one short line under a title.
- `--accent` marks what can be pressed and what is chosen, nothing else.
- After every step the screen says what happened, and offers to undo it.
- Every list has an empty state that says what to do first.
- Korean breaks between words: `word-break: keep-all` on `body`.

## Page

At most 480px wide, in the middle on larger screens. Title on top, then cards, then the bar with two to four places at the
bottom. Space between cards is 12px, inside a card 16 or 24px.

## Parts

```css
.card { padding: var(--space-16); border-radius: var(--radius-large); background: var(--surface); box-shadow: var(--shadow); }
.button { min-height: var(--control-height); padding: 0 var(--space-24); border: 0; border-radius: var(--radius); background: var(--accent); color: var(--on-accent); font: 600 var(--text-m)/1.2 var(--font); }
.button:hover { background: var(--accent-hover); }
.button.soft { background: var(--accent-soft); color: var(--text); }
.row { display: flex; align-items: center; gap: var(--space-12); min-height: 64px; }
.field { width: 100%; min-height: var(--control-height); padding: 0 var(--space-16); border: 1px solid var(--control); border-radius: var(--radius); background: var(--surface); color: var(--text); font: inherit; }
:focus-visible { outline: 3px solid var(--accent); outline-offset: 2px; }
```
