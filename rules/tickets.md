---
paths:
  - ".tickets/**/*.md"
---

# Ticket status rule

Never hand-edit `status: done` in `.tickets/*.md` files. Hand-editing skips close gates (validation criteria, evidence, and `docs/plan.md` synchronization). Always close tickets with `tkt close <id> --check-all --evidence "..." --resolution "..."`.

Only close verified work. Supply one result per validation criterion with the tested revision, independently of checkbox count. Record pending jobs as progress. Retire superseded work with `tkt cancel ID --reason superseded --by REPLACEMENT --note "why"`. Leave historical warnings visible.
