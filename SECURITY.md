# Security

## Report a problem

Use [private vulnerability reporting](https://github.com/Q07K/novifex/security/advisories/new).
Please do not open a public issue, discussion or pull request.

Tell us which version you used, the steps, and what an attacker gains. Remove API keys and private
code first. You may write in English or Korean.

We aim to reply within a week, tell you whether we agree, and credit you in the advisory if you
like. One person maintains this project, so we cannot promise a fix date. There is no bug bounty.

## Supported versions

Only the latest release gets fixes. There is no release yet, so for now that means `main`.

## What counts

The app asks before it runs a command, but it does not isolate commands. A command the user allowed can do
anything the user's Windows account can do.

**In scope**

- A repository, web page or model reply that makes the app act without the permission the user gave
- Reading or writing files outside the folder the user opened
- API keys or conversations reaching someone they should not
- A page breaking out of the web view, or calling Rust code it was not allowed to call
- A way to tamper with the build, the installer or a release

**Out of scope**

- Damage from a command the user read and approved
- Attacks that already need control of the user's Windows account
- Problems in a model server you run, unless Novifex causes them
- Scanner output without a way to show the problem
