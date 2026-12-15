---
trigger: always_on
---

# Git Branching Workflow (Mandatory)

- **Never create feature branches** (`git checkout -b ...`, `git switch -c ...`).
- **Never create git worktrees** (`git worktree add ...`).
- **Always work directly on `develop`**: make commits directly on `develop` and open Pull Requests from `develop` into `main` so every change passes through `develop` before reaching `main`.
- Only deviate if the user explicitly asks for a different branch in that specific request.
