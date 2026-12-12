use crate::{
    args::{BiliFormatArg, Page},
    files,
    login::show_qr,
    output::Output,
};
use anyhow::{Result, bail, ensure};
use bilibili_api::{
    BilibiliClient,
    auth::{BiliSession, QrPollStatus},
    error::BilibiliError,
    types::AudioFormat,
};
use serde_json::json;
use std::{
    fmt::Write,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

pub fn login(out: Output) -> Result<()> {
    let client = BilibiliClient::new()?;
    let qr = client.qr_generate()?;
    show_qr(&qr.url, "哔哩哔哩 App")?;
    let start = Instant::now();
    let mut scanned = false;
    while start.elapsed() < Duration::from_secs(180) {
        thread::sleep(Duration::from_secs(2));
        match client.qr_poll(&qr.qrcode_key)? {
            QrPollStatus::Success(session) => {
                ensure!(session.is_logged_in(), "未收到有效登录信息");
                session.save()?;
                return me(out);
            }
            QrPollStatus::Scanned if !scanned => {
                scanned = true;
                eprintln!("已扫码，请在手机上确认。");
            }
            QrPollStatus::Expired => bail!("二维码已过期，请重新运行 bili-login"),
            QrPollStatus::Waiting | QrPollStatus::Scanned => {}
        }
    }
    bail!("扫码超时，请重新运行 bili-login")
}

pub fn logout(out: Output) -> Result<()> {
    BiliSession::clear()?;
    out.show(&json!({"logged_in":false}), || {
        "已清除本机 Bilibili 登录状态".into()
    })
}

pub fn me(out: Output) -> Result<()> {
    let client = BilibiliClient::new()?;
    ensure!(client.session().is_logged_in(), BilibiliError::NotLoggedIn);
    let info = client.user_info()?;
    ensure!(info.is_login && info.mid > 0, BilibiliError::NotLoggedIn);
    out.show(&info, || {
        format!(
            "User:   {} (mid={})\nAvatar: {}\nVIP:    {}",
            info.name,
            info.mid,
            info.face,
            if info.vip_status > 0 {
                "active"
            } else {
                "none"
            }
        )
    })
}

pub fn search(query: &str, page: Page, out: Output) -> Result<()> {
    let mut result =
        BilibiliClient::new()?.search_video(query, u64::from(page.page), page.limit)?;
    for v in &mut result.results {
        v.title = v
            .title
            .replace("<em class=\"keyword\">", "")
            .replace("</em>", "");
    }
    out.show(&result, || {
        let mut s = format!("共 {} 条 · 第 {} 页\n", result.num_results, page.page);
        for v in &result.results {
            let _ = writeln!(
                s,
                "  [{}] {} - {} ({})",
                v.bvid, v.author, v.title, v.duration
            );
        }
        s
    })
}

pub fn info(bvid: &str, out: Output) -> Result<()> {
    let v = BilibiliClient::new()?.video_detail(bvid)?;
    out.show(&v, || {
        let mut s = format!(
            "Title:    {}\nBV ID:    {}\nAV ID:    {}\nCID:      {}\n\
             Author:   {} (mid={})\nDuration: {}:{:02}\nCover:    {}\n",
            v.title,
            v.bvid,
            v.aid,
            v.cid,
            v.owner.name,
            v.owner.mid,
            v.duration / 60,
            v.duration % 60,
            v.pic
        );
        if v.pages.len() > 1 {
            for p in &v.pages {
                let _ = writeln!(
                    s,
                    "  P{}: {} (cid={}, {}s)",
                    p.page, p.part, p.cid, p.duration
                );
            }
        }
        s
    })
}

pub fn download(
    bvid: &str,
    format: BiliFormatArg,
    output: Option<&Path>,
    out: Output,
) -> Result<()> {
    ensure!(
        bvid.starts_with("BV") && bvid.bytes().all(|b| b.is_ascii_alphanumeric()),
        "请提供 BV 号"
    );
    let fmt = match format {
        BiliFormatArg::Mp3 => AudioFormat::Mp3,
        BiliFormatArg::Flac => AudioFormat::Flac,
    };
    let dest = output.map_or_else(
        || PathBuf::from(format!("{bvid}.{}", fmt.extension())),
        Path::to_path_buf,
    );
    files::unused(&dest)?;
    ensure!(
        bilibili_api::download::ffmpeg_available(),
        "请先安装 ffmpeg"
    );
    let dir = files::parent(&dest);
    std::fs::create_dir_all(dir)?;
    let work = tempfile::tempdir_in(dir)?;
    let staged = work.path().join(format!("audio.{}", fmt.extension()));
    let size = BilibiliClient::new()?.download_audio(bvid, &staged, fmt)?;
    files::publish(&staged, &dest)?;
    out.show(&json!({"bvid":bvid,"path":dest,"bytes":size}), || {
        format!("已下载 {} ({size} 字节)", dest.display())
    })
}
