use crate::dbus_ime;
use crate::scel::default_rime_dir;
use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdvancedRimeConfig {
    pub cn_en_spacer: bool,
    pub fuzzy_z_zh: bool,
    pub fuzzy_c_ch: bool,
    pub fuzzy_s_sh: bool,
    pub fuzzy_l_n: bool,
    pub fuzzy_in_ing: bool,
    pub fuzzy_en_eng: bool,
    pub fuzzy_an_ang: bool,
}

pub fn load_advanced_config() -> AdvancedRimeConfig {
    let path = default_rime_dir().join("rime_ice.custom.yaml");
    let Ok(content) = fs::read_to_string(path) else {
        return AdvancedRimeConfig::default();
    };
    AdvancedRimeConfig {
        cn_en_spacer: content.contains("cn_en_spacer"),
        fuzzy_z_zh: content.contains("# fuzzy:z_zh"),
        fuzzy_c_ch: content.contains("# fuzzy:c_ch"),
        fuzzy_s_sh: content.contains("# fuzzy:s_sh"),
        fuzzy_l_n: content.contains("# fuzzy:l_n"),
        fuzzy_in_ing: content.contains("# fuzzy:in_ing"),
        fuzzy_en_eng: content.contains("# fuzzy:en_eng"),
        fuzzy_an_ang: content.contains("# fuzzy:an_ang"),
    }
}

pub fn save_advanced_config(cfg: &AdvancedRimeConfig) -> io::Result<()> {
    let mut out = String::from(
        "# cosmic-ime 雾凇拼音增强补丁（由设置中心自动维护）\n\
         patch:\n\
         \x20\x20# 1. 万象中文 N-gram 语法模型 (librime-octagram)\n\
         \x20\x20grammar:\n\
         \x20\x20\x20\x20language: wanxiang-lts-zh-hans\n\
         \x20\x20\x20\x20collocation_max_length: 5\n\
         \x20\x20\x20\x20collocation_min_length: 2\n\
         \x20\x20\x20\x20collocation_penalty: -12\n\
         \x20\x20\x20\x20non_collocation_penalty: -12\n\
         \x20\x20\x20\x20weak_collocation_penalty: -24\n\
         \x20\x20\x20\x20rear_penalty: -18\n\n\
         \x20\x20# 2. 上下文语言模型与长句多候选\n\
         \x20\x20translator/dictionary: cosmic_merged\n\
         \x20\x20translator/contextual_suggestions: true\n\
         \x20\x20translator/max_homophones: 7\n\
         \x20\x20translator/max_homographs: 7\n\
         \x20\x20translator/max_sentences: 2\n",
    );

    if cfg.cn_en_spacer {
        out.push_str(
            "\n  # 3. 中英文之间自动加空格\n\
               engine/filters/+:\n\
               \x20\x20\x20\x20- lua_filter@*cn_en_spacer\n",
        );
    }

    let mut rules: Vec<&str> = Vec::new();
    if cfg.fuzzy_z_zh {
        rules.push("    - derive/^([z])([^h])/$1h$2/ # fuzzy:z_zh");
        rules.push("    - derive/^([z])h/$1/ # fuzzy:z_zh");
    }
    if cfg.fuzzy_c_ch {
        rules.push("    - derive/^([c])([^h])/$1h$2/ # fuzzy:c_ch");
        rules.push("    - derive/^([c])h/$1/ # fuzzy:c_ch");
    }
    if cfg.fuzzy_s_sh {
        rules.push("    - derive/^([s])([^h])/$1h$2/ # fuzzy:s_sh");
        rules.push("    - derive/^([s])h/$1/ # fuzzy:s_sh");
    }
    if cfg.fuzzy_l_n {
        rules.push("    - derive/^l/n/ # fuzzy:l_n");
        rules.push("    - derive/^n/l/ # fuzzy:l_n");
    }
    if cfg.fuzzy_in_ing {
        rules.push("    - derive/in$/ing/ # fuzzy:in_ing");
        rules.push("    - derive/ing$/in/ # fuzzy:in_ing");
    }
    if cfg.fuzzy_en_eng {
        rules.push("    - derive/en$/eng/ # fuzzy:en_eng");
        rules.push("    - derive/eng$/en/ # fuzzy:en_eng");
    }
    if cfg.fuzzy_an_ang {
        rules.push("    - derive/an$/ang/ # fuzzy:an_ang");
        rules.push("    - derive/ang$/an/ # fuzzy:an_ang");
    }

    if !rules.is_empty() {
        out.push_str("\n  # 4. 模糊音规则\n  speller/algebra/+:\n");
        for r in rules {
            out.push_str(r);
            out.push('\n');
        }
    }

    fs::write(default_rime_dir().join("rime_ice.custom.yaml"), out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearnedWord {
    pub pinyin: String,
    pub word: String,
    pub commits: u32,
}

fn find_userdb_txt() -> Option<PathBuf> {
    let sync_root = default_rime_dir().join("sync");
    let entries = fs::read_dir(sync_root).ok()?;
    for entry in entries.flatten() {
        let p = entry.path().join("rime_ice.userdb.txt");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn load_learned_words(trigger_sync: bool) -> Vec<LearnedWord> {
    if trigger_sync {
        dbus_ime::sync();
        std::thread::sleep(std::time::Duration::from_millis(600));
    }
    let Some(path) = find_userdb_txt() else {
        return Vec::new();
    };
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut words = Vec::new();
    for line in content.lines() {
        if line.is_empty() || line.starts_with('#') || line.starts_with('\x7f') {
            continue;
        }
        let mut parts = line.split('\t');
        let Some(py) = parts.next() else { continue };
        let Some(word) = parts.next() else { continue };
        let meta = parts.next().unwrap_or("");
        let mut commits = 0u32;
        for token in meta.split_whitespace() {
            if let Some(c_str) = token.strip_prefix("c=") {
                if let Ok(c) = c_str.parse::<i64>() {
                    if c > 0 {
                        commits = c as u32;
                    }
                }
            }
        }
        if commits > 0 && !word.trim().is_empty() {
            words.push(LearnedWord {
                pinyin: py.trim().to_string(),
                word: word.trim().to_string(),
                commits,
            });
        }
    }
    words.sort_by(|a, b| b.commits.cmp(&a.commits));
    words
}

pub fn forget_learned_word(pinyin: &str, word: &str) -> Result<(), String> {
    let path = find_userdb_txt().ok_or_else(|| "尚未生成用户词库快照，请先点击刷新同步".to_string())?;
    let content = fs::read_to_string(&path).map_err(|e| format!("读取失败: {}", e))?;
    let mut out = String::with_capacity(content.len());
    for line in content.lines() {
        let mut parts = line.split('\t');
        let py = parts.next().unwrap_or("").trim();
        let w = parts.next().unwrap_or("").trim();
        if py == pinyin && w == word {
            // Mark negative commit count so Rime Sync deletes this entry from userdb
            out.push_str(&format!("{}\t{}\tc=-1 d=0 t=0\n", py, w));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    fs::write(&path, out).map_err(|e| format!("写入失败: {}", e))?;
    dbus_ime::sync();
    Ok(())
}
