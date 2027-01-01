# Repository governance and protected main branch

## Decision authority

HOREN accepts public ideas and pull requests, but a proposal does not become project policy or code merely because it is submitted. Project maintainers review proposals, request changes, reject proposals, or merge accepted work.

The `main` branch is the canonical integration branch. Contributors should work on their own branches or forks and submit pull requests. Direct pushes, force pushes, and branch deletion must be blocked by repository rules.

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
3. **Require a pull request before merging** — enabled.
4. **Require conversation resolution** — enabled.
5. **Require status checks** — require the HOREN specification check after confirming its exact check name on a successful run. Require the upstream C++ CI check when source/build paths change.
6. **Require linear history** — optional; enable only if the project's chosen merge strategy supports it.
7. **Approvals** — do not require an approval count until at least one independent trusted reviewer is available. GitHub does not allow an author to approve their own pull request. Keep merge permission limited to maintainers so contributors can propose but cannot accept their own proposals.

If independent reviewers are appointed later, require at least one approval and code-owner review, dismiss stale approvals after new commits, and require approval of the most recent reviewable push.

## Current enforcement status

The repository ruleset `HOREN-main-protection` (ID `31026225`) is active and targets `refs/heads/main`. GitHub confirms enforcement is `active`.

The active rules prevent branch deletion and non-fast-forward updates, require linear history and a pull request, and require review-thread resolution. The configured approval count is zero, so a second-person approval is not required. Squash and rebase are the permitted merge methods. No bypass actors are configured.

The ruleset does not currently require named CI status checks. Project maintainers must still verify that all applicable checks have completed successfully before merging. CODEOWNERS routes review responsibility but is not a substitute for the ruleset.

## Review and merge sequence

1. Contributor opens a pull request.
2. CI runs on the exact proposed commit.
3. Maintainer reviews scope, evidence, security, privacy, and compatibility.
4. Maintainer requests changes, rejects, or merges.
5. After merge, verify the resulting `main` commit and required checks.

No contributor should be promised acceptance or a merge. No protocol feature is activated by documentation alone.
