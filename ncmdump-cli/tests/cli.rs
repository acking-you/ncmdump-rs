//! Exercise the compiled CLI without a live account, network or desktop.
use serde_json::Value;
use std::{
    fs,
    process::{Command, Output, Stdio},
};

fn run(args: &[&str], home: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ncmdump-cli"))
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .current_dir(home)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn expect_failure(out: &Output, code: i32) -> Value {
    assert_eq!(out.status.code(), Some(code));
    assert_eq!(out.stdout, b"");
    let err: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert_eq!(err["code"], code);
    assert!(err["error"].is_string());
    err
}

#[cfg(unix)]
#[test]
fn account_queries_do_not_open_login_or_write_to_disk() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        &["me", "--json"][..],
        &["--json", "status"],
        &["whoami", "--json"],
        &["login", "--check", "--json"],
        &["bili-me", "--json"],
    ] {
        let error = expect_failure(&run(args, dir.path()), 3);
        assert!(error["error"].as_str().unwrap().contains("ncmdump-cli "));
    }
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn invalid_import_preserves_login_and_logout_only_clears_this_service() {
    let dir = tempfile::tempdir().unwrap();
    let config = if cfg!(target_os = "macos") {
        dir.path().join("Library/Application Support/ncmdump")
    } else {
        dir.path().join(".config/ncmdump")
    };
    fs::create_dir_all(&config).unwrap();
    let path = config.join("session.json");
    let sibling = config.join("bilibili_session.json");
    let prev = br#"{"MUSIC_U":"previous-test-value"}"#;
    fs::write(&path, prev).unwrap();
    fs::write(&sibling, "{}").unwrap();
    expect_failure(&run(&["--json", "login", "--stdin"], dir.path()), 1);
    assert_eq!(fs::read(&path).unwrap(), prev);
    for _ in 0..2 {
        let res = run(&["logout", "--json"], dir.path());
        assert!(res.status.success());
        let state: Value = serde_json::from_slice(&res.stdout).unwrap();
        assert_eq!(state["logged_in"], false);
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(&sibling).unwrap(), "{}");
    }
}

#[test]
fn wrong_resource_and_bad_arguments_fail_before_network() {
    let dir = tempfile::tempdir().unwrap();
    let err = expect_failure(
        &run(
            &["info", "https://music.163.com/artist?id=9", "--json"],
            dir.path(),
        ),
        2,
    );
    assert!(err["error"].as_str().unwrap().contains("song"));
    expect_failure(&run(&["search", "  ", "--json"], dir.path()), 2);
    expect_failure(&run(&["s", "abc", "-p", "0", "--json"], dir.path()), 2);
    let err = expect_failure(
        &run(
            &["login", "mock-input-sensitive", "--check", "--json"],
            dir.path(),
        ),
        2,
    );
    assert!(!err.to_string().contains("mock-input-sensitive"));
    let file = dir.path().join("existing.mp3");
    fs::write(&file, b"prior").unwrap();
    expect_failure(
        &run(&["dl", "1", "-o", "existing.mp3", "--json"], dir.path()),
        1,
    );
    expect_failure(
        &run(&["fetch", "1", "-o", "existing.mp3", "--json"], dir.path()),
        1,
    );
    assert_eq!(fs::read(file).unwrap(), b"prior");
    fs::create_dir(dir.path().join("42")).unwrap();
    expect_failure(&run(&["fetch", "42", "--json"], dir.path()), 1);
}

#[test]
fn dump_reports_failures_and_never_clobbers_prior_output() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/test.ncm");
    let input = home.join("test.NCM");
    fs::copy(fixture, &input).unwrap();
    let res = run(&["dump", "-d", ".", "-r", "-o", "output", "--json"], home);
    assert!(
        res.status.success(),
        "{}",
        String::from_utf8_lossy(&res.stderr)
    );
    let items: Value = serde_json::from_slice(&res.stdout).unwrap();
    let audio = home.join(items[0]["path"].as_str().unwrap());
    assert!(audio.is_file());
    fs::write(&audio, b"keep me").unwrap();
    let duplicate = run(&["dump", "test.NCM", "-o", "output", "--json"], home);
    expect_failure(&duplicate, 1);
    assert_eq!(fs::read(audio).unwrap(), b"keep me");
    assert!(input.is_file());
    let missing = run(&["dump", "absent.ncm"], home);
    assert!(!missing.status.success());
}

#[test]
fn login_help_and_completion_are_available_offline() {
    let dir = tempfile::tempdir().unwrap();
    let res = run(&["help", "login"], dir.path());
    let help = String::from_utf8(res.stdout).unwrap();
    assert!(res.status.success());
    for option in ["--refresh", "--web", "--qr", "--check", "--stdin"] {
        assert!(help.contains(option));
    }
    assert!(!help.contains("MUSIC_U"));
    let res = run(&["completions", "zsh"], dir.path());
    assert!(res.status.success());
    assert!(res.stdout.starts_with(b"#compdef ncmdump-cli"));
}
