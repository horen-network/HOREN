# Main-only integration and PR carry-over audit — 2027-01-01

**Repository:** `horen-network/HOREN`  
**Canonical branch:** `main`  
**Audited main HEAD:** `26a0ef423ea058c66a7e59c612d24f588b9dedeef941d66f3443f194f495683f`

## Current repository state

- GitHub reports zero open pull requests.
- `main` is the only authorized working/integration branch for owner implementation.
- Four historical feature branches remain visible. They are not current work branches and must not be used as the target for new development.
- The `HOREN-main-protection` ruleset remains disabled; `main` is unprotected. This was not changed during this audit.
- No branch deletion, force push, or history rewrite was performed.

## Pull requests inspected

| PR | Subject | State | Result |
|---:|---|---|---|
| #1 | Build HOREN protocol foundation and safety gates | Closed, not merged | Explicitly superseded by PR #2. Its description states that no changes were discarded and identifies the replacement PR. |
| #2 | Establish HOREN protocol foundation v1 | Merged | Replacement foundation was merged to `main`. |
| #3 | Harden HOREN protocol guardrails and verification | Merged | Protocol validator and quality hardening merged to `main`. |
| #4 | Define HOREN reference architecture and adversarial engineering plan | Merged | Architecture, workstream, evidence and adversarial test documents merged to `main`. |

The historical branch tips can appear ahead/behind or diverged when compared with the current `main` because the PRs were merged with merge/squash commits and subsequent commits continued on `main`. That comparison status alone is not evidence that the PR content is missing.

## Carry-over conclusion

No currently open PR content remains to be transferred. PR #1 is not an abandoned change set: it was explicitly superseded by PR #2, which is merged. PRs #2–#4 are also merged. The corresponding foundation, hardening, architecture and test-planning files are present on `main`.

Do not cherry-pick old branch tips wholesale. If a later audit identifies a specific missing file or patch, compare that exact path/change with current `main`, review it, port only the necessary content, and commit directly to `main` with an expected-HEAD guard.

## Standing implementation rule

All ordinary HOREN implementation work proceeds directly on `main`. No routine implementation PRs are to be created. External contributors may submit PRs for review, but accepted changes are integrated into `main` only after review and verification. The owner-authorized direct-main workflow does not authorize force pushes, destructive history changes, unreviewed cryptography, or live-network activation.
