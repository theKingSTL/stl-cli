# Design

## Like a container, without one

What we want from a container is: one command to start, nothing else to
install, everything isolated in one place. `stl` gets there with one small
program and one `.stl` folder per project.

It does not use Docker or a background server. `podman run` took about 220 ms
just to start and stop a container on the development laptop, which is slower
than a whole `stl` search at the sizes below. A server would add things that can go wrong (is it
running, which port, did it crash). With `stl`, once `stl start` has made the
folder there is nothing left running, so it is always ready.

## Storage: one text file

`.stl/words` holds one `name=description` per line, the same form you type:

```
steve+charts=steve owns the chart service
steve=runs the data team
```

- **Lean:** no database and no saved index.
- **Relationships are just names.** `steve+charts` is the link, so there is no
  second table that can disagree with the first.
- **Readable:** `cat`, `grep` and `git diff` work on it.
- **Safe:** a change writes a new file, then swaps it in, so a crash leaves
  either the old or the new version. Writers take turns using a lock.

The cost: every change rewrites the file, and descriptions are a single line.

## Search: BM25 on every read

Each search reads the file and scores every entry. No saved index means search
can never be out of date.

- Settings are the common `k1 = 1.2`, `b = 0.75`.
- A word in a name counts three times as much as one in a description.
- An entry whose name is exactly what you searched for always comes first.
- Searching `steve` does not list its connections, only how many there are. A
  word can have thousands, and the `+` is how you ask for one.
- Matching is on whole words: `chart` does not match `charts`, but if `chart`
  is nowhere in the store, `stl` suggests `charts`.

The ranking was compared with SQLite FTS5 for 139 one-word queries, and with a
separate Python version for 89 two-word queries, over 5,000 entries. All agreed.

Median time per command, including starting the program (made-up entries of
3 to 20 words, development laptop):

| Entries | File | Search | Add |
|---:|---:|---:|---:|
| 100 | 6 KB | 2 ms | 2 ms |
| 1,000 | 57 KB | 3 ms | 2 ms |
| 10,000 | 567 KB | 25 ms | 21 ms |
| 100,000 | 5.7 MB | 229 ms | 163 ms |

If a store ever grows well past 100,000 entries, that is the time to add a
saved index. The commands would not need to change.

## Choices worth knowing

- `add` refuses to overwrite and `modify` refuses to create, so an agent can't
  silently replace what someone else wrote.
- Each command does all of its names or none.
- A connection is exactly two words. For three, add the pairs.
- Output is plain `name=description` lines, not JSON, to save agent tokens.
