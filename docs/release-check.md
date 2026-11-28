# The repository before it becomes public

Checked on 2026-11-26 (milestone 5, P6), over all 88 commits of the history and the files of today.
Nothing was rewritten. The decisions belong to the maintainer.

## Looked for

| What | How | Found |
| --- | --- | --- |
| Secrets: private keys, tokens of GitHub, AWS and Slack, passwords, API keys | `git log -p -G` over the whole history | None. The only match is `GH_TOKEN: ${{ github.token }}` in `release.yml`, which is the token that GitHub gives a run, not a secret of the repository. |
| Private paths (`/home/...`, mount points), the name of the workstation or of the account | the same, and `git grep` | None, in no commit. |
| E-mail addresses in files | `git grep` | None. |
| Addresses of a private network | `git grep` | `192.168.0.1` in the answer of the laser to `$I` and in a test of the configuration; both are examples and lead nowhere. |

## What becomes public and should be known

- **The author of every commit**: the name and the e-mail address of the maintainer, as git recorded
  them. They are part of the history and cannot be taken out without rewriting it.
- **The lines `Co-Authored-By: Claude ...`** in 54 commit messages.
- **The MAC address and the name of the WiFi access point of the laser** (`docs/machines/laser.md` and
  `crates/machine/src/fake/laser_info.txt`, the answer of the machine to `$I`). It identifies one
  device and gives no access to it. It can be replaced by a made-up one in the files of today; the
  history would keep the real one.
- **The records of the checks on the real laser** (`docs/acceptance/`), with the name of the maintainer
  as the one who signed them, and the system of the laser computer.
- **The old name**: the history, `docs/name-check.md` and the code that still reads old projects say
  that the project was called Vojeto.

## Left to the maintainer

- The MAC address: the maintainer decided on 2026-11-28 to leave it in the files.
- The repository was renamed to `rezik` and made public, the tag `v0.1.0` pushed and the release
  published on 2026-11-28 (milestone 5, P7).
- Of the official trademark registers only USPTO was searched for the name Rezik (`docs/name-check.md`).
