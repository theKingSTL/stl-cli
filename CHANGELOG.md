# Changelog

Until 1.0, a new minor version (0.x) may change how things work.

## 0.3.0 - 2026-12-26

- Searches in any namespace also include `personal`. A project's own meaning wins.
- `-p` adds, searches, modifies or deletes in `personal` from any namespace.
- The skill tells agents when to make a namespace and where to save each word.

## 0.2.0 - 2026-12-25

- Namespaces: `stl use` switches, `stl list` shows them. Each agent session has its own.
- **Breaking:** words are now in `.stl/<namespace>/words`. To keep a store from 0.1, move
  `.stl/words` to `.stl/personal/words`.
- Faster searches in big stores.
- MIT license.

## 0.1.2 - 2026-12-24

- One search shows what a word means and names its connections.
- A save can no longer be tricked into overwriting another file through a planted link.

## 0.1.1 - 2026-12-22

- README links work on PyPI.
