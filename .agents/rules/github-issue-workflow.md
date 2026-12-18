---
trigger: always_on
---

# GitHub Issue & End-to-End Delivery Workflow (Mandatory)

For **every** code, documentation, or configuration task—no matter how small—follow this full end-to-end procedure without stopping early:

1. **Create a GitHub issue first (in English)**:
   - Clearly describe the objective and scope of the task in English.
   - Apply appropriate repository labels (e.g., `type: feature`, `type: bug`, `type: docs`, `area: website`, `area: engine`, `topic: i18n`, etc.).
   - **Assign the issue to `@drnachio`** (`--assignee drnachio`).
   - Share the created issue URL/number with the user right away.
   - **Subagents / parallel batches**: when a parent issue already tracks the task, subagents must work under that parent issue and must **not** create separate per-file or per-batch issues.
2. **Implement, verify, and document on `develop`**:
   - Work directly on `develop` (never create feature branches or git worktrees).
   - Verify locally (types, lint, tests) and post a clear comment on the issue summarizing the implementation details, affected files, and verification results.
   - Commit and push directly to `origin/develop`.
3. **Open and monitor the Pull Request (`develop` → `main`)**:
   - Open a Pull Request from `develop` into `main` referencing `Closes #<number>`.
   - **Release versioning (`minor` by default)**: Apply the `minor` label to the Pull Request so the release workflow bumps the minor version (`1.X.0`) — only leave it as a `patch` release for genuinely tiny, trivial changes.
   - Actively monitor all PR checks (CI, tests, CodeQL, Vercel, etc.). If **any** check fails, intercept it, fix the cause directly on `develop`, push, and re-verify until every check passes cleanly.
4. **Merge into `main` and monitor the release**:
   - Once all PR checks are green, merge the Pull Request into `main` (which automatically closes the issue).
   - Actively monitor the post-merge workflows on `main` (tests, Vercel deployment, and the `Release` workflow when triggered) until everything completes cleanly and the new version is live on `main`. If any error surfaces after merge, intercept and fix it immediately.
5. **Definition of done**:
   - A task is only finished once the implementation details are posted on the issue, the PR from `develop` → `main` is merged with all checks green, the issue is closed, and the post-merge integration/release on `main` has completed cleanly.
