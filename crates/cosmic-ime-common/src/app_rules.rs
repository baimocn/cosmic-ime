use crate::scel::default_rime_dir;
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRule {
    pub app_id: String,
    pub ascii_mode: bool,
}

pub fn load_app_rules() -> Vec<AppRule> {
    load_app_rules_from(&default_rime_dir().join("fcitx5.custom.yaml"))
}

pub fn load_app_rules_from(path: &Path) -> Vec<AppRule> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut rules = Vec::new();
    let mut in_app_options = false;
    let mut current_app: Option<String> = None;

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed == "app_options:" {
            in_app_options = true;
            current_app = None;
            continue;
        }
        if !in_app_options {
            continue;
        }
        let indent = raw_line.len() - raw_line.trim_start().len();
        if indent <= 2 {
            in_app_options = false;
            continue;
        }
        if indent <= 4 && trimmed.ends_with(':') {
            current_app = Some(trimmed.trim_end_matches(':').trim_matches('"').to_string());
        } else if let Some(ref app) = current_app {
            if let Some(val) = trimmed.strip_prefix("ascii_mode:") {
                let ascii = val.trim() == "true";
                rules.push(AppRule {
                    app_id: app.clone(),
                    ascii_mode: ascii,
                });
            }
        }
    }
    rules
}

pub fn save_app_rules(rules: &[AppRule]) -> io::Result<()> {
    save_app_rules_to(&default_rime_dir().join("fcitx5.custom.yaml"), rules)
}

pub fn save_app_rules_to(path: &Path, rules: &[AppRule]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = String::from(
        "# cosmic-ime 按应用自动切换中英文规则（由设置中心自动维护）\n\
         patch:\n\
         \x20\x20app_options:\n",
    );
    for rule in rules {
        let app = rule.app_id.trim();
        if app.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "    {}:\n      ascii_mode: {}\n",
            app,
            if rule.ascii_mode { "true" } else { "false" }
        ));
    }
    fs::write(path, out)
}
