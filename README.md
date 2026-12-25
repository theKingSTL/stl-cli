# stl

Teach your agent what your words mean, and how they relate.

```sh
uv tool install stl-cli
```

```console
$ stl start
$ stl add merlin="a forest wizard" merlin+arthur="merlin teaches arthur"
$ stl search merlin
merlin=a forest wizard
stl: merlin is also in merlin+arthur
$ stl search merlin+arthur
merlin+arthur=merlin teaches arthur
```

Change with `stl modify`, remove with `stl delete`, see the rest with `stl help`.

Namespaces keep topics apart, so a word can mean something else in each one. You
start in `personal`. Switch once and every command after that stays there:

```console
$ stl use zelda
using zelda (new, empty)
$ stl add link="the hero"
added link to zelda
$ stl list
personal
zelda (in use)
```

Each Claude Code session chooses its own, so agents can work in different ones at
once. For other agents, give each its own `STL_SESSION` id.

For Claude Code: `/plugin install stl --marketplace theKingSTL/stl-cli`

Optional: [examples/hooks.json](https://github.com/theKingSTL/stl-cli/blob/main/examples/hooks.json)
reminds Claude to save what it learned when a long chat is compacted. It does
nothing unless you copy it into your own Claude Code settings.

Each namespace is one text file, like `.stl/personal/words`. No network, no
background process, no dependencies. Agents trust what it says, so read a store you got
from someone else before using it, and keep secrets out.

## License

[MIT](https://github.com/theKingSTL/stl-cli/blob/main/LICENSE): free to use, change
and share. It comes as is, with no warranty. Use it at your own risk; the authors
are not liable for anything that goes wrong.
