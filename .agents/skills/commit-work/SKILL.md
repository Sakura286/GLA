---
name: commit-work
description: Prepare high-quality Git commits by reviewing changes, preserving unrelated work, splitting logical units, verifying them, and writing Conventional Commits messages. Use when the user asks to stage changes, craft a commit message, create a commit, or split work into commits; never treat message-only or review-only requests as authorization to commit or push.
---

# Commit work

Create commits that contain only intended changes, are independently understandable and revertible, and explain what changed and why.

1. Read the repository's `AGENTS.md` and applicable nested instructions. Treat those rules and the user's current request as authoritative.
2. Inspect `git status`, unstaged and staged diffs, and recent commit subjects. Identify pre-existing or unrelated user changes and preserve them.
3. Determine whether the user authorized staging, committing, or only drafting/reviewing a message. Do not commit or push without explicit authorization for that action.
4. Divide changes into logical units. Default to separate commits for unrelated changes; ask only when intended ownership or boundaries cannot be determined safely.
5. Run the relevant repository verification before committing. Report exact failures and do not claim success when prerequisites are unavailable.
6. Stage only the intended paths or hunks. Prefer non-interactive staging; use patch staging only when a file contains mixed logical changes.
7. Review `git diff --cached` and check for unintended files, secrets, debug output, generated artifacts and unrelated churn. Never force-add ignored files.
8. Write the message using the repository's commit conventions. Read `references/commit-message-template.md` when a body or breaking-change footer is needed.
9. Create the commit only when explicitly authorized, then verify it with `git status` and `git log` or `git show`.
10. Report the commit hash and message, included logical change, verification performed and remaining working-tree state. Never push unless explicitly authorized.

During a commit-only task, do not edit working-tree files to fix issues discovered in the diff. Commit only the intended reviewed state and report concerns separately.
