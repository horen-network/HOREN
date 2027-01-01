# Repository governance and main-branch controls

## Decision authority

HOREN accepts public ideas and pull requests, but a proposal does not become project policy or code merely because it is submitted. Project maintainers review proposals, request changes, reject proposals, or merge accepted work.

The `main` branch is the only working and integration branch for the project owner's implementation work. Make verified, atomic commits directly to `main`; do not create routine implementation PRs or wait for them. If an older PR or branch contains changes not present in `main`, inspect and selectively port them after reviewing the diff, dependencies, and tests. Never force-push or rewrite history. External contributors may submit PRs for maintainer review; that does not change the main-only implementation workflow.

## Recommended GitHub access model

- Keep the repository public so anyone can inspect it and propose changes.
- Give ordinary contributors read access only. They can open issues and submit pull requests from forks, but cannot push or merge.
- Keep write/admin access limited to the project owner and explicitly trusted maintainers.
- Do not grant write access merely to allow someone to suggest an idea.
- Review collaborator and team access periodically; remove access that is no longer needed.

## Required ruleset for `main`

Create an active repository ruleset targeting the branch name `main`. Do not configure a bypass list for ordinary contributors.

Recommended rules:

1. **Restrict deletions** — enabled.
2. **Block force pushes / non-fast-forward updates** — enabled.
3. **Require a pull request before merging** — optional for external contributions; it must not block the project owner's direct main-only workflow while the owner has explicitly chosen that workflow.
4. **Require conversation resolution** — enabled.
5. **Require status checks** — require the HOREN specification check after confirming its exact check name on a successful run. Require the upstream C++ CI check when source/build paths change.
6. **Require linear history** — optional; enable only if the project's chosen merge strategy supports it.
7. **Approvals** — do not require an approval count until at least one independent trusted reviewer is available. GitHub does not allow an author to approve their own pull request. Keep merge permission limited to maintainers so contributors can propose but cannot accept their own proposals.

If independent reviewers are appointed later, require at least one approval and code-owner review, dismiss stale approvals after new commits, and require approval of the most recent reviewable push.

## Current enforcement status

The `HOREN-main-protection` ruleset is disabled as of 2027-01-01 (ID `31026225`), and GitHub reports `main` as unprotected. Direct pushes to `main` are technically possible and are the current owner-authorized workflow; force pushes are still prohibited. Do not re-enable the ruleset or change branch protection without the owner's explicit instruction. Force pushes and history rewrites remain prohibited even though GitHub currently permits them.

Do not describe `main` as protected while this setting remains disabled. Before inviting outside contributors or preparing a release, review the security trade-off of the unprotected branch and consider restoring protections in a way that preserves the owner's direct-main workflow. Do not bypass a failed check or represent pending CI as passed.

## Review and merge sequence

1. The owner inspects the current `main` HEAD and the affected code/dependencies.
2. The owner implements a focused change directly on `main` with an expected-HEAD guard.
3. Relevant local and CI checks run; the diff and side effects are reviewed.
4. Defects are fixed and verification is repeated.
5. The final `main` SHA and exact test evidence are recorded. External PRs are reviewed separately and useful unmerged changes are ported selectively.

No contributor should be promised acceptance or a merge. No protocol feature is activated by documentation alone.
