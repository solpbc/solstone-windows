// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Post-quantum (`solpbc-update-auth/1`) verification and durable monotone state
//! for the Windows update bridge.

pub mod cbor;
pub mod profile;
pub mod state;

pub use profile::{
    active_root_pin, apply_transitions, authenticate_bundle_with_policy_bytes, authenticate_offer,
    authenticate_policy, check_offer_freshness, check_policy_freshness, check_target_bytes,
    check_target_bytes_for_arch, check_target_digest, check_target_file_for_arch,
    compiled_production_root, current_now_unix, expected_windows_filename,
    expected_windows_target_path, hex, kid_of, offer_origin_path_for, parse_sign1, refuse, sha256,
    stream_open_file_sha256, stream_regular_file_sha256, unhex, validate_windows_desktop_offer,
    verify_bundle_with_policy_bytes, verify_offer, verify_policy, verify_transition, AdvisoryRef,
    Bundle, Kid, Offer, Policy, PolicySigner, Refusal, Release, Root, Scope, Sign1, Target,
    ARCH_X86_64, CLOCK_SKEW, DAY, KIND_FULL_PACKAGE, LANE_RELEASE, MAX_BUNDLE_BYTES,
    MAX_OFFER_BYTES, MAX_POLICY_BYTES, MAX_TRANSITION_BYTES, OFFER_MAX_VALIDITY,
    POLICY_MAX_VALIDITY, PRODUCTION_ROOT_KID_HEX, PRODUCT_LINUX_TREE, PRODUCT_WINDOWS_X86_64,
    PUBLIC_KEY_LEN, R, SIGNATURE_LEN, TARGET_PREFIX, TRUST_BUNDLE_PATH, TYP_OFFER, TYP_POLICY,
    TYP_TRANSITION,
};
#[cfg(any(test, all(feature = "update-test-fixtures", debug_assertions)))]
pub use profile::{sign1, sign_offer, sign_transition, verify_bundle, SigningKey, Transition};
pub use state::{
    auth_dir, cached_offer_path, cached_trust_path, check_floor_forward, commit_verified_offer,
    commit_verified_trust, lane_key, load_authenticated_cached_trust, load_trusted_root,
    load_verified_cached_trust, parse_semver_tuple, prune_staged_offers_except, read_cached_offer,
    read_staged_offer, read_state, record_installed_floor, remove_staged_offer, staged_dir,
    staged_offer_path, state_path, write_staged_offer, AuthenticatedCachedTrust, LaneState,
    PersistedState, ReleaseFloor,
};
