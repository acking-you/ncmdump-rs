//! Album and artist details for the IDs returned by search.

use crate::{
    NeteaseClient, NeteaseError, Result,
    search::items,
    track::{parse_album, parse_artist, parse_track},
    types::{AlbumDetail, ArtistAlbums},
};
use serde_json::{Value, json};

impl NeteaseClient {
    /// Fetch one album including its track list.
    pub fn album_detail(&self, id: u64) -> Result<AlbumDetail> {
        let data = self.request(&format!("/v1/album/{id}"), &json!({"id":id}))?;
        parse_release(&data, id)
    }

    /// List the albums of an artist, in pages.
    pub fn artist_albums(&self, id: u64, limit: u64, offset: u64) -> Result<ArtistAlbums> {
        let data = self.artist_catalog(id, limit, offset)?;
        parse_discography(&data, id, limit, offset)
    }
}

fn parse_release(data: &Value, id: u64) -> Result<AlbumDetail> {
    let album = parse_album(&data["album"]);
    if album.id != id || !data["songs"].is_array() {
        return Err(NeteaseError::Other(format!(
            "未找到专辑 {id} 或专辑曲目不可用"
        )));
    }
    Ok(AlbumDetail {
        album,
        artists: items(&data["album"]["artists"], parse_artist),
        tracks: items(&data["songs"], parse_track),
    })
}

fn parse_discography(data: &Value, id: u64, limit: u64, offset: u64) -> Result<ArtistAlbums> {
    let artist = parse_artist(&data["artist"]);
    if artist.id != id || !data["hotAlbums"].is_array() {
        return Err(NeteaseError::Other(format!(
            "未找到歌手 {id} 或专辑列表不可用"
        )));
    }
    Ok(ArtistAlbums {
        artist,
        offset,
        limit,
        more: data["more"].as_bool().unwrap_or_default(),
        albums: items(&data["hotAlbums"], parse_album),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_pages_keep_the_requested_identity_and_order() {
        let artist = json!({"id": 7, "name": "Sample"});
        let album = json!({"id": 8, "name":"EP", "artists":[artist]});
        let page = json!({"artist":artist,"hotAlbums":[album],"more":true});
        assert!(parse_discography(&page, 6, 1, 2).is_err());
        let r = parse_discography(&page, 7, 1, 2).unwrap();
        assert_eq!((r.offset, r.limit, r.more), (2, 1, true));
        assert_eq!(r.albums[0].id, 8);
        let release = json!({"album":album, "songs":[{"id":19},{"id":11}]});
        assert!(parse_release(&release, 7).is_err());
        assert!(parse_release(&json!({"album":album}), 8).is_err());
        let r = parse_release(&release, 8).unwrap();
        assert_eq!(r.artists[0].id, 7);
        assert_eq!((r.tracks[0].id, r.tracks[1].id), (19, 11));
    }
}
