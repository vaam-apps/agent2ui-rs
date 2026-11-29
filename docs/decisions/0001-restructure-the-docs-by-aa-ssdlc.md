---
status: accepted
date: 2026-11-29
decision-makers: the repository owner, stephane-segning
---

# Keep the agent guide within 400 words and move the rest to pages by mode

2026-11-29 accepted by the repository owner, `stephane-segning`.

**Decision:** `AGENTS.md` stays within 400 words (`aa-context-budget`, it held 730). Two blocks move to pages
of their own mode, and a docs check in CI holds the budget and the prose of changed pages. No fact is lost or added.

## Considered Options

| Option | Good | Bad |
|---|---|---|
| Trim `AGENTS.md`, move nothing | Smallest change | The skills table has nowhere to go |
| **Trim, move two blocks, add a docs check** | Each moved block lands on one page, one mode | Two new pages to keep linked |
| Rebuild every page | Every page gets the prose pass | Rule 5 keeps crate READMEs beside their crates, each already one mode: cost out of proportion |

Chosen because it meets the budget and keeps the paths other pages link to. It follows
`aa-diataxis` (one mode per page) and the rule that `README.md` is for people and `README.agents.md` for agents.

| From | To | Mode |
|---|---|---|
| `AGENTS.md`, "Skills" | `docs/reference/skills.md` | Reference |
| `README.agents.md`, "Add an adapter" | `docs/how-to/add-an-adapter.md` | How-to |
| `AGENTS.md`, "Layout" | Dropped: the crate tables of `README.md` and `README.agents.md` hold the roles | Reference |
| `AGENTS.md`, status and origin | `README.agents.md`, "Origin" | Reference |

There is no tutorial and no explanation page yet. None is invented.

## Consequences

* Good: the guide keeps the rules, the commands and the pointers, under budget.
* Good: CI holds the budget and the prose of changed pages.
* Bad: the crate READMEs and the moved paragraphs of `README.agents.md` keep their prose findings.
* Deferred: the six crate READMEs (181 to 537 words each), each one mode beside its crate. A later pass can clear their findings.

## Confirmation

The `docs` job of `.github/workflows/ci.yml` runs `tools/check-docs.sh`: `context-budget --strict` on the
guide and `prose-check --strict --diff` on the pages a change touches.
