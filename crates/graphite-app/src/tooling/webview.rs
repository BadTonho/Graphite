//! Web pages: extension views, custom editors, previews and README details. Each page is an
//! element of the interface (see [`super::webview_shell`]), shown by `vitral-webview`.

use super::webview_shell::ShellPage;
use super::{webview_assets, webview_theme};
use crate::app::error_log::{self, ErrorSeverity};
use crate::app::menu_bar::ChromeRect;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

/// Where pages go: the workbench surface, which is `size` physical pixels, with `scale`
/// physical pixels per logical pixel.
#[derive(Clone)]
pub(crate) struct WebviewParent {
    pub scale: f32,
    pub size: (f32, f32),
}

impl WebviewParent {
    /// Physical pixels per logical pixel, which pages measure in.
    pub(crate) fn scale(&self) -> f32 {
        self.scale.max(0.5)
    }

    /// `bounds`, physical pixels of the workbench as `[x, y, width, height]`, in logical pixels.
    fn logical(&self, bounds: [f64; 4]) -> ChromeRect {
        let [x, y, width, height] = bounds;
        ChromeRect::from_physical(
            (x as f32, y as f32, width as f32, height as f32),
            self.scale(),
        )
    }

    /// The whole workbench, in physical pixels.
    fn whole(&self) -> [f64; 4] {
        [0.0, 0.0, f64::from(self.size.0), f64::from(self.size.1)]
    }
}

pub(crate) struct WebviewHost {
    page: ShellPage,
    messages: Arc<Mutex<Vec<String>>>,
    _origin: Option<webview_assets::LoopbackOrigin>,
}

/// What an overlay page loads.
enum Source {
    Html(String),
    Url(String),
}

/// How an overlay page is set up.
struct Overlay {
    source: Source,
    initialization_script: Option<String>,
    bounds: [f64; 4],
    /// The scheme of the page's private origin, whose addresses the page may navigate to.
    internal_scheme: Option<String>,
    background: (u8, u8, u8, u8),
}

/// What an extension view page sends once its document has loaded and its scripts have run.
pub(crate) const PAGE_LOADED: &str = "__graphite_loaded";
/// Appended to [`PAGE_SCRIPT`] for extension overlays so the host knows when to deliver messages.
const LOADED_SIGNAL: &str = concat!(
    "(()=>{if(window!==window.top)return;const l=()=>(window.__graphiteSend||(m=>window.ipc.postMessage(m)))('",
    "__graphite_loaded",
    "');document.readyState==='loading'?document.addEventListener('DOMContentLoaded',l):l();})();"
);

/// Reports, to the error log, which kinds of messages an extension page exchanged with its
/// extension and whether its document rendered. Only message `type` names are sent, never their
/// content. Runs in extension overlays only.
const TRAFFIC_PROBE: &str = concat!(
    "(()=>{if(window!==window.top)return;const out=[],inn=[];",
    "const d=m=>(window.__graphiteSend||(x=>window.ipc.postMessage(x)))('__graphite_diag:'+String(m).slice(0,300));",
    "const ty=m=>{try{const v=typeof m==='string'?JSON.parse(m):m;",
    "const i=v&&(v.message||v.request);",
    "return String((v&&v.type)||typeof v).slice(0,24)+(i&&i.type?'/'+String(i.type).slice(0,32):'')+(i&&i.error!==undefined?'!':'')}",
    "catch(e){return 'raw'}};",
    "const api=window.acquireVsCodeApi;",
    "window.acquireVsCodeApi=()=>{const a=api();const p=a.postMessage;",
    "a.postMessage=m=>{out.push(ty(m));return p(m)};return a};",
    "addEventListener('message',e=>{inn.push(ty(e.data))},true);",
    "const report=()=>d('traffic: page sent '+out.length+' ['+out.slice(0,12)+'], received '+inn.length+' ['+inn.slice(0,12)+'], '+",
    "(document.body?document.body.innerText.length:0)+' characters of text, '+document.querySelectorAll('*').length+' elements');",
    "setTimeout(report,6000);setTimeout(report,20000);})();"
);

/// Marks a message the page script sent about its own failures, not for the extension.
const DIAGNOSTIC_PREFIX: &str = "__graphite_diag:";
/// Most page diagnostics recorded per run, so a failing page cannot flood the error log.
const MAX_DIAGNOSTICS: usize = 20;
static DIAGNOSTICS: AtomicUsize = AtomicUsize::new(0);

/// Largest message a page may send to its extension. Extensions send file contents and images
/// through messages, so the limit is generous; it only stops a runaway page from filling memory.
const MAX_PAGE_MESSAGE: usize = 48 * 1024 * 1024;

/// Queues a page's message for its extension. A message over the limit is not delivered, and the
/// error log says so instead of the message vanishing: a protocol that numbers its messages would
/// otherwise lose track of them.
fn queue_page_message(sink: &Mutex<Vec<String>>, body: &str) {
    if body.len() > MAX_PAGE_MESSAGE {
        error_log::record(
            ErrorSeverity::Medium,
            "webview.message",
            format!(
                "A page sent a message of {} bytes, over the {MAX_PAGE_MESSAGE} byte limit; it was not delivered.",
                body.len()
            ),
        );
        return;
    }
    if let Ok(mut queue) = sink.lock() {
        queue.push(body.to_owned());
    }
    // The event loop takes page messages when it runs; without this it would wait for input.
    crate::app::wake::request();
}

/// Records a page diagnostic in the error log. Returns whether `body` was one.
fn record_page_diagnostic(body: &str) -> bool {
    let Some(detail) = body.strip_prefix(DIAGNOSTIC_PREFIX) else {
        return false;
    };
    if DIAGNOSTICS.fetch_add(1, Ordering::Relaxed) < MAX_DIAGNOSTICS {
        error_log::record(
            ErrorSeverity::Medium,
            "webview.page",
            format!("Extension view reported: {detail}"),
        );
    }
    true
}

/// Whether a page may navigate to `url` itself. Other addresses open in the system browser when
/// they are https, and nowhere otherwise.
fn navigation_allowed(internal_scheme: Option<&str>, url: &str) -> bool {
    url == "about:blank"
        || internal_scheme.is_some_and(|scheme| {
            webview_assets::is_internal_url(scheme, url) || is_loopback_http(url)
        })
}

/// Sends what `page` posts to the host to `messages`, and its diagnostics to the error log.
fn listen(page: &vitral::webview::WebView, messages: &Arc<Mutex<Vec<String>>>) {
    let sink = messages.clone();
    page.on_message(move |body| {
        if record_page_diagnostic(body) {
            return;
        }
        queue_page_message(&sink, body);
    });
}

impl WebviewHost {
    /// Opens `html` over the whole workbench.
    pub(crate) fn open(parent: &WebviewParent, html: &str) -> Result<Self, String> {
        let messages = Arc::new(Mutex::new(Vec::new()));
        let page = vitral::webview::WebView::html(enforce_csp(html));
        listen(&page, &messages);
        Ok(Self {
            page: ShellPage::open(page, parent.logical(parent.whole())),
            messages,
            _origin: None,
        })
    }

    /// Open a read-only document surface aligned over a native editor rectangle.
    pub(crate) fn open_overlay(
        parent: &WebviewParent,
        html: &str,
        bounds: [f64; 4],
    ) -> Result<Self, String> {
        Self::overlay(
            parent,
            Overlay {
                source: Source::Html(html.to_owned()),
                initialization_script: None,
                bounds,
                internal_scheme: None,
                background: (13, 17, 23, 255),
            },
            Arc::new(Mutex::new(Vec::new())),
        )
    }

    /// Opens `document`, a complete page that runs no scripts, over `bounds`: the output of a
    /// notebook cell. It navigates nowhere; links open in the system browser.
    pub(crate) fn open_output(
        parent: &WebviewParent,
        document: &str,
        bounds: [f64; 4],
    ) -> Result<Self, String> {
        let (red, green, blue) = {
            let color = crate::app::theme::Theme::color(crate::app::theme::Theme::BG, 0xffffff);
            ((color >> 16) as u8, (color >> 8) as u8, color as u8)
        };
        Self::overlay(
            parent,
            Overlay {
                source: Source::Html(document.to_owned()),
                initialization_script: None,
                bounds,
                internal_scheme: None,
                background: (red, green, blue, 255),
            },
            Arc::new(Mutex::new(Vec::new())),
        )
    }

    /// Open an extension-provided webview over `bounds` (a sidebar view). The page and the local
    /// files it references from `roots` are served from a private origin, so module scripts,
    /// styles and fonts load as same-origin requests. The content is wrapped in the enforced
    /// policy (scripts only when `enable_scripts`), gets the `acquireVsCodeApi` shim, and its
    /// `postMessage` calls are queued for [`Self::take_messages`].
    pub(crate) fn open_extension_overlay(
        parent: &WebviewParent,
        html: &str,
        bounds: [f64; 4],
        enable_scripts: bool,
        roots: Vec<PathBuf>,
    ) -> Result<Self, String> {
        let page = enforce_view_csp(
            &webview_assets::rewrite_resource_urls(html),
            enable_scripts,
            webview_theme::Kind::current(),
        );
        let messages = Arc::new(Mutex::new(Vec::new()));
        let sink = messages.clone();
        let origin = webview_assets::LoopbackOrigin::start(
            page,
            roots,
            Arc::new(move |body| {
                if record_page_diagnostic(&body) {
                    return;
                }
                queue_page_message(&sink, &body);
            }),
        )?;
        let mut host = Self::overlay(
            parent,
            Overlay {
                source: Source::Url(origin.page_url()),
                // Injected by the engine, so the page's own script policy (nonces) cannot
                // block it.
                initialization_script: Some(format!("{PAGE_SCRIPT}{LOADED_SIGNAL}{TRAFFIC_PROBE}")),
                bounds,
                internal_scheme: Some(String::new()),
                background: webview_theme::background(),
            },
            messages,
        )?;
        host._origin = Some(origin);
        Ok(host)
    }

    fn overlay(
        parent: &WebviewParent,
        overlay: Overlay,
        messages: Arc<Mutex<Vec<String>>>,
    ) -> Result<Self, String> {
        let (red, green, blue, alpha) = overlay.background;
        let mut page = match overlay.source {
            Source::Html(html) => vitral::webview::WebView::html(html),
            Source::Url(url) => vitral::webview::WebView::url(url),
        }
        .devtools(cfg!(debug_assertions))
        .background([red, green, blue, alpha])
        .deny_downloads(true)
        .deny_permissions(true);
        if let Some(script) = overlay.initialization_script {
            page = page.initialization_script(script);
        }
        let scheme = overlay.internal_scheme;
        page.on_navigation(move |url| {
            if navigation_allowed(scheme.as_deref(), url) {
                return true;
            }
            open_external_https(url);
            false
        });
        page.on_new_window(open_external_https);
        listen(&page, &messages);
        Ok(Self {
            page: ShellPage::open(page, parent.logical(overlay.bounds)),
            messages,
            _origin: None,
        })
    }

    /// Shows or hides the surface without destroying its page state.
    pub(crate) fn set_visible(&self, visible: bool) -> Result<(), String> {
        self.page.set_visible(visible);
        Ok(())
    }

    pub(crate) fn take_messages(&self) -> Vec<String> {
        self.messages
            .lock()
            .map(|mut queue| std::mem::take(&mut *queue))
            .unwrap_or_default()
    }

    /// Gives keyboard focus back to the application window. A page that was clicked keeps the
    /// keyboard until this is called, even when the pointer is used elsewhere afterwards.
    pub(crate) fn focus_parent(&self) -> Result<(), String> {
        self.page.page().release_focus();
        Ok(())
    }

    pub(crate) fn evaluate_script(&self, script: &str) -> Result<(), String> {
        self.page.page().eval(script);
        Ok(())
    }

    /// Makes a page opened with [`Self::open`] cover the whole workbench again.
    pub(crate) fn set_bounds(&self, parent: &WebviewParent) -> Result<(), String> {
        self.page.set_rect(parent.logical(parent.whole()));
        Ok(())
    }

    /// Moves an overlay to `bounds`, physical pixels of the workbench as `[x, y, width, height]`.
    pub(crate) fn set_overlay_bounds(
        &self,
        parent: &WebviewParent,
        bounds: [f64; 4],
    ) -> Result<(), String> {
        self.page.set_rect(parent.logical(bounds));
        Ok(())
    }

    /// Reports, once, a page the shell could not show.
    pub(crate) fn pump(&self) {
        self.page.report_error();
    }
}

fn is_loopback_http(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host_port.split(':').next().unwrap_or("");
    host.eq_ignore_ascii_case("127.0.0.1") || host.eq_ignore_ascii_case("localhost")
}

pub(crate) fn open_external_https(target: &str) {
    let Some(target) = external_https_url(target) else {
        return;
    };
    #[cfg(windows)]
    let mut command = {
        let mut command = std::process::Command::new("explorer.exe");
        command.arg(&target);
        command
    };
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(&target);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(&target);
        command
    };
    let _ = command.spawn();
}

fn external_https_url(target: &str) -> Option<String> {
    let url = reqwest::Url::parse(target).ok()?;
    (url.scheme() == "https" && url.host_str().is_some()).then(|| url.to_string())
}

/// Runs in every frame for error diagnostics, and in the top-level page for the `acquireVsCodeApi` shim.
const PAGE_SCRIPT: &str = concat!(
        "(()=>{",
        "let q=Promise.resolve();const send=m=>{if(window.ipc)return window.ipc.postMessage(m);q=q.then(()=>fetch('/__graphite_ipc',{method:'POST',body:String(m),keepalive:true}).catch(()=>{}))};",
        "if(window!==window.top)return;",
        "window.__graphiteSend=send;",
        // Failures of the page itself, reported to the error log: script errors, rejected
        // promises, blocked resources and policy violations.
        "const d=m=>send('__graphite_diag:'+String(m).slice(0,300));",
        "addEventListener('error',e=>{const t=e.target;",
        "d(t&&t!==window&&(t.src||t.href)?'could not load '+(t.src||t.href):",
        "'script error: '+e.message+' ('+e.lineno+':'+e.colno+')')},true);",
        "addEventListener('unhandledrejection',e=>d('unhandled rejection: '+(e.reason&&e.reason.message||e.reason)));",
        "document.addEventListener('securitypolicyviolation',e=>d('policy blocked '+e.violatedDirective+': '+e.blockedURI));",
        "addEventListener('message',e=>{if(e.data&&typeof e.data==='object'&&typeof e.data.__graphite_diag==='string')d(e.data.__graphite_diag)});",
        "let state;",
        // Binary data in messages, in both directions, travels as the extension host expects:
        // the JSON text holds references into a list of buffers, sent as base64.
        "const K=[null,Int8Array,Uint8Array,Uint8ClampedArray,Int16Array,Uint16Array,Int32Array,",
        "Uint32Array,Float32Array,Float64Array,BigInt64Array,BigUint64Array];",
        "const R='$$vscode_array_buffer_reference$$';",
        "const enc=u=>{let s='';for(let i=0;i<u.length;i+=32768)",
        "s+=String.fromCharCode.apply(null,u.subarray(i,i+32768));return btoa(s)};",
        "const dec=t=>{const s=atob(t),u=new Uint8Array(s.length);",
        "for(let i=0;i<s.length;i++)u[i]=s.charCodeAt(i);return u.buffer};",
        "const pack=m=>{const bufs=[];const add=b=>{let i=bufs.indexOf(b);",
        "if(i<0){i=bufs.length;bufs.push(b)}return i};",
        "const text=JSON.stringify(m,(k,v)=>{",
        "if(v instanceof ArrayBuffer)return{[R]:true,index:add(v)};",
        "if(ArrayBuffer.isView(v)){const t=K.indexOf(v.constructor);",
        "if(t>0)return{[R]:true,index:add(v.buffer),view:{type:t,byteLength:v.byteLength,byteOffset:v.byteOffset}}}",
        "return v});",
        "return bufs.length?'__graphite_bin:'+JSON.stringify({message:text,buffers:bufs.map(b=>enc(new Uint8Array(b)))}):text};",
        "window.__graphiteDeliver=(text,list)=>{const ab=list.map(dec);",
        "const msg=JSON.parse(text,(k,v)=>{if(v&&typeof v==='object'&&v[R]){const a=ab[v.index];",
        "if(!v.view)return a;const C=K[v.view.type];",
        "return new C(a,v.view.byteOffset,v.view.byteLength/C.BYTES_PER_ELEMENT)}return v});",
        "window.postMessage(msg,'*')};",
        "window.acquireVsCodeApi=()=>({postMessage:m=>send(pack(m)),",
        "getState:()=>state,setState:s=>(state=s)});",
        "})();"
    );

fn enforce_csp(html: &str) -> String {
    enforce_csp_with(html, true)
}

fn enforce_csp_with(html: &str, enable_scripts: bool) -> String {
    let csp = if enable_scripts {
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data: file:; media-src data: file:; style-src 'unsafe-inline' file:; script-src 'unsafe-inline' file:; font-src data: file:; connect-src 'none'; object-src 'none'; frame-src 'none'; base-uri file:\">"
    } else {
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data: file:; media-src data: file:; style-src 'unsafe-inline' file:; script-src 'none'; font-src data: file:; connect-src 'none'; object-src 'none'; frame-src 'none'; base-uri file:\">"
    };
    inject_head(html, &format!("{csp}<script>{PAGE_SCRIPT}</script>"))
}

/// Inserts `head` at the start of the document's `<head>`, creating the document when needed.
fn inject_head(html: &str, head: &str) -> String {
    if let Some(index) = html.to_ascii_lowercase().find("<head>") {
        let split = index + "<head>".len();
        format!("{}{}{}", &html[..split], head, &html[split..])
    } else {
        format!("<html><head>{head}</head><body>{html}</body></html>")
    }
}

/// Like [`enforce_csp_with`], for pages served from their own origin: local resources are
/// same-origin (`'self'`) instead of `file:`.
fn enforce_view_csp(html: &str, enable_scripts: bool, kind: webview_theme::Kind) -> String {
    let scripts = if enable_scripts {
        "'unsafe-inline' 'self'"
    } else {
        "'none'"
    };
    let frames = if enable_scripts {
        "http://127.0.0.1:* http://localhost:*"
    } else {
        "'none'"
    };
    let csp = format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data: 'self'; media-src data: 'self'; style-src 'unsafe-inline' 'self'; script-src {scripts}; font-src data: 'self'; connect-src 'self'; object-src 'none'; frame-src {frames}; base-uri 'self'\">"
    );
    inject_head(
        &webview_theme::themed_body(html, kind),
        &format!("{csp}{}", webview_theme::style_element(kind)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforced_policy_is_added_even_when_extension_supplies_its_own_html() {
        let html = enforce_csp("<html><head><title>ok</title></head><body>x</body></html>");
        assert!(html.contains("default-src 'none'"));
        assert!(html.contains("connect-src 'none'"));
        assert!(html.contains("<title>ok</title>"));
    }

    #[test]
    fn large_page_messages_are_delivered_in_order_instead_of_being_dropped() {
        // Messages that carry file contents or images are far larger than 64 KiB; losing one
        // breaks protocols that number their messages.
        let sink = Mutex::new(Vec::new());
        let big = "x".repeat(300 * 1024);
        queue_page_message(&sink, "first");
        queue_page_message(&sink, &big);
        queue_page_message(&sink, "last");
        let queue = sink.lock().unwrap();
        assert_eq!(queue.len(), 3);
        assert_eq!(queue[0], "first");
        assert_eq!(queue[1].len(), big.len());
        assert_eq!(queue[2], "last");
        // The limit still leaves room for the largest payload extensions use (45 MiB).
        const { assert!(MAX_PAGE_MESSAGE >= 45 * 1024 * 1024) };
    }

    #[test]
    fn page_diagnostics_are_recognized_and_kept_from_the_extension() {
        assert!(!record_page_diagnostic("{\"type\":\"ready\"}"));
        assert!(record_page_diagnostic("__graphite_diag:script error: boom"));
        assert!(enforce_csp("<p>x</p>").contains("securitypolicyviolation"));
    }

    #[test]
    fn view_pages_use_their_own_origin_and_get_the_shim_outside_the_page_policy() {
        let page = enforce_view_csp(
            "<html><head></head><body>x</body></html>",
            true,
            webview_theme::Kind::Dark,
        );
        assert!(page.contains("script-src 'unsafe-inline' 'self'"));
        assert!(page.contains("style-src 'unsafe-inline' 'self'"));
        assert!(!page.contains("file:"));
        // The theme variables and the body class that pages style themselves with.
        assert!(page.contains("--vscode-editor-foreground:"));
        assert!(page.contains("class=\"vscode-dark\""));
        // The shim is injected by the engine; an inline copy would be blocked by page nonces.
        assert!(!page.contains("acquireVsCodeApi"));
        assert!(PAGE_SCRIPT.contains("acquireVsCodeApi"));
        assert!(
            enforce_view_csp("<p>x</p>", false, webview_theme::Kind::Dark)
                .contains("script-src 'none'")
        );
    }

    #[test]
    fn the_loaded_signal_matches_what_the_host_listens_for() {
        assert!(LOADED_SIGNAL.contains(PAGE_LOADED));
        assert!(
            !TRAFFIC_PROBE.contains("innerHTML"),
            "the probe must not send page content"
        );
        assert!(
            !PAGE_SCRIPT.contains(PAGE_LOADED),
            "only extension overlays send it"
        );
    }

    #[test]
    fn scripts_are_blocked_unless_the_view_enables_them() {
        let html = "<html><head></head><body></body></html>";
        assert!(enforce_csp_with(html, false).contains("script-src 'none'"));
        assert!(!enforce_csp_with(html, false).contains("script-src 'unsafe-inline'"));
        assert!(enforce_csp_with(html, true).contains("script-src 'unsafe-inline'"));
        assert!(enforce_csp_with("<p>x</p>", false).contains("script-src 'none'"));
    }

    #[test]
    fn readme_external_navigation_only_accepts_https() {
        assert_eq!(
            external_https_url("https://github.com/owner/repo"),
            Some("https://github.com/owner/repo".into())
        );
        assert!(external_https_url("http://github.com/owner/repo").is_none());
        assert!(external_https_url("javascript:alert(1)").is_none());
    }

    #[test]
    fn view_csp_allows_loopback_frames_only_when_scripts_are_enabled() {
        let with_scripts = enforce_view_csp("<p>x</p>", true, webview_theme::Kind::Dark);
        assert!(with_scripts.contains("frame-src http://127.0.0.1:* http://localhost:*"));

        let without_scripts = enforce_view_csp("<p>x</p>", false, webview_theme::Kind::Dark);
        assert!(without_scripts.contains("frame-src 'none'"));
    }

    #[test]
    fn loopback_http_navigation_matches_only_local_http_hosts() {
        assert!(is_loopback_http("http://127.0.0.1:56435/index.html?x=1"));
        assert!(is_loopback_http("http://localhost:3000/"));
        assert!(!is_loopback_http("http://127.0.0.1.evil.com/"));
        assert!(!is_loopback_http("https://127.0.0.1:56435/"));
        assert!(!is_loopback_http("http://example.com/"));
    }

    #[test]
    fn pages_navigate_only_within_their_own_origin() {
        assert!(navigation_allowed(None, "about:blank"));
        assert!(!navigation_allowed(None, "https://example.com/"));
        assert!(navigation_allowed(
            Some(""),
            "http://127.0.0.1:4000/index.html"
        ));
        assert!(!navigation_allowed(Some(""), "https://example.com/"));
        assert!(!navigation_allowed(Some(""), "file:///etc/passwd"));
    }

    #[test]
    fn shell_bounds_are_converted_to_logical_pixels() {
        let parent = WebviewParent {
            scale: 2.0,
            size: (1200.0, 800.0),
        };
        let rect = parent.logical([100.0, 40.0, 600.0, 300.0]);
        assert_eq!(
            rect,
            ChromeRect {
                x: 50.0,
                y: 20.0,
                width: 300.0,
                height: 150.0
            }
        );
    }

    #[test]
    fn initialization_scripts_skip_nested_iframes() {
        assert!(PAGE_SCRIPT.contains("window!==window.top"));
        assert!(LOADED_SIGNAL.contains("window!==window.top"));
        assert!(TRAFFIC_PROBE.contains("window!==window.top"));
    }
}
