use crate::{args::Login, output::Output};
use anyhow::{Context, Result, bail, ensure};
use netease_api::{
    NeteaseClient, NeteaseError,
    auth::Session,
    qr::{Challenge, Scan},
    types::UserProfile,
};
use std::{
    io::{self, BufRead, IsTerminal, Read},
    thread,
    time::{Duration, Instant},
};

pub fn check(out: Output) -> Result<()> {
    let account = NeteaseClient::new()?.user_info()?;
    display(&account, out)
}

fn display(profile: &UserProfile, out: Output) -> Result<()> {
    out.show(profile, || {
        format!(
            "已登录网易云音乐  {}  (ID {})",
            profile.nickname, profile.id
        )
    })
}

pub fn login(args: Login, out: Output) -> Result<()> {
    if args.check {
        return check(out);
    }
    let session = if let Some(legacy) = args.method.legacy {
        eprintln!("请改用扫码登录或 --stdin，避免在命令历史中记录登录凭据。");
        Session {
            music_u: Some(legacy),
        }
    } else if args.method.stdin {
        ensure!(
            !io::stdin().is_terminal(),
            "--stdin 仅接收管道输入。直接使用 login 即可扫码。"
        );
        let mut value = String::new();
        io::stdin().lock().take(16_385).read_line(&mut value)?;
        ensure!(value.len() <= 16_384, "登录输入过长");
        Session {
            music_u: Some(value.trim().to_owned()),
        }
    } else {
        if !args.refresh {
            let active = NeteaseClient::new()?;
            match active.user_info() {
                Ok(profile) => return display(&profile, out),
                Err(NeteaseError::NotLoggedIn | NeteaseError::Api { code: 301, .. }) => {}
                Err(e) => return Err(e.into()),
            }
        }
        let use_web = args.method.web
            || (!args.method.qr
                && cfg!(target_os = "macos")
                && std::env::var_os("SSH_CONNECTION").is_none());
        if use_web {
            web(args.timeout)?
        } else {
            terminal(args.timeout)?
        }
    };
    ensure!(session.is_logged_in(), "未收到有效登录信息，保留原登录状态");
    let client = NeteaseClient::with_session(session)?;
    let profile = client.user_info()?;
    client
        .session()
        .save()
        .context("授权已通过，无法保存本机登录状态")?;
    display(&profile, out)
}

pub fn show_qr(url: &str, app: &str) -> Result<()> {
    use qrcode::render::unicode::Dense1x2;
    ensure!(
        io::stderr().is_terminal(),
        "二维码只能显示在交互式终端，请直接在终端运行登录命令"
    );
    let code = qrcode::QrCode::new(url.as_bytes()).context("无法生成二维码")?;
    let text = code
        .render::<Dense1x2>()
        .dark_color(Dense1x2::Dark)
        .light_color(Dense1x2::Light)
        .build();
    eprintln!("请用{app}扫码，并在手机上确认");
    for line in text.lines() {
        eprintln!("\x1b[30;47m{line}\x1b[0m");
    }
    Ok(())
}

fn terminal(timeout: u32) -> Result<Session> {
    ensure!(
        io::stderr().is_terminal(),
        "请在交互式终端中运行 login --qr"
    );
    let duration = Duration::from_secs(u64::from(timeout));
    let start = Instant::now();
    let challenge = Challenge::start(duration.min(Duration::from_secs(30)))?;
    show_qr(&challenge.scan_url(), "网易云音乐 App")?;
    let mut scanned = false;
    loop {
        thread::sleep(Duration::from_secs(2).min(duration.saturating_sub(start.elapsed())));
        let remaining = duration.saturating_sub(start.elapsed());
        ensure!(!remaining.is_zero(), "扫码超时，请重新运行 login");
        match challenge.poll(remaining.min(Duration::from_secs(15)))? {
            Scan::Authorized(session) => return Ok(session),
            Scan::Expired => bail!("二维码已过期或被取消，请重新运行 login"),
            Scan::Scanned if !scanned => {
                scanned = true;
                eprintln!("已扫码，请在手机上确认登录。");
            }
            Scan::Scanned | Scan::Waiting => {}
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn web(_: u32) -> Result<Session> {
    bail!("网页扫码窗口仅支持 macOS，请在终端使用 login --qr")
}

#[cfg(target_os = "macos")]
fn web(timeout: u32) -> Result<Session> {
    #[expect(
        unsafe_code,
        reason = "the macOS login bridge is compiled alongside this binary"
    )]
    unsafe extern "C" {
        fn ncm_login(seconds: u32, output: *mut u8, capacity: usize) -> i32;
    }
    eprintln!("请在网易云音乐官网窗口扫码并完成验证。关闭窗口可取消。");
    let mut value = vec![0u8; 16_384];
    // SAFETY: called synchronously from main. The native function only writes
    // up to capacity bytes, never retaining the pointer beyond this call.
    #[expect(
        unsafe_code,
        reason = "bounded synchronous call to the macOS login bridge"
    )]
    let written = unsafe { ncm_login(timeout, value.as_mut_ptr(), value.len()) };
    match written {
        -1 => bail!("已取消登录，保留原账号"),
        -2 => bail!("网页登录超时，请重新运行 login"),
        -3 => bail!("网易云登录页暂时无法打开，请检查网络"),
        1..=16_384 => {
            value.truncate(usize::try_from(written)?);
            let token =
                String::from_utf8(value).map_err(|_| anyhow::anyhow!("登录响应格式异常"))?;
            Ok(Session {
                music_u: Some(token),
            })
        }
        _ => bail!("未获得可用的网易云登录信息"),
    }
}
