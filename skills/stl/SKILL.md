---
name: stl
description: The project's shared memory of what words mean and how they relate. Use to look up an unfamiliar name before asking, and to save what a person, system or term means when you learn it.
allowed-tools: Bash(stl *)
---

Look up words here first, and keep it true as you work.

- `stl start` if there is no store yet.
- `stl search merlin` says what merlin is. `stl search merlin+arthur` says how they are related.
- `stl add merlin="a wizard who lives in the forest" merlin+arthur="teaches him magic"` saves what you learn.
- `stl modify merlin="..."` when a meaning changes. `stl delete merlin` when it is gone.

`+` means the two words are related. Use lowercase.
Put how two words relate only in the `+` entry, never in either word's own description.
Only add nouns or words with real meaning here: people, systems, projects, terms. Never secrets.
Keep each description to one short line. When entries overlap or go stale, merge or delete them.
