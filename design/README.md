# Design

The design system and the screens of Novifex live in one [OpenPencil](https://github.com/open-pencil/open-pencil)
file, [`novifex.fig`](novifex.fig). Change them there. The app does not follow every
screen yet, so the screens are proposals to discuss, not a promise of features. Names and numbers in them are examples.

| Page in the file | What it holds |
|---|---|
| Design system / Foundations | Type, colours, spacing and corners ([picture](previews/foundations.png)) |
| Design system / Components | Buttons, fields, badges, a diff, an approval, a dialog ([picture](previews/components.png)) |
| Design system / Controls | More buttons, switches, search, menus, banners ([picture](previews/controls.png)) |
| Design system / Windows and lists | Title bar, conversation list, tabs, rows, cards, dialogs ([picture](previews/windows-and-lists.png)) |
| Design system / Conversation | Messages, steps, message box, approvals, checks ([picture](previews/conversation-parts.png)) |
| Design system / Code and design | Changed files, notes, picking on a page, canvas ([picture](previews/code-and-design.png)) |
| Design system / Icons | The icons the components use |
| Design system / Rules | How to use all of this ([text](rules.md)) |
| App / 1 Start and models | Connecting, new conversation, model servers, evaluation ([picture](previews/app-1-start.png)) |
| App / 2 Conversation | Working, approvals, context, side chat, forks, subagents ([picture](previews/app-2-conversation.png)) |
| App / 3 Windows | Split panes, a separate window, the terminal ([picture](previews/app-3-windows.png)) |
| App / 4 Code changes | Review, commit, worktrees ([picture](previews/app-4-code.png)) |
| App / 5 Design | Preview, browser, canvas, checks, library, artifacts ([picture](previews/app-5-design.png)) |
| App / 6 Extensions and settings | Extensions, permissions, memory, general ([picture](previews/app-6-settings.png)) |

Each screen has one row. The first frame is the normal state. The frames to its right are other states, such as empty or
failed. The screens are drawn in light. To see one in dark, select its frame and set the variable mode to dark.

Every colour, size and font is a variable in the file. Each colour has a light and a dark value. Icon sizes, the
reading width and the shadow of the dialog are also typed into the drawings, so change both.

![Buttons, fields, badges, a diff, an approval and a dialog in light and dark](previews/components.png)

## Open the file

Open <https://cloud.openpencil.dev/> in Chrome or Edge, choose to use it without an account, and open
`design/novifex.fig`. OpenPencil also has an app for Windows, macOS and Linux. An unrelated project, now called
OP Studio, used the same name.

## Change the design

1. Change `novifex.fig` in OpenPencil and save it. If the browser downloads a copy, put that copy in place of
   `design/novifex.fig`. Values are in the **Variables** window.
   Give a size or a font the same value in light and dark.
   Do not make text bolder or lighter inside a copy of a component, because step 2 undoes it. Add a state to the
   component instead, like `Chat row/Done selected`.
2. Run `npm run design`. It writes `tokens.json`, `rules.md`, the pictures and `src/tokens.css` from the file, and
   takes 4 to 8 minutes. The first run also downloads OpenPencil's command-line tool, which takes about 230 MB on
   disk. OpenPencil leaves old colours and sizes on pages you did not open. The command corrects them in
   `novifex.fig` too, so open the file again afterwards.
3. Run `npm test`. It checks the contrast and the 4px grid, and that you did step 2.
4. Look at the pictures, then commit everything together.

Do not edit those four by hand. The next run replaces them.

Git cannot merge two versions of a `.fig` file. Say in an issue that you are working on it, and keep the change
small. If someone else's change lands first, take their file and make yours again.

No OpenPencil? Describe the change or attach a sketch to an issue.

## What is not in the file

Shadows, motion, `z-index` and the fallback fonts are in [`scripts/design.mjs`](../scripts/design.mjs), because an
OpenPencil variable cannot hold them. The components are drawings. The app does not have code for them yet.

## License

Design files are under [Apache-2.0](../LICENSE), like the code. The icons are from Lucide, under the
[ISC and MIT licenses](LICENSE-lucide.txt). [Pretendard](../src/fonts/pretendard/LICENSE.txt)
and [D2Coding](../src/fonts/d2coding/LICENSE.txt) are under the SIL Open Font License. Do not add an icon, font or picture without a
license that allows this.
