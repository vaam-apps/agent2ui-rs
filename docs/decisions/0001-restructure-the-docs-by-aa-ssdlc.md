---
status: proposed
date: 2026-11-29
decision-makers: the repository owner (to accept or reject)
---

# Keep the agent guide within 400 words and move the rest to pages by mode

## Context and Problem Statement

`AGENTS.md` held 730 words, and the context budget is 400. Its layout table repeated the
crate tables of `README.md` and `README.agents.md`, and its skills table is reference
material that an agent needs only sometimes. `README.agents.md` mixed reference, a how-to
and a follow-up list. How do the docs fit the `aa-*` skills without losing a fact?

## Decision Drivers

* `aa-context-budget`: the guide is loaded on every turn and stays within 400 words.
* `aa-diataxis`: one mode per page.
* The rules of this repository: `README.md` is for people, `README.agents.md` is for agents, and Diataxis pages add to them.
* No fact is lost and none is added.

## Considered Options

* Trim `AGENTS.md` and move nothing.
* Trim `AGENTS.md`, move the skills table and the adapter steps to pages of their own, and add a docs check to CI.
* Rebuild every page, the crate READMEs included.

## Decision Outcome

Chosen option: "trim, move two blocks, add a docs check", because it meets the budget, gives
each moved block one mode and one reader, and keeps the paths that other pages link to.

What moves:

| From | To | Mode |
|---|---|---|
| `AGENTS.md`, "Skills" | `docs/reference/skills.md` | Reference |
| `README.agents.md`, "Add an adapter" | `docs/how-to/add-an-adapter.md` | How-to |
| `AGENTS.md`, "Layout" | Dropped: the crate roles are in the crate tables of `README.md` and `README.agents.md`; the skills folders row moves with the skills table | Reference |
| `AGENTS.md`, status and origin sentences | `README.agents.md`, "Origin" | Reference |

There is no tutorial and no explanation page yet. None is invented.

### Consequences

* Good, because the guide drops under 400 words and keeps the rules, the commands and the pointers.
* Good, because CI now holds the budget and the prose of changed pages.
* Bad, because the crate READMEs and the paragraphs of `README.agents.md` that only moved keep the prose findings they had.

### Confirmation

The `docs` job of `.github/workflows/ci.yml` runs `tools/check-docs.sh`: `context-budget --strict`
on the guide and `prose-check --strict --diff` on the pages a change touches.

## Pros and Cons of the Options

### Trim only

* Good, because it is the smallest change.
* Bad, because the skills table has nowhere to go.

### Trim, move two blocks, add a docs check

* Good, because every moved block lands on one page.
* Bad, because two new pages need links kept current.

### Rebuild every page

* Good, because every page gets the prose pass.
* Bad, because the crate READMEs are required beside their crates by Rule 5 and each is a single mode already; the cost is out of proportion.

## More Information

Deferred: the six crate READMEs (181 to 537 words each). Each is one mode and sits beside its crate. A later pass can clear their prose findings.
