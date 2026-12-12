//! Playlist API.
//!
//! Endpoint: `POST /weapi/v6/playlist/detail`
//!
//! Request: `{ "id": 123456, "n": 100000 }`
//!
//! The `n` parameter controls how many tracks to include in the response
//! (100000 = "all tracks"). Without it, the API returns only track IDs.
//!
//! Response:
//! ```json
//! {
//!   "code": 200,
//!   "playlist": {
//!     "id": 123456,
//!     "name": "歌单名",
//!     "description": "描述...",
//!     "coverImgUrl": "https://...",
//!     "trackCount": 50,
//!     "creator": { "userId": 789, "nickname": "用户名" },
//!     "tracks": [
//!       { "id": 1, "name": "歌名", "ar": [...], "al": {...}, "dt": 240000 },
//!       ...
//!     ]
//!   }
//! }
//! ```

use crate::client::NeteaseClient;
use crate::error::{NeteaseError, Result};
use crate::track::parse_track;
use crate::types::{Playlist, UserBrief};
use serde_json::{Value, json};

impl NeteaseClient {
    /// Get playlist detail including the tracks returned by the service.
    ///
    /// Compare the returned tracks with `track_count` before treating a playlist as complete.
    /// Does not require login for public playlists.
    pub fn playlist_detail(&self, id: u64) -> Result<Playlist> {
        let data = json!({ "id": id, "n": 100_000 });
        let resp = self.request("/v6/playlist/detail", &data)?;
        let p = &resp["playlist"];
        if p["id"].as_u64() != Some(id) {
            return Err(NeteaseError::Other(format!("未找到歌单 {id}")));
        }
        Ok(Playlist {
            id: p["id"].as_u64().unwrap_or(0),
            name: p["name"].as_str().unwrap_or("").to_owned(),
            description: p["description"].as_str().map(String::from),
            cover_url: p["coverImgUrl"].as_str().map(String::from),
            track_count: p["trackCount"].as_u64().unwrap_or(0),
            creator: parse_creator(&p["creator"]),
            tracks: p["tracks"]
                .as_array()
                .map(|arr| arr.iter().map(parse_track).collect()),
        })
    }
}

fn parse_creator(v: &Value) -> Option<UserBrief> {
    if v.is_null() {
        return None;
    }
    Some(UserBrief {
        id: v["userId"].as_u64().unwrap_or(0),
        name: v["nickname"].as_str().unwrap_or("").to_owned(),
    })
}
