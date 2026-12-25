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

For Claude Code: `/plugin install stl --marketplace theKingSTL/stl-cli`

Optional: [examples/hooks.json](https://github.com/theKingSTL/stl-cli/blob/main/examples/hooks.json)
reminds Claude to save what it learned when a long chat is compacted. It does
nothing unless you copy it into your own Claude Code settings.

Everything stays in one text file, `.stl/words`. No network, no background
process, no dependencies. Agents trust what it says, so read a store you got
from someone else before using it, and keep secrets out.
