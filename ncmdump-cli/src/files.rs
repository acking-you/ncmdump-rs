use crate::output::Output;
use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

pub fn unused(dest: &Path) -> Result<()> {
    match fs::symlink_metadata(dest) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
        Ok(_) => anyhow::bail!("已存在，未覆盖 {}", dest.display()),
    }
}

pub fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

pub fn publish(staged: &Path, dest: &Path) -> Result<()> {
    fs::hard_link(staged, dest)
        .with_context(|| format!("无法创建文件 {}，已有文件不会被覆盖", dest.display()))?;
    Ok(())
}

fn convert(file: &Path, output: Option<&Path>, remove: bool) -> Result<PathBuf> {
    let dir = output.unwrap_or_else(|| parent(file));
    fs::create_dir_all(dir)?;
    let work = tempfile::tempdir_in(dir)?;
    let staged = ncmdump::convert(file, Some(work.path()))?;
    let dest = dir.join(staged.file_name().context("无法确定音频文件名")?);
    publish(&staged, &dest)?;
    if remove {
        fs::remove_file(file).context("已转换，但无法删除源文件")?;
    }
    Ok(dest)
}

pub fn dump(
    mut files: Vec<PathBuf>,
    directory: Option<&Path>,
    recursive: bool,
    output: Option<&Path>,
    remove: bool,
    out: Output,
) -> Result<()> {
    if let Some(dir) = directory {
        ensure!(dir.is_dir(), "无效目录 {}", dir.display());
        let walk = WalkDir::new(dir);
        let walk = if recursive { walk } else { walk.max_depth(1) };
        for entry in walk {
            let entry = entry?;
            if entry.file_type().is_file()
                && entry
                    .path()
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("ncm"))
            {
                files.push(entry.into_path());
            }
        }
    }
    ensure!(!files.is_empty(), "未找到 NCM 文件，请指定文件或 -d 目录");
    files.sort();
    files.dedup();
    let mut converted = Vec::new();
    let mut errors = Vec::new();
    for file in files {
        match convert(&file, output, remove) {
            Ok(dest) => converted.push((file, dest)),
            Err(err) => errors.push(format!("{}: {err:#}", file.display())),
        }
    }
    if !converted.is_empty() {
        let report: Vec<_> = converted
            .iter()
            .map(|(file, path)| json!({"input":file,"path":path}))
            .collect();
        out.show(&report, || {
            converted
                .iter()
                .map(|(src, dst)| format!("{} -> {}", src.display(), dst.display()))
                .collect::<Vec<_>>()
                .join("\n")
        })?;
    }
    ensure!(
        errors.is_empty(),
        "{} 个文件转换失败\n{}",
        errors.len(),
        errors.join("\n")
    );
    Ok(())
}
