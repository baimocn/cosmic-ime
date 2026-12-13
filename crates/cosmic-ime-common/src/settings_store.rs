use crate::dbus_ime;
use crate::scel::default_rime_dir;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImeSettings {
    pub font_family: String,
    pub font_size: u32,
    pub page_size: u32,
    pub cloud_enabled: bool,
    pub cloud_provider: String,
    pub cloud_min_length: u32,
    pub git_remote_url: String,
}

impl Default for ImeSettings {
    fn default() -> Self {
        Self {
            font_family: "Noto Sans CJK SC".to_string(),
            font_size: 13,
            page_size: 7,
            cloud_enabled: true,
            cloud_provider: "Google".to_string(),
            cloud_min_length: 2,
            git_remote_url: String::new(),
        }
    }
}

fn config_home() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".config")
}

pub fn classicui_conf_path() -> PathBuf {
    config_home().join("fcitx5/conf/classicui.conf")
}

pub fn rime_conf_path() -> PathBuf {
    config_home().join("fcitx5/conf/rime.conf")
}

pub fn sync_conf_path() -> PathBuf {
    config_home().join("cosmic-ime/sync.conf")
}

fn read_ini_value(content: &str, key: &str) -> Option<String> {
    let prefix = format!("{}=", key);
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix(&prefix) {
            return Some(val.trim().trim_matches('"').to_string());
        }
    }
    None
}

fn upsert_ini_key(content: &str, key: &str, value: &str) -> String {
    let prefix = format!("{}=", key);
    let mut found = false;
    let mut lines: Vec<String> = content
        .lines()
        .map(|l| {
            if l.trim_start().starts_with(&prefix) {
                found = true;
                format!("{}={}", key, value)
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(format!("{}={}", key, value));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

pub fn load_settings() -> ImeSettings {
    let mut s = ImeSettings::default();

    if let Ok(c) = fs::read_to_string(classicui_conf_path()) {
        if let Some(font) = read_ini_value(&c, "Font") {
            if let Some((fam, sz)) = font.rsplit_once(' ') {
                if let Ok(n) = sz.parse::<u32>() {
                    s.font_family = fam.to_string();
                    s.font_size = n;
                }
            }
        }
    }

    if let Ok(c) = fs::read_to_string(rime_conf_path()) {
        if let Some(v) = read_ini_value(&c, "CloudPinyinEnabled") {
            s.cloud_enabled = v.eq_ignore_ascii_case("true");
        }
        if let Some(v) = read_ini_value(&c, "CloudPinyinProvider") {
            if !v.is_empty() {
                s.cloud_provider = v;
            }
        }
        if let Some(v) = read_ini_value(&c, "CloudPinyinMinLength") {
            if let Ok(n) = v.parse::<u32>() {
                s.cloud_min_length = n.clamp(1, 10);
            }
        }
    }

    if let Ok(c) = fs::read_to_string(default_rime_dir().join("default.custom.yaml")) {
        for line in c.lines() {
            if let Some(val) = line.trim().strip_prefix("menu/page_size:") {
                if let Ok(n) = val.trim().parse::<u32>() {
                    s.page_size = n.clamp(5, 9);
                }
            }
        }
    }

    if let Ok(c) = fs::read_to_string(sync_conf_path()) {
        if let Some(v) = read_ini_value(&c, "GitRemoteUrl") {
            s.git_remote_url = v;
        }
    }

    s
}

pub fn save_settings(s: &ImeSettings) -> io::Result<()> {
    // 1. classicui.conf
    let cui_path = classicui_conf_path();
    let cui = fs::read_to_string(&cui_path).unwrap_or_default();
    let font_val = format!("\"{} {}\"", s.font_family.trim(), s.font_size.clamp(9, 24));
    let cui = upsert_ini_key(&cui, "Font", &font_val);
    if let Some(p) = cui_path.parent() {
        fs::create_dir_all(p)?;
    }
    fs::write(&cui_path, cui)?;

    // 2. rime.conf
    let rime_path = rime_conf_path();
    let rime = fs::read_to_string(&rime_path).unwrap_or_default();
    let rime = upsert_ini_key(
        &rime,
        "CloudPinyinEnabled",
        if s.cloud_enabled { "True" } else { "False" },
    );
    let rime = upsert_ini_key(&rime, "CloudPinyinProvider", &s.cloud_provider);
    let rime = upsert_ini_key(
        &rime,
        "CloudPinyinMinLength",
        &s.cloud_min_length.clamp(1, 10).to_string(),
    );
    if let Some(p) = rime_path.parent() {
        fs::create_dir_all(p)?;
    }
    fs::write(&rime_path, rime)?;

    // 3. default.custom.yaml (page_size)
    let def_path = default_rime_dir().join("default.custom.yaml");
    let def = fs::read_to_string(&def_path).unwrap_or_else(|_| {
        "patch:\n  schema_list:\n    - schema: rime_ice\n  menu/page_size: 7\n".to_string()
    });
    let mut replaced = false;
    let mut new_lines: Vec<String> = def
        .lines()
        .map(|l| {
            if l.trim_start().starts_with("menu/page_size:") {
                replaced = true;
                format!("  menu/page_size: {}", s.page_size.clamp(5, 9))
            } else {
                l.to_string()
            }
        })
        .collect();
    if !replaced {
        new_lines.push(format!("  menu/page_size: {}", s.page_size.clamp(5, 9)));
    }
    fs::write(&def_path, format!("{}\n", new_lines.join("\n")))?;

    // 4. sync.conf
    let sync_path = sync_conf_path();
    if let Some(p) = sync_path.parent() {
        fs::create_dir_all(p)?;
    }
    fs::write(&sync_path, format!("GitRemoteUrl={}\n", s.git_remote_url.trim()))?;

    // Live-apply addon configs via D-Bus ReloadAddonConfig instead of `fcitx5-remote -r`
    // (`fcitx5-remote -r` triggers Save-on-exit in fcitx5, overwriting newly written conf files!)
    dbus_ime::reload_addon_config("classicui");
    dbus_ime::reload_addon_config("rime");
    dbus_ime::set_cloud_pinyin(s.cloud_enabled);
    dbus_ime::deploy();
    Ok(())
}

#[derive(Debug, Clone)]
pub struct HealthCheckItem {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

pub fn run_health_check() -> Vec<HealthCheckItem> {
    let mut items = Vec::new();

    let status = dbus_ime::get_status();
    items.push(HealthCheckItem {
        name: "Fcitx5-Rime 增强引擎".to_string(),
        ok: status.online,
        detail: if status.online {
            format!(
                "运行正常（方案：{}，云拼音：{}）",
                status.schema_name,
                if status.cloud_enabled { "开启" } else { "关闭" }
            )
        } else {
            "未检测到增强版 D-Bus 接口".to_string()
        },
    });

    let gram_exists = default_rime_dir().join("wanxiang-lts-zh-hans.gram").exists();
    items.push(HealthCheckItem {
        name: "万象中文 N-gram 语法模型".to_string(),
        ok: gram_exists,
        detail: if gram_exists {
            "已加载（wanxiang-lts-zh-hans.gram）".to_string()
        } else {
            "缺失，建议重新下载".to_string()
        },
    });

    let daemon_ok = Command::new("systemctl")
        .args(["--user", "is-active", "--quiet", "cosmic-ime-daemon.service"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    items.push(HealthCheckItem {
        name: "剪贴板历史守护进程".to_string(),
        ok: daemon_ok,
        detail: if daemon_ok {
            "运行中（cosmic-ime-daemon.service）".to_string()
        } else {
            "未运行".to_string()
        },
    });

    let home = std::env::var("HOME").unwrap_or_default();
    let modern_ui = PathBuf::from(&home).join(".local/lib/fcitx5/libclassicui.so").exists();
    items.push(HealthCheckItem {
        name: "极简现代候选框插件".to_string(),
        ok: modern_ui,
        detail: if modern_ui {
            "已安装（COSMIC 主题实时联动）".to_string()
        } else {
            "使用系统默认 classicui".to_string()
        },
    });

    items
}
