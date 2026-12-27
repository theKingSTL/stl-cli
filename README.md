# stl

**A shared vocabulary for you and your AI agents.**

[![CI](https://github.com/theKingSTL/stl-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/theKingSTL/stl-cli/actions/workflows/ci.yml)
[![PyPI](https://img.shields.io/pypi/v/stl-cli)](https://pypi.org/project/stl-cli/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](https://github.com/theKingSTL/stl-cli/blob/main/LICENSE)

Every project has words that only make sense to the people in it: nicknames,
abbreviations, code names. Your agent has to guess at them, or ask again in every
session. `stl` is a small command that remembers what they mean and how they relate.

![A terminal session: a project search that also finds a general word](https://raw.githubusercontent.com/theKingSTL/stl-cli/main/assets/demo.svg)

- **Small.** One program of about half a megabyte. No database, background process or network.
- **Fast.** About 1 ms for a typical search, and about 5 ms with 12,500 entries.
- **Readable.** Plain text files that you can open, search and keep in git.
- **Made for agents.** Short output, clear errors, and safe when several write at once.

## Install

```sh
uv tool install stl-cli
```

Works on Linux, macOS and Windows. `pipx install stl-cli` works too.

## Quick start

```console
$ stl start
$ stl add merlin="a forest wizard" merlin+arthur="merlin teaches arthur"
added merlin merlin+arthur to personal
$ stl search merlin
merlin=a forest wizard
stl: merlin is also in merlin+arthur
$ stl search merlin+arthur
merlin+arthur=merlin teaches arthur
```

A name is one word, or two words joined with `+` to say how they relate.

## Namespaces

Namespaces keep projects apart, so a word can mean something else in each one.

```console
$ stl add sam="my brother, plays every zelda game"
added sam to personal
$ stl use zelda
using zelda (new, empty)
$ stl add link="the hero"
added link to zelda
$ stl search link sam
link=the hero
sam=my brother, plays every zelda game
stl: from personal (use -p to change): sam
```

You start in `personal`, which holds what is true everywhere. Every search includes it,
but a project's own meaning wins. `stl use` lasts until you switch again.

## Use it with an agent

**Claude Code:** the plugin teaches Claude when to look words up, when to save them,
and which namespace they belong in.

```
/plugin marketplace add theKingSTL/stl-cli
/plugin install stl@stl
```

Each Claude Code session chooses its own namespace, so several can work side by side.

**Other agents:** give the agent
[the skill](https://github.com/theKingSTL/stl-cli/blob/main/skills/stl/SKILL.md) as
instructions, and set `STL_SESSION` to a different id for each one.

**Optional:**
[examples/hooks.json](https://github.com/theKingSTL/stl-cli/blob/main/examples/hooks.json)
reminds Claude to save what it learned when a long chat is compacted.

## Commands

| Command | What it does |
|---|---|
| `stl start` | Make a store in this folder |
| `stl use <namespace>` | Switch namespace, making it if needed |
| `stl list` | Show the namespaces |
| `stl add <name[=text]>...` | Add names |
| `stl search [-n N] <name>...` | Find names, best matches first |
| `stl modify <name=text>...` | Replace descriptions |
| `stl delete <name>...` | Delete names |

Put `-p` first to work in `personal` from any namespace, like `stl add -p sam="..."`.

## How it works

Each namespace is one text file, like `.stl/zelda/words`, with a `name=description` on
each line. Like git, `stl` uses the nearest `.stl` folder, here or above. Searches are
ranked with BM25 and read the file fresh each time, so there is no index to go stale.
Writers take turns, and each save swaps in a whole new file, so a crash cannot leave
half of one.

**When you don't need it:** for a dozen words that rarely change, a few lines in
`CLAUDE.md` or `AGENTS.md` do the job. `stl` helps once the list grows, changes often,
or differs between projects.

**Trust:** agents believe what a store says. Read one you got from someone else before
using it, and keep secrets out.

## Contributing

Bug reports and ideas are welcome in
[issues](https://github.com/theKingSTL/stl-cli/issues). See
[CONTRIBUTING.md](https://github.com/theKingSTL/stl-cli/blob/main/CONTRIBUTING.md) to
build and test it, and
[CHANGELOG.md](https://github.com/theKingSTL/stl-cli/blob/main/CHANGELOG.md) for what
changed.

## License

[MIT](https://github.com/theKingSTL/stl-cli/blob/main/LICENSE). Provided as is, without
warranty.
