use crate::error::RuntimeError;
use crate::value::{ArrayBounds, ObjectRef, Shared, Variant, VbArray, shared};
use aes::cipher::block_padding::Pkcs7;
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyInit, KeyIvInit};
use aes::{Aes128, Aes192, Aes256};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD as B64_STD, URL_SAFE_NO_PAD as B64_URL};
use flate2::Compression;
use flate2::read::{DeflateDecoder, GzDecoder};
use flate2::write::{DeflateEncoder, GzEncoder};
use hmac::{Hmac, Mac};
use md5::Md5;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha384, Sha512};
use std::io::{BufRead, BufReader, Read, Write};
use ureq::ResponseExt;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use wb_compiler::VarTypeSpec;

type HmacSha256 = Hmac<Sha256>;
type HmacSha384 = Hmac<Sha384>;
type HmacSha512 = Hmac<Sha512>;
type HmacSha1 = Hmac<Sha1>;
type HmacMd5 = Hmac<Md5>;

const WOLFKIT_VERSION: &str = "1.0.0 (Wolf Basic Native Component Engine)";

#[derive(Clone)]
pub struct WolfComponentInstance {
    pub last_success: bool,
    pub last_error: String,
    pub kind: WolfComponentKind,
}

impl std::fmt::Debug for WolfComponentInstance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WolfComponentInstance")
            .field("class", &self.class_name())
            .field("last_success", &self.last_success)
            .finish()
    }
}

#[derive(Clone)]
pub enum WolfComponentKind {
    Global {
        default_utf8: bool,
        verbose_logging: bool,
    },
    StringBuilder {
        buf: String,
    },
    BinData {
        bytes: Vec<u8>,
    },
    JsonObject {
        value: serde_json::Value,
        emit_compact: bool,
    },
    JsonArray {
        items: Vec<serde_json::Value>,
        emit_compact: bool,
    },
    Crypt(Box<WolfCryptState>),
    Jwt {
        auto_compact: bool,
    },
    Http(Box<WolfHttpState>),
    HttpRequest(Box<WolfHttpReqState>),
    HttpResponse(Box<WolfHttpRespState>),
    Zip(Box<WolfZipState>),
    ZipEntry(Box<ZipEntryItem>),
    Gzip {
        filename: String,
    },
    Csv(Box<WolfCsvState>),
    Xml(Box<WolfXmlNode>),
    Ftp(Box<WolfFtpState>),
    MailMan(Box<WolfMailManState>),
    Email(Box<WolfEmailState>),
}

#[derive(Clone)]
pub struct WolfCryptState {
    pub crypt_algorithm: String,
    pub cipher_mode: String,
    pub key_length: usize,
    pub padding_scheme: i64,
    pub encoding_mode: String,
    pub hash_algorithm: String,
    pub charset: String,
    pub secret_key: Vec<u8>,
    pub iv: Vec<u8>,
    pub mac_key: Vec<u8>,
}

impl Default for WolfCryptState {
    fn default() -> Self {
        Self {
            crypt_algorithm: "aes".to_string(),
            cipher_mode: "cbc".to_string(),
            key_length: 256,
            padding_scheme: 0,
            encoding_mode: "hex".to_string(),
            hash_algorithm: "sha256".to_string(),
            charset: "utf-8".to_string(),
            secret_key: vec![0u8; 32],
            iv: vec![0u8; 16],
            mac_key: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub struct WolfHttpState {
    pub headers: Vec<(String, String)>,
    pub user_agent: String,
    pub accept: String,
    pub auth_token: String,
    pub login: String,
    pub password: String,
    pub basic_auth: bool,
    pub connect_timeout: u64,
    pub read_timeout: u64,
    pub follow_redirects: bool,
    pub last_status: i32,
    pub last_status_text: String,
    pub last_header: String,
    pub was_redirected: bool,
    pub final_redirect_url: String,
}

impl Default for WolfHttpState {
    fn default() -> Self {
        Self {
            headers: Vec::new(),
            user_agent: "WolfBasic-WolfHttp/1.0 (+https://wolfbasic.com)".to_string(),
            accept: "*/*".to_string(),
            auth_token: String::new(),
            login: String::new(),
            password: String::new(),
            basic_auth: false,
            connect_timeout: 30,
            read_timeout: 30,
            follow_redirects: true,
            last_status: 0,
            last_status_text: String::new(),
            last_header: String::new(),
            was_redirected: false,
            final_redirect_url: String::new(),
        }
    }
}

#[derive(Clone)]
pub struct WolfHttpReqState {
    pub http_verb: String,
    pub path: String,
    pub content_type: String,
    pub headers: Vec<(String, String)>,
    pub params: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Default for WolfHttpReqState {
    fn default() -> Self {
        Self {
            http_verb: "GET".to_string(),
            path: "/".to_string(),
            content_type: "application/x-www-form-urlencoded".to_string(),
            headers: Vec::new(),
            params: Vec::new(),
            body: Vec::new(),
        }
    }
}

#[derive(Clone, Default)]
pub struct WolfHttpRespState {
    pub status_code: i32,
    pub status_line: String,
    pub status_text: String,
    pub domain: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Clone, Default)]
pub struct ZipEntryItem {
    pub file_name: String,
    pub data: Vec<u8>,
    pub is_dir: bool,
}

#[derive(Clone, Default)]
pub struct WolfZipState {
    pub file_name: String,
    pub entries: Vec<ZipEntryItem>,
}

#[derive(Clone)]
pub struct WolfCsvState {
    pub has_column_names: bool,
    pub delimiter: char,
    pub column_names: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Default for WolfCsvState {
    fn default() -> Self {
        Self {
            has_column_names: false,
            delimiter: ',',
            column_names: Vec::new(),
            rows: Vec::new(),
        }
    }
}

#[derive(Clone, Default)]
pub struct WolfXmlNode {
    pub tag: String,
    pub content: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<WolfXmlNode>,
}

#[derive(Clone)]
pub struct WolfFtpState {
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub ssl: bool,
    pub auth_tls: bool,
    pub passive: bool,
    pub connected: bool,
    pub remote_dir: String,
}

impl Default for WolfFtpState {
    fn default() -> Self {
        Self {
            hostname: String::new(),
            port: 21,
            username: "anonymous".to_string(),
            password: "guest".to_string(),
            ssl: false,
            auth_tls: false,
            passive: true,
            connected: false,
            remote_dir: "/".to_string(),
        }
    }
}

#[derive(Clone)]
pub struct WolfMailManState {
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_username: String,
    pub smtp_password: String,
    pub smtp_ssl: bool,
    pub start_tls: bool,
}

impl Default for WolfMailManState {
    fn default() -> Self {
        Self {
            smtp_host: String::new(),
            smtp_port: 587,
            smtp_username: String::new(),
            smtp_password: String::new(),
            smtp_ssl: false,
            start_tls: true,
        }
    }
}

#[derive(Clone, Default)]
pub struct EmailAttachment {
    pub filename: String,
    pub content_type: String,
    pub data: Vec<u8>,
}

#[derive(Clone, Default)]
pub struct WolfEmailState {
    pub subject: String,
    pub body: String,
    pub html_body: String,
    pub from: String,
    pub reply_to: String,
    pub to_list: Vec<(String, String)>,
    pub cc_list: Vec<(String, String)>,
    pub bcc_list: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub attachments: Vec<EmailAttachment>,
}

pub fn try_create_wolf_component(type_or_prog_id: &str) -> Option<Shared<WolfComponentInstance>> {
    let norm = normalize_wolf_type_name(type_or_prog_id)?;
    let kind = match norm {
        "global" => WolfComponentKind::Global {
            default_utf8: true,
            verbose_logging: false,
        },
        "stringbuilder" => WolfComponentKind::StringBuilder {
            buf: String::new(),
        },
        "bindata" => WolfComponentKind::BinData { bytes: Vec::new() },
        "jsonobject" => WolfComponentKind::JsonObject {
            value: serde_json::Value::Object(serde_json::Map::new()),
            emit_compact: true,
        },
        "jsonarray" => WolfComponentKind::JsonArray {
            items: Vec::new(),
            emit_compact: true,
        },
        "crypt" => WolfComponentKind::Crypt(Box::default()),
        "jwt" => WolfComponentKind::Jwt { auto_compact: true },
        "http" => WolfComponentKind::Http(Box::default()),
        "httprequest" => WolfComponentKind::HttpRequest(Box::default()),
        "httpresponse" => WolfComponentKind::HttpResponse(Box::default()),
        "zip" => WolfComponentKind::Zip(Box::default()),
        "zipentry" => WolfComponentKind::ZipEntry(Box::default()),
        "gzip" => WolfComponentKind::Gzip {
            filename: String::new(),
        },
        "csv" => WolfComponentKind::Csv(Box::default()),
        "xml" => WolfComponentKind::Xml(Box::new(WolfXmlNode {
            tag: "root".to_string(),
            ..Default::default()
        })),
        "ftp" => WolfComponentKind::Ftp(Box::default()),
        "mailman" => WolfComponentKind::MailMan(Box::default()),
        "email" => WolfComponentKind::Email(Box::default()),
        _ => return None,
    };
    Some(shared(WolfComponentInstance {
        last_success: true,
        last_error: String::new(),
        kind,
    }))
}

pub fn is_wolf_component_type(raw: &str) -> bool {
    normalize_wolf_type_name(raw).is_some()
}

pub fn normalize_wolf_type_name(raw: &str) -> Option<&'static str> {
    let low = raw.trim().to_ascii_lowercase();
    let short = if let Some(rest) = low.strip_prefix("wolf.") {
        rest
    } else if let Some(rest) = low.strip_prefix("wolfkit.") {
        rest
    } else {
        let rest = low.strip_prefix("wolf")?;
        if rest.is_empty() {
            return None;
        }
        rest
    };

    match short {
        "global" => Some("global"),
        "stringbuilder" | "sb" => Some("stringbuilder"),
        "bindata" | "bd" => Some("bindata"),
        "jsonobject" | "json" => Some("jsonobject"),
        "jsonarray" => Some("jsonarray"),
        "crypt" | "crypt2" => Some("crypt"),
        "jwt" => Some("jwt"),
        "http" => Some("http"),
        "httprequest" => Some("httprequest"),
        "httpresponse" => Some("httpresponse"),
        "zip" => Some("zip"),
        "zipentry" => Some("zipentry"),
        "gzip" => Some("gzip"),
        "csv" => Some("csv"),
        "xml" => Some("xml"),
        "ftp" | "ftp2" => Some("ftp"),
        "mailman" | "smtp" => Some("mailman"),
        "email" => Some("email"),
        _ => None,
    }
}

impl WolfComponentInstance {
    pub fn class_name(&self) -> &'static str {
        match &self.kind {
            WolfComponentKind::Global { .. } => "WolfGlobal",
            WolfComponentKind::StringBuilder { .. } => "WolfStringBuilder",
            WolfComponentKind::BinData { .. } => "WolfBinData",
            WolfComponentKind::JsonObject { .. } => "WolfJsonObject",
            WolfComponentKind::JsonArray { .. } => "WolfJsonArray",
            WolfComponentKind::Crypt(_) => "WolfCrypt",
            WolfComponentKind::Jwt { .. } => "WolfJwt",
            WolfComponentKind::Http(_) => "WolfHttp",
            WolfComponentKind::HttpRequest(_) => "WolfHttpRequest",
            WolfComponentKind::HttpResponse(_) => "WolfHttpResponse",
            WolfComponentKind::Zip(_) => "WolfZip",
            WolfComponentKind::ZipEntry(_) => "WolfZipEntry",
            WolfComponentKind::Gzip { .. } => "WolfGzip",
            WolfComponentKind::Csv(_) => "WolfCsv",
            WolfComponentKind::Xml(_) => "WolfXml",
            WolfComponentKind::Ftp(_) => "WolfFtp",
            WolfComponentKind::MailMan(_) => "WolfMailMan",
            WolfComponentKind::Email(_) => "WolfEmail",
        }
    }

    fn ok(&mut self) -> Variant {
        self.last_success = true;
        self.last_error.clear();
        Variant::Long(1)
    }

    fn fail(&mut self, msg: impl Into<String>) -> Variant {
        self.last_success = false;
        self.last_error = msg.into();
        Variant::Long(0)
    }

    fn fail_str(&mut self, msg: impl Into<String>) -> Variant {
        self.last_success = false;
        self.last_error = msg.into();
        Variant::String(String::new())
    }

    fn fail_obj(&mut self, msg: impl Into<String>) -> Variant {
        self.last_success = false;
        self.last_error = msg.into();
        Variant::Object(None)
    }

    pub fn call_or_get(&mut self, member: &str, args: &[Variant]) -> Result<Variant, RuntimeError> {
        let low = member.to_ascii_lowercase();
        match low.as_str() {
            "lastmethodsuccess" => {
                return Ok(Variant::Long(if self.last_success { 1 } else { 0 }));
            }
            "lasterrortext" => return Ok(Variant::String(self.last_error.clone())),
            "version" => return Ok(Variant::String(WOLFKIT_VERSION.to_string())),
            "unlockcomponent" | "unlockbundle" => return Ok(self.ok()),
            _ => {}
        }

        match &mut self.kind {
            WolfComponentKind::Global {
                default_utf8,
                verbose_logging,
            } => match low.as_str() {
                "unlockstatus" => Ok(Variant::Long(2)),
                "defaultutf8" => Ok(Variant::Bool(*default_utf8)),
                "verboselogging" => Ok(Variant::Bool(*verbose_logging)),
                _ => Err(RuntimeError::invalid_proc_call(format!(
                    "Unknown WolfGlobal member `{member}`"
                ))),
            },

            WolfComponentKind::StringBuilder { buf } => {
                let res = match low.as_str() {
                    "__default__" | "getasstring" | "text" => {
                        let out = buf.clone();
                        self.last_success = true;
                        Variant::String(out)
                    }
                    "length" => Variant::Long(buf.chars().count() as i32),
                    "isempty" => Variant::Bool(buf.is_empty()),
                    "clear" => {
                        buf.clear();
                        self.ok()
                    }
                    "append" => {
                        let s = arg_str(args, 0);
                        buf.push_str(&s);
                        self.ok()
                    }
                    "appendline" => {
                        let s = arg_str(args, 0);
                        let crlf = arg_bool(args, 1, true);
                        buf.push_str(&s);
                        buf.push_str(if crlf { "\r\n" } else { "\n" });
                        self.ok()
                    }
                    "appendint" => {
                        let n = arg_i64(args, 0, 0);
                        buf.push_str(&n.to_string());
                        self.ok()
                    }
                    "appendsb" => {
                        let self_copy = match args.first() {
                            Some(Variant::Object(Some(ObjectRef::WolfComponent(inst))))
                                if inst.try_borrow().is_err() =>
                            {
                                Some(buf.clone())
                            }
                            other => extract_sb_text(other),
                        };
                        if let Some(other) = self_copy {
                            buf.push_str(&other);
                            self.ok()
                        } else {
                            self.fail("AppendSb expected a WolfStringBuilder object")
                        }
                    }
                    "prepend" => {
                        let mut s = arg_str(args, 0);
                        s.push_str(buf);
                        *buf = s;
                        self.ok()
                    }
                    "contains" => {
                        let needle = arg_str(args, 0);
                        let cs = arg_bool(args, 1, true);
                        let hit = if cs {
                            buf.contains(&needle)
                        } else {
                            buf.to_ascii_lowercase()
                                .contains(&needle.to_ascii_lowercase())
                        };
                        Variant::Bool(hit)
                    }
                    "startswith" => {
                        let needle = arg_str(args, 0);
                        let cs = arg_bool(args, 1, true);
                        let hit = if cs {
                            buf.starts_with(&needle)
                        } else {
                            buf.to_ascii_lowercase()
                                .starts_with(&needle.to_ascii_lowercase())
                        };
                        Variant::Bool(hit)
                    }
                    "endswith" => {
                        let needle = arg_str(args, 0);
                        let cs = arg_bool(args, 1, true);
                        let hit = if cs {
                            buf.ends_with(&needle)
                        } else {
                            buf.to_ascii_lowercase()
                                .ends_with(&needle.to_ascii_lowercase())
                        };
                        Variant::Bool(hit)
                    }
                    "replace" => {
                        let find = arg_str(args, 0);
                        let repl = arg_str(args, 1);
                        if find.is_empty() {
                            Variant::Long(0)
                        } else {
                            let count = buf.matches(&find).count() as i32;
                            *buf = buf.replace(&find, &repl);
                            Variant::Long(count)
                        }
                    }
                    "replacefirst" => {
                        let find = arg_str(args, 0);
                        let repl = arg_str(args, 1);
                        if !find.is_empty() && buf.contains(&find) {
                            *buf = buf.replacen(&find, &repl, 1);
                            self.ok()
                        } else {
                            Variant::Long(0)
                        }
                    }
                    "trim" => {
                        *buf = buf.trim().to_string();
                        self.ok()
                    }
                    "tolowercase" => {
                        *buf = buf.to_lowercase();
                        self.ok()
                    }
                    "touppercase" => {
                        *buf = buf.to_uppercase();
                        self.ok()
                    }
                    "tocrlf" => {
                        *buf = buf.replace("\r\n", "\n").replace('\n', "\r\n");
                        self.ok()
                    }
                    "tolf" => {
                        *buf = buf.replace("\r\n", "\n");
                        self.ok()
                    }
                    "getbetween" => {
                        let b = arg_str(args, 0);
                        let e = arg_str(args, 1);
                        let found = extract_between(buf, &b, &e).unwrap_or_default();
                        Variant::String(found)
                    }
                    "getafterbetween" => {
                        let after = arg_str(args, 0);
                        let b = arg_str(args, 1);
                        let e = arg_str(args, 2);
                        let sub = if after.is_empty() {
                            buf.as_str()
                        } else {
                            buf.find(&after)
                                .map(|idx| &buf[idx + after.len()..])
                                .unwrap_or("")
                        };
                        Variant::String(extract_between(sub, &b, &e).unwrap_or_default())
                    }
                    "encode" => {
                        let enc = arg_str(args, 0);
                        let encoded = encode_bytes(buf.as_bytes(), &enc);
                        *buf = encoded;
                        self.ok()
                    }
                    "decode" => {
                        let enc = arg_str(args, 0);
                        match decode_bytes(buf, &enc) {
                            Ok(raw) => {
                                *buf = String::from_utf8_lossy(&raw).to_string();
                                self.ok()
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    "loadfile" => {
                        let path = arg_str(args, 0);
                        match std::fs::read(&path) {
                            Ok(bytes) => {
                                *buf = String::from_utf8_lossy(&bytes).to_string();
                                self.ok()
                            }
                            Err(e) => self.fail(format!("LoadFile `{path}` failed: {e}")),
                        }
                    }
                    "writefile" => {
                        let path = arg_str(args, 0);
                        let emit_bom = arg_bool(args, 2, false);
                        let mut out = Vec::with_capacity(buf.len() + 3);
                        if emit_bom {
                            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
                        }
                        out.extend_from_slice(buf.as_bytes());
                        match std::fs::write(&path, out) {
                            Ok(()) => self.ok(),
                            Err(e) => self.fail(format!("WriteFile `{path}` failed: {e}")),
                        }
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfStringBuilder member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::BinData { bytes } => {
                let res = match low.as_str() {
                    "numbytes" => Variant::Long(bytes.len() as i32),
                    "clear" => {
                        bytes.clear();
                        self.ok()
                    }
                    "appendbinary" | "appendbd" => {
                        let b = match args.first() {
                            Some(Variant::Object(Some(ObjectRef::WolfComponent(inst))))
                                if inst.try_borrow().is_err() =>
                            {
                                bytes.clone()
                            }
                            other => variant_to_bytes(other),
                        };
                        bytes.extend_from_slice(&b);
                        self.ok()
                    }
                    "appendstring" => {
                        let s = arg_str(args, 0);
                        bytes.extend_from_slice(s.as_bytes());
                        self.ok()
                    }
                    "appendsb" => {
                        if let Some(s) = extract_sb_text(args.first()) {
                            bytes.extend_from_slice(s.as_bytes());
                            self.ok()
                        } else {
                            self.fail("AppendSb expected WolfStringBuilder")
                        }
                    }
                    "appendencoded" => {
                        let s = arg_str(args, 0);
                        let enc = arg_str(args, 1);
                        match decode_bytes(&s, &enc) {
                            Ok(decoded) => {
                                bytes.extend_from_slice(&decoded);
                                self.ok()
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    "appendbyte" => {
                        bytes.push((arg_i64(args, 0, 0) & 0xFF) as u8);
                        self.ok()
                    }
                    "appendint2" => {
                        let v = arg_i64(args, 0, 0) as i16;
                        let le = arg_bool(args, 1, true);
                        let arr = if le { v.to_le_bytes() } else { v.to_be_bytes() };
                        bytes.extend_from_slice(&arr);
                        self.ok()
                    }
                    "appendint4" => {
                        let v = arg_i64(args, 0, 0) as i32;
                        let le = arg_bool(args, 1, true);
                        let arr = if le { v.to_le_bytes() } else { v.to_be_bytes() };
                        bytes.extend_from_slice(&arr);
                        self.ok()
                    }
                    "loadfile" => {
                        let path = arg_str(args, 0);
                        match std::fs::read(&path) {
                            Ok(b) => {
                                *bytes = b;
                                self.ok()
                            }
                            Err(e) => self.fail(format!("LoadFile `{path}` failed: {e}")),
                        }
                    }
                    "appendfile" => {
                        let path = arg_str(args, 0);
                        match std::fs::read(&path) {
                            Ok(b) => {
                                bytes.extend_from_slice(&b);
                                self.ok()
                            }
                            Err(e) => self.fail(format!("AppendFile `{path}` failed: {e}")),
                        }
                    }
                    "writefile" => {
                        let path = arg_str(args, 0);
                        match std::fs::write(&path, &bytes) {
                            Ok(()) => self.ok(),
                            Err(e) => self.fail(format!("WriteFile `{path}` failed: {e}")),
                        }
                    }
                    "getbinary" => bytes_to_vb_array(bytes),
                    "getencoded" => {
                        let enc = arg_str(args, 0);
                        Variant::String(encode_bytes(bytes, &enc))
                    }
                    "getstring" => Variant::String(String::from_utf8_lossy(bytes).to_string()),
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfBinData member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::JsonObject {
                value,
                emit_compact,
            } => {
                let res = match low.as_str() {
                    "emitcompact" => Variant::Bool(*emit_compact),
                    "size" => Variant::Long(
                        value
                            .as_object()
                            .map(|m| m.len() as i32)
                            .unwrap_or(0),
                    ),
                    "clear" => {
                        *value = serde_json::Value::Object(serde_json::Map::new());
                        self.ok()
                    }
                    "load" => {
                        let raw = arg_str(args, 0);
                        match serde_json::from_str::<serde_json::Value>(&raw) {
                            Ok(v) => {
                                *value = v;
                                self.ok()
                            }
                            Err(e) => self.fail(format!("JSON parse error: {e}")),
                        }
                    }
                    "loadsb" => {
                        if let Some(raw) = extract_sb_text(args.first()) {
                            match serde_json::from_str::<serde_json::Value>(&raw) {
                                Ok(v) => {
                                    *value = v;
                                    self.ok()
                                }
                                Err(e) => self.fail(format!("JSON parse error: {e}")),
                            }
                        } else {
                            self.fail("LoadSb expected WolfStringBuilder")
                        }
                    }
                    "loadfile" => {
                        let path = arg_str(args, 0);
                        match std::fs::read_to_string(&path) {
                            Ok(raw) => match serde_json::from_str::<serde_json::Value>(&raw) {
                                Ok(v) => {
                                    *value = v;
                                    self.ok()
                                }
                                Err(e) => self.fail(format!("JSON parse error in `{path}`: {e}")),
                            },
                            Err(e) => self.fail(format!("LoadFile `{path}` failed: {e}")),
                        }
                    }
                    "emit" | "emitwithtabs" => {
                        let compact = if low == "emitwithtabs" {
                            false
                        } else {
                            *emit_compact
                        };
                        let out = if compact {
                            serde_json::to_string(value).unwrap_or_default()
                        } else {
                            serde_json::to_string_pretty(value).unwrap_or_default()
                        };
                        Variant::String(out)
                    }
                    "emitsb" => {
                        let out = if *emit_compact {
                            serde_json::to_string(value).unwrap_or_default()
                        } else {
                            serde_json::to_string_pretty(value).unwrap_or_default()
                        };
                        if push_into_sb(args.first(), &out) {
                            self.ok()
                        } else {
                            self.fail("EmitSb expected WolfStringBuilder")
                        }
                    }
                    "writefile" => {
                        let path = arg_str(args, 0);
                        let out = if *emit_compact {
                            serde_json::to_string(value).unwrap_or_default()
                        } else {
                            serde_json::to_string_pretty(value).unwrap_or_default()
                        };
                        match std::fs::write(&path, out) {
                            Ok(()) => self.ok(),
                            Err(e) => self.fail(format!("WriteFile `{path}` failed: {e}")),
                        }
                    }
                    "hasmember" => {
                        let path = arg_str(args, 0);
                        Variant::Bool(json_get_path(value, &path).is_some())
                    }
                    "indexof" => {
                        let name = arg_str(args, 0);
                        let idx = value
                            .as_object()
                            .and_then(|m| m.keys().position(|k| k == &name))
                            .map(|i| i as i32)
                            .unwrap_or(-1);
                        Variant::Long(idx)
                    }
                    "nameat" => {
                        let idx = arg_i64(args, 0, -1);
                        let s = if idx >= 0 {
                            value
                                .as_object()
                                .and_then(|m| m.keys().nth(idx as usize))
                                .cloned()
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        Variant::String(s)
                    }
                    "stringat" => {
                        let idx = arg_i64(args, 0, -1);
                        let s = if idx >= 0 {
                            value
                                .as_object()
                                .and_then(|m| m.values().nth(idx as usize))
                                .map(json_val_to_string)
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        Variant::String(s)
                    }
                    "intat" => {
                        let idx = arg_i64(args, 0, -1);
                        let n = if idx >= 0 {
                            value
                                .as_object()
                                .and_then(|m| m.values().nth(idx as usize))
                                .map(json_val_to_i64)
                                .unwrap_or(0)
                        } else {
                            0
                        };
                        Variant::Long(n as i32)
                    }
                    "boolat" => {
                        let idx = arg_i64(args, 0, -1);
                        let b = if idx >= 0 {
                            value
                                .as_object()
                                .and_then(|m| m.values().nth(idx as usize))
                                .map(json_val_to_bool)
                                .unwrap_or(false)
                        } else {
                            false
                        };
                        Variant::Bool(b)
                    }
                    "stringof" => {
                        let path = arg_str(args, 0);
                        let s = json_get_path(value, &path)
                            .map(json_val_to_string)
                            .unwrap_or_default();
                        Variant::String(s)
                    }
                    "intof" => {
                        let path = arg_str(args, 0);
                        let n = json_get_path(value, &path)
                            .map(json_val_to_i64)
                            .unwrap_or(0);
                        Variant::Long(n as i32)
                    }
                    "boolof" => {
                        let path = arg_str(args, 0);
                        let b = json_get_path(value, &path)
                            .map(json_val_to_bool)
                            .unwrap_or(false);
                        Variant::Bool(b)
                    }
                    "doubleof" | "floatof" => {
                        let path = arg_str(args, 0);
                        let d = json_get_path(value, &path)
                            .map(json_val_to_f64)
                            .unwrap_or(0.0);
                        Variant::Double(d)
                    }
                    "sizeofarray" => {
                        let path = arg_str(args, 0);
                        let sz = json_get_path(value, &path)
                            .and_then(|v| v.as_array())
                            .map(|a| a.len() as i32)
                            .unwrap_or(-1);
                        Variant::Long(sz)
                    }
                    "updatestring" => {
                        let path = arg_str(args, 0);
                        let val = arg_str(args, 1);
                        json_set_path(value, &path, serde_json::Value::String(val));
                        self.ok()
                    }
                    "updateint" => {
                        let path = arg_str(args, 0);
                        let val = arg_i64(args, 1, 0);
                        json_set_path(value, &path, serde_json::json!(val));
                        self.ok()
                    }
                    "updatebool" => {
                        let path = arg_str(args, 0);
                        let val = arg_bool(args, 1, false);
                        json_set_path(value, &path, serde_json::Value::Bool(val));
                        self.ok()
                    }
                    "updatenumber" => {
                        let path = arg_str(args, 0);
                        let raw = arg_str(args, 1);
                        let jv = raw
                            .parse::<i64>()
                            .map(|n| serde_json::json!(n))
                            .or_else(|_| raw.parse::<f64>().map(|f| serde_json::json!(f)))
                            .unwrap_or(serde_json::json!(0));
                        json_set_path(value, &path, jv);
                        self.ok()
                    }
                    "updatenull" => {
                        let path = arg_str(args, 0);
                        json_set_path(value, &path, serde_json::Value::Null);
                        self.ok()
                    }
                    "updatenewobject" => {
                        let path = arg_str(args, 0);
                        json_set_path(
                            value,
                            &path,
                            serde_json::Value::Object(serde_json::Map::new()),
                        );
                        self.ok()
                    }
                    "updatenewarray" => {
                        let path = arg_str(args, 0);
                        json_set_path(value, &path, serde_json::Value::Array(Vec::new()));
                        self.ok()
                    }
                    "delete" => {
                        let key = arg_str(args, 0);
                        if let Some(obj) = value.as_object_mut()
                            && obj.remove(&key).is_some()
                        {
                            self.ok()
                        } else {
                            Variant::Long(0)
                        }
                    }
                    "objectof" => {
                        let path = arg_str(args, 0);
                        let compact = *emit_compact;
                        match json_get_path(value, &path).cloned() {
                            Some(sub @ serde_json::Value::Object(_)) => {
                                self.last_success = true;
                                wrap_component(WolfComponentKind::JsonObject {
                                    value: sub,
                                    emit_compact: compact,
                                })
                            }
                            _ => self.fail_obj(format!("No JSON object at path `{path}`")),
                        }
                    }
                    "arrayof" => {
                        let path = arg_str(args, 0);
                        let compact = *emit_compact;
                        match json_get_path(value, &path).and_then(|v| v.as_array()).cloned() {
                            Some(arr) => {
                                self.last_success = true;
                                wrap_component(WolfComponentKind::JsonArray {
                                    items: arr,
                                    emit_compact: compact,
                                })
                            }
                            None => self.fail_obj(format!("No JSON array at path `{path}`")),
                        }
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfJsonObject member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::JsonArray {
                items,
                emit_compact,
            } => {
                let res = match low.as_str() {
                    "emitcompact" => Variant::Bool(*emit_compact),
                    "size" => Variant::Long(items.len() as i32),
                    "clear" => {
                        items.clear();
                        self.ok()
                    }
                    "load" => {
                        let raw = arg_str(args, 0);
                        match serde_json::from_str::<serde_json::Value>(&raw) {
                            Ok(serde_json::Value::Array(arr)) => {
                                *items = arr;
                                self.ok()
                            }
                            Ok(_) => self.fail("JSON root is not an array"),
                            Err(e) => self.fail(format!("JSON array parse error: {e}")),
                        }
                    }
                    "emit" => {
                        let val = serde_json::Value::Array(items.clone());
                        let out = if *emit_compact {
                            serde_json::to_string(&val).unwrap_or_default()
                        } else {
                            serde_json::to_string_pretty(&val).unwrap_or_default()
                        };
                        Variant::String(out)
                    }
                    "stringat" => {
                        let idx = arg_i64(args, 0, -1);
                        let s = if idx >= 0 {
                            items
                                .get(idx as usize)
                                .map(json_val_to_string)
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        Variant::String(s)
                    }
                    "intat" => {
                        let idx = arg_i64(args, 0, -1);
                        let n = if idx >= 0 {
                            items.get(idx as usize).map(json_val_to_i64).unwrap_or(0)
                        } else {
                            0
                        };
                        Variant::Long(n as i32)
                    }
                    "boolat" => {
                        let idx = arg_i64(args, 0, -1);
                        let b = if idx >= 0 {
                            items
                                .get(idx as usize)
                                .map(json_val_to_bool)
                                .unwrap_or(false)
                        } else {
                            false
                        };
                        Variant::Bool(b)
                    }
                    "objectat" => {
                        let idx = arg_i64(args, 0, -1);
                        let compact = *emit_compact;
                        if idx >= 0
                            && let Some(sub @ serde_json::Value::Object(_)) =
                                items.get(idx as usize).cloned()
                        {
                            self.last_success = true;
                            wrap_component(WolfComponentKind::JsonObject {
                                value: sub,
                                emit_compact: compact,
                            })
                        } else {
                            self.fail_obj("No JSON object at index")
                        }
                    }
                    "addstringat" => {
                        let idx = arg_i64(args, 0, -1);
                        let val = serde_json::Value::String(arg_str(args, 1));
                        insert_at_json_arr(items, idx, val);
                        self.ok()
                    }
                    "addintat" => {
                        let idx = arg_i64(args, 0, -1);
                        let val = serde_json::json!(arg_i64(args, 1, 0));
                        insert_at_json_arr(items, idx, val);
                        self.ok()
                    }
                    "addboolat" => {
                        let idx = arg_i64(args, 0, -1);
                        let val = serde_json::Value::Bool(arg_bool(args, 1, false));
                        insert_at_json_arr(items, idx, val);
                        self.ok()
                    }
                    "addobjectat" => {
                        let idx = arg_i64(args, 0, -1);
                        let obj = serde_json::Value::Object(serde_json::Map::new());
                        insert_at_json_arr(items, idx, obj);
                        self.ok()
                    }
                    "deleteat" => {
                        let idx = arg_i64(args, 0, -1);
                        if idx >= 0 && (idx as usize) < items.len() {
                            items.remove(idx as usize);
                            self.ok()
                        } else {
                            self.fail("Index out of range")
                        }
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfJsonArray member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::Crypt(st) => {
                let res = match low.as_str() {
                    "cryptalgorithm" => Variant::String(st.crypt_algorithm.clone()),
                    "ciphermode" => Variant::String(st.cipher_mode.clone()),
                    "keylength" => Variant::Long(st.key_length as i32),
                    "paddingscheme" => Variant::Long(st.padding_scheme as i32),
                    "encodingmode" => Variant::String(st.encoding_mode.clone()),
                    "hashalgorithm" => Variant::String(st.hash_algorithm.clone()),
                    "charset" => Variant::String(st.charset.clone()),
                    "secretkeyhex" => Variant::String(encode_bytes(&st.secret_key, "hex")),
                    "ivhex" => Variant::String(encode_bytes(&st.iv, "hex")),
                    "setencodedkey" => {
                        let k = arg_str(args, 0);
                        let enc = arg_str_or(args, 1, "hex");
                        match decode_bytes(&k, &enc) {
                            Ok(raw) => {
                                st.secret_key = raw;
                                self.ok()
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    "setencodediv" => {
                        let iv = arg_str(args, 0);
                        let enc = arg_str_or(args, 1, "hex");
                        match decode_bytes(&iv, &enc) {
                            Ok(raw) => {
                                st.iv = raw;
                                self.ok()
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    "setsecretkeyviapassword" => {
                        let pw = arg_str(args, 0);
                        let digest = compute_hash(&st.hash_algorithm, pw.as_bytes());
                        let target_len = (st.key_length / 8).clamp(16, 32);
                        let mut key = vec![0u8; target_len];
                        for (i, slot) in key.iter_mut().enumerate() {
                            *slot = digest[i % digest.len()];
                        }
                        st.secret_key = key;
                        self.ok()
                    }
                    "genencodedsecretkey" => {
                        let pw = arg_str(args, 0);
                        let enc = arg_str_or(args, 1, &st.encoding_mode);
                        let digest = compute_hash(&st.hash_algorithm, pw.as_bytes());
                        let target_len = (st.key_length / 8).clamp(16, 32);
                        let mut key = vec![0u8; target_len];
                        for (i, slot) in key.iter_mut().enumerate() {
                            *slot = digest[i % digest.len()];
                        }
                        self.last_success = true;
                        Variant::String(encode_bytes(&key, &enc))
                    }
                    "generaterandombytesenc" => {
                        let count = arg_i64(args, 0, 16).clamp(1, 65536) as usize;
                        let mut buf = vec![0u8; count];
                        if getrandom::fill(&mut buf).is_err() {
                            return Ok(self.fail_str("OS CSPRNG unavailable"));
                        }
                        let enc = st.encoding_mode.clone();
                        self.last_success = true;
                        Variant::String(encode_bytes(&buf, &enc))
                    }
                    "hashstringenc" => {
                        let s = arg_str(args, 0);
                        let digest = compute_hash(&st.hash_algorithm, s.as_bytes());
                        let enc = st.encoding_mode.clone();
                        self.last_success = true;
                        Variant::String(encode_bytes(&digest, &enc))
                    }
                    "hashfileenc" => {
                        let path = arg_str(args, 0);
                        match std::fs::read(&path) {
                            Ok(bytes) => {
                                let digest = compute_hash(&st.hash_algorithm, &bytes);
                                let enc = st.encoding_mode.clone();
                                self.last_success = true;
                                Variant::String(encode_bytes(&digest, &enc))
                            }
                            Err(e) => self.fail_str(format!("HashFileENC `{path}` failed: {e}")),
                        }
                    }
                    "hashbdenc" => {
                        if let Some(bytes) = extract_bd_bytes(args.first()) {
                            let digest = compute_hash(&st.hash_algorithm, &bytes);
                            let enc = st.encoding_mode.clone();
                            self.last_success = true;
                            Variant::String(encode_bytes(&digest, &enc))
                        } else {
                            self.fail_str("HashBdENC expected WolfBinData")
                        }
                    }
                    "setmackeyencoded" => {
                        let k = arg_str(args, 0);
                        let enc = arg_str_or(args, 1, "hex");
                        match decode_bytes(&k, &enc) {
                            Ok(raw) => {
                                st.mac_key = raw;
                                self.ok()
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    "setmackeystring" => {
                        st.mac_key = arg_str(args, 0).into_bytes();
                        self.ok()
                    }
                    "hmacstringenc" | "macstringenc" => {
                        let s = arg_str(args, 0);
                        let mac = compute_hmac(&st.hash_algorithm, &st.mac_key, s.as_bytes());
                        let enc = st.encoding_mode.clone();
                        self.last_success = true;
                        Variant::String(encode_bytes(&mac, &enc))
                    }
                    "macbdenc" | "hmacbdenc" => {
                        if let Some(bytes) = extract_bd_bytes(args.first()) {
                            let mac = compute_hmac(&st.hash_algorithm, &st.mac_key, &bytes);
                            let enc = st.encoding_mode.clone();
                            self.last_success = true;
                            Variant::String(encode_bytes(&mac, &enc))
                        } else {
                            self.fail_str("MacBdENC expected WolfBinData")
                        }
                    }
                    "encryptstringenc" => {
                        let plain = arg_str(args, 0);
                        let enc_mode = st.encoding_mode.clone();
                        match aes_encrypt(st, plain.as_bytes()) {
                            Ok(ct) => {
                                self.last_success = true;
                                Variant::String(encode_bytes(&ct, &enc_mode))
                            }
                            Err(e) => self.fail_str(e),
                        }
                    }
                    "decryptstringenc" => {
                        let ct_enc = arg_str(args, 0);
                        let enc_mode = st.encoding_mode.clone();
                        match decode_bytes(&ct_enc, &enc_mode)
                            .and_then(|ct| aes_decrypt(st, &ct))
                        {
                            Ok(pt) => {
                                self.last_success = true;
                                Variant::String(String::from_utf8_lossy(&pt).to_string())
                            }
                            Err(e) => self.fail_str(e),
                        }
                    }
                    "encryptbytesenc" => {
                        let plain = variant_to_bytes(args.first());
                        let enc_mode = st.encoding_mode.clone();
                        match aes_encrypt(st, &plain) {
                            Ok(ct) => {
                                self.last_success = true;
                                Variant::String(encode_bytes(&ct, &enc_mode))
                            }
                            Err(e) => self.fail_str(e),
                        }
                    }
                    "decryptbytesenc" => {
                        let ct_enc = arg_str(args, 0);
                        let enc_mode = st.encoding_mode.clone();
                        match decode_bytes(&ct_enc, &enc_mode)
                            .and_then(|ct| aes_decrypt(st, &ct))
                        {
                            Ok(pt) => {
                                self.last_success = true;
                                bytes_to_vb_array(&pt)
                            }
                            Err(e) => {
                                self.last_success = false;
                                self.last_error = e;
                                Variant::Empty
                            }
                        }
                    }
                    "encryptbd" => {
                        if let Some(plain) = extract_bd_bytes(args.first()) {
                            match aes_encrypt(st, &plain) {
                                Ok(ct) => {
                                    replace_bd_bytes(args.first(), ct);
                                    self.ok()
                                }
                                Err(e) => self.fail(e),
                            }
                        } else {
                            self.fail("EncryptBd expected WolfBinData")
                        }
                    }
                    "decryptbd" => {
                        if let Some(ct) = extract_bd_bytes(args.first()) {
                            match aes_decrypt(st, &ct) {
                                Ok(pt) => {
                                    replace_bd_bytes(args.first(), pt);
                                    self.ok()
                                }
                                Err(e) => self.fail(e),
                            }
                        } else {
                            self.fail("DecryptBd expected WolfBinData")
                        }
                    }
                    "encodestring" => {
                        let s = arg_str(args, 0);
                        let enc = arg_str_or(args, 2, &st.encoding_mode);
                        self.last_success = true;
                        Variant::String(encode_bytes(s.as_bytes(), &enc))
                    }
                    "decodestring" => {
                        let s = arg_str(args, 0);
                        let enc = arg_str_or(args, 2, &st.encoding_mode);
                        match decode_bytes(&s, &enc) {
                            Ok(raw) => {
                                self.last_success = true;
                                Variant::String(String::from_utf8_lossy(&raw).to_string())
                            }
                            Err(e) => self.fail_str(e),
                        }
                    }
                    "reencode" => {
                        let data = arg_str(args, 0);
                        let from_enc = arg_str(args, 1);
                        let to_enc = arg_str(args, 2);
                        match decode_bytes(&data, &from_enc) {
                            Ok(raw) => {
                                self.last_success = true;
                                Variant::String(encode_bytes(&raw, &to_enc))
                            }
                            Err(e) => self.fail_str(e),
                        }
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfCrypt member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::Jwt { auto_compact } => {
                let res = match low.as_str() {
                    "autocompact" => Variant::Bool(*auto_compact),
                    "gennumericdate" => {
                        let offset = arg_i64(args, 0, 0);
                        let now = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_secs() as i64)
                            .unwrap_or(0);
                        Variant::Long((now + offset) as i32)
                    }
                    "createjwt" => {
                        let mut hdr = arg_str(args, 0);
                        let mut payload = arg_str(args, 1);
                        let secret = arg_str(args, 2);
                        if *auto_compact {
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&hdr) {
                                hdr = serde_json::to_string(&v).unwrap_or(hdr);
                            }
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&payload) {
                                payload = serde_json::to_string(&v).unwrap_or(payload);
                            }
                        }
                        let alg = serde_json::from_str::<serde_json::Value>(&hdr)
                            .ok()
                            .and_then(|v| v.get("alg").and_then(|a| a.as_str()).map(String::from))
                            .unwrap_or_else(|| "HS256".to_string());
                        let hash_alg = match alg.to_ascii_uppercase().as_str() {
                            "HS384" => "sha384",
                            "HS512" => "sha512",
                            _ => "sha256",
                        };
                        let signing_input = format!(
                            "{}.{}",
                            B64_URL.encode(hdr.as_bytes()),
                            B64_URL.encode(payload.as_bytes())
                        );
                        let sig = compute_hmac(hash_alg, secret.as_bytes(), signing_input.as_bytes());
                        self.last_success = true;
                        Variant::String(format!("{signing_input}.{}", B64_URL.encode(sig)))
                    }
                    "verifyjwt" => {
                        let token = arg_str(args, 0);
                        let secret = arg_str(args, 1);
                        let parts: Vec<&str> = token.split('.').collect();
                        if parts.len() != 3 {
                            return Ok(Variant::Bool(false));
                        }
                        let hdr_json = B64_URL
                            .decode(parts[0])
                            .ok()
                            .and_then(|b| String::from_utf8(b).ok())
                            .unwrap_or_default();
                        let alg = serde_json::from_str::<serde_json::Value>(&hdr_json)
                            .ok()
                            .and_then(|v| v.get("alg").and_then(|a| a.as_str()).map(String::from))
                            .unwrap_or_else(|| "HS256".to_string());
                        let hash_alg = match alg.to_ascii_uppercase().as_str() {
                            "HS384" => "sha384",
                            "HS512" => "sha512",
                            _ => "sha256",
                        };
                        let signing_input = format!("{}.{}", parts[0], parts[1]);
                        let expected_sig =
                            B64_URL.encode(compute_hmac(hash_alg, secret.as_bytes(), signing_input.as_bytes()));
                        Variant::Bool(constant_time_eq(expected_sig.as_bytes(), parts[2].as_bytes()))
                    }
                    "getheader" => {
                        let token = arg_str(args, 0);
                        let s = token
                            .split('.')
                            .next()
                            .and_then(decode_b64url_utf8)
                            .unwrap_or_default();
                        Variant::String(s)
                    }
                    "getpayload" => {
                        let token = arg_str(args, 0);
                        let s = token
                            .split('.')
                            .nth(1)
                            .and_then(decode_b64url_utf8)
                            .unwrap_or_default();
                        Variant::String(s)
                    }
                    "istimevalid" => {
                        let token = arg_str(args, 0);
                        let leeway = arg_i64(args, 1, 0).max(0);
                        let now = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_secs() as i64)
                            .unwrap_or(0);
                        let valid = token
                            .split('.')
                            .nth(1)
                            .and_then(decode_b64url_utf8)
                            .and_then(|p| serde_json::from_str::<serde_json::Value>(&p).ok())
                            .is_some_and(|claims| {
                                let exp_ok = claims
                                    .get("exp")
                                    .and_then(|v| v.as_i64())
                                    .is_none_or(|exp| now <= exp + leeway);
                                let nbf_ok = claims
                                    .get("nbf")
                                    .and_then(|v| v.as_i64())
                                    .is_none_or(|nbf| now + leeway >= nbf);
                                exp_ok && nbf_ok
                            });
                        Variant::Bool(valid)
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfJwt member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::Http(http) => {
                let res = match low.as_str() {
                    "useragent" => Variant::String(http.user_agent.clone()),
                    "accept" => Variant::String(http.accept.clone()),
                    "authtoken" => Variant::String(http.auth_token.clone()),
                    "login" => Variant::String(http.login.clone()),
                    "password" => Variant::String(http.password.clone()),
                    "basicauth" => Variant::Bool(http.basic_auth),
                    "connecttimeout" => Variant::Long(http.connect_timeout as i32),
                    "readtimeout" => Variant::Long(http.read_timeout as i32),
                    "followredirects" => Variant::Bool(http.follow_redirects),
                    "laststatus" => Variant::Long(http.last_status),
                    "laststatustext" => Variant::String(http.last_status_text.clone()),
                    "lastheader" => Variant::String(http.last_header.clone()),
                    "wasredirected" => Variant::Bool(http.was_redirected),
                    "finalredirecturl" => Variant::String(http.final_redirect_url.clone()),
                    "setrequestheader" => {
                        let k = arg_str(args, 0);
                        let v = arg_str(args, 1);
                        if let Some(slot) = http
                            .headers
                            .iter_mut()
                            .find(|(ek, _)| ek.eq_ignore_ascii_case(&k))
                        {
                            slot.1 = v;
                        } else if !k.is_empty() {
                            http.headers.push((k, v));
                        }
                        Variant::Empty
                    }
                    "getrequestheader" => {
                        let k = arg_str(args, 0);
                        let v = http
                            .headers
                            .iter()
                            .find(|(ek, _)| ek.eq_ignore_ascii_case(&k))
                            .map(|(_, ev)| ev.clone())
                            .unwrap_or_default();
                        Variant::String(v)
                    }
                    "removerequestheader" => {
                        let k = arg_str(args, 0);
                        http.headers.retain(|(ek, _)| !ek.eq_ignore_ascii_case(&k));
                        Variant::Empty
                    }
                    "clearheaders" => {
                        http.headers.clear();
                        Variant::Empty
                    }
                    "quickgetstr" => {
                        let url = arg_str(args, 0);
                        match execute_wolf_http(http, "GET", &url, None, None) {
                            Ok(resp) => {
                                self.last_success = true;
                                self.last_error.clear();
                                Variant::String(String::from_utf8_lossy(&resp.body).to_string())
                            }
                            Err(e) => self.fail_str(e),
                        }
                    }
                    "quickdeletestr" => {
                        let url = arg_str(args, 0);
                        match execute_wolf_http(http, "DELETE", &url, None, None) {
                            Ok(resp) => {
                                self.last_success = true;
                                self.last_error.clear();
                                Variant::String(String::from_utf8_lossy(&resp.body).to_string())
                            }
                            Err(e) => self.fail_str(e),
                        }
                    }
                    "quickgetsb" => {
                        let url = arg_str(args, 0);
                        match execute_wolf_http(http, "GET", &url, None, None) {
                            Ok(resp) => {
                                let txt = String::from_utf8_lossy(&resp.body).to_string();
                                if push_into_sb(args.get(1), &txt) {
                                    self.ok()
                                } else {
                                    self.fail("QuickGetSb expected WolfStringBuilder")
                                }
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    "quickgetbd" | "downloadbd" => {
                        let url = arg_str(args, 0);
                        match execute_wolf_http(http, "GET", &url, None, None) {
                            Ok(resp) => {
                                if replace_bd_bytes(args.get(1), resp.body) {
                                    self.ok()
                                } else {
                                    self.fail("Expected WolfBinData argument")
                                }
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    "download" => {
                        let url = arg_str(args, 0);
                        let dest = arg_str(args, 1);
                        match execute_wolf_http(http, "GET", &url, None, None) {
                            Ok(resp) => match std::fs::write(&dest, &resp.body) {
                                Ok(()) => self.ok(),
                                Err(e) => self.fail(format!("Download write `{dest}` failed: {e}")),
                            },
                            Err(e) => self.fail(e),
                        }
                    }
                    "postjson2" => {
                        let url = arg_str(args, 0);
                        let ctype = arg_str_or(args, 1, "application/json");
                        let body = arg_str(args, 2);
                        match execute_wolf_http(http, "POST", &url, Some(&ctype), Some(body.as_bytes())) {
                            Ok(resp) => {
                                self.last_success = true;
                                self.last_error.clear();
                                wrap_component(WolfComponentKind::HttpResponse(Box::new(resp)))
                            }
                            Err(e) => self.fail_obj(e),
                        }
                    }
                    "postjson3" => {
                        let url = arg_str(args, 0);
                        let ctype = arg_str_or(args, 1, "application/json");
                        let body = extract_json_text(args.get(2)).unwrap_or_else(|| arg_str(args, 2));
                        match execute_wolf_http(http, "POST", &url, Some(&ctype), Some(body.as_bytes())) {
                            Ok(resp) => {
                                self.last_success = true;
                                self.last_error.clear();
                                wrap_component(WolfComponentKind::HttpResponse(Box::new(resp)))
                            }
                            Err(e) => self.fail_obj(e),
                        }
                    }
                    "ptext" => {
                        let verb = arg_str_or(args, 0, "POST").to_ascii_uppercase();
                        let url = arg_str(args, 1);
                        let text_data = arg_str(args, 2);
                        let ctype = arg_str_or(args, 4, "text/plain; charset=utf-8");
                        match execute_wolf_http(http, &verb, &url, Some(&ctype), Some(text_data.as_bytes())) {
                            Ok(resp) => {
                                self.last_success = true;
                                self.last_error.clear();
                                wrap_component(WolfComponentKind::HttpResponse(Box::new(resp)))
                            }
                            Err(e) => self.fail_obj(e),
                        }
                    }
                    "posturlencoded" => {
                        let url = arg_str(args, 0);
                        let Some(req_st) = extract_http_req(args.get(1)) else {
                            return Ok(self.fail_obj("PostUrlEncoded expected WolfHttpRequest"));
                        };
                        let encoded = encode_form_params(&req_st.params);
                        match execute_wolf_http(
                            http,
                            "POST",
                            &url,
                            Some("application/x-www-form-urlencoded"),
                            Some(encoded.as_bytes()),
                        ) {
                            Ok(resp) => {
                                self.last_success = true;
                                self.last_error.clear();
                                wrap_component(WolfComponentKind::HttpResponse(Box::new(resp)))
                            }
                            Err(e) => self.fail_obj(e),
                        }
                    }
                    "synchronousrequest" => {
                        let domain = arg_str(args, 0);
                        let port = arg_i64(args, 1, 443);
                        let ssl = arg_bool(args, 2, port == 443);
                        let Some(req_st) = extract_http_req(args.get(3)) else {
                            return Ok(self.fail_obj("SynchronousRequest expected WolfHttpRequest"));
                        };
                        let scheme = if ssl { "https" } else { "http" };
                        let default_port = (ssl && port == 443) || (!ssl && port == 80);
                        let path = if req_st.path.starts_with('/') {
                            req_st.path.clone()
                        } else {
                            format!("/{}", req_st.path)
                        };
                        let mut url = if default_port {
                            format!("{scheme}://{domain}{path}")
                        } else {
                            format!("{scheme}://{domain}:{port}{path}")
                        };
                        let verb = req_st.http_verb.to_ascii_uppercase();
                        let mut body_vec = req_st.body.clone();
                        if !req_st.params.is_empty() {
                            let qs = encode_form_params(&req_st.params);
                            if verb == "GET" || verb == "HEAD" || verb == "DELETE" {
                                if url.contains('?') {
                                    url.push('&');
                                } else {
                                    url.push('?');
                                }
                                url.push_str(&qs);
                            } else if body_vec.is_empty() {
                                body_vec = qs.into_bytes();
                            }
                        }
                        let mut merged_http = (**http).clone();
                        for (hk, hv) in &req_st.headers {
                            merged_http.headers.push((hk.clone(), hv.clone()));
                        }
                        let res_call = execute_wolf_http(
                            &mut merged_http,
                            &verb,
                            &url,
                            Some(&req_st.content_type),
                            if body_vec.is_empty() {
                                None
                            } else {
                                Some(&body_vec)
                            },
                        );
                        http.last_status = merged_http.last_status;
                        http.last_status_text = merged_http.last_status_text;
                        http.last_header = merged_http.last_header;
                        http.was_redirected = merged_http.was_redirected;
                        http.final_redirect_url = merged_http.final_redirect_url;
                        match res_call {
                            Ok(resp) => {
                                self.last_success = true;
                                self.last_error.clear();
                                wrap_component(WolfComponentKind::HttpResponse(Box::new(resp)))
                            }
                            Err(e) => self.fail_obj(e),
                        }
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfHttp member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::HttpRequest(req) => {
                let res = match low.as_str() {
                    "httpverb" => Variant::String(req.http_verb.clone()),
                    "path" => Variant::String(req.path.clone()),
                    "contenttype" => Variant::String(req.content_type.clone()),
                    "addparam" => {
                        req.params.push((arg_str(args, 0), arg_str(args, 1)));
                        Variant::Empty
                    }
                    "addheader" => {
                        req.headers.push((arg_str(args, 0), arg_str(args, 1)));
                        Variant::Empty
                    }
                    "loadbodyfromstring" => {
                        req.body = arg_str(args, 0).into_bytes();
                        self.ok()
                    }
                    "setfromurl" => {
                        let u = arg_str(args, 0);
                        if let Ok(parsed) = url::Url::parse(&u) {
                            let mut p = parsed.path().to_string();
                            if let Some(q) = parsed.query() {
                                p.push('?');
                                p.push_str(q);
                            }
                            req.path = p;
                        } else {
                            req.path = u;
                        }
                        Variant::Empty
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfHttpRequest member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::HttpResponse(resp) => {
                let res = match low.as_str() {
                    "statuscode" => Variant::Long(resp.status_code),
                    "statusline" => Variant::String(resp.status_line.clone()),
                    "statustext" => Variant::String(resp.status_text.clone()),
                    "domain" => Variant::String(resp.domain.clone()),
                    "contentlength" => Variant::Long(resp.body.len() as i32),
                    "bodystr" => Variant::String(String::from_utf8_lossy(&resp.body).to_string()),
                    "numheaderfields" => Variant::Long(resp.headers.len() as i32),
                    "getheaderfield" => {
                        let k = arg_str(args, 0);
                        let v = resp
                            .headers
                            .iter()
                            .find(|(hk, _)| hk.eq_ignore_ascii_case(&k))
                            .map(|(_, hv)| hv.clone())
                            .unwrap_or_default();
                        Variant::String(v)
                    }
                    "getheadername" => {
                        let idx = arg_i64(args, 0, -1);
                        let s = if idx >= 0 {
                            resp.headers
                                .get(idx as usize)
                                .map(|(k, _)| k.clone())
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        Variant::String(s)
                    }
                    "getheadervalue" => {
                        let idx = arg_i64(args, 0, -1);
                        let s = if idx >= 0 {
                            resp.headers
                                .get(idx as usize)
                                .map(|(_, v)| v.clone())
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        Variant::String(s)
                    }
                    "getbodysb" => {
                        let txt = String::from_utf8_lossy(&resp.body).to_string();
                        if push_into_sb(args.first(), &txt) {
                            self.ok()
                        } else {
                            self.fail("GetBodySb expected WolfStringBuilder")
                        }
                    }
                    "getbodybd" => {
                        if replace_bd_bytes(args.first(), resp.body.clone()) {
                            self.ok()
                        } else {
                            self.fail("GetBodyBd expected WolfBinData")
                        }
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfHttpResponse member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::Zip(zip) => {
                let res = match low.as_str() {
                    "filename" => Variant::String(zip.file_name.clone()),
                    "numentries" => Variant::Long(zip.entries.len() as i32),
                    "newzip" => {
                        zip.file_name = arg_str(args, 0);
                        zip.entries.clear();
                        self.ok()
                    }
                    "closezip" => {
                        zip.entries.clear();
                        Variant::Empty
                    }
                    "openzip" => {
                        let path = arg_str(args, 0);
                        match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| parse_pkzip(&b)) {
                            Ok(entries) => {
                                zip.file_name = path;
                                zip.entries = entries;
                                self.ok()
                            }
                            Err(e) => self.fail(format!("OpenZip `{path}` failed: {e}")),
                        }
                    }
                    "openbd" => {
                        let Some(bytes) = extract_bd_bytes(args.first()) else {
                            return Ok(self.fail("OpenBd expected WolfBinData"));
                        };
                        match parse_pkzip(&bytes) {
                            Ok(entries) => {
                                zip.entries = entries;
                                self.ok()
                            }
                            Err(e) => self.fail(format!("OpenBd failed: {e}")),
                        }
                    }
                    "appendstring" | "appendstring2" => {
                        let name = sanitize_zip_entry_name(&arg_str(args, 0));
                        let content = arg_str(args, 1);
                        if name.is_empty() {
                            self.fail("Entry filename cannot be empty")
                        } else {
                            upsert_zip_entry(
                                &mut zip.entries,
                                ZipEntryItem {
                                    file_name: name,
                                    data: content.into_bytes(),
                                    is_dir: false,
                                },
                            );
                            self.ok()
                        }
                    }
                    "appenddata" | "appendbd" => {
                        let name = sanitize_zip_entry_name(&arg_str(args, 0));
                        let data = extract_bd_bytes(args.get(1))
                            .unwrap_or_else(|| variant_to_bytes(args.get(1)));
                        if name.is_empty() {
                            self.fail("Entry filename cannot be empty")
                        } else {
                            upsert_zip_entry(
                                &mut zip.entries,
                                ZipEntryItem {
                                    file_name: name,
                                    data,
                                    is_dir: false,
                                },
                            );
                            self.ok()
                        }
                    }
                    "appendonefileordir" => {
                        let src = arg_str(args, 0);
                        let save_extra = arg_bool(args, 1, false);
                        match append_fs_path_to_zip(&mut zip.entries, Path::new(&src), save_extra) {
                            Ok(()) => self.ok(),
                            Err(e) => self.fail(e),
                        }
                    }
                    "appendfiles" => {
                        let pattern = arg_str(args, 0);
                        let recurse = arg_bool(args, 1, false);
                        match append_glob_to_zip(&mut zip.entries, &pattern, recurse) {
                            Ok(()) => self.ok(),
                            Err(e) => self.fail(e),
                        }
                    }
                    "writezipandclose" | "writezip" => {
                        let target = zip.file_name.clone();
                        if target.is_empty() {
                            return Ok(self.fail("Zip FileName is empty; call NewZip first"));
                        }
                        match build_pkzip(&zip.entries)
                            .and_then(|bytes| std::fs::write(&target, bytes).map_err(|e| e.to_string()))
                        {
                            Ok(()) => {
                                if low == "writezipandclose" {
                                    zip.entries.clear();
                                }
                                self.ok()
                            }
                            Err(e) => self.fail(format!("WriteZip `{target}` failed: {e}")),
                        }
                    }
                    "writebd" => match build_pkzip(&zip.entries) {
                        Ok(bytes) => {
                            if replace_bd_bytes(args.first(), bytes) {
                                self.ok()
                            } else {
                                self.fail("WriteBd expected WolfBinData")
                            }
                        }
                        Err(e) => self.fail(e),
                    },
                    "unzip" | "extract" | "extractto" | "unzipinto" => {
                        let dest = arg_str(args, 0);
                        match extract_zip_entries(&zip.entries, Path::new(&dest)) {
                            Ok(count) => {
                                self.last_success = true;
                                self.last_error.clear();
                                Variant::Long(count as i32)
                            }
                            Err(e) => {
                                self.last_success = false;
                                self.last_error = e;
                                Variant::Long(-1)
                            }
                        }
                    }
                    "getentrybyindex" => {
                        let idx = arg_i64(args, 0, -1);
                        if idx >= 0
                            && let Some(entry) = zip.entries.get(idx as usize).cloned()
                        {
                            self.last_success = true;
                            wrap_component(WolfComponentKind::ZipEntry(Box::new(entry)))
                        } else {
                            self.fail_obj("Zip entry index out of range")
                        }
                    }
                    "getentrybyname" => {
                        let name = sanitize_zip_entry_name(&arg_str(args, 0));
                        if let Some(entry) = zip
                            .entries
                            .iter()
                            .find(|e| e.file_name.eq_ignore_ascii_case(&name))
                            .cloned()
                        {
                            self.last_success = true;
                            wrap_component(WolfComponentKind::ZipEntry(Box::new(entry)))
                        } else {
                            self.fail_obj(format!("Zip entry `{name}` not found"))
                        }
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfZip member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::ZipEntry(entry) => {
                let res = match low.as_str() {
                    "filename" => Variant::String(entry.file_name.clone()),
                    "uncompressedlength" => Variant::Long(entry.data.len() as i32),
                    "isdirectory" => Variant::Bool(entry.is_dir),
                    "unziptostring" => {
                        Variant::String(String::from_utf8_lossy(&entry.data).to_string())
                    }
                    "unziptobd" => {
                        if replace_bd_bytes(args.first(), entry.data.clone()) {
                            self.ok()
                        } else {
                            self.fail("UnzipToBd expected WolfBinData")
                        }
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfZipEntry member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::Gzip { filename } => {
                let res = match low.as_str() {
                    "filename" => Variant::String(filename.clone()),
                    "compressstringenc" => {
                        let s = arg_str(args, 0);
                        let enc = arg_str_or(args, 2, "base64");
                        match gzip_compress(s.as_bytes()) {
                            Ok(gz) => {
                                self.last_success = true;
                                Variant::String(encode_bytes(&gz, &enc))
                            }
                            Err(e) => self.fail_str(e),
                        }
                    }
                    "uncompressstringenc" => {
                        let s = arg_str(args, 0);
                        let enc = arg_str_or(args, 2, "base64");
                        match decode_bytes(&s, &enc).and_then(|gz| gzip_decompress(&gz)) {
                            Ok(raw) => {
                                self.last_success = true;
                                Variant::String(String::from_utf8_lossy(&raw).to_string())
                            }
                            Err(e) => self.fail_str(e),
                        }
                    }
                    "compressfile" => {
                        let src = arg_str(args, 0);
                        let dst = arg_str(args, 1);
                        match std::fs::read(&src)
                            .map_err(|e| e.to_string())
                            .and_then(|b| gzip_compress(&b))
                            .and_then(|gz| std::fs::write(&dst, gz).map_err(|e| e.to_string()))
                        {
                            Ok(()) => self.ok(),
                            Err(e) => self.fail(format!("CompressFile failed: {e}")),
                        }
                    }
                    "uncompressfile" => {
                        let src = arg_str(args, 0);
                        let dst = arg_str(args, 1);
                        match std::fs::read(&src)
                            .map_err(|e| e.to_string())
                            .and_then(|gz| gzip_decompress(&gz))
                            .and_then(|b| std::fs::write(&dst, b).map_err(|e| e.to_string()))
                        {
                            Ok(()) => self.ok(),
                            Err(e) => self.fail(format!("UncompressFile failed: {e}")),
                        }
                    }
                    "compressbd" => {
                        let Some(raw) = extract_bd_bytes(args.first()) else {
                            return Ok(self.fail("CompressBd expected WolfBinData"));
                        };
                        match gzip_compress(&raw) {
                            Ok(gz) => {
                                replace_bd_bytes(args.first(), gz);
                                self.ok()
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    "uncompressbd" => {
                        let Some(gz) = extract_bd_bytes(args.first()) else {
                            return Ok(self.fail("UncompressBd expected WolfBinData"));
                        };
                        match gzip_decompress(&gz) {
                            Ok(raw) => {
                                replace_bd_bytes(args.first(), raw);
                                self.ok()
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfGzip member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::Csv(csv) => {
                let res = match low.as_str() {
                    "hascolumnnames" => Variant::Bool(csv.has_column_names),
                    "delimiter" => Variant::String(csv.delimiter.to_string()),
                    "numrows" => Variant::Long(csv.rows.len() as i32),
                    "numcolumns" => {
                        let max_cols = csv
                            .rows
                            .iter()
                            .map(|r| r.len())
                            .max()
                            .unwrap_or(0)
                            .max(csv.column_names.len());
                        Variant::Long(max_cols as i32)
                    }
                    "loadfromstring" => {
                        let raw = arg_str(args, 0);
                        load_csv_data(csv, &raw);
                        self.ok()
                    }
                    "loadfile" | "loadfile2" => {
                        let path = arg_str(args, 0);
                        match std::fs::read_to_string(&path) {
                            Ok(raw) => {
                                load_csv_data(csv, &raw);
                                self.ok()
                            }
                            Err(e) => self.fail(format!("LoadFile `{path}` failed: {e}")),
                        }
                    }
                    "savetostring" => Variant::String(serialize_csv_data(csv)),
                    "savefile" | "savefile2" => {
                        let path = arg_str(args, 0);
                        match std::fs::write(&path, serialize_csv_data(csv)) {
                            Ok(()) => self.ok(),
                            Err(e) => self.fail(format!("SaveFile `{path}` failed: {e}")),
                        }
                    }
                    "getcolumnname" => {
                        let col = arg_i64(args, 0, -1);
                        let s = if col >= 0 {
                            csv.column_names
                                .get(col as usize)
                                .cloned()
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        Variant::String(s)
                    }
                    "setcolumnname" => {
                        let col = arg_i64(args, 0, -1);
                        if col < 0 {
                            return Ok(self.fail("Negative column index"));
                        }
                        let c = col as usize;
                        if csv.column_names.len() <= c {
                            csv.column_names.resize(c + 1, String::new());
                        }
                        csv.column_names[c] = arg_str(args, 1);
                        self.ok()
                    }
                    "getindex" => {
                        let name = arg_str(args, 0);
                        let idx = csv
                            .column_names
                            .iter()
                            .position(|c| c.eq_ignore_ascii_case(&name))
                            .map(|i| i as i32)
                            .unwrap_or(-1);
                        Variant::Long(idx)
                    }
                    "getcell" => {
                        let r = arg_i64(args, 0, -1);
                        let c = arg_i64(args, 1, -1);
                        let s = if r >= 0 && c >= 0 {
                            csv.rows
                                .get(r as usize)
                                .and_then(|row| row.get(c as usize))
                                .cloned()
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        Variant::String(s)
                    }
                    "getcellbyname" => {
                        let r = arg_i64(args, 0, -1);
                        let col_name = arg_str(args, 1);
                        let s = if r >= 0
                            && let Some(c) = csv
                                .column_names
                                .iter()
                                .position(|cn| cn.eq_ignore_ascii_case(&col_name))
                        {
                            csv.rows
                                .get(r as usize)
                                .and_then(|row| row.get(c))
                                .cloned()
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        Variant::String(s)
                    }
                    "setcell" => {
                        let r = arg_i64(args, 0, -1);
                        let c = arg_i64(args, 1, -1);
                        if r < 0 || c < 0 {
                            return Ok(self.fail("Negative row or column index"));
                        }
                        let (ru, cu) = (r as usize, c as usize);
                        if csv.rows.len() <= ru {
                            csv.rows.resize_with(ru + 1, Vec::new);
                        }
                        if csv.rows[ru].len() <= cu {
                            csv.rows[ru].resize(cu + 1, String::new());
                        }
                        csv.rows[ru][cu] = arg_str(args, 2);
                        self.ok()
                    }
                    "setcellbyname" => {
                        let r = arg_i64(args, 0, -1);
                        let col_name = arg_str(args, 1);
                        let val = arg_str(args, 2);
                        if r < 0 {
                            return Ok(self.fail("Negative row index"));
                        }
                        let cu = if let Some(pos) = csv
                            .column_names
                            .iter()
                            .position(|cn| cn.eq_ignore_ascii_case(&col_name))
                        {
                            pos
                        } else {
                            csv.column_names.push(col_name);
                            csv.column_names.len() - 1
                        };
                        let ru = r as usize;
                        if csv.rows.len() <= ru {
                            csv.rows.resize_with(ru + 1, Vec::new);
                        }
                        if csv.rows[ru].len() <= cu {
                            csv.rows[ru].resize(cu + 1, String::new());
                        }
                        csv.rows[ru][cu] = val;
                        self.ok()
                    }
                    "deleterow" => {
                        let r = arg_i64(args, 0, -1);
                        if r >= 0 && (r as usize) < csv.rows.len() {
                            csv.rows.remove(r as usize);
                            self.ok()
                        } else {
                            Variant::Long(0)
                        }
                    }
                    "deletecolumn" => {
                        let c = arg_i64(args, 0, -1);
                        if c < 0 {
                            return Ok(Variant::Long(0));
                        }
                        let cu = c as usize;
                        if cu < csv.column_names.len() {
                            csv.column_names.remove(cu);
                        }
                        for row in &mut csv.rows {
                            if cu < row.len() {
                                row.remove(cu);
                            }
                        }
                        self.ok()
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfCsv member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::Xml(xml) => {
                let res = match low.as_str() {
                    "tag" => Variant::String(xml.tag.clone()),
                    "content" => Variant::String(xml.content.clone()),
                    "numchildren" => Variant::Long(xml.children.len() as i32),
                    "numattributes" => Variant::Long(xml.attrs.len() as i32),
                    "clear" => {
                        xml.content.clear();
                        xml.attrs.clear();
                        xml.children.clear();
                        Variant::Empty
                    }
                    "loadxml" => {
                        let raw = arg_str(args, 0);
                        match parse_xml_str(&raw) {
                            Ok(parsed) => {
                                **xml = parsed;
                                self.ok()
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    "loadxmlfile" => {
                        let path = arg_str(args, 0);
                        match std::fs::read_to_string(&path)
                            .map_err(|e| format!("LoadXmlFile `{path}` failed: {e}"))
                            .and_then(|s| parse_xml_str(&s))
                        {
                            Ok(parsed) => {
                                **xml = parsed;
                                self.ok()
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    "getxml" => Variant::String(format!(
                        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{}",
                        serialize_xml_node(xml, 0)
                    )),
                    "savexml" => {
                        let path = arg_str(args, 0);
                        let content = format!(
                            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{}",
                            serialize_xml_node(xml, 0)
                        );
                        match std::fs::write(&path, content) {
                            Ok(()) => self.ok(),
                            Err(e) => self.fail(format!("SaveXml `{path}` failed: {e}")),
                        }
                    }
                    "getattrvalue" => {
                        let name = arg_str(args, 0);
                        let val = xml
                            .attrs
                            .iter()
                            .find(|(k, _)| k.eq_ignore_ascii_case(&name))
                            .map(|(_, v)| v.clone())
                            .unwrap_or_default();
                        Variant::String(val)
                    }
                    "addattribute" | "updateattribute" => {
                        let k = arg_str(args, 0);
                        let v = arg_str(args, 1);
                        if let Some(slot) = xml
                            .attrs
                            .iter_mut()
                            .find(|(ek, _)| ek.eq_ignore_ascii_case(&k))
                        {
                            slot.1 = v;
                        } else if !k.is_empty() {
                            xml.attrs.push((k, v));
                        }
                        self.ok()
                    }
                    "newchild" => {
                        let tag = arg_str(args, 0);
                        let content = arg_str(args, 1);
                        let node = WolfXmlNode {
                            tag,
                            content,
                            attrs: Vec::new(),
                            children: Vec::new(),
                        };
                        xml.children.push(node.clone());
                        self.last_success = true;
                        wrap_component(WolfComponentKind::Xml(Box::new(node)))
                    }
                    "newchild2" => {
                        let tag = arg_str(args, 0);
                        let content = arg_str(args, 1);
                        xml.children.push(WolfXmlNode {
                            tag,
                            content,
                            attrs: Vec::new(),
                            children: Vec::new(),
                        });
                        Variant::Empty
                    }
                    "getchildcontent" => {
                        let tag_path = arg_str(args, 0);
                        Variant::String(eval_xml_path(xml, &tag_path))
                    }
                    "updatechildcontent" => {
                        let tag_path = arg_str(args, 0);
                        let val = arg_str(args, 1);
                        let mut cur = &mut **xml;
                        for seg in tag_path.split('|').map(str::trim).filter(|s| !s.is_empty()) {
                            let pos = cur
                                .children
                                .iter()
                                .position(|c| c.tag.eq_ignore_ascii_case(seg));
                            let idx = match pos {
                                Some(i) => i,
                                None => {
                                    cur.children.push(WolfXmlNode {
                                        tag: seg.to_string(),
                                        content: String::new(),
                                        attrs: Vec::new(),
                                        children: Vec::new(),
                                    });
                                    cur.children.len() - 1
                                }
                            };
                            cur = &mut cur.children[idx];
                        }
                        cur.content = val;
                        Variant::Empty
                    }
                    "findchild" | "getchildwithtag" => {
                        let tag = arg_str(args, 0);
                        if let Some(child) = xml
                            .children
                            .iter()
                            .find(|c| c.tag.eq_ignore_ascii_case(&tag))
                            .cloned()
                        {
                            self.last_success = true;
                            wrap_component(WolfComponentKind::Xml(Box::new(child)))
                        } else {
                            self.fail_obj(format!("Child `{tag}` not found"))
                        }
                    }
                    "getchild" => {
                        let idx = arg_i64(args, 0, -1);
                        if idx >= 0
                            && let Some(child) = xml.children.get(idx as usize).cloned()
                        {
                            self.last_success = true;
                            wrap_component(WolfComponentKind::Xml(Box::new(child)))
                        } else {
                            self.fail_obj("Child index out of range")
                        }
                    }
                    "findpath" | "wolfpath" => {
                        let query = arg_str(args, 0);
                        Variant::String(eval_xml_path(xml, &query))
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfXml member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::Ftp(ftp) => {
                let res = match low.as_str() {
                    "hostname" => Variant::String(ftp.hostname.clone()),
                    "port" => Variant::Long(ftp.port as i32),
                    "username" => Variant::String(ftp.username.clone()),
                    "password" => Variant::String(ftp.password.clone()),
                    "ssl" => Variant::Bool(ftp.ssl),
                    "authtls" => Variant::Bool(ftp.auth_tls),
                    "passive" => Variant::Bool(ftp.passive),
                    "remotedir" => Variant::String(ftp.remote_dir.clone()),
                    "isconnected" => Variant::Bool(ftp.connected),
                    "connect" => match ftp_run_session(ftp, FtpOp::Noop) {
                        Ok(_) => {
                            ftp.connected = true;
                            self.ok()
                        }
                        Err(e) => {
                            ftp.connected = false;
                            self.fail(e)
                        }
                    },
                    "disconnect" => {
                        ftp.connected = false;
                        self.ok()
                    }
                    "changeremotedir" => {
                        let dir = arg_str(args, 0);
                        let target = if dir.starts_with('/') {
                            dir
                        } else if ftp.remote_dir.ends_with('/') {
                            format!("{}{dir}", ftp.remote_dir)
                        } else {
                            format!("{}/{dir}", ftp.remote_dir)
                        };
                        match ftp_run_session(ftp, FtpOp::CheckDir(target.clone())) {
                            Ok(_) => {
                                ftp.remote_dir = target;
                                self.ok()
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                    "getcurrentremotedir" => Variant::String(ftp.remote_dir.clone()),
                    "createremotedir" => {
                        let dir = arg_str(args, 0);
                        match ftp_run_session(ftp, FtpOp::Mkdir(dir)) {
                            Ok(_) => self.ok(),
                            Err(e) => self.fail(e),
                        }
                    }
                    "removeremotedir" => {
                        let dir = arg_str(args, 0);
                        match ftp_run_session(ftp, FtpOp::Rmdir(dir)) {
                            Ok(_) => self.ok(),
                            Err(e) => self.fail(e),
                        }
                    }
                    "deleteremotefile" => {
                        let f = arg_str(args, 0);
                        match ftp_run_session(ftp, FtpOp::Delete(f)) {
                            Ok(_) => self.ok(),
                            Err(e) => self.fail(e),
                        }
                    }
                    "renameremotefile" => {
                        let from = arg_str(args, 0);
                        let to = arg_str(args, 1);
                        match ftp_run_session(ftp, FtpOp::Rename(from, to)) {
                            Ok(_) => self.ok(),
                            Err(e) => self.fail(e),
                        }
                    }
                    "putfile" => {
                        let local = arg_str(args, 0);
                        let remote = arg_str(args, 1);
                        match std::fs::read(&local)
                            .map_err(|e| format!("Read `{local}` failed: {e}"))
                            .and_then(|data| ftp_run_session(ftp, FtpOp::Stor(remote, data)))
                        {
                            Ok(_) => self.ok(),
                            Err(e) => self.fail(e),
                        }
                    }
                    "putfilefromtextdata" => {
                        let remote = arg_str(args, 0);
                        let text = arg_str(args, 1);
                        match ftp_run_session(ftp, FtpOp::Stor(remote, text.into_bytes())) {
                            Ok(_) => self.ok(),
                            Err(e) => self.fail(e),
                        }
                    }
                    "getfile" => {
                        let remote = arg_str(args, 0);
                        let local = arg_str(args, 1);
                        match ftp_run_session(ftp, FtpOp::Retr(remote))
                            .and_then(|bytes| std::fs::write(&local, bytes).map_err(|e| e.to_string()))
                        {
                            Ok(()) => self.ok(),
                            Err(e) => self.fail(e),
                        }
                    }
                    "getremotefiletextdata" | "getremotefiletextc" => {
                        let remote = arg_str(args, 0);
                        match ftp_run_session(ftp, FtpOp::Retr(remote)) {
                            Ok(bytes) => {
                                self.last_success = true;
                                Variant::String(String::from_utf8_lossy(&bytes).to_string())
                            }
                            Err(e) => self.fail_str(e),
                        }
                    }
                    "getsizebyname" => {
                        let remote = arg_str(args, 0);
                        match ftp_run_session(ftp, FtpOp::Size(remote)) {
                            Ok(bytes) => {
                                let sz = String::from_utf8_lossy(&bytes)
                                    .trim()
                                    .parse::<i32>()
                                    .unwrap_or(-1);
                                self.last_success = true;
                                Variant::Long(sz)
                            }
                            Err(e) => {
                                self.last_success = false;
                                self.last_error = e;
                                Variant::Long(-1)
                            }
                        }
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfFtp member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::MailMan(mm) => {
                let res = match low.as_str() {
                    "smtphost" => Variant::String(mm.smtp_host.clone()),
                    "smtpport" => Variant::Long(mm.smtp_port as i32),
                    "smtpusername" => Variant::String(mm.smtp_username.clone()),
                    "smtppassword" => Variant::String(mm.smtp_password.clone()),
                    "smtpssl" => Variant::Bool(mm.smtp_ssl),
                    "starttls" => Variant::Bool(mm.start_tls),
                    "closesmtpconnection" => self.ok(),
                    "rendertomime" => {
                        let Some(email) = extract_email(args.first()) else {
                            return Ok(self.fail_str("RenderToMime expected WolfEmail"));
                        };
                        self.last_success = true;
                        Variant::String(build_rfc5322_mime(&email))
                    }
                    "verifysmtpconnection" => match smtp_send_or_verify(mm, None) {
                        Ok(()) => self.ok(),
                        Err(e) => self.fail(e),
                    },
                    "sendemail" => {
                        let Some(email) = extract_email(args.first()) else {
                            return Ok(self.fail("SendEmail expected WolfEmail"));
                        };
                        match smtp_send_or_verify(mm, Some(&email)) {
                            Ok(()) => self.ok(),
                            Err(e) => self.fail(e),
                        }
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfMailMan member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }

            WolfComponentKind::Email(em) => {
                let res = match low.as_str() {
                    "subject" => Variant::String(em.subject.clone()),
                    "body" | "getplaintextbody" => Variant::String(em.body.clone()),
                    "htmlbody" | "gethtmlbody" => Variant::String(em.html_body.clone()),
                    "from" => Variant::String(em.from.clone()),
                    "replyto" => Variant::String(em.reply_to.clone()),
                    "to" => Variant::String(
                        em.to_list
                            .iter()
                            .map(|(n, a)| format_mailbox(n, a))
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                    "numattachments" => Variant::Long(em.attachments.len() as i32),
                    "addto" => {
                        em.to_list.push((arg_str(args, 0), arg_str(args, 1)));
                        self.ok()
                    }
                    "addcc" => {
                        em.cc_list.push((arg_str(args, 0), arg_str(args, 1)));
                        self.ok()
                    }
                    "addbcc" => {
                        em.bcc_list.push((arg_str(args, 0), arg_str(args, 1)));
                        self.ok()
                    }
                    "clearto" => {
                        em.to_list.clear();
                        Variant::Empty
                    }
                    "sethtmlbody" | "addhtmlalternativebody" => {
                        em.html_body = arg_str(args, 0);
                        self.ok()
                    }
                    "addplaintextalternativebody" => {
                        em.body = arg_str(args, 0);
                        self.ok()
                    }
                    "addheaderfield" => {
                        em.headers.push((arg_str(args, 0), arg_str(args, 1)));
                        Variant::Empty
                    }
                    "addfileattachment" => {
                        let path = arg_str(args, 0);
                        match std::fs::read(&path) {
                            Ok(data) => {
                                let fname = Path::new(&path)
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("attachment.bin")
                                    .to_string();
                                em.attachments.push(EmailAttachment {
                                    filename: fname,
                                    content_type: "application/octet-stream".to_string(),
                                    data,
                                });
                                Variant::String("application/octet-stream".to_string())
                            }
                            Err(e) => self.fail_str(format!("AddFileAttachment `{path}` failed: {e}")),
                        }
                    }
                    "addstringattachment" => {
                        let fname = arg_str(args, 0);
                        let content = arg_str(args, 1);
                        em.attachments.push(EmailAttachment {
                            filename: fname,
                            content_type: "text/plain; charset=utf-8".to_string(),
                            data: content.into_bytes(),
                        });
                        self.ok()
                    }
                    "getmime" => Variant::String(build_rfc5322_mime(em)),
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Unknown WolfEmail member `{member}`"
                        )));
                    }
                };
                Ok(res)
            }
        }
    }

    pub fn set_prop(&mut self, member: &str, val: Variant) -> Result<(), RuntimeError> {
        let low = member.to_ascii_lowercase();
        match &mut self.kind {
            WolfComponentKind::Global {
                default_utf8,
                verbose_logging,
            } => match low.as_str() {
                "defaultutf8" => *default_utf8 = val.to_bool()?,
                "verboselogging" => *verbose_logging = val.to_bool()?,
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfGlobal property `{member}`"
                    )));
                }
            },
            WolfComponentKind::JsonObject { emit_compact, .. }
            | WolfComponentKind::JsonArray { emit_compact, .. } => match low.as_str() {
                "emitcompact" => *emit_compact = val.to_bool()?,
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign JSON property `{member}`"
                    )));
                }
            },
            WolfComponentKind::StringBuilder { buf } => match low.as_str() {
                "text" => *buf = val.to_vb_string(),
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfStringBuilder property `{member}`"
                    )));
                }
            },
            WolfComponentKind::Crypt(st) => match low.as_str() {
                "cryptalgorithm" => st.crypt_algorithm = val.to_vb_string().to_ascii_lowercase(),
                "ciphermode" => st.cipher_mode = val.to_vb_string().to_ascii_lowercase(),
                "keylength" => st.key_length = val.to_i64()?.clamp(128, 256) as usize,
                "paddingscheme" => st.padding_scheme = val.to_i64()?,
                "encodingmode" => st.encoding_mode = val.to_vb_string().to_ascii_lowercase(),
                "hashalgorithm" => st.hash_algorithm = val.to_vb_string().to_ascii_lowercase(),
                "charset" => st.charset = val.to_vb_string().to_ascii_lowercase(),
                "secretkeyhex" => {
                    let s = val.to_vb_string();
                    if !s.trim().is_empty() {
                        match decode_bytes(s.trim(), "hex") {
                            Ok(raw) => st.secret_key = raw,
                            Err(e) => return Err(RuntimeError::invalid_proc_call(e)),
                        }
                    }
                }
                "ivhex" => {
                    let s = val.to_vb_string();
                    if !s.trim().is_empty() {
                        match decode_bytes(s.trim(), "hex") {
                            Ok(raw) => st.iv = raw,
                            Err(e) => return Err(RuntimeError::invalid_proc_call(e)),
                        }
                    }
                }
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfCrypt property `{member}`"
                    )));
                }
            },
            WolfComponentKind::Jwt { auto_compact } => match low.as_str() {
                "autocompact" => *auto_compact = val.to_bool()?,
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfJwt property `{member}`"
                    )));
                }
            },
            WolfComponentKind::Http(http) => match low.as_str() {
                "useragent" => http.user_agent = val.to_vb_string(),
                "accept" => http.accept = val.to_vb_string(),
                "authtoken" => http.auth_token = val.to_vb_string(),
                "login" => http.login = val.to_vb_string(),
                "password" => http.password = val.to_vb_string(),
                "basicauth" => http.basic_auth = val.to_bool()?,
                "connecttimeout" => http.connect_timeout = val.to_i64()?.max(1) as u64,
                "readtimeout" => http.read_timeout = val.to_i64()?.max(1) as u64,
                "followredirects" => http.follow_redirects = val.to_bool()?,
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfHttp property `{member}`"
                    )));
                }
            },
            WolfComponentKind::HttpRequest(req) => match low.as_str() {
                "httpverb" => req.http_verb = val.to_vb_string(),
                "path" => req.path = val.to_vb_string(),
                "contenttype" => req.content_type = val.to_vb_string(),
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfHttpRequest property `{member}`"
                    )));
                }
            },
            WolfComponentKind::Zip(zip) => match low.as_str() {
                "filename" => zip.file_name = val.to_vb_string(),
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfZip property `{member}`"
                    )));
                }
            },
            WolfComponentKind::Gzip { filename } => match low.as_str() {
                "filename" => *filename = val.to_vb_string(),
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfGzip property `{member}`"
                    )));
                }
            },
            WolfComponentKind::Csv(csv) => match low.as_str() {
                "hascolumnnames" => csv.has_column_names = val.to_bool()?,
                "delimiter" => {
                    let s = val.to_vb_string();
                    if let Some(ch) = s.chars().next() {
                        csv.delimiter = ch;
                    }
                }
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfCsv property `{member}`"
                    )));
                }
            },
            WolfComponentKind::Xml(xml) => match low.as_str() {
                "tag" => xml.tag = val.to_vb_string(),
                "content" => xml.content = val.to_vb_string(),
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfXml property `{member}`"
                    )));
                }
            },
            WolfComponentKind::Ftp(ftp) => match low.as_str() {
                "hostname" => ftp.hostname = val.to_vb_string(),
                "port" => ftp.port = val.to_i64()?.clamp(1, 65535) as u16,
                "username" => ftp.username = val.to_vb_string(),
                "password" => ftp.password = val.to_vb_string(),
                "ssl" => ftp.ssl = val.to_bool()?,
                "authtls" => ftp.auth_tls = val.to_bool()?,
                "passive" => ftp.passive = val.to_bool()?,
                "remotedir" => ftp.remote_dir = val.to_vb_string(),
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfFtp property `{member}`"
                    )));
                }
            },
            WolfComponentKind::MailMan(mm) => match low.as_str() {
                "smtphost" => mm.smtp_host = val.to_vb_string(),
                "smtpport" => mm.smtp_port = val.to_i64()?.clamp(1, 65535) as u16,
                "smtpusername" => mm.smtp_username = val.to_vb_string(),
                "smtppassword" => mm.smtp_password = val.to_vb_string(),
                "smtpssl" => mm.smtp_ssl = val.to_bool()?,
                "starttls" => mm.start_tls = val.to_bool()?,
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfMailMan property `{member}`"
                    )));
                }
            },
            WolfComponentKind::Email(em) => match low.as_str() {
                "subject" => em.subject = val.to_vb_string(),
                "body" => em.body = val.to_vb_string(),
                "htmlbody" => em.html_body = val.to_vb_string(),
                "from" | "fromaddress" => em.from = val.to_vb_string(),
                "replyto" => em.reply_to = val.to_vb_string(),
                "to" => {
                    em.to_list.clear();
                    let s = val.to_vb_string();
                    if !s.trim().is_empty() {
                        em.to_list.push((String::new(), s));
                    }
                }
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign WolfEmail property `{member}`"
                    )));
                }
            },
            _ => {
                return Err(RuntimeError::invalid_proc_call(format!(
                    "Cannot assign property `{member}` on {}",
                    self.class_name()
                )));
            }
        }
        Ok(())
    }
}

// ─── Argument & Variant Helpers ─────────────────────────────────────────────

fn wrap_component(kind: WolfComponentKind) -> Variant {
    Variant::Object(Some(ObjectRef::WolfComponent(shared(
        WolfComponentInstance {
            last_success: true,
            last_error: String::new(),
            kind,
        },
    ))))
}

fn arg_str(args: &[Variant], idx: usize) -> String {
    args.get(idx)
        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty | Variant::Null))
        .map(Variant::to_vb_string)
        .unwrap_or_default()
}

fn arg_str_or(args: &[Variant], idx: usize, fallback: &str) -> String {
    let s = arg_str(args, idx);
    if s.is_empty() {
        fallback.to_string()
    } else {
        s
    }
}

fn arg_i64(args: &[Variant], idx: usize, default: i64) -> i64 {
    args.get(idx)
        .and_then(|v| v.to_i64().ok())
        .unwrap_or(default)
}

fn arg_bool(args: &[Variant], idx: usize, default: bool) -> bool {
    args.get(idx)
        .and_then(|v| v.to_bool().ok())
        .unwrap_or(default)
}

fn variant_to_bytes(v: Option<&Variant>) -> Vec<u8> {
    match v {
        Some(Variant::Array(arr)) => arr
            .borrow()
            .data
            .iter()
            .map(|el| (el.to_i64().unwrap_or(0) & 0xFF) as u8)
            .collect(),
        Some(Variant::Object(Some(ObjectRef::WolfComponent(inst)))) => inst
            .try_borrow()
            .ok()
            .and_then(|g| {
                if let WolfComponentKind::BinData { bytes } = &g.kind {
                    Some(bytes.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default(),
        Some(other) => other.to_vb_string().into_bytes(),
        None => Vec::new(),
    }
}

fn bytes_to_vb_array(bytes: &[u8]) -> Variant {
    let data: Vec<Variant> = bytes.iter().map(|&b| Variant::Byte(b)).collect();
    let upper = (data.len() as i64) - 1;
    Variant::Array(shared(VbArray {
        bounds: vec![ArrayBounds { lower: 0, upper }],
        data,
        elem_type: VarTypeSpec::Byte,
    }))
}

fn extract_sb_text(v: Option<&Variant>) -> Option<String> {
    if let Some(Variant::Object(Some(ObjectRef::WolfComponent(inst)))) = v
        && let Ok(guard) = inst.try_borrow()
        && let WolfComponentKind::StringBuilder { buf } = &guard.kind
    {
        return Some(buf.clone());
    }
    None
}

fn push_into_sb(v: Option<&Variant>, text: &str) -> bool {
    if let Some(Variant::Object(Some(ObjectRef::WolfComponent(inst)))) = v
        && let Ok(mut guard) = inst.try_borrow_mut()
        && let WolfComponentKind::StringBuilder { buf } = &mut guard.kind
    {
        buf.push_str(text);
        return true;
    }
    false
}

fn extract_bd_bytes(v: Option<&Variant>) -> Option<Vec<u8>> {
    if let Some(Variant::Object(Some(ObjectRef::WolfComponent(inst)))) = v
        && let Ok(guard) = inst.try_borrow()
        && let WolfComponentKind::BinData { bytes } = &guard.kind
    {
        return Some(bytes.clone());
    }
    None
}

fn replace_bd_bytes(v: Option<&Variant>, new_bytes: Vec<u8>) -> bool {
    if let Some(Variant::Object(Some(ObjectRef::WolfComponent(inst)))) = v
        && let Ok(mut guard) = inst.try_borrow_mut()
        && let WolfComponentKind::BinData { bytes } = &mut guard.kind
    {
        *bytes = new_bytes;
        return true;
    }
    false
}

fn extract_json_text(v: Option<&Variant>) -> Option<String> {
    if let Some(Variant::Object(Some(ObjectRef::WolfComponent(inst)))) = v
        && let Ok(guard) = inst.try_borrow()
        && let WolfComponentKind::JsonObject { value, .. } = &guard.kind
    {
        return serde_json::to_string(value).ok();
    }
    None
}

fn extract_http_req(v: Option<&Variant>) -> Option<WolfHttpReqState> {
    if let Some(Variant::Object(Some(ObjectRef::WolfComponent(inst)))) = v
        && let Ok(guard) = inst.try_borrow()
        && let WolfComponentKind::HttpRequest(req) = &guard.kind
    {
        return Some((**req).clone());
    }
    None
}

fn extract_email(v: Option<&Variant>) -> Option<WolfEmailState> {
    if let Some(Variant::Object(Some(ObjectRef::WolfComponent(inst)))) = v
        && let Ok(guard) = inst.try_borrow()
        && let WolfComponentKind::Email(em) = &guard.kind
    {
        return Some((**em).clone());
    }
    None
}

fn extract_between(text: &str, begin_mark: &str, end_mark: &str) -> Option<String> {
    let start = if begin_mark.is_empty() {
        0
    } else {
        text.find(begin_mark)? + begin_mark.len()
    };
    let rem = &text[start..];
    let end = if end_mark.is_empty() {
        rem.len()
    } else {
        rem.find(end_mark)?
    };
    Some(rem[..end].to_string())
}

// ─── Encoding, Hashing, HMAC & AES-CBC/ECB ──────────────────────────────────

fn encode_bytes(bytes: &[u8], mode: &str) -> String {
    match mode.trim().to_ascii_lowercase().as_str() {
        "base64" => B64_STD.encode(bytes),
        "base64url" | "base64_url" => B64_URL.encode(bytes),
        "hexlower" | "hex_lower" => {
            let mut s = String::with_capacity(bytes.len() * 2);
            for b in bytes {
                use std::fmt::Write;
                let _ = write!(&mut s, "{b:02x}");
            }
            s
        }
        "url" => {
            let mut s = String::with_capacity(bytes.len() * 3);
            for &b in bytes {
                if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                    s.push(b as char);
                } else {
                    use std::fmt::Write;
                    let _ = write!(&mut s, "%{b:02X}");
                }
            }
            s
        }
        _ => {
            // Default: uppercase HEX (classic VB6 / Crypt2 default)
            let mut s = String::with_capacity(bytes.len() * 2);
            for b in bytes {
                use std::fmt::Write;
                let _ = write!(&mut s, "{b:02X}");
            }
            s
        }
    }
}

fn decode_bytes(encoded: &str, mode: &str) -> Result<Vec<u8>, String> {
    let clean = encoded.trim();
    match mode.trim().to_ascii_lowercase().as_str() {
        "base64" => {
            let compact: String = clean.chars().filter(|c| !c.is_whitespace()).collect();
            B64_STD
                .decode(compact.as_bytes())
                .map_err(|e| format!("Base64 decode error: {e}"))
        }
        "base64url" | "base64_url" => {
            let compact = clean.trim_end_matches('=');
            B64_URL
                .decode(compact.as_bytes())
                .map_err(|e| format!("Base64Url decode error: {e}"))
        }
        "url" => {
            let bytes = clean.as_bytes();
            let mut out = Vec::with_capacity(bytes.len());
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'%'
                    && i + 2 < bytes.len()
                    && let Ok(v) = u8::from_str_radix(&clean[i + 1..i + 3], 16)
                {
                    out.push(v);
                    i += 3;
                    continue;
                }
                if bytes[i] == b'+' {
                    out.push(b' ');
                } else {
                    out.push(bytes[i]);
                }
                i += 1;
            }
            Ok(out)
        }
        "ascii" | "utf-8" | "utf8" => Ok(clean.as_bytes().to_vec()),
        _ => {
            // Hex
            let hex_clean: String = clean.chars().filter(|c| !c.is_whitespace()).collect();
            if !hex_clean.len().is_multiple_of(2) {
                return Err("Hex string must have an even number of digits".to_string());
            }
            let mut out = Vec::with_capacity(hex_clean.len() / 2);
            for idx in (0..hex_clean.len()).step_by(2) {
                let byte = u8::from_str_radix(&hex_clean[idx..idx + 2], 16)
                    .map_err(|e| format!("Invalid hex byte: {e}"))?;
                out.push(byte);
            }
            Ok(out)
        }
    }
}

fn decode_b64url_utf8(part: &str) -> Option<String> {
    let raw = B64_URL.decode(part.trim_end_matches('=')).ok()?;
    String::from_utf8(raw).ok()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn compute_hash(alg: &str, data: &[u8]) -> Vec<u8> {
    match alg.trim().to_ascii_lowercase().as_str() {
        "md5" | "md-5" => Md5::digest(data).to_vec(),
        "sha1" | "sha-1" => Sha1::digest(data).to_vec(),
        "sha384" | "sha-384" => Sha384::digest(data).to_vec(),
        "sha512" | "sha-512" => Sha512::digest(data).to_vec(),
        _ => Sha256::digest(data).to_vec(),
    }
}

fn compute_hmac(alg: &str, key: &[u8], data: &[u8]) -> Vec<u8> {
    match alg.trim().to_ascii_lowercase().as_str() {
        "md5" | "md-5" => {
            let mut mac = <HmacMd5 as Mac>::new_from_slice(key).expect("HMAC key");
            mac.update(data);
            mac.finalize().into_bytes().to_vec()
        }
        "sha1" | "sha-1" => {
            let mut mac = <HmacSha1 as Mac>::new_from_slice(key).expect("HMAC key");
            mac.update(data);
            mac.finalize().into_bytes().to_vec()
        }
        "sha384" | "sha-384" => {
            let mut mac = <HmacSha384 as Mac>::new_from_slice(key).expect("HMAC key");
            mac.update(data);
            mac.finalize().into_bytes().to_vec()
        }
        "sha512" | "sha-512" => {
            let mut mac = <HmacSha512 as Mac>::new_from_slice(key).expect("HMAC key");
            mac.update(data);
            mac.finalize().into_bytes().to_vec()
        }
        _ => {
            let mut mac = <HmacSha256 as Mac>::new_from_slice(key).expect("HMAC key");
            mac.update(data);
            mac.finalize().into_bytes().to_vec()
        }
    }
}

fn normalized_key_iv(st: &WolfCryptState) -> (Vec<u8>, [u8; 16]) {
    let key_bytes = match st.key_length {
        128 => 16,
        192 => 24,
        _ => 32,
    };
    let mut key = vec![0u8; key_bytes];
    let copy_k = st.secret_key.len().min(key_bytes);
    key[..copy_k].copy_from_slice(&st.secret_key[..copy_k]);

    let mut iv = [0u8; 16];
    let copy_iv = st.iv.len().min(16);
    iv[..copy_iv].copy_from_slice(&st.iv[..copy_iv]);
    (key, iv)
}

fn aes_encrypt(st: &WolfCryptState, plaintext: &[u8]) -> Result<Vec<u8>, String> {
    if st.crypt_algorithm == "none" {
        return Ok(plaintext.to_vec());
    }
    let (key, iv) = normalized_key_iv(st);
    let ecb = st.cipher_mode == "ecb";
    match key.len() {
        16 => {
            if ecb {
                let cipher = Aes128::new_from_slice(&key).map_err(|e| e.to_string())?;
                Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(plaintext))
            } else {
                let cipher =
                    cbc::Encryptor::<Aes128>::new_from_slices(&key, &iv).map_err(|e| e.to_string())?;
                Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(plaintext))
            }
        }
        24 => {
            if ecb {
                let cipher = Aes192::new_from_slice(&key).map_err(|e| e.to_string())?;
                Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(plaintext))
            } else {
                let cipher =
                    cbc::Encryptor::<Aes192>::new_from_slices(&key, &iv).map_err(|e| e.to_string())?;
                Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(plaintext))
            }
        }
        _ => {
            if ecb {
                let cipher = Aes256::new_from_slice(&key).map_err(|e| e.to_string())?;
                Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(plaintext))
            } else {
                let cipher =
                    cbc::Encryptor::<Aes256>::new_from_slices(&key, &iv).map_err(|e| e.to_string())?;
                Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(plaintext))
            }
        }
    }
}

fn aes_decrypt(st: &WolfCryptState, ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    if st.crypt_algorithm == "none" {
        return Ok(ciphertext.to_vec());
    }
    let (key, iv) = normalized_key_iv(st);
    let ecb = st.cipher_mode == "ecb";
    match key.len() {
        16 => {
            if ecb {
                let cipher = Aes128::new_from_slice(&key).map_err(|e| e.to_string())?;
                cipher
                    .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
                    .map_err(|_| "AES-128-ECB padding/decryption failed".to_string())
            } else {
                let cipher =
                    cbc::Decryptor::<Aes128>::new_from_slices(&key, &iv).map_err(|e| e.to_string())?;
                cipher
                    .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
                    .map_err(|_| "AES-128-CBC padding/decryption failed".to_string())
            }
        }
        24 => {
            if ecb {
                let cipher = Aes192::new_from_slice(&key).map_err(|e| e.to_string())?;
                cipher
                    .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
                    .map_err(|_| "AES-192-ECB padding/decryption failed".to_string())
            } else {
                let cipher =
                    cbc::Decryptor::<Aes192>::new_from_slices(&key, &iv).map_err(|e| e.to_string())?;
                cipher
                    .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
                    .map_err(|_| "AES-192-CBC padding/decryption failed".to_string())
            }
        }
        _ => {
            if ecb {
                let cipher = Aes256::new_from_slice(&key).map_err(|e| e.to_string())?;
                cipher
                    .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
                    .map_err(|_| "AES-256-ECB padding/decryption failed".to_string())
            } else {
                let cipher =
                    cbc::Decryptor::<Aes256>::new_from_slices(&key, &iv).map_err(|e| e.to_string())?;
                cipher
                    .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
                    .map_err(|_| "AES-256-CBC padding/decryption failed".to_string())
            }
        }
    }
}

// ─── JSON Path Navigation (`customer.orders[0].total`) ──────────────────────

#[derive(Debug)]
enum JsonPathSeg {
    Key(String),
    Index(usize),
}

fn parse_json_path(path: &str) -> Vec<JsonPathSeg> {
    let mut segs = Vec::new();
    for part in path.split('.') {
        if part.is_empty() {
            continue;
        }
        let mut rem = part;
        while let Some(b_open) = rem.find('[') {
            let prefix = &rem[..b_open];
            if !prefix.is_empty() {
                segs.push(JsonPathSeg::Key(prefix.to_string()));
            }
            if let Some(b_close) = rem[b_open + 1..].find(']') {
                let idx_str = &rem[b_open + 1..b_open + 1 + b_close];
                if let Ok(idx) = idx_str.trim().parse::<usize>() {
                    segs.push(JsonPathSeg::Index(idx));
                }
                rem = &rem[b_open + 1 + b_close + 1..];
            } else {
                break;
            }
        }
        if !rem.is_empty() {
            segs.push(JsonPathSeg::Key(rem.to_string()));
        }
    }
    segs
}

fn json_get_path<'a>(root: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    let segs = parse_json_path(path);
    let mut cur = root;
    for seg in segs {
        match seg {
            JsonPathSeg::Key(k) => cur = cur.as_object()?.get(&k)?,
            JsonPathSeg::Index(i) => cur = cur.as_array()?.get(i)?,
        }
    }
    Some(cur)
}

fn json_set_path(root: &mut serde_json::Value, path: &str, new_val: serde_json::Value) {
    let segs = parse_json_path(path);
    if segs.is_empty() {
        *root = new_val;
        return;
    }
    let mut cur = root;
    for idx in 0..segs.len() - 1 {
        let next_is_index = matches!(segs.get(idx + 1), Some(JsonPathSeg::Index(_)));
        match &segs[idx] {
            JsonPathSeg::Key(k) => {
                if !cur.is_object() {
                    *cur = serde_json::Value::Object(serde_json::Map::new());
                }
                let obj = cur.as_object_mut().expect("obj");
                cur = obj.entry(k.clone()).or_insert_with(|| {
                    if next_is_index {
                        serde_json::Value::Array(Vec::new())
                    } else {
                        serde_json::Value::Object(serde_json::Map::new())
                    }
                });
            }
            JsonPathSeg::Index(i) => {
                if !cur.is_array() {
                    *cur = serde_json::Value::Array(Vec::new());
                }
                let arr = cur.as_array_mut().expect("arr");
                while arr.len() <= *i {
                    arr.push(if next_is_index {
                        serde_json::Value::Array(Vec::new())
                    } else {
                        serde_json::Value::Object(serde_json::Map::new())
                    });
                }
                cur = &mut arr[*i];
            }
        }
    }
    match segs.last().expect("non-empty") {
        JsonPathSeg::Key(k) => {
            if !cur.is_object() {
                *cur = serde_json::Value::Object(serde_json::Map::new());
            }
            cur.as_object_mut().expect("obj").insert(k.clone(), new_val);
        }
        JsonPathSeg::Index(i) => {
            if !cur.is_array() {
                *cur = serde_json::Value::Array(Vec::new());
            }
            let arr = cur.as_array_mut().expect("arr");
            while arr.len() <= *i {
                arr.push(serde_json::Value::Null);
            }
            arr[*i] = new_val;
        }
    }
}

fn insert_at_json_arr(items: &mut Vec<serde_json::Value>, idx: i64, val: serde_json::Value) {
    if idx < 0 || (idx as usize) >= items.len() {
        items.push(val);
    } else {
        items.insert(idx as usize, val);
    }
}

fn json_val_to_string(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn json_val_to_i64(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        serde_json::Value::Bool(b) => i64::from(*b),
        serde_json::Value::String(s) => s.trim().parse::<i64>().unwrap_or(0),
        _ => 0,
    }
}

fn json_val_to_f64(v: &serde_json::Value) -> f64 {
    match v {
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
        serde_json::Value::Bool(b) => if *b { 1.0 } else { 0.0 },
        serde_json::Value::String(s) => s.trim().parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn json_val_to_bool(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_i64().unwrap_or(0) != 0,
        serde_json::Value::String(s) => {
            matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "1" | "-1" | "yes")
        }
        _ => false,
    }
}

// ─── HTTP Execution (`WolfHttp`) ────────────────────────────────────────────

fn encode_form_params(params: &[(String, String)]) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in params {
        ser.append_pair(k, v);
    }
    ser.finish()
}

fn execute_wolf_http(
    http: &mut WolfHttpState,
    verb: &str,
    target_url: &str,
    content_type: Option<&str>,
    body: Option<&[u8]>,
) -> Result<WolfHttpRespState, String> {
    let max_redirs = if http.follow_redirects { 8 } else { 0 };
    let timeout = http.connect_timeout.max(http.read_timeout).max(1);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout)))
        .http_status_as_error(false)
        .max_redirects(max_redirs)
        .build()
        .into();

    let mut auth_header: Option<String> = None;
    if !http.auth_token.is_empty() {
        if http.auth_token.contains(' ') {
            auth_header = Some(http.auth_token.clone());
        } else {
            auth_header = Some(format!("Bearer {}", http.auth_token));
        }
    } else if http.basic_auth || !http.login.is_empty() {
        let creds = format!("{}:{}", http.login, http.password);
        auth_header = Some(format!("Basic {}", B64_STD.encode(creds.as_bytes())));
    }

    let resp_res = match verb {
        "POST" => {
            let mut r = agent
                .post(target_url)
                .header("User-Agent", &http.user_agent)
                .header("Accept", &http.accept);
            if let Some(ct) = content_type {
                r = r.header("Content-Type", ct);
            }
            if let Some(ref ah) = auth_header {
                r = r.header("Authorization", ah);
            }
            for (k, v) in &http.headers {
                r = r.header(k, v);
            }
            r.send(body.unwrap_or(&[]))
        }
        "PUT" => {
            let mut r = agent
                .put(target_url)
                .header("User-Agent", &http.user_agent)
                .header("Accept", &http.accept);
            if let Some(ct) = content_type {
                r = r.header("Content-Type", ct);
            }
            if let Some(ref ah) = auth_header {
                r = r.header("Authorization", ah);
            }
            for (k, v) in &http.headers {
                r = r.header(k, v);
            }
            r.send(body.unwrap_or(&[]))
        }
        "DELETE" => {
            let mut r = agent
                .delete(target_url)
                .header("User-Agent", &http.user_agent)
                .header("Accept", &http.accept);
            if let Some(ref ah) = auth_header {
                r = r.header("Authorization", ah);
            }
            for (k, v) in &http.headers {
                r = r.header(k, v);
            }
            r.call()
        }
        "HEAD" => {
            let mut r = agent
                .head(target_url)
                .header("User-Agent", &http.user_agent)
                .header("Accept", &http.accept);
            if let Some(ref ah) = auth_header {
                r = r.header("Authorization", ah);
            }
            for (k, v) in &http.headers {
                r = r.header(k, v);
            }
            r.call()
        }
        _ => {
            let mut r = agent
                .get(target_url)
                .header("User-Agent", &http.user_agent)
                .header("Accept", &http.accept);
            if let Some(ref ah) = auth_header {
                r = r.header("Authorization", ah);
            }
            for (k, v) in &http.headers {
                r = r.header(k, v);
            }
            r.call()
        }
    };

    let mut resp = resp_res.map_err(|e| format!("HTTP request failed: {e}"))?;
    let status_code = resp.status().as_u16() as i32;
    let status_text = resp
        .status()
        .canonical_reason()
        .unwrap_or("")
        .to_string();
    let final_uri = resp.get_uri().to_string();
    http.last_status = status_code;
    http.last_status_text = status_text.clone();
    http.was_redirected = !final_uri.is_empty() && final_uri != target_url;
    http.final_redirect_url = if http.was_redirected {
        final_uri.clone()
    } else {
        String::new()
    };

    let mut headers = Vec::new();
    let mut header_lines = Vec::new();
    for (k, v) in resp.headers() {
        if let Ok(vs) = v.to_str() {
            headers.push((k.as_str().to_string(), vs.to_string()));
            header_lines.push(format!("{}: {}", k.as_str(), vs));
        }
    }
    http.last_header = header_lines.join("\r\n");

    let body_bytes = resp
        .body_mut()
        .read_to_vec()
        .map_err(|e| format!("Failed reading HTTP body: {e}"))?;
    let domain = url::Url::parse(if final_uri.is_empty() {
        target_url
    } else {
        &final_uri
    })
    .ok()
    .and_then(|u| u.host_str().map(String::from))
    .unwrap_or_default();

    Ok(WolfHttpRespState {
        status_code,
        status_line: format!("HTTP/1.1 {status_code} {status_text}"),
        status_text,
        domain,
        headers,
        body: body_bytes,
    })
}

// ─── Pure-Rust PKZIP & GZIP (`WolfZip` / `WolfGzip`) ────────────────────────

fn gzip_compress(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(data).map_err(|e| e.to_string())?;
    enc.finish().map_err(|e| e.to_string())
}

fn gzip_decompress(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut dec = GzDecoder::new(data);
    let mut out = Vec::new();
    dec.read_to_end(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

fn sanitize_zip_entry_name(raw: &str) -> String {
    let normalized = raw.replace('\\', "/");
    let mut clean_parts = Vec::new();
    for comp in Path::new(&normalized).components() {
        if let Component::Normal(seg) = comp
            && let Some(s) = seg.to_str()
            && !s.is_empty()
        {
            clean_parts.push(s);
        }
    }
    clean_parts.join("/")
}

fn upsert_zip_entry(entries: &mut Vec<ZipEntryItem>, item: ZipEntryItem) {
    if let Some(existing) = entries
        .iter_mut()
        .find(|e| e.file_name.eq_ignore_ascii_case(&item.file_name))
    {
        *existing = item;
    } else {
        entries.push(item);
    }
}

fn append_fs_path_to_zip(
    entries: &mut Vec<ZipEntryItem>,
    path: &Path,
    save_extra_path: bool,
) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("Path `{}` does not exist", path.display()));
    }
    if path.is_file() {
        let name = if save_extra_path {
            sanitize_zip_entry_name(&path.to_string_lossy())
        } else {
            path.file_name()
                .and_then(|n| n.to_str())
                .map(sanitize_zip_entry_name)
                .unwrap_or_default()
        };
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        upsert_zip_entry(
            entries,
            ZipEntryItem {
                file_name: name,
                data,
                is_dir: false,
            },
        );
        return Ok(());
    }
    let base = if save_extra_path {
        Path::new("")
    } else {
        path.parent().unwrap_or(path)
    };
    walk_dir_into_zip(entries, path, base, true)
}

fn walk_dir_into_zip(
    entries: &mut Vec<ZipEntryItem>,
    dir: &Path,
    base: &Path,
    recurse: bool,
) -> Result<(), String> {
    let rd = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    for ent in rd {
        let ent = ent.map_err(|e| e.to_string())?;
        let p = ent.path();
        if p.is_dir() {
            if recurse {
                walk_dir_into_zip(entries, &p, base, true)?;
            }
        } else if p.is_file() {
            let rel = p.strip_prefix(base).unwrap_or(&p);
            let name = sanitize_zip_entry_name(&rel.to_string_lossy());
            if !name.is_empty() {
                let data = std::fs::read(&p).map_err(|e| e.to_string())?;
                upsert_zip_entry(
                    entries,
                    ZipEntryItem {
                        file_name: name,
                        data,
                        is_dir: false,
                    },
                );
            }
        }
    }
    Ok(())
}

fn append_glob_to_zip(
    entries: &mut Vec<ZipEntryItem>,
    pattern: &str,
    recurse: bool,
) -> Result<(), String> {
    let p = Path::new(pattern);
    if p.exists() {
        return append_fs_path_to_zip(entries, p, false);
    }
    let dir = p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let pat = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("*");
    append_dir_filtered(entries, dir, dir, pat, recurse)
}

fn append_dir_filtered(
    entries: &mut Vec<ZipEntryItem>,
    dir: &Path,
    base: &Path,
    pat: &str,
    recurse: bool,
) -> Result<(), String> {
    let rd = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    for ent in rd {
        let ent = ent.map_err(|e| e.to_string())?;
        let p = ent.path();
        if p.is_dir() {
            if recurse {
                append_dir_filtered(entries, &p, base, pat, true)?;
            }
        } else if p.is_file() {
            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if wildcard_match(pat, fname) {
                let rel = p.strip_prefix(base).unwrap_or(&p);
                let name = sanitize_zip_entry_name(&rel.to_string_lossy());
                let data = std::fs::read(&p).map_err(|e| e.to_string())?;
                upsert_zip_entry(
                    entries,
                    ZipEntryItem {
                        file_name: name,
                        data,
                        is_dir: false,
                    },
                );
            }
        }
    }
    Ok(())
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    if pattern == "*" || pattern == "*.*" {
        return true;
    }
    let p: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let t: Vec<char> = text.to_ascii_lowercase().chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (None, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            pi += 1;
            star_t = ti;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn build_pkzip(entries: &[ZipEntryItem]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut central_dir = Vec::new();
    let mut entry_count: u16 = 0;

    for entry in entries {
        if entry_count == u16::MAX {
            break;
        }
        let mut name_bytes = entry.file_name.as_bytes().to_vec();
        if entry.is_dir && !name_bytes.ends_with(b"/") {
            name_bytes.push(b'/');
        }
        let crc = crc32fast::hash(&entry.data);
        let uncomp_len = entry.data.len() as u32;
        let (method, comp_data) = if entry.is_dir || entry.data.is_empty() {
            (0u16, Vec::new())
        } else {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
            enc.write_all(&entry.data).map_err(|e| e.to_string())?;
            let deflated = enc.finish().map_err(|e| e.to_string())?;
            if deflated.len() < entry.data.len() {
                (8u16, deflated)
            } else {
                (0u16, entry.data.clone())
            }
        };
        let comp_len = comp_data.len() as u32;
        let local_offset = out.len() as u32;
        let flags: u16 = 0x0800; // UTF-8 filename flag

        // Local file header
        out.extend_from_slice(&0x04034b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&comp_len.to_le_bytes());
        out.extend_from_slice(&uncomp_len.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&name_bytes);
        out.extend_from_slice(&comp_data);

        // Central directory file header
        central_dir.extend_from_slice(&0x02014b50u32.to_le_bytes());
        central_dir.extend_from_slice(&20u16.to_le_bytes());
        central_dir.extend_from_slice(&20u16.to_le_bytes());
        central_dir.extend_from_slice(&flags.to_le_bytes());
        central_dir.extend_from_slice(&method.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&crc.to_le_bytes());
        central_dir.extend_from_slice(&comp_len.to_le_bytes());
        central_dir.extend_from_slice(&uncomp_len.to_le_bytes());
        central_dir.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        let ext_attr: u32 = if entry.is_dir { 0x10 } else { 0 };
        central_dir.extend_from_slice(&ext_attr.to_le_bytes());
        central_dir.extend_from_slice(&local_offset.to_le_bytes());
        central_dir.extend_from_slice(&name_bytes);

        entry_count += 1;
    }

    let cd_offset = out.len() as u32;
    let cd_size = central_dir.len() as u32;
    out.extend_from_slice(&central_dir);

    // End of central directory record
    out.extend_from_slice(&0x06054b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    Ok(out)
}

fn parse_pkzip(bytes: &[u8]) -> Result<Vec<ZipEntryItem>, String> {
    if bytes.len() < 22 {
        return Err("Archive is too small to be a valid ZIP".to_string());
    }
    // Locate End of Central Directory (0x06054b50) scanning backwards
    let min_pos = bytes.len().saturating_sub(65557);
    let mut eocd_pos = None;
    for i in (min_pos..=bytes.len() - 22).rev() {
        if bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06] {
            eocd_pos = Some(i);
            break;
        }
    }
    let eocd = eocd_pos.ok_or_else(|| "ZIP End-of-Central-Directory signature not found".to_string())?;
    let total_entries = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let cd_offset = u32::from_le_bytes([
        bytes[eocd + 16],
        bytes[eocd + 17],
        bytes[eocd + 18],
        bytes[eocd + 19],
    ]) as usize;

    let mut entries = Vec::with_capacity(total_entries);
    let mut pos = cd_offset;
    for _ in 0..total_entries {
        if pos + 46 > bytes.len() || bytes[pos..pos + 4] != [0x50, 0x4b, 0x01, 0x02] {
            return Err("Corrupt ZIP central directory header".to_string());
        }
        let method = u16::from_le_bytes([bytes[pos + 10], bytes[pos + 11]]);
        let expected_crc = u32::from_le_bytes([
            bytes[pos + 16],
            bytes[pos + 17],
            bytes[pos + 18],
            bytes[pos + 19],
        ]);
        let comp_size = u32::from_le_bytes([
            bytes[pos + 20],
            bytes[pos + 21],
            bytes[pos + 22],
            bytes[pos + 23],
        ]) as usize;
        let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        let local_off = u32::from_le_bytes([
            bytes[pos + 42],
            bytes[pos + 43],
            bytes[pos + 44],
            bytes[pos + 45],
        ]) as usize;

        if pos + 46 + name_len > bytes.len() {
            return Err("Truncated ZIP central directory filename".to_string());
        }
        let raw_name = String::from_utf8_lossy(&bytes[pos + 46..pos + 46 + name_len]).to_string();
        let is_dir = raw_name.ends_with('/') || raw_name.ends_with('\\');
        let clean_name = sanitize_zip_entry_name(&raw_name);
        pos += 46 + name_len + extra_len + comment_len;

        if local_off + 30 > bytes.len() || bytes[local_off..local_off + 4] != [0x50, 0x4b, 0x03, 0x04] {
            return Err("Corrupt ZIP local file header".to_string());
        }
        let l_name_len = u16::from_le_bytes([bytes[local_off + 26], bytes[local_off + 27]]) as usize;
        let l_extra_len = u16::from_le_bytes([bytes[local_off + 28], bytes[local_off + 29]]) as usize;
        let data_start = local_off + 30 + l_name_len + l_extra_len;
        if data_start + comp_size > bytes.len() {
            return Err("Truncated ZIP entry payload".to_string());
        }
        let comp_slice = &bytes[data_start..data_start + comp_size];
        let data = match method {
            0 => comp_slice.to_vec(),
            8 => {
                let mut dec = DeflateDecoder::new(comp_slice);
                let mut out = Vec::new();
                dec.read_to_end(&mut out)
                    .map_err(|e| format!("DEFLATE error on `{clean_name}`: {e}"))?;
                out
            }
            other => {
                return Err(format!("Unsupported ZIP compression method {other}"));
            }
        };
        if !is_dir && crc32fast::hash(&data) != expected_crc {
            return Err(format!("CRC-32 mismatch on `{clean_name}`"));
        }
        if !clean_name.is_empty() {
            entries.push(ZipEntryItem {
                file_name: clean_name,
                data,
                is_dir,
            });
        }
    }
    Ok(entries)
}

fn extract_zip_entries(entries: &[ZipEntryItem], dest_dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    let canon_dest = dest_dir.canonicalize().map_err(|e| e.to_string())?;
    let mut extracted = 0usize;

    for entry in entries {
        let safe_rel = sanitize_zip_entry_name(&entry.file_name);
        if safe_rel.is_empty() {
            continue;
        }
        let out_path: PathBuf = canon_dest.join(&safe_rel);
        if !out_path.starts_with(&canon_dest) {
            return Err(format!("Blocked unsafe ZIP path `{}`", entry.file_name));
        }
        if entry.is_dir {
            std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&out_path, &entry.data).map_err(|e| e.to_string())?;
            extracted += 1;
        }
    }
    Ok(extracted)
}

// ─── RFC-4180 CSV Parser & Serializer (`WolfCsv`) ───────────────────────────

fn load_csv_data(csv: &mut WolfCsvState, raw: &str) {
    let mut parsed_rows = parse_csv_records(raw, csv.delimiter);
    csv.column_names.clear();
    if csv.has_column_names && !parsed_rows.is_empty() {
        csv.column_names = parsed_rows.remove(0);
    }
    csv.rows = parsed_rows;
}

fn parse_csv_records(raw: &str, delim: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut cur_row = Vec::new();
    let mut cur_cell = String::new();
    let mut in_quotes = false;
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0usize;

    while i < chars.len() {
        let ch = chars[i];
        if in_quotes {
            if ch == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    cur_cell.push('"');
                    i += 2;
                    continue;
                }
                in_quotes = false;
            } else {
                cur_cell.push(ch);
            }
            i += 1;
            continue;
        }

        if ch == '"' && cur_cell.is_empty() {
            in_quotes = true;
            i += 1;
            continue;
        }
        if ch == delim {
            cur_row.push(std::mem::take(&mut cur_cell));
            i += 1;
            continue;
        }
        if ch == '\r' || ch == '\n' {
            if ch == '\r' && i + 1 < chars.len() && chars[i + 1] == '\n' {
                i += 1;
            }
            cur_row.push(std::mem::take(&mut cur_cell));
            if !(cur_row.len() == 1 && cur_row[0].is_empty() && i + 1 == chars.len()) {
                rows.push(std::mem::take(&mut cur_row));
            } else {
                cur_row.clear();
            }
            i += 1;
            continue;
        }
        cur_cell.push(ch);
        i += 1;
    }

    if !cur_cell.is_empty() || !cur_row.is_empty() {
        cur_row.push(cur_cell);
        rows.push(cur_row);
    }
    rows
}

fn serialize_csv_data(csv: &WolfCsvState) -> String {
    let mut lines = Vec::new();
    if csv.has_column_names && !csv.column_names.is_empty() {
        lines.push(format_csv_row(&csv.column_names, csv.delimiter));
    }
    for row in &csv.rows {
        lines.push(format_csv_row(row, csv.delimiter));
    }
    lines.join("\r\n")
}

fn format_csv_row(row: &[String], delim: char) -> String {
    row.iter()
        .map(|cell| {
            if cell.contains(delim) || cell.contains('"') || cell.contains('\n') || cell.contains('\r')
            {
                format!("\"{}\"", cell.replace('"', "\"\""))
            } else {
                cell.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(&delim.to_string())
}

// ─── XML Parser, Serializer & Path Engine (`WolfXml`) ───────────────────────

fn parse_xml_str(raw: &str) -> Result<WolfXmlNode, String> {
    let mut stack: Vec<WolfXmlNode> = Vec::new();
    let mut root: Option<WolfXmlNode> = None;
    let bytes = raw.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        if bytes[i] == b'<' {
            if raw[i..].starts_with("<!--") {
                if let Some(rel) = raw[i + 4..].find("-->") {
                    i += 4 + rel + 3;
                } else {
                    break;
                }
                continue;
            }
            if raw[i..].starts_with("<![CDATA[") {
                if let Some(rel) = raw[i + 9..].find("]]>") {
                    if let Some(top) = stack.last_mut() {
                        top.content.push_str(&raw[i + 9..i + 9 + rel]);
                    }
                    i += 9 + rel + 3;
                } else {
                    break;
                }
                continue;
            }
            if i + 1 < len && (bytes[i + 1] == b'?' || bytes[i + 1] == b'!') {
                if let Some(rel) = raw[i + 2..].find('>') {
                    i += 2 + rel + 1;
                } else {
                    break;
                }
                continue;
            }
            if i + 1 < len && bytes[i + 1] == b'/' {
                let end_gt = raw[i + 2..]
                    .find('>')
                    .ok_or_else(|| "Unclosed XML end tag".to_string())?;
                let close_name = raw[i + 2..i + 2 + end_gt].trim();
                i += 2 + end_gt + 1;
                if let Some(mut node) = stack.pop() {
                    node.content = node.content.trim().to_string();
                    if !node.tag.eq_ignore_ascii_case(close_name) && !close_name.is_empty() {
                        return Err(format!(
                            "Mismatched XML closing tag `</{close_name}>` for `<{}>`",
                            node.tag
                        ));
                    }
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(node);
                    } else {
                        root = Some(node);
                    }
                }
                continue;
            }

            let end_gt = raw[i + 1..]
                .find('>')
                .ok_or_else(|| "Unclosed XML start tag".to_string())?;
            let inside = raw[i + 1..i + 1 + end_gt].trim();
            i += 1 + end_gt + 1;
            let self_closing = inside.ends_with('/');
            let inside = inside.trim_end_matches('/').trim();
            let mut split_idx = inside.len();
            for (ci, ch) in inside.char_indices() {
                if ch.is_whitespace() {
                    split_idx = ci;
                    break;
                }
            }
            let tag = inside[..split_idx].to_string();
            let attrs = parse_xml_attrs(&inside[split_idx..]);
            let node = WolfXmlNode {
                tag,
                content: String::new(),
                attrs,
                children: Vec::new(),
            };
            if self_closing {
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    root = Some(node);
                }
            } else {
                stack.push(node);
            }
        } else {
            let start = i;
            while i < len && bytes[i] != b'<' {
                i += 1;
            }
            if let Some(top) = stack.last_mut() {
                top.content
                    .push_str(&crate::browser::decode_html_entities(&raw[start..i]));
            }
        }
    }

    while let Some(mut node) = stack.pop() {
        node.content = node.content.trim().to_string();
        if let Some(parent) = stack.last_mut() {
            parent.children.push(node);
        } else {
            root = Some(node);
        }
    }
    root.ok_or_else(|| "Empty XML document".to_string())
}

fn parse_xml_attrs(raw: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let bytes = raw.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len {
            break;
        }
        let kstart = i;
        while i < len && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key = raw[kstart..i].to_string();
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
                let q = bytes[i];
                i += 1;
                let vstart = i;
                while i < len && bytes[i] != q {
                    i += 1;
                }
                val = crate::browser::decode_html_entities(&raw[vstart..i]);
                if i < len {
                    i += 1;
                }
            }
        }
        if !key.is_empty() {
            attrs.push((key, val));
        }
    }
    attrs
}

fn serialize_xml_node(node: &WolfXmlNode, indent: usize) -> String {
    let pad = "  ".repeat(indent);
    let mut attr_str = String::new();
    for (k, v) in &node.attrs {
        attr_str.push(' ');
        attr_str.push_str(k);
        attr_str.push_str("=\"");
        attr_str.push_str(&escape_xml(v));
        attr_str.push('"');
    }
    if node.children.is_empty() && node.content.is_empty() {
        return format!("{pad}<{}{attr_str} />", node.tag);
    }
    if node.children.is_empty() {
        return format!(
            "{pad}<{}{attr_str}>{}</{}>",
            node.tag,
            escape_xml(&node.content),
            node.tag
        );
    }
    let mut lines = vec![format!("{pad}<{}{attr_str}>", node.tag)];
    if !node.content.is_empty() {
        lines.push(format!("{}  {}", pad, escape_xml(&node.content)));
    }
    for c in &node.children {
        lines.push(serialize_xml_node(c, indent + 1));
    }
    lines.push(format!("{pad}</{}>", node.tag));
    lines.join("\n")
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn eval_xml_path(root: &WolfXmlNode, query: &str) -> String {
    let mut cur = root;
    let segs: Vec<&str> = query.split('|').filter(|s| !s.is_empty()).collect();
    for (idx, seg) in segs.iter().enumerate() {
        if *seg == "*" {
            return cur.content.clone();
        }
        if let Some(attr) = seg.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            return cur
                .attrs
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(attr))
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
        }
        let (tag_part, nth) = if let Some(b_open) = seg.find('[')
            && let Some(b_close) = seg.find(']')
            && b_close > b_open
        {
            let n = seg[b_open + 1..b_close].parse::<usize>().unwrap_or(0);
            (&seg[..b_open], n)
        } else {
            (*seg, 0)
        };
        let Some(found) = cur
            .children
            .iter()
            .filter(|c| c.tag.eq_ignore_ascii_case(tag_part))
            .nth(nth)
        else {
            return String::new();
        };
        cur = found;
        if idx + 1 == segs.len() {
            return cur.content.clone();
        }
    }
    cur.content.clone()
}

// ─── Pure-Rust TLS Helper (FTP / SMTP) ──────────────────────────────────────

fn build_tls_config() -> Arc<ClientConfig> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    Arc::new(
        ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}

enum NetStream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Read for NetStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
        }
    }
}

impl Write for NetStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(s) => s.write(buf),
            Self::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Plain(s) => s.flush(),
            Self::Tls(s) => s.flush(),
        }
    }
}

fn connect_tcp_timeout(host: &str, port: u16) -> Result<TcpStream, String> {
    let addr = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("DNS lookup failed for `{host}:{port}`: {e}"))?
        .next()
        .ok_or_else(|| format!("No address resolved for `{host}:{port}`"))?;
    let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(20))
        .map_err(|e| format!("Connect `{host}:{port}` failed: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(25)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(25)));
    Ok(stream)
}

fn wrap_tls(tcp: TcpStream, host: &str, tls_cfg: Arc<ClientConfig>) -> Result<NetStream, String> {
    let sni = ServerName::try_from(host.to_string())
        .map_err(|_| format!("Invalid TLS server hostname `{host}`"))?;
    let conn = ClientConnection::new(tls_cfg, sni).map_err(|e| format!("TLS init error: {e}"))?;
    Ok(NetStream::Tls(Box::new(StreamOwned::new(conn, tcp))))
}

// ─── Pure-Rust FTP / Explicit & Implicit FTPS (`WolfFtp`) ───────────────────

enum FtpOp {
    Noop,
    CheckDir(String),
    Mkdir(String),
    Rmdir(String),
    Delete(String),
    Rename(String, String),
    Size(String),
    Stor(String, Vec<u8>),
    Retr(String),
}

fn ftp_read_reply(reader: &mut BufReader<NetStream>) -> Result<(u16, String), String> {
    let mut full = String::new();
    let mut expected_end: Option<String> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("FTP server closed connection unexpectedly".to_string());
        }
        full.push_str(&line);
        let bytes = line.as_bytes();
        if expected_end.is_none() && bytes.len() >= 4 && bytes[0..3].iter().all(|b| b.is_ascii_digit()) {
            if bytes[3] == b' ' {
                let code = line[0..3].parse::<u16>().unwrap_or(0);
                return Ok((code, full));
            }
            if bytes[3] == b'-' {
                expected_end = Some(format!("{} ", &line[0..3]));
            }
        } else if let Some(ref end_prefix) = expected_end
            && line.starts_with(end_prefix)
        {
            let code = line[0..3].parse::<u16>().unwrap_or(0);
            return Ok((code, full));
        }
    }
}

fn ftp_cmd(reader: &mut BufReader<NetStream>, cmd: &str) -> Result<(u16, String), String> {
    reader
        .get_mut()
        .write_all(format!("{cmd}\r\n").as_bytes())
        .map_err(|e| e.to_string())?;
    reader.get_mut().flush().map_err(|e| e.to_string())?;
    ftp_read_reply(reader)
}

fn parse_pasv_port(reply: &str) -> Option<u16> {
    let open = reply.find('(')?;
    let close = reply[open + 1..].find(')')?;
    let nums: Vec<u16> = reply[open + 1..open + 1 + close]
        .split(',')
        .filter_map(|s| s.trim().parse::<u16>().ok())
        .collect();
    if nums.len() >= 6 {
        Some((nums[4] << 8) | nums[5])
    } else {
        None
    }
}

fn ftp_run_session(st: &WolfFtpState, op: FtpOp) -> Result<Vec<u8>, String> {
    if st.hostname.trim().is_empty() {
        return Err("FTP Hostname is empty".to_string());
    }
    let tls_cfg = build_tls_config();
    let tcp = connect_tcp_timeout(&st.hostname, st.port)?;
    let initial_stream = if st.ssl && !st.auth_tls && st.port == 990 {
        wrap_tls(tcp, &st.hostname, tls_cfg.clone())?
    } else {
        NetStream::Plain(tcp)
    };
    let mut reader = BufReader::new(initial_stream);
    let (greet_code, greet) = ftp_read_reply(&mut reader)?;
    if greet_code >= 400 {
        return Err(format!("FTP greeting rejected: {greet}"));
    }

    let use_tls_data = st.ssl || st.auth_tls;
    if (st.auth_tls || (st.ssl && st.port != 990))
        && matches!(reader.get_ref(), NetStream::Plain(_))
    {
        let (ac, ar) = ftp_cmd(&mut reader, "AUTH TLS")?;
        if ac >= 300 {
            return Err(format!("AUTH TLS rejected: {ar}"));
        }
        let inner = match reader.into_inner() {
            NetStream::Plain(t) => t,
            NetStream::Tls(_) => unreachable!(),
        };
        reader = BufReader::new(wrap_tls(inner, &st.hostname, tls_cfg.clone())?);
    }

    let (uc, ur) = ftp_cmd(&mut reader, &format!("USER {}", st.username))?;
    if uc == 331 {
        let (pc, pr) = ftp_cmd(&mut reader, &format!("PASS {}", st.password))?;
        if pc >= 400 {
            return Err(format!("FTP login failed: {pr}"));
        }
    } else if uc >= 400 {
        return Err(format!("FTP USER rejected: {ur}"));
    }

    if use_tls_data {
        let _ = ftp_cmd(&mut reader, "PBSZ 0")?;
        let _ = ftp_cmd(&mut reader, "PROT P")?;
    }
    let _ = ftp_cmd(&mut reader, "TYPE I")?;
    if !st.remote_dir.is_empty() && st.remote_dir != "/" {
        let (cc, cr) = ftp_cmd(&mut reader, &format!("CWD {}", st.remote_dir))?;
        if cc >= 400 {
            return Err(format!("FTP CWD `{}` failed: {cr}", st.remote_dir));
        }
    }

    let out = match op {
        FtpOp::Noop => {
            let _ = ftp_cmd(&mut reader, "NOOP")?;
            Vec::new()
        }
        FtpOp::CheckDir(dir) => {
            let (c, r) = ftp_cmd(&mut reader, &format!("CWD {dir}"))?;
            if c >= 400 {
                return Err(format!("CWD `{dir}` failed: {r}"));
            }
            Vec::new()
        }
        FtpOp::Mkdir(dir) => {
            let (c, r) = ftp_cmd(&mut reader, &format!("MKD {dir}"))?;
            if c >= 400 {
                return Err(format!("MKD `{dir}` failed: {r}"));
            }
            Vec::new()
        }
        FtpOp::Rmdir(dir) => {
            let (c, r) = ftp_cmd(&mut reader, &format!("RMD {dir}"))?;
            if c >= 400 {
                return Err(format!("RMD `{dir}` failed: {r}"));
            }
            Vec::new()
        }
        FtpOp::Delete(file) => {
            let (c, r) = ftp_cmd(&mut reader, &format!("DELE {file}"))?;
            if c >= 400 {
                return Err(format!("DELE `{file}` failed: {r}"));
            }
            Vec::new()
        }
        FtpOp::Rename(from, to) => {
            let (c1, r1) = ftp_cmd(&mut reader, &format!("RNFR {from}"))?;
            if c1 >= 400 {
                return Err(format!("RNFR `{from}` failed: {r1}"));
            }
            let (c2, r2) = ftp_cmd(&mut reader, &format!("RNTO {to}"))?;
            if c2 >= 400 {
                return Err(format!("RNTO `{to}` failed: {r2}"));
            }
            Vec::new()
        }
        FtpOp::Size(file) => {
            let (c, r) = ftp_cmd(&mut reader, &format!("SIZE {file}"))?;
            if c >= 400 {
                return Err(format!("SIZE `{file}` failed: {r}"));
            }
            let num = r.split_whitespace().next_back().unwrap_or("0");
            num.as_bytes().to_vec()
        }
        FtpOp::Stor(remote, data) => {
            let (pc, pr) = ftp_cmd(&mut reader, "PASV")?;
            let data_port = parse_pasv_port(&pr)
                .ok_or_else(|| format!("PASV failed ({pc}): {pr}"))?;
            let data_tcp = connect_tcp_timeout(&st.hostname, data_port)?;
            let (sc, sr) = ftp_cmd(&mut reader, &format!("STOR {remote}"))?;
            if sc >= 400 {
                return Err(format!("STOR `{remote}` rejected: {sr}"));
            }
            let mut data_stream = if use_tls_data {
                wrap_tls(data_tcp, &st.hostname, tls_cfg)?
            } else {
                NetStream::Plain(data_tcp)
            };
            data_stream.write_all(&data).map_err(|e| e.to_string())?;
            data_stream.flush().map_err(|e| e.to_string())?;
            drop(data_stream);
            let (dc, dr) = ftp_read_reply(&mut reader)?;
            if dc >= 400 {
                return Err(format!("STOR completion failed: {dr}"));
            }
            Vec::new()
        }
        FtpOp::Retr(remote) => {
            let (pc, pr) = ftp_cmd(&mut reader, "PASV")?;
            let data_port = parse_pasv_port(&pr)
                .ok_or_else(|| format!("PASV failed ({pc}): {pr}"))?;
            let data_tcp = connect_tcp_timeout(&st.hostname, data_port)?;
            let (rc, rr) = ftp_cmd(&mut reader, &format!("RETR {remote}"))?;
            if rc >= 400 {
                return Err(format!("RETR `{remote}` rejected: {rr}"));
            }
            let mut data_stream = if use_tls_data {
                wrap_tls(data_tcp, &st.hostname, tls_cfg)?
            } else {
                NetStream::Plain(data_tcp)
            };
            let mut buf = Vec::new();
            data_stream.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            drop(data_stream);
            let (dc, dr) = ftp_read_reply(&mut reader)?;
            if dc >= 400 {
                return Err(format!("RETR completion failed: {dr}"));
            }
            buf
        }
    };

    let _ = ftp_cmd(&mut reader, "QUIT");
    Ok(out)
}

// ─── Pure-Rust MIME & SMTP / SMTPS / STARTTLS (`WolfEmail` & `WolfMailMan`) ─

fn format_mailbox(friendly: &str, addr: &str) -> String {
    if friendly.trim().is_empty() {
        addr.trim().to_string()
    } else {
        format!("\"{}\" <{}>", friendly.replace('"', ""), addr.trim())
    }
}

fn extract_bare_email(s: &str) -> String {
    if let (Some(l), Some(r)) = (s.find('<'), s.find('>'))
        && r > l
    {
        return s[l + 1..r].trim().to_string();
    }
    s.trim().to_string()
}

fn build_rfc5322_mime(em: &WolfEmailState) -> String {
    let mut headers = Vec::new();
    headers.push(format!("From: {}", em.from));
    if !em.to_list.is_empty() {
        let tos: Vec<String> = em.to_list.iter().map(|(n, a)| format_mailbox(n, a)).collect();
        headers.push(format!("To: {}", tos.join(", ")));
    }
    if !em.cc_list.is_empty() {
        let ccs: Vec<String> = em.cc_list.iter().map(|(n, a)| format_mailbox(n, a)).collect();
        headers.push(format!("Cc: {}", ccs.join(", ")));
    }
    if !em.reply_to.is_empty() {
        headers.push(format!("Reply-To: {}", em.reply_to));
    }
    headers.push(format!("Subject: {}", em.subject));
    headers.push(format!("Date: {}", chrono::Utc::now().to_rfc2822()));
    headers.push("MIME-Version: 1.0".to_string());
    for (hk, hv) in &em.headers {
        headers.push(format!("{hk}: {hv}"));
    }

    let mut rand_bytes = [0u8; 12];
    let _ = getrandom::fill(&mut rand_bytes);
    let boundary = format!("----=_WolfMime_{}", encode_bytes(&rand_bytes, "hexlower"));

    if em.attachments.is_empty() && em.html_body.is_empty() {
        headers.push("Content-Type: text/plain; charset=utf-8".to_string());
        headers.push("Content-Transfer-Encoding: 8bit".to_string());
        return format!("{}\r\n\r\n{}\r\n", headers.join("\r\n"), em.body);
    }

    if em.attachments.is_empty() && em.body.is_empty() {
        headers.push("Content-Type: text/html; charset=utf-8".to_string());
        headers.push("Content-Transfer-Encoding: 8bit".to_string());
        return format!("{}\r\n\r\n{}\r\n", headers.join("\r\n"), em.html_body);
    }

    let top_ctype = if em.attachments.is_empty() {
        "multipart/alternative"
    } else {
        "multipart/mixed"
    };
    headers.push(format!("Content-Type: {top_ctype}; boundary=\"{boundary}\""));

    let mut body_out = String::new();
    if !em.body.is_empty() {
        body_out.push_str(&format!(
            "--{boundary}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: 8bit\r\n\r\n{}\r\n",
            em.body
        ));
    }
    if !em.html_body.is_empty() {
        body_out.push_str(&format!(
            "--{boundary}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Transfer-Encoding: 8bit\r\n\r\n{}\r\n",
            em.html_body
        ));
    }
    for att in &em.attachments {
        let b64 = B64_STD.encode(&att.data);
        let wrapped = b64
            .as_bytes()
            .chunks(76)
            .map(|c| std::str::from_utf8(c).unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\r\n");
        body_out.push_str(&format!(
            "--{boundary}\r\nContent-Type: {}; name=\"{}\"\r\nContent-Disposition: attachment; filename=\"{}\"\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n",
            att.content_type, att.filename, att.filename, wrapped
        ));
    }
    body_out.push_str(&format!("--{boundary}--\r\n"));

    format!("{}\r\n\r\n{}", headers.join("\r\n"), body_out)
}

fn smtp_send_or_verify(mm: &WolfMailManState, email: Option<&WolfEmailState>) -> Result<(), String> {
    if mm.smtp_host.trim().is_empty() {
        return Err("SmtpHost is empty".to_string());
    }
    let tls_cfg = build_tls_config();
    let tcp = connect_tcp_timeout(&mm.smtp_host, mm.smtp_port)?;
    let initial = if mm.smtp_ssl || mm.smtp_port == 465 {
        wrap_tls(tcp, &mm.smtp_host, tls_cfg.clone())?
    } else {
        NetStream::Plain(tcp)
    };
    let mut reader = BufReader::new(initial);
    let (gc, gr) = ftp_read_reply(&mut reader)?;
    if gc >= 400 {
        return Err(format!("SMTP greeting failed: {gr}"));
    }

    let (ec, er) = ftp_cmd(&mut reader, "EHLO wolfbasic.local")?;
    if ec >= 400 {
        return Err(format!("SMTP EHLO failed: {er}"));
    }

    if mm.start_tls && matches!(reader.get_ref(), NetStream::Plain(_)) && er.contains("STARTTLS") {
        let (sc, sr) = ftp_cmd(&mut reader, "STARTTLS")?;
        if sc >= 400 {
            return Err(format!("STARTTLS rejected: {sr}"));
        }
        let inner = match reader.into_inner() {
            NetStream::Plain(t) => t,
            NetStream::Tls(_) => unreachable!(),
        };
        reader = BufReader::new(wrap_tls(inner, &mm.smtp_host, tls_cfg)?);
        let (ec2, er2) = ftp_cmd(&mut reader, "EHLO wolfbasic.local")?;
        if ec2 >= 400 {
            return Err(format!("Post-STARTTLS EHLO failed: {er2}"));
        }
    }

    if !mm.smtp_username.is_empty() {
        let plain = format!("\0{}\0{}", mm.smtp_username, mm.smtp_password);
        let (ac, ar) = ftp_cmd(
            &mut reader,
            &format!("AUTH PLAIN {}", B64_STD.encode(plain.as_bytes())),
        )?;
        if ac >= 400 {
            return Err(format!("SMTP AUTH failed: {ar}"));
        }
    }

    if let Some(em) = email {
        let sender = extract_bare_email(&em.from);
        if sender.is_empty() {
            return Err("Email.From address is empty".to_string());
        }
        let mut rcpts = Vec::new();
        for (_, a) in em.to_list.iter().chain(em.cc_list.iter()).chain(em.bcc_list.iter()) {
            let clean = extract_bare_email(a);
            if !clean.is_empty() {
                rcpts.push(clean);
            }
        }
        if rcpts.is_empty() {
            return Err("Email has no To/Cc/Bcc recipients".to_string());
        }
        let (mc, mr) = ftp_cmd(&mut reader, &format!("MAIL FROM:<{sender}>"))?;
        if mc >= 400 {
            return Err(format!("MAIL FROM rejected: {mr}"));
        }
        for rcpt in &rcpts {
            let (rc, rr) = ftp_cmd(&mut reader, &format!("RCPT TO:<{rcpt}>"))?;
            if rc >= 400 {
                return Err(format!("RCPT TO `{rcpt}` rejected: {rr}"));
            }
        }
        let (dc, dr) = ftp_cmd(&mut reader, "DATA")?;
        if dc >= 400 {
            return Err(format!("SMTP DATA rejected: {dr}"));
        }
        let mime = build_rfc5322_mime(em);
        let dot_stuffed = mime
            .lines()
            .map(|l| if l.starts_with('.') { format!(".{l}") } else { l.to_string() })
            .collect::<Vec<_>>()
            .join("\r\n");
        reader
            .get_mut()
            .write_all(format!("{dot_stuffed}\r\n.\r\n").as_bytes())
            .map_err(|e| e.to_string())?;
        reader.get_mut().flush().map_err(|e| e.to_string())?;
        let (fc, fr) = ftp_read_reply(&mut reader)?;
        if fc >= 400 {
            return Err(format!("SMTP message rejected: {fr}"));
        }
    }

    let _ = ftp_cmd(&mut reader, "QUIT");
    Ok(())
}
