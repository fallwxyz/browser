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
  form{{display:flex;gap:8px;margin-top:28px;position:relative}}
  input[type=text]{{flex:1;background:var(--card);border:1px solid var(--line);border-radius:10px;color:var(--fg);padding:14px 16px;font:inherit;outline:0}}
  input[type=text]:focus{{border-color:#4a4a55}}
  #sugg{{position:absolute;top:calc(100% + 6px);left:0;right:0;background:var(--bg);border:1px solid var(--line);border-radius:10px;display:none;max-height:260px;overflow-y:auto;z-index:10;scrollbar-width:thin;scrollbar-color:#34343c transparent}}
  #sugg::-webkit-scrollbar{{width:8px}}
  #sugg::-webkit-scrollbar-thumb{{background:#34343c;border-radius:4px}}
  #sugg .sug{{padding:10px 14px;cursor:pointer}}
  #sugg .sug:hover,#sugg .sug.on{{background:var(--card)}}
  #sugg .t{{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}}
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
<form id="searchform" action="https://www.google.com/search" method="get">
<input id="q" type="text" name="q" placeholder="Cari di web..." autocomplete="off">
<div id="sugg"></div>
</form>
<div class="links">
<a href="https://github.com">GitHub</a>
<a href="https://news.ycombinator.com">Hacker News</a>
<a href="https://wikipedia.org">Wikipedia</a>
<a href="http://fumtech.history/">Riwayat</a>
<a href="http://fumtech.bookmarks/">Bookmark</a>
</div>
<script>
(function(){
  var form=document.getElementById('searchform'), q=document.getElementById('q'), box=document.getElementById('sugg');
  var items=[], active=-1, timer, seq=0;
  function hide(){ box.style.display='none'; active=-1; }
  function paint(){ [].forEach.call(box.children, function(el,i){ el.classList.toggle('on', i===active); }); }
  function go(u){ location.href=u; }
  function show(list){
    items = list || []; active=-1; box.innerHTML='';
    if(!items.length){ hide(); return; }
    items.forEach(function(e){
      var el=document.createElement('div'); el.className='sug';
      var t=document.createElement('div'); t.className='t'; t.textContent=e.title||e.url;
      var u=document.createElement('div'); u.className='u'; u.textContent=e.url;
      el.appendChild(t); el.appendChild(u);
      el.onmousedown=function(ev){ ev.preventDefault(); go(e.url); };
      box.appendChild(el);
    });
    box.style.display='block';
  }
  function load(){
    var id=++seq;
    fetch('/suggest?q='+encodeURIComponent(q.value.trim()))
      .then(function(r){ return r.ok ? r.json() : []; })
      .then(function(list){ if(id===seq) show(list); })
      .catch(function(){ if(id===seq) hide(); });
  }
  q.addEventListener('input', function(){ clearTimeout(timer); timer=setTimeout(load, 120); });
  q.addEventListener('focus', load);
  q.addEventListener('keydown', function(e){
    if(e.key==='ArrowDown' && items.length){ e.preventDefault(); active=(active+1)%items.length; paint(); }
    else if(e.key==='ArrowUp' && items.length){ e.preventDefault(); active=(active-1+items.length)%items.length; paint(); }
    else if(e.key==='Enter' && active>=0 && items[active]){ e.preventDefault(); go(items[active].url); }
    else if(e.key==='Escape'){ hide(); }
  });
  q.addEventListener('blur', function(){ setTimeout(hide, 150); });
})();
</script>"##,
    )
}

fn entries(rows: &[Entry]) -> String {
    if rows.is_empty() {
        return r#"<div class="empty">Belum ada apa-apa di sini.</div>"#.into();
    }
    rows.iter()
        .rev()
        .map(|e| {
            // WebView2 tidak menerima skema `fumtech://` langsung di href.
            let href = match e.url.strip_prefix("fumtech://") {
                Some(rest) => format!("http://fumtech.{rest}"),
                None => e.url.clone(),
            };
            format!(
                r#"<a class="row" href="{h}"><div>{t}</div><div class="u">{u}</div></a>"#,
                h = esc(&href),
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
