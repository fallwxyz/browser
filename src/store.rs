use serde::{Deserialize, Serialize};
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
    pub fn history_suggestions(&self, prefix: &str, limit: usize) -> Vec<Entry> {
        if prefix.is_empty() {
            return Vec::new();
        }
        let p = prefix.to_lowercase();
        self.history
            .iter()
            .rev()
            .filter(|e| {
                e.url.to_lowercase().contains(&p) || e.title.to_lowercase().contains(&p)
            })
            .take(limit)
            .cloned()
            .collect()
    }

    pub fn add_history(&mut self, url: &str, title: &str) {
        if url.is_empty() || url.starts_with("fumtech://") || url.contains("://fumtech.") || url == "about:blank" {
            return;
        }
        // Navigasi berulang ke URL yang sama cukup perbarui entri terakhir.
        if let Some(last) = self.history.last_mut().filter(|e| e.url == url) {
            last.title = title.into();
            last.ts = now();
            self.save_history();
            return;
        }
        self.history.push(Entry { url: url.into(), title: title.into(), ts: now() });
        if self.history.len() > HISTORY_CAP {
            self.history.drain(0..self.history.len() - HISTORY_CAP);
        }
        self.save_history();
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
}

fn read<T: for<'a> Deserialize<'a> + Default>(p: &PathBuf) -> T {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn write<T: Serialize>(p: &PathBuf, v: &T) -> std::io::Result<()> {
    std::fs::write(p, serde_json::to_vec(v)?)
}
