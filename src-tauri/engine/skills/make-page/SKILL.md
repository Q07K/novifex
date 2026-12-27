---
name: make-page
description: Build a good-looking web page or screen from a short brief. Use for a landing page, dashboard, form, app screen, article or any single HTML page.
needs: design
---

# Make a page

Decide first, then write. A page looks generic when nobody decided anything.

## 1. Decide

Write these five lines to the user before any code:

- **For**: one person, and what they do on this page.
- **First**: the one thing they must see or press first.
- **Order**: the blocks of the page from top to bottom, at most five. Every block does another job.
- **Look**: two words, such as "calm, dense" or "loud, simple", and one accent colour that fits the subject.
- **Words**: the real title and the text of the main button.

If the folder has `DESIGN.md` or `tokens.css`, read them now. Their rules win over this skill.

## 2. Write

Make one complete HTML file with the CSS inside. If you have the tool `artifact`, use it. Otherwise write a file.

- Start with tokens: `--bg --surface --text --muted --line --accent --on-accent`, each with `light-dark(light, dark)`. After that use only `var(--name)`.
- Four or five text sizes: 14, 16, 20, 28, 44px. Text you read is 16px or more.
- All spacing from 4, 8, 12, 16, 24, 32, 48, 80px. Much space between blocks, little inside.
- One accent. It marks the main button, links and the chosen item. Everything else is text, muted text and lines.
- Real words and numbers from the subject. Never "Lorem ipsum", never "Feature one".
- No pictures from the web. Use inline SVG, a large word, a table or a real piece of the product.
- One column on a phone: `@media (max-width: 720px)`.

```html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Orders today</title>
<style>
:root { color-scheme: light dark;
  --bg: light-dark(#fbfcfb, #131715); --surface: light-dark(#f0f3f1, #1b211e);
  --text: light-dark(#17201c, #e4eae6); --muted: light-dark(#55625b, #a3b0a9);
  --line: light-dark(#d8dfdb, #333d38);
  --accent: light-dark(#0b6b50, #6fd0ae); --on-accent: light-dark(#ffffff, #06231a); }
* { box-sizing: border-box; margin: 0 }
body { background: var(--bg); color: var(--text); font: 16px/1.6 system-ui, 'Malgun Gothic', sans-serif; word-break: keep-all }
main { max-width: 960px; margin: 0 auto; padding: 48px 24px }
h1 { font-size: 28px; line-height: 1.25 }
button { min-height: 44px; padding: 0 16px; border: 0; border-radius: 4px; background: var(--accent); color: var(--on-accent); font: inherit }
button:hover { filter: brightness(1.1) }
button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px }
</style>
</head>
```

## 3. Avoid

These make a page look made by a machine: purple gradients, three equal cards with icons, a badge above the title, centred
text everywhere, shadows on everything, emoji as icons, big words such as "Unleash" or "Seamless".

## 4. Check

- [ ] The first thing to see is the one you decided.
- [ ] `lang` is the language of the text.
- [ ] Every button and field has a name, `:hover` and `:focus-visible`.
- [ ] Text is easy to read in light and dark.
- [ ] Nothing is wider than 360px on a phone.
- [ ] If the checks found something, it is repaired.

Then tell the user in two sentences what you made and what you left open.
