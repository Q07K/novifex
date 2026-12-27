---
name: improve-page
description: Make an existing page or screen look better without breaking it. Use when the user says it looks bad, boring, crowded, old or unprofessional, or asks for polish.
needs: design
---

# Improve a page

Change little, in the order that helps most. Never rewrite a page that works.

## 1. Look

Read the page and its CSS. If you have the tool `check_design`, run it on both. Then write down at most five problems, the
worst first. Name each one so that it can be seen:

- Bad: "The hierarchy is weak."
- Good: "Four things have the same size and weight, so nobody sees the total first."

## 2. Repair in this order

1. **Reading**: contrast, text of at least 16px, `line-height` 1.5 to 1.7, lines of at most 70 characters.
2. **Order**: one thing is clearly the largest. Make the others smaller or lighter, not this one louder.
3. **Space**: things that belong together stand close (8px), groups stand apart (24 or 32px). Use only 4, 8, 12, 16, 24, 32, 48.
4. **Lines**: align everything to few left edges. Remove boxes inside boxes, then lines, then shadows.
5. **Colour**: one accent, the rest greys. Red, amber and green only for states, always with a word.
6. **States**: hover, focus, off, empty, loading, error.
7. **Phone**: one column under 720px, buttons at least 44px high.

Stop when the five problems are gone.

## 3. How to change

- Use small edits. Keep names of classes, ids and `data-` attributes, because scripts need them.
- Change a value where it is defined. If a colour is used ten times, make it a `--name` first.
- Do not change words, unless the user asked. Suggest them at the end.
- Do not add a library or a web font.

Example. Before:

```css
.total { font-size: 16px; color: #999; border: 1px solid #ccc; box-shadow: 0 2px 8px #0003; padding: 13px }
```

After:

```css
.total { font-size: 28px; font-weight: 600; color: var(--text); padding: 16px 0 }
```

It is large now because it matters, and it needs no box.

## Check

- [ ] Every one of the five problems is gone. Say how.
- [ ] Nothing the page could do before is lost.
- [ ] The checks find nothing new, if you have them.
- [ ] You changed less than half of the lines.

Tell the user: what was wrong, what you changed, and one thing you would do next.
