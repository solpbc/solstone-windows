// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Authority for every ordinary post-pairing HTTP request.
//!
//! The bridge is deliberately absent: it owns a persistent carrier and is not
//! an ordinary request route.

use observer_pl::paths;
use spl_transport::request::ReplayPolicy;

use crate::client::MAX_POST_CONNECT_RESPONSE_BYTES;

/// An icon is at most [`crate::tile_pins::ICON_MAX_BYTES`]; the rest is room
/// for the response head.
const TILE_ICON_RESPONSE_CAP: usize = crate::tile_pins::ICON_MAX_BYTES + 8 * 1024;

/// The complete, closed set of ordinary Windows request routes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OrdinaryRequest {
    ClientsListGet,
    ClientsSelfGet,
    ClientsSelfPut,
    RelayAccessGet,
    IngestPost,
    IngestManifestGet,
    IngestManifestDayGet,
    IngestSegmentsDayGet,
    SystemStatusGet,
    SystemAboutGet,
    ClientsRetireDelete,
    MigrationStateGet,
    MigrationDecisionPut,
    LocalEndpointsGet,
    LinkIdentityGet,
    SelfSourcesPut,
    KnownSourcesGet,
    ObsidianVaultsGet,
    FolderFacetsGet,
    FolderSupportedGet,
    FolderEstimatePost,
    FolderPhotosScanStartPost,
    FolderPhotosScanBatchPost,
    FolderPhotosScanFinishPost,
    FolderPhotosScanChangesPost,
    FolderPhotosStatusPost,
    FolderPhotosConfigurePost,
    FolderPhotosWantedGet,
    FolderPhotosNonCopyPost,
    ImportSavePost,
    ImportStartPost,
    ImportStatusGet,
    ImportSourcesGet,
    ImportUploadAbortDelete,
    SocialStatusGet,
    SourcesCatalogGet,
    TakeoutPhotos,
    TilePinsGet,
    TileBlobGet,
    TilePinPut,
    TilePackageGet,
    TileManifestGet,
    TileAssetGet,
    TileSessionOpen,
    TileSessionData,
    TileSessionClose,
    GlowBundle,
    GlowPart,
    GlowFinish,
    NoticesReadyGet,
    NoticesListGet,
    NoticesItemGet,
    NoticesChangesGet,
    NoticesDevicePost,
}

/// One route's transport authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OrdinaryRequestSpec {
    pub(crate) method: &'static str,
    /// Static route or a `<day>`/`<client-id>` pattern for dynamic routes.
    pub(crate) path_pattern: &'static str,
    pub(crate) replay: ReplayPolicy,
    pub(crate) response_cap: usize,
    pub(crate) gated: bool,
}

impl OrdinaryRequest {
    pub(crate) const ALL: [Self; 54] = [
        Self::ClientsListGet,
        Self::ClientsSelfGet,
        Self::ClientsSelfPut,
        Self::RelayAccessGet,
        Self::IngestPost,
        Self::IngestManifestGet,
        Self::IngestManifestDayGet,
        Self::IngestSegmentsDayGet,
        Self::SystemStatusGet,
        Self::SystemAboutGet,
        Self::ClientsRetireDelete,
        Self::MigrationStateGet,
        Self::MigrationDecisionPut,
        Self::LocalEndpointsGet,
        Self::LinkIdentityGet,
        Self::SelfSourcesPut,
        Self::KnownSourcesGet,
        Self::ObsidianVaultsGet,
        Self::ImportSavePost,
        Self::ImportStartPost,
        Self::ImportStatusGet,
        Self::ImportSourcesGet,
        Self::ImportUploadAbortDelete,
        Self::FolderFacetsGet,
        Self::FolderSupportedGet,
        Self::FolderEstimatePost,
        Self::FolderPhotosScanStartPost,
        Self::FolderPhotosScanBatchPost,
        Self::FolderPhotosScanFinishPost,
        Self::FolderPhotosScanChangesPost,
        Self::FolderPhotosStatusPost,
        Self::FolderPhotosConfigurePost,
        Self::FolderPhotosWantedGet,
        Self::FolderPhotosNonCopyPost,
        Self::SocialStatusGet,
        Self::SourcesCatalogGet,
        Self::TakeoutPhotos,
        Self::TilePinsGet,
        Self::TileBlobGet,
        Self::TilePinPut,
        Self::TilePackageGet,
        Self::TileManifestGet,
        Self::TileAssetGet,
        Self::TileSessionOpen,
        Self::TileSessionData,
        Self::TileSessionClose,
        Self::GlowBundle,
        Self::GlowPart,
        Self::GlowFinish,
        Self::NoticesReadyGet,
        Self::NoticesListGet,
        Self::NoticesItemGet,
        Self::NoticesChangesGet,
        Self::NoticesDevicePost,
    ];

    pub(crate) const fn spec(self) -> OrdinaryRequestSpec {
        match self {
            Self::ClientsListGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/network/api/clients",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: false,
            },
            Self::ClientsSelfGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/network/api/clients/self",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: false,
            },
            Self::ClientsSelfPut => OrdinaryRequestSpec {
                method: "PUT",
                path_pattern: "/app/network/api/clients/self",
                replay: ReplayPolicy::ForbidAfterWrite,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: false,
            },
            Self::RelayAccessGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/network/api/relay/access",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: false,
            },
            Self::IngestPost => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: paths::INGEST,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::IngestManifestGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: paths::INGEST_MANIFEST,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::IngestManifestDayGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/devices/ingest/manifest/<day>",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::IngestSegmentsDayGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/devices/ingest/segments/<day>",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::SystemStatusGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/api/system/status",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: false,
            },
            Self::SystemAboutGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/api/system/about",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: false,
            },
            Self::ClientsRetireDelete => OrdinaryRequestSpec {
                method: "DELETE",
                path_pattern: "/app/network/api/clients/<client-id>",
                replay: ReplayPolicy::ForbidAfterWrite,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: false,
            },
            Self::MigrationStateGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/network/api/clients/self/migration",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: false,
            },
            Self::MigrationDecisionPut => OrdinaryRequestSpec {
                method: "PUT",
                path_pattern: "/app/network/api/clients/self/migration",
                replay: ReplayPolicy::ForbidAfterWrite,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: false,
            },
            Self::LocalEndpointsGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/network/local-endpoints",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: false,
            },
            Self::LinkIdentityGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: observer_contract::IDENTITY_PATH,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: false,
            },
            Self::ImportSavePost | Self::ImportStartPost => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: if matches!(self, Self::ImportSavePost) {
                    "/app/import/api/save"
                } else {
                    "/app/import/api/start"
                },
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::ImportStatusGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/import/api/<import-id>",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::ImportSourcesGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/import/api/sources",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::ImportUploadAbortDelete => OrdinaryRequestSpec {
                method: "DELETE",
                path_pattern: "/app/import/api/uploads/<upload-id>",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::SelfSourcesPut => OrdinaryRequestSpec {
                method: "PUT",
                path_pattern: paths::SELF_SOURCES,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::KnownSourcesGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: paths::KNOWN_SOURCES,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::ObsidianVaultsGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: paths::INGEST_OBSIDIAN_VAULTS,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::FolderFacetsGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: paths::INGEST_FOLDER_FACETS,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::FolderSupportedGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: paths::INGEST_FOLDER_SUPPORTED,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::FolderEstimatePost => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: paths::INGEST_FOLDER_ESTIMATE,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::FolderPhotosScanStartPost => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: paths::INGEST_FOLDER_PHOTOS_SCAN_START,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::FolderPhotosScanBatchPost => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: paths::INGEST_FOLDER_PHOTOS_SCAN_BATCH,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::FolderPhotosScanFinishPost => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: paths::INGEST_FOLDER_PHOTOS_SCAN_FINISH,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::FolderPhotosScanChangesPost => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: paths::INGEST_FOLDER_PHOTOS_SCAN_CHANGES,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::FolderPhotosStatusPost => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: paths::INGEST_FOLDER_PHOTOS_STATUS,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::FolderPhotosConfigurePost => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: paths::INGEST_FOLDER_PHOTOS_CONFIGURE,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::FolderPhotosWantedGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/devices/ingest/folder/photos/wanted?<query>",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::FolderPhotosNonCopyPost => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: paths::INGEST_FOLDER_PHOTOS_NON_COPY,
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::SocialStatusGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/experiences/api/social/status",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::SourcesCatalogGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/sources/api/catalog",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::TakeoutPhotos => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: "/app/devices/takeout-photos",
                replay: ReplayPolicy::ForbidAfterWrite,
                response_cap: 2 * 1024 * 1024,
                gated: true,
            },
            Self::TilePinsGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/tiles/api/pins",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::TileBlobGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/tiles/api/blobs/<cid>",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: TILE_ICON_RESPONSE_CAP,
                gated: true,
            },
            Self::TilePinPut => OrdinaryRequestSpec {
                method: "PUT",
                path_pattern: "/app/tiles/api/tiles/<tile-id>/pin",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::TilePackageGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/tiles/api/tiles/<tile-id>/package",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            Self::TileManifestGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/tiles/api/manifests/<cid>",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            // A package resource; one larger than the assembled bound streams.
            Self::TileAssetGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/tiles/api/blobs/<cid>",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: spl_core::mux::MAX_ASSEMBLED_BYTES,
                gated: true,
            },
            // Opening creates journal state: never replayed after a write.
            Self::TileSessionOpen => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: "/app/tiles/api/sessions/open",
                replay: ReplayPolicy::ForbidAfterWrite,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            // A relayed tile request can be a `store.put`.
            Self::TileSessionData => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: "/app/tiles/api/sessions/<session-id>/data",
                replay: ReplayPolicy::ForbidAfterWrite,
                response_cap: crate::tile_view::MAX_RELAY_RESPONSE_BYTES,
                gated: true,
            },
            Self::GlowBundle => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/devices/ingest/glow/bundle",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: 520 * 1024,
                gated: true,
            },
            Self::GlowPart => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: "/app/devices/ingest/glow/part",
                replay: ReplayPolicy::ForbidAfterWrite,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::GlowFinish => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: "/app/devices/ingest/glow/finish",
                replay: ReplayPolicy::ForbidAfterWrite,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::NoticesReadyGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/app/notifications/ready.json",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::NoticesListGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/api/notifications?<query>",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::NoticesItemGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/api/notifications/<id>",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::NoticesChangesGet => OrdinaryRequestSpec {
                method: "GET",
                path_pattern: "/api/notifications/changes?<query>",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::NoticesDevicePost => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: "/api/notifications/device",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
            Self::TileSessionClose => OrdinaryRequestSpec {
                method: "POST",
                path_pattern: "/app/tiles/api/sessions/<session-id>/close",
                replay: ReplayPolicy::ReplaySafe,
                response_cap: MAX_POST_CONNECT_RESPONSE_BYTES,
                gated: true,
            },
        }
    }

    pub(crate) fn path(self, target: Option<&str>) -> String {
        match self {
            Self::IngestManifestDayGet => {
                format!(
                    "{}/{}",
                    paths::INGEST_MANIFEST,
                    target.expect("day route requires a day")
                )
            }
            Self::IngestSegmentsDayGet => {
                format!(
                    "{}/{}",
                    paths::INGEST_SEGMENTS,
                    target.expect("day route requires a day")
                )
            }
            Self::ClientsRetireDelete => {
                format!(
                    "/app/network/api/clients/{}",
                    target.expect("retire route requires a client id")
                )
            }
            Self::ImportStatusGet => {
                format!(
                    "/app/import/api/{}",
                    target.expect("import status route requires an import id")
                )
            }
            Self::ImportUploadAbortDelete => {
                format!(
                    "/app/import/api/uploads/{}",
                    target.expect("import upload abort route requires an upload id")
                )
            }
            Self::TileBlobGet | Self::TileAssetGet => {
                format!(
                    "/app/tiles/api/blobs/{}",
                    target.expect("blob route requires a cid")
                )
            }
            Self::TilePackageGet => {
                format!(
                    "/app/tiles/api/tiles/{}/package",
                    target.expect("package route requires a tile id")
                )
            }
            Self::TileManifestGet => {
                format!(
                    "/app/tiles/api/manifests/{}",
                    target.expect("manifest route requires a cid")
                )
            }
            Self::TileSessionData => {
                format!(
                    "/app/tiles/api/sessions/{}/data",
                    target.expect("data route requires a session id")
                )
            }
            Self::TileSessionClose => {
                format!(
                    "/app/tiles/api/sessions/{}/close",
                    target.expect("close route requires a session id")
                )
            }
            Self::NoticesListGet => format!(
                "/api/notifications?{}",
                target.expect("notices list requires a query")
            ),
            Self::NoticesItemGet => format!(
                "/api/notifications/{}",
                target.expect("notices item requires an id")
            ),
            Self::NoticesChangesGet => format!(
                "/api/notifications/changes?{}",
                target.expect("notices changes requires a query")
            ),
            Self::FolderPhotosWantedGet => {
                format!(
                    "{}?{}",
                    paths::INGEST_FOLDER_PHOTOS_WANTED,
                    target.expect("folder photos wanted route requires a query")
                )
            }
            Self::TilePinPut => {
                format!(
                    "/app/tiles/api/tiles/{}/pin",
                    target.expect("pin route requires a tile id")
                )
            }
            _ => self.spec().path_pattern.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_the_exact_nine_route_inventory() {
        let established_routes = [
            OrdinaryRequest::ClientsListGet,
            OrdinaryRequest::ClientsSelfGet,
            OrdinaryRequest::ClientsSelfPut,
            OrdinaryRequest::RelayAccessGet,
            OrdinaryRequest::IngestPost,
            OrdinaryRequest::IngestManifestGet,
            OrdinaryRequest::IngestManifestDayGet,
            OrdinaryRequest::IngestSegmentsDayGet,
            OrdinaryRequest::SystemStatusGet,
            OrdinaryRequest::SystemAboutGet,
            OrdinaryRequest::ClientsRetireDelete,
        ];

        assert_eq!(
            &OrdinaryRequest::ALL[..established_routes.len()],
            &established_routes
        );
    }

    #[test]
    fn registry_is_the_exact_ordinary_route_inventory() {
        let expected = [
            (
                OrdinaryRequest::ClientsListGet,
                "GET",
                "/app/network/api/clients",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                false,
            ),
            (
                OrdinaryRequest::ClientsSelfGet,
                "GET",
                "/app/network/api/clients/self",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                false,
            ),
            (
                OrdinaryRequest::ClientsSelfPut,
                "PUT",
                "/app/network/api/clients/self",
                ReplayPolicy::ForbidAfterWrite,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                false,
            ),
            (
                OrdinaryRequest::RelayAccessGet,
                "GET",
                "/app/network/api/relay/access",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                false,
            ),
            (
                OrdinaryRequest::IngestPost,
                "POST",
                paths::INGEST,
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::IngestManifestGet,
                "GET",
                paths::INGEST_MANIFEST,
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::IngestManifestDayGet,
                "GET",
                "/app/devices/ingest/manifest/<day>",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::IngestSegmentsDayGet,
                "GET",
                "/app/devices/ingest/segments/<day>",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::SystemStatusGet,
                "GET",
                "/api/system/status",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                false,
            ),
            (
                OrdinaryRequest::SystemAboutGet,
                "GET",
                "/api/system/about",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                false,
            ),
            (
                OrdinaryRequest::ClientsRetireDelete,
                "DELETE",
                "/app/network/api/clients/<client-id>",
                ReplayPolicy::ForbidAfterWrite,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                false,
            ),
            (
                OrdinaryRequest::MigrationStateGet,
                "GET",
                "/app/network/api/clients/self/migration",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                false,
            ),
            (
                OrdinaryRequest::MigrationDecisionPut,
                "PUT",
                "/app/network/api/clients/self/migration",
                ReplayPolicy::ForbidAfterWrite,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                false,
            ),
            (
                OrdinaryRequest::LocalEndpointsGet,
                "GET",
                "/app/network/local-endpoints",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                false,
            ),
            (
                OrdinaryRequest::LinkIdentityGet,
                "GET",
                observer_contract::IDENTITY_PATH,
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                false,
            ),
            (
                OrdinaryRequest::SelfSourcesPut,
                "PUT",
                "/app/network/api/clients/self/sources",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::KnownSourcesGet,
                "GET",
                "/app/network/api/sources",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::ObsidianVaultsGet,
                "GET",
                "/app/devices/ingest/obsidian/vaults",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::ImportSavePost,
                "POST",
                "/app/import/api/save",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::ImportStartPost,
                "POST",
                "/app/import/api/start",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::ImportStatusGet,
                "GET",
                "/app/import/api/<import-id>",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::ImportSourcesGet,
                "GET",
                "/app/import/api/sources",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::ImportUploadAbortDelete,
                "DELETE",
                "/app/import/api/uploads/<upload-id>",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::FolderFacetsGet,
                "GET",
                "/app/devices/ingest/folder/facets",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::FolderSupportedGet,
                "GET",
                "/app/devices/ingest/folder/supported",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::FolderEstimatePost,
                "POST",
                "/app/devices/ingest/folder/estimate",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::FolderPhotosScanStartPost,
                "POST",
                "/app/devices/ingest/folder/photos/scan/start",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::FolderPhotosScanBatchPost,
                "POST",
                "/app/devices/ingest/folder/photos/scan/batch",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::FolderPhotosScanFinishPost,
                "POST",
                "/app/devices/ingest/folder/photos/scan/finish",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::FolderPhotosScanChangesPost,
                "POST",
                "/app/devices/ingest/folder/photos/scan/changes",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::FolderPhotosStatusPost,
                "POST",
                "/app/devices/ingest/folder/photos/status",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::FolderPhotosConfigurePost,
                "POST",
                "/app/devices/ingest/folder/photos/configure",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::FolderPhotosWantedGet,
                "GET",
                "/app/devices/ingest/folder/photos/wanted?<query>",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::FolderPhotosNonCopyPost,
                "POST",
                "/app/devices/ingest/folder/photos/non-copy",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::SocialStatusGet,
                "GET",
                "/app/experiences/api/social/status",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::SourcesCatalogGet,
                "GET",
                "/app/sources/api/catalog",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::TakeoutPhotos,
                "POST",
                "/app/devices/takeout-photos",
                ReplayPolicy::ForbidAfterWrite,
                2 * 1024 * 1024,
                true,
            ),
            (
                OrdinaryRequest::TilePinsGet,
                "GET",
                "/app/tiles/api/pins",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::TileBlobGet,
                "GET",
                "/app/tiles/api/blobs/<cid>",
                ReplayPolicy::ReplaySafe,
                TILE_ICON_RESPONSE_CAP,
                true,
            ),
            (
                OrdinaryRequest::TilePinPut,
                "PUT",
                "/app/tiles/api/tiles/<tile-id>/pin",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::TilePackageGet,
                "GET",
                "/app/tiles/api/tiles/<tile-id>/package",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::TileManifestGet,
                "GET",
                "/app/tiles/api/manifests/<cid>",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::TileAssetGet,
                "GET",
                "/app/tiles/api/blobs/<cid>",
                ReplayPolicy::ReplaySafe,
                spl_core::mux::MAX_ASSEMBLED_BYTES,
                true,
            ),
            (
                OrdinaryRequest::TileSessionOpen,
                "POST",
                "/app/tiles/api/sessions/open",
                ReplayPolicy::ForbidAfterWrite,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::TileSessionData,
                "POST",
                "/app/tiles/api/sessions/<session-id>/data",
                ReplayPolicy::ForbidAfterWrite,
                crate::tile_view::MAX_RELAY_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::TileSessionClose,
                "POST",
                "/app/tiles/api/sessions/<session-id>/close",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::GlowBundle,
                "GET",
                "/app/devices/ingest/glow/bundle",
                ReplayPolicy::ReplaySafe,
                520 * 1024,
                true,
            ),
            (
                OrdinaryRequest::GlowPart,
                "POST",
                "/app/devices/ingest/glow/part",
                ReplayPolicy::ForbidAfterWrite,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::GlowFinish,
                "POST",
                "/app/devices/ingest/glow/finish",
                ReplayPolicy::ForbidAfterWrite,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::NoticesReadyGet,
                "GET",
                "/app/notifications/ready.json",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::NoticesListGet,
                "GET",
                "/api/notifications?<query>",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::NoticesItemGet,
                "GET",
                "/api/notifications/<id>",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::NoticesChangesGet,
                "GET",
                "/api/notifications/changes?<query>",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
            (
                OrdinaryRequest::NoticesDevicePost,
                "POST",
                "/api/notifications/device",
                ReplayPolicy::ReplaySafe,
                MAX_POST_CONNECT_RESPONSE_BYTES,
                true,
            ),
        ];

        assert_eq!(OrdinaryRequest::ALL, expected.map(|(route, ..)| route));
        for (route, method, path_pattern, replay, response_cap, gated) in expected {
            assert_eq!(route.spec().method, method);
            assert_eq!(route.spec().path_pattern, path_pattern);
            assert_eq!(route.spec().replay, replay);
            assert_eq!(route.spec().response_cap, response_cap);
            assert_eq!(route.spec().gated, gated);
            if path_pattern.contains('<') {
                assert!(
                    std::panic::catch_unwind(|| route.path(None)).is_err(),
                    "{route:?}"
                );
            } else {
                assert_eq!(route.path(None), path_pattern);
                assert_eq!(route.path(Some("ignored")), path_pattern);
            }
        }
        assert_eq!(
            OrdinaryRequest::IngestManifestDayGet.path(Some("20260914")),
            "/app/devices/ingest/manifest/20260914"
        );
        assert_eq!(
            OrdinaryRequest::IngestSegmentsDayGet.path(Some("20260914")),
            "/app/devices/ingest/segments/20260914"
        );
        assert_eq!(
            OrdinaryRequest::ClientsRetireDelete.path(Some("sha256:0123456789abcdef")),
            "/app/network/api/clients/sha256:0123456789abcdef"
        );
        assert_eq!(
            OrdinaryRequest::ImportStatusGet.path(Some("20261122_143000")),
            "/app/import/api/20261122_143000"
        );
        assert_eq!(
            OrdinaryRequest::ImportUploadAbortDelete.path(Some("upload-123")),
            "/app/import/api/uploads/upload-123"
        );
        assert_eq!(
            OrdinaryRequest::TileBlobGet.path(Some("bafkreiabc")),
            "/app/tiles/api/blobs/bafkreiabc"
        );
        assert_eq!(
            OrdinaryRequest::TilePinPut.path(Some("tl_0123456789abcdef01234567")),
            "/app/tiles/api/tiles/tl_0123456789abcdef01234567/pin"
        );
        assert_eq!(
            OrdinaryRequest::TilePackageGet.path(Some("tl_0123456789abcdef01234567")),
            "/app/tiles/api/tiles/tl_0123456789abcdef01234567/package"
        );
        assert_eq!(
            OrdinaryRequest::TileManifestGet.path(Some("bafyreiabc")),
            "/app/tiles/api/manifests/bafyreiabc"
        );
        assert_eq!(
            OrdinaryRequest::TileAssetGet.path(Some("bafkreiabc")),
            "/app/tiles/api/blobs/bafkreiabc"
        );
        assert_eq!(
            OrdinaryRequest::TileSessionOpen.path(None),
            "/app/tiles/api/sessions/open"
        );
        assert_eq!(
            OrdinaryRequest::TileSessionData.path(Some("ts_1")),
            "/app/tiles/api/sessions/ts_1/data"
        );
        assert_eq!(
            OrdinaryRequest::FolderPhotosWantedGet.path(Some("folder_id=fld%2B1&limit=20")),
            "/app/devices/ingest/folder/photos/wanted?folder_id=fld%2B1&limit=20"
        );
        assert_eq!(
            OrdinaryRequest::TileSessionClose.path(Some("ts_1")),
            "/app/tiles/api/sessions/ts_1/close"
        );
    }
}
