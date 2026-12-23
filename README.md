# Novifex

A desktop coding agent for the models you run yourself.

**Status: research.** The app is an empty window that proves the Windows build works. There is
no release yet. We are first writing down who this is for, what already exists, and whether it
should be built at all.

## Try the current build

Every commit on `main` builds a Windows installer. Open the latest
[successful run on `main`](https://github.com/Q07K/novifex/actions/workflows/ci.yml?query=branch%3Amain+event%3Apush+is%3Asuccess)
and download `windows-installer` at the bottom of its page. You need to be signed in to GitHub, and
downloads are kept for 14 days.

Do not install a build from a pull request. It can contain code nobody has reviewed.

The installer is not code-signed, so Windows shows a warning when you open it.

## Build it yourself

You need Node.js 24 and Windows 10 or 11, 64-bit.

```sh
npm ci
npm start        # open the app
npm test         # run the tests
npm run build    # write the installer to dist/
```

If PowerShell says that running scripts is disabled, type `npm.cmd` instead of `npm`.

## Take part

- [How to contribute](CONTRIBUTING.md)
- [How we review](docs/reviewing.md)
- [How we release](docs/releasing.md)
- [Report a security problem](SECURITY.md)
- [Code of conduct](CODE_OF_CONDUCT.md)

Issues and pull requests are welcome in English or Korean. 한국어로 남겨 주셔도 됩니다.

## License

[Apache-2.0](LICENSE)
