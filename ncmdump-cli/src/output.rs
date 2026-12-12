use anyhow::Result;
use bilibili_api::error::BilibiliError;
use netease_api::NeteaseError;
use serde::Serialize;
use std::{
    io::{self, Write},
    process::ExitCode,
};

#[derive(Clone, Copy)]
pub struct Output {
    pub json: bool,
}

impl Output {
    pub fn show(self, data: &impl Serialize, human: impl FnOnce() -> String) -> Result<()> {
        let mut stdout = io::stdout().lock();
        if self.json {
            serde_json::to_writer(&mut stdout, data)?;
            writeln!(stdout)?;
        } else {
            writeln!(stdout, "{}", human().trim_end())?;
        }
        Ok(())
    }

    pub fn failure(self, err: &anyhow::Error) -> ExitCode {
        if err
            .downcast_ref::<io::Error>()
            .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
            || err
                .downcast_ref::<serde_json::Error>()
                .is_some_and(|e| e.io_error_kind() == Some(io::ErrorKind::BrokenPipe))
        {
            return ExitCode::SUCCESS;
        }
        let (code, message) = diagnostic(err);
        if self.json {
            eprintln!("{}", serde_json::json!({"code":code,"error":message}));
        } else {
            eprintln!("错误：{message}");
        }
        ExitCode::from(code)
    }
}

fn diagnostic(err: &anyhow::Error) -> (u8, String) {
    let app = crate::app_name();
    match err.downcast_ref::<NeteaseError>() {
        Some(NeteaseError::NotLoggedIn | NeteaseError::Api { code: 301, .. }) => {
            return (
                3,
                format!("网易云账号未登录或已过期，请运行 {app} login 扫码授权"),
            );
        }
        Some(NeteaseError::Api { code: 8821, .. }) => {
            let help = if cfg!(target_os = "macos") {
                format!("请运行 {app} login --web --refresh，在网易云官网窗口完成验证")
            } else {
                "请在网易云官网完成账号验证后重试".into()
            };
            return (3, format!("网易云要求额外验证（8821）。{help}"));
        }
        Some(NeteaseError::Api { code: -460, .. }) => {
            return (
                1,
                "网易云暂时限制了本次请求（-460），请稍后重试。当前登录状态未更改。".into(),
            );
        }
        Some(NeteaseError::Api {
            code: 50_000_005, ..
        }) => {
            return (
                1,
                format!("网易云拒绝了本次请求（50000005），请运行 {app} status 检查登录状态"),
            );
        }
        Some(NeteaseError::Http(e)) => {
            let reason = if let Some(status) = e.status() {
                format!("HTTP {status}")
            } else if e.is_timeout() {
                "请求超时".into()
            } else if e.is_connect() {
                "连接失败".into()
            } else {
                "网络或响应异常".into()
            };
            return (1, format!("网易云请求失败，{reason}"));
        }
        _ => {}
    }
    match err.downcast_ref::<BilibiliError>() {
        Some(BilibiliError::NotLoggedIn) => {
            (3, format!("Bilibili 账号未登录，请运行 {app} bili-login"))
        }
        Some(BilibiliError::Http(_)) => (1, "Bilibili 请求失败，请检查网络或稍后再试".into()),
        _ => (1, format!("{err:#}")),
    }
}
