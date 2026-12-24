# How we release

Versions follow [Semantic Versioning](https://semver.org/). Before 1.0, a minor version may break things.

## Steps for the maintainer

1. Open a pull request titled `chore: release 0.2.0` that sets the version:
   `npm version 0.2.0 --no-git-tag-version`
2. Merge it once CI is green.
3. Tag that commit on `main` and push the tag:

   ```sh
   git switch main
   git pull --ff-only
   node -p "require('./package.json').version"
   git tag v0.2.0
   git push origin v0.2.0
   ```

   Stop if the pull fails or the printed version is not the one you are about to tag. A pushed tag
   cannot be moved or deleted.

The [release workflow](../.github/workflows/release.yml) then checks that the tag matches
`package.json` and is on `main`, builds the installer, installs and opens it once, records where it
was built, and publishes a GitHub release with notes made from the merged pull requests.

Use a version such as `0.2.0-beta.1` for a pre-release.

The files and tag of a published release cannot be changed. If something is wrong, release a new version.
You can still correct the notes.

## If a release fails

- **A passing problem, such as a network error:** open the run and choose **Re-run failed jobs**.
- **The tag or the code is wrong:** leave the tag alone, fix it in a pull request, and release the
  next patch version.

## Check a download

Each release has a `SHA256SUMS` file and a signed build record. With the
[GitHub CLI](https://cli.github.com/):

```sh
gh attestation verify Novifex_0.2.0_x64-setup.exe --repo Q07K/novifex
```

This proves the file was built by this repository's workflow. It does not replace code signing.

## Code signing

The installer is not signed yet, so Windows SmartScreen warns people who download it, and Smart App
Control may block it. We will look into signing once there is a release worth installing.
