# CI policy

- Fast deterministic specification checks run on every pull request and on pushes to `main`. This includes manifest validation, regression tests, and YAML syntax parsing for every workflow file.
- Each HOREN specification workflow invocation has a unique concurrency group and does not cancel earlier runs. This preserves a check result for every pushed `main` commit; queued or cancelled jobs still do not count as passes.
- The imported Bitcoin Core C++ CI matrix runs when node source, build inputs, CI scripts/actions, or upstream tests change. Documentation-only and workflow-only changes do not need to queue the multi-platform C++ matrix.
- Changes to the upstream CI workflow are checked for YAML syntax by the fast workflow and still require review of trigger/filter semantics and the affected job graph.
- Consensus implementation work must add unit, property, negative-vector, fuzz, and functional coverage appropriate to the changed surface.
- A green workflow is evidence only for jobs actually triggered and completed on the exact commit. Skipped, queued, cancelled, or absent jobs are not passes.
- Fuzzing, sanitizer, cross-platform, and reproducible-build jobs are required before a protocol release; they are not replaced by the fast manifest workflow.
- Branch protection should require the fast HOREN specification check for every PR. Require upstream C++ CI checks when source/build paths are changed; avoid requiring a path-filtered check on unrelated documentation PRs if GitHub reports it as skipped.
- Do not merge while required checks are pending, failing, or missing.
