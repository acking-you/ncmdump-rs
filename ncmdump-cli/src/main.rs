mod args;
mod bili;
mod files;
mod login;
mod music;
mod output;

use anyhow::{Result, ensure};
use args::{Cli, Command};
use clap::{CommandFactory, Parser};
use output::Output;
use serde_json::json;
use std::{io, path::Path, process::ExitCode};

fn app_name() -> &'static str {
    if std::env::args_os()
        .next()
        .is_some_and(|name| Path::new(&name).file_stem().is_some_and(|s| s == "ncm"))
    {
        "ncm"
    } else {
        "ncmdump-cli"
    }
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) if err.use_stderr() => {
            let flags: Vec<_> = std::env::args_os()
                .skip(1)
                .take_while(|s| s != "--")
                .collect();
            let json = flags.iter().any(|s| s == "--json");
            let login = flags
                .iter()
                .find(|s| *s != "--json")
                .is_some_and(|s| s == "login");
            if !login && !json {
                err.exit();
            }
            let message = if login {
                format!(
                    "登录参数有误，请用 {} login --help 查看选项和取值范围",
                    app_name()
                )
            } else {
                err.to_string().trim().to_owned()
            };
            if json {
                eprintln!("{}", json!({"code":2,"error":message}));
            } else {
                eprintln!("错误：{message}");
            }
            return ExitCode::from(2);
        }
        Err(err) => err.exit(),
    };
    let out = Output { json: cli.json };
    match run(cli.command, out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => out.failure(&err),
    }
}

fn run(command: Command, out: Output) -> Result<()> {
    match command {
        Command::Login(login) => login::login(login, out),
        Command::Me => login::check(out),
        Command::Logout => {
            netease_api::auth::Session::clear()?;
            out.show(&json!({"logged_in":false}), || {
                "已清除本机网易云登录状态".into()
            })
        }
        Command::Search {
            keywords,
            kind,
            page,
        } => music::search(&keywords.join(" "), kind, page, out),
        Command::Info(song) => music::info(song.id, out),
        Command::Album { album } => music::album(album, out),
        Command::Artist { artist, page } => music::artist(artist, page, out),
        Command::Playlist { playlist } => music::playlist(playlist, out),
        Command::Lyric { song, dir } => music::lyrics(song.id, dir.as_deref(), out),
        Command::Download(args) => music::download(&args, out),
        Command::Fetch {
            song,
            quality,
            output,
        } => music::fetch(song.id, quality, &output, out),
        Command::Dump {
            files,
            directory,
            recursive,
            output,
            remove,
        } => files::dump(
            files,
            directory.as_deref(),
            recursive,
            output.as_deref(),
            remove,
            out,
        ),
        Command::BiliLogin { check: true } | Command::BiliMe => bili::me(out),
        Command::BiliLogin { check: false } => bili::login(out),
        Command::BiliLogout => bili::logout(out),
        Command::BiliSearch { keywords, page } => bili::search(&keywords.join(" "), page, out),
        Command::BiliInfo { bvid } => bili::info(&bvid, out),
        Command::BiliDownload {
            bvid,
            format,
            output,
        } => bili::download(&bvid, format, output.as_deref(), out),
        Command::Completions { shell } => {
            ensure!(!out.json, "补全脚本是纯文本，请移除 --json");
            let name = app_name();
            clap_complete::generate(
                shell,
                &mut Cli::command().name(name),
                name,
                &mut io::stdout(),
            );
            Ok(())
        }
    }
}
