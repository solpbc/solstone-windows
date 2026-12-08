<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (c) 2026 sol pbc -->

# SPL Pair-Link Coverage Gaps

Engineering-internal coverage report for vendored bundle `10.1.0` conformance against `spl-core`.

## 1. Uncovered Predicates

Every one of the 48 named predicates in `vectors.json` `"covers"` is exercised by at least one driven vector in `crates/observer-pl/tests/spl_pair_link_conformance.rs`.

- **Uncovered count**: 0 of 48

## 2. Semantic Gap Vectors

With `spl-core` pinned as the canonical authority, all 84 legacy pair-link vectors are fully driven without gaps.

- **Semantic gap count**: 0 of 84
