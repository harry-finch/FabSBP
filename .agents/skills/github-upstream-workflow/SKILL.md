---
name: github-upstream-workflow
description: Initialize or maintain the FabSBP GitHub repository using gh, feature branches, remotes, commits, and deliberate publishing workflows.
---

# GitHub workflow

Use for repository creation and GitHub operations.

## Initialization

For a new FabSBP project:

1. inspect `gh --version`, `git --version`, and `gh auth status`,
2. determine authenticated GitHub user,
3. initialize Git locally if needed,
4. create a GitHub repository named `FabSBP` unless the user specified another owner/name,
5. set `origin`,
6. establish the initial development branch according to the project prompt,
7. do not publish secrets, captures containing sensitive data, or licensed binaries.

Use `gh repo create` or current supported equivalent; inspect `--help` if syntax is uncertain.

## Publishing boundary

Follow explicit milestone authorization.

A skill does not grant permission to push/merge/create releases beyond what the master prompt allows.

## History

Never force-push or rewrite shared history without explicit authorization.
