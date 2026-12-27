---
name: design-system
description: Follow the design system of a project, or create one as DESIGN.md and tokens.css. Use when pages should look alike, or the user talks about design tokens, brand, theme or style guide.
---

# Design system

Two files are enough: `tokens.css` has the values, `DESIGN.md` has the rules. A new page needs nothing else.

## If the folder has one

1. Read `DESIGN.md` and `tokens.css`. If they are missing, search the CSS for `--` names and look at two existing screens.
2. Use the names, never the values: `var(--accent)`, not `#0b6b50`.
3. Use the parts that exist before you write a new one. Copy their classes exactly.
4. If something is missing, take the closest value. Only if nothing fits, add one name to `tokens.css` and tell the user.

A page that stands alone gets the whole text of `tokens.css` inside its `<style>`.

## If there is none

Look first at what the project has: colours in the CSS, fonts, the size of buttons. Keep what appears most often. Ask the
user at most two questions: "Which colour is yours?" and "Calm or loud?". Then write both files.

`tokens.css`:

```css
:root {
  color-scheme: light dark;
  --bg: light-dark(#ffffff, #131517);
  --surface: light-dark(#f3f4f5, #1c1f22);
  --text: light-dark(#1a1d20, #e6e8ea);
  --muted: light-dark(#59616a, #a4acb4);
  --line: light-dark(#dadee2, #343a40);
  --accent: light-dark(#1f56b5, #9cbcf5);
  --on-accent: light-dark(#ffffff, #0d1f3f);
  --good: light-dark(#1b6b35, #7bd396);
  --bad: light-dark(#a92a20, #ff9f94);
  --font: system-ui, 'Malgun Gothic', sans-serif;
  --text-s: 14px; --text-m: 16px; --text-l: 20px; --text-xl: 28px;
  --space-4: 4px; --space-8: 8px; --space-16: 16px; --space-24: 24px; --space-48: 48px;
  --radius: 6px;
}
```

`DESIGN.md`, less than 60 lines:

1. **What for**: one sentence about the people and the mood.
2. **Rules**: at most eight. Each can be checked by looking. "One accent button in a view", not "Keep it clean".
3. **Page**: how a page is built, from top to bottom.
4. **Parts**: CSS for button, field, card or row, and the focus ring. Only parts that are used.

## Check

- [ ] `--text` and `--muted` are easy to read on `--bg` and `--surface`, in light and dark (contrast 4.5 or more).
- [ ] `--on-accent` is easy to read on `--accent`, in both.
- [ ] Names say what a value is for (`--muted`), not how it looks (`--grey-3`).
- [ ] No raw colour is left outside `tokens.css`.
- [ ] Never replace an existing `DESIGN.md` or `tokens.css` without asking.
