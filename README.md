<h1 align="center">ncmdump-rs</h1>
<p align="center">搜索歌曲，整理音频和歌词，转换本地 NCM 文件。</p>
<p align="center">
  <a href="https://github.com/acking-you/ncmdump-rs/actions/workflows/syntax-check.yml"><img alt="CI" src="https://github.com/acking-you/ncmdump-rs/actions/workflows/syntax-check.yml/badge.svg"></a>
  · <a href="docs/usage.md">命令手册</a> · <a href="docs/README.md">开发文档</a> · <a href="LICENSE">MIT</a>
</p>

`ncmdump-cli` 支持网易云音乐、Bilibili 音频和本地 NCM 文件。NCM 处理基于 [taurusxin/ncmdump](https://github.com/taurusxin/ncmdump)。请只处理有权使用的内容。

## 安装

安装 Rustup 后，在仓库根目录执行以下命令。macOS 网页登录需要 WebKit 和 Xcode 命令行工具。Bilibili 转码需要 `ffmpeg`。

```bash
cargo install --locked --path ncmdump-cli
ncmdump-cli --help
```

## 第一次使用

```bash
ncmdump-cli login
ncmdump-cli status
ncmdump-cli s 陈奕迅 孤勇者 -l 5
ncmdump-cli info 1901371647 --json
ncmdump-cli fetch 1901371647 -o ./music
```

用网易云音乐 App 扫码并确认。Mac 图形会话会打开官网窗口，如果只看到首页，点右上角「登录」。已有登录时，`login` 会先核对账号。

`fetch` 把音频、曲目信息和可用歌词写入 `music/1901371647/`，保留已有文件。转换本地文件可以直接用 `ncmdump-cli dump song.ncm`。

[短命令 `ncm`、Shell 补全与 JSON 输出](docs/usage.md) · [库与 C 接口](docs/architecture.md) · [更新记录](CHANGELOG.md)
