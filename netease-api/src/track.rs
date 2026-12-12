//! Track detail, URL, lyric, and download APIs.
//!
//! # Endpoints
//!
//! ## `track_detail` — `POST /weapi/song/detail`
//!
//! Request: `{ "c": "[{\"id\":123}]", "ids": "[123]" }`
//!
//! Response:
//! ```json
//! {
//!   "code": 200,
//!   "songs": [{
//!     "id": 123, "name": "歌名",
//!     "ar": [{ "id": 1, "name": "歌手" }],
//!     "al": { "id": 2, "name": "专辑", "picUrl": "https://..." },
//!     "dt": 240000
//!   }]
//! }
//! ```
//!
//! ## `track_url` — `POST /weapi/song/enhance/player/url`
//!
//! Request: `{ "ids": "[123]", "br": 320000 }`
//!
//! Response:
//! ```json
//! {
//!   "code": 200,
//!   "data": [{
//!     "id": 123,
//!     "url": "https://m701.music.126.net/...",  // null if unavailable
//!     "br": 320000,
//!     "size": 12345678,
//!     "type": "mp3"
//!   }]
//! }
//! ```
//!
//! `url` is `null` when the track requires VIP/purchase or is region-locked.
//!
//! ## `track_lyric` — `POST /weapi/song/lyric`
//!
//! Request: `{ "id": 123, "lv": -1, "tv": -1 }`
//!
//! Response:
//! ```json
//! {
//!   "code": 200,
//!   "lrc":    { "lyric": "[00:00.00]歌词..." },
//!   "tlyric": { "lyric": "[00:00.00]翻译..." }
//! }
//! ```
//!
//! `lrc`/`tlyric` may be absent or have empty `lyric` for instrumental tracks.

use crate::client::NeteaseClient;
use crate::error::{NeteaseError, Result};
use crate::types::{Album, Artist, Lyric, Quality, Track};
use serde_json::{Value, json};
use std::path::Path;

impl NeteaseClient {
    /// Get track metadata by ID.
    ///
    /// Returns a [`Track`] with artist, album, and duration info.
    /// Does not require login for public tracks.
    pub fn track_detail(&self, id: u64) -> Result<Track> {
        let data = json!({
            "c": format!("[{{\"id\":{}}}]", id),
            "ids": format!("[{}]", id),
        });
        let resp = self.request("/song/detail", &data)?;
        let songs = resp["songs"]
            .as_array()
            .ok_or_else(|| NeteaseError::Other("网易云响应缺少歌曲列表".into()))?;
        let song = songs
            .first()
            .ok_or_else(|| NeteaseError::Other(format!("未找到歌曲 {id}")))?;
        if song["id"].as_u64() != Some(id) {
            return Err(NeteaseError::Other(format!("未找到歌曲 {id}")));
        }
        Ok(parse_track(song))
    }

    /// Get a direct playback URL for a track at the requested quality.
    ///
    /// The returned URL is a temporary CDN link (typically valid for ~20 minutes)
    /// pointing to an MP3 or FLAC file. The server may downgrade quality if the
    /// user's VIP tier doesn't support the requested bitrate.
    ///
    /// # Errors
    ///
    /// Returns [`NeteaseError::Other`] if the track is unavailable (VIP-only,
    /// region-locked, or taken down — the API returns `url: null`).
    pub fn track_url(&self, id: u64, quality: Quality) -> Result<String> {
        Ok(self.track_audio(id, quality)?.url)
    }

    /// Resolve the format and temporary URL together, once per download.
    pub fn track_audio(&self, id: u64, quality: Quality) -> Result<TrackAudio> {
        let data = json!({"ids": format!("[{id}]"), "br":quality.bitrate()});
        let resp = self.request("/song/enhance/player/url", &data)?;
        TrackAudio::parse(&resp["data"][0], id)
    }

    /// Get lyrics for a track.
    ///
    /// Returns a [`Lyric`] with optional original (`lrc`) and translated
    /// (`tlyric`) lyrics in LRC timestamp format. Both fields are `None`
    /// for instrumental tracks or tracks without uploaded lyrics.
    pub fn track_lyric(&self, id: u64) -> Result<Lyric> {
        let data = json!({ "id": id, "lv": -1, "tv": -1 });
        let resp = self.request("/song/lyric", &data)?;
        Ok(Lyric {
            lrc: nonempty(&resp["lrc"]["lyric"]),
            tlyric: nonempty(&resp["tlyric"]["lyric"]),
        })
    }

    /// Download a track to a local file.
    ///
    /// Resolve the requested format and use the size to verify the completed transfer.
    /// Returns the number of bytes written to `dest`.
    pub fn download_track(&self, id: u64, quality: Quality, dest: &Path) -> Result<u64> {
        self.track_audio(id, quality)?.download(self, dest)
    }
}

/// One authorized audio response. The temporary URL stays out of reports.
pub struct TrackAudio {
    url: String,
    extension: &'static str,
    size: Option<u64>,
    bitrate: u64,
}

impl TrackAudio {
    fn parse(item: &Value, id: u64) -> Result<Self> {
        let url = item["url"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| NeteaseError::Other("歌曲不可用，请确认版权、地区及会员权限".into()))?;
        if item["id"].as_u64() != Some(id) {
            return Err(NeteaseError::Other("下载响应中的歌曲 ID 不匹配".into()));
        }
        if !item["freeTrialInfo"].is_null() {
            return Err(NeteaseError::Other("当前账号只能试听，未下载片段".into()));
        }
        let extension = match item["type"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "mp3" => "mp3",
            "flac" => "flac",
            "m4a" => "m4a",
            "aac" => "aac",
            _ => return Err(NeteaseError::Other("网易云返回了未知音频格式".into())),
        };
        Ok(Self {
            url: url.to_owned(),
            extension,
            size: item["size"].as_u64().filter(|v| *v > 0),
            bitrate: item["br"].as_u64().unwrap_or_default(),
        })
    }
    pub fn extension(&self) -> &'static str {
        self.extension
    }
    pub fn bitrate(&self) -> u64 {
        self.bitrate
    }
    pub fn download(&self, client: &NeteaseClient, dest: &Path) -> Result<u64> {
        client.download_file(&self.url, dest, self.size)
    }
}

fn nonempty(source: &Value) -> Option<String> {
    source
        .as_str()
        .filter(|v| !v.trim().is_empty())
        .map(str::to_owned)
}

pub(crate) fn parse_artist(value: &Value) -> Artist {
    Artist {
        id: value["id"].as_u64().unwrap_or_default(),
        name: value["name"].as_str().unwrap_or_default().to_owned(),
    }
}

pub(crate) fn parse_album(value: &Value) -> Album {
    let pic_url = nonempty(&value["picUrl"]).map(|link| {
        if let Some(tail) = link.strip_prefix("http://") {
            format!("https://{tail}")
        } else {
            link
        }
    });
    Album {
        id: value["id"].as_u64().unwrap_or_default(),
        name: value["name"].as_str().unwrap_or_default().to_owned(),
        pic_url,
    }
}

pub(crate) fn parse_track(v: &Value) -> Track {
    let artists = v["ar"]
        .as_array()
        .or_else(|| v["artists"].as_array())
        .map(|a| a.iter().map(parse_artist).collect())
        .unwrap_or_default();
    let album = parse_album(if v["al"].is_null() {
        &v["album"]
    } else {
        &v["al"]
    });
    Track {
        id: v["id"].as_u64().unwrap_or_default(),
        name: v["name"].as_str().unwrap_or_default().to_owned(),
        artists,
        album,
        duration_ms: v["dt"]
            .as_u64()
            .or_else(|| v["duration"].as_u64())
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consistent_track_shape_and_artwork() {
        let album = json!({"id":2,"name":"EP","picUrl":"http://p1.music.126.net/pic.jpg"});
        let artist = json!({"id":3,"name":"Test"});
        let short = parse_track(&json!({"id":1,"al":album, "ar":[artist], "dt":5500}));
        let long = parse_track(&json!({"id":1,"album":album,"artists":[artist],"duration":5500}));
        assert_eq!(
            short.album.pic_url.as_deref(),
            Some("https://p1.music.126.net/pic.jpg")
        );
        assert_eq!(
            serde_json::to_value(short).unwrap(),
            serde_json::to_value(long).unwrap()
        );
    }

    #[test]
    fn format_comes_from_the_response_and_trials_are_not_full_songs() {
        let mut value =
            json!({"id":9,"url":"https://example.com/audio?name=.mp3","type":"FLAC","br":761_000});
        let audio = TrackAudio::parse(&value, 9).unwrap();
        assert_eq!(audio.extension(), "flac");
        assert!(TrackAudio::parse(&value, 10).is_err());
        value["freeTrialInfo"] = json!({"end":30});
        assert!(TrackAudio::parse(&value, 9).is_err());
        assert!(TrackAudio::parse(&json!({"id":9,"url":null}), 9).is_err());
    }
}
