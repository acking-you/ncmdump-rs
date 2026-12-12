//! Search API.
//!
//! Endpoint: `POST /weapi/search/get`
//!
//! Request parameters (encrypted):
//! - `s` — search keyword
//! - `type` — search type (1=track, 10=album, 100=artist, 1000=playlist)
//! - `limit` — page size (default 20, max 100)
//! - `offset` — pagination offset (0-based)
//!
//! Response JSON:
//! ```json
//! {
//!   "code": 200,
//!   "result": {
//!     "songCount": 268,          // when type=1
//!     "songs": [ { "id": 123, "name": "...", "ar": [...], "al": {...}, "dt": 240000 } ],
//!     "albumCount": 5,           // when type=10
//!     "albums": [ { "id": 456, "name": "...", "picUrl": "..." } ],
//!     "artistCount": 3,          // when type=100
//!     "artists": [ { "id": 789, "name": "..." } ],
//!     "playlistCount": 12,       // when type=1000
//!     "playlists": [ { "id": 101, "name": "...", "trackCount": 50, ... } ]
//!   }
//! }
//! ```

use crate::client::NeteaseClient;
use crate::error::{NeteaseError, Result};
use crate::track::{parse_album, parse_artist, parse_track};
use crate::types::{Playlist, SearchResult, SearchType, UserBrief};
use serde_json::{Value, json};

impl NeteaseClient {
    /// Search for tracks, albums, artists, or playlists.
    ///
    /// Returns a [`SearchResult`] with exactly one populated field matching
    /// the requested [`SearchType`]. Use `offset` for pagination.
    ///
    /// # Errors
    ///
    /// - [`NeteaseError::Http`] — network failure
    /// - [`NeteaseError::Api`] — server-side error (e.g. rate limit)
    pub fn search(
        &self,
        keyword: &str,
        search_type: SearchType,
        limit: u64,
        offset: u64,
    ) -> Result<SearchResult> {
        let data = json!({
            "s": keyword,
            "type": search_type as u64,
            "limit": limit,
            "offset": offset,
            "total": true,
        });
        let resp = self.request("/search/get", &data)?;
        parse_page(&resp["result"], search_type, limit, offset)
    }
}

fn parse_page(result: &Value, kind: SearchType, limit: u64, offset: u64) -> Result<SearchResult> {
    let (count, field) = match kind {
        SearchType::Track => ("songCount", "songs"),
        SearchType::Artist => ("artistCount", "artists"),
        SearchType::Album => ("albumCount", "albums"),
        SearchType::Playlist => ("playlistCount", "playlists"),
    };
    let malformed = || NeteaseError::Other(format!("网易云搜索响应缺少有效的 {field} 或 {count}"));
    let total = result[count].as_u64().ok_or_else(malformed)?;
    let rows = &result[field];
    if !(rows.is_array() || rows.is_null() && offset >= total) {
        return Err(malformed());
    }
    if rows.as_array().is_some_and(|list| {
        list.iter()
            .any(|row| row["id"].as_u64().unwrap_or_default() == 0)
    }) {
        return Err(malformed());
    }
    Ok(SearchResult {
        total,
        offset,
        limit,
        tracks: (kind == SearchType::Track).then(|| items(rows, parse_track)),
        artists: (kind == SearchType::Artist).then(|| items(rows, parse_artist)),
        albums: (kind == SearchType::Album).then(|| items(rows, parse_album)),
        playlists: (kind == SearchType::Playlist).then(|| parse_playlists(rows.as_array())),
    })
}

pub(crate) fn items<T>(value: &Value, parse: impl Fn(&Value) -> T) -> Vec<T> {
    value.as_array().into_iter().flatten().map(parse).collect()
}

fn parse_playlists(arr: Option<&Vec<Value>>) -> Vec<Playlist> {
    let Some(arr) = arr else { return vec![] };
    arr.iter()
        .map(|v| {
            let creator = if v["creator"].is_null() {
                None
            } else {
                Some(UserBrief {
                    id: v["creator"]["userId"].as_u64().unwrap_or(0),
                    name: v["creator"]["nickname"].as_str().unwrap_or("").to_owned(),
                })
            };
            Playlist {
                id: v["id"].as_u64().unwrap_or(0),
                name: v["name"].as_str().unwrap_or("").to_owned(),
                description: v["description"].as_str().map(String::from),
                cover_url: v["coverImgUrl"].as_str().map(String::from),
                track_count: v["trackCount"].as_u64().unwrap_or(0),
                creator,
                tracks: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_and_malformed_search_pages_are_distinct() {
        let empty = parse_page(&json!({"songCount":0}), SearchType::Track, 5, 0).unwrap();
        assert_eq!(empty.tracks.unwrap().len(), 0);
        assert!(empty.artists.is_none());
        for wrong in [
            json!("unexpected"),
            json!({"songCount":1}),
            json!({"songCount":1,"songs":[{}]}),
        ] {
            assert!(parse_page(&wrong, SearchType::Track, 5, 0).is_err());
        }
        let data = json!({
            "songCount":9,
            "songs":[{
                "id":9, "duration":1000,
                "artists":[{"id":1, "name":"Test"}], "album":{"id":2}
            }]
        });
        let page = parse_page(&data, SearchType::Track, 4, 8).unwrap();
        assert_eq!((page.total, page.offset, page.limit), (9, 8, 4));
        let track = &page.tracks.as_ref().unwrap()[0];
        assert_eq!(
            (track.duration_ms, track.album.id, track.artists[0].id),
            (1000, 2, 1)
        );
    }
}
