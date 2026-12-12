use crate::{
    args::{Download, Page, QualityArg, SearchKind},
    files,
    output::Output,
};
use anyhow::{Context, Result, ensure};
use netease_api::{
    NeteaseClient, NeteaseError,
    types::{Artist, Lyric, Quality, SearchType, Track},
};
use serde::Serialize;
use serde_json::json;
use std::{
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

impl From<SearchKind> for SearchType {
    fn from(kind: SearchKind) -> Self {
        match kind {
            SearchKind::Track => Self::Track,
            SearchKind::Album => Self::Album,
            SearchKind::Artist => Self::Artist,
            SearchKind::Playlist => Self::Playlist,
        }
    }
}
impl From<QualityArg> for Quality {
    fn from(q: QualityArg) -> Self {
        match q {
            QualityArg::Standard => Self::Standard,
            QualityArg::Higher => Self::Higher,
            QualityArg::Exhigh => Self::Exhigh,
            QualityArg::Lossless => Self::Lossless,
        }
    }
}

fn names(artists: &[Artist]) -> String {
    artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn duration(ms: u64) -> String {
    format!("{}:{:02}", ms / 60_000, (ms / 1000) % 60)
}

fn list(buf: &mut String, tracks: &[Track]) {
    for t in tracks {
        let _ = writeln!(
            buf,
            "  [{}] {} - {}  ·  {}  ·  {}",
            t.id,
            names(&t.artists),
            t.name,
            t.album.name,
            duration(t.duration_ms)
        );
    }
}

pub fn search(keyword: &str, kind: SearchKind, page: Page, out: Output) -> Result<()> {
    let result = NeteaseClient::new()?.search(keyword, kind.into(), page.limit, page.offset())?;
    out.show(&result, || {
        let mut text = format!("共 {} 条 · 第 {} 页\n", result.total, page.page);
        list(&mut text, result.tracks.as_deref().unwrap_or_default());
        for a in result.albums.iter().flatten() {
            let _ = writeln!(text, "  [{}] {}", a.id, a.name);
        }
        for a in result.artists.iter().flatten() {
            let _ = writeln!(text, "  [{}] {}", a.id, a.name);
        }
        for p in result.playlists.iter().flatten() {
            let _ = writeln!(text, "  [{}] {}  ·  {} 首", p.id, p.name, p.track_count);
        }
        text
    })
}

pub fn info(id: u64, out: Output) -> Result<()> {
    let t = NeteaseClient::new()?.track_detail(id)?;
    out.show(&t, || {
        let artists = names(&t.artists);
        let length = duration(t.duration_ms);
        let cover = t.album.pic_url.as_deref().unwrap_or("暂无");
        format!(
            "歌曲  {}  [{id}]\n歌手  {artists}\n专辑  {}  [{}]\n\
             时长  {length}\n封面  {cover}\n链接  https://music.163.com/song?id={id}",
            t.name, t.album.name, t.album.id
        )
    })
}

pub fn artist(id: u64, page: Page, out: Output) -> Result<()> {
    let response = NeteaseClient::new()?.artist_albums(id, page.limit, page.offset());
    if matches!(response, Err(NeteaseError::Api { code: -460, .. })) {
        anyhow::bail!(
            "网易云暂时限制了歌手专辑列表（-460），请稍后重试。也可按歌手名搜索，例如 {} s 陈奕迅 -t album",
            crate::app_name()
        );
    }
    let r = response?;
    out.show(&r, || {
        let mut text = format!("{} [{}] · 第 {} 页\n", r.artist.name, id, page.page);
        for album in &r.albums {
            let _ = writeln!(text, "  [{}] {}", album.id, album.name);
        }
        if r.more {
            let _ = writeln!(
                text,
                "下一页  {} artist {id} -p {} -l {}",
                crate::app_name(),
                u64::from(page.page) + 1,
                page.limit
            );
        }
        text
    })
}

pub fn album(id: u64, out: Output) -> Result<()> {
    let r = NeteaseClient::new()?.album_detail(id)?;
    out.show(&r, || {
        let mut text = format!(
            "{} [{}] · {} · {} 首\n",
            r.album.name,
            r.album.id,
            names(&r.artists),
            r.tracks.len()
        );
        list(&mut text, &r.tracks);
        text
    })
}

pub fn playlist(id: u64, out: Output) -> Result<()> {
    let p = NeteaseClient::new()?.playlist_detail(id)?;
    out.show(&p, || {
        let tracks = p.tracks.as_deref().unwrap_or_default();
        let mut text = format!(
            "{} [{}] · 已返回 {} / {} 首\n",
            p.name,
            p.id,
            tracks.len(),
            p.track_count
        );
        if let Some(who) = &p.creator {
            let _ = writeln!(text, "创建者  {} [{}]", who.name, who.id);
        }
        if let Some(desc) = &p.description {
            let _ = writeln!(text, "{desc}");
        }
        list(&mut text, tracks);
        text
    })
}

pub fn lyrics(id: u64, dir: Option<&Path>, out: Output) -> Result<()> {
    let lyric = NeteaseClient::new()?.track_lyric(id)?;
    if let Some(dir) = dir {
        let paths = save_lyrics(id, &lyric, dir)?;
        return out.show(&paths, || {
            let files = paths
                .lrc
                .iter()
                .chain(&paths.tlyric)
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>();
            if files.is_empty() {
                "暂无歌词".into()
            } else {
                files.join("\n")
            }
        });
    }
    out.show(&lyric, || match (&lyric.lrc, &lyric.tlyric) {
        (None, None) => "暂无歌词".into(),
        (Some(s), None) => s.clone(),
        (s, Some(t)) => format!(
            "{}\n\n--- Translation ---\n{t}",
            s.as_deref().unwrap_or_default()
        ),
    })
}

#[derive(Serialize)]
struct LyricFiles {
    lrc: Option<PathBuf>,
    tlyric: Option<PathBuf>,
}

fn save_lyrics(id: u64, lyric: &Lyric, dir: &Path) -> Result<LyricFiles> {
    let paths = LyricFiles {
        lrc: lyric.lrc.as_ref().map(|_| dir.join(format!("{id}.lrc"))),
        tlyric: lyric
            .tlyric
            .as_ref()
            .map(|_| dir.join(format!("{id}.tlyric.lrc"))),
    };
    for path in paths.lrc.iter().chain(&paths.tlyric) {
        files::unused(path)?;
    }
    for (path, content) in [(&paths.lrc, &lyric.lrc), (&paths.tlyric, &lyric.tlyric)] {
        if let (Some(path), Some(content)) = (path, content) {
            fs::create_dir_all(dir)?;
            let staged = tempfile::NamedTempFile::new_in(dir)?;
            fs::write(staged.path(), content)?;
            staged.persist_noclobber(path)?;
        }
    }
    Ok(paths)
}

pub fn download(args: &Download, out: Output) -> Result<()> {
    let id = args.song.id;
    if let Some(path) = &args.output {
        if !path.is_dir() {
            files::unused(path)?;
        }
    }
    let client = NeteaseClient::new()?;
    let audio = client.track_audio(id, args.quality.into())?;
    let ext = audio.extension();
    let filename = format!("{id}.{ext}");
    let dest = match &args.output {
        Some(path) if path.is_dir() => path.join(filename),
        Some(path) => path.clone(),
        None => PathBuf::from(filename),
    };
    if let Some(suffix) = dest.extension().and_then(|s| s.to_str()) {
        ensure!(
            suffix.eq_ignore_ascii_case(ext),
            "网易云实际返回 {ext}，请使用 .{ext} 后缀或将 -o 指向目录"
        );
    }
    let bytes = audio.download(&client, &dest)?;
    out.show(
        &json!({"id":id,"path":dest,"bytes":bytes,"format":ext,"bitrate":audio.bitrate()}),
        || format!("已下载 {} · {ext} · {bytes} 字节", dest.display()),
    )
}

pub fn fetch(id: u64, quality: QualityArg, parent: &Path, out: Output) -> Result<()> {
    let dest = parent.join(id.to_string());
    files::unused(&dest)?;
    ensure!(
        !parent.exists() || parent.is_dir(),
        "请选择输出目录 {}",
        parent.display()
    );
    let client = NeteaseClient::new()?;
    let track = client.track_detail(id)?;
    let audio = client.track_audio(id, quality.into())?;
    let ext = audio.extension();
    let lyrics = client.track_lyric(id)?;
    let bundle = prepare(&dest, &track, &lyrics, ext, |file| {
        Ok(audio.download(&client, file)?)
    })?;
    out.show(&bundle, || {
        format!(
            "{} - {} · {} 字节\n已保存到 {}",
            names(&track.artists),
            track.name,
            bundle.bytes,
            dest.display()
        )
    })
}

#[derive(Serialize)]
struct Bundle<'a> {
    track: &'a Track,
    metadata: PathBuf,
    audio: PathBuf,
    format: &'a str,
    bytes: u64,
    lyrics: Option<PathBuf>,
    translation: Option<PathBuf>,
}

// Build the whole song beside its destination. Failed downloads never
// leave a directory that could be mistaken for an importable song.
fn prepare<'a>(
    dest: &Path,
    track: &'a Track,
    lyric: &Lyric,
    ext: &'a str,
    download: impl FnOnce(&Path) -> Result<u64>,
) -> Result<Bundle<'a>> {
    files::unused(dest)?;
    let parent = files::parent(dest);
    fs::create_dir_all(parent)?;
    let work = tempfile::tempdir_in(parent)?;
    let id = track.id;
    let filename = format!("{id}.{ext}");
    let bytes = download(&work.path().join(&filename))?;
    ensure!(bytes > 0, "音频为空");
    let paths = save_lyrics(id, lyric, work.path())?;
    fs::write(
        work.path().join("track.json"),
        serde_json::to_vec_pretty(track)?,
    )?;
    let bundle = Bundle {
        track,
        bytes,
        format: ext,
        audio: dest.join(filename),
        metadata: dest.join("track.json"),
        lyrics: paths.lrc.map(|_| dest.join(format!("{id}.lrc"))),
        translation: paths.tlyric.map(|_| dest.join(format!("{id}.tlyric.lrc"))),
    };
    files::unused(dest)?;
    fs::rename(work.path(), dest)
        .with_context(|| format!("无法提交歌曲目录 {}", dest.display()))?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use netease_api::types::Album;

    fn demo() -> Track {
        Track {
            id: 42,
            name: "Sample".into(),
            artists: vec![Artist {
                id: 1,
                name: "Artist".into(),
            }],
            album: Album {
                id: 22,
                name: "EP".into(),
                pic_url: Some("https://example.org/art.png".into()),
            },
            duration_ms: 124_000,
        }
    }

    #[test]
    fn fetch_returns_usable_paths_and_does_not_replace_an_existing_song() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("中文 空格/42");
        let track = demo();
        let text = Lyric {
            lrc: Some("original".into()),
            tlyric: Some("translation".into()),
        };
        let bundle = prepare(&dest, &track, &text, "flac", |p| {
            fs::write(p, b"fLaC sample")?;
            Ok(11)
        })
        .unwrap();
        assert_eq!(fs::read(&bundle.audio).unwrap(), b"fLaC sample");
        assert_eq!(
            fs::read_to_string(bundle.lyrics.as_ref().unwrap()).unwrap(),
            "original"
        );
        assert_eq!(
            fs::read_to_string(bundle.translation.as_ref().unwrap()).unwrap(),
            "translation"
        );
        let json: Track = serde_json::from_slice(&fs::read(&bundle.metadata).unwrap()).unwrap();
        assert_eq!(json.album.id, 22);
        assert_eq!(serde_json::to_value(&bundle).unwrap()["format"], "flac");
        assert!(
            prepare(&dest, &track, &text, "flac", |p| {
                fs::write(p, b"other")?;
                Ok(5)
            })
            .is_err()
        );
        assert_eq!(fs::read(&bundle.audio).unwrap(), b"fLaC sample");
    }

    #[test]
    fn a_failed_transfer_discards_staging_and_instrumentals_have_no_dummy_files() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("42");
        let track = demo();
        let text = Lyric {
            lrc: None,
            tlyric: None,
        };
        assert!(
            prepare(&dest, &track, &text, "mp3", |p| {
                fs::write(p, b"partial")?;
                anyhow::bail!("test interruption")
            })
            .is_err()
        );
        assert_eq!(temp.path().read_dir().unwrap().count(), 0);
        let bundle = prepare(&dest, &track, &text, "mp3", |p| {
            fs::write(p, b"ID3 demo")?;
            Ok(8)
        })
        .unwrap();
        assert!(bundle.lyrics.is_none() && bundle.translation.is_none());
        assert_eq!(dest.read_dir().unwrap().count(), 2);
    }

    #[test]
    fn existing_translation_is_not_overwritten() {
        let temp = tempfile::tempdir().unwrap();
        let existing = temp.path().join("1.tlyric.lrc");
        fs::write(&existing, "prior").unwrap();
        let text = Lyric {
            lrc: Some("one".into()),
            tlyric: Some("two".into()),
        };
        assert!(save_lyrics(1, &text, temp.path()).is_err());
        assert_eq!(fs::read_to_string(existing).unwrap(), "prior");
        assert!(!temp.path().join("1.lrc").exists());
    }
}
