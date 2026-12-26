# Contributing

Thanks for helping. For anything bigger than a small fix, please open an issue first so
we can agree on the idea before you spend time on it.

## Build and test

You need [Rust](https://rustup.rs) 1.89 or newer.

```sh
cargo run -- help
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

These checks run on Linux, macOS and Windows for every pull request.

## What fits

`stl` stays small on purpose: no dependencies, no background process, no network, and
as few commands as possible. A change should make it simpler, safer or faster, or solve
a problem people really have.

- Add a test for each fix or feature. `tests/cli.rs` runs the real program.
- `tests/lookups` checks that one search is enough to answer a question. Add a case
  there if you change search.
- Update `src/help.txt`, `README.md` and `skills/stl/SKILL.md` if behavior changes.
- Use made-up examples, never real names or private words.
