# ADR 0001: Initial node-engine foundation

Status: Accepted as an engineering starting point, not as a protocol decision.

The project uses an existing, permissively licensed node-engine codebase as the initial development foundation. Its original license and copyright notices remain in the repository and are recorded in [UPSTREAM.md](../../UPSTREAM.md).

No inherited consensus rule, network identifier, genesis value, monetary parameter, address format, or transaction rule is automatically a HOREN decision. Each must be explicitly specified, implemented, tested, and reviewed before any network launch.

Rejected shortcut: cosmetically renaming an existing chain and presenting its unchanged protocol defaults as an independent HOREN network.
