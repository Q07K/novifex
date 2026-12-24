# How we handle issues

One person reads every issue in spare time. [CONTRIBUTING.md](../CONTRIBUTING.md#review) says when to
expect a reply.

New issues start with `needs triage`. The maintainer reads them, removes that label and picks one:

- **Yes.** Add `accepted`. Anyone may take it.
- **Something is missing.** Add `needs info` and ask for it. After two weeks without an answer we may
  close the issue. Reply and we will reopen it.
- **Not sure yet.** Add `needs decision`. Please do not start a pull request.
- **No.** Close it and give the reason in a sentence or two.

## Labels

| Label | Meaning |
|---|---|
| `bug`, `enhancement`, `documentation` | What kind of issue it is |
| `needs triage`, `needs info`, `needs decision` | What it is waiting for |
| `accepted` | We want this. Pull requests are welcome |
| `help wanted` | Accepted, and the maintainer will not get to it soon |
| `good first issue` | Accepted, small and explained. See below |
| `duplicate`, `wontfix` | Why it was closed |
| `accessibility`, `breaking`, `security` | Needs extra care. Never open or label a public issue for a hole that is not public yet: follow [SECURITY.md](../SECURITY.md) |
| `dependencies` | Added by Dependabot |

## Good first issue

Use this label only when the issue says what is wrong, which file to look at and how to check the
result, and when a newcomer could finish it in an afternoon.
