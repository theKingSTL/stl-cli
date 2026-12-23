# stl

A tiny keyword store for people and agents. Save words, connect them with `+`,
describe them, and search them with BM25 ranking (the usual keyword search
formula: rare words count more, long text counts less).

```console
$ stl start
ready: /work/.stl/words (0 entries)
next: stl add name="description" name+name="how they connect", or stl help

$ stl add merlin="a wizard who lives in the forest" merlin+arthur="merlin teaches arthur"
added merlin merlin+arthur

$ stl search merlin
merlin=a wizard who lives in the forest
stl: merlin is also in merlin+arthur

$ stl search merlin+arthur
merlin+arthur=merlin teaches arthur
```

## Install

On Windows, macOS or Linux, with [uv](https://docs.astral.sh/uv/):

```sh
uv tool install stl-cli
```

That gives you the `stl` command. To build it from source instead, with
[Rust](https://rustup.rs) 1.89 or newer: `cargo install --path .`

## Commands

| Command | What it does |
|---|---|
| `stl start` | Make a store in this folder, ready to use. Safe to run again. |
| `stl add merlin merlin+arthur="text"` | Add names, with or without a description |
| `stl search merlin arthur` | Single words matching either, best first, and the names of their connections |
| `stl search merlin+arthur` | That connection, and any entry with both words; if none, each word |
| `stl modify merlin="new text"` | Replace a description (`merlin=` clears it) |
| `stl delete merlin+arthur` | Delete exactly that name |
| `stl help` | Everything above, plus exit codes |

`merlin+arthur` and `arthur+merlin` are the same connection. Deleting `merlin`
leaves `merlin+arthur` in place. `round table`, `roundtable` and `round-tables` all
find `round-table`.

## Give it to an agent

With `stl` installed, run this in Claude Code:

```
/plugin install stl --marketplace theKingSTL/stl-cli
```

The agent then looks words up in `stl`, saves what it learns, and gets a
reminder to save lasting facts each time a long conversation is compacted.
For other agents, copy [skills/stl/SKILL.md](https://github.com/theKingSTL/stl-cli/blob/main/skills/stl/SKILL.md).

## One store per folder

Each `stl start` makes its own separate `.stl` folder, and commands use the
nearest one, looking upward like git does. Run `stl start` in your home folder
to get one store that works everywhere below it.

How it works and why: [docs/design.md](https://github.com/theKingSTL/stl-cli/blob/main/docs/design.md).
