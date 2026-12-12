# 模块与 C 接口

| Crate | 用途 |
|---|---|
| `ncmdump` | 本地 NCM 解析、音频转换、元数据与封面处理 |
| `netease-api` | 网易云登录、检索、专辑、歌单、歌词、音频和账号查询 |
| `bilibili-api` | Bilibili 扫码、视频搜索和音频转码 |
| `ncmdump-cli` | 命令行入口 |
| `ncmdump-ffi` | C 接口，提供动态库和静态库 |

## C 接口

路径使用以 NUL 结尾的字符串。创建句柄后先检查是否为空。调用方负责在处理结束后销毁一次句柄，销毁后不可再次使用。

```c
NeteaseCrypt* CreateNeteaseCrypt(const char* path);
int           Dump(NeteaseCrypt* handle, const char* output_path);
void          FixMetadata(NeteaseCrypt* handle);
void          DestroyNeteaseCrypt(NeteaseCrypt* handle);
```

[开发与验证](development.md) · [命令手册](usage.md)
