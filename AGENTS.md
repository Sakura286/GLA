# AGENTS.md

## Start here

Before doing repository work, read in this order:

1. `todo/HANDOFF.md`
2. `todo/initial-design.md`
3. `todo/NEXT_TASK.md`

The design document is the product source of truth. If a task conflicts with it, stop and surface the conflict rather than silently changing scope.

## Language and communication

Use English for technical work and internal working notes. Respond to the user in Chinese, retaining English technical terms where appropriate. The user can read English, but Chinese is faster for them to understand and easier for them to use. Follow existing repository conventions for code, comments and documentation.

## Shared skills

Repository skills live under `.agents/skills` as the canonical, agent-neutral source. Agents without native discovery for this directory must read the matching `SKILL.md` directly before applying a skill. Do not maintain agent-specific copies.

- Activate `.agents/skills/grill-me/SKILL.md` only when the user explicitly asks to use `grill-me` or asks to be grilled. Do not trigger it implicitly.
- Read and follow `.agents/skills/commit-work/SKILL.md` when preparing or creating commits. It does not override the requirement for explicit user authorization to commit or push.
- Read and follow `.agents/skills/test-driven-development/SKILL.md` before implementing production behavior, bug fixes or behavior-preserving refactors.

## Commit conventions

- Follow Conventional Commits 1.0.0: `<type>[optional scope][!]: <description>`.
- Write commit messages in English. Use `feat`, `fix`, `docs`, `refactor`, `test`, `perf`, `build`, `ci`, `chore` or `revert`.
- Use a scope only when it identifies a stable area such as `app`, `ffi`, `capture`, `ocr`, `docs` or `build`.
- Write the description in imperative mood, lowercase, without a trailing period, and keep it at most 72 characters.
- Keep each commit to one logical, independently revertible change. Use the body to explain what and why, not an implementation diary.
- Mark breaking changes with `!` and/or a `BREAKING CHANGE:` footer.
- Before committing, review the staged diff for unintended files, secrets, debug output and unrelated churn, then run the relevant verification.
- Do not push unless the user explicitly asks.

## Working rules

- MVP target is Ubuntu 26.04 LTS + GNOME Wayland only.
- UI is Flutter/Dart; portable domain/application core is Rust embedded through `flutter_rust_bridge`.
- Use XDG Desktop Portal + PipeWire for Linux capture. Do not implement X11-only capture as the primary path.
- OCR is local-first and CPU-capable. Text Hook, Overlay, cloud sync, Windows, Android runtime, audio and executable third-party plugins are outside MVP.
- Keep platform-specific code behind narrow adapters; do not prematurely implement other platforms.
- Follow risk-first order: minimal bridge, then Chinese dictionary and real-game OCR Go/No-Go Spikes, then full application layers.
- Use TDD for production behavior. Run real tests/builds and report actual output.
- Do not add a direct dependency, SDK, code generator, build tool or shared skill without recording its exact version/commit, upstream URL, license, purpose, distribution status, rationale and material alternatives in `THIRD_PARTY_LICENSES.md`.
- Keep transitive dependency versions in committed lockfiles and audit them with automated license/SBOM tooling. OCR models and dictionary datasets use separate resource manifests rather than the code dependency ledger.
- Project-owned code and documentation use the root MIT license. Third-party skills, dependencies, models, datasets and fixtures retain their own licenses and attribution requirements.
- `fixtures/ocr/` may contain only synthetic, explicitly authorized or otherwise redistributable material. Keep all real-game screenshots, crops, ground-truth transcriptions, per-sentence outputs and dialogue-bearing manifests under gitignored `fixtures/ocr-local/`.
- Commit only sanitized aggregate benchmark reports that cannot reconstruct copyrighted dialogue; record the local fixture-set hash, sample count, machine configuration and scoring rules.
- Never write API keys into source, SQLite, logs, backups or fixtures.
- Do not commit unless the user explicitly asks the agent to commit.
- Keep changes narrowly scoped to the current task; do not implement later phases opportunistically.

## Toolchain approval gate

- Prerequisite audits are read-only. Do not install or upgrade system packages, user-local SDKs, `cargo install` tools or other global tooling during the audit.
- Report the exact missing prerequisites and the narrowest versioned installation plan, then stop for explicit user approval.
- Approval applies only to the listed installation actions. Full-auto or unrestricted execution mode does not bypass this gate.
- After implementation is approved, normal project dependency downloads governed by committed manifests and lockfiles do not require separate toolchain approval.

## Task authorization

- `todo/NEXT_TASK.md` is the only currently authorized implementation scope.
- Completing a task does not authorize the next phase. Mark the current task completed, update factual handoff/status material and report a proposed next task, but do not replace it with a newly authorized scope without explicit user approval.
- When no implementation task is approved, record that state explicitly and stop after reporting recommendations.

## Verification baseline

At minimum, a completed coding task must run the relevant Rust tests, Flutter tests, static analysis and build command. If a prerequisite is unavailable, report the exact blocker instead of fabricating success.
