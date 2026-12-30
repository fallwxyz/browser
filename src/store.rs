use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const HISTORY_CAP: usize = 500; // ponytail: cap biar file & memori tetap kecil; naikkan kalau perlu.

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Entry {
    pub url: String,
    pub title: String,
    pub ts: u64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Download {
    pub url: String,
    pub path: String,
    pub done: bool,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Store {
    #[serde(skip)]
    dir: PathBuf,
    pub history: Vec<Entry>,
    pub bookmarks: Vec<Entry>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Store {
    pub fn load() -> Self {
        let dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FUMTECH")
            .join("fumtech-browser");
        let _ = std::fs::create_dir_all(&dir);
        let mut s = Store { dir, ..Default::default() };
        s.history = read(&s.dir.join("history.json"));
        s.bookmarks = read(&s.dir.join("bookmarks.json"));
        s
    }

    fn save_history(&self) {
        let _ = write(&self.dir.join("history.json"), &self.history);
    }
    fn save_bookmarks(&self) {
        let _ = write(&self.dir.join("bookmarks.json"), &self.bookmarks);
    }

    /// Saran riwayat berdasarkan awalan (url atau judul), terbaru dulu.
    /// Prefix kosong mengembalikan halaman terakhir dikunjungi.
    pub fn history_suggestions(&self, prefix: &str, limit: usize) -> Vec<Entry> {
        let p = prefix.trim().to_lowercase();
        let mut seen = HashSet::new();
        self.history
            .iter()
            .rev()
            .filter(|e| {
                p.is_empty()
                    || e.url.to_lowercase().contains(&p)
                    || e.title.to_lowercase().contains(&p)
            })
            .filter(|e| seen.insert(e.url.clone()))
            .take(limit)
            .cloned()
            .collect()
    }

    pub fn add_history(&mut self, url: &str, title: &str) {
        if url.is_empty() || url.starts_with("fumtech://") || url.contains("://fumtech.") || url == "about:blank" {
            return;
        }
        // Kunjungan ulang memindahkan entri ke paling baru, tanpa duplikat URL.
        if let Some(i) = self.history.iter().position(|e| e.url == url) {
            let mut entry = self.history.remove(i);
            if !title.is_empty() {
                entry.title = title.into();
            }
            entry.ts = now();
            self.history.push(entry);
            self.save_history();
            return;
        }
        self.history.push(Entry { url: url.into(), title: title.into(), ts: now() });
        if self.history.len() > HISTORY_CAP {
            self.history.drain(0..self.history.len() - HISTORY_CAP);
        }
        self.save_history();
    }

    pub fn update_title(&mut self, url: &str, title: &str) {
        if title.is_empty() {
            return;
        }
        if let Some(e) = self.history.iter_mut().rev().find(|e| e.url == url) {
            if e.title != title {
                e.title = title.into();
                self.save_history();
            }
        }
    }

    /// Toggle bookmark; return true kalau sekarang tersimpan.
    pub fn toggle_bookmark(&mut self, url: &str, title: &str) -> bool {
        if let Some(i) = self.bookmarks.iter().position(|b| b.url == url) {
            self.bookmarks.remove(i);
            self.save_bookmarks();
            false
        } else {
            self.bookmarks.push(Entry { url: url.into(), title: title.into(), ts: now() });
            self.save_bookmarks();
            true
        }
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|b| b.url == url)
    }
}

fn read<T: for<'a> Deserialize<'a> + Default>(p: &PathBuf) -> T {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn write<T: Serialize>(p: &PathBuf, v: &T) -> std::io::Result<()> {
    std::fs::write(p, serde_json::to_vec(v)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_recent_and_deduped() {
        let dir = std::env::temp_dir().join(format!("fumtech-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut s = Store { dir: dir.clone(), ..Default::default() };
        s.add_history("https://a.com", "Alpha");
        s.add_history("https://b.com", "Beta");
        s.add_history("https://a.com", "Alpha 2");
        assert_eq!(s.history.len(), 2);
        let recent = s.history_suggestions("", 8);
        assert_eq!(recent[0].url, "https://a.com");
        assert_eq!(recent[0].title, "Alpha 2");
        assert_eq!(recent[1].url, "https://b.com");
        let found = s.history_suggestions("BET", 8);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].url, "https://b.com");
        s.update_title("https://a.com", "Alpha Baru");
        assert_eq!(s.history_suggestions("alpha baru", 8)[0].url, "https://a.com");
        assert!(s.history_suggestions("zzz", 8).is_empty());
        assert!(!s.is_bookmarked("https://a.com"));
        assert!(s.toggle_bookmark("https://a.com", "Alpha"));
        assert!(s.is_bookmarked("https://a.com"));
        assert!(!s.toggle_bookmark("https://a.com", "Alpha"));
        assert!(!s.is_bookmarked("https://a.com"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
