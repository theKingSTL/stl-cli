---
name: stl
description: The project's shared memory of what words mean and how they relate. Use to look up an unfamiliar name before asking, and to save what a person, system or term means when you learn it.
allowed-tools: Bash(stl *)
---

Look up words here first, and keep it true as you work.

- `stl start` if there is no store yet.
- `stl search steve` says what steve is. `stl search steve+charts` says how they are related.
- `stl add steve="runs the data team" steve+charts="owns the chart service"` saves what you learn.
- `stl modify steve="..."` when a meaning changes. `stl delete steve` when it is gone.

`+` means the two words are related. Use lowercase.
Put how two words relate only in the `+` entry, never in either word's own description.
Only add nouns or words with real meaning here: people, systems, projects, terms. Never secrets.
Keep each description to one short line. When entries overlap or go stale, merge or delete them.
