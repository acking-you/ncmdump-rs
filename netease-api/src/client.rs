//! HTTP client for Netease Cloud Music WEAPI.
//!
//! POST requests go through the WEAPI encryption scheme:
//!
//! 1. Serialize parameters as JSON
//! 2. Double AES-128-CBC encrypt → `params` (base64)
//! 3. RSA encrypt the random AES key → `encSecKey` (hex)
//! 4. POST to `https://music.163.com/weapi{endpoint}` with URL-encoded body
//!
//! The server responds with JSON containing a `code` field (200 = success).
//!
//! # Response format
//!
//! All API responses share this envelope:
//!
//! ```json
//! {
//!   "code": 200,
//!   ...endpoint-specific fields...
//! }
//! ```
//!
//! Non-200 codes are mapped to [`NeteaseError::Api`](crate::NeteaseError::Api).

use crate::auth::Session;
use crate::crypto::weapi_encrypt;
use crate::error::{NeteaseError, Result};
use reqwest::blocking::{Client, RequestBuilder};
use serde_json::Value;
use std::path::Path;
use std::{fs, io};

const BASE_URL: &str = "https://music.163.com";
const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) \
    AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

/// Blocking HTTP client for the Netease Cloud Music API.
///
/// Holds a [`reqwest::blocking::Client`] and a [`Session`] (cookie store).
/// API methods are implemented in separate modules (`search`, `track`,
/// `playlist`, `user`) as `impl NeteaseClient` blocks.
pub struct NeteaseClient {
    http: Client,
    session: Session,
}

impl NeteaseClient {
    /// Use this platform's saved account, or anonymous access if none is saved.
    pub fn new() -> Result<Self> {
        Self::with_session(Session::load()?)
    }

    /// Create a client with an explicit [`Session`] (useful for testing
    /// or when the cookie is provided programmatically).
    pub fn with_session(session: Session) -> Result<Self> {
        let http = Client::builder()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(30))
            .build()?;
        Ok(Self { http, session })
    }

    /// Return a reference to the current session.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Send a WEAPI-encrypted POST request to the given endpoint.
    ///
    /// `endpoint` is the path after `/weapi`, e.g. `/song/detail`.
    /// `data` is the JSON object to encrypt and send as the request body.
    ///
    /// Returns the full JSON response on success (code 200).
    /// Returns [`NeteaseError::Api`] if the response `code` is not 200.
    pub fn request(&self, endpoint: &str, data: &Value) -> Result<Value> {
        Self::api_response(self.post(endpoint, data))
    }

    /// Public album listings use the catalog GET route without account data.
    pub(crate) fn artist_catalog(&self, id: u64, limit: u64, offset: u64) -> Result<Value> {
        let request = self
            .http
            .get(format!("{BASE_URL}/api/artist/albums/{id}"))
            .header("Referer", "https://music.163.com/")
            .query(&[("limit", limit), ("offset", offset)]);
        Self::api_response(request)
    }

    fn api_response(request: RequestBuilder) -> Result<Value> {
        let resp = request.send()?.error_for_status()?;
        let json: Value = resp.json()?;

        let code = json
            .get("code")
            .and_then(Value::as_i64)
            .ok_or_else(|| NeteaseError::Other("网易云响应缺少状态码".into()))?;
        if code != 200 {
            let msg = json
                .get("message")
                .or_else(|| json.get("msg"))
                .and_then(Value::as_str)
                .unwrap_or("unknown error")
                .to_owned();
            return Err(NeteaseError::Api { code, message: msg });
        }

        Ok(json)
    }

    pub(crate) fn post(&self, endpoint: &str, data: &Value) -> RequestBuilder {
        let payload = weapi_encrypt(&data.to_string());
        let url = format!("{BASE_URL}/weapi{endpoint}");

        let mut req = self
            .http
            .post(&url)
            .header("Referer", "https://music.163.com")
            .header("Content-Type", "application/x-www-form-urlencoded");

        if let Some(cookie) = self.session.cookie_header() {
            req = req.header("Cookie", cookie);
        }

        let body = format!(
            "params={}&encSecKey={}",
            urlencoding::encode(&payload.params),
            payload.enc_sec_key,
        );

        req.body(body)
    }

    /// Stream a file into a new destination. Never publish a partial file.
    pub fn download(&self, url: &str, dest: &Path) -> Result<u64> {
        self.download_file(url, dest, None)
    }

    pub(crate) fn download_file(
        &self,
        url: &str,
        dest: &Path,
        expected: Option<u64>,
    ) -> Result<u64> {
        if dest.try_exists()? {
            return Err(NeteaseError::Other(format!(
                "文件已存在，请换一个输出路径：{}",
                dest.display()
            )));
        }
        let mut resp = self
            .http
            .get(url)
            .header("Referer", "https://music.163.com/")
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(reqwest::Error::without_url)?;
        let mime = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        if resp.status() != reqwest::StatusCode::OK
            || mime.starts_with("text/")
            || mime.contains("json")
            || mime.contains("xml")
        {
            return Err(NeteaseError::Other("下载服务未返回完整媒体文件".into()));
        }
        let length = expected.or_else(|| resp.content_length());
        save_download(&mut resp, dest, length)
    }
}

fn save_download(reader: &mut impl io::Read, dest: &Path, length: Option<u64>) -> Result<u64> {
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    let bytes = io::copy(reader, &mut temp)?;
    if bytes == 0 || length.is_some_and(|n| n != bytes) {
        return Err(NeteaseError::Other("下载不完整，未保存文件".into()));
    }
    temp.persist_noclobber(dest).map_err(|e| e.error)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        thread,
        time::Duration,
    };

    #[test]
    fn media_transfers_check_http_status_type_and_length() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("sample.mp3");
        let client = NeteaseClient {
            http: Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap(),
            session: Session {
                music_u: Some("test-only".into()),
            },
        };
        for (status, mime, expected, success) in [
            ("403 Forbidden", "text/plain", 8, false),
            ("206 Partial Content", "audio/mpeg", 8, false),
            ("200 OK", "text/html; charset=utf-8", 8, false),
            ("200 OK", "application/json", 8, false),
            ("200 OK", "audio/mpeg", 10, false),
            ("200 OK", "audio/mpeg", 8, true),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!(
                "http://{}/audio?test=private",
                listener.local_addr().unwrap()
            );
            let server = thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                for line in BufReader::new(&socket).lines() {
                    let line = line.unwrap();
                    if line.is_empty() {
                        break;
                    }
                    assert!(!line.to_ascii_lowercase().starts_with("cookie:"));
                }
                write!(
                    socket,
                    "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: 8\r\n\
                     Connection: close\r\n\r\nID3 demo"
                )
                .unwrap();
            });
            let result = client.download_file(&url, &dest, Some(expected));
            server.join().unwrap();
            assert_eq!(result.is_ok(), success);
            assert_eq!(dest.exists(), success);
            if let Err(e) = result {
                assert!(!e.to_string().contains("private"));
            }
        }
        assert_eq!(fs::read(dest).unwrap(), b"ID3 demo");
    }

    #[test]
    fn truncated_and_existing_files_are_not_published() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("歌曲/sample.mp3");
        assert!(save_download(&mut &b"abc"[..], &dest, Some(8)).is_err());
        assert!(!dest.exists());
        assert!(save_download(&mut &b""[..], &dest, None).is_err());
        assert_eq!(save_download(&mut &b"abc"[..], &dest, Some(3)).unwrap(), 3);
        assert!(save_download(&mut &b"def"[..], &dest, None).is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"abc");
        assert_eq!(fs::read_dir(dest.parent().unwrap()).unwrap().count(), 1);
    }
}
