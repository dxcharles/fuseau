# Contributing to Fuseau

Fuseau is a personal project that I update occasionally. Issues and pull requests are welcome, but I look at them when I have time. A reply may take weeks, and I may decline a change that doesn’t fit the direction of the collection. If you need a change sooner, fork Fuseau and modify it on your own.

## Before you open a pull request

- For anything larger than a small fix, open an issue first and describe what you have in mind. That saves you from writing code I would not merge.
- Keep each pull request to one change, and explain what it does and how you tested it.
- Run the same checks as CI:

  ```sh
  cargo fmt --all --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo test --locked --all-targets
  ```

## What to expect

- CI does not start on a pull request from a fork until I approve the run, so the checks stay pending until then.
- Releases are signed in my name, so I review every change closely. Changes to the workflows, `build.rs`, `tools/`, `Cargo.lock`, `vendor/` or the dependencies get the closest look and take the longest. Say why they are needed.
- I build and publish the releases myself. A merged change ships with the next release, whenever that is.

## License

By contributing, you agree that your contribution is licensed under either [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), like the rest of Fuseau’s code.
