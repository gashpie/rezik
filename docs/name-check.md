# The name of the project: from Vojeto to Rezik

Checked on 2026-11-26, before the first public release (milestone 5, P1). The decision belongs to
the maintainer.

## Found

| Where | What | How it was checked |
| --- | --- | --- |
| GitHub, `MTG-Thomas/vojeto` | **Another software project called Vojeto**: a userspace networking companion for Nebula overlays, written in Go, AGPL-3.0, public, created 2026-10-04, last push 2026-11-07, 1 star. Its README explains the name the same way (Esperanto, "a little path"). | `gh search repos`, its README |
| GitHub, user `vojeto` | An account with no public repository, created 2025-02-08. The organisation name `vojeto` is therefore taken. | GitHub API |
| `vojeto.com`, `vojeto.net` | Both registered since 2009-11-15, renewed until 2027-11-15, by somebody else. `vojeto.com` answers with an error page; what it is used for is not known. | RDAP |
| `vojeto.org`, `.app`, `.io`, `.dev`, `.eu` | Not registered. | RDAP (404) |
| `vojeto.sk`, `vojeto.cz` | Do not resolve; their registries were not asked. | DNS |
| crates.io, npm, PyPI, Flathub (`org.vojeto.app`) | The name is free. | their APIs (404) |
| Trademarks | Web searches found no mark "Vojeto". The nearest are "Mojeto" (beverages, a pending US filing of 2024) and several "Vojo". | two web searches |

## Not checked

The official registers (EUIPO eSearch, the Slovak office ÚPV SR, USPTO, WIPO Global Brand Database)
were **not** searched directly: they need a browser session. The line about trademarks above rests on
web searches and on aggregators only, so it does not prove that no mark exists.

## What it means

- The other Vojeto is a different kind of software (networking, not machines), small and young. Two
  public projects of one name on GitHub confuse searches, and neither has a registered mark that was
  found. It was public first, by about six weeks.
- The application identifier `org.vojeto.app` suggests the domain `vojeto.org`, which is free today and
  is not owned by the project.

## Decision

On 2026-11-26 the maintainer decided to **change the name**, and proposed **Rezik**, from the Slovak
"rezať" (to cut). It was checked the same day, the same way:

| Where | What |
| --- | --- |
| GitHub repositories | 49 with "rezik" in the name, all personal and tiny (the largest has 2 stars); no software project called Rezik was found. |
| GitHub, user `rezik` | A personal account of 2014 with no public repository, so an organisation `rezik` cannot be made; the project needs another name there (the repository `rezik` under the maintainer's account is possible). |
| `rezik.com`, `rezik.net` | Registered by somebody else. |
| `rezik.org`, `.app`, `.dev`, `.io`, `.eu` | Not registered. `.sk`, `.cz`, `.pl` do not resolve. |
| crates.io, npm, PyPI | The name is free. |
| Trademarks | One web search found no mark "Rezik"; the nearest are "Rezify", "Rezio", "Rezzie" and "Rezku", all for other software. The official registers were not searched, as above. |

Other names that were free everywhere they were looked for, in case they are needed: Frezilo, Tajlilo,
Strihlo, Lumfrezo.

What the change did: the program, its binary (`rezik-app`), the identifier (`org.rezik.app`), the
configuration file (`rezik.toml`), the variables (`REZIK_MODE`, `REZIK_CONFIG`) and the project files
(`.rezik`, the format `rezik-project`) have the new name. A project saved under the old name
(`.vojeto`, `vojeto-project`) still opens. The records of earlier milestones were renamed with the rest,
except the run logs of the experiments.

Left to the maintainer: renaming the repository on GitHub, and the configuration on the laser
computer (`~/.config/org.vojeto.app/vojeto.toml` and `run.sh` with `VOJETO_CONFIG` are not read any more).

## The trademark registers, 2026-11-28

Asked by the maintainer before the release, searched by a program and not in a browser.

| Register | Result |
| --- | --- |
| USPTO (the search service of `tmsearch.uspto.gov`) | **No mark**, live or dead, with the word "Rezik", with words that begin with it, or with "Rezic", "Rezyk", "Rezick", "Rezzik". The same query finds the four marks "LightBurn", so it does search. |
| EUIPO and TMview | **Not searched.** The service refuses a program (a protection against robots). |
| ÚPV SR (`wbr.indprop.gov.sk`) | **Not proven.** Two queries for "rezik*" answered that there is no record, and every other query, also for marks that exist, answered with an error page, so the answer cannot be trusted. |

So the name is clear in the register of the United States, and unchecked in the European and the Slovak
one. The maintainer released with this knowledge.
