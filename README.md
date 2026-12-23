English | [한국어](README.ko.md)

# Novifex

A desktop coding agent for the models you run yourself.

**Status: research.** The app is an empty window that proves the Windows build works. There is
no release yet. We are first writing down who this is for, what already exists, and whether it
should be built at all. It runs only on Windows for now and is not ready for real work.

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

[Apache-2.0](LICENSE). The bundled font, Pretendard, is under the
[SIL Open Font License](src/fonts/pretendard/LICENSE.txt).
