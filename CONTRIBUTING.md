# Contributing

This file explains how to propose a change to ziti-desktop. The build setup is in `README.md`.

## Before you start

Open an issue for a larger change, so the approach is clear before you write code. Small fixes can go straight to a pull request. Report security problems as described in `SECURITY.md`, not in an issue.

## Pull requests

- Branch from `main` and keep one topic per pull request.
- Use [Conventional Commits](https://www.conventionalcommits.org) for commit titles, for example `fix(status): ...`.
- Add or update tests for changed behavior.
- Run the checks before you push:

  ```sh
  pnpm check
  (cd src-tauri && cargo fmt --check && cargo test)
  ```

- Code, comments and commit messages are in English.

CI runs the same checks and a Linux build on every pull request.

## License

By contributing, you agree that your contribution is licensed under Apache-2.0, the license of this repository.
