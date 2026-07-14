# Third-Party Dependency Ledger

Record every direct code dependency, SDK, code generator, build tool and copied/adapted shared skill before adoption. Each entry must include an exact version or commit, upstream URL, license, purpose, distribution status, selection rationale and material alternatives.

Transitive package versions are captured by committed lockfiles and will be audited with automated license/SBOM tooling; they are not duplicated manually here. OCR models and dictionary datasets use separate resource manifests with their own license files and checksums.

## Development skills

### Hermes Agent test-driven-development skill

- Version: Hermes Agent commit `6409a31a2afd4d49303f39cef8e3a978692d4a95`
- Upstream: https://github.com/NousResearch/hermes-agent
- Earlier source: https://github.com/obra/superpowers
- License: MIT
- Purpose: repository-local RED-GREEN-REFACTOR workflow for production behavior
- Distribution: adapted source is stored at `.agents/skills/test-driven-development/`; retained notices are in its adjacent `LICENSE`
- Rationale: provides a shared TDD workflow for agents that do not ship with an equivalent skill
- Alternatives considered: inline-only rules in `AGENTS.md`; requiring each agent's private TDD workflow

## Direct product dependencies

None adopted yet.

## SDKs and build tools

No project-pinned entries adopted yet.
