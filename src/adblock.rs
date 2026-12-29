//! Adblock ringan: cocokkan host dengan daftar domain (suffix match), blokir via
//! WebView2 `WebResourceRequested`. Nonaktif di non-Windows.

use std::collections::HashSet;
use std::sync::OnceLock;

static LIST: OnceLock<HashSet<&'static str>> = OnceLock::new();

fn list() -> &'static HashSet<&'static str> {
    LIST.get_or_init(|| {
        include_str!("../assets/blocklist.txt")
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect()
    })
}

/// host + semua domain induknya dicek; `ads.doubleclick.net` -> cek `doubleclick.net`.
pub fn host_blocked(host: &str) -> bool {
    let l = list();
    let lower = host.to_ascii_lowercase();
    let mut rest = lower.as_str();
    loop {
        if l.contains(rest) {
            return true;
        }
        match rest.find('.') {
            Some(i) => rest = &rest[i + 1..],
            None => return false,
        }
    }
}

pub fn url_blocked(url: &str) -> bool {
    let host = url
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .rsplit('@')
        .next()
        .unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    !host.is_empty() && host_blocked(host)
}

#[cfg(windows)]
pub fn attach(webview: &wry::WebView) {
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::{
            ICoreWebView2WebResourceResponse, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        },
        WebResourceRequestedEventHandler,
    };
    use windows::core::{w, PWSTR};
    use wry::WebViewExtWindows;

    let core = webview.webview();
    let env = webview.environment();

    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_wv, args| {
        let Some(args) = args else { return Ok(()) };
        unsafe {
            let req = args.Request()?;
            let mut uri = PWSTR::null();
            req.Uri(&mut uri)?;
            let uri = uri.to_string().unwrap_or_default();
            if url_blocked(&uri) {
                let resp: ICoreWebView2WebResourceResponse = env.CreateWebResourceResponse(
                    None,
                    403,
                    w!("Blocked"),
                    w!("Content-Type: text/plain"),
                )?;
                args.SetResponse(&resp)?;
            }
        }
        Ok(())
    }));

    unsafe {
        let _ = core.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
        let mut token = 0i64;
        let _ = core.add_WebResourceRequested(&handler, &mut token);
    }
}

#[cfg(not(windows))]
pub fn attach(_webview: &wry::WebView) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffix_match() {
        assert!(url_blocked("https://ads.doubleclick.net/a.js"));
        assert!(url_blocked("https://doubleclick.net/"));
        assert!(url_blocked("http://google-analytics.com/collect"));
        assert!(!url_blocked("https://example.com/"));
        assert!(!url_blocked("https://notdoubleclick.net/"));
        assert!(!url_blocked(""));
    }
}
