//! Halaman internal `fumtech://` (newtab, history, bookmarks, downloads).

use crate::store::{Download, Entry, Store};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn page(title: &str, body: &str) -> String {
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><title>{t}</title>
<style>
  :root{{--bg:#0d0d0f;--fg:#e8e8ea;--muted:#8b8b93;--line:#26262b;--card:#141416}}
  *{{box-sizing:border-box}}
  body{{margin:0;background:var(--bg);color:var(--fg);font:14px/1.5 "Segoe UI",system-ui,sans-serif}}
  .wrap{{max-width:760px;margin:0 auto;padding:48px 24px}}
  h1{{font-size:18px;font-weight:600;margin:0 0 20px}}
  a{{color:var(--fg);text-decoration:none}}
  .row{{display:block;padding:12px 14px;border:1px solid var(--line);border-radius:10px;margin-bottom:8px;background:var(--card)}}
  .row:hover{{border-color:#4a4a55}}
  .u{{color:var(--muted);font-size:12px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}}
  .empty{{color:var(--muted);padding:24px 0}}
  form{{display:flex;gap:8px;margin-top:28px}}
  input[type=text]{{flex:1;background:var(--card);border:1px solid var(--line);border-radius:10px;color:var(--fg);padding:14px 16px;font:inherit;outline:0}}
  input[type=text]:focus{{border-color:#4a4a55}}
  .brand{{display:flex;align-items:center;gap:12px;margin-bottom:36px;color:var(--muted)}}
  .brand b{{color:var(--fg);font-size:20px;letter-spacing:.5px}}
  .links{{display:flex;flex-wrap:wrap;gap:10px;margin-top:22px}}
  .links a{{border:1px solid var(--line);border-radius:20px;padding:8px 16px;color:var(--muted)}}
  .links a:hover{{color:var(--fg);border-color:#4a4a55}}
</style></head><body><div class="wrap">{body}</div></body></html>"#,
        t = esc(title),
        body = body
    )
}

pub fn newtab() -> String {
    page(
        "Tab baru",
        r##"<div class="brand">
<svg width="34" height="34" viewBox="0 0 40 40" fill="none" stroke="#e8e8ea" stroke-width="2.4"><path d="M20 4l14 8v16l-14 8-14-8V12z"/><circle cx="16" cy="20" r="2.6"/><circle cx="26" cy="24" r="2.6"/><path d="M7 28l7-4M11 32l5-3"/></svg>
<b>FUMTECH</b></div>
<h1>Mulai menelusuri</h1>
<form action="https://www.google.com/search" method="get">
<input type="text" name="q" placeholder="Cari di web..." autofocus autocomplete="off">
</form>
<div class="links">
<a href="https://github.com">GitHub</a>
<a href="https://news.ycombinator.com">Hacker News</a>
<a href="https://wikipedia.org">Wikipedia</a>
<a href="http://fumtech.history/">Riwayat</a>
<a href="http://fumtech.bookmarks/">Bookmark</a>
</div>"##,
    )
}

fn entries(rows: &[Entry]) -> String {
    if rows.is_empty() {
        return r#"<div class="empty">Belum ada apa-apa di sini.</div>"#.into();
    }
    rows.iter()
        .rev()
        .map(|e| {
            format!(
                r#"<a class="row" href="{u}"><div>{t}</div><div class="u">{u}</div></a>"#,
                u = esc(&e.url),
                t = esc(if e.title.is_empty() { &e.url } else { &e.title })
            )
        })
        .collect()
}

pub fn history(s: &Store) -> String {
    page("Riwayat", &format!("<h1>Riwayat</h1>{}", entries(&s.history)))
}

pub fn bookmarks(s: &Store) -> String {
    page("Bookmark", &format!("<h1>Bookmark</h1>{}", entries(&s.bookmarks)))
}

pub fn downloads(items: &[Download]) -> String {
    let body = if items.is_empty() {
        r#"<div class="empty">Belum ada unduhan.</div>"#.to_string()
    } else {
        items
            .iter()
            .rev()
            .map(|d| {
                let name = d.path.rsplit(['\\', '/']).next().unwrap_or(&d.path);
                let status = if d.done { "selesai" } else { "berjalan..." };
                format!(
                    r#"<div class="row"><div>{n} <span class="u">({s})</span></div><div class="u">{p}</div></div>"#,
                    n = esc(name),
                    s = status,
                    p = esc(&d.path)
                )
            })
            .collect()
    };
    page("Unduhan", &format!("<h1>Unduhan</h1>{body}"))
}
