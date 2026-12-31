# HOREN protocol specification

This directory is the source of truth for protocol decisions. Unapproved values remain null/TBD; never insert plausible defaults. Disabled/not-implemented features must not be presented as active. Consensus rules must be deterministic and independently reproducible. Every protocol change requires an ADR, threat-model update, test vectors, and activation/compatibility plan.

The manifest is a design contract, not an implementation claim. Open areas include independent genesis/network identifiers, consensus/finality, monetary policy, transaction/state model, addresses, privacy cryptography, Self-Defending Money enforcement/recovery, and PRP eligibility/randomness.

Run `python3 -m unittest discover -s tests/horen_spec -v` and `python3 tools/horen_spec/validate.py spec/protocol.json`. Passing confirms only internal consistency and closed safety gates.
