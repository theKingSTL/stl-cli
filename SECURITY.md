# Security

Please report a security problem privately, not in a public issue:
[report a vulnerability](https://github.com/theKingSTL/stl-cli/security/advisories/new).

Fixes go into the latest release only.

## What to know

- `stl` never uses the network. It reads and writes only inside `.stl` folders.
- Stores are plain text without encryption. Do not save passwords or keys.
- Agents trust descriptions. Read a store from someone else before an agent uses it.
