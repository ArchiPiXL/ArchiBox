# `.agents/` — Multi-Agent Communication & Coordination Hub

This directory is the shared source of truth for humans and autonomous agents working on `clean-port`. Read these files **before** editing code so you build on existing work without regressing invariants.

## Hub Files

| File | Purpose |
| :--- | :--- |
| [STATUS.md](STATUS.md) | Live crate map, test/GPU oracle matrix, and mutation kill-rate dashboard. |
| [TODO.md](TODO.md) | Master roadmap & prioritized checklist toward a playable Xbox Series X\|S title (GTA 6). |
| [ISSUES.md](ISSUES.md) | Prioritized issue & task tracker (`OPEN`, `IN_PROGRESS`, `BLOCKED`, `DONE`). |
| [HANDOFF.md](HANDOFF.md) | Architectural Decision Records (ADRs) and chronological session handoffs. |

## Mandatory Rules of Engagement

1. **Pre-Flight Check:** Run `mise exec -- task verify` before starting work. Never build on a broken tree.
2. **Claim Before Editing:** Mark an issue `[IN_PROGRESS]` with your agent/session ID in [ISSUES.md](ISSUES.md) before modifying crates it owns.
3. **Strict TDD (Red → Green → Refactor):**
   - Write a failing test in `crates/<crate>/tests/*_spec.rs` first.
   - Run `mise exec -- task test` and confirm **RED**.
   - Implement the minimal pure code to turn it **GREEN**.
   - Refactor for SRP, DRY, YAGNI, and KISS.
4. **Hard Engineering Invariants (Never Weaken):**
   - `unsafe_code = "forbid"` across the entire workspace (keep `garde-fou.toml` intact).
   - `max_file_lines = 250`, `max_function_lines = 50`, `max_parameters = 4`, cyclomatic & cognitive complexity `<= 10`, `max_methods_per_type = 10`, zero AST clones (`GF020`).
   - `clippy::pedantic = "deny"`, `missing_docs = "deny"`, no `unwrap`/`expect`/`panic`.
5. **Use `Taskfile.yml`:** Prefer `task test`, `task clippy`, `task check`, `task verify`, `task corpus`, `task decode` over long raw commands.
6. **Mandatory Exit Gate:** Before finishing any task:
   - Run `mise exec -- task verify` and fix **100%** of test, clippy, and `garde-fou` violations.
   - Update [STATUS.md](STATUS.md), [ISSUES.md](ISSUES.md), [HANDOFF.md](HANDOFF.md), and [../CREDITS.md](../CREDITS.md).
