# Contributing to Novifex

Thanks for helping. English and Korean are both fine. 한국어로 쓰셔도 됩니다.

## Where to start

| You want to | Do this |
|---|---|
| Ask a question | Post in [Q&A](https://github.com/Q07K/novifex/discussions/categories/q-a) |
| Report a bug | Open a [bug report](https://github.com/Q07K/novifex/issues/new/choose) |
| Suggest a feature | Open a feature request and wait for the `accepted` label before writing code |
| Change how it looks | Read [design/README.md](design/README.md). Discuss a new screen in an issue first |
| Fix a bug, a typo or the docs | Open a pull request. No issue needed if the fix is small |
| Point out a confusing page | Open a documentation issue, or fix it in a pull request |
| Report a security problem | Follow [SECURITY.md](SECURITY.md). Never open a public issue |

Issues labelled `accepted`, `help wanted` or `good first issue` are free to take. Leave a comment so
two people do not do the same work. [How we handle issues](docs/triage.md) explains the labels.

The maintainer keeps project notes, such as the roadmap and decisions, in `.siloroot/shared/`. They
are written in Korean with a tool called SiloRoot. You do not need that tool to contribute. The folder
has its own `issues/` and `ideas/`, but bug reports and feature requests belong in GitHub issues.

## Set up

Only changing documentation? Skip this section and edit the file on GitHub. Give the pull request a
title like "docs: fix a broken link", because CI checks it. The checks run once the maintainer approves them.

Install the tools listed under [Build it yourself](README.md#build-it-yourself).
[Fork the repository](https://github.com/Q07K/novifex/fork), then clone your fork:

```sh
git clone https://github.com/YOUR-NAME/novifex.git
cd novifex
git remote add upstream https://github.com/Q07K/novifex.git
npm ci
npm test
npm start
```

If PowerShell says that running scripts is disabled, type `npm.cmd` instead of `npm`.

## Find your way around

The app and the command line program share one engine. The app starts `novifex serve` and exchanges JSON
lines with it, so everything the app can do goes through the messages in `wire`.

| Folder | What it does | May use |
|---|---|---|
| `src-tauri/rules` | Decisions without files or network: what to ask, when to shorten a chat | nothing of ours |
| `src-tauri/model` | Talks to the model server | `rules` |
| `src-tauri/engine` | Chats, tools, files and settings. Only `Desk` is public | `rules`, `model`, `wire` |
| `src-tauri/wire` | The messages between the engine and its users | nothing of ours |
| `src-tauri/cli` | The program `novifex` | `engine`, `wire` |
| `src-tauri/src` | The window. It passes messages on and knows nothing about models | `wire` |
| `src` | The screens, in Vue | the messages in `wire` |

`npm run fake-model` starts a model server that follows a script. Use it to try the app without a model.

## Make a change

1. Branch from an up-to-date `main`. Name the branch after the change, such as
   `fix/lost-reply` or `docs/setup`.
2. Change one thing. Leave unrelated cleanup for another pull request. If you cannot explain the
   change in a few sentences, split it.
3. For code, add a test that fails without your change. If a test is not practical, say why in the pull request.
4. For code, run `npm test` and `npm run lint`, then try the change in the app.
5. Open a pull request and fill in the template. Use a draft while you are still working.

Nobody pushes to `main` directly, including the maintainer. Every change goes through a pull
request, passes CI, and is squashed into one commit.

## Pull request titles

The title becomes the commit subject on `main`, so CI checks it. We use
[Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/):

```text
type(scope): what changes, in the imperative
```

- Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`
- The scope is optional and lowercase.
- Add `!` before the colon if users must change something: `feat(settings)!: rename the config file`
- 72 characters at most, no full stop at the end.
- If English is hard, write the part after the colon in Korean. The maintainer translates it before merging.

Commits inside your branch can be named however you like.

## What we will probably not merge

- Features without an `accepted` issue
- Large refactors nobody asked for, or changes that only restyle code
- New dependencies without a clear reason. Explain what it saves and what it adds. CI allows only the
  licenses in `src-tauri/deny.toml`
- Several unrelated changes in one pull request
- Code you cannot license under Apache-2.0

## Using AI tools

This project is a coding agent, so using one here is welcome. You are still the author:

- Read, run and understand everything you submit. Be ready to explain any line without asking the tool.
- Say so in the pull request if AI wrote a substantial part of the code or the description.
- Answer review questions yourself. Korean is fine, so there is no need to translate. If you use a
  translation tool, please keep your original text below it.
- Do not let an agent open issues or pull requests on its own. It may post for you only after you have
  read exactly what it will post. Dependabot is the one exception.

We may close contributions that ignore this. The maintainer follows the same rules.

## Review

[docs/reviewing.md](docs/reviewing.md) explains what reviewers look at. We aim to give a first
reply within a week. This is a goal, not a promise: one person maintains the project in spare time.
If a week passes without a reply, leave a comment. That helps.

If we ask for something and hear nothing for two weeks, we may close the pull request. Leave
a comment when you are ready and we will reopen it.

## Decisions

The maintainer, [@Q07K](https://github.com/Q07K), makes the final call and explains it in the
issue or pull request. People who contribute steadily and review well may be invited to become
maintainers.

## License

Contributions are licensed under [Apache-2.0](LICENSE), as section 5 of the license describes.
There is no separate agreement to sign.
