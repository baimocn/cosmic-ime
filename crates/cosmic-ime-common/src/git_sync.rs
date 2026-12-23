use crate::clipboard::data_dir;
use crate::dbus_ime;
use crate::scel::default_rime_dir;
use std::fs;
use std::path::Path;
use std::process::Command;

fn run_git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .current_dir(repo)
        .args(args)
        .output()
        .map_err(|e| format!("无法执行 git: {}", e))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn copy_if_exists(src: &Path, dst: &Path) {
    if src.is_file() {
        if let Some(p) = dst.parent() {
            let _ = fs::create_dir_all(p);
        }
        let _ = fs::copy(src, dst);
    }
}

fn copy_dir_files(src_dir: &Path, dst_dir: &Path) {
    if !src_dir.is_dir() {
        return;
    }
    let _ = fs::create_dir_all(dst_dir);
    if let Ok(entries) = fs::read_dir(src_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let target = dst_dir.join(entry.file_name());
            if p.is_dir() {
                copy_dir_files(&p, &target);
            } else if p.is_file() {
                let _ = fs::copy(&p, &target);
            }
        }
    }
}

/// Snapshot Rime user config + userdb sync files into `~/.local/share/cosmic-ime/sync-repo`
/// and push to the configured private Git remote (if provided).
pub fn sync_now(remote_url: &str) -> Result<String, String> {
    // Ask Rime to flush userdb snapshots into `~/.local/share/fcitx5/rime/sync/`
    dbus_ime::sync();

    let repo = data_dir().join("sync-repo");
    fs::create_dir_all(&repo).map_err(|e| format!("创建同步目录失败: {}", e))?;

    if !repo.join(".git").exists() {
        run_git(&repo, &["init", "-b", "main"])?;
    }

    let rime_dir = default_rime_dir();
    for fname in [
        "default.custom.yaml",
        "rime_ice.custom.yaml",
        "fcitx5.custom.yaml",
        "cosmic_merged.dict.yaml",
        "custom_phrase.txt",
    ] {
        copy_if_exists(&rime_dir.join(fname), &repo.join("rime").join(fname));
    }
    copy_dir_files(&rime_dir.join("sync"), &repo.join("rime/sync"));
    copy_dir_files(&rime_dir.join("cn_dicts/cell"), &repo.join("rime/cn_dicts/cell"));

    run_git(&repo, &["add", "-A"])?;
    let status = run_git(&repo, &["status", "--porcelain"])?;
    if !status.is_empty() {
        let _ = run_git(&repo, &["commit", "-m", "cosmic-ime: auto sync snapshot"]);
    }

    let remote = remote_url.trim();
    if remote.is_empty() {
        return Ok(format!("已完成本地 Git 快照备份：{}", repo.display()));
    }

    // Configure origin remote
    let existing = run_git(&repo, &["remote", "get-url", "origin"]).unwrap_or_default();
    if existing.is_empty() {
        run_git(&repo, &["remote", "add", "origin", remote])?;
    } else if existing != remote {
        run_git(&repo, &["remote", "set-url", "origin", remote])?;
    }

    let _ = run_git(&repo, &["pull", "--rebase", "origin", "main"]);
    run_git(&repo, &["push", "-u", "origin", "main"])?;
    Ok("已成功同步并推送到私有 Git 仓库！".to_string())
}
