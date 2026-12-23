use crate::scel::default_rime_dir;
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomPhrase {
    pub text: String,
    pub code: String,
    pub weight: Option<u32>,
}

pub fn load_phrases() -> Vec<CustomPhrase> {
    load_phrases_from(&default_rime_dir().join("custom_phrase.txt"))
}

pub fn load_phrases_from(path: &Path) -> Vec<CustomPhrase> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let Some(text) = parts.next() else { continue };
        let Some(code) = parts.next() else { continue };
        let weight = parts.next().and_then(|w| w.trim().parse::<u32>().ok());
        if !text.is_empty() && !code.is_empty() {
            out.push(CustomPhrase {
                text: text.to_string(),
                code: code.to_string(),
                weight,
            });
        }
    }
    out
}

pub fn save_phrases(phrases: &[CustomPhrase]) -> io::Result<()> {
    save_phrases_to(&default_rime_dir().join("custom_phrase.txt"), phrases)
}

pub fn save_phrases_to(path: &Path, phrases: &[CustomPhrase]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = String::from(
        "# Rime table\n\
         # coding: utf-8\n\
         #@/db_name\tcustom_phrase.txt\n\
         #@/db_type\ttabledb\n\
         # 格式：词条<Tab>编码<Tab>权重（可选）\n\n",
    );
    for p in phrases {
        if let Some(w) = p.weight {
            out.push_str(&format!("{}\t{}\t{}\n", p.text, p.code, w));
        } else {
            out.push_str(&format!("{}\t{}\n", p.text, p.code));
        }
    }
    fs::write(path, out)
}
