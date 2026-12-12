//! User profile API.
//!
//! Endpoint: `POST /weapi/nuser/account/get`
//!
//! Request: `{}` (empty object, authentication is via cookie).
//!
//! Response:
//! ```json
//! {
//!   "code": 200,
//!   "profile": {
//!     "userId": 10001,
//!     "nickname": "用户名",
//!     "avatarUrl": "https://p1.music.126.net/..."
//!   }
//! }
//! ```
//!
//! Returns code 301 if the cookie is invalid or expired.

use crate::client::NeteaseClient;
use crate::error::{NeteaseError, Result};
use crate::types::UserProfile;
use serde_json::json;

impl NeteaseClient {
    /// Get the current logged-in user's profile.
    ///
    /// # Errors
    ///
    /// - [`NeteaseError::NotLoggedIn`] — no `MUSIC_U` cookie configured
    /// - [`NeteaseError::Api`] with code 301 — cookie expired
    pub fn user_info(&self) -> Result<UserProfile> {
        if !self.session().is_logged_in() {
            return Err(NeteaseError::NotLoggedIn);
        }
        let data = json!({});
        let resp = self.request("/nuser/account/get", &data)?;
        parse_profile(&resp["profile"])
    }
}

fn parse_profile(p: &serde_json::Value) -> Result<UserProfile> {
    let id = p["userId"]
        .as_u64()
        .filter(|id| *id > 0)
        .ok_or(NeteaseError::NotLoggedIn)?;
    let nickname = p["nickname"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or(NeteaseError::NotLoggedIn)?;
    Ok(UserProfile {
        id,
        nickname: nickname.to_owned(),
        avatar_url: p["avatarUrl"].as_str().map(String::from),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_success_code_alone_does_not_mean_authenticated() {
        for profile in [
            json!(null),
            json!({}),
            json!({"userId":0,"nickname":"Guest"}),
            json!({"userId":4,"nickname":" "}),
        ] {
            assert!(matches!(
                parse_profile(&profile),
                Err(NeteaseError::NotLoggedIn)
            ));
        }
        assert_eq!(
            parse_profile(&json!({"userId":7,"nickname":"Test"}))
                .unwrap()
                .id,
            7
        );
    }
}
