# AGENTS.md — Engineering Guardrails for `clean-port`

1. Keep every source file `<= 250` lines and every function `<= 50` effective lines.
2. Keep cyclomatic and cognitive complexity `<= 10` and parameters `<= 4`.
3. Never commit hardcoded secrets, private keys, or unpinned `:latest` container images.
4. Run `garde check --format agent` before finishing any task and fix 100% of violations.
5. Read `.agents/README.md`, `.agents/STATUS.md`, `.agents/ISSUES.md`, and `.agents/HANDOFF.md` before editing, follow Red → Green → Refactor TDD via `task verify`, and log milestones in `CREDITS.md`.
