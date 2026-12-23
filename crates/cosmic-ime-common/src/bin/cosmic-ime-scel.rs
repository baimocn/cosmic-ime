use cosmic_ime_common::git_sync;
use cosmic_ime_common::scel::{
    default_rime_dir, import_scel_file, sanitize_dict_id, sync_merged_dict_index,
};
use cosmic_ime_common::settings_store;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn print_usage() {
    eprintln!(
        "cosmic-ime-scel - 搜狗 .scel 细胞词库导入与管理工具\n\
         用法:\n\
         \x20 cosmic-ime-scel import <file.scel> [--name <id>] [--deploy]\n\
         \x20 cosmic-ime-scel list\n\
         \x20 cosmic-ime-scel remove <id> [--deploy]"
    );
}

fn trigger_rime_deploy() {
    let status = Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.fcitx.Fcitx5",
            "/rime",
            "org.fcitx.Fcitx.Rime1",
            "Deploy",
        ])
        .status();
    match status {
        Ok(s) if s.success() => println!("已通知 Fcitx5-Rime 重新部署。"),
        _ => eprintln!("提示：未能通过 D-Bus 自动部署，请在输入法菜单手动点击「重新部署」。"),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_usage();
        return ExitCode::FAILURE;
    }

    let rime_dir = default_rime_dir();
    match args[0].as_str() {
        "import" => {
            if args.len() < 2 {
                print_usage();
                return ExitCode::FAILURE;
            }
            let scel_path = PathBuf::from(&args[1]);
            let mut custom_name: Option<String> = None;
            let mut deploy = false;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--name" if i + 1 < args.len() => {
                        custom_name = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--deploy" => {
                        deploy = true;
                        i += 1;
                    }
                    _ => {
                        i += 1;
                    }
                }
            }

            match import_scel_file(&scel_path, &rime_dir, custom_name.as_deref()) {
                Ok((id, count, out_path)) => {
                    println!(
                        "导入成功: {} ({} 条词条) -> {}",
                        id,
                        count,
                        out_path.display()
                    );
                    if deploy {
                        trigger_rime_deploy();
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("导入失败: {}", e);
                    ExitCode::FAILURE
                }
            }
        }
        "list" => match sync_merged_dict_index(&rime_dir) {
            Ok(tables) => {
                if tables.is_empty() {
                    println!("当前尚未导入任何细胞词库。");
                } else {
                    println!("已挂载的细胞词库 ({}):", tables.len());
                    for t in tables {
                        println!("  - {}", t.trim_start_matches("cn_dicts/cell/"));
                    }
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("读取词库列表失败: {}", e);
                ExitCode::FAILURE
            }
        },
        "remove" => {
            if args.len() < 2 {
                print_usage();
                return ExitCode::FAILURE;
            }
            let id = sanitize_dict_id(&args[1]);
            let deploy = args.iter().any(|a| a == "--deploy");
            let path = rime_dir.join("cn_dicts/cell").join(format!("{}.dict.yaml", id));
            if !path.exists() {
                eprintln!("未找到细胞词库: {}", id);
                return ExitCode::FAILURE;
            }
            if let Err(e) = fs::remove_file(&path) {
                eprintln!("删除失败: {}", e);
                return ExitCode::FAILURE;
            }
            if let Err(e) = sync_merged_dict_index(&rime_dir) {
                eprintln!("更新索引失败: {}", e);
                return ExitCode::FAILURE;
            }
            println!("已删除细胞词库: {}", id);
            if deploy {
                trigger_rime_deploy();
            }
            ExitCode::SUCCESS
        }
        "sync-git" => {
            let s = settings_store::load_settings();
            match git_sync::sync_now(&s.git_remote_url) {
                Ok(msg) => {
                    println!("{}", msg);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("Git 同步失败: {}", e);
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            print_usage();
            ExitCode::FAILURE
        }
    }
}
