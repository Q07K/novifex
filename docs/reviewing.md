# How we review

Approve a change when it clearly leaves the project better, even if it is not perfect. Facts and
measurements outweigh taste.

## What to check, in order

1. **Direction.** Does it solve an accepted problem? If not, stop here and say so kindly.
2. **Security.** Read the whole diff with the list below in mind, before anything runs.
3. **Behaviour.** Does it do what it claims? The CI run has an installer and a screenshot. Try a
   build from someone you do not know only in Windows Sandbox or a virtual machine.
4. **Tests.** Would they fail without the change?
5. **Simplicity.** Is there less code that does the same? Is anything built for a need we do not have?
6. **Names and docs.** Will the next reader understand it?

Formatting and personal style are not reasons to block a change.

## Look twice at these

- Running commands, reading or writing files, and anything that decides what is allowed
- Anything the page can call in Rust: Tauri commands, events, plugins and `src-tauri/capabilities/`
- Navigation, new windows, permission handlers and custom protocols
- Text from a model, a repository or a web page that reaches a command, a path or HTML
- API keys and conversations: where they are stored, logged or sent
- `.github/`, `scripts/`, `package.json`, `Cargo.toml`, both lock files, `build.rs`, `tauri.conf.json`,
  `deny.toml` and `rust-toolchain.toml`
- `AGENTS.md`. AI tools follow it as instructions
- `.siloroot/shared/conventions/`. SiloRoot gives these files to the maintainer's AI tool as
  instructions when a session starts. Read them before you open an AI tool on the branch

CI does not start on an outside pull request until the maintainer approves the run. Read the files
above first, then choose **Approve workflows to run**.

## For visible changes

- It works with the keyboard alone, and you can see what is focused.
- Text stays readable at 200% zoom, in a narrow window, in light and dark, and in a Windows contrast theme.
- Korean text fits. Pressing Enter while composing Korean does not send or submit.
- Colours, type sizes, spacing and corners come from the [design system](../design/README.md).
- If `design/novifex.fig` changed, run `npm run design` on the branch. It should change nothing. Compare the
  pictures too, because Git cannot show what moved inside the file.

## Writing comments

Start each comment with its weight, so the author knows what is required:

| Label | Meaning |
|---|---|
| **Must** | Blocks the merge. Name the file and line, and what goes wrong |
| **Should** | Fix it or explain why not |
| **Nit** | Optional. The author decides |
| **Question** | You want to understand, not to ask for a change |

Comment on the code, not the person. Give the reason, not only the request.

## Before merging

- CI is green and every conversation is resolved.
- The title reads well as a commit subject, because it becomes one.
- The description says how the change was checked.
- If the title has `!`, the pull request has the `breaking` label, so the release notes show it first.
- If the status or "Take part" text in `README.md` changed, `README.ko.md` says the same. The maintainer
  does this when the author does not write Korean.

GitHub does not let authors approve their own pull requests. While there is one maintainer, `main`
requires a pull request and green CI but no approval. The maintainer reads their own diff against
this page before merging and does not call that a review. Once a second maintainer joins, one
approval becomes required.
