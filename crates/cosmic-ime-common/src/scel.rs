use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScelMetadata {
    pub name: String,
    pub category: String,
    pub description: String,
    pub example: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScelEntry {
    pub word: String,
    pub pinyin: String,
    pub weight: u32,
}

#[derive(Debug, Clone)]
pub struct ScelDictionary {
    pub metadata: ScelMetadata,
    pub entries: Vec<ScelEntry>,
}

fn read_u16_le(data: &[u8], offset: usize) -> Option<u16> {
    let slice = data.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn decode_utf16le(bytes: &[u8]) -> String {
    let mut u16s = Vec::with_capacity(bytes.len() / 2);
    for chunk in bytes.chunks_exact(2) {
        let code = u16::from_le_bytes([chunk[0], chunk[1]]);
        if code == 0 {
            break;
        }
        u16s.push(code);
    }
    String::from_utf16_lossy(&u16s).trim().to_string()
}

fn decode_utf16le_exact(bytes: &[u8]) -> String {
    let u16s: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .filter(|&c| c != 0)
        .collect();
    String::from_utf16_lossy(&u16s)
}

/// Parse a Sogou `.scel` binary buffer into structured metadata and entries.
pub fn parse_scel(data: &[u8]) -> Result<ScelDictionary, String> {
    if data.len() < 0x2628 {
        return Err("文件过小，不是有效的搜狗 .scel 词库文件".to_string());
    }
    if data[0..4] != [0x40, 0x15, 0x00, 0x00] {
        return Err("文件头不匹配，不是有效的搜狗 .scel 词库文件".to_string());
    }

    let metadata = ScelMetadata {
        name: decode_utf16le(&data[0x0130..0x0338]),
        category: decode_utf16le(&data[0x0338..0x0540]),
        description: decode_utf16le(&data[0x0540..0x0D40]),
        example: decode_utf16le(&data[0x0D40..0x1540]),
    };

    // Parse pinyin table at 0x1540..0x2628 (first 4 bytes are header 9D 01 00 00)
    let mut py_table: HashMap<u16, String> = HashMap::new();
    let mut pos = 0x1544usize;
    while pos + 4 <= 0x2628 {
        let idx = read_u16_le(data, pos).unwrap();
        let len = read_u16_le(data, pos + 2).unwrap() as usize;
        pos += 4;
        if len == 0 || pos + len > 0x2628 {
            break;
        }
        let py = decode_utf16le_exact(&data[pos..pos + len]);
        py_table.insert(idx, py);
        pos += len;
    }

    // Parse Chinese word blocks starting at 0x2628
    let mut entries = Vec::new();
    let mut pos = 0x2628usize;
    while pos + 4 <= data.len() {
        let same_count = match read_u16_le(data, pos) {
            Some(v) => v as usize,
            None => break,
        };
        let py_byte_len = match read_u16_le(data, pos + 2) {
            Some(v) => v as usize,
            None => break,
        };
        pos += 4;
        if py_byte_len % 2 != 0 || pos + py_byte_len > data.len() {
            break;
        }

        let mut syllables = Vec::with_capacity(py_byte_len / 2);
        let mut valid_py = true;
        for i in (0..py_byte_len).step_by(2) {
            let py_idx = read_u16_le(data, pos + i).unwrap();
            if let Some(s) = py_table.get(&py_idx) {
                syllables.push(s.as_str());
            } else {
                valid_py = false;
            }
        }
        pos += py_byte_len;
        let pinyin = syllables.join(" ");

        for _ in 0..same_count {
            let word_len = match read_u16_le(data, pos) {
                Some(v) => v as usize,
                None => break,
            };
            pos += 2;
            if pos + word_len > data.len() {
                break;
            }
            let word = decode_utf16le_exact(&data[pos..pos + word_len]);
            pos += word_len;

            let ext_len = match read_u16_le(data, pos) {
                Some(v) => v as usize,
                None => break,
            };
            pos += 2;
            if pos + ext_len > data.len() {
                break;
            }
            let weight = if ext_len >= 2 {
                read_u16_le(data, pos).unwrap_or(1) as u32
            } else {
                1
            };
            pos += ext_len;

            if valid_py && !word.is_empty() && !pinyin.is_empty() {
                entries.push(ScelEntry {
                    word,
                    pinyin: pinyin.clone(),
                    weight: weight.max(1),
                });
            }
        }
    }

    Ok(ScelDictionary { metadata, entries })
}

/// Sanitize a dictionary identifier so it is safe as a Rime dict filename.
pub fn sanitize_dict_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "imported_cell".to_string()
    } else {
        trimmed
    }
}

/// Render parsed `.scel` entries into a Rime `.dict.yaml` string.
pub fn to_rime_dict_yaml(dict_name: &str, dict: &ScelDictionary) -> String {
    // Deduplicate (word, pinyin) keeping highest weight
    let mut dedup: BTreeMap<(String, String), u32> = BTreeMap::new();
    for e in &dict.entries {
        let key = (e.word.clone(), e.pinyin.clone());
        dedup
            .entry(key)
            .and_modify(|w| *w = (*w).max(e.weight))
            .or_insert(e.weight);
    }

    let mut out = String::with_capacity(dedup.len() * 32 + 256);
    out.push_str("# Generated by cosmic-ime-scel\n");
    if !dict.metadata.name.is_empty() {
        out.push_str(&format!("# Source: {}\n", dict.metadata.name));
    }
    if !dict.metadata.category.is_empty() {
        out.push_str(&format!("# Category: {}\n", dict.metadata.category));
    }
    out.push_str("---\n");
    out.push_str(&format!("name: {}\n", dict_name));
    out.push_str("version: \"1.0\"\n");
    out.push_str("sort: by_weight\n");
    out.push_str("...\n");

    for ((word, pinyin), weight) in dedup {
        out.push_str(&format!("{}\t{}\t{}\n", word, pinyin, weight));
    }
    out
}

/// Resolve the default Rime user data directory (`~/.local/share/fcitx5/rime`).
pub fn default_rime_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("fcitx5/rime");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local/share/fcitx5/rime")
}

/// Regenerate `cosmic_merged.dict.yaml` to import `rime_ice` + all cell dicts in `cn_dicts/cell/`.
pub fn sync_merged_dict_index(rime_dir: &Path) -> io::Result<Vec<String>> {
    let cell_dir = rime_dir.join("cn_dicts/cell");
    let mut tables = Vec::new();
    if cell_dir.is_dir() {
        for entry in fs::read_dir(&cell_dir)? {
            let entry = entry?;
            let path = entry.path();
            if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
                if let Some(stem) = fname.strip_suffix(".dict.yaml") {
                    tables.push(format!("cn_dicts/cell/{}", stem));
                }
            }
        }
    }
    tables.sort();

    let mut content = String::from(
        "# cosmic-ime 合并主词库（自动维护，请勿手动编辑 import_tables）\n\
         ---\n\
         name: cosmic_merged\n\
         version: \"1.0\"\n\
         sort: by_weight\n\
         import_tables:\n\
         \x20\x20- cn_dicts/8105\n\
         \x20\x20- cn_dicts/base\n\
         \x20\x20- cn_dicts/ext\n\
         \x20\x20- cn_dicts/tencent\n\
         \x20\x20- cn_dicts/others\n\
         \x20\x20- rime_ice\n",
    );
    for t in &tables {
        content.push_str(&format!("  - {}\n", t));
    }
    content.push_str("...\n");

    fs::write(rime_dir.join("cosmic_merged.dict.yaml"), content)?;
    Ok(tables)
}

/// Import a `.scel` file into `rime_dir/cn_dicts/cell/<id>.dict.yaml` and update `cosmic_merged.dict.yaml`.
pub fn import_scel_file(
    scel_path: &Path,
    rime_dir: &Path,
    custom_id: Option<&str>,
) -> Result<(String, usize, PathBuf), String> {
    let data = fs::read(scel_path).map_err(|e| format!("读取文件失败: {}", e))?;
    let parsed = parse_scel(&data)?;
    let raw_id = custom_id
        .map(|s| s.to_string())
        .or_else(|| {
            scel_path
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| "cell_dict".to_string());
    let dict_id = sanitize_dict_id(&raw_id);
    let dict_name = format!("cn_dicts/cell/{}", dict_id);

    let cell_dir = rime_dir.join("cn_dicts/cell");
    fs::create_dir_all(&cell_dir).map_err(|e| format!("创建目录失败: {}", e))?;

    let yaml = to_rime_dict_yaml(&dict_name, &parsed);
    let out_path = cell_dir.join(format!("{}.dict.yaml", dict_id));
    fs::write(&out_path, yaml).map_err(|e| format!("写入词典失败: {}", e))?;

    sync_merged_dict_index(rime_dir).map_err(|e| format!("更新索引失败: {}", e))?;
    Ok((dict_id, parsed.entries.len(), out_path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_utf16le(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
    }

    #[test]
    fn test_parse_synthetic_scel() {
        let mut buf = vec![0u8; 0x2628];
        buf[0..4].copy_from_slice(&[0x40, 0x15, 0x00, 0x00]);
        let name_bytes = encode_utf16le("测试词库");
        buf[0x0130..0x0130 + name_bytes.len()].copy_from_slice(&name_bytes);

        // Pinyin table at 0x1544
        let mut pos = 0x1544;
        for (idx, py) in [(0u16, "ce"), (1u16, "shi")] {
            let py_b = encode_utf16le(py);
            buf[pos..pos + 2].copy_from_slice(&idx.to_le_bytes());
            buf[pos + 2..pos + 4].copy_from_slice(&(py_b.len() as u16).to_le_bytes());
            buf[pos + 4..pos + 4 + py_b.len()].copy_from_slice(&py_b);
            pos += 4 + py_b.len();
        }

        // Word block at 0x2628: 1 word "测试" with pinyin [0, 1], weight 42
        buf.extend_from_slice(&1u16.to_le_bytes()); // same_count
        buf.extend_from_slice(&4u16.to_le_bytes()); // py_byte_len (2 * 2)
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());

        let w_b = encode_utf16le("测试");
        buf.extend_from_slice(&(w_b.len() as u16).to_le_bytes());
        buf.extend_from_slice(&w_b);
        buf.extend_from_slice(&10u16.to_le_bytes()); // ext_len
        buf.extend_from_slice(&42u16.to_le_bytes()); // weight
        buf.extend_from_slice(&[0u8; 8]);

        let parsed = parse_scel(&buf).expect("parse should succeed");
        assert_eq!(parsed.metadata.name, "测试词库");
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.entries[0].word, "测试");
        assert_eq!(parsed.entries[0].pinyin, "ce shi");
        assert_eq!(parsed.entries[0].weight, 42);

        let yaml = to_rime_dict_yaml("cn_dicts/cell/test", &parsed);
        assert!(yaml.contains("测试\tce shi\t42"));
    }
}
