# Skills

Rules and commands: [AGENTS.md](../../AGENTS.md).

The skills folder is `.agents/skills/`; `.claude/skills/`, `.goose/skills/` and `.kiro/skills/` hold symlinks to it (opencode and codex read `.agents/skills/`).

Installed with the skills CLI (`npx skills add <source> -s <skill> -a claude-code -a goose -a kiro-cli -y`) and pinned in
`skills-lock.json`. Update them with `npx skills update`, never by hand-editing their files. The set is the generic one
of another-adam-rs. Precedence when they disagree: the *Rules* of `AGENTS.md` first, then the skills. `using-agent-skills` is
the start if unsure which applies.

| When you are… | Use |
|---|---|
| Starting any change; gates, risk tiers, change records | `aa-ssdlc` (loads the other `aa-*` skills) |
| Not sure which Rust skill applies | `rust-router` (dispatches to `m01`…`m15`) |
| Fighting the borrow checker | `m01-ownership`, `m02-resource`, `m03-mutability` |
| Designing types and traits | `m04-zero-cost`, `m05-type-driven`, `m09-domain`; `api-and-interface-design` for a port |
| Errors | `m06-error-handling`, `m13-domain-error` |
| Concurrency, lifecycles | `m07-concurrency`, `m12-lifecycle` |
| Performance, crates, features | `m10-performance`, `m11-ecosystem`, `rust-learner` (versions) |
| Style, lints, anti-patterns | `coding-guidelines`, `rust-skills`, `m15-anti-pattern` |
| Implementing | `incremental-implementation`, `test-driven-development` |
| Before a pull request | `code-review-and-quality` |
| Recording a decision | `documentation-and-adrs` |
| A vague request, a spec, a task plan | `idea-refine`, `interview-me`, `spec-driven-development`, `planning-and-task-breakdown` |
| Something broke | `debugging-and-error-recovery` |
| A claim about a library or protocol; a hard-to-reverse decision | `source-driven-development`, `doubt-driven-development` |
| Navigating or refactoring Rust | `rust-code-navigator`, `rust-symbol-analyzer`, `rust-trait-explorer`, `rust-call-graph`, `rust-refactor-helper`, `rust-deps-visualizer`; `code-simplification` |
| Auth, input, dependencies | `security-and-hardening` |
| Logs, metrics, traces; throughput | `observability-and-instrumentation`, `performance-optimization` |
| CI workflows, releases | `ci-cd-and-automation`, `shipping-and-launch`, `git-workflow-and-versioning` |
| Retiring an API or replacing an implementation | `deprecation-and-migration` |
| The quality bar; this file's context | `constraint-driven-development`, `context-engineering` |
| Containers: Dockerfiles, compose, sandboxes | `docker-build-strategies`, `docker-compose-patterns`, `docker-project-foundations`, `docker-destructive-guardrails`, `docker-sandboxes-*` |

Off-domain here: `domain-cli`, `domain-embedded`, `domain-fintech`, `domain-iot`, `domain-ml`, `domain-web`,
`domain-cloud-native`, `frontend-ui-engineering`, `browser-testing-with-devtools` and `docker-agent-*`. Not for direct
use: the `core-*` helpers, `meta-cognition-parallel`, `rust-skill-creator`, `rust-daily`, `m14-mental-model`,
`unsafe-checker` (until `unsafe` appears, which is forbidden here).
