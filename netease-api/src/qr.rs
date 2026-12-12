//! Interactive device login. The challenge belongs to a fresh anonymous client.

use crate::{NeteaseClient, NeteaseError, Result, auth::Session};
use reqwest::header::{HeaderMap, SET_COOKIE};
use serde_json::{Value, json};
use std::time::Duration;

pub struct Challenge {
    client: NeteaseClient,
    key: String,
}

pub enum Scan {
    Waiting,
    Scanned,
    Expired,
    Authorized(Session),
}

impl Challenge {
    pub fn start(timeout: Duration) -> Result<Self> {
        let client = NeteaseClient::with_session(Session::default())?;
        let response: Value = client
            .post("/login/qrcode/unikey", &json!({"type":1,"csrf_token":""}))
            .timeout(timeout)
            .send()?
            .error_for_status()?
            .json()?;
        let key = response["unikey"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| login_error(&response))?
            .to_owned();
        Ok(Self { client, key })
    }

    /// Render this URL as a local QR code. It must never be logged.
    pub fn scan_url(&self) -> String {
        format!(
            "https://music.163.com/login?codekey={}",
            urlencoding::encode(&self.key)
        )
    }

    pub fn poll(&self, timeout: Duration) -> Result<Scan> {
        let mut response = self
            .client
            .post(
                "/login/qrcode/client/login",
                &json!({"type":1,"key":self.key,"csrf_token":""}),
            )
            .timeout(timeout)
            .send()?
            .error_for_status()?;
        let result: Value = serde_json::from_reader(&mut response)?;
        status(&result, response.headers())
    }
}

fn login_error(response: &Value) -> NeteaseError {
    NeteaseError::Api {
        code: response["code"].as_i64().unwrap_or(-1),
        message: "网易云未完成扫码授权".into(),
    }
}

fn status(result: &Value, headers: &HeaderMap) -> Result<Scan> {
    match result["code"].as_i64() {
        Some(800) => Ok(Scan::Expired),
        Some(801) => Ok(Scan::Waiting),
        Some(802) => Ok(Scan::Scanned),
        Some(803) => {
            let session = Session {
                music_u: headers
                    .get_all(SET_COOKIE)
                    .iter()
                    .filter_map(|h| h.to_str().ok()?.split(';').next()?.strip_prefix("MUSIC_U="))
                    .find(|v| !v.is_empty())
                    .map(str::to_owned),
            };
            if session.is_logged_in() {
                Ok(Scan::Authorized(session))
            } else {
                Err(NeteaseError::Other(
                    "授权响应无有效登录信息，请在网易云官网完成验证".into(),
                ))
            }
        }
        _ => Err(login_error(result)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_confirmed_scans_yield_a_login() {
        let mut headers = HeaderMap::new();
        assert!(status(&json!({"code":803}), &headers).is_err());
        headers.append(SET_COOKIE, "other=value".parse().unwrap());
        headers.append(SET_COOKIE, "MUSIC_U=example; HttpOnly".parse().unwrap());
        assert!(matches!(
            status(&json!({"code":800}), &headers),
            Ok(Scan::Expired)
        ));
        assert!(matches!(
            status(&json!({"code":801}), &headers),
            Ok(Scan::Waiting)
        ));
        assert!(matches!(
            status(&json!({"code":802}), &headers),
            Ok(Scan::Scanned)
        ));
        assert!(matches!(
            status(&json!({"code":8821}), &headers),
            Err(NeteaseError::Api { code: 8821, .. })
        ));
        assert!(matches!(
            status(&json!({"code":803}), &headers),
            Ok(Scan::Authorized(s)) if s.music_u.as_deref() == Some("example")
        ));
    }
}
