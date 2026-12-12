//! Netease Cloud Music API client library.
//!
//! Provides authenticated access to the Netease Cloud Music WEAPI, including
//! search, track detail/URL/lyric, playlist, and user profile endpoints.
//!
//! # Authentication
//!
//! Run `ncmdump-cli login` to authorize this device. Public requests can also
//! run without a session. The client uses the platform configuration directory.
//!
//! ```no_run
//! use netease_api::NeteaseClient;
//! let client = NeteaseClient::new().unwrap();
//! let profile = client.user_info().unwrap();
//! ```
//!
//! # API endpoint mapping
//!
//! | Method                  | Endpoint under /weapi unless noted                  | Description          |
//! |-------------------------|---------------------------------|----------------------|
//! | [`NeteaseClient::search`]         | `/search/get`  | Search music         |
//! | [`NeteaseClient::album_detail`]    | `/v1/album/{id}`        | Tracks on a release |
//! | [`NeteaseClient::artist_albums`]   | GET `/api/artist/albums/{id}` | Discography |
//! | [`NeteaseClient::track_detail`]   | `/song/detail`          | Track metadata       |
//! | [`NeteaseClient::track_url`]      | `/song/enhance/player/url` | Playback URL      |
//! | [`NeteaseClient::track_lyric`]    | `/song/lyric`           | LRC lyrics           |
//! | [`NeteaseClient::download_track`] | (uses `track_audio`)      | Download audio file  |
//! | [`NeteaseClient::playlist_detail`]| `/v6/playlist/detail`   | Playlist with tracks |
//! | [`NeteaseClient::user_info`]      | `/nuser/account/get`    | Current user profile |
//!
//! # Encryption
//!
//! POST requests use the WEAPI encryption scheme (double AES-128-CBC + RSA),
//! matching the Netease web client. See [`crypto`](crate::crypto) (internal).

pub mod auth;
mod catalog;
pub mod client;
mod crypto;
pub mod error;
mod playlist;
pub mod qr;
mod search;
mod track;
pub mod types;
mod user;

pub use client::NeteaseClient;
pub use error::{NeteaseError, Result};
pub use track::TrackAudio;
