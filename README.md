English | [한국어](README.ko.md)

# Novifex

A desktop coding agent for the models you run yourself.

**Status: first draft.** The app works from end to end, but few people have used it and there is no
release yet. Expect rough edges, and keep your work in git. It runs only on Windows for now.

You bring a model server that speaks the OpenAI-compatible API, such as llama.cpp, vLLM, LM Studio or
Ollama. Novifex does not come with a model and needs no account.

Novifex's own agent sends your code to the model server you name. If you hand work to Claude Code or
Codex, or connect an MCP server, your code can go there too.

## First steps

1. Open Novifex and give it the address of your server, for example `http://localhost:8080/v1`. It asks
   the server for its models and checks whether the one you pick can use tools.
2. Pick a folder and say what to do.
3. Novifex reads and edits files in that folder by itself. It asks before it runs a command, leaves the
   folder or opens a file that usually holds secrets. You can make it stricter or looser for each chat.

**Commands are not isolated.** A command you allow can do anything your Windows account can do.

The same agent runs in a terminal:

```sh
novifex run "Fix the failing test"
novifex help
```

## Plugins

Novifex takes plugins made for Claude Code from a folder on your computer, under **Extensions**. It uses
their skills, MCP servers and hooks. Hooks are programs that run by themselves at set times, such as
before a tool runs. They follow the rules of Claude Code, so most work unchanged. Novifex does not use
the commands and agents of a plugin. It shows which hooks it cannot run and why.

**Hooks run with your rights**, also in chats that can only look. Novifex shows each command before you
turn a plugin on, and asks again when the hooks have changed.

## Try the current build

Every commit on `main` builds a Windows installer. Open the latest
[successful run on `main`](https://github.com/Q07K/novifex/actions/workflows/ci.yml?query=branch%3Amain+event%3Apush+is%3Asuccess)
and download `windows-installer` at the bottom of its page. You need to be signed in to GitHub, and
downloads are kept for 14 days.

Do not install a build from a pull request. It can contain code nobody has reviewed.

The installer is not code-signed, so Windows shows a warning when you open it.

## Build it yourself

You need Windows 10 or 11, 64-bit, and:

- [Node.js 24](https://nodejs.org/)
- [Rust](https://rustup.rs/). `rustup` picks the right version by itself
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with
  "Desktop development with C++"

```sh
npm ci
npm start        # open the app
npm run dev      # open the screens in a browser, with the real engine behind them
npm test         # run the tests
npm run lint     # check the Rust style and common mistakes
npm run build    # build the installer and print where it is
```

If PowerShell says that running scripts is disabled, type `npm.cmd` instead of `npm`.
The first build compiles every Rust dependency and takes a few minutes.

## Take part

What helps most right now is hearing from people who run their own models. Tell us which model and
server you use, and where today's coding tools let you down, in
[Discussions](https://github.com/Q07K/novifex/discussions). Leave out private code and internal addresses.

- [How to contribute](CONTRIBUTING.md)
- [How it should look](design/README.md)
- [How we review](docs/reviewing.md)
- [How we release](docs/releasing.md)
- [Report a security problem](SECURITY.md)
- [Code of conduct](CODE_OF_CONDUCT.md)

Issues and pull requests are welcome in English or Korean. 한국어로 남겨 주셔도 됩니다.

## License

[Apache-2.0](LICENSE). The bundled fonts, [Pretendard](src/fonts/pretendard/LICENSE.txt) and
[D2Coding](src/fonts/d2coding/LICENSE.txt), are under the SIL Open Font License.
