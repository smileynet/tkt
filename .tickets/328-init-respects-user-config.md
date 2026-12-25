---
id: "328"
title: "Stop init from loosening the user's own settings"
status: done
blocked_by: []
priority: high
validation_criteria:
  - "With push off and evidence required in the user config, a fresh tkt init leaves both in effect."
  - "doctor lists a project setting looser than the user's, and stays quiet when there is none."
  - "new still fetches before it allocates when pushing is off."
tags: ["stream:workflow", "kind:bug"]
assignee: "claude"
---
The user's config said `push.enabled = false` and `close.require_validation_evidence = true`. `tkt init` writes `push.enabled = true` and `"warn"` into the project (`DEFAULT_CONFIG` in `src/commands/init.rs`), and the project wins. Five of five projects checked push by default, and tickets there closed without evidence.

Must do:

- `init` leaves out any setting the user config already sets.
- `doctor` names each project setting that is looser than the user's, and how to change it.
- Existing projects are reported, never rewritten.

Settled earlier: 281 and 284 turned pushing on to prevent number collisions. ADR 0006 now fetches before allocating even when pushing is off, so that reason no longer needs a pushing default. Keep the fetch. This project's own config sets pushing on by choice and stays.

From an audit of one game project on 2026-12-25: nine sessions' reports, and tries in a throwaway repository. The owner asked for these tickets the same day and has not chosen between designs.

## Resolution (2026-12-25)

init writes only settings the user config does not set, and leaves a comment for the rest. doctor names each project push or close setting looser than the user's, with the command to drop it. Existing projects are never rewritten. Fixed in 164e4e4.

### Verification
1. ✓ With push off and evidence required in the user config, a fresh tkt init leaves both in effect. — "164e4e4: init_leaves_user_choices_in_effect_and_doctor_names_looser_projects shows both keys resolving from (user) after a fresh init."
2. ✓ doctor lists a project setting looser than the user's, and stays quiet when there is none. — "164e4e4: same test, doctor lists exactly push.enabled and close.require_validation_evidence, and nothing after a fresh init or for a stricter project key."
3. ✓ new still fetches before it allocates when pushing is off. — "164e4e4: test_new_with_push_disabled_allocates_remote_aware_ids passed in the full gate (562 Rust tests passed, 1 ignored subprocess entry point, tooling passed)."
