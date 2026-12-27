---
name: make-variants
description: Make three clearly different designs of one page to choose from. Use when the user wants options, variants, directions or does not know yet how it should look.
needs: design
---

# Make variants

Variants help only if they answer different questions. The same page in three colours is one variant.

## 1. Choose three directions

Say what stays the same in all of them: the content, the words, the main button. Then give each direction one idea for the
layout. Take three different lines from this list:

- **Table**: everything in rows, dense, read like a list.
- **One number**: the most important value fills the top, the rest is small below.
- **Two sides**: a list on the left, details on the right.
- **Story**: one column of text and pictures, read from top to bottom.
- **Steps**: one question at a time, with a way back.
- **Poster**: very large words, one colour field, one button.
- **Board**: columns for states, things move from left to right.

Write one line for each: name, layout idea, what it is best at, what it gives up. Example:

> A "Ledger" - table with all orders. Best for packing fast. Gives up: no overview of the week.

## 2. Build them

- Same content in all three. Copy the words exactly.
- Each one is a complete page of its own, not a part.
- If you have the tool `artifact`, make three with the names `orders-a`, `orders-b`, `orders-c`. Otherwise write three HTML files.
- Change at least three of these from one to the next: layout, size of the largest text, density, shape of the corners,
  where the accent stands.
- If the folder has `DESIGN.md` or `tokens.css`, keep its colours and fonts in all three and change only the layout.
- Finish one before you start the next. Repair what the checks find.

## 3. Let the user choose

End with a short table and one recommendation:

| | Best at | Gives up |
| --- | --- | --- |
| A | ... | ... |

"I would take B, because ... Which one shall I work out? You can also mix: the table of A with the top of B."

Do not go on before the user has chosen.

## Check

- [ ] In a small picture, the three pages look different.
- [ ] The words are the same everywhere.
- [ ] Every page works alone, on a phone, and in light and dark.
- [ ] You gave one recommendation with a reason.
