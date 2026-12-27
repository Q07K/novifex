---
name: picture-to-code
description: Turn a picture, a screenshot, a sketch, a canvas drawing or a written description of a screen into HTML and CSS. Use when the user shows or describes how something should look.
needs: design
---

# From a picture to code

Measure first, write second. Most mistakes come from guessing the layout while writing.

## 1. Write down what is there

List it before any code. If you only have a description or a list of shapes, use that. If you cannot see the picture, say so and ask what is in it. Mark what you guess with "?".

- **Frame**: width and height, phone or desktop.
- **Blocks**: from the outside in, with direction and size. One line for each.
- **Text**: every word exactly as it stands, with size and weight.
- **Colours**: background, text, second text, line, accent. At most eight.
- **Repeated**: what appears more than once is one part with several contents.

Example:

```
Frame 390 x 844, phone, light
- column, padding 16, gap 12, background #eaf0f8
  - title "Three plants are thirsty", 24 bold
  - card, white, radius 24, padding 16
    - row x3: icon 40, name 16 bold + note 13 grey, button "Done"
  - button, full width, 52 high, blue #2456c7, white text
```

## 2. Turn it into layout

- A line of things is `display: flex` with `gap`. A stack is `display: grid` with `gap`. Never use `position: absolute` for layout.
- Coordinates become gaps: things at y 100, 164, 228 with height 52 are a stack with `gap: 12px`.
- The widest block gets `max-width`, not `width`. Inside, sizes come from the content.
- Round to 4px: 13 becomes 12, 23 becomes 24. Pictures are never exact.
- Colours become names in `:root`. If the folder has `tokens.css`, use the closest name there instead.
- Text stays text. Icons are inline SVG, simple and in one style.

## 3. Write

One complete HTML file. If you have the tool `artifact`, use it. If the project has components of its own, build with them.
Add what a picture cannot show: hover, focus, the empty and the error state, and what happens on another width.

## Check

- [ ] Every word of the picture is there, nothing was invented.
- [ ] The order and the distances between blocks fit the list from step 1.
- [ ] No absolute positions, no fixed height for text.
- [ ] It works 360px wide and 1280px wide.
- [ ] If the checks found something, it is repaired.

Tell the user which parts you guessed, so that they can correct them.
