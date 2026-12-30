// FUMTECH Browser — shell Rust + engine WebView2 (bawaan Windows).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adblock;
mod internal;
mod store;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::json;
use tao::{
    dpi::PhysicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Icon, Window, WindowBuilder},
};
use wry::{
    dpi::{PhysicalPosition, PhysicalSize as WSize, Position, Size},
    http::{header::CONTENT_TYPE, Response},
    MemoryUsageLevel, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows,
};

use tao::platform::windows::WindowExtWindows;
use webview2_com::{Microsoft::Web::WebView2::Win32::ICoreWebView2_3, TrySuspendCompletedHandler};
use windows::core::{w, Interface};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, SetWindowPos, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
};

use store::{Download, Store};

/// Tinggi area chrome (tab 36 + toolbar 40) dalam px logis.
const CHROME_H: f64 = 76.0;
/// Tinggi tambahan chrome saat menu terbuka (dropdown dirender di dalam webview chrome).
const MENU_H: f64 = 190.0;
/// Tinggi tambahan chrome saat dropdown saran alamat terbuka.
const SUGG_H: f64 = 250.0;
/// Jumlah maksimum saran riwayat di kedua kolom pencarian.
const SUGGEST_LIMIT: usize = 10;
/// Argumen WebView2. Tanpa batas heap/GPU/proses agar halaman berat tidak blank atau crash.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --no-first-run --disable-background-networking --disable-component-update --disable-default-apps --disable-sync --disable-domain-reliability";

#[derive(Clone)]
enum UserEvent {
    Chrome(String),
    Title(u64, String),
    Load(u64, String, bool), // id, url, started
    OpenTab(String),
}

struct Tab {
    id: u64,
    wv: WebView,
    title: String,
    url: String,
    loading: bool,
}

struct App {
    window: Window,
    chrome: WebView,
    ctx: WebContext,
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    store: Arc<Mutex<Store>>,
    downloads: Arc<Mutex<Vec<Download>>>,
    proxy: EventLoopProxy<UserEvent>,
    menu_open: bool,
    suggest_open: bool,
    chrome_hwnd: HWND,
}

fn main() -> wry::Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let store = Arc::new(Mutex::new(Store::load()));
    let downloads = Arc::new(Mutex::new(Vec::new()));

    let window = WindowBuilder::new()
        .with_title("FUMTECH Browser")
        .with_window_icon(load_icon())
        .with_inner_size(tao::dpi::LogicalSize::new(1200.0, 800.0))
        .build(&event_loop)
        .unwrap();

    let mut ctx = WebContext::new(data_dir());

    let chrome = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_additional_browser_args(BROWSER_ARGS)
        .with_html(include_str!("../assets/chrome.html"))
        .with_transparent(true)
        .with_bounds(chrome_rect(&window, 0.0))
        .with_ipc_handler({
            let proxy = proxy.clone();
            move |req| {
                let _ = proxy.send_event(UserEvent::Chrome(req.body().to_string()));
            }
        })
        .build_as_child(&window)?;

    // Chrome dibuat sebelum tab, jadi ambil HWND-nya sekarang untuk menjaga z-order saat menu terbuka.
    let chrome_hwnd = unsafe {
        FindWindowExW(Some(HWND(window.hwnd() as _)), None, w!("WRY_WEBVIEW"), None)
    }
    .unwrap_or_default();

    let mut app = App {
        window,
        chrome,
        ctx,
        tabs: Vec::new(),
        active: 0,
        next_id: 1,
        store,
        downloads,
        proxy: proxy.clone(),
        menu_open: false,
        suggest_open: false,
        chrome_hwnd,
    };
    app.new_tab("fumtech://newtab");

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => app.relayout(),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *control_flow = ControlFlow::Exit
            }
            Event::UserEvent(ev) => app.on_event(ev),
            _ => {}
        }
    });
}

impl App {
    fn on_event(&mut self, ev: UserEvent) {
        match ev {
            UserEvent::Chrome(msg) => self.on_chrome(&msg),
            UserEvent::Title(id, t) => {
                if let Some(tab) = self.tabs.iter_mut().find(|x| x.id == id) {
                    tab.title = t.clone();
                    let url = tab.url.clone();
                    self.store.lock().unwrap().update_title(&url, &t);
                    self.push_chrome();
                }
            }
            UserEvent::Load(id, url, started) => {
                if let Some(tab) = self.tabs.iter_mut().find(|x| x.id == id) {
                    tab.url = display_url(&url);
                    tab.loading = started;
                    if !started {
                        if let Some(tab) = self.tabs.iter().find(|x| x.id == id) {
                            let (u, t) = (tab.url.clone(), tab.title.clone());
                            self.store.lock().unwrap().add_history(&u, &t);
                        }
                    }
                    self.push_chrome();
                }
            }
            UserEvent::OpenTab(url) => self.new_tab(&url),
        }
    }

    fn on_chrome(&mut self, msg: &str) {
        let v: serde_json::Value = match serde_json::from_str(msg) {
            Ok(v) => v,
            Err(_) => return,
        };
        let cmd = v.get("cmd").and_then(|c| c.as_str()).unwrap_or("");
        let arg = v.get("arg").and_then(|a| a.as_str()).unwrap_or("");
        if cmd != "menu" && self.menu_open {
            self.menu_open = false;
            self.relayout();
        }
        match cmd {
            "ready" => self.push_chrome(),
            "navigate" => load(self.active_wv(), &to_url(arg)),
            "back" => {
                let _ = self.active_wv().go_back();
            }
            "fwd" => {
                let _ = self.active_wv().go_forward();
            }
            "reload" => {
                let _ = self.active_wv().reload();
            }
            "newtab" => self.new_tab("fumtech://newtab"),
            "switch" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.activate(i);
                }
            }
            "close" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.close_tab(i);
                }
            }
            "bookmark" => self.toggle_bookmark(),
            "menu" => {
                self.menu_open = arg == "1";
                self.relayout();
            }
            "sugpanel" => {
                self.suggest_open = arg == "1";
                self.relayout();
            }
            "bookmarks" => load(self.active_wv(), "fumtech://bookmarks"),
            "history" => load(self.active_wv(), "fumtech://history"),
            "downloads" => load(self.active_wv(), "fumtech://downloads"),
            "devtools" => self.active_wv().open_devtools(),
            "suggest" => {
                let suggestions = self.store.lock().unwrap().history_suggestions(arg, SUGGEST_LIMIT);
                let js = format!(
                    "window.fumtech&&fumtech.suggestions({});",
                    serde_json::to_string(&suggestions).unwrap()
                );
                let _ = self.chrome.evaluate_script(&js);
            }
            _ => {}
        }
    }

    fn toggle_bookmark(&mut self) {
        let (url, title) = match self.tabs.get(self.active) {
            Some(t) if !t.url.is_empty() => (t.url.clone(), t.title.clone()),
            _ => return,
        };
        self.store.lock().unwrap().toggle_bookmark(&url, &title);
        self.push_chrome();
    }

    fn active_wv(&self) -> &WebView {
        &self.tabs[self.active].wv
    }

    fn activate(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        for (n, tab) in self.tabs.iter().enumerate() {
            let active = n == i;
            let _ = tab.wv.set_visible(active);
            if active {
                resume_tab(&tab.wv);
                set_memory(&tab.wv, false);
            } else {
                set_memory(&tab.wv, true);
                suspend_tab(&tab.wv);
            }
        }
        self.active = i;
        let _ = self.tabs[i].wv.focus();
        self.push_chrome();
    }

    fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        self.tabs.remove(i);
        if self.tabs.is_empty() {
            self.new_tab("fumtech://newtab");
            return;
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        } else if i < self.active {
            self.active -= 1;
        }
        let a = self.active;
        self.activate(a);
    }

    fn new_tab(&mut self, url: &str) {
        let id = self.next_id;
        self.next_id += 1;
        let rect = content_rect(&self.window);
        let wv = build_tab(
            &mut self.ctx,
            &self.window,
            rect,
            id,
            &self.proxy,
            url,
            &self.store,
            &self.downloads,
        );
        for t in &self.tabs {
            let _ = t.wv.set_visible(false);
            set_memory(&t.wv, true);
            suspend_tab(&t.wv);
        }
        self.tabs.push(Tab { id, wv, title: "Tab baru".into(), url: url.into(), loading: false });
        self.active = self.tabs.len() - 1;
        self.push_chrome();
    }

    fn relayout(&self) {
        let extra = self.extra();
        let _ = self.chrome.set_bounds(chrome_rect(&self.window, extra));
        let _ = unsafe {
            SetWindowPos(
                self.chrome_hwnd,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
        let rect = content_rect(&self.window);
        for (i, tab) in self.tabs.iter().enumerate() {
            let _ = tab.wv.set_bounds(rect);
            let _ = tab.wv.set_visible(i == self.active);
        }
    }

    fn extra(&self) -> f64 {
        if self.menu_open {
            MENU_H
        } else if self.suggest_open {
            SUGG_H
        } else {
            0.0
        }
    }

    fn push_chrome(&self) {
        let tabs: Vec<_> = self.tabs.iter().map(|t| json!({ "title": t.title })).collect();
        let (url, back, fwd, loading) = match self.tabs.get(self.active) {
            Some(t) => (
                t.url.clone(),
                t.wv.can_go_back().unwrap_or(false),
                t.wv.can_go_forward().unwrap_or(false),
                t.loading,
            ),
            None => (String::new(), false, false, false),
        };
        let bookmarked = self.store.lock().unwrap().is_bookmarked(&url);
        let nav = json!({ "url": url, "canBack": back, "canFwd": fwd, "loading": loading, "bookmarked": bookmarked });
        let js = format!(
            "window.fumtech&&(fumtech.tabs({tabs},{active}),fumtech.nav({nav}));",
            tabs = serde_json::to_string(&tabs).unwrap(),
            active = self.active,
            nav = nav,
        );
        let _ = self.chrome.evaluate_script(&js);
    }
}

fn set_memory(wv: &WebView, low: bool) {
    let level = if low { MemoryUsageLevel::Low } else { MemoryUsageLevel::Normal };
    let _ = wv.set_memory_usage_level(level);
}

/// Bekukan tab tersembunyi agar renderer tidak menyimpan halaman/JS aktif.
fn suspend_tab(wv: &WebView) {
    let Ok(wv3) = wv.webview().cast::<ICoreWebView2_3>() else { return };
    let handler = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
    let _ = unsafe { wv3.TrySuspend(&handler) };
}

fn resume_tab(wv: &WebView) {
    let Ok(wv3) = wv.webview().cast::<ICoreWebView2_3>() else { return };
    let _ = unsafe { wv3.Resume() };
}

#[allow(clippy::too_many_arguments)]
fn build_tab(
    ctx: &mut WebContext,
    window: &Window,
    rect: wry::Rect,
    id: u64,
    proxy: &EventLoopProxy<UserEvent>,
    url: &str,
    store: &Arc<Mutex<Store>>,
    downloads: &Arc<Mutex<Vec<Download>>>,
) -> WebView {
    let p_title = proxy.clone();
    let p_load = proxy.clone();
    let p_nav = proxy.clone();
    let p_new = proxy.clone();
    let st = store.clone();
    let dl_http = downloads.clone();
    let dl_start = downloads.clone();
    let dl_done = downloads.clone();

    let builder = WebViewBuilder::new_with_web_context(ctx)
        .with_additional_browser_args(BROWSER_ARGS)
        .with_bounds(rect)
        .with_background_color((13, 13, 15, 255))
        .with_devtools(cfg!(debug_assertions))
        .with_url(url)
        .with_custom_protocol("fumtech".into(), move |_id, req| {
            let uri = req.uri();
            let mut path = uri.path().to_string();
            if path.is_empty() || path == "/" {
                path = uri.host().unwrap_or("").to_string();
            }
            if path == "/suggest" || path == "suggest" {
                let q = uri
                    .query()
                    .unwrap_or("")
                    .split('&')
                    .find_map(|kv| kv.strip_prefix("q="))
                    .map(percent_decode)
                    .unwrap_or_default();
                let store = st.lock().unwrap();
                let list = store.history_suggestions(&q, SUGGEST_LIMIT);
                let body = serde_json::to_vec(&list).unwrap_or_else(|_| b"[]".to_vec());
                return Response::builder()
                    .header(CONTENT_TYPE, "application/json; charset=utf-8")
                    .body(body.into())
                    .unwrap();
            }
            let store = st.lock().unwrap();
            let dl = dl_http.lock().unwrap();
            let html = page_for(&path, &store, &dl);
            Response::builder()
                .header(CONTENT_TYPE, "text/html; charset=utf-8")
                .body(html.into_bytes().into())
                .unwrap()
        })
        .with_document_title_changed_handler(move |title| {
            let _ = p_title.send_event(UserEvent::Title(id, title));
        })
        .with_on_page_load_handler(move |event, url| {
            let started = matches!(event, wry::PageLoadEvent::Started);
            let _ = p_load.send_event(UserEvent::Load(id, url, started));
        })
        .with_navigation_handler(move |url| {
            if adblock::url_blocked(&url) {
                return false;
            }
            let _ = p_nav.send_event(UserEvent::Load(id, url, true));
            true
        })
        .with_new_window_req_handler(move |url, _f| {
            let _ = p_new.send_event(UserEvent::OpenTab(url));
            wry::NewWindowResponse::Deny
        })
        .with_download_started_handler({
            let dl = dl_start;
            move |url, path| {
                let name = url
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("download")
                    .split('?')
                    .next()
                    .unwrap_or("download");
                let dir = dirs::download_dir().unwrap_or_else(|| PathBuf::from("."));
                let full = unique_path(&dir, name);
                *path = full.clone();
                dl.lock().unwrap().push(Download {
                    url,
                    path: full.to_string_lossy().into(),
                    done: false,
                });
                true
            }
        })
        .with_download_completed_handler(move |url, path, _ok| {
            let key = path.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            if let Some(d) = dl_done.lock().unwrap().iter_mut().find(|d| d.url == url && d.path == key) {
                d.done = true;
            }
        });

    let wv = builder.build_as_child(window).expect("gagal membuat webview");
    adblock::attach(&wv);
    wv
}

fn page_for(path: &str, store: &Store, downloads: &[Download]) -> String {
    if path.contains("history") {
        internal::history(store)
    } else if path.contains("bookmarks") {
        internal::bookmarks(store)
    } else if path.contains("downloads") {
        internal::downloads(downloads)
    } else {
        internal::newtab()
    }
}

fn data_dir() -> Option<PathBuf> {
    let d = dirs::data_dir()?.join("FUMTECH").join("fumtech-browser").join("webview");
    let _ = std::fs::create_dir_all(&d);
    Some(d)
}

fn chrome_rect(window: &Window, extra: f64) -> wry::Rect {
    let (w, scale) = metrics(window);
    wry::Rect {
        position: Position::Physical(PhysicalPosition::new(0, 0)),
        size: Size::Physical(WSize::new(w, ((CHROME_H + extra) * scale) as u32)),
    }
}

fn content_rect(window: &Window) -> wry::Rect {
    let (w, scale) = metrics(window);
    let h = window.inner_size().height;
    let top = (CHROME_H * scale) as u32;
    wry::Rect {
        position: Position::Physical(PhysicalPosition::new(0, top as i32)),
        size: Size::Physical(WSize::new(w, h.saturating_sub(top))),
    }
}

fn metrics(window: &Window) -> (u32, f64) {
    let s: PhysicalSize<u32> = window.inner_size();
    (s.width, window.scale_factor())
}

/// WebView2 tidak menerima skema non-standar pada `load_url`, jadi pakai workaround `wry`.
fn load(wv: &WebView, url: &str) {
    let u = match url.strip_prefix("fumtech://") {
        Some(rest) => format!("http://fumtech.{rest}"),
        None => url.to_string(),
    };
    let _ = wv.load_url(&u);
}

fn display_url(u: &str) -> String {
    if let Some(rest) = u.strip_prefix("http://fumtech.") {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        return format!("fumtech://{host}");
    }
    u.to_string()
}

fn to_url(input: &str) -> String {
    let s = input.trim();
    if s.is_empty() {
        return "fumtech://newtab".into();
    }
    for p in ["fumtech://", "http://", "https://", "about:", "file:"] {
        if s.starts_with(p) {
            return s.into();
        }
    }
    if !s.contains(' ') && s.contains('.') {
        return format!("https://{s}");
    }
    let q: String = percent_encode(s);
    format!("https://www.google.com/search?q={q}")
}

/// Percent-encode sederhana untuk query string (cukup untuk ini, tanpa dependency `url`).
fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{:02X}", b));
            }
        }
    }
    out
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| match c {
                b'0'..=b'9' => Some(c - b'0'),
                b'a'..=b'f' => Some(c - b'a' + 10),
                b'A'..=b'F' => Some(c - b'A' + 10),
                _ => None,
            };
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn unique_path(dir: &PathBuf, name: &str) -> PathBuf {
    let mut p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((a, b)) => (a.to_string(), format!(".{b}")),
        None => (name.to_string(), String::new()),
    };
    for n in 1..9999 {
        p = dir.join(format!("{stem} ({n}){ext}"));
        if !p.exists() {
            return p;
        }
    }
    p
}

fn load_icon() -> Option<Icon> {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png")).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}
