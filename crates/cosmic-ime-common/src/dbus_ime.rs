use std::process::Command;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImeStatus {
    pub ascii_mode: bool,
    pub full_shape: bool,
    pub ascii_punct: bool,
    pub simplification: bool,
    pub cloud_enabled: bool,
    pub cloud_provider: String,
    pub schema_id: String,
    pub schema_name: String,
    pub online: bool,
}

fn extract_bool(json: &str, key: &str) -> bool {
    let needle = format!("\"{}\":", key);
    let Some(pos) = json.find(&needle) else {
        return false;
    };
    let rest = json[pos + needle.len()..].trim_start();
    rest.starts_with("true")
}

fn extract_str(json: &str, key: &str) -> String {
    let needle = format!("\"{}\":\"", key);
    let Some(pos) = json.find(&needle) else {
        return String::new();
    };
    let rest = &json[pos + needle.len()..];
    let mut out = String::new();
    let mut esc = false;
    for ch in rest.chars() {
        if esc {
            out.push(ch);
            esc = false;
        } else if ch == '\\' {
            esc = true;
        } else if ch == '"' {
            break;
        } else {
            out.push(ch);
        }
    }
    out
}

/// Unquote a `busctl --json=short` or `busctl` string output line like `s "..."`.
fn unquote_busctl_string(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix("s \"")?.strip_suffix('"')?;
    let mut out = String::with_capacity(rest.len());
    let mut chars = rest.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(d @ '0'..='7') => {
                    // Octal UTF-8 byte escape emitted by busctl (e.g. \351\233\276)
                    let mut bytes = Vec::new();
                    let mut first = (d as u8 - b'0') as u8;
                    for _ in 0..2 {
                        if let Some(&nd @ '0'..='7') = chars.peek() {
                            chars.next();
                            first = first * 8 + (nd as u8 - b'0');
                        }
                    }
                    bytes.push(first);
                    while chars.peek() == Some(&'\\') {
                        let mut clone = chars.clone();
                        clone.next();
                        if let Some(&d2 @ '0'..='7') = clone.peek() {
                            chars.next(); // consume '\'
                            chars.next(); // consume d2
                            let mut val = (d2 as u8 - b'0') as u8;
                            for _ in 0..2 {
                                if let Some(&nd @ '0'..='7') = chars.peek() {
                                    chars.next();
                                    val = val * 8 + (nd as u8 - b'0');
                                }
                            }
                            bytes.push(val);
                        } else {
                            break;
                        }
                    }
                    out.push_str(&String::from_utf8_lossy(&bytes));
                }
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    Some(out)
}

pub fn get_status() -> ImeStatus {
    let Ok(output) = Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.fcitx.Fcitx5",
            "/rime",
            "org.fcitx.Fcitx.Rime1",
            "GetDetailedStatus",
        ])
        .output()
    else {
        return ImeStatus::default();
    };
    if !output.status.success() {
        return ImeStatus::default();
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let Some(json) = unquote_busctl_string(&stdout) else {
        return ImeStatus::default();
    };
    ImeStatus {
        ascii_mode: extract_bool(&json, "ascii_mode"),
        full_shape: extract_bool(&json, "full_shape"),
        ascii_punct: extract_bool(&json, "ascii_punct"),
        simplification: extract_bool(&json, "simplification"),
        cloud_enabled: extract_bool(&json, "cloud_enabled"),
        cloud_provider: extract_str(&json, "cloud_provider"),
        schema_id: extract_str(&json, "schema_id"),
        schema_name: extract_str(&json, "schema_name"),
        online: true,
    }
}

pub fn set_option(name: &str, value: bool) -> bool {
    Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.fcitx.Fcitx5",
            "/rime",
            "org.fcitx.Fcitx.Rime1",
            "SetOption",
            "sb",
            name,
            if value { "true" } else { "false" },
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn set_cloud_pinyin(enabled: bool) -> bool {
    Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.fcitx.Fcitx5",
            "/rime",
            "org.fcitx.Fcitx.Rime1",
            "SetCloudPinyin",
            "b",
            if enabled { "true" } else { "false" },
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn commit_text(text: &str) -> bool {
    Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.fcitx.Fcitx5",
            "/rime",
            "org.fcitx.Fcitx.Rime1",
            "CommitText",
            "s",
            text,
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn deploy() -> bool {
    Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.fcitx.Fcitx5",
            "/rime",
            "org.fcitx.Fcitx.Rime1",
            "Deploy",
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn reload_addon_config(addon: &str) -> bool {
    Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.fcitx.Fcitx5",
            "/controller",
            "org.fcitx.Fcitx.Controller1",
            "ReloadAddonConfig",
            "s",
            addon,
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn reload_global_config() -> bool {
    Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.fcitx.Fcitx5",
            "/controller",
            "org.fcitx.Fcitx.Controller1",
            "ReloadConfig",
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn activate_im() -> bool {
    Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.fcitx.Fcitx5",
            "/controller",
            "org.fcitx.Fcitx.Controller1",
            "Activate",
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn sync() -> bool {
    Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.fcitx.Fcitx5",
            "/rime",
            "org.fcitx.Fcitx.Rime1",
            "Sync",
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
