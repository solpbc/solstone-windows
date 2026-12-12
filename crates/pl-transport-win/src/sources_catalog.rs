// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Typed wire schema and classification for `GET /app/sources/api/catalog`.

use serde::{Deserialize, Serialize};

use crate::TransportError;
use spl_core::http::HttpResponse;

pub const EXPECTED_CATALOG_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogWaiting {
    #[serde(default)]
    pub repairs_count: usize,
    #[serde(default)]
    pub staged_reviews: Vec<CatalogStagedReview>,
    #[serde(default)]
    pub active_uploads_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogStagedReview {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub days: Option<u64>,
    #[serde(default)]
    pub thoughts: Option<u64>,
    #[serde(default)]
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogSync {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub status_label: String,
    #[serde(default)]
    pub href: String,
    #[serde(default)]
    pub synonyms: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogCategory {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogImporter {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub scope_label: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub synonyms: Vec<String>,
    #[serde(default)]
    pub family: Vec<String>,
    #[serde(default)]
    pub popular: bool,
    #[serde(default)]
    pub heavy_desktop: bool,
    #[serde(default)]
    pub has_guide: bool,
    #[serde(default)]
    pub accept: Option<String>,
    #[serde(default)]
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogDevice {
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub last_seen_at: Option<String>,
    #[serde(default)]
    pub active_sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogDeviceSource {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub scope_label: String,
    #[serde(default)]
    pub synonyms: Vec<String>,
    #[serde(default)]
    pub active_on: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SourcesCatalog {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_discovery: Option<Box<serde_json::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takeout_photos: Option<Box<serde_json::Value>>,
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub waiting: CatalogWaiting,
    #[serde(default)]
    pub syncs: Vec<CatalogSync>,
    #[serde(default)]
    pub categories: Vec<CatalogCategory>,
    #[serde(default)]
    pub importers: Vec<CatalogImporter>,
    #[serde(default)]
    pub devices: Vec<CatalogDevice>,
    #[serde(default)]
    pub devices_unavailable: bool,
    #[serde(default)]
    pub device_sources: Vec<CatalogDeviceSource>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourcesCatalogReply {
    Ok(SourcesCatalog),
    Unsupported,
    Refused,
    Offline,
}

pub(crate) fn classify_sources_catalog_response(
    result: Result<&HttpResponse, &TransportError>,
) -> SourcesCatalogReply {
    match result {
        Ok(response) if response.status == 200 => {
            match serde_json::from_slice::<SourcesCatalog>(&response.body) {
                Ok(catalog) if catalog.version == EXPECTED_CATALOG_VERSION => {
                    SourcesCatalogReply::Ok(catalog)
                }
                Ok(_) => SourcesCatalogReply::Unsupported,
                Err(_) => SourcesCatalogReply::Offline,
            }
        }
        Ok(response) if matches!(response.status, 404 | 405 | 501) => {
            SourcesCatalogReply::Unsupported
        }
        Ok(response) if matches!(response.status, 401 | 403) => SourcesCatalogReply::Refused,
        Ok(_) | Err(_) => SourcesCatalogReply::Offline,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(status: u16, body: &[u8]) -> HttpResponse {
        HttpResponse {
            status,
            headers: Vec::new(),
            body: body.to_vec(),
        }
    }

    #[test]
    fn parses_verbatim_journal_v1_catalog_payload() {
        let payload = br#"{
            "version": 1,
            "waiting": {
                "repairs_count": 1,
                "staged_reviews": [
                    {
                        "id": "20261204_120000",
                        "source": "day_one",
                        "display_name": "Day One",
                        "file_name": "DayOne-Journal.zip",
                        "days": null,
                        "thoughts": null,
                        "href": "/app/import/20261204_120000"
                    }
                ],
                "active_uploads_count": 2
            },
            "syncs": [
                {
                    "slug": "email",
                    "name": "email",
                    "description": "Gmail and IMAP mailboxes",
                    "icon": "mail",
                    "status": "attention",
                    "status_label": "reconnect",
                    "href": "/app/sources/email",
                    "synonyms": ["gmail", "imap"]
                }
            ],
            "categories": [
                { "slug": "popular", "label": "popular" },
                { "slug": "blogs", "label": "blogs" }
            ],
            "importers": [
                {
                    "slug": "old_blogs",
                    "name": "old blogs",
                    "description": "Blog posts and archives",
                    "icon": "rss",
                    "scope_label": "blog export",
                    "categories": ["blogs"],
                    "synonyms": ["blog", "posts"],
                    "family": ["WordPress", "Blogger", "Tumblr", "LiveJournal", "Dreamwidth"],
                    "popular": false,
                    "heavy_desktop": false,
                    "has_guide": true,
                    "accept": ".xml,.zip",
                    "href": "/app/import/#guide/old_blogs"
                },
                {
                    "slug": "apple_notes",
                    "name": "Apple Notes",
                    "description": "Notes exported from Apple Notes",
                    "icon": "book-open",
                    "scope_label": "local folder",
                    "categories": ["popular", "notes"],
                    "synonyms": ["notes"],
                    "family": [],
                    "popular": true,
                    "heavy_desktop": false,
                    "has_guide": true,
                    "accept": "",
                    "href": "/app/import/#guide/apple_notes"
                }
            ],
            "devices": [
                {
                    "client_id": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                    "label": "Office PC",
                    "platform": "windows",
                    "kind": "computer",
                    "last_seen_at": "2026-12-04T10:00:00Z",
                    "active_sources": ["audio", "browsers"]
                }
            ],
            "devices_unavailable": true,
            "device_sources": [
                {
                    "slug": "location",
                    "name": "location",
                    "description": "Places you visit",
                    "icon": "map-pin",
                    "platforms": ["ios", "ipados", "android"],
                    "scope_label": "iphone and android",
                    "synonyms": ["places", "gps"],
                    "active_on": ["sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"]
                }
            ]
        }"#;

        let reply = classify_sources_catalog_response(Ok(&response(200, payload)));
        let SourcesCatalogReply::Ok(catalog) = reply else {
            panic!("expected Ok catalog, got {reply:?}");
        };
        assert_eq!(catalog.version, 1);
        assert_eq!(catalog.waiting.repairs_count, 1);
        assert_eq!(catalog.waiting.active_uploads_count, 2);
        assert_eq!(catalog.waiting.staged_reviews.len(), 1);
        assert_eq!(catalog.waiting.staged_reviews[0].id, "20261204_120000");
        assert_eq!(catalog.waiting.staged_reviews[0].days, None);
        assert_eq!(catalog.waiting.staged_reviews[0].thoughts, None);
        assert_eq!(catalog.categories[0].slug, "popular");
        assert_eq!(catalog.categories[1].slug, "blogs");
        assert_eq!(catalog.importers[0].family[0], "WordPress");
        assert_eq!(catalog.importers[0].accept.as_deref(), Some(".xml,.zip"));
        assert_eq!(catalog.importers[1].accept.as_deref(), Some(""));
        assert!(catalog.devices_unavailable);
        assert_eq!(catalog.device_sources[0].slug, "location");
    }

    #[test]
    fn classifies_unsupported_refused_and_offline_responses() {
        for status in [404, 405, 501] {
            assert_eq!(
                classify_sources_catalog_response(Ok(&response(status, b"{}"))),
                SourcesCatalogReply::Unsupported
            );
        }
        assert_eq!(
            classify_sources_catalog_response(Ok(&response(200, br#"{"version":2}"#))),
            SourcesCatalogReply::Unsupported
        );
        for status in [401, 403] {
            assert_eq!(
                classify_sources_catalog_response(Ok(&response(status, b"{}"))),
                SourcesCatalogReply::Refused
            );
        }
        for bad in [
            response(500, b"boom"),
            response(503, b"busy"),
            response(200, b"not json"),
        ] {
            assert_eq!(
                classify_sources_catalog_response(Ok(&bad)),
                SourcesCatalogReply::Offline
            );
        }
        for err in [
            TransportError::NoEndpoint,
            TransportError::Tls("refused".into()),
            TransportError::Io(std::io::Error::new(std::io::ErrorKind::TimedOut, "timeout")),
        ] {
            assert_eq!(
                classify_sources_catalog_response(Err(&err)),
                SourcesCatalogReply::Offline
            );
        }
    }
}
