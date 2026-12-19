use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::Duration;
use ureq::ResponseExt;
use url::Url;

pub const READYSTATE_UNINITIALIZED: i32 = 0;
pub const READYSTATE_LOADING: i32 = 1;
pub const READYSTATE_LOADED: i32 = 2;
pub const READYSTATE_INTERACTIVE: i32 = 3;
pub const READYSTATE_COMPLETE: i32 = 4;

pub const CSC_UPDATECOMMANDS: i32 = -1;
pub const CSC_NAVIGATEFORWARD: i32 = 1;
pub const CSC_NAVIGATEBACK: i32 = 2;

pub const NAV_NO_HISTORY: i64 = 2;

const MAX_HTML_BYTES: u64 = 8 * 1024 * 1024;
const MAX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;
const MAX_IMAGES_PER_PAGE: usize = 16;
const MAX_IMAGE_DIM: u32 = 1280;
const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) WolfBasic/0.5 (+https://wolfbasic.com)";

pub fn is_webbrowser_control(control_type: &str) -> bool {
    matches!(
        control_type.to_ascii_lowercase().as_str(),
        "shdocvwctl.webbrowser" | "shdocvw.webbrowser" | "vb.webbrowser" | "webbrowser"
    )
}

#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone)]
pub enum ImageSlot {
    Pending,
    Ready(Arc<DecodedImage>),
    Failed,
}

#[derive(Debug, Clone, Default)]
pub struct InlineStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub small: bool,
    pub link_href: Option<String>,
}

#[derive(Debug, Clone)]
pub struct InlineSpan {
    pub text: String,
    pub style: InlineStyle,
}

#[derive(Debug, Clone)]
pub enum FormFieldKind {
    TextInput { password: bool, placeholder: String },
    TextArea { rows: usize },
    Checkbox,
    Select { options: Vec<(String, String)> },
    SubmitButton { label: String },
    ResetButton { label: String },
}

#[derive(Debug, Clone)]
pub struct DomFormField {
    pub name: String,
    pub id: String,
    pub kind: FormFieldKind,
    pub value: String,
    pub default_value: String,
    pub checked: bool,
    pub default_checked: bool,
    pub hidden: bool,
}

#[derive(Debug, Clone)]
pub struct DomForm {
    pub id: String,
    pub name: String,
    pub action: String,
    pub method: String,
    pub fields: Vec<DomFormField>,
}

#[derive(Debug, Clone)]
pub struct DomLink {
    pub href: String,
    pub text: String,
    pub id: String,
}

#[derive(Debug, Clone)]
pub struct DomImage {
    pub src: String,
    pub alt: String,
    pub id: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct DomElementSnapshot {
    pub id: String,
    pub tag_name: String,
    pub inner_text: String,
    pub inner_html: String,
    pub attrs: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub enum DocBlock {
    Heading {
        level: u8,
        spans: Vec<InlineSpan>,
        id: Option<String>,
    },
    Paragraph {
        spans: Vec<InlineSpan>,
        id: Option<String>,
    },
    ListItem {
        depth: u8,
        ordered_num: Option<usize>,
        spans: Vec<InlineSpan>,
    },
    CodeBlock {
        code: String,
    },
    BlockQuote {
        spans: Vec<InlineSpan>,
    },
    HorizontalRule,
    Image {
        src: String,
        alt: String,
        link_href: Option<String>,
        width_hint: Option<u32>,
        height_hint: Option<u32>,
    },
    Table {
        headers: Vec<Vec<InlineSpan>>,
        rows: Vec<Vec<Vec<InlineSpan>>>,
    },
    FormControl {
        form_idx: usize,
        field_idx: usize,
    },
}

#[derive(Debug, Clone, Default)]
pub struct ParsedDocument {
    pub url: String,
    pub base_url: String,
    pub title: String,
    pub domain: String,
    pub cookie: String,
    pub raw_html: String,
    pub body_inner_html: String,
    pub body_inner_text: String,
    pub blocks: Vec<DocBlock>,
    pub links: Vec<DomLink>,
    pub images: Vec<DomImage>,
    pub forms: Vec<DomForm>,
    pub element_order: Vec<String>,
    pub elements_by_id: HashMap<String, DomElementSnapshot>,
}

#[derive(Debug, Clone)]
pub enum WebBrowserEvent {
    DownloadBegin,
    ProgressChange {
        progress: i32,
        progress_max: i32,
    },
    StatusTextChange(String),
    NavigateComplete2 {
        url: String,
    },
    TitleChange(String),
    CommandStateChange {
        command: i32,
        enable: bool,
    },
    DownloadComplete,
    DocumentComplete {
        url: String,
    },
    NavigateError {
        url: String,
        status_code: i32,
        description: String,
    },
}

enum BrowserAsyncMsg {
    Progress {
        nav_seq: u64,
        progress: i32,
        progress_max: i32,
        status_text: String,
    },
    Completed {
        nav_seq: u64,
        final_url: String,
        status_code: i32,
        doc: Box<ParsedDocument>,
        record_history: bool,
    },
    Failed {
        nav_seq: u64,
        url: String,
        status_code: i32,
        error: String,
    },
    ImageLoaded {
        url: String,
        image: DecodedImage,
    },
    ImageFailed {
        url: String,
    },
}

#[derive(Debug, Clone)]
pub struct NavigationRequest {
    pub url: String,
    pub flags: i64,
    pub target_frame: String,
    pub post_data: Option<Vec<u8>>,
    pub headers: String,
    pub record_history: bool,
}

pub struct WebBrowserState {
    pub location_url: String,
    pub location_name: String,
    pub home_url: String,
    pub search_url: String,
    pub address_input: String,
    pub status_text: String,
    pub status_code: i32,
    pub busy: bool,
    pub ready_state: i32,
    pub progress: i32,
    pub progress_max: i32,
    pub offline: bool,
    pub silent: bool,
    pub address_bar: bool,
    pub status_bar: bool,
    pub error_message: Option<String>,
    pub document: ParsedDocument,
    pub images: HashMap<String, ImageSlot>,
    pub history: Vec<String>,
    pub history_pos: Option<usize>,
    pub scroll_to_top: bool,
    pub initial_nav_done: bool,
    write_buffer: String,
    nav_seq: u64,
    tx: mpsc::Sender<BrowserAsyncMsg>,
    rx: mpsc::Receiver<BrowserAsyncMsg>,
}

impl Default for WebBrowserState {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        let blank_doc = parse_html_document("", "about:blank");
        Self {
            location_url: "about:blank".to_string(),
            location_name: "Blank Page".to_string(),
            home_url: "https://wolfbasic.com/".to_string(),
            search_url: "https://duckduckgo.com/html/?q=".to_string(),
            address_input: String::new(),
            status_text: "Ready".to_string(),
            status_code: 200,
            busy: false,
            ready_state: READYSTATE_COMPLETE,
            progress: 0,
            progress_max: 100,
            offline: false,
            silent: false,
            address_bar: true,
            status_bar: true,
            error_message: None,
            document: blank_doc,
            images: HashMap::new(),
            history: Vec::new(),
            history_pos: None,
            scroll_to_top: false,
            initial_nav_done: false,
            write_buffer: String::new(),
            nav_seq: 0,
            tx,
            rx,
        }
    }
}

impl WebBrowserState {
    pub fn can_go_back(&self) -> bool {
        self.history_pos.is_some_and(|p| p > 0)
    }

    pub fn can_go_forward(&self) -> bool {
        self.history_pos
            .is_some_and(|p| p + 1 < self.history.len())
    }

    pub fn stop(&mut self) -> Vec<WebBrowserEvent> {
        if !self.busy {
            return Vec::new();
        }
        self.nav_seq = self.nav_seq.wrapping_add(1);
        self.busy = false;
        self.ready_state = READYSTATE_COMPLETE;
        self.progress = 0;
        self.status_text = "Stopped".to_string();
        vec![
            WebBrowserEvent::ProgressChange {
                progress: 0,
                progress_max: 0,
            },
            WebBrowserEvent::StatusTextChange("Stopped".to_string()),
            WebBrowserEvent::DownloadComplete,
        ]
    }

    pub fn document_open(&mut self) {
        self.write_buffer.clear();
    }

    pub fn document_write(&mut self, html_chunk: &str) -> Vec<WebBrowserEvent> {
        self.write_buffer.push_str(html_chunk);
        let html = self.write_buffer.clone();
        let base = if self.location_url.is_empty() {
            "about:blank".to_string()
        } else {
            self.location_url.clone()
        };
        self.load_html(&html, &base, false)
    }

    pub fn document_close(&mut self) -> Vec<WebBrowserEvent> {
        if self.write_buffer.is_empty() {
            return Vec::new();
        }
        let html = self.write_buffer.clone();
        let base = if self.location_url.is_empty() {
            "about:blank".to_string()
        } else {
            self.location_url.clone()
        };
        self.load_html(&html, &base, false)
    }

    pub fn load_html(
        &mut self,
        html: &str,
        base_url: &str,
        record_history: bool,
    ) -> Vec<WebBrowserEvent> {
        self.nav_seq = self.nav_seq.wrapping_add(1);
        self.busy = false;
        self.ready_state = READYSTATE_COMPLETE;
        self.error_message = None;
        self.status_code = 200;
        let clean_base = if base_url.trim().is_empty() {
            "about:blank".to_string()
        } else {
            base_url.trim().to_string()
        };
        let doc = parse_html_document(html, &clean_base);
        let title = if doc.title.is_empty() {
            clean_base.clone()
        } else {
            doc.title.clone()
        };
        self.location_url = clean_base.clone();
        self.address_input = clean_base.clone();
        self.location_name = title.clone();
        self.status_text = "Done".to_string();
        self.scroll_to_top = true;
        if record_history {
            self.push_history(&clean_base);
        }
        self.kickoff_page_images(&doc);
        self.document = doc;
        self.initial_nav_done = true;

        vec![
            WebBrowserEvent::NavigateComplete2 {
                url: clean_base.clone(),
            },
            WebBrowserEvent::TitleChange(title),
            WebBrowserEvent::CommandStateChange {
                command: CSC_NAVIGATEBACK,
                enable: self.can_go_back(),
            },
            WebBrowserEvent::CommandStateChange {
                command: CSC_NAVIGATEFORWARD,
                enable: self.can_go_forward(),
            },
            WebBrowserEvent::StatusTextChange("Done".to_string()),
            WebBrowserEvent::DocumentComplete { url: clean_base },
        ]
    }

    pub fn start_navigation(&mut self, mut req: NavigationRequest) -> Vec<WebBrowserEvent> {
        req.url = normalize_target_url(&req.url);
        self.initial_nav_done = true;
        self.write_buffer.clear();

        if self.offline && (req.url.starts_with("http://") || req.url.starts_with("https://")) {
            let msg = "WebBrowser is set to Offline mode.".to_string();
            if !self.silent {
                self.error_message = Some(msg.clone());
            }
            self.status_code = 0;
            self.status_text = msg.clone();
            return vec![
                WebBrowserEvent::StatusTextChange(msg.clone()),
                WebBrowserEvent::NavigateError {
                    url: req.url,
                    status_code: 0,
                    description: msg,
                },
            ];
        }

        // Immediate schemes: about:*, data:*
        if req.url.eq_ignore_ascii_case("about:blank") {
            let record = req.record_history && (req.flags & NAV_NO_HISTORY == 0);
            return self.load_html("", "about:blank", record);
        }
        if req.url.eq_ignore_ascii_case("about:wolfbasic") {
            let record = req.record_history && (req.flags & NAV_NO_HISTORY == 0);
            return self.load_html(ABOUT_WOLFBASIC_HTML, "about:wolfbasic", record);
        }
        if let Some(html) = decode_data_html_url(&req.url) {
            let record = req.record_history && (req.flags & NAV_NO_HISTORY == 0);
            return self.load_html(&html, &req.url, record);
        }

        // Fragment-only navigation within the current document
        if let Some(cur_no_frag) = strip_fragment(&self.location_url)
            && let Some(new_no_frag) = strip_fragment(&req.url)
            && cur_no_frag == new_no_frag
            && req.url.contains('#')
            && !self.document.raw_html.is_empty()
            && req.post_data.is_none()
        {
            self.location_url = req.url.clone();
            self.address_input = req.url.clone();
            if req.record_history && (req.flags & NAV_NO_HISTORY == 0) {
                self.push_history(&req.url);
            }
            return vec![
                WebBrowserEvent::NavigateComplete2 {
                    url: req.url.clone(),
                },
                WebBrowserEvent::CommandStateChange {
                    command: CSC_NAVIGATEBACK,
                    enable: self.can_go_back(),
                },
                WebBrowserEvent::CommandStateChange {
                    command: CSC_NAVIGATEFORWARD,
                    enable: self.can_go_forward(),
                },
                WebBrowserEvent::DocumentComplete { url: req.url },
            ];
        }

        self.nav_seq = self.nav_seq.wrapping_add(1);
        let nav_seq = self.nav_seq;
        self.busy = true;
        self.ready_state = READYSTATE_LOADING;
        self.progress = 15;
        self.progress_max = 100;
        self.error_message = None;
        self.address_input = req.url.clone();
        let connecting = format!("Connecting to {}...", req.url);
        self.status_text = connecting.clone();

        let record_history = req.record_history && (req.flags & NAV_NO_HISTORY == 0);
        let tx = self.tx.clone();
        let target_url = req.url.clone();
        let post_data = req.post_data;
        let headers_raw = req.headers;

        std::thread::spawn(move || {
            run_navigation_worker(
                tx,
                nav_seq,
                target_url,
                post_data,
                headers_raw,
                record_history,
            );
        });

        vec![
            WebBrowserEvent::DownloadBegin,
            WebBrowserEvent::StatusTextChange(connecting),
            WebBrowserEvent::ProgressChange {
                progress: 15,
                progress_max: 100,
            },
        ]
    }

    pub fn prepare_back_url(&mut self) -> Option<String> {
        let pos = self.history_pos?;
        if pos == 0 {
            return None;
        }
        let new_pos = pos - 1;
        self.history_pos = Some(new_pos);
        self.history.get(new_pos).cloned()
    }

    pub fn prepare_forward_url(&mut self) -> Option<String> {
        let pos = self.history_pos?;
        if pos + 1 >= self.history.len() {
            return None;
        }
        let new_pos = pos + 1;
        self.history_pos = Some(new_pos);
        self.history.get(new_pos).cloned()
    }

    pub fn build_form_submission(
        &self,
        form_idx: usize,
        submit_field_idx: Option<usize>,
    ) -> Option<NavigationRequest> {
        let form = self.document.forms.get(form_idx)?;
        let base = if self.document.base_url.is_empty() {
            &self.location_url
        } else {
            &self.document.base_url
        };
        let raw_action = if form.action.trim().is_empty() {
            self.location_url.clone()
        } else {
            resolve_relative_url(base, &form.action)
        };

        let mut pairs: Vec<(String, String)> = Vec::new();
        for (idx, field) in form.fields.iter().enumerate() {
            if field.name.trim().is_empty() {
                continue;
            }
            match &field.kind {
                FormFieldKind::Checkbox => {
                    if field.checked {
                        let val = if field.value.is_empty() {
                            "on".to_string()
                        } else {
                            field.value.clone()
                        };
                        pairs.push((field.name.clone(), val));
                    }
                }
                FormFieldKind::SubmitButton { label } => {
                    if submit_field_idx == Some(idx) {
                        let val = if field.value.is_empty() {
                            label.clone()
                        } else {
                            field.value.clone()
                        };
                        pairs.push((field.name.clone(), val));
                    }
                }
                FormFieldKind::ResetButton { .. } => {}
                _ => {
                    pairs.push((field.name.clone(), field.value.clone()));
                }
            }
        }

        let encoded = encode_urlencoded(&pairs);
        if form.method.eq_ignore_ascii_case("POST") {
            Some(NavigationRequest {
                url: raw_action,
                flags: 0,
                target_frame: String::new(),
                post_data: Some(encoded.into_bytes()),
                headers: "Content-Type: application/x-www-form-urlencoded".to_string(),
                record_history: true,
            })
        } else {
            let target = if let Ok(mut parsed) = Url::parse(&raw_action) {
                parsed.set_query(if encoded.is_empty() {
                    None
                } else {
                    Some(&encoded)
                });
                parsed.to_string()
            } else if encoded.is_empty() {
                raw_action
            } else if raw_action.contains('?') {
                format!("{raw_action}&{encoded}")
            } else {
                format!("{raw_action}?{encoded}")
            };
            Some(NavigationRequest {
                url: target,
                flags: 0,
                target_frame: String::new(),
                post_data: None,
                headers: String::new(),
                record_history: true,
            })
        }
    }

    pub fn reset_form(&mut self, form_idx: usize) {
        if let Some(form) = self.document.forms.get_mut(form_idx) {
            for f in &mut form.fields {
                f.value = f.default_value.clone();
                f.checked = f.default_checked;
            }
        }
    }

    pub fn poll(&mut self) -> Vec<WebBrowserEvent> {
        let mut events = Vec::new();
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BrowserAsyncMsg::Progress {
                    nav_seq,
                    progress,
                    progress_max,
                    status_text,
                } => {
                    if nav_seq != self.nav_seq {
                        continue;
                    }
                    self.ready_state = READYSTATE_INTERACTIVE;
                    self.progress = progress;
                    self.progress_max = progress_max;
                    self.status_text = status_text.clone();
                    events.push(WebBrowserEvent::StatusTextChange(status_text));
                    events.push(WebBrowserEvent::ProgressChange {
                        progress,
                        progress_max,
                    });
                }
                BrowserAsyncMsg::Completed {
                    nav_seq,
                    final_url,
                    status_code,
                    doc,
                    record_history,
                } => {
                    if nav_seq != self.nav_seq {
                        continue;
                    }
                    self.busy = false;
                    self.ready_state = READYSTATE_COMPLETE;
                    self.progress = 100;
                    self.progress_max = 100;
                    self.status_code = status_code;
                    self.location_url = final_url.clone();
                    self.address_input = final_url.clone();
                    let title = if doc.title.is_empty() {
                        final_url.clone()
                    } else {
                        doc.title.clone()
                    };
                    self.location_name = title.clone();
                    let done_status = if status_code >= 400 {
                        format!("Loaded {final_url} (HTTP {status_code})")
                    } else {
                        format!("Done ({final_url})")
                    };
                    self.status_text = done_status.clone();
                    self.error_message = None;
                    self.scroll_to_top = true;

                    if record_history {
                        self.push_history(&final_url);
                    }
                    self.kickoff_page_images(&doc);
                    self.document = *doc;

                    events.push(WebBrowserEvent::ProgressChange {
                        progress: 100,
                        progress_max: 100,
                    });
                    events.push(WebBrowserEvent::NavigateComplete2 {
                        url: final_url.clone(),
                    });
                    events.push(WebBrowserEvent::TitleChange(title));
                    events.push(WebBrowserEvent::CommandStateChange {
                        command: CSC_NAVIGATEBACK,
                        enable: self.can_go_back(),
                    });
                    events.push(WebBrowserEvent::CommandStateChange {
                        command: CSC_NAVIGATEFORWARD,
                        enable: self.can_go_forward(),
                    });
                    events.push(WebBrowserEvent::StatusTextChange(done_status));
                    events.push(WebBrowserEvent::DownloadComplete);
                    events.push(WebBrowserEvent::DocumentComplete { url: final_url });
                    events.push(WebBrowserEvent::ProgressChange {
                        progress: 0,
                        progress_max: 0,
                    });
                }
                BrowserAsyncMsg::Failed {
                    nav_seq,
                    url,
                    status_code,
                    error,
                } => {
                    if nav_seq != self.nav_seq {
                        continue;
                    }
                    self.busy = false;
                    self.ready_state = READYSTATE_COMPLETE;
                    self.progress = 0;
                    self.status_code = status_code;
                    self.location_url = url.clone();
                    self.address_input = url.clone();
                    let status = format!("Navigation failed: {error}");
                    self.status_text = status.clone();
                    if !self.silent {
                        self.error_message = Some(error.clone());
                    }
                    events.push(WebBrowserEvent::StatusTextChange(status));
                    events.push(WebBrowserEvent::DownloadComplete);
                    events.push(WebBrowserEvent::NavigateError {
                        url,
                        status_code,
                        description: error,
                    });
                }
                BrowserAsyncMsg::ImageLoaded { url, image } => {
                    self.images.insert(url, ImageSlot::Ready(Arc::new(image)));
                }
                BrowserAsyncMsg::ImageFailed { url } => {
                    self.images.insert(url, ImageSlot::Failed);
                }
            }
        }
        events
    }

    fn push_history(&mut self, url: &str) {
        if let Some(pos) = self.history_pos {
            if self.history.get(pos).is_some_and(|cur| cur == url) {
                return;
            }
            self.history.truncate(pos + 1);
        } else {
            self.history.clear();
        }
        self.history.push(url.to_string());
        self.history_pos = Some(self.history.len() - 1);
    }

    fn kickoff_page_images(&mut self, doc: &ParsedDocument) {
        let mut started = 0usize;
        for img in &doc.images {
            if started >= MAX_IMAGES_PER_PAGE {
                break;
            }
            let src = img.src.trim();
            if src.is_empty() || self.images.contains_key(src) {
                continue;
            }
            if !(src.starts_with("http://")
                || src.starts_with("https://")
                || src.starts_with("file://"))
            {
                continue;
            }
            self.images.insert(src.to_string(), ImageSlot::Pending);
            let url = src.to_string();
            let tx = self.tx.clone();
            started += 1;
            std::thread::spawn(move || {
                match fetch_and_decode_image(&url) {
                    Some(decoded) => {
                        let _ = tx.send(BrowserAsyncMsg::ImageLoaded {
                            url,
                            image: decoded,
                        });
                    }
                    None => {
                        let _ = tx.send(BrowserAsyncMsg::ImageFailed { url });
                    }
                }
            });
        }
    }
}

pub fn normalize_target_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "about:blank".to_string();
    }
    let low = trimmed.to_ascii_lowercase();
    if low.starts_with("http://")
        || low.starts_with("https://")
        || low.starts_with("file://")
        || low.starts_with("about:")
        || low.starts_with("data:")
    {
        return trimmed.to_string();
    }
    if let Some(rest) = trimmed.strip_prefix("//") {
        return format!("https://{rest}");
    }
    let path_candidate = Path::new(trimmed);
    if path_candidate.exists()
        && let Ok(abs) = path_candidate.canonicalize()
        && let Ok(file_url) = Url::from_file_path(abs)
    {
        return file_url.to_string();
    }
    format!("https://{trimmed}")
}

pub fn resolve_relative_url(base_url: &str, href: &str) -> String {
    let trimmed = href.trim();
    if trimmed.is_empty() {
        return base_url.to_string();
    }
    let low = trimmed.to_ascii_lowercase();
    if low.starts_with("http://")
        || low.starts_with("https://")
        || low.starts_with("file://")
        || low.starts_with("about:")
        || low.starts_with("data:")
        || low.starts_with("mailto:")
        || low.starts_with("javascript:")
    {
        return trimmed.to_string();
    }
    if let Ok(base) = Url::parse(base_url)
        && let Ok(joined) = base.join(trimmed)
    {
        return joined.to_string();
    }
    normalize_target_url(trimmed)
}

fn strip_fragment(u: &str) -> Option<&str> {
    Some(u.split('#').next().unwrap_or(u))
}

fn decode_data_html_url(u: &str) -> Option<String> {
    let rest = u.strip_prefix("data:")?;
    let (meta, payload) = rest.split_once(',')?;
    let meta_low = meta.to_ascii_lowercase();
    if !meta_low.is_empty()
        && !meta_low.starts_with("text/html")
        && !meta_low.starts_with("text/plain")
    {
        return None;
    }
    Some(percent_decode_str(payload))
}

fn percent_decode_str(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h1), Some(h2)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((h1 << 4) | h2);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn encode_urlencoded(pairs: &[(String, String)]) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        ser.append_pair(k, v);
    }
    ser.finish()
}

fn build_http_agent() -> ureq::Agent {
    let cfg = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(25)))
        .http_status_as_error(false)
        .max_redirects(8)
        .build();
    cfg.into()
}

fn parse_extra_headers(raw: &str) -> Vec<(String, String)> {
    raw.lines()
        .filter_map(|line| {
            let (k, v) = line.split_once(':')?;
            let kt = k.trim();
            let vt = v.trim();
            if kt.is_empty() {
                None
            } else {
                Some((kt.to_string(), vt.to_string()))
            }
        })
        .collect()
}

fn run_navigation_worker(
    tx: mpsc::Sender<BrowserAsyncMsg>,
    nav_seq: u64,
    target_url: String,
    post_data: Option<Vec<u8>>,
    headers_raw: String,
    record_history: bool,
) {
    if target_url.starts_with("file://") {
        let path_res = Url::parse(&target_url)
            .ok()
            .and_then(|u| u.to_file_path().ok());
        let Some(file_path) = path_res else {
            let _ = tx.send(BrowserAsyncMsg::Failed {
                nav_seq,
                url: target_url,
                status_code: 400,
                error: "Invalid file:// URL path".to_string(),
            });
            return;
        };
        match std::fs::read(&file_path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes).to_string();
                let is_plain = file_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| {
                        matches!(
                            e.to_ascii_lowercase().as_str(),
                            "txt" | "bas" | "frm" | "cls" | "vbp" | "json" | "md" | "rs" | "toml"
                        )
                    });
                let html = if is_plain {
                    wrap_plain_text_as_html(&file_path.display().to_string(), &text)
                } else {
                    text
                };
                let doc = parse_html_document(&html, &target_url);
                let _ = tx.send(BrowserAsyncMsg::Completed {
                    nav_seq,
                    final_url: target_url,
                    status_code: 200,
                    doc: Box::new(doc),
                    record_history,
                });
            }
            Err(e) => {
                let _ = tx.send(BrowserAsyncMsg::Failed {
                    nav_seq,
                    url: target_url,
                    status_code: 404,
                    error: format!("Could not read local file: {e}"),
                });
            }
        }
        return;
    }

    let agent = build_http_agent();
    let extra_headers = parse_extra_headers(&headers_raw);
    let _ = tx.send(BrowserAsyncMsg::Progress {
        nav_seq,
        progress: 45,
        progress_max: 100,
        status_text: format!("Waiting for {target_url}..."),
    });

    let resp_result = if let Some(body_bytes) = post_data {
        let mut req = agent
            .post(&target_url)
            .header("User-Agent", USER_AGENT)
            .header(
                "Accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,text/plain;q=0.8,*/*;q=0.7",
            );
        for (k, v) in &extra_headers {
            req = req.header(k, v);
        }
        req.send(&body_bytes[..])
    } else {
        let mut req = agent
            .get(&target_url)
            .header("User-Agent", USER_AGENT)
            .header(
                "Accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,text/plain;q=0.8,*/*;q=0.7",
            );
        for (k, v) in &extra_headers {
            req = req.header(k, v);
        }
        req.call()
    };

    match resp_result {
        Ok(mut resp) => {
            let status_code = resp.status().as_u16() as i32;
            let final_url = resp.get_uri().to_string();
            let final_url = if final_url.is_empty() {
                target_url.clone()
            } else {
                final_url
            };
            let content_type = resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_ascii_lowercase();

            let _ = tx.send(BrowserAsyncMsg::Progress {
                nav_seq,
                progress: 75,
                progress_max: 100,
                status_text: format!("Downloading {final_url}..."),
            });

            let mut body_bytes = Vec::new();
            if let Err(e) = resp
                .body_mut()
                .as_reader()
                .take(MAX_HTML_BYTES)
                .read_to_end(&mut body_bytes)
            {
                let _ = tx.send(BrowserAsyncMsg::Failed {
                    nav_seq,
                    url: final_url,
                    status_code,
                    error: format!("Error reading response body: {e}"),
                });
                return;
            }

            let body_text = String::from_utf8_lossy(&body_bytes).to_string();
            let html = if content_type.contains("application/json")
                || (content_type.contains("text/plain")
                    && !body_text.trim_start().starts_with('<'))
            {
                let formatted = if content_type.contains("json")
                    && let Ok(val) = serde_json::from_str::<serde_json::Value>(&body_text)
                    && let Ok(pretty) = serde_json::to_string_pretty(&val)
                {
                    pretty
                } else {
                    body_text
                };
                wrap_plain_text_as_html(&final_url, &formatted)
            } else {
                body_text
            };

            let doc = parse_html_document(&html, &final_url);
            let _ = tx.send(BrowserAsyncMsg::Completed {
                nav_seq,
                final_url,
                status_code,
                doc: Box::new(doc),
                record_history,
            });
        }
        Err(e) => {
            let _ = tx.send(BrowserAsyncMsg::Failed {
                nav_seq,
                url: target_url,
                status_code: 0,
                error: e.to_string(),
            });
        }
    }
}

fn fetch_and_decode_image(url: &str) -> Option<DecodedImage> {
    let bytes = if url.starts_with("file://") {
        let path = Url::parse(url).ok()?.to_file_path().ok()?;
        let meta = std::fs::metadata(&path).ok()?;
        if meta.len() > MAX_IMAGE_BYTES {
            return None;
        }
        std::fs::read(&path).ok()?
    } else {
        let agent = build_http_agent();
        let mut resp = agent
            .get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "image/webp,image/png,image/jpeg,image/gif,*/*;q=0.8")
            .call()
            .ok()?;
        if resp.status().as_u16() >= 400 {
            return None;
        }
        let mut buf = Vec::new();
        resp.body_mut()
            .as_reader()
            .take(MAX_IMAGE_BYTES)
            .read_to_end(&mut buf)
            .ok()?;
        buf
    };

    let dyn_img = image::load_from_memory(&bytes).ok()?;
    let scaled = if dyn_img.width() > MAX_IMAGE_DIM || dyn_img.height() > MAX_IMAGE_DIM {
        dyn_img.thumbnail(MAX_IMAGE_DIM, MAX_IMAGE_DIM)
    } else {
        dyn_img
    };
    let rgba = scaled.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    Some(DecodedImage {
        width,
        height,
        rgba: rgba.into_raw(),
    })
}

fn wrap_plain_text_as_html(title: &str, text: &str) -> String {
    let escaped_title = escape_html(title);
    let escaped_body = escape_html(text);
    format!(
        "<!DOCTYPE html><html><head><title>{escaped_title}</title></head><body><pre>{escaped_body}</pre></body></html>"
    )
}

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

const ABOUT_WOLFBASIC_HTML: &str = r#"<!DOCTYPE html>
<html>
<head><title>Wolf Basic WebBrowser</title></head>
<body>
  <h1>Wolf Basic Internet Browser</h1>
  <p>Pure-Rust <code>SHDocVwCtl.WebBrowser</code> engine with HTTPS/TLS 1.3, HTML5 layout, inline images, tables, forms, and full VB6 event compatibility.</p>
  <hr>
  <h2>Quick Links</h2>
  <ul>
    <li><a href="https://wolfbasic.com/">Wolf Basic Official Website (wolfbasic.com)</a></li>
    <li><a href="https://wolfbasic.com/features/">VB6 Compatibility &amp; Features</a></li>
    <li><a href="https://wolfbasic.com/examples/">Sample Applications</a></li>
    <li><a href="https://wolfstack.org/">WolfStack Infrastructure Platform</a></li>
    <li><a href="https://example.com/">IANA Example Domain (example.com)</a></li>
  </ul>
</body>
</html>"#;

// ─── HTML5 Tokenizer & Semantic Document Builder ────────────────────────────

#[derive(Debug)]
enum HtmlToken {
    StartTag {
        name: String,
        attrs: Vec<(String, String)>,
        self_closing: bool,
    },
    EndTag {
        name: String,
    },
    Text(String),
}

fn tokenize_html(html: &str) -> Vec<HtmlToken> {
    let mut tokens = Vec::new();
    let bytes = html.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut raw_text_tag: Option<&'static str> = None;

    while i < len {
        if let Some(raw_tag) = raw_text_tag {
            // Scan until matching </script>, </style>, </textarea>, or </title>
            let start = i;
            let needle = format!("</{raw_tag}");
            let mut found_end = None;
            while i < len {
                if bytes[i] == b'<'
                    && i + needle.len() <= len
                    && html[i..i + needle.len()].eq_ignore_ascii_case(&needle)
                    && bytes
                        .get(i + needle.len())
                        .is_none_or(|&b| b == b'>' || b.is_ascii_whitespace() || b == b'/')
                {
                    found_end = Some(i);
                    break;
                }
                i += 1;
            }
            let text_end = found_end.unwrap_or(len);
            if text_end > start {
                tokens.push(HtmlToken::Text(decode_html_entities(&html[start..text_end])));
            }
            raw_text_tag = None;
            if found_end.is_none() {
                break;
            }
            continue;
        }

        if bytes[i] == b'<' {
            if html[i..].starts_with("<!--") {
                if let Some(rel) = html[i + 4..].find("-->") {
                    i += 4 + rel + 3;
                } else {
                    break;
                }
                continue;
            }
            if html[i..].starts_with("<![CDATA[") {
                if let Some(rel) = html[i + 9..].find("]]>") {
                    let cdata = &html[i + 9..i + 9 + rel];
                    tokens.push(HtmlToken::Text(cdata.to_string()));
                    i += 9 + rel + 3;
                } else {
                    break;
                }
                continue;
            }
            if i + 1 < len && (bytes[i + 1] == b'!' || bytes[i + 1] == b'?') {
                if let Some(rel) = html[i + 2..].find('>') {
                    i += 2 + rel + 1;
                } else {
                    break;
                }
                continue;
            }
            if i + 1 < len && bytes[i + 1] == b'/' {
                i += 2;
                let name_start = i;
                while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                let name = html[name_start..i].to_ascii_lowercase();
                while i < len && bytes[i] != b'>' {
                    i += 1;
                }
                if i < len {
                    i += 1;
                }
                if !name.is_empty() {
                    tokens.push(HtmlToken::EndTag { name });
                }
                continue;
            }
            if i + 1 < len && bytes[i + 1].is_ascii_alphabetic() {
                i += 1;
                let name_start = i;
                while i < len
                    && !bytes[i].is_ascii_whitespace()
                    && bytes[i] != b'>'
                    && bytes[i] != b'/'
                {
                    i += 1;
                }
                let name = html[name_start..i].to_ascii_lowercase();
                let (attrs, self_closing, next_i) = parse_tag_attributes(html, i);
                i = next_i;
                let is_void = is_void_html_element(&name) || self_closing;
                if !is_void {
                    raw_text_tag = match name.as_str() {
                        "script" => Some("script"),
                        "style" => Some("style"),
                        "textarea" => Some("textarea"),
                        "title" => Some("title"),
                        _ => None,
                    };
                }
                tokens.push(HtmlToken::StartTag {
                    name,
                    attrs,
                    self_closing: is_void,
                });
                continue;
            }
        }

        let start = i;
        i += 1;
        while i < len && bytes[i] != b'<' {
            i += 1;
        }
        tokens.push(HtmlToken::Text(decode_html_entities(&html[start..i])));
    }

    tokens
}

fn parse_tag_attributes(html: &str, mut i: usize) -> (Vec<(String, String)>, bool, usize) {
    let bytes = html.as_bytes();
    let len = bytes.len();
    let mut attrs = Vec::new();
    let mut self_closing = false;

    while i < len {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len {
            break;
        }
        if bytes[i] == b'>' {
            i += 1;
            break;
        }
        if bytes[i] == b'/' {
            self_closing = true;
            i += 1;
            if i < len && bytes[i] == b'>' {
                i += 1;
                break;
            }
            continue;
        }

        let key_start = i;
        while i < len
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'>'
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let key = html[key_start..i].to_ascii_lowercase();
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut val = String::new();
        if i < len && bytes[i] == b'=' {
            i += 1;
            while i < len && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < len && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let vstart = i;
                while i < len && bytes[i] != quote {
                    i += 1;
                }
                val = decode_html_entities(&html[vstart..i]);
                if i < len {
                    i += 1;
                }
            } else {
                let vstart = i;
                while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                val = decode_html_entities(&html[vstart..i]);
            }
        }
        if !key.is_empty() {
            attrs.push((key, val));
        }
    }

    (attrs, self_closing, i)
}

fn is_void_html_element(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

pub fn decode_html_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '&' {
            let mut end = i + 1;
            while end < chars.len()
                && end - i <= 12
                && chars[end] != ';'
                && !chars[end].is_whitespace()
                && chars[end] != '&'
            {
                end += 1;
            }
            if end < chars.len() && chars[end] == ';' && end > i + 1 {
                let ent: String = chars[i + 1..end].iter().collect();
                if let Some(decoded) = resolve_html_entity(&ent) {
                    out.push_str(&decoded);
                    i = end + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn resolve_html_entity(ent: &str) -> Option<String> {
    if let Some(hex) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
        let code = u32::from_str_radix(hex, 16).ok()?;
        return char::from_u32(code).map(|c| c.to_string());
    }
    if let Some(dec) = ent.strip_prefix('#') {
        let code = dec.parse::<u32>().ok()?;
        return char::from_u32(code).map(|c| c.to_string());
    }
    let s = match ent {
        "amp" | "AMP" => "&",
        "lt" | "LT" => "<",
        "gt" | "GT" => ">",
        "quot" | "QUOT" => "\"",
        "apos" | "#39" => "'",
        "nbsp" | "NBSP" => " ",
        "ndash" => "\u{2013}",
        "mdash" => "\u{2014}",
        "hellip" => "\u{2026}",
        "bull" => "\u{2022}",
        "middot" => "\u{00B7}",
        "copy" | "COPY" => "\u{00A9}",
        "reg" | "REG" => "\u{00AE}",
        "trade" => "\u{2122}",
        "rarr" => "\u{2192}",
        "larr" => "\u{2190}",
        "uarr" => "\u{2191}",
        "darr" => "\u{2193}",
        "rsquo" | "lsquo" => "'",
        "ldquo" | "rdquo" => "\"",
        "laquo" => "\u{00AB}",
        "raquo" => "\u{00BB}",
        "pound" => "\u{00A3}",
        "euro" => "\u{20AC}",
        "yen" => "\u{00A5}",
        "cent" => "\u{00A2}",
        "times" => "\u{00D7}",
        "divide" => "\u{00F7}",
        "plusmn" => "\u{00B1}",
        "deg" => "\u{00B0}",
        "check" | "checkmark" => "\u{2713}",
        _ => return None,
    };
    Some(s.to_string())
}

#[derive(Clone)]
enum ListFrame {
    Unordered,
    Ordered(usize),
}

struct TableBuilder {
    in_header: bool,
    headers: Vec<Vec<InlineSpan>>,
    rows: Vec<Vec<Vec<InlineSpan>>>,
    current_row: Vec<Vec<InlineSpan>>,
    current_cell: Vec<InlineSpan>,
    in_cell: bool,
}

struct SelectBuilder {
    name: String,
    id: String,
    options: Vec<(String, String)>,
    selected_value: Option<String>,
    current_opt_val: Option<String>,
    current_opt_selected: bool,
    current_opt_text: String,
}

struct ButtonBuilder {
    name: String,
    id: String,
    btn_type: String,
    value: String,
    label_buf: String,
}

struct OpenIdTracker {
    id: String,
    tag_name: String,
    attrs: HashMap<String, String>,
    text_buf: String,
}

pub fn parse_html_document(html: &str, page_url: &str) -> ParsedDocument {
    let tokens = tokenize_html(html);
    let mut base_url = page_url.to_string();
    for tok in &tokens {
        if let HtmlToken::StartTag { name, attrs, .. } = tok
            && name == "base"
            && let Some(href) = attr_val(attrs, "href")
            && !href.trim().is_empty()
        {
            base_url = resolve_relative_url(page_url, href);
            break;
        }
    }

    let domain = Url::parse(page_url)
        .ok()
        .and_then(|u| u.host_str().map(|s| s.to_string()))
        .unwrap_or_default();

    let mut doc = ParsedDocument {
        url: page_url.to_string(),
        base_url: base_url.clone(),
        title: String::new(),
        domain,
        cookie: String::new(),
        raw_html: html.to_string(),
        body_inner_html: extract_body_inner_html(html),
        body_inner_text: String::new(),
        blocks: Vec::new(),
        links: Vec::new(),
        images: Vec::new(),
        forms: Vec::new(),
        element_order: Vec::new(),
        elements_by_id: HashMap::new(),
    };

    let mut skip_depth: usize = 0;
    let mut in_title = false;
    let mut in_pre = 0usize;
    let mut pre_buf = String::new();
    let mut heading_level: Option<u8> = None;
    let mut blockquote_depth = 0usize;
    let mut list_stack: Vec<ListFrame> = Vec::new();
    let mut current_li_num: Option<usize> = None;
    let mut in_li = false;

    let mut bold_depth = 0usize;
    let mut italic_depth = 0usize;
    let mut underline_depth = 0usize;
    let mut strike_depth = 0usize;
    let mut code_depth = 0usize;
    let mut small_depth = 0usize;
    let mut link_stack: Vec<(String, String, String)> = Vec::new(); // (href, id, accumulated_text)

    let mut cur_spans: Vec<InlineSpan> = Vec::new();
    let mut cur_block_id: Option<String> = None;
    let mut plain_text_lines: Vec<String> = Vec::new();

    let mut active_form_idx: Option<usize> = None;
    let mut select_builder: Option<SelectBuilder> = None;
    let mut textarea_target: Option<(usize, usize)> = None;
    let mut button_builder: Option<ButtonBuilder> = None;
    let mut table_builder: Option<TableBuilder> = None;
    let mut open_ids: Vec<OpenIdTracker> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    let ensure_form = |forms: &mut Vec<DomForm>, active: &mut Option<usize>, base: &str| -> usize {
        if let Some(idx) = *active {
            idx
        } else {
            forms.push(DomForm {
                id: String::new(),
                name: String::new(),
                action: base.to_string(),
                method: "GET".to_string(),
                fields: Vec::new(),
            });
            let idx = forms.len() - 1;
            *active = Some(idx);
            idx
        }
    };

    let flush_inline_block = |spans: &mut Vec<InlineSpan>,
                              block_id: &mut Option<String>,
                              heading: Option<u8>,
                              in_bq: usize,
                              in_li_flag: &mut bool,
                              li_num: &mut Option<usize>,
                              list_len: usize,
                              blocks: &mut Vec<DocBlock>,
                              plain_lines: &mut Vec<String>| {
        trim_inline_spans(spans);
        if spans.is_empty() {
            *block_id = None;
            return;
        }
        let line_txt: String = spans.iter().map(|s| s.text.as_str()).collect();
        if !line_txt.trim().is_empty() {
            plain_lines.push(line_txt.trim().to_string());
        }
        let taken = std::mem::take(spans);
        let bid = block_id.take();
        if let Some(lvl) = heading {
            blocks.push(DocBlock::Heading {
                level: lvl,
                spans: taken,
                id: bid,
            });
        } else if *in_li_flag {
            blocks.push(DocBlock::ListItem {
                depth: list_len.saturating_sub(1) as u8,
                ordered_num: li_num.take(),
                spans: taken,
            });
            *in_li_flag = false;
        } else if in_bq > 0 {
            blocks.push(DocBlock::BlockQuote { spans: taken });
        } else {
            blocks.push(DocBlock::Paragraph {
                spans: taken,
                id: bid,
            });
        }
    };

    for tok in tokens {
        match tok {
            HtmlToken::StartTag {
                name,
                attrs,
                self_closing,
            } => {
                if skip_depth > 0 {
                    if !self_closing {
                        skip_depth += 1;
                    }
                    continue;
                }

                if matches!(
                    name.as_str(),
                    "head" | "script" | "style" | "noscript" | "svg" | "template"
                ) {
                    if name == "head" {
                        // Do not increment skip_depth for <head> so we still extract <title>!
                    } else {
                        if !self_closing {
                            skip_depth = 1;
                        }
                        continue;
                    }
                }

                // Track elements with id="..."
                if let Some(el_id) = attr_val(&attrs, "id")
                    && !el_id.trim().is_empty()
                {
                    let clean_id = el_id.trim().to_string();
                    let attr_map: HashMap<String, String> = attrs.iter().cloned().collect();
                    if self_closing {
                        if seen_ids.insert(clean_id.clone()) {
                            doc.element_order.push(clean_id.clone());
                        }
                        doc.elements_by_id.insert(
                            clean_id.to_ascii_lowercase(),
                            DomElementSnapshot {
                                id: clean_id,
                                tag_name: name.to_ascii_uppercase(),
                                inner_text: attr_val(&attrs, "value")
                                    .or_else(|| attr_val(&attrs, "alt"))
                                    .unwrap_or("")
                                    .to_string(),
                                inner_html: String::new(),
                                attrs: attr_map,
                            },
                        );
                    } else {
                        open_ids.push(OpenIdTracker {
                            id: clean_id,
                            tag_name: name.to_ascii_uppercase(),
                            attrs: attr_map,
                            text_buf: String::new(),
                        });
                    }
                }

                match name.as_str() {
                    "title" => {
                        if !self_closing {
                            in_title = true;
                        }
                    }
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        cur_block_id = attr_val(&attrs, "id").map(|s| s.to_string());
                        heading_level = name[1..].parse::<u8>().ok();
                    }
                    "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "nav"
                    | "aside" | "dt" | "dd" | "figcaption" => {
                        if table_builder.is_none() {
                            flush_inline_block(
                                &mut cur_spans,
                                &mut cur_block_id,
                                heading_level,
                                blockquote_depth,
                                &mut in_li,
                                &mut current_li_num,
                                list_stack.len(),
                                &mut doc.blocks,
                                &mut plain_text_lines,
                            );
                            if cur_block_id.is_none() {
                                cur_block_id = attr_val(&attrs, "id").map(|s| s.to_string());
                            }
                        }
                    }
                    "blockquote" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        if !self_closing {
                            blockquote_depth += 1;
                        }
                    }
                    "pre" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        if !self_closing {
                            in_pre += 1;
                            pre_buf.clear();
                        }
                    }
                    "hr" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        doc.blocks.push(DocBlock::HorizontalRule);
                    }
                    "br" => {
                        let style = InlineStyle {
                            bold: bold_depth > 0,
                            italic: italic_depth > 0,
                            underline: underline_depth > 0,
                            strikethrough: strike_depth > 0,
                            code: code_depth > 0,
                            small: small_depth > 0,
                            link_href: link_stack.last().map(|(h, _, _)| h.clone()),
                        };
                        if let Some(ref mut tb) = table_builder
                            && tb.in_cell
                        {
                            tb.current_cell.push(InlineSpan {
                                text: "\n".to_string(),
                                style,
                            });
                        } else if in_pre > 0 {
                            pre_buf.push('\n');
                        } else {
                            cur_spans.push(InlineSpan {
                                text: "\n".to_string(),
                                style,
                            });
                        }
                    }
                    "ul" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        if !self_closing {
                            list_stack.push(ListFrame::Unordered);
                        }
                    }
                    "ol" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        if !self_closing {
                            let start_num = attr_val(&attrs, "start")
                                .and_then(|s| s.parse::<usize>().ok())
                                .unwrap_or(1);
                            list_stack.push(ListFrame::Ordered(start_num));
                        }
                    }
                    "li" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        in_li = true;
                        current_li_num = match list_stack.last_mut() {
                            Some(ListFrame::Ordered(n)) => {
                                let cur = *n;
                                *n += 1;
                                Some(cur)
                            }
                            _ => None,
                        };
                    }
                    "b" | "strong" => {
                        if !self_closing {
                            bold_depth += 1;
                        }
                    }
                    "i" | "em" => {
                        if !self_closing {
                            italic_depth += 1;
                        }
                    }
                    "u" | "ins" => {
                        if !self_closing {
                            underline_depth += 1;
                        }
                    }
                    "s" | "strike" | "del" => {
                        if !self_closing {
                            strike_depth += 1;
                        }
                    }
                    "code" | "kbd" | "samp" | "tt" => {
                        if !self_closing && in_pre == 0 {
                            code_depth += 1;
                        }
                    }
                    "small" | "sub" | "sup" => {
                        if !self_closing {
                            small_depth += 1;
                        }
                    }
                    "a" => {
                        if !self_closing {
                            let raw_href = attr_val(&attrs, "href").unwrap_or("");
                            let resolved = if raw_href.trim().is_empty() {
                                String::new()
                            } else {
                                resolve_relative_url(&base_url, raw_href)
                            };
                            let id = attr_val(&attrs, "id").unwrap_or("").to_string();
                            link_stack.push((resolved, id, String::new()));
                        }
                    }
                    "img" => {
                        let raw_src = attr_val(&attrs, "src").unwrap_or("").trim();
                        let alt = attr_val(&attrs, "alt").unwrap_or("").trim().to_string();
                        let id = attr_val(&attrs, "id").unwrap_or("").to_string();
                        let width = attr_val(&attrs, "width").and_then(parse_px_dim);
                        let height = attr_val(&attrs, "height").and_then(parse_px_dim);
                        if !raw_src.is_empty() {
                            let resolved_src = resolve_relative_url(&base_url, raw_src);
                            doc.images.push(DomImage {
                                src: resolved_src.clone(),
                                alt: alt.clone(),
                                id,
                                width,
                                height,
                            });
                            if table_builder.is_none() {
                                flush_inline_block(
                                    &mut cur_spans,
                                    &mut cur_block_id,
                                    heading_level,
                                    blockquote_depth,
                                    &mut in_li,
                                    &mut current_li_num,
                                    list_stack.len(),
                                    &mut doc.blocks,
                                    &mut plain_text_lines,
                                );
                                doc.blocks.push(DocBlock::Image {
                                    src: resolved_src,
                                    alt,
                                    link_href: link_stack
                                        .last()
                                        .map(|(h, _, _)| h.clone())
                                        .filter(|h| !h.is_empty()),
                                    width_hint: width,
                                    height_hint: height,
                                });
                            } else if !alt.is_empty()
                                && let Some(ref mut tb) = table_builder
                                && tb.in_cell
                            {
                                tb.current_cell.push(InlineSpan {
                                    text: format!("[{alt}]"),
                                    style: InlineStyle::default(),
                                });
                            }
                        }
                    }
                    "table" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        if table_builder.is_none() && !self_closing {
                            table_builder = Some(TableBuilder {
                                in_header: false,
                                headers: Vec::new(),
                                rows: Vec::new(),
                                current_row: Vec::new(),
                                current_cell: Vec::new(),
                                in_cell: false,
                            });
                        }
                    }
                    "thead" => {
                        if let Some(ref mut tb) = table_builder {
                            tb.in_header = true;
                        }
                    }
                    "tbody" | "tfoot" => {
                        if let Some(ref mut tb) = table_builder {
                            tb.in_header = false;
                        }
                    }
                    "tr" => {
                        if let Some(ref mut tb) = table_builder {
                            tb.current_row.clear();
                            tb.in_cell = false;
                        }
                    }
                    "th" => {
                        if let Some(ref mut tb) = table_builder {
                            tb.current_cell.clear();
                            tb.in_cell = true;
                            tb.in_header = true;
                        }
                    }
                    "td" => {
                        if let Some(ref mut tb) = table_builder {
                            tb.current_cell.clear();
                            tb.in_cell = true;
                        }
                    }
                    "form" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        let action_raw = attr_val(&attrs, "action").unwrap_or("");
                        let action = if action_raw.trim().is_empty() {
                            base_url.clone()
                        } else {
                            resolve_relative_url(&base_url, action_raw)
                        };
                        let method = attr_val(&attrs, "method")
                            .unwrap_or("GET")
                            .trim()
                            .to_ascii_uppercase();
                        doc.forms.push(DomForm {
                            id: attr_val(&attrs, "id").unwrap_or("").to_string(),
                            name: attr_val(&attrs, "name").unwrap_or("").to_string(),
                            action,
                            method,
                            fields: Vec::new(),
                        });
                        if !self_closing {
                            active_form_idx = Some(doc.forms.len() - 1);
                        }
                    }
                    "input" => {
                        let fidx = ensure_form(&mut doc.forms, &mut active_form_idx, &base_url);
                        let input_type = attr_val(&attrs, "type")
                            .unwrap_or("text")
                            .trim()
                            .to_ascii_lowercase();
                        let fname = attr_val(&attrs, "name")
                            .or_else(|| attr_val(&attrs, "id"))
                            .unwrap_or("")
                            .to_string();
                        let fid = attr_val(&attrs, "id").unwrap_or("").to_string();
                        let val = attr_val(&attrs, "value").unwrap_or("").to_string();
                        let placeholder = attr_val(&attrs, "placeholder").unwrap_or("").to_string();
                        let checked = attrs.iter().any(|(k, _)| k == "checked");

                        let (kind, hidden) = match input_type.as_str() {
                            "hidden" => (
                                FormFieldKind::TextInput {
                                    password: false,
                                    placeholder: String::new(),
                                },
                                true,
                            ),
                            "password" => (
                                FormFieldKind::TextInput {
                                    password: true,
                                    placeholder,
                                },
                                false,
                            ),
                            "checkbox" | "radio" => (FormFieldKind::Checkbox, false),
                            "submit" | "image" => (
                                FormFieldKind::SubmitButton {
                                    label: if val.is_empty() {
                                        "Submit".to_string()
                                    } else {
                                        val.clone()
                                    },
                                },
                                false,
                            ),
                            "reset" => (
                                FormFieldKind::ResetButton {
                                    label: if val.is_empty() {
                                        "Reset".to_string()
                                    } else {
                                        val.clone()
                                    },
                                },
                                false,
                            ),
                            "button" => (
                                FormFieldKind::SubmitButton {
                                    label: if val.is_empty() {
                                        "Button".to_string()
                                    } else {
                                        val.clone()
                                    },
                                },
                                false,
                            ),
                            _ => (
                                FormFieldKind::TextInput {
                                    password: false,
                                    placeholder,
                                },
                                false,
                            ),
                        };

                        doc.forms[fidx].fields.push(DomFormField {
                            name: fname,
                            id: fid,
                            kind,
                            value: val.clone(),
                            default_value: val,
                            checked,
                            default_checked: checked,
                            hidden,
                        });
                        let field_idx = doc.forms[fidx].fields.len() - 1;
                        if !hidden && table_builder.is_none() {
                            flush_inline_block(
                                &mut cur_spans,
                                &mut cur_block_id,
                                heading_level,
                                blockquote_depth,
                                &mut in_li,
                                &mut current_li_num,
                                list_stack.len(),
                                &mut doc.blocks,
                                &mut plain_text_lines,
                            );
                            doc.blocks.push(DocBlock::FormControl {
                                form_idx: fidx,
                                field_idx,
                            });
                        }
                    }
                    "textarea" => {
                        if !self_closing {
                            let fidx = ensure_form(&mut doc.forms, &mut active_form_idx, &base_url);
                            let rows = attr_val(&attrs, "rows")
                                .and_then(|r| r.parse::<usize>().ok())
                                .unwrap_or(3)
                                .clamp(2, 12);
                            doc.forms[fidx].fields.push(DomFormField {
                                name: attr_val(&attrs, "name")
                                    .or_else(|| attr_val(&attrs, "id"))
                                    .unwrap_or("")
                                    .to_string(),
                                id: attr_val(&attrs, "id").unwrap_or("").to_string(),
                                kind: FormFieldKind::TextArea { rows },
                                value: String::new(),
                                default_value: String::new(),
                                checked: false,
                                default_checked: false,
                                hidden: false,
                            });
                            let field_idx = doc.forms[fidx].fields.len() - 1;
                            textarea_target = Some((fidx, field_idx));
                            if table_builder.is_none() {
                                flush_inline_block(
                                    &mut cur_spans,
                                    &mut cur_block_id,
                                    heading_level,
                                    blockquote_depth,
                                    &mut in_li,
                                    &mut current_li_num,
                                    list_stack.len(),
                                    &mut doc.blocks,
                                    &mut plain_text_lines,
                                );
                                doc.blocks.push(DocBlock::FormControl {
                                    form_idx: fidx,
                                    field_idx,
                                });
                            }
                        }
                    }
                    "select" => {
                        if !self_closing {
                            select_builder = Some(SelectBuilder {
                                name: attr_val(&attrs, "name")
                                    .or_else(|| attr_val(&attrs, "id"))
                                    .unwrap_or("")
                                    .to_string(),
                                id: attr_val(&attrs, "id").unwrap_or("").to_string(),
                                options: Vec::new(),
                                selected_value: None,
                                current_opt_val: None,
                                current_opt_selected: false,
                                current_opt_text: String::new(),
                            });
                        }
                    }
                    "option" => {
                        if let Some(ref mut sb) = select_builder {
                            if sb.current_opt_val.is_some() || !sb.current_opt_text.is_empty() {
                                finalize_select_option(sb);
                            }
                            sb.current_opt_val = attr_val(&attrs, "value").map(|s| s.to_string());
                            sb.current_opt_selected = attrs.iter().any(|(k, _)| k == "selected");
                            sb.current_opt_text.clear();
                        }
                    }
                    "button" if !self_closing => {
                        button_builder = Some(ButtonBuilder {
                            name: attr_val(&attrs, "name").unwrap_or("").to_string(),
                            id: attr_val(&attrs, "id").unwrap_or("").to_string(),
                            btn_type: attr_val(&attrs, "type")
                                .unwrap_or("submit")
                                .to_ascii_lowercase(),
                            value: attr_val(&attrs, "value").unwrap_or("").to_string(),
                            label_buf: String::new(),
                        });
                    }
                    _ => {}
                }
            }
            HtmlToken::EndTag { name } => {
                if skip_depth > 0 {
                    skip_depth -= 1;
                    continue;
                }

                // Finalize matching open_ids tracker if closing its tag
                if let Some(pos) = open_ids
                    .iter()
                    .rposition(|o| o.tag_name.eq_ignore_ascii_case(&name))
                {
                    let finished = open_ids.remove(pos);
                    let clean_text = collapse_whitespace(&finished.text_buf).trim().to_string();
                    if seen_ids.insert(finished.id.clone()) {
                        doc.element_order.push(finished.id.clone());
                    }
                    doc.elements_by_id.insert(
                        finished.id.to_ascii_lowercase(),
                        DomElementSnapshot {
                            id: finished.id,
                            tag_name: finished.tag_name,
                            inner_text: clean_text.clone(),
                            inner_html: clean_text,
                            attrs: finished.attrs,
                        },
                    );
                }

                match name.as_str() {
                    "title" => {
                        in_title = false;
                        doc.title = collapse_whitespace(&doc.title).trim().to_string();
                    }
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        heading_level = None;
                    }
                    "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "nav"
                    | "aside" | "dt" | "dd" | "figcaption" => {
                        if table_builder.is_none() {
                            flush_inline_block(
                                &mut cur_spans,
                                &mut cur_block_id,
                                heading_level,
                                blockquote_depth,
                                &mut in_li,
                                &mut current_li_num,
                                list_stack.len(),
                                &mut doc.blocks,
                                &mut plain_text_lines,
                            );
                        }
                    }
                    "blockquote" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        blockquote_depth = blockquote_depth.saturating_sub(1);
                    }
                    "pre" => {
                        if in_pre > 0 {
                            in_pre -= 1;
                            if in_pre == 0 {
                                let code = pre_buf.trim_matches('\n').to_string();
                                if !code.is_empty() {
                                    plain_text_lines.push(code.clone());
                                    doc.blocks.push(DocBlock::CodeBlock { code });
                                }
                                pre_buf.clear();
                            }
                        }
                    }
                    "ul" | "ol" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        list_stack.pop();
                    }
                    "li" => {
                        flush_inline_block(
                            &mut cur_spans,
                            &mut cur_block_id,
                            heading_level,
                            blockquote_depth,
                            &mut in_li,
                            &mut current_li_num,
                            list_stack.len(),
                            &mut doc.blocks,
                            &mut plain_text_lines,
                        );
                        in_li = false;
                    }
                    "b" | "strong" => bold_depth = bold_depth.saturating_sub(1),
                    "i" | "em" => italic_depth = italic_depth.saturating_sub(1),
                    "u" | "ins" => underline_depth = underline_depth.saturating_sub(1),
                    "s" | "strike" | "del" => strike_depth = strike_depth.saturating_sub(1),
                    "code" | "kbd" | "samp" | "tt" => code_depth = code_depth.saturating_sub(1),
                    "small" | "sub" | "sup" => small_depth = small_depth.saturating_sub(1),
                    "a" => {
                        if let Some((href, id, txt)) = link_stack.pop()
                            && !href.is_empty()
                        {
                            doc.links.push(DomLink {
                                href,
                                text: collapse_whitespace(&txt).trim().to_string(),
                                id,
                            });
                        }
                    }
                    "th" | "td" => {
                        if let Some(ref mut tb) = table_builder
                            && tb.in_cell
                        {
                            let mut cell = std::mem::take(&mut tb.current_cell);
                            trim_inline_spans(&mut cell);
                            tb.current_row.push(cell);
                            tb.in_cell = false;
                        }
                    }
                    "tr" => {
                        if let Some(ref mut tb) = table_builder
                            && !tb.current_row.is_empty()
                        {
                            let row = std::mem::take(&mut tb.current_row);
                            let row_txt: Vec<String> = row
                                .iter()
                                .map(|c| {
                                    c.iter()
                                        .map(|s| s.text.as_str())
                                        .collect::<String>()
                                        .trim()
                                        .to_string()
                                })
                                .collect();
                            if !row_txt.iter().all(|s| s.is_empty()) {
                                plain_text_lines.push(row_txt.join("\t"));
                            }
                            if tb.in_header && tb.headers.is_empty() {
                                tb.headers = row;
                            } else {
                                tb.rows.push(row);
                            }
                            tb.in_header = false;
                        }
                    }
                    "table" => {
                        if let Some(tb) = table_builder.take()
                            && (!tb.headers.is_empty() || !tb.rows.is_empty())
                        {
                            doc.blocks.push(DocBlock::Table {
                                headers: tb.headers,
                                rows: tb.rows,
                            });
                        }
                    }
                    "form" => {
                        active_form_idx = None;
                    }
                    "textarea" => {
                        if let Some((fidx, fld_idx)) = textarea_target.take()
                            && let Some(form) = doc.forms.get_mut(fidx)
                            && let Some(field) = form.fields.get_mut(fld_idx)
                        {
                            field.default_value = field.value.clone();
                        }
                    }
                    "option" => {
                        if let Some(ref mut sb) = select_builder {
                            finalize_select_option(sb);
                        }
                    }
                    "select" => {
                        if let Some(mut sb) = select_builder.take() {
                            if sb.current_opt_val.is_some() || !sb.current_opt_text.is_empty() {
                                finalize_select_option(&mut sb);
                            }
                            let fidx = ensure_form(&mut doc.forms, &mut active_form_idx, &base_url);
                            let initial_val = sb
                                .selected_value
                                .or_else(|| sb.options.first().map(|(v, _)| v.clone()))
                                .unwrap_or_default();
                            doc.forms[fidx].fields.push(DomFormField {
                                name: sb.name,
                                id: sb.id,
                                kind: FormFieldKind::Select {
                                    options: sb.options,
                                },
                                value: initial_val.clone(),
                                default_value: initial_val,
                                checked: false,
                                default_checked: false,
                                hidden: false,
                            });
                            let field_idx = doc.forms[fidx].fields.len() - 1;
                            if table_builder.is_none() {
                                flush_inline_block(
                                    &mut cur_spans,
                                    &mut cur_block_id,
                                    heading_level,
                                    blockquote_depth,
                                    &mut in_li,
                                    &mut current_li_num,
                                    list_stack.len(),
                                    &mut doc.blocks,
                                    &mut plain_text_lines,
                                );
                                doc.blocks.push(DocBlock::FormControl {
                                    form_idx: fidx,
                                    field_idx,
                                });
                            }
                        }
                    }
                    "button" => {
                        if let Some(bb) = button_builder.take() {
                            let fidx = ensure_form(&mut doc.forms, &mut active_form_idx, &base_url);
                            let clean_lbl = collapse_whitespace(&bb.label_buf).trim().to_string();
                            let label = if clean_lbl.is_empty() {
                                "Submit".to_string()
                            } else {
                                clean_lbl
                            };
                            let kind = if bb.btn_type == "reset" {
                                FormFieldKind::ResetButton { label }
                            } else {
                                FormFieldKind::SubmitButton { label }
                            };
                            doc.forms[fidx].fields.push(DomFormField {
                                name: bb.name,
                                id: bb.id,
                                kind,
                                value: bb.value.clone(),
                                default_value: bb.value,
                                checked: false,
                                default_checked: false,
                                hidden: false,
                            });
                            let field_idx = doc.forms[fidx].fields.len() - 1;
                            if table_builder.is_none() {
                                flush_inline_block(
                                    &mut cur_spans,
                                    &mut cur_block_id,
                                    heading_level,
                                    blockquote_depth,
                                    &mut in_li,
                                    &mut current_li_num,
                                    list_stack.len(),
                                    &mut doc.blocks,
                                    &mut plain_text_lines,
                                );
                                doc.blocks.push(DocBlock::FormControl {
                                    form_idx: fidx,
                                    field_idx,
                                });
                            }
                        }
                    }
                    _ => {}
                }
            }
            HtmlToken::Text(txt) => {
                if skip_depth > 0 {
                    continue;
                }
                if in_title {
                    doc.title.push_str(&txt);
                    continue;
                }
                for tracker in &mut open_ids {
                    tracker.text_buf.push_str(&txt);
                }
                if let Some((fidx, fld_idx)) = textarea_target {
                    if let Some(form) = doc.forms.get_mut(fidx)
                        && let Some(field) = form.fields.get_mut(fld_idx)
                    {
                        field.value.push_str(&txt);
                    }
                    continue;
                }
                if let Some(ref mut sb) = select_builder {
                    sb.current_opt_text.push_str(&txt);
                    continue;
                }
                if let Some(ref mut bb) = button_builder {
                    bb.label_buf.push_str(&txt);
                    continue;
                }
                if in_pre > 0 {
                    pre_buf.push_str(&txt);
                    continue;
                }

                let collapsed = collapse_whitespace(&txt);
                if collapsed.is_empty() {
                    continue;
                }
                if let Some((_, _, ltxt)) = link_stack.last_mut() {
                    ltxt.push_str(&collapsed);
                }
                let style = InlineStyle {
                    bold: bold_depth > 0,
                    italic: italic_depth > 0,
                    underline: underline_depth > 0,
                    strikethrough: strike_depth > 0,
                    code: code_depth > 0,
                    small: small_depth > 0,
                    link_href: link_stack
                        .last()
                        .map(|(h, _, _)| h.clone())
                        .filter(|h| !h.is_empty()),
                };

                if let Some(ref mut tb) = table_builder {
                    if tb.in_cell {
                        push_merged_span(&mut tb.current_cell, collapsed, style);
                    }
                } else {
                    push_merged_span(&mut cur_spans, collapsed, style);
                }
            }
        }
    }

    flush_inline_block(
        &mut cur_spans,
        &mut cur_block_id,
        heading_level,
        blockquote_depth,
        &mut in_li,
        &mut current_li_num,
        list_stack.len(),
        &mut doc.blocks,
        &mut plain_text_lines,
    );
    doc.body_inner_text = plain_text_lines.join("\n");
    doc
}

fn finalize_select_option(sb: &mut SelectBuilder) {
    let label = collapse_whitespace(&sb.current_opt_text).trim().to_string();
    let val = sb
        .current_opt_val
        .take()
        .unwrap_or_else(|| label.clone());
    if !label.is_empty() || !val.is_empty() {
        if sb.current_opt_selected {
            sb.selected_value = Some(val.clone());
        }
        sb.options.push((val, if label.is_empty() { "(empty)".to_string() } else { label }));
    }
    sb.current_opt_selected = false;
    sb.current_opt_text.clear();
}

fn extract_body_inner_html(html: &str) -> String {
    let low = html.to_ascii_lowercase();
    if let Some(bstart) = low.find("<body")
        && let Some(rel_gt) = low[bstart..].find('>')
    {
        let content_start = bstart + rel_gt + 1;
        let content_end = low[content_start..]
            .rfind("</body>")
            .map(|r| content_start + r)
            .unwrap_or(html.len());
        return html[content_start..content_end].trim().to_string();
    }
    html.trim().to_string()
}

fn attr_val<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.as_str())
}

fn parse_px_dim(s: &str) -> Option<u32> {
    let trimmed = s.trim().trim_end_matches("px").trim();
    if trimmed.ends_with('%') {
        return None;
    }
    trimmed.parse::<f32>().ok().filter(|&v| v > 0.0).map(|v| v as u32)
}

fn collapse_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out
}

fn push_merged_span(spans: &mut Vec<InlineSpan>, text: String, style: InlineStyle) {
    if spans.is_empty() && text == " " {
        return;
    }
    if let Some(last) = spans.last_mut() {
        if last.text.ends_with(' ') && text.starts_with(' ') {
            let trimmed = text.trim_start_matches(' ');
            if trimmed.is_empty() {
                return;
            }
            if styles_eq(&last.style, &style) {
                last.text.push_str(trimmed);
            } else {
                spans.push(InlineSpan {
                    text: trimmed.to_string(),
                    style,
                });
            }
            return;
        }
        if styles_eq(&last.style, &style) {
            last.text.push_str(&text);
            return;
        }
    }
    spans.push(InlineSpan { text, style });
}

fn styles_eq(a: &InlineStyle, b: &InlineStyle) -> bool {
    a.bold == b.bold
        && a.italic == b.italic
        && a.underline == b.underline
        && a.strikethrough == b.strikethrough
        && a.code == b.code
        && a.small == b.small
        && a.link_href == b.link_href
}

fn trim_inline_spans(spans: &mut Vec<InlineSpan>) {
    if let Some(first) = spans.first_mut() {
        let trimmed = first.text.trim_start_matches(' ').to_string();
        first.text = trimmed;
    }
    if let Some(last) = spans.last_mut() {
        let trimmed = last.text.trim_end_matches(' ').to_string();
        last.text = trimmed;
    }
    spans.retain(|s| !s.text.is_empty());
}
