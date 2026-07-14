---
name: test-driven-development
description: Apply safe RED-GREEN-REFACTOR cycles to new production behavior, bug fixes and behavior-preserving refactors. Use when implementing or changing tested Rust, Dart/Flutter or integration behavior; do not apply mechanically to generated files, declarative configuration or explicitly throwaway Spikes.
---

# Test-driven development

Implement one observable behavior at a time. Write a test, watch it fail for the expected reason, add the smallest implementation that passes, then refactor while green.

## Preserve existing work

- Never delete, overwrite or revert pre-existing code or user changes merely because they lack a test-first history.
- If code already exists, add a characterization or regression test that fails for the missing or incorrect behavior before changing it.
- If you wrote implementation first during the current isolated change, remove only your own change when doing so is safe. Otherwise report the deviation, establish a failing test and continue without destructive cleanup.
- Do not commit, push, install tools or broaden scope unless the repository rules and user explicitly authorize it.

## Decide whether TDD applies

Use the full cycle for production features, bug fixes, refactors and behavior changes.

Generated code, declarative configuration and repository scaffolding do not need line-by-line tests. Test the behavior they enable and verify deterministic regeneration or validation instead.

An exploratory Spike may skip test-first implementation only when the task explicitly marks it as disposable. Keep it isolated, record what was learned, and do not promote Spike code into production. Rewrite retained production behavior through normal TDD.

## Run one vertical cycle

### 1. RED

Choose one externally observable behavior and write the smallest test that demonstrates it.

- Give the test a behavior-oriented name.
- Prefer the real production path. Use a fake only at a genuine process, network, platform or nondeterministic boundary.
- Avoid assertions about private calls or incidental structure.
- Do not write a batch of future tests before implementing the first behavior.

Run the narrowest relevant test command. Confirm it fails because the behavior is absent or wrong, not because the test cannot compile, a fixture is missing or the environment is broken. Record the command and expected failure summary when reporting work.

If the test passes immediately, it did not establish RED. Strengthen or correct it before implementation.

### 2. GREEN

Implement the smallest coherent change that makes the failing test pass.

- Do not add unrequested behavior.
- Do not refactor unrelated code.
- Fix production code rather than weakening a valid test.

Run the focused test until it passes, then run the relevant surrounding suite to detect regressions.

### 3. REFACTOR

With tests green, improve names, duplication and structure without adding behavior. Re-run affected tests after each meaningful refactor.

### 4. Repeat

Start the next RED only after the current vertical slice is green and understandable.

## Select appropriate test levels

- Unit tests cover pure domain behavior and edge cases.
- Integration tests prove real boundaries such as Dart to Rust FFI, SQLite, filesystem and local mock servers.
- Widget tests may use fakes for presentation states, but a fake does not prove the real native bridge or platform adapter.
- Manual checks supplement automated tests; they do not replace repeatable coverage when automation is practical.

For a bug, first reproduce the failure with a regression test. For a refactor, establish characterization coverage before changing structure.

## Verify completion

Before claiming completion, confirm:

- Every requested production behavior has repeatable coverage.
- Each new behavior test was observed failing for the expected reason.
- Focused and relevant full suites pass with actual reported output.
- Errors, boundaries and important edge cases are covered.
- Generated artifacts regenerate without unexplained differences.
- Mocks and fakes are limited to real boundaries.
- No unrelated files, debug output or user changes were altered.
- Any skipped test-first cycle is explicitly justified by an allowed exception.

## Provenance

Adapted for this repository from Hermes Agent's `test-driven-development` skill at commit `6409a31a2afd4d49303f39cef8e3a978692d4a95`, itself adapted from `obra/superpowers`. See the adjacent `LICENSE` for retained MIT notices.
