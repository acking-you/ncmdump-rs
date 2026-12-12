use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use url::Url;

#[derive(Parser)]
#[command(
    name = "ncmdump-cli",
    version,
    about = "网易云音乐搜索、扫码登录与音频整理，也支持 Bilibili 和本地 NCM 文件",
    after_help = "示例（安装短命令后）\n  ncm login\n  ncm search 陈奕迅 孤勇者 -l 5\n  ncm info 'https://music.163.com/#/song?id=1901371647' --json\n  ncm fetch 1901371647 -o ./music\n  ncm help login"
)]
pub struct Cli {
    /// 输出可直接交给 jq 的 JSON，进度和错误写到 stderr
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// 扫码登录网易云音乐，已有账号时核验当前登录
    Login(Login),
    /// 核对当前网易云账号
    #[command(visible_aliases = ["status", "whoami"])]
    Me,
    /// 清除本机网易云登录状态
    Logout,
    /// 搜索歌曲、歌手、专辑或歌单
    #[command(
        visible_alias = "s",
        after_help = "示例\n  ncm s 周杰伦 晴天 -l 5\n  ncm search 陈奕迅 -t album -p 2 --json"
    )]
    Search {
        /// 关键词，支持多个词
        #[arg(required = true, num_args = 1.., value_parser = keyword)]
        keywords: Vec<String>,
        /// 搜索类型
        #[arg(short = 't', long = "type", default_value = "track")]
        kind: SearchKind,
        #[command(flatten)]
        page: Page,
    },
    /// 查看歌曲、歌手、专辑、时长和封面
    #[command(visible_alias = "i")]
    Info(Song),
    /// 查看歌词，可将原文和译文分开保存
    #[command(visible_alias = "lyrics")]
    Lyric {
        #[command(flatten)]
        song: Song,
        /// 分别保存 `<ID>.lrc` 和 `<ID>.tlyric.lrc`
        #[arg(short = 'o', long = "out-dir", value_name = "DIR")]
        dir: Option<PathBuf>,
    },
    /// 下载单首音频，默认按实际格式命名
    #[command(visible_alias = "dl")]
    Download(Download),
    /// 一次保存音频、歌曲信息、封面链接和可用歌词到新目录
    #[command(
        after_help = "示例\n  ncm fetch 1901371647 -o ./music --json\n输出位于 ./music/1901371647/，已有同名目录时停止。"
    )]
    Fetch {
        #[command(flatten)]
        song: Song,
        #[arg(short, long, default_value = "exhigh")]
        quality: QualityArg,
        /// 父目录，歌曲保存到其中的 `<ID>/` 子目录
        #[arg(short, long, value_name = "DIR", default_value = ".")]
        output: PathBuf,
    },
    /// 查看歌手的专辑列表
    #[command(after_help = "也可以按歌手名搜索专辑，例如 ncm search 陈奕迅 -t album")]
    Artist {
        /// 歌手 ID 或网易云歌手链接
        #[arg(value_parser = artist_id)]
        artist: u64,
        #[command(flatten)]
        page: Page,
    },
    /// 查看专辑曲目
    Album {
        /// 专辑 ID 或网易云专辑链接
        #[arg(value_parser = album_id)]
        album: u64,
    },
    /// 查看歌单曲目
    #[command(visible_alias = "pl")]
    Playlist {
        /// 歌单 ID 或网易云歌单链接
        #[arg(value_parser = playlist_id)]
        playlist: u64,
    },
    /// 将本地 NCM 文件转换为 MP3 或 FLAC
    Dump {
        files: Vec<PathBuf>,
        /// 处理目录中的 NCM 文件
        #[arg(short, long, value_name = "DIR")]
        directory: Option<PathBuf>,
        /// 递归处理子目录
        #[arg(short, long, requires = "directory")]
        recursive: bool,
        /// 输出目录
        #[arg(short, long, value_name = "DIR")]
        output: Option<PathBuf>,
        /// 转换成功后删除源文件（默认保留）
        #[arg(short = 'm', long)]
        remove: bool,
    },
    /// Bilibili 扫码登录
    BiliLogin {
        /// 只检查当前账号
        #[arg(long)]
        check: bool,
    },
    /// 清除本机 Bilibili 登录状态
    BiliLogout,
    /// 搜索 Bilibili 视频
    BiliSearch {
        #[arg(required = true, num_args = 1.., value_parser = keyword)]
        keywords: Vec<String>,
        #[command(flatten)]
        page: Page,
    },
    /// 查看 Bilibili 视频详情
    BiliInfo { bvid: String },
    /// 下载 Bilibili 音频并使用 ffmpeg 转码
    BiliDownload {
        bvid: String,
        #[arg(short, long, default_value = "mp3")]
        format: BiliFormatArg,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// 核对当前 Bilibili 账号
    BiliMe,
    /// 为当前命令名生成 Shell 补全脚本
    #[command(alias = "completion")]
    Completions { shell: clap_complete::Shell },
}

#[derive(Args)]
#[command(
    after_help = "示例\n  ncm login            检查已有登录，首次使用时扫码授权\n  ncm login --refresh  重新授权或切换账号，验证成功后才保存\n  ncm status --json    仅查询账号，不会打开窗口"
)]
pub struct Login {
    /// 仅核对已有账号，同 status
    #[arg(long, conflicts_with_all = ["method", "refresh", "timeout"])]
    pub check: bool,
    /// 重新授权，成功后替换当前账号
    #[arg(long)]
    pub refresh: bool,
    /// 等待授权的秒数
    #[arg(
        long,
        value_name = "SECONDS",
        default_value_t = 180,
        value_parser = clap::value_parser!(u32).range(10..=900)
    )]
    pub timeout: u32,
    #[command(flatten)]
    pub method: LoginMethod,
}

#[derive(Args)]
#[group(id = "method", multiple = false)]
pub struct LoginMethod {
    /// 使用网易云官方网页扫码，支持页面验证（macOS 默认）
    #[arg(long)]
    pub web: bool,
    /// 在终端显示二维码，适合 SSH 和无桌面环境
    #[arg(long)]
    pub qr: bool,
    /// 从标准输入读取一行登录凭据，供已有的私有集成使用
    #[arg(long, conflicts_with_all = ["refresh", "timeout"])]
    pub stdin: bool,
    // Retain the original command for existing scripts, never show the value in help.
    #[arg(hide = true, conflicts_with_all = ["refresh", "timeout"])]
    pub legacy: Option<String>,
}

#[derive(Args)]
pub struct Song {
    /// 歌曲 ID、网易云歌曲链接或 `netease-<ID>`
    #[arg(value_name = "SONG", value_parser = song_id)]
    pub id: u64,
}

#[derive(Args)]
pub struct Download {
    #[command(flatten)]
    pub song: Song,
    /// 请求的最高音质，以网易云实际返回为准
    #[arg(short, long, default_value = "exhigh")]
    pub quality: QualityArg,
    /// 输出文件路径，或已经存在的目录
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<PathBuf>,
}

#[derive(Args, Clone, Copy)]
pub struct Page {
    /// 每页条数
    #[arg(
        short, long, default_value_t = 20,
        value_parser = clap::value_parser!(u64).range(1..=100)
    )]
    pub limit: u64,
    /// 页码，从 1 开始
    #[arg(
        short, long, default_value_t = 1,
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    pub page: u32,
}

impl Page {
    pub fn offset(&self) -> u64 {
        u64::from(self.page - 1) * self.limit
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum SearchKind {
    #[value(alias = "song")]
    Track,
    Album,
    Artist,
    Playlist,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum QualityArg {
    #[value(alias = "128")]
    Standard,
    #[value(alias = "192")]
    Higher,
    #[value(alias = "320")]
    Exhigh,
    #[value(alias = "flac")]
    Lossless,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum BiliFormatArg {
    Mp3,
    Flac,
}

fn keyword(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.is_empty() {
        Err("请输入搜索关键词".into())
    } else {
        Ok(s.to_owned())
    }
}

fn song_id(s: &str) -> Result<u64, String> {
    if let Some(id) = s.strip_prefix("netease-") {
        return number(id).ok_or_else(|| "无效的网易云歌曲 ID".into());
    }
    media_id(s, "song")
}
fn artist_id(s: &str) -> Result<u64, String> {
    media_id(s, "artist")
}
fn album_id(s: &str) -> Result<u64, String> {
    media_id(s, "album")
}
fn playlist_id(s: &str) -> Result<u64, String> {
    media_id(s, "playlist")
}

fn number(s: &str) -> Option<u64> {
    if !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<u64>().ok().filter(|n| *n > 0)
}

// Parse links locally. The CLI never sends a request to a user-provided URL.
fn media_id(input: &str, kind: &str) -> Result<u64, String> {
    let input = input.trim();
    if let Some(id) = number(input) {
        return Ok(id);
    }
    let invalid = || {
        format!("请输入正整数 ID 或网易云 {kind} 链接，例如 https://music.163.com/{kind}?id=123")
    };
    let mut url = Url::parse(input).map_err(|_| invalid())?;
    if !matches!(url.scheme(), "https" | "http")
        || !matches!(
            url.host_str(),
            Some("music.163.com" | "y.music.163.com" | "m.music.163.com")
        )
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return Err(invalid());
    }
    if let Some(fragment) = url.fragment().filter(|f| f.starts_with('/')) {
        if fragment.starts_with("//")
            || fragment.contains('\\')
            || url.path() != "/"
            || url.query().is_some()
        {
            return Err(invalid());
        }
        url = url.join(fragment).map_err(|_| invalid())?;
    }
    let path = url.path().trim_matches('/');
    let path = path.strip_prefix("m/").unwrap_or(path);
    let mut ids = url.query_pairs().filter(|(k, _)| k == "id").map(|(_, v)| v);
    let id = if path == kind {
        let first = ids.next().ok_or_else(invalid)?;
        number(&first)
    } else {
        path.strip_prefix(kind)
            .and_then(|p| p.strip_prefix('/'))
            .and_then(number)
    };
    if ids.next().is_some() {
        return Err(invalid());
    }
    id.ok_or_else(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn command_tree_has_no_conflicts() {
        Cli::command().debug_assert();
        for cmd in ["me", "status", "whoami"] {
            let cli = Cli::try_parse_from(["ncm", cmd, "--json"]).unwrap();
            assert!(cli.json && matches!(cli.command, Command::Me));
        }
        for cmd in ["bili-me", "bili-login", "bili-logout", "logout"] {
            assert!(Cli::try_parse_from(["ncmdump-cli", cmd]).is_ok());
        }
    }

    #[test]
    fn no_accidental_login_or_switch() {
        for args in [
            ["--check", "--web"],
            ["--qr", "--web"],
            ["--refresh", "--check"],
            ["--check", "--stdin"],
            ["--refresh", "--stdin"],
            ["--stdin", "--web"],
            ["--timeout", "0"],
            ["--timeout", "901"],
        ] {
            assert!(Cli::try_parse_from(["ncm", "login", args[0], args[1]]).is_err());
        }
        assert!(
            Cli::try_parse_from(["ncm", "login", "--refresh", "--web", "--timeout", "120"]).is_ok()
        );
        assert!(Cli::try_parse_from(["ncm", "login", "--check"]).is_ok());
        assert!(Cli::try_parse_from(["ncm", "login", "--stdin"]).is_ok());
        assert!(Cli::try_parse_from(["ncm", "login", "old-script-placeholder"]).is_ok());
    }

    #[test]
    fn accept_exact_ids_and_official_share_links() {
        for link in [
            "42",
            "netease-42",
            "https://music.163.com/#/song?id=42",
            "https://music.163.com/song?id=42&userid=2",
            "https://y.music.163.com/m/song?app=1&id=42",
            "http://music.163.com/song/42/",
            "https://m.music.163.com/song?id=42#comments",
        ] {
            assert_eq!(song_id(link).unwrap(), 42);
        }
        assert_eq!(album_id("https://music.163.com/#/album?id=9").unwrap(), 9);
        assert_eq!(artist_id("https://music.163.com/artist?id=11").unwrap(), 11);
        assert_eq!(
            playlist_id("https://music.163.com/m/playlist?id=3").unwrap(),
            3
        );
    }

    #[test]
    fn reject_ambiguous_or_unrelated_links() {
        for bad in [
            "0",
            "-5",
            "netease-4x",
            "18446744073709551616",
            "https://music.163.com/album?id=3",
            "https://music.163.com/song?id=7&id=8",
            "https://music.163.com/song/3?id=7",
            "https://example.org/song?id=7",
            "https://music.163.com.example.org/song?id=9",
            "https://example.org@music.163.com/song?id=7",
            "https://music.163.com/#//example.org/song?id=9",
            r"https://music.163.com/#/\example.org/song?id=9",
            "https://music.163.com/song?userid=5",
            "https://music.163.com/song?id=0",
            "https://music.163.com/song/9#/song?id=3",
        ] {
            assert!(song_id(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn paginated_multi_word_aliases_and_bounds() {
        let cli = Cli::try_parse_from([
            "ncm",
            "--json",
            "s",
            "陈奕迅",
            "孤勇者",
            "-l",
            "3",
            "-p",
            "2",
            "-t",
            "song",
        ])
        .unwrap();
        let Command::Search {
            keywords,
            page,
            kind,
        } = cli.command
        else {
            panic!("wrong command")
        };
        assert!(cli.json && matches!(kind, SearchKind::Track));
        assert_eq!(keywords.join(" "), "陈奕迅 孤勇者");
        assert_eq!(page.offset(), 3);
        for args in [["-p", "0"], ["-l", "0"], ["-l", "101"]] {
            assert!(Cli::try_parse_from(["ncm", "search", "song", args[0], args[1]]).is_err());
        }
        let cli =
            Cli::try_parse_from(["ncm", "dl", "42", "-q", "flac", "-o", "song.flac"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Download(Download {
                quality: QualityArg::Lossless,
                ..
            })
        ));
    }
}
