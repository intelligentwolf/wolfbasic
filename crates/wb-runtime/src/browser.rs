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
const MAX_CSS_BYTES: u64 = 512 * 1024;
const MAX_STYLESHEETS_PER_PAGE: usize = 6;
const MAX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;
const MAX_IMAGES_PER_PAGE: usize = 48;
const MAX_IMAGE_DIM: u32 = 1280;
const CSS_VIEWPORT_WIDTH: f32 = 1200.0;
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
    pub color: Option<[u8; 4]>,
    pub bg_color: Option<[u8; 4]>,
    pub border_color: Option<[u8; 4]>,
    pub button_padding: bool,
    pub no_underline: bool,
}

#[derive(Debug, Clone)]
pub struct InlineSpan {
    pub text: String,
    pub style: InlineStyle,
}

#[derive(Debug, Clone)]
pub struct PageVisualStyle {
    pub bg_color: [u8; 4],
    pub text_color: [u8; 4],
    pub link_color: [u8; 4],
    pub explicit_bg: bool,
}

impl Default for PageVisualStyle {
    fn default() -> Self {
        Self {
            bg_color: [255, 255, 255, 255],
            text_color: [26, 26, 26, 255],
            link_color: [9, 105, 218, 255],
            explicit_bg: false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct BoxStyle {
    pub bg_color: Option<[u8; 4]>,
    pub border_color: Option<[u8; 4]>,
    pub border_top_only: bool,
    pub border_bottom_only: bool,
    pub radius: f32,
    pub padding: f32,
    pub max_width: Option<f32>,
    pub center_text: bool,
}

impl BoxStyle {
    pub fn is_visual(&self) -> bool {
        self.bg_color.is_some()
            || self.border_color.is_some()
            || self.radius > 0.0
            || self.padding >= 6.0
    }
}

#[derive(Debug, Clone)]
pub enum NavItem {
    Span(InlineSpan),
    Image {
        src: String,
        alt: String,
        link_href: Option<String>,
        width_hint: Option<u32>,
        height_hint: Option<u32>,
    },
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
        spans: Vec<InlineSpan>,
        style: BoxStyle,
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
    Container {
        id: Option<String>,
        style: BoxStyle,
        children: Vec<DocBlock>,
    },
    Columns {
        id: Option<String>,
        col_weights: Vec<f32>,
        gap: f32,
        style: BoxStyle,
        columns: Vec<Vec<DocBlock>>,
    },
    NavBar {
        id: Option<String>,
        items: Vec<NavItem>,
        style: BoxStyle,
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
    pub page_style: PageVisualStyle,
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
    pub scroll_to_anchor: Option<String>,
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
            scroll_to_anchor: None,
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
        self.scroll_to_anchor = extract_url_fragment(&clean_base);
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
            self.scroll_to_anchor = extract_url_fragment(&req.url);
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
                    self.scroll_to_anchor = extract_url_fragment(&final_url);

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
            if src.starts_with("data:image/") {
                let slot = decode_data_image_url(src)
                    .map(|img| ImageSlot::Ready(Arc::new(img)))
                    .unwrap_or(ImageSlot::Failed);
                self.images.insert(src.to_string(), slot);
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

fn extract_url_fragment(u: &str) -> Option<String> {
    u.split_once('#')
        .map(|(_, f)| f.trim())
        .filter(|f| !f.is_empty())
        .map(percent_decode_str)
}

fn decode_data_image_url(u: &str) -> Option<DecodedImage> {
    let rest = u.strip_prefix("data:")?;
    let (meta, payload) = rest.split_once(',')?;
    let meta_low = meta.to_ascii_lowercase();
    if !meta_low.starts_with("image/") || meta_low.starts_with("image/svg") {
        return None;
    }
    let bytes = if meta_low.contains(";base64") {
        use base64::Engine as _;
        let cleaned: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
        base64::engine::general_purpose::STANDARD.decode(cleaned).ok()?
    } else {
        percent_decode_str(payload).into_bytes()
    };
    decode_image_bytes(&bytes)
}

fn decode_image_bytes(bytes: &[u8]) -> Option<DecodedImage> {
    let dyn_img = image::load_from_memory(bytes).ok()?;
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
                let external_css = if is_plain {
                    String::new()
                } else {
                    fetch_linked_stylesheets(&html, &target_url)
                };
                let doc = parse_html_document_with_css(&html, &target_url, &external_css);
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
            let content_encoding = resp
                .headers()
                .get("content-encoding")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_ascii_lowercase();

            let _ = tx.send(BrowserAsyncMsg::Progress {
                nav_seq,
                progress: 75,
                progress_max: 100,
                status_text: format!("Downloading {final_url}..."),
            });

            let mut raw_bytes = Vec::new();
            if let Err(e) = resp
                .body_mut()
                .as_reader()
                .take(MAX_HTML_BYTES)
                .read_to_end(&mut raw_bytes)
            {
                let _ = tx.send(BrowserAsyncMsg::Failed {
                    nav_seq,
                    url: final_url,
                    status_code,
                    error: format!("Error reading response body: {e}"),
                });
                return;
            }

            let body_bytes = decompress_http_body(&raw_bytes, &content_encoding);
            let body_text = decode_html_bytes(&body_bytes, &content_type);
            let is_plain = content_type.contains("application/json")
                || (content_type.contains("text/plain")
                    && !body_text.trim_start().starts_with('<'));
            let html = if is_plain {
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

            let external_css = if is_plain {
                String::new()
            } else {
                fetch_linked_stylesheets(&html, &final_url)
            };
            let doc = parse_html_document_with_css(&html, &final_url, &external_css);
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

    decode_image_bytes(&bytes)
}

fn decompress_http_body(raw: &[u8], content_encoding: &str) -> Vec<u8> {
    if content_encoding.contains("gzip") || (raw.len() >= 2 && raw[0] == 0x1F && raw[1] == 0x8B) {
        let mut out = Vec::new();
        if flate2::read::GzDecoder::new(raw)
            .take(MAX_HTML_BYTES)
            .read_to_end(&mut out)
            .is_ok()
            && !out.is_empty()
        {
            return out;
        }
    } else if content_encoding.contains("deflate") {
        let mut out = Vec::new();
        if flate2::read::DeflateDecoder::new(raw)
            .take(MAX_HTML_BYTES)
            .read_to_end(&mut out)
            .is_ok()
            && !out.is_empty()
        {
            return out;
        }
    }
    raw.to_vec()
}

fn decode_html_bytes(bytes: &[u8], content_type: &str) -> String {
    let ct_low = content_type.to_ascii_lowercase();
    let is_latin1 = ct_low.contains("iso-8859-1")
        || ct_low.contains("latin1")
        || ct_low.contains("latin-1")
        || ct_low.contains("windows-1252")
        || ct_low.contains("cp1252");
    if is_latin1 {
        return bytes.iter().map(|&b| b as char).collect();
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    String::from_utf8_lossy(bytes).to_string()
}

fn fetch_linked_stylesheets(html: &str, page_url: &str) -> String {
    let tokens = tokenize_html(html);
    let mut base_url = page_url.to_string();
    let mut urls: Vec<String> = Vec::new();
    for tok in &tokens {
        if let HtmlToken::StartTag { name, attrs, .. } = tok {
            if name == "base"
                && let Some(href) = attr_val(attrs, "href")
                && !href.trim().is_empty()
            {
                base_url = resolve_relative_url(page_url, href);
            } else if name == "link" {
                let rel = attr_val(attrs, "rel").unwrap_or("").to_ascii_lowercase();
                if !rel.split_whitespace().any(|r| r == "stylesheet") {
                    continue;
                }
                let media = attr_val(attrs, "media").unwrap_or("").to_ascii_lowercase();
                if media.contains("print") && !media.contains("screen") && !media.contains("all") {
                    continue;
                }
                if let Some(href) = attr_val(attrs, "href") {
                    let trimmed = href.trim();
                    if !trimmed.is_empty() && !trimmed.starts_with("data:") {
                        let resolved = resolve_relative_url(&base_url, trimmed);
                        if (resolved.starts_with("http://")
                            || resolved.starts_with("https://")
                            || resolved.starts_with("file://"))
                            && !urls.contains(&resolved)
                        {
                            urls.push(resolved);
                            if urls.len() >= MAX_STYLESHEETS_PER_PAGE {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    if urls.is_empty() {
        return String::new();
    }
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .http_status_as_error(false)
        .max_redirects(4)
        .build();
    let agent: ureq::Agent = agent.into();
    let mut combined = String::new();
    for css_url in urls {
        let fetched = if css_url.starts_with("file://") {
            Url::parse(&css_url)
                .ok()
                .and_then(|u| u.to_file_path().ok())
                .and_then(|p| std::fs::read(&p).ok())
        } else {
            agent
                .get(&css_url)
                .header("User-Agent", USER_AGENT)
                .header("Accept", "text/css,*/*;q=0.1")
                .call()
                .ok()
                .and_then(|mut resp| {
                    if resp.status().as_u16() >= 400 {
                        return None;
                    }
                    let enc = resp
                        .headers()
                        .get("content-encoding")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let mut buf = Vec::new();
                    resp.body_mut()
                        .as_reader()
                        .take(MAX_CSS_BYTES)
                        .read_to_end(&mut buf)
                        .ok()?;
                    Some(decompress_http_body(&buf, &enc))
                })
        };
        if let Some(bytes) = fetched {
            combined.push_str(&String::from_utf8_lossy(&bytes));
            combined.push('\n');
        }
    }
    combined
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

// ─── Pure-Rust CSS3 Cascade & Selector Engine ────────────────────────────────

#[derive(Debug, Clone)]
struct CssSimpleSelector {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    attrs: Vec<(String, Option<String>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CssCombinator {
    Descendant,
    Child,
}

#[derive(Debug, Clone)]
struct CssSelector {
    parts: Vec<(Option<CssCombinator>, CssSimpleSelector)>,
    specificity: (u16, u16, u16),
}

#[derive(Debug, Clone)]
struct CssDecl {
    prop: String,
    value: String,
    important: bool,
    order: usize,
    specificity: (u16, u16, u16),
}

#[derive(Debug, Clone)]
struct CssRule {
    selector: CssSelector,
    decls: Vec<(String, String, bool)>,
    order: usize,
}

#[derive(Debug, Default)]
struct CssStylesheet {
    rules: Vec<CssRule>,
}

fn strip_css_comments(css: &str) -> String {
    let bytes = css.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0usize;
    while i < len {
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }
        let ch = css[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn find_matching_brace(s: &str, open_idx: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut i = open_idx;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn media_query_matches(query: &str, viewport_w: f32, prefers_dark: bool) -> bool {
    let q_low = query.trim().to_ascii_lowercase();
    if q_low.is_empty() || q_low == "all" {
        return true;
    }
    // Any comma-separated branch matching is sufficient.
    for branch in q_low.split(',') {
        let b = branch.trim();
        if b.is_empty() {
            continue;
        }
        if b.contains("print") && !b.contains("screen") && !b.contains("all") {
            continue;
        }
        if b.contains("prefers-reduced-motion") {
            continue;
        }
        if b.contains("prefers-color-scheme") {
            let wants_dark = b.contains("dark");
            let wants_light = b.contains("light");
            if (wants_dark && !prefers_dark) || (wants_light && prefers_dark) {
                continue;
            }
        }
        let mut ok = true;
        let mut pos = 0usize;
        while let Some(rel_open) = b[pos..].find('(') {
            let open = pos + rel_open;
            let Some(rel_close) = b[open + 1..].find(')') else {
                break;
            };
            let close = open + 1 + rel_close;
            let cond = b[open + 1..close].trim();
            if let Some((k, v)) = cond.split_once(':') {
                let kl = k.trim();
                let vl = v.trim();
                if kl == "min-width"
                    && let Some(px) = parse_css_length_px(vl)
                    && viewport_w < px
                {
                    ok = false;
                    break;
                }
                if kl == "max-width"
                    && let Some(px) = parse_css_length_px(vl)
                    && viewport_w > px
                {
                    ok = false;
                    break;
                }
            }
            pos = close + 1;
        }
        if ok {
            return true;
        }
    }
    false
}

fn is_ignored_pseudo_selector(sel: &str) -> bool {
    let low = sel.to_ascii_lowercase();
    [
        ":hover",
        ":focus",
        ":active",
        ":visited",
        ":target",
        "::before",
        "::after",
        "::placeholder",
        "::selection",
        "::backdrop",
        "::-webkit-",
        "::-moz-",
    ]
    .iter()
    .any(|p| low.contains(p))
}

fn parse_simple_selector(raw: &str) -> Option<(CssSimpleSelector, (u16, u16, u16))> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if is_ignored_pseudo_selector(s) {
        return None;
    }
    // Strip harmless functional/structural pseudos like :root, :not(...)
    let mut tag: Option<String> = None;
    let mut id: Option<String> = None;
    let mut classes: Vec<String> = Vec::new();
    let mut attrs: Vec<(String, Option<String>)> = Vec::new();
    let mut spec_id = 0u16;
    let mut spec_cls = 0u16;
    let mut spec_tag = 0u16;

    // Normalize :root to html
    if s.eq_ignore_ascii_case(":root") {
        s = "html";
    }
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        match bytes[i] {
            b'*' => {
                i += 1;
            }
            b'#' => {
                i += 1;
                let start = i;
                while i < len
                    && !matches!(bytes[i], b'.' | b'#' | b'[' | b':' | b' ' | b'>')
                {
                    i += 1;
                }
                let val = s[start..i].to_string();
                if !val.is_empty() {
                    id = Some(val.to_ascii_lowercase());
                    spec_id += 1;
                }
            }
            b'.' => {
                i += 1;
                let start = i;
                while i < len
                    && !matches!(bytes[i], b'.' | b'#' | b'[' | b':' | b' ' | b'>')
                {
                    i += 1;
                }
                let val = s[start..i].to_ascii_lowercase();
                if !val.is_empty() {
                    classes.push(val);
                    spec_cls += 1;
                }
            }
            b'[' => {
                i += 1;
                let start = i;
                while i < len && bytes[i] != b']' {
                    i += 1;
                }
                let inner = s[start..i].trim();
                if i < len {
                    i += 1;
                }
                if let Some((ak, av)) = inner.split_once('=') {
                    let key = ak.trim().trim_end_matches(['~', '^', '$', '*', '|']).to_ascii_lowercase();
                    let val = av.trim().trim_matches(['"', '\'']).to_string();
                    if !key.is_empty() {
                        attrs.push((key, Some(val)));
                        spec_cls += 1;
                    }
                } else if !inner.is_empty() {
                    attrs.push((inner.to_ascii_lowercase(), None));
                    spec_cls += 1;
                }
            }
            b':' => {
                // Skip simple pseudo-class like :root, :first-child, :last-child, :not(...)
                i += 1;
                let start = i;
                while i < len && !matches!(bytes[i], b'.' | b'#' | b'[' | b':' | b'(' | b' ') {
                    i += 1;
                }
                let pname = s[start..i].to_ascii_lowercase();
                if i < len && bytes[i] == b'(' {
                    let mut depth = 1usize;
                    i += 1;
                    while i < len && depth > 0 {
                        if bytes[i] == b'(' {
                            depth += 1;
                        } else if bytes[i] == b')' {
                            depth -= 1;
                        }
                        i += 1;
                    }
                }
                if pname == "root" && tag.is_none() {
                    tag = Some("html".to_string());
                    spec_cls += 1;
                }
            }
            _ => {
                let start = i;
                while i < len
                    && !matches!(bytes[i], b'.' | b'#' | b'[' | b':' | b' ' | b'>')
                {
                    i += 1;
                }
                let val = s[start..i].to_ascii_lowercase();
                if !val.is_empty() {
                    tag = Some(val);
                    spec_tag += 1;
                }
            }
        }
    }

    if tag.is_none() && id.is_none() && classes.is_empty() && attrs.is_empty() {
        return None;
    }

    Some((
        CssSimpleSelector {
            tag,
            id,
            classes,
            attrs,
        },
        (spec_id, spec_cls, spec_tag),
    ))
}

fn parse_css_selector(raw: &str) -> Option<CssSelector> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || is_ignored_pseudo_selector(trimmed) {
        return None;
    }
    // Reject sibling combinators (~, +) conservatively to avoid false matches
    if trimmed.contains('~') || trimmed.contains('+') {
        return None;
    }

    // Tokenize into compound parts separated by whitespace or '>'
    let mut parts: Vec<(Option<CssCombinator>, CssSimpleSelector)> = Vec::new();
    let mut total_spec = (0u16, 0u16, 0u16);
    let bytes = trimmed.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut pending_comb: Option<CssCombinator> = None;

    while i < len {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len {
            break;
        }
        if bytes[i] == b'>' {
            pending_comb = Some(CssCombinator::Child);
            i += 1;
            continue;
        }
        let start = i;
        let mut bracket_depth = 0usize;
        let mut paren_depth = 0usize;
        while i < len {
            let b = bytes[i];
            if b == b'[' {
                bracket_depth += 1;
            } else if b == b']' {
                bracket_depth = bracket_depth.saturating_sub(1);
            } else if b == b'(' {
                paren_depth += 1;
            } else if b == b')' {
                paren_depth = paren_depth.saturating_sub(1);
            } else if bracket_depth == 0
                && paren_depth == 0
                && (b.is_ascii_whitespace() || b == b'>')
            {
                break;
            }
            i += 1;
        }
        let token = &trimmed[start..i];
        let (simple, sp) = parse_simple_selector(token)?;
        total_spec.0 += sp.0;
        total_spec.1 += sp.1;
        total_spec.2 += sp.2;
        let comb = if parts.is_empty() {
            None
        } else {
            Some(pending_comb.unwrap_or(CssCombinator::Descendant))
        };
        parts.push((comb, simple));
        pending_comb = None;
    }

    if parts.is_empty() {
        None
    } else {
        Some(CssSelector {
            parts,
            specificity: total_spec,
        })
    }
}

fn parse_css_declarations(block: &str) -> Vec<(String, String, bool)> {
    let mut decls = Vec::new();
    let mut start = 0usize;
    let mut paren = 0usize;
    let mut quote: Option<u8> = None;
    let bytes = block.as_bytes();
    for i in 0..=bytes.len() {
        let is_end = i == bytes.len();
        if !is_end {
            let b = bytes[i];
            if let Some(q) = quote {
                if b == q {
                    quote = None;
                }
                continue;
            }
            if b == b'"' || b == b'\'' {
                quote = Some(b);
                continue;
            }
            if b == b'(' {
                paren += 1;
                continue;
            }
            if b == b')' {
                paren = paren.saturating_sub(1);
                continue;
            }
        }
        if is_end || (bytes[i] == b';' && paren == 0) {
            let item = block[start..i].trim();
            start = i + 1;
            if let Some((prop_raw, val_raw)) = item.split_once(':') {
                let prop = prop_raw.trim().to_ascii_lowercase();
                let mut val = val_raw.trim().to_string();
                let mut important = false;
                if let Some(stripped) = val
                    .strip_suffix("!important")
                    .or_else(|| {
                        if val.to_ascii_lowercase().ends_with("!important") {
                            Some(&val[..val.len() - "!important".len()])
                        } else {
                            None
                        }
                    })
                {
                    val = stripped.trim().to_string();
                    important = true;
                }
                if !prop.is_empty() && !val.is_empty() {
                    decls.push((prop, val, important));
                }
            }
        }
    }
    decls
}

fn parse_css_rules_into(
    css: &str,
    viewport_w: f32,
    prefers_dark: bool,
    out: &mut Vec<CssRule>,
    order: &mut usize,
) {
    let bytes = css.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len {
            break;
        }
        if bytes[i] == b'@' {
            // Find '{' or ';'
            let start = i;
            while i < len && bytes[i] != b'{' && bytes[i] != b';' {
                i += 1;
            }
            if i >= len {
                break;
            }
            if bytes[i] == b';' {
                i += 1;
                continue;
            }
            let header = css[start..i].trim();
            let Some(close) = find_matching_brace(css, i) else {
                break;
            };
            let inner = &css[i + 1..close];
            let hdr_low = header.to_ascii_lowercase();
            if let Some(query) = hdr_low.strip_prefix("@media")
                && media_query_matches(query, viewport_w, prefers_dark)
            {
                parse_css_rules_into(inner, viewport_w, prefers_dark, out, order);
            }
            i = close + 1;
            continue;
        }

        let sel_start = i;
        while i < len && bytes[i] != b'{' && bytes[i] != b'}' {
            i += 1;
        }
        if i >= len || bytes[i] == b'}' {
            i += 1;
            continue;
        }
        let sel_list = css[sel_start..i].trim();
        let Some(close) = find_matching_brace(css, i) else {
            break;
        };
        let body = &css[i + 1..close];
        let decls = parse_css_declarations(body);
        if !decls.is_empty() {
            for sel_raw in sel_list.split(',') {
                if let Some(selector) = parse_css_selector(sel_raw) {
                    *order += 1;
                    out.push(CssRule {
                        selector,
                        decls: decls.clone(),
                        order: *order,
                    });
                }
            }
        }
        i = close + 1;
    }
}

fn parse_css_stylesheet(css: &str, viewport_w: f32, prefers_dark: bool) -> CssStylesheet {
    let clean = strip_css_comments(css);
    let mut rules = Vec::new();
    let mut order = 0usize;
    parse_css_rules_into(&clean, viewport_w, prefers_dark, &mut rules, &mut order);
    CssStylesheet { rules }
}

fn simple_selector_matches(
    sel: &CssSimpleSelector,
    tag: &str,
    attrs: &[(String, String)],
) -> bool {
    if let Some(ref req_tag) = sel.tag
        && !req_tag.eq_ignore_ascii_case(tag)
    {
        return false;
    }
    if let Some(ref req_id) = sel.id {
        let actual_id = attr_val(attrs, "id").unwrap_or("");
        if !actual_id.eq_ignore_ascii_case(req_id) {
            return false;
        }
    }
    if !sel.classes.is_empty() {
        let cls_attr = attr_val(attrs, "class").unwrap_or("");
        for req_cls in &sel.classes {
            if !cls_attr
                .split_whitespace()
                .any(|c| c.eq_ignore_ascii_case(req_cls))
            {
                return false;
            }
        }
    }
    for (ak, av_opt) in &sel.attrs {
        let Some(actual) = attr_val(attrs, ak) else {
            return false;
        };
        if let Some(expected) = av_opt
            && !actual.eq_ignore_ascii_case(expected)
        {
            return false;
        }
    }
    true
}

fn selector_matches_stack(
    sel: &CssSelector,
    stack: &[(String, Vec<(String, String)>)],
) -> bool {
    if stack.is_empty() || sel.parts.is_empty() {
        return false;
    }
    let mut p_idx = sel.parts.len() - 1;
    let mut s_idx = stack.len() - 1;
    if !simple_selector_matches(&sel.parts[p_idx].1, &stack[s_idx].0, &stack[s_idx].1) {
        return false;
    }
    while p_idx > 0 {
        let comb = sel.parts[p_idx].0.unwrap_or(CssCombinator::Descendant);
        p_idx -= 1;
        if s_idx == 0 {
            return false;
        }
        match comb {
            CssCombinator::Child => {
                s_idx -= 1;
                if !simple_selector_matches(&sel.parts[p_idx].1, &stack[s_idx].0, &stack[s_idx].1)
                {
                    return false;
                }
            }
            CssCombinator::Descendant => {
                let mut matched = false;
                while s_idx > 0 {
                    s_idx -= 1;
                    if simple_selector_matches(
                        &sel.parts[p_idx].1,
                        &stack[s_idx].0,
                        &stack[s_idx].1,
                    ) {
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    return false;
                }
            }
        }
    }
    true
}

fn apply_decl_winning(map: &mut HashMap<String, CssDecl>, incoming: CssDecl) {
    let replace = match map.get(&incoming.prop) {
        None => true,
        Some(existing) => {
            (incoming.important, incoming.specificity, incoming.order)
                >= (existing.important, existing.specificity, existing.order)
        }
    };
    if replace {
        map.insert(incoming.prop.clone(), incoming);
    }
}

fn compute_element_css(
    sheet: &CssStylesheet,
    stack: &[(String, Vec<(String, String)>)],
    inline_style: Option<&str>,
    vars: &HashMap<String, String>,
) -> HashMap<String, String> {
    let mut winners: HashMap<String, CssDecl> = HashMap::new();
    for rule in &sheet.rules {
        if selector_matches_stack(&rule.selector, stack) {
            for (prop, val, important) in &rule.decls {
                apply_decl_winning(
                    &mut winners,
                    CssDecl {
                        prop: prop.clone(),
                        value: val.clone(),
                        important: *important,
                        order: rule.order,
                        specificity: rule.selector.specificity,
                    },
                );
            }
        }
    }
    if let Some(style_str) = inline_style {
        for (idx, (prop, val, important)) in parse_css_declarations(style_str).into_iter().enumerate()
        {
            apply_decl_winning(
                &mut winners,
                CssDecl {
                    prop,
                    value: val,
                    important,
                    order: usize::MAX - 1024 + idx.min(1023),
                    specificity: (u16::MAX, 0, 0),
                },
            );
        }
    }
    winners
        .into_iter()
        .map(|(k, d)| (k, resolve_css_vars(&d.value, vars, 0)))
        .collect()
}

fn resolve_css_vars(raw: &str, vars: &HashMap<String, String>, depth: usize) -> String {
    if depth >= 8 || !raw.contains("var(") {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(pos) = rest.find("var(") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 4..];
        let mut paren = 1usize;
        let mut end = None;
        for (bi, ch) in after.char_indices() {
            if ch == '(' {
                paren += 1;
            } else if ch == ')' {
                paren -= 1;
                if paren == 0 {
                    end = Some(bi);
                    break;
                }
            }
        }
        let Some(end_idx) = end else {
            out.push_str(&rest[pos..]);
            return out;
        };
        let inside = after[..end_idx].trim();
        let (name_part, fallback) = if let Some((n, fb)) = inside.split_once(',') {
            (n.trim(), Some(fb.trim()))
        } else {
            (inside, None)
        };
        if let Some(val) = vars.get(&name_part.to_ascii_lowercase()) {
            out.push_str(&resolve_css_vars(val, vars, depth + 1));
        } else if let Some(fb) = fallback {
            out.push_str(&resolve_css_vars(fb, vars, depth + 1));
        }
        rest = &after[end_idx + 1..];
    }
    out.push_str(rest);
    out
}

fn parse_css_length_px(raw: &str) -> Option<f32> {
    let s = raw.trim().to_ascii_lowercase();
    if s == "0" {
        return Some(0.0);
    }
    if let Some(n) = s.strip_suffix("px") {
        return n.trim().parse::<f32>().ok();
    }
    if let Some(n) = s.strip_suffix("rem").or_else(|| s.strip_suffix("em")) {
        return n.trim().parse::<f32>().ok().map(|v| v * 16.0);
    }
    None
}

fn parse_css_color(raw: &str) -> Option<[u8; 4]> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() || s == "transparent" || s == "none" || s == "inherit" || s == "initial" {
        return None;
    }
    if let Some(hex) = s.strip_prefix('#') {
        return match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                Some([r, g, b, 255])
            }
            4 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                let a = u8::from_str_radix(&hex[3..4], 16).ok()? * 17;
                Some([r, g, b, a])
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some([r, g, b, 255])
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some([r, g, b, a])
            }
            _ => None,
        };
    }
    if let Some(inner) = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("rgb("))
        .and_then(|r| r.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner
            .split([',', '/', ' '])
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() >= 3 {
            let r = parts[0].trim().parse::<f32>().ok()?.clamp(0.0, 255.0) as u8;
            let g = parts[1].trim().parse::<f32>().ok()?.clamp(0.0, 255.0) as u8;
            let b = parts[2].trim().parse::<f32>().ok()?.clamp(0.0, 255.0) as u8;
            let a = if let Some(ap) = parts.get(3) {
                let av = ap.trim().parse::<f32>().ok()?;
                (av.clamp(0.0, 1.0) * 255.0) as u8
            } else {
                255
            };
            return Some([r, g, b, a]);
        }
    }
    if let Some(inner) = s
        .strip_prefix("hsla(")
        .or_else(|| s.strip_prefix("hsl("))
        .and_then(|r| r.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner
            .split([',', '/', ' '])
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() >= 3 {
            let h = parts[0]
                .trim_end_matches("deg")
                .parse::<f32>()
                .ok()?
                .rem_euclid(360.0);
            let sat = parts[1].trim_end_matches('%').parse::<f32>().ok()? / 100.0;
            let lit = parts[2].trim_end_matches('%').parse::<f32>().ok()? / 100.0;
            let c = (1.0 - (2.0 * lit - 1.0).abs()) * sat;
            let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
            let m = lit - c * 0.5;
            let (r1, g1, b1) = match h as i32 {
                0..=59 => (c, x, 0.0),
                60..=119 => (x, c, 0.0),
                120..=179 => (0.0, c, x),
                180..=239 => (0.0, x, c),
                240..=299 => (x, 0.0, c),
                _ => (c, 0.0, x),
            };
            let a = if let Some(ap) = parts.get(3) {
                (ap.parse::<f32>().ok()?.clamp(0.0, 1.0) * 255.0) as u8
            } else {
                255
            };
            return Some([
                ((r1 + m) * 255.0).clamp(0.0, 255.0) as u8,
                ((g1 + m) * 255.0).clamp(0.0, 255.0) as u8,
                ((b1 + m) * 255.0).clamp(0.0, 255.0) as u8,
                a,
            ]);
        }
    }
    if (s.starts_with("linear-gradient(") || s.starts_with("radial-gradient("))
        && let Some(open) = s.find('(')
        && let Some(close) = s.rfind(')')
    {
        for tok in s[open + 1..close].split(',') {
            let candidate = tok.split_whitespace().next().unwrap_or("");
            if let Some(c) = parse_css_color(candidate) {
                return Some(c);
            }
        }
    }
    // Extract first color token from shorthand like "1px solid #37414e"
    if s.contains(' ') {
        for tok in s.split_whitespace() {
            if let Some(c) = parse_css_color(tok) {
                return Some(c);
            }
        }
        return None;
    }
    let named = match s.as_str() {
        "white" => [255, 255, 255, 255],
        "black" => [0, 0, 0, 255],
        "red" => [220, 38, 38, 255],
        "green" => [22, 163, 74, 255],
        "blue" => [37, 99, 235, 255],
        "yellow" => [234, 179, 8, 255],
        "orange" => [234, 88, 12, 255],
        "purple" => [147, 51, 234, 255],
        "gray" | "grey" => [128, 128, 128, 255],
        "silver" => [192, 192, 192, 255],
        "navy" => [0, 0, 128, 255],
        "teal" => [0, 128, 128, 255],
        "cyan" | "aqua" => [0, 255, 255, 255],
        "maroon" => [128, 0, 0, 255],
        "olive" => [128, 128, 0, 255],
        "lime" => [0, 255, 0, 255],
        "whitesmoke" => [245, 245, 245, 255],
        "lightgray" | "lightgrey" => [211, 211, 211, 255],
        "darkgray" | "darkgrey" => [169, 169, 169, 255],
        _ => return None,
    };
    Some(named)
}

fn parse_grid_weights(raw: &str) -> Vec<f32> {
    let s = raw.trim().to_ascii_lowercase();
    if let Some(open) = s.find("repeat(")
        && let Some(close) = s[open + 7..].find(')')
    {
        let inner = &s[open + 7..open + 7 + close];
        if let Some((cnt_str, _)) = inner.split_once(',')
            && let Ok(n) = cnt_str.trim().parse::<usize>()
            && (2..=6).contains(&n)
        {
            return vec![1.0; n];
        }
    }
    let mut weights = Vec::new();
    for tok in s.split_whitespace() {
        if let Some(fr) = tok.strip_suffix("fr") {
            if let Ok(v) = fr.parse::<f32>()
                && v > 0.0
            {
                weights.push(v);
            }
        } else if let Some(px) = parse_css_length_px(tok) {
            if px > 20.0 {
                weights.push((px / 240.0).clamp(0.4, 3.0));
            }
        } else if let Some(pct) = tok.strip_suffix('%')
            && let Ok(v) = pct.parse::<f32>()
            && v > 0.0
        {
            weights.push((v / 50.0).clamp(0.3, 3.0));
        }
    }
    if weights.len() >= 2 {
        weights
    } else {
        Vec::new()
    }
}

fn css_hides_element(tag: &str, attrs: &[(String, String)], css: &HashMap<String, String>) -> bool {
    if attrs.iter().any(|(k, _)| k == "hidden") {
        return true;
    }
    if matches!(
        tag,
        "head" | "script" | "style" | "noscript" | "svg" | "template" | "meta" | "link" | "base"
    ) {
        return true;
    }
    let cls_low = attr_val(attrs, "class").unwrap_or("").to_ascii_lowercase();
    if cls_low
        .split_whitespace()
        .any(|c| matches!(c, "sr-only" | "visually-hidden" | "skip-link"))
    {
        return true;
    }
    if let Some(disp) = css.get("display")
        && disp.trim().eq_ignore_ascii_case("none")
    {
        return true;
    }
    if let Some(vis) = css.get("visibility")
        && vis.trim().eq_ignore_ascii_case("hidden")
    {
        return true;
    }
    if let Some(left) = css.get("left")
        && let Some(px) = parse_css_length_px(left)
        && px <= -500.0
    {
        return true;
    }
    if let Some(clip) = css.get("clip")
        && clip.replace(' ', "").contains("rect(0,0,0,0)")
    {
        return true;
    }
    if let (Some(w), Some(h)) = (css.get("width"), css.get("height"))
        && parse_css_length_px(w).is_some_and(|v| v <= 1.0)
        && parse_css_length_px(h).is_some_and(|v| v <= 1.0)
        && css.get("overflow").is_some_and(|o| o.contains("hidden"))
    {
        return true;
    }
    false
}

fn is_decorative_aria_hidden(tag: &str, attrs: &[(String, String)], text_len: usize) -> bool {
    attr_val(attrs, "aria-hidden").is_some_and(|v| v.eq_ignore_ascii_case("true"))
        && matches!(tag, "i" | "svg" | "span" | "div")
        && text_len <= 4
}

fn css_box_style(css: &HashMap<String, String>) -> BoxStyle {
    let bg_color = css
        .get("background-color")
        .and_then(|v| parse_css_color(v))
        .or_else(|| css.get("background").and_then(|v| parse_css_color(v)));
    let mut border_color = css
        .get("border-color")
        .and_then(|v| parse_css_color(v))
        .or_else(|| css.get("border").and_then(|v| parse_css_color(v)));
    let mut border_top_only = false;
    let mut border_bottom_only = false;
    if border_color.is_none() {
        if let Some(bt) = css.get("border-top").and_then(|v| parse_css_color(v)) {
            border_color = Some(bt);
            border_top_only = true;
        }
        if let Some(bb) = css.get("border-bottom").and_then(|v| parse_css_color(v)) {
            border_color = Some(bb);
            border_bottom_only = !border_top_only;
            if border_top_only {
                border_top_only = false;
                border_bottom_only = false;
            }
        }
    }
    let radius = css
        .get("border-radius")
        .and_then(|v| v.split_whitespace().next())
        .and_then(parse_css_length_px)
        .unwrap_or(0.0)
        .clamp(0.0, 16.0);
    let padding = css
        .get("padding")
        .or_else(|| css.get("padding-left"))
        .and_then(|v| v.split_whitespace().next())
        .and_then(parse_css_length_px)
        .unwrap_or(0.0)
        .clamp(0.0, 28.0);
    let max_width = css
        .get("max-width")
        .and_then(|v| parse_css_length_px(v));
    let center_text = css
        .get("text-align")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("center"));
    BoxStyle {
        bg_color,
        border_color,
        border_top_only,
        border_bottom_only,
        radius,
        padding,
        max_width,
        center_text,
    }
}

fn css_is_bold(css: &HashMap<String, String>) -> bool {
    css.get("font-weight").is_some_and(|w| {
        let wl = w.trim().to_ascii_lowercase();
        wl == "bold" || wl == "bolder" || wl.parse::<i32>().is_ok_and(|n| n >= 600)
    })
}

// ─── Lightweight DOM Tree Builder & Visual Layout Walker ─────────────────────

#[derive(Debug)]
enum RawNode {
    Element {
        tag: String,
        attrs: Vec<(String, String)>,
        children: Vec<RawNode>,
    },
    Text(String),
}

impl RawNode {
    fn plain_text(&self) -> String {
        match self {
            RawNode::Text(t) => t.clone(),
            RawNode::Element { children, .. } => {
                let mut out = String::new();
                for c in children {
                    out.push_str(&c.plain_text());
                }
                out
            }
        }
    }
}

type OpenDomElement = (String, Vec<(String, String)>, Vec<RawNode>);

fn build_raw_dom(tokens: Vec<HtmlToken>) -> (Vec<RawNode>, String, String) {
    let mut root_children: Vec<RawNode> = Vec::new();
    let mut stack: Vec<OpenDomElement> = Vec::new();
    let mut title = String::new();
    let mut inline_css = String::new();

    let push_node = |node: RawNode,
                     stack: &mut Vec<OpenDomElement>,
                     root: &mut Vec<RawNode>| {
        if let Some((_, _, kids)) = stack.last_mut() {
            kids.push(node);
        } else {
            root.push(node);
        }
    };

    let close_top = |stack: &mut Vec<OpenDomElement>,
                     root: &mut Vec<RawNode>,
                     title: &mut String,
                     inline_css: &mut String| {
        if let Some((tag, attrs, children)) = stack.pop() {
            if tag == "title" && title.is_empty() {
                let mut buf = String::new();
                for c in &children {
                    buf.push_str(&c.plain_text());
                }
                *title = collapse_whitespace(&buf).trim().to_string();
            } else if tag == "style" {
                for c in &children {
                    inline_css.push_str(&c.plain_text());
                    inline_css.push('\n');
                }
            }
            push_node(RawNode::Element { tag, attrs, children }, stack, root);
        }
    };

    for tok in tokens {
        match tok {
            HtmlToken::StartTag {
                name,
                attrs,
                self_closing,
            } => {
                // Implicitly close common unclosed HTML tags
                let auto_close = match name.as_str() {
                    "li" => stack.last().is_some_and(|(t, _, _)| t == "li"),
                    "option" => stack.last().is_some_and(|(t, _, _)| t == "option"),
                    "td" | "th" => stack.last().is_some_and(|(t, _, _)| t == "td" || t == "th"),
                    "tr" => stack
                        .last()
                        .is_some_and(|(t, _, _)| t == "tr" || t == "td" || t == "th"),
                    "p" => stack.last().is_some_and(|(t, _, _)| t == "p"),
                    _ => false,
                };
                if auto_close {
                    close_top(&mut stack, &mut root_children, &mut title, &mut inline_css);
                    if name == "tr" && stack.last().is_some_and(|(t, _, _)| t == "tr") {
                        close_top(&mut stack, &mut root_children, &mut title, &mut inline_css);
                    }
                }
                if self_closing {
                    push_node(
                        RawNode::Element {
                            tag: name,
                            attrs,
                            children: Vec::new(),
                        },
                        &mut stack,
                        &mut root_children,
                    );
                } else {
                    stack.push((name, attrs, Vec::new()));
                }
            }
            HtmlToken::EndTag { name } => {
                if let Some(pos) = stack.iter().rposition(|(t, _, _)| t == &name) {
                    while stack.len() > pos {
                        close_top(&mut stack, &mut root_children, &mut title, &mut inline_css);
                    }
                }
            }
            HtmlToken::Text(t) => {
                push_node(RawNode::Text(t), &mut stack, &mut root_children);
            }
        }
    }
    while !stack.is_empty() {
        close_top(&mut stack, &mut root_children, &mut title, &mut inline_css);
    }

    (root_children, title, inline_css)
}

fn find_element_attrs<'a>(nodes: &'a [RawNode], target_tag: &str) -> Option<&'a [(String, String)]> {
    for n in nodes {
        if let RawNode::Element { tag, attrs, children } = n {
            if tag == target_tag {
                return Some(attrs.as_slice());
            }
            if let Some(found) = find_element_attrs(children, target_tag) {
                return Some(found);
            }
        }
    }
    None
}

fn collect_css_vars(
    sheet: &CssStylesheet,
    html_attrs: &[(String, String)],
    body_attrs: &[(String, String)],
) -> HashMap<String, String> {
    let mut decls: HashMap<String, CssDecl> = HashMap::new();
    let html_stack = vec![("html".to_string(), html_attrs.to_vec())];
    let body_stack = vec![
        ("html".to_string(), html_attrs.to_vec()),
        ("body".to_string(), body_attrs.to_vec()),
    ];
    for rule in &sheet.rules {
        let matches = selector_matches_stack(&rule.selector, &html_stack)
            || selector_matches_stack(&rule.selector, &body_stack);
        if !matches {
            continue;
        }
        // Only apply root/theme selectors when collecting custom properties
        let last = &rule.selector.parts[rule.selector.parts.len() - 1].1;
        let is_root_like = last.tag.as_deref() == Some("html")
            || last.tag.as_deref() == Some("body")
            || (last.tag.is_none() && !last.attrs.is_empty());
        if !is_root_like {
            continue;
        }
        for (prop, val, important) in &rule.decls {
            if prop.starts_with("--") {
                apply_decl_winning(
                    &mut decls,
                    CssDecl {
                        prop: prop.clone(),
                        value: val.clone(),
                        important: *important,
                        order: rule.order,
                        specificity: rule.selector.specificity,
                    },
                );
            }
        }
    }
    decls.into_iter().map(|(k, d)| (k, d.value)).collect()
}

struct WalkCtx<'a> {
    sheet: &'a CssStylesheet,
    vars: &'a HashMap<String, String>,
    base_url: &'a str,
    doc: &'a mut ParsedDocument,
    seen_ids: HashSet<String>,
    stack: Vec<(String, Vec<(String, String)>)>,
    plain_lines: Vec<String>,
    active_form_idx: Option<usize>,
    list_depth: u8,
    ordered_counters: Vec<Option<usize>>,
}

impl<'a> WalkCtx<'a> {
    fn record_id_element(&mut self, tag: &str, attrs: &[(String, String)], node: &RawNode) {
        if let Some(el_id) = attr_val(attrs, "id")
            && !el_id.trim().is_empty()
        {
            let clean_id = el_id.trim().to_string();
            let text = collapse_whitespace(&node.plain_text()).trim().to_string();
            let attr_map: HashMap<String, String> = attrs.iter().cloned().collect();
            if self.seen_ids.insert(clean_id.clone()) {
                self.doc.element_order.push(clean_id.clone());
            }
            self.doc.elements_by_id.insert(
                clean_id.to_ascii_lowercase(),
                DomElementSnapshot {
                    id: clean_id,
                    tag_name: tag.to_ascii_uppercase(),
                    inner_text: text.clone(),
                    inner_html: text,
                    attrs: attr_map,
                },
            );
        }
    }

    fn is_block_tag(tag: &str) -> bool {
        matches!(
            tag,
            "html"
                | "body"
                | "main"
                | "header"
                | "footer"
                | "section"
                | "article"
                | "aside"
                | "nav"
                | "div"
                | "p"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "ul"
                | "ol"
                | "li"
                | "blockquote"
                | "pre"
                | "hr"
                | "table"
                | "form"
                | "figure"
                | "figcaption"
                | "dl"
                | "dt"
                | "dd"
                | "details"
                | "summary"
        )
    }

    fn walk_nodes(&mut self, nodes: &[RawNode], inherited: &InlineStyle, out: &mut Vec<DocBlock>) {
        let mut inline_buf: Vec<InlineSpan> = Vec::new();
        for node in nodes {
            match node {
                RawNode::Text(t) => {
                    let collapsed = collapse_whitespace(t);
                    if !collapsed.is_empty() {
                        push_merged_span(&mut inline_buf, collapsed, inherited.clone());
                    }
                }
                RawNode::Element {
                    tag,
                    attrs,
                    children,
                } => {
                    if tag == "br" {
                        push_merged_span(&mut inline_buf, "\n".to_string(), inherited.clone());
                        continue;
                    }
                    let txt_len = node.plain_text().trim().len();
                    if is_decorative_aria_hidden(tag, attrs, txt_len) {
                        continue;
                    }
                    self.stack.push((tag.clone(), attrs.clone()));
                    let css = compute_element_css(
                        self.sheet,
                        &self.stack,
                        attr_val(attrs, "style"),
                        self.vars,
                    );
                    if css_hides_element(tag, attrs, &css) {
                        self.stack.pop();
                        continue;
                    }
                    self.record_id_element(tag, attrs, node);

                    let force_block = css
                        .get("display")
                        .is_some_and(|d| matches!(d.trim(), "block" | "flex" | "grid" | "table"));
                    let is_inline_display = css
                        .get("display")
                        .is_some_and(|d| matches!(d.trim(), "inline" | "inline-block" | "inline-flex"));

                    if tag == "img" {
                        self.flush_paragraph(&mut inline_buf, None, out);
                        if let Some(img_block) = self.build_image_block(attrs, &css, inherited.link_href.clone()) {
                            out.push(img_block);
                        }
                        self.stack.pop();
                        continue;
                    }

                    if tag == "input" || tag == "textarea" || tag == "select" {
                        self.flush_paragraph(&mut inline_buf, None, out);
                        if let Some(fc) = self.build_form_control(tag, attrs, children) {
                            out.push(fc);
                        }
                        self.stack.pop();
                        continue;
                    }

                    if tag == "button" {
                        let btype = attr_val(attrs, "type").unwrap_or("submit").to_ascii_lowercase();
                        if self.active_form_idx.is_some() && btype != "button" {
                            self.flush_paragraph(&mut inline_buf, None, out);
                            if let Some(fc) = self.build_form_control(tag, attrs, children) {
                                out.push(fc);
                            }
                        } else {
                            // Standalone or type="button" renders as a clean inline button pill
                            let mut btn_style = self.apply_inline_css(inherited, tag, attrs, &css);
                            let lbl = collapse_whitespace(&node.plain_text()).trim().to_string();
                            if !lbl.is_empty() {
                                btn_style.button_padding = true;
                                btn_style.no_underline = true;
                                if btn_style.bg_color.is_none() {
                                    btn_style.bg_color = Some([45, 53, 66, 255]);
                                }
                                if btn_style.border_color.is_none() {
                                    btn_style.border_color = Some([77, 89, 105, 255]);
                                }
                                push_merged_span(&mut inline_buf, lbl, btn_style);
                            }
                        }
                        self.stack.pop();
                        continue;
                    }

                    if (!Self::is_block_tag(tag) && !force_block) || (is_inline_display && !matches!(tag.as_str(), "div" | "section" | "nav" | "header" | "footer")) {
                        let next_style = self.apply_inline_css(inherited, tag, attrs, &css);
                        if tag == "a"
                            && let Some(ref href) = next_style.link_href
                        {
                            let link_txt = collapse_whitespace(&node.plain_text()).trim().to_string();
                            self.doc.links.push(DomLink {
                                href: href.clone(),
                                text: link_txt,
                                id: attr_val(attrs, "id").unwrap_or("").to_string(),
                            });
                        }
                        // Special case: <a> wrapping an <img>
                        if tag == "a" && children.iter().any(|c| matches!(c, RawNode::Element { tag: t, .. } if t == "img")) {
                            self.flush_paragraph(&mut inline_buf, None, out);
                            self.walk_nodes(children, &next_style, out);
                        } else {
                            self.collect_inline_children(children, &next_style, &mut inline_buf);
                        }
                        self.stack.pop();
                        continue;
                    }

                    // Block element: flush any accumulated inline text first
                    self.flush_paragraph(&mut inline_buf, None, out);
                    let id = attr_val(attrs, "id").map(|s| s.to_string());
                    let next_style = self.apply_inline_css(inherited, tag, attrs, &css);

                    match tag.as_str() {
                        "hr" => out.push(DocBlock::HorizontalRule),
                        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                            let level = tag[1..].parse::<u8>().unwrap_or(2);
                            let mut h_style = next_style;
                            h_style.bold = true;
                            let mut spans = Vec::new();
                            self.collect_inline_children(children, &h_style, &mut spans);
                            trim_inline_spans(&mut spans);
                            if !spans.is_empty() {
                                let txt: String = spans.iter().map(|s| s.text.as_str()).collect();
                                self.plain_lines.push(txt);
                                out.push(DocBlock::Heading { level, spans, id });
                            }
                        }
                        "p" => {
                            let mut spans = Vec::new();
                            self.collect_inline_children(children, &next_style, &mut spans);
                            trim_inline_spans(&mut spans);
                            if !spans.is_empty() {
                                let txt: String = spans.iter().map(|s| s.text.as_str()).collect();
                                self.plain_lines.push(txt);
                                out.push(DocBlock::Paragraph { spans, id });
                            }
                        }
                        "blockquote" => {
                            let mut spans = Vec::new();
                            self.collect_inline_children(children, &next_style, &mut spans);
                            trim_inline_spans(&mut spans);
                            if !spans.is_empty() {
                                let txt: String = spans.iter().map(|s| s.text.as_str()).collect();
                                self.plain_lines.push(txt);
                                out.push(DocBlock::BlockQuote { spans });
                            }
                        }
                        "pre" => {
                            let mut spans = Vec::new();
                            self.collect_pre_spans(children, &next_style, &mut spans);
                            let code: String = spans.iter().map(|s| s.text.as_str()).collect();
                            let code_trimmed = code.trim_matches('\n').to_string();
                            if !code_trimmed.is_empty() {
                                self.plain_lines.push(code_trimmed.clone());
                                out.push(DocBlock::CodeBlock {
                                    code: code_trimmed,
                                    spans,
                                    style: css_box_style(&css),
                                });
                            }
                        }
                        "ul" => {
                            self.ordered_counters.push(None);
                            self.list_depth = self.list_depth.saturating_add(1);
                            let mut list_blocks = Vec::new();
                            self.walk_nodes(children, &next_style, &mut list_blocks);
                            self.list_depth = self.list_depth.saturating_sub(1);
                            self.ordered_counters.pop();
                            out.extend(list_blocks);
                        }
                        "ol" => {
                            let start_n = attr_val(attrs, "start")
                                .and_then(|s| s.parse::<usize>().ok())
                                .unwrap_or(1);
                            self.ordered_counters.push(Some(start_n));
                            self.list_depth = self.list_depth.saturating_add(1);
                            let mut list_blocks = Vec::new();
                            self.walk_nodes(children, &next_style, &mut list_blocks);
                            self.list_depth = self.list_depth.saturating_sub(1);
                            self.ordered_counters.pop();
                            out.extend(list_blocks);
                        }
                        "li" => {
                            let ordered_num = match self.ordered_counters.last_mut() {
                                Some(Some(n)) => {
                                    let cur = *n;
                                    *n += 1;
                                    Some(cur)
                                }
                                _ => None,
                            };
                            let mut spans = Vec::new();
                            self.collect_inline_children(children, &next_style, &mut spans);
                            trim_inline_spans(&mut spans);
                            if !spans.is_empty() {
                                let txt: String = spans.iter().map(|s| s.text.as_str()).collect();
                                self.plain_lines.push(txt);
                                out.push(DocBlock::ListItem {
                                    depth: self.list_depth.saturating_sub(1),
                                    ordered_num,
                                    spans,
                                });
                            }
                        }
                        "table" => {
                            if let Some(tbl) = self.build_table_block(children, &next_style) {
                                out.push(tbl);
                            }
                        }
                        "form" => {
                            let action_raw = attr_val(attrs, "action").unwrap_or("");
                            let action = if action_raw.trim().is_empty() {
                                self.base_url.to_string()
                            } else {
                                resolve_relative_url(self.base_url, action_raw)
                            };
                            let method = attr_val(attrs, "method")
                                .unwrap_or("GET")
                                .trim()
                                .to_ascii_uppercase();
                            self.doc.forms.push(DomForm {
                                id: attr_val(attrs, "id").unwrap_or("").to_string(),
                                name: attr_val(attrs, "name").unwrap_or("").to_string(),
                                action,
                                method,
                                fields: Vec::new(),
                            });
                            let prev_form = self.active_form_idx;
                            self.active_form_idx = Some(self.doc.forms.len() - 1);
                            self.walk_nodes(children, &next_style, out);
                            self.active_form_idx = prev_form;
                        }
                        _ => {
                            // Container / Grid / Flex Bar / NavBar layout logic
                            let bstyle = css_box_style(&css);
                            let disp = css
                                .get("display")
                                .map(|s| s.trim().to_ascii_lowercase())
                                .unwrap_or_default();
                            let gap = css
                                .get("gap")
                                .or_else(|| css.get("column-gap"))
                                .and_then(|v| v.split_whitespace().next())
                                .and_then(parse_css_length_px)
                                .unwrap_or(14.0)
                                .clamp(4.0, 40.0);

                            // 1. CSS Grid with 2+ columns
                            let grid_weights = if disp == "grid" {
                                css.get("grid-template-columns")
                                    .map(|v| parse_grid_weights(v))
                                    .unwrap_or_default()
                            } else {
                                Vec::new()
                            };
                            if grid_weights.len() >= 2 {
                                let visible_kids: Vec<&RawNode> =
                                    self.filter_visible_element_children(children);
                                if visible_kids.len() >= 2 {
                                    let ncols = grid_weights.len().min(visible_kids.len());
                                    let mut cols: Vec<Vec<DocBlock>> = vec![Vec::new(); ncols];
                                    for (ci, child_node) in visible_kids.into_iter().enumerate() {
                                        let slot = ci % ncols;
                                        let mut cb = Vec::new();
                                        self.walk_nodes(
                                            std::slice::from_ref(child_node),
                                            &next_style,
                                            &mut cb,
                                        );
                                        cols[slot].extend(cb);
                                    }
                                    out.push(DocBlock::Columns {
                                        id,
                                        col_weights: grid_weights[..ncols].to_vec(),
                                        gap,
                                        style: bstyle,
                                        columns: cols,
                                    });
                                    self.stack.pop();
                                    continue;
                                }
                            }

                            // 2. Horizontal <nav> or compact flex row of links/buttons/logo
                            let is_row_flex = disp == "flex"
                                && !css
                                    .get("flex-direction")
                                    .is_some_and(|d| d.trim().eq_ignore_ascii_case("column"));
                            let looks_like_nav = (tag == "nav" || is_row_flex)
                                && self.children_are_compact_nav(children);
                            if looks_like_nav {
                                let mut nav_items = Vec::new();
                                self.collect_nav_items(children, &next_style, &mut nav_items);
                                if !nav_items.is_empty() {
                                    out.push(DocBlock::NavBar {
                                        id,
                                        items: nav_items,
                                        style: bstyle,
                                    });
                                    self.stack.pop();
                                    continue;
                                }
                            }

                            // 3. Header / multi-pane horizontal flex bar (2–4 direct element kids)
                            if is_row_flex && !matches!(tag.as_str(), "body" | "main" | "html") {
                                let visible_kids = self.filter_visible_element_children(children);
                                if (2..=4).contains(&visible_kids.len()) {
                                    let mut cols = Vec::with_capacity(visible_kids.len());
                                    for k in &visible_kids {
                                        let mut cb = Vec::new();
                                        self.walk_nodes(std::slice::from_ref(k), &next_style, &mut cb);
                                        cols.push(cb);
                                    }
                                    if cols.iter().all(|c| !c.is_empty()) {
                                        let weights = vec![1.0; cols.len()];
                                        out.push(DocBlock::Columns {
                                            id,
                                            col_weights: weights,
                                            gap,
                                            style: bstyle,
                                            columns: cols,
                                        });
                                        self.stack.pop();
                                        continue;
                                    }
                                }
                            }

                            // 4. Normal block container (wrap in Container only if visually styled)
                            let mut inner_blocks = Vec::new();
                            self.walk_nodes(children, &next_style, &mut inner_blocks);
                            if !inner_blocks.is_empty() {
                                if bstyle.is_visual() && !matches!(tag.as_str(), "html" | "body") {
                                    out.push(DocBlock::Container {
                                        id,
                                        style: bstyle,
                                        children: inner_blocks,
                                    });
                                } else {
                                    out.extend(inner_blocks);
                                }
                            }
                        }
                    }

                    self.stack.pop();
                }
            }
        }
        self.flush_paragraph(&mut inline_buf, None, out);
    }

    fn filter_visible_element_children<'b>(&mut self, children: &'b [RawNode]) -> Vec<&'b RawNode> {
        let mut vis = Vec::new();
        for ch in children {
            if let RawNode::Element { tag, attrs, .. } = ch {
                self.stack.push((tag.clone(), attrs.clone()));
                let css = compute_element_css(
                    self.sheet,
                    &self.stack,
                    attr_val(attrs, "style"),
                    self.vars,
                );
                let hidden = css_hides_element(tag, attrs, &css)
                    || is_decorative_aria_hidden(tag, attrs, ch.plain_text().trim().len());
                self.stack.pop();
                if !hidden {
                    vis.push(ch);
                }
            }
        }
        vis
    }

    fn children_are_compact_nav(&self, children: &[RawNode]) -> bool {
        let mut has_element = false;
        for ch in children {
            match ch {
                RawNode::Element { tag, attrs, .. } => {
                    if matches!(tag.as_str(), "p" | "h1" | "h2" | "h3" | "table" | "pre" | "section" | "article" | "ul" | "ol" | "div")
                        && !attr_val(attrs, "class").is_some_and(|c| c.contains("dots") || c.contains("badge"))
                    {
                        return false;
                    }
                    has_element = true;
                }
                RawNode::Text(t) if !t.trim().is_empty() => return false,
                _ => {}
            }
        }
        has_element
    }

    fn collect_nav_items(
        &mut self,
        nodes: &[RawNode],
        inherited: &InlineStyle,
        out: &mut Vec<NavItem>,
    ) {
        for n in nodes {
            let RawNode::Element {
                tag,
                attrs,
                children,
            } = n
            else {
                continue;
            };
            if is_decorative_aria_hidden(tag, attrs, n.plain_text().trim().len()) {
                continue;
            }
            self.stack.push((tag.clone(), attrs.clone()));
            let css = compute_element_css(
                self.sheet,
                &self.stack,
                attr_val(attrs, "style"),
                self.vars,
            );
            if css_hides_element(tag, attrs, &css) {
                self.stack.pop();
                continue;
            }
            let st = self.apply_inline_css(inherited, tag, attrs, &css);
            if tag == "img" {
                let (src, alt, w, h) = self.extract_img_meta(attrs, &css);
                if !src.is_empty() {
                    self.doc.images.push(DomImage {
                        src: src.clone(),
                        alt: alt.clone(),
                        id: attr_val(attrs, "id").unwrap_or("").to_string(),
                        width: w,
                        height: h,
                    });
                    out.push(NavItem::Image {
                        src,
                        alt,
                        link_href: st.link_href.clone(),
                        width_hint: w,
                        height_hint: h,
                    });
                }
            } else if tag == "a" {
                if let Some(ref href) = st.link_href {
                    self.doc.links.push(DomLink {
                        href: href.clone(),
                        text: collapse_whitespace(&n.plain_text()).trim().to_string(),
                        id: attr_val(attrs, "id").unwrap_or("").to_string(),
                    });
                }
                if children.iter().any(|c| matches!(c, RawNode::Element { tag: t, .. } if t == "img")) {
                    self.collect_nav_items(children, &st, out);
                } else {
                    let lbl = collapse_whitespace(&n.plain_text()).trim().to_string();
                    if !lbl.is_empty() {
                        out.push(NavItem::Span(InlineSpan {
                            text: lbl,
                            style: st,
                        }));
                    }
                }
            } else if tag == "button" {
                let lbl = collapse_whitespace(&n.plain_text()).trim().to_string();
                if !lbl.is_empty() {
                    let mut bs = st;
                    bs.button_padding = true;
                    bs.no_underline = true;
                    if bs.bg_color.is_none() {
                        bs.bg_color = Some([45, 53, 66, 255]);
                    }
                    if bs.border_color.is_none() {
                        bs.border_color = Some([77, 89, 105, 255]);
                    }
                    out.push(NavItem::Span(InlineSpan {
                        text: lbl,
                        style: bs,
                    }));
                }
            } else {
                let lbl = collapse_whitespace(&n.plain_text()).trim().to_string();
                if !lbl.is_empty() {
                    out.push(NavItem::Span(InlineSpan {
                        text: lbl,
                        style: st,
                    }));
                }
            }
            self.stack.pop();
        }
    }

    fn flush_paragraph(
        &mut self,
        buf: &mut Vec<InlineSpan>,
        id: Option<String>,
        out: &mut Vec<DocBlock>,
    ) {
        trim_inline_spans(buf);
        if buf.is_empty() {
            return;
        }
        let line_txt: String = buf.iter().map(|s| s.text.as_str()).collect();
        if !line_txt.trim().is_empty() {
            self.plain_lines.push(line_txt.trim().to_string());
        }
        out.push(DocBlock::Paragraph {
            spans: std::mem::take(buf),
            id,
        });
    }

    fn apply_inline_css(
        &self,
        inherited: &InlineStyle,
        tag: &str,
        attrs: &[(String, String)],
        css: &HashMap<String, String>,
    ) -> InlineStyle {
        let mut st = inherited.clone();
        match tag {
            "b" | "strong" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "th" => st.bold = true,
            "i" | "em" => st.italic = true,
            "u" | "ins" => st.underline = true,
            "s" | "strike" | "del" => st.strikethrough = true,
            "code" | "kbd" | "samp" | "tt" => st.code = true,
            "small" | "sub" | "sup" => st.small = true,
            "a" => {
                if let Some(raw_href) = attr_val(attrs, "href")
                    && !raw_href.trim().is_empty()
                {
                    st.link_href = Some(resolve_relative_url(self.base_url, raw_href));
                }
            }
            _ => {}
        }
        if css_is_bold(css) {
            st.bold = true;
        }
        if css.get("font-style").is_some_and(|v| v.contains("italic")) {
            st.italic = true;
        }
        if let Some(td) = css.get("text-decoration") {
            let tdl = td.to_ascii_lowercase();
            if tdl.contains("none") {
                st.no_underline = true;
                st.underline = false;
            } else if tdl.contains("underline") {
                st.underline = true;
            }
            if tdl.contains("line-through") {
                st.strikethrough = true;
            }
        }
        if let Some(c) = css.get("color").and_then(|v| parse_css_color(v)) {
            st.color = Some(c);
        }
        let is_btn_like = tag == "button"
            || attr_val(attrs, "class")
                .is_some_and(|c| c.split_whitespace().any(|tok| matches!(tok, "btn" | "brand-tag" | "pill" | "badge")));
        if is_btn_like || (tag == "a" && (css.contains_key("background") || css.contains_key("background-color"))) {
            if let Some(bg) = css
                .get("background-color")
                .and_then(|v| parse_css_color(v))
                .or_else(|| css.get("background").and_then(|v| parse_css_color(v)))
            {
                st.bg_color = Some(bg);
                st.button_padding = true;
                st.no_underline = true;
            }
            if let Some(bc) = css
                .get("border-color")
                .and_then(|v| parse_css_color(v))
                .or_else(|| css.get("border").and_then(|v| parse_css_color(v)))
            {
                st.border_color = Some(bc);
                st.button_padding = true;
            }
        }
        st
    }

    fn collect_inline_children(
        &mut self,
        nodes: &[RawNode],
        inherited: &InlineStyle,
        out: &mut Vec<InlineSpan>,
    ) {
        for n in nodes {
            match n {
                RawNode::Text(t) => {
                    let c = collapse_whitespace(t);
                    if !c.is_empty() {
                        push_merged_span(out, c, inherited.clone());
                    }
                }
                RawNode::Element {
                    tag,
                    attrs,
                    children,
                } => {
                    if tag == "br" {
                        push_merged_span(out, "\n".to_string(), inherited.clone());
                        continue;
                    }
                    if is_decorative_aria_hidden(tag, attrs, n.plain_text().trim().len()) {
                        continue;
                    }
                    self.stack.push((tag.clone(), attrs.clone()));
                    let css = compute_element_css(
                        self.sheet,
                        &self.stack,
                        attr_val(attrs, "style"),
                        self.vars,
                    );
                    if css_hides_element(tag, attrs, &css) {
                        self.stack.pop();
                        continue;
                    }
                    self.record_id_element(tag, attrs, n);
                    let st = self.apply_inline_css(inherited, tag, attrs, &css);
                    if tag == "a"
                        && let Some(ref href) = st.link_href
                    {
                        self.doc.links.push(DomLink {
                            href: href.clone(),
                            text: collapse_whitespace(&n.plain_text()).trim().to_string(),
                            id: attr_val(attrs, "id").unwrap_or("").to_string(),
                        });
                    }
                    if tag == "img" {
                        let (src, alt, w, h) = self.extract_img_meta(attrs, &css);
                        if !src.is_empty() {
                            self.doc.images.push(DomImage {
                                src,
                                alt: alt.clone(),
                                id: attr_val(attrs, "id").unwrap_or("").to_string(),
                                width: w,
                                height: h,
                            });
                            if !alt.is_empty() {
                                push_merged_span(out, format!("[{alt}]"), st);
                            }
                        }
                    } else {
                        self.collect_inline_children(children, &st, out);
                    }
                    self.stack.pop();
                }
            }
        }
    }

    fn collect_pre_spans(
        &mut self,
        nodes: &[RawNode],
        inherited: &InlineStyle,
        out: &mut Vec<InlineSpan>,
    ) {
        for n in nodes {
            match n {
                RawNode::Text(t) => {
                    if !t.is_empty() {
                        let mut st = inherited.clone();
                        st.code = true;
                        out.push(InlineSpan {
                            text: t.clone(),
                            style: st,
                        });
                    }
                }
                RawNode::Element {
                    tag,
                    attrs,
                    children,
                } => {
                    if tag == "br" {
                        out.push(InlineSpan {
                            text: "\n".to_string(),
                            style: inherited.clone(),
                        });
                        continue;
                    }
                    self.stack.push((tag.clone(), attrs.clone()));
                    let css = compute_element_css(
                        self.sheet,
                        &self.stack,
                        attr_val(attrs, "style"),
                        self.vars,
                    );
                    if !css_hides_element(tag, attrs, &css) {
                        let st = self.apply_inline_css(inherited, tag, attrs, &css);
                        self.collect_pre_spans(children, &st, out);
                    }
                    self.stack.pop();
                }
            }
        }
    }

    fn extract_img_meta(
        &self,
        attrs: &[(String, String)],
        css: &HashMap<String, String>,
    ) -> (String, String, Option<u32>, Option<u32>) {
        let mut raw_src = attr_val(attrs, "src")
            .or_else(|| attr_val(attrs, "data-src"))
            .unwrap_or("")
            .trim()
            .to_string();
        if raw_src.is_empty()
            && let Some(srcset) = attr_val(attrs, "srcset")
            && let Some(first) = srcset.split(',').next()
        {
            raw_src = first.split_whitespace().next().unwrap_or("").to_string();
        }
        let resolved_src = if raw_src.is_empty() {
            String::new()
        } else {
            resolve_relative_url(self.base_url, &raw_src)
        };
        let alt = attr_val(attrs, "alt").unwrap_or("").trim().to_string();
        let width = attr_val(attrs, "width")
            .and_then(parse_px_dim)
            .or_else(|| css.get("width").and_then(|v| parse_css_length_px(v)).filter(|&v| v > 0.0).map(|v| v as u32));
        let height = attr_val(attrs, "height")
            .and_then(parse_px_dim)
            .or_else(|| css.get("height").and_then(|v| parse_css_length_px(v)).filter(|&v| v > 0.0).map(|v| v as u32))
            .or_else(|| css.get("max-height").and_then(|v| parse_css_length_px(v)).filter(|&v| v > 0.0).map(|v| v as u32));
        (resolved_src, alt, width, height)
    }

    fn build_image_block(
        &mut self,
        attrs: &[(String, String)],
        css: &HashMap<String, String>,
        link_href: Option<String>,
    ) -> Option<DocBlock> {
        let (src, alt, width, height) = self.extract_img_meta(attrs, css);
        if src.is_empty() {
            return None;
        }
        self.doc.images.push(DomImage {
            src: src.clone(),
            alt: alt.clone(),
            id: attr_val(attrs, "id").unwrap_or("").to_string(),
            width,
            height,
        });
        Some(DocBlock::Image {
            src,
            alt,
            link_href: link_href.filter(|h| !h.is_empty()),
            width_hint: width,
            height_hint: height,
        })
    }

    fn build_table_block(
        &mut self,
        nodes: &[RawNode],
        inherited: &InlineStyle,
    ) -> Option<DocBlock> {
        let mut headers: Vec<Vec<InlineSpan>> = Vec::new();
        let mut rows: Vec<Vec<Vec<InlineSpan>>> = Vec::new();
        let mut tr_nodes: Vec<&[RawNode]> = Vec::new();
        collect_table_rows(nodes, &mut tr_nodes);
        for tr_kids in tr_nodes {
            let mut is_hdr_row = false;
            let mut row_cells: Vec<Vec<InlineSpan>> = Vec::new();
            for cell in tr_kids {
                if let RawNode::Element {
                    tag,
                    attrs,
                    children,
                } = cell
                    && (tag == "th" || tag == "td")
                {
                    if tag == "th" {
                        is_hdr_row = true;
                    }
                    let mut cst = inherited.clone();
                    if tag == "th" {
                        cst.bold = true;
                    }
                    self.stack.push((tag.clone(), attrs.clone()));
                    let mut spans = Vec::new();
                    self.collect_inline_children(children, &cst, &mut spans);
                    trim_inline_spans(&mut spans);
                    self.stack.pop();
                    row_cells.push(spans);
                }
            }
            if !row_cells.is_empty() {
                if is_hdr_row && headers.is_empty() {
                    headers = row_cells;
                } else {
                    rows.push(row_cells);
                }
            }
        }
        if headers.is_empty() && rows.is_empty() {
            None
        } else {
            Some(DocBlock::Table { headers, rows })
        }
    }

    fn build_form_control(
        &mut self,
        tag: &str,
        attrs: &[(String, String)],
        children: &[RawNode],
    ) -> Option<DocBlock> {
        let fidx = if let Some(idx) = self.active_form_idx {
            idx
        } else {
            self.doc.forms.push(DomForm {
                id: String::new(),
                name: String::new(),
                action: self.base_url.to_string(),
                method: "GET".to_string(),
                fields: Vec::new(),
            });
            let idx = self.doc.forms.len() - 1;
            self.active_form_idx = Some(idx);
            idx
        };

        let fname = attr_val(attrs, "name")
            .or_else(|| attr_val(attrs, "id"))
            .unwrap_or("")
            .to_string();
        let fid = attr_val(attrs, "id").unwrap_or("").to_string();
        let val = attr_val(attrs, "value").unwrap_or("").to_string();

        let (kind, field_val, checked, hidden) = match tag {
            "textarea" => {
                let rows = attr_val(attrs, "rows")
                    .and_then(|r| r.parse::<usize>().ok())
                    .unwrap_or(3)
                    .clamp(2, 12);
                let mut text = String::new();
                for c in children {
                    text.push_str(&c.plain_text());
                }
                (FormFieldKind::TextArea { rows }, text, false, false)
            }
            "select" => {
                let mut options = Vec::new();
                let mut sel_val = None;
                for c in children {
                    if let RawNode::Element {
                        tag: ct,
                        attrs: cattrs,
                        children: ckids,
                    } = c
                        && ct == "option"
                    {
                        let mut lbl = String::new();
                        for ck in ckids {
                            lbl.push_str(&ck.plain_text());
                        }
                        let lbl = collapse_whitespace(&lbl).trim().to_string();
                        let oval = attr_val(cattrs, "value")
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| lbl.clone());
                        if cattrs.iter().any(|(k, _)| k == "selected") {
                            sel_val = Some(oval.clone());
                        }
                        options.push((oval, if lbl.is_empty() { "(empty)".to_string() } else { lbl }));
                    }
                }
                let init = sel_val
                    .or_else(|| options.first().map(|(v, _)| v.clone()))
                    .unwrap_or_default();
                (FormFieldKind::Select { options }, init, false, false)
            }
            "button" => {
                let mut lbl = String::new();
                for c in children {
                    lbl.push_str(&c.plain_text());
                }
                let lbl = collapse_whitespace(&lbl).trim().to_string();
                let label = if lbl.is_empty() { "Submit".to_string() } else { lbl };
                let btype = attr_val(attrs, "type").unwrap_or("submit").to_ascii_lowercase();
                let k = if btype == "reset" {
                    FormFieldKind::ResetButton { label }
                } else {
                    FormFieldKind::SubmitButton { label }
                };
                (k, val, false, false)
            }
            _ => {
                // <input>
                let itype = attr_val(attrs, "type")
                    .unwrap_or("text")
                    .trim()
                    .to_ascii_lowercase();
                let placeholder = attr_val(attrs, "placeholder").unwrap_or("").to_string();
                let chk = attrs.iter().any(|(k, _)| k == "checked");
                match itype.as_str() {
                    "hidden" => (
                        FormFieldKind::TextInput {
                            password: false,
                            placeholder: String::new(),
                        },
                        val,
                        false,
                        true,
                    ),
                    "password" => (
                        FormFieldKind::TextInput {
                            password: true,
                            placeholder,
                        },
                        val,
                        false,
                        false,
                    ),
                    "checkbox" | "radio" => (FormFieldKind::Checkbox, val, chk, false),
                    "submit" | "image" => (
                        FormFieldKind::SubmitButton {
                            label: if val.is_empty() { "Submit".to_string() } else { val.clone() },
                        },
                        val,
                        false,
                        false,
                    ),
                    "reset" => (
                        FormFieldKind::ResetButton {
                            label: if val.is_empty() { "Reset".to_string() } else { val.clone() },
                        },
                        val,
                        false,
                        false,
                    ),
                    "button" => (
                        FormFieldKind::SubmitButton {
                            label: if val.is_empty() { "Button".to_string() } else { val.clone() },
                        },
                        val,
                        false,
                        false,
                    ),
                    _ => (
                        FormFieldKind::TextInput {
                            password: false,
                            placeholder,
                        },
                        val,
                        false,
                        false,
                    ),
                }
            }
        };

        self.doc.forms[fidx].fields.push(DomFormField {
            name: fname,
            id: fid,
            kind,
            value: field_val.clone(),
            default_value: field_val,
            checked,
            default_checked: checked,
            hidden,
        });
        if hidden {
            None
        } else {
            Some(DocBlock::FormControl {
                form_idx: fidx,
                field_idx: self.doc.forms[fidx].fields.len() - 1,
            })
        }
    }
}

fn collect_table_rows<'a>(nodes: &'a [RawNode], out: &mut Vec<&'a [RawNode]>) {
    for n in nodes {
        if let RawNode::Element { tag, children, .. } = n {
            if tag == "tr" {
                out.push(children.as_slice());
            } else if matches!(tag.as_str(), "thead" | "tbody" | "tfoot") {
                collect_table_rows(children, out);
            }
        }
    }
}

pub fn parse_html_document(html: &str, page_url: &str) -> ParsedDocument {
    parse_html_document_with_css(html, page_url, "")
}

pub fn parse_html_document_with_css(
    html: &str,
    page_url: &str,
    external_css: &str,
) -> ParsedDocument {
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

    let (dom_roots, title, inline_css) = build_raw_dom(tokens);
    let html_attrs = find_element_attrs(&dom_roots, "html").unwrap_or(&[]).to_vec();
    let body_attrs = find_element_attrs(&dom_roots, "body").unwrap_or(&[]).to_vec();
    let prefers_dark = attr_val(&html_attrs, "data-theme")
        .or_else(|| attr_val(&body_attrs, "data-theme"))
        .is_some_and(|t| t.eq_ignore_ascii_case("dark"));

    let mut combined_css = String::with_capacity(external_css.len() + inline_css.len() + 1);
    combined_css.push_str(external_css);
    combined_css.push('\n');
    combined_css.push_str(&inline_css);
    let sheet = parse_css_stylesheet(&combined_css, CSS_VIEWPORT_WIDTH, prefers_dark);
    let vars = collect_css_vars(&sheet, &html_attrs, &body_attrs);

    // Resolve page-level background, text, and link colors
    let mut page_style = PageVisualStyle::default();
    let html_stack = vec![("html".to_string(), html_attrs.clone())];
    let body_stack = vec![
        ("html".to_string(), html_attrs.clone()),
        ("body".to_string(), body_attrs.clone()),
    ];
    let html_css = compute_element_css(&sheet, &html_stack, attr_val(&html_attrs, "style"), &vars);
    let body_css = compute_element_css(&sheet, &body_stack, attr_val(&body_attrs, "style"), &vars);
    if let Some(bg) = body_css
        .get("background-color")
        .and_then(|v| parse_css_color(v))
        .or_else(|| body_css.get("background").and_then(|v| parse_css_color(v)))
        .or_else(|| html_css.get("background-color").and_then(|v| parse_css_color(v)))
        .or_else(|| html_css.get("background").and_then(|v| parse_css_color(v)))
    {
        page_style.bg_color = bg;
        page_style.explicit_bg = true;
    }
    if let Some(tc) = body_css
        .get("color")
        .and_then(|v| parse_css_color(v))
        .or_else(|| html_css.get("color").and_then(|v| parse_css_color(v)))
    {
        page_style.text_color = tc;
    } else if page_style.explicit_bg {
        let lum = (page_style.bg_color[0] as u32 * 299
            + page_style.bg_color[1] as u32 * 587
            + page_style.bg_color[2] as u32 * 114)
            / 1000;
        if lum < 120 {
            page_style.text_color = [237, 240, 244, 255];
        }
    }
    let a_stack = vec![
        ("html".to_string(), html_attrs),
        ("body".to_string(), body_attrs),
        ("a".to_string(), Vec::new()),
    ];
    let a_css = compute_element_css(&sheet, &a_stack, None, &vars);
    if let Some(lc) = a_css.get("color").and_then(|v| parse_css_color(v)) {
        page_style.link_color = lc;
    } else if page_style.explicit_bg {
        let lum = (page_style.bg_color[0] as u32 * 299
            + page_style.bg_color[1] as u32 * 587
            + page_style.bg_color[2] as u32 * 114)
            / 1000;
        if lum < 120 {
            page_style.link_color = [124, 181, 236, 255];
        }
    }

    let mut doc = ParsedDocument {
        url: page_url.to_string(),
        base_url: base_url.clone(),
        title,
        domain,
        cookie: String::new(),
        raw_html: html.to_string(),
        body_inner_html: extract_body_inner_html(html),
        body_inner_text: String::new(),
        page_style,
        blocks: Vec::new(),
        links: Vec::new(),
        images: Vec::new(),
        forms: Vec::new(),
        element_order: Vec::new(),
        elements_by_id: HashMap::new(),
    };

    let mut blocks = Vec::new();
    let plain_lines = {
        let mut walker = WalkCtx {
            sheet: &sheet,
            vars: &vars,
            base_url: &base_url,
            doc: &mut doc,
            seen_ids: HashSet::new(),
            stack: Vec::new(),
            plain_lines: Vec::new(),
            active_form_idx: None,
            list_depth: 0,
            ordered_counters: Vec::new(),
        };
        walker.walk_nodes(&dom_roots, &InlineStyle::default(), &mut blocks);
        walker.plain_lines
    };
    doc.blocks = blocks;
    doc.body_inner_text = plain_lines.join("\n");
    doc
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
        && a.color == b.color
        && a.bg_color == b.bg_color
        && a.border_color == b.border_color
        && a.button_padding == b.button_padding
        && a.no_underline == b.no_underline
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
