# GLA Todo / Handoff Index

This directory is the persistent planning and handoff context for coding agents.

## Files

- `initial-design.md` — product decisions, architecture, data model, risks and phased plan; this is the product source of truth.
- `HANDOFF.md` — volatile environment observations, verified status, recent results and blockers; it must not restate or override product decisions.
- `NEXT_TASK.md` — the only currently authorized implementation task and its acceptance criteria.

Read `AGENTS.md` first. If `NEXT_TASK.md` conflicts with `initial-design.md`, stop and report the conflict. Do not use `HANDOFF.md` to override either document.

## Current status

- Product interview/design: complete.
- Repository: initialized, no product code yet.
- Phase 0: not started.
- OCR benchmark: not started; no accuracy or latency result may be claimed yet.
- Sample game: purchased and was downloading during planning; installation must be rechecked.
- Project-owned code and documentation: MIT; external models, datasets and copied materials keep separate license requirements.

When a phase is completed, mark the current task completed and update factual status. The agent may propose a narrowly scoped follow-up, but only explicit user approval can make it the next authorized task. Do not erase design history.
