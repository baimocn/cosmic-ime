use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardItem {
    pub text: String,
    pub pinned: bool,
    pub timestamp: u64,
}

const MAX_HISTORY: usize = 80;
const MAX_ITEM_BYTES: usize = 32 * 1024;

pub fn data_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("cosmic-ime");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local/share/cosmic-ime")
}

pub fn history_path() -> PathBuf {
    data_dir().join("clipboard.tsv")
}

fn escape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

fn unescape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn load_history() -> Vec<ClipboardItem> {
    load_history_from(&history_path())
}

pub fn load_history_from(path: &Path) -> Vec<ClipboardItem> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for line in content.lines() {
        let mut parts = line.splitn(3, '\t');
        let Some(ts_str) = parts.next() else { continue };
        let Some(pin_str) = parts.next() else { continue };
        let Some(text_esc) = parts.next() else { continue };
        let timestamp = ts_str.parse::<u64>().unwrap_or(0);
        let pinned = pin_str == "1";
        let text = unescape_field(text_esc);
        if !text.is_empty() {
            items.push(ClipboardItem {
                text,
                pinned,
                timestamp,
            });
        }
    }
    items
}

pub fn save_history(items: &[ClipboardItem]) -> io::Result<()> {
    save_history_to(&history_path(), items)
}

pub fn save_history_to(path: &Path, items: &[ClipboardItem]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = String::new();
    for item in items {
        out.push_str(&format!(
            "{}\t{}\t{}\n",
            item.timestamp,
            if item.pinned { "1" } else { "0" },
            escape_field(&item.text)
        ));
    }
    fs::write(path, out)
}

pub fn push_clip(text: &str) -> io::Result<()> {
    let trimmed = text.trim();
    if trimmed.is_empty() || text.len() > MAX_ITEM_BYTES {
        return Ok(());
    }
    let path = history_path();
    let mut items = load_history_from(&path);
    let was_pinned = items
        .iter()
        .find(|i| i.text == text)
        .map(|i| i.pinned)
        .unwrap_or(false);
    items.retain(|i| i.text != text);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    items.insert(
        0,
        ClipboardItem {
            text: text.to_string(),
            pinned: was_pinned,
            timestamp: now,
        },
    );
    // Keep pinned items first, then most recent up to MAX_HISTORY
    items.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.timestamp.cmp(&a.timestamp)));
    if items.len() > MAX_HISTORY {
        items.truncate(MAX_HISTORY);
    }
    save_history_to(&path, &items)
}

pub fn clear_unpinned() -> io::Result<()> {
    let path = history_path();
    let mut items = load_history_from(&path);
    items.retain(|i| i.pinned);
    save_history_to(&path, &items)
}
