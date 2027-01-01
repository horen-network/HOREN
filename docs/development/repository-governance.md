# Repository governance and main-branch controls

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

As of 2027-01-01, GitHub reports the `HOREN-main-protection` ruleset (ID `31026225`) as **disabled** and `main` as unprotected. Direct commits are therefore technically possible. This is not the recommended long-term control state for a public project.

Do not describe `main` as protected while this setting remains disabled. Before inviting outside contributors or preparing a release, restore branch deletion and force-push protections, require reviewed changes, and configure named status checks after confirming successful CI runs. Do not bypass a failed or pending check.

## Review and merge sequence

1. Contributor opens a pull request.
2. CI runs on the exact proposed commit.
3. Maintainer reviews scope, evidence, security, privacy, and compatibility.
4. Maintainer requests changes, rejects, or merges.
5. After merge, verify the resulting `main` commit and required checks.

No contributor should be promised acceptance or a merge. No protocol feature is activated by documentation alone.
