# Issue tracker: GitHub issues on the fork

Specs and tickets for the rewrite live as GitHub issues on **`its-Tyrique/tri-code`**, labelled `laravel-rust`. Use `gh` with `-R its-Tyrique/tri-code` on every call, never the upstream `WaldoJoubert-GH/tri-code`. The active `gh` account must be `its-Tyrique` (`gh auth status`).

## Labels

The triage roles map to labels of the same name:

- Category: `bug`, `enhancement`
- State: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`

Every issue also carries `laravel-rust`, which separates the rewrite from the fork's other work.

## When a skill says "publish to the issue tracker"

`gh issue create -R its-Tyrique/tri-code --label laravel-rust --label <category> --label <state>`. A spec is one issue; its tickets are separate issues that link back to it with "Part of #<spec>" and list blockers as "Blocked by #<n>".

## When a skill says "fetch the relevant ticket"

`gh issue view <n> -R its-Tyrique/tri-code --comments`.

## Finding work

`gh issue list -R its-Tyrique/tri-code --label laravel-rust --label ready-for-agent`, oldest first. Lower-numbered unblocked tickets go first.
