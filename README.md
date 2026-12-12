# ncmdump-rs

用一个 Rust 命令行工具搜索网易云音乐、核对歌曲信息、保存有权下载的音频和歌词，也可以处理本地 NCM 文件和 Bilibili 音频。NCM 解析与转换基于 [taurusxin/ncmdump](https://github.com/taurusxin/ncmdump)。

## 安装与第一次使用

在本仓库根目录用 Rust stable 构建。macOS 的网页登录需要系统 WebKit 和 Xcode 命令行工具。Bilibili 音频转码另外需要 `ffmpeg`。

```bash
cargo install --locked --path ncmdump-cli
ncmdump-cli --help
```

下面用 `ncm` 作为短命令。macOS 和 Linux 可在已加入 `PATH` 的 Cargo 安装目录创建同名链接。已有其他 `ncm` 命令时请直接使用 `ncmdump-cli`。

```bash
ln -s ncmdump-cli "$HOME/.cargo/bin/ncm"
ncm login
ncm status
ncm s 陈奕迅 孤勇者 -l 5
ncm i 'https://music.163.com/#/song?id=1901371647'
```

首次登录时，用网易云音乐 App 扫码并在手机上确认。Mac 的本地图形会话会打开独立的官网窗口并尝试显示二维码。若只看到首页，点右上角的「登录」。SSH 和其他平台默认在交互式终端显示二维码。

再次运行 `ncm login` 会核对当前账号。`ncm login --refresh` 用于重新授权或切换账号，验证成功后才替换之前的登录。`ncm status` 只做检查，适合脚本。`ncm logout` 清除本机的网易云登录。

## 常用命令

| 需求 | 示例 |
|---|---|
| 指定扫码方式和等候时间 | `ncm login --web --refresh --timeout 240`（macOS）或 `ncm login --qr` |
| 分页搜歌曲 | `ncm search 陈奕迅 孤勇者 -l 5 -p 2` |
| 查歌手、专辑或歌单 | `ncm s 陈奕迅 -t artist`，将 `artist` 换成 `album` 或 `playlist` |
| 列歌手专辑、查看专辑曲目 | `ncm artist 2116`、`ncm album 137142551` |
| 查看歌单 | `ncm pl 3778678` |
| 查看歌曲详情与封面链接 | `ncm info netease-1901371647 --json` |
| 单独保存歌词与翻译 | `ncm lyric 1901371647 -o ./lyrics` |
| 下载单首音频 | `ncm dl 1901371647 -q exhigh` |
| 一次整理音频、信息和歌词 | `ncm fetch 1901371647 -o ./music --json` |
| 转换本地 NCM，保留原件 | `ncm dump song.ncm` 或 `ncm dump -d ./music -r -o ./output` |
| 查看子命令参数 | `ncm help login`、`ncm fetch --help` |

歌曲、歌手、专辑和歌单都可传数字 ID 或对应的网易云长链接。带 `&` 的链接记得加引号。歌曲还可用 `netease-<ID>`。短链接请先在浏览器打开，再复制带资源 ID 的地址。

`-q` 支持 `standard`、`higher`、`exhigh`（默认）和 `lossless`。实际音质以服务返回为准。`download -o` 可以指定文件或已有目录。指定文件时后缀须和实际格式一致。`fetch -o` 指定父目录，成功后得到以下文件。

```text
music/1901371647/
  1901371647.mp3       实际格式也可能是 flac、m4a 或 aac
  track.json          歌曲、歌手、时长、专辑与可用的封面链接
  1901371647.lrc       有原文时生成
  1901371647.tlyric.lrc  有翻译时生成
```

命令不会覆盖已有输出。若只能试听、传输中断或长度校验失败，`fetch` 不会留下可被误认成完整歌曲的目录。仅在希望删除已成功转换的本地 NCM 原件时使用 `dump --remove`。

## 脚本与补全

在数据命令前后都可以加 `--json`。结果写到标准输出，进度和错误走标准错误。脚本应先检查退出状态。`0` 表示成功，`1` 表示请求、文件或执行失败，`2` 表示命令行参数错误，`3` 表示需要登录或追加验证。

```bash
ncm --json s 陈奕迅 -l 5 | jq -r '.tracks[] | [.id, .name] | @tsv'
ncm info 1901371647 --json | jq -r '.album.pic_url'
ncm lyric 1901371647 -o ./lyrics --json
```

按实际命令名生成补全。例如在当前 Zsh 会话中加载 `ncm` 的补全。

```zsh
autoload -Uz compinit
compinit
source <(ncm completions zsh)
```

使用完整命令名时运行 `ncmdump-cli completions zsh`。也支持 `bash`、`fish`、`powershell` 和 `elvish`。更多示例见 [网易云和 Bilibili 命令及 API 文档](docs/netease-api.md)。

## 代码结构

| Crate | 用途 |
|---|---|
| `ncmdump` | 本地 NCM 解析、音频转换、元数据与封面处理 |
| `netease-api` | 网易云登录、检索、专辑、歌单、歌词、音频和账号查询 |
| `bilibili-api` | Bilibili 扫码、视频搜索和音频转码 |
| `ncmdump-cli` | 命令行入口 |
| `ncmdump-ffi` | C 接口，提供动态库和静态库 |

```c
NeteaseCrypt* CreateNeteaseCrypt(const char* path);
int           Dump(NeteaseCrypt* handle, const char* output_path);
void          FixMetadata(NeteaseCrypt* handle);
void          DestroyNeteaseCrypt(NeteaseCrypt* handle);
```

## License

[MIT](LICENSE)
