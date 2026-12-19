use crate::browser::WebBrowserState;
use crate::error::RuntimeError;
use crate::value::{ArrayBounds, Variant, VbArray, shared};
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::mpsc;
use std::time::Duration;
use wb_compiler::VarTypeSpec;

#[derive(Debug, Clone)]
pub enum InetAsyncMsg {
    State(i16),
    Completed {
        code: i64,
        info: String,
        headers: HashMap<String, String>,
        body: Vec<u8>,
    },
    Failed {
        code: i64,
        info: String,
    },
}

pub struct InetState {
    pub url: String,
    pub protocol: i64,
    pub access_type: i64,
    pub remote_host: String,
    pub remote_port: u16,
    pub user_name: String,
    pub password: String,
    pub proxy: String,
    pub timeout_secs: u64,
    pub response_code: i64,
    pub response_info: String,
    pub response_headers: HashMap<String, String>,
    pub document: Vec<u8>,
    pub chunk_cursor: usize,
    pub still_executing: bool,
    pending_rx: Option<mpsc::Receiver<InetAsyncMsg>>,
}

impl Default for InetState {
    fn default() -> Self {
        Self {
            url: String::new(),
            protocol: 4, // icHTTP
            access_type: 0,
            remote_host: String::new(),
            remote_port: 80,
            user_name: String::new(),
            password: String::new(),
            proxy: String::new(),
            timeout_secs: 30,
            response_code: 0,
            response_info: String::new(),
            response_headers: HashMap::new(),
            document: Vec::new(),
            chunk_cursor: 0,
            still_executing: false,
            pending_rx: None,
        }
    }
}

impl InetState {
    fn build_agent(timeout_secs: u64, access_type: i64, proxy: &str) -> ureq::Agent {
        let mut builder = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(timeout_secs.max(1))))
            .http_status_as_error(false);
        if access_type == 2 && !proxy.trim().is_empty()
            && let Ok(px) = ureq::Proxy::new(proxy.trim())
        {
            builder = builder.proxy(Some(px));
        }
        builder.build().into()
    }

    fn basic_auth_header(user_name: &str, password: &str) -> Option<String> {
        if user_name.is_empty() {
            return None;
        }
        use base64::Engine as _;
        let creds = format!("{user_name}:{password}");
        Some(format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(creds.as_bytes())
        ))
    }

    fn effective_url(&self, override_url: Option<&str>) -> String {
        if let Some(u) = override_url
            && !u.trim().is_empty()
        {
            return u.trim().to_string();
        }
        if !self.url.trim().is_empty() {
            return self.url.trim().to_string();
        }
        if !self.remote_host.trim().is_empty() {
            let scheme = if self.protocol == 5 { "https" } else { "http" };
            return format!("{scheme}://{}:{}", self.remote_host.trim(), self.remote_port);
        }
        String::new()
    }

    pub fn open_url(&mut self, url_override: Option<&str>) -> Result<(Vec<u8>, Vec<i16>), RuntimeError> {
        let target = self.effective_url(url_override);
        if target.is_empty() {
            return Err(RuntimeError::invalid_proc_call("Inet.OpenURL: URL is empty"));
        }
        self.url = target.clone();
        self.still_executing = true;
        self.chunk_cursor = 0;

        let agent = Self::build_agent(self.timeout_secs, self.access_type, &self.proxy);
        let mut req = agent.get(&target);
        if let Some(auth) = Self::basic_auth_header(&self.user_name, &self.password) {
            req = req.header("Authorization", &auth);
        }
        match req.call() {
            Ok(mut resp) => {
                let status = resp.status().as_u16() as i64;
                let mut headers = HashMap::new();
                for (k, v) in resp.headers() {
                    if let Ok(vs) = v.to_str() {
                        headers.insert(k.as_str().to_ascii_lowercase(), vs.to_string());
                    }
                }
                let body = resp
                    .body_mut()
                    .read_to_vec()
                    .map_err(|e| RuntimeError::new(35756, format!("Inet read error: {e}")))?;
                self.response_code = status;
                self.response_info = format!("HTTP {status}");
                self.response_headers = headers;
                self.document = body.clone();
                self.still_executing = false;
                Ok((body, vec![1, 2, 3, 4, 5, 6, 7, 8, 12]))
            }
            Err(e) => {
                self.response_code = 35754;
                self.response_info = e.to_string();
                self.still_executing = false;
                Err(RuntimeError::new(35754, format!("Unable to connect: {e}")))
            }
        }
    }

    pub fn execute(
        &mut self,
        url_arg: Option<&str>,
        operation: Option<&str>,
        data: Option<String>,
        headers_raw: Option<String>,
    ) -> Result<(), RuntimeError> {
        if self.still_executing {
            return Err(RuntimeError::new(35764, "Still executing last request"));
        }
        let target = self.effective_url(url_arg);
        if target.is_empty() {
            return Err(RuntimeError::invalid_proc_call("Inet.Execute: URL is empty"));
        }
        self.url = target.clone();
        self.document.clear();
        self.chunk_cursor = 0;
        self.response_headers.clear();
        self.response_code = 0;
        self.response_info.clear();
        self.still_executing = true;

        let op = operation.unwrap_or("GET").trim().to_ascii_uppercase();
        let timeout_secs = self.timeout_secs;
        let access_type = self.access_type;
        let proxy = self.proxy.clone();
        let basic_auth = Self::basic_auth_header(&self.user_name, &self.password);
        let (tx, rx) = mpsc::channel();
        self.pending_rx = Some(rx);

        std::thread::spawn(move || {
            let _ = tx.send(InetAsyncMsg::State(1)); // icHostResolvingHost
            let _ = tx.send(InetAsyncMsg::State(3)); // icConnecting
            let agent = Self::build_agent(timeout_secs, access_type, &proxy);
            let _ = tx.send(InetAsyncMsg::State(5)); // icRequesting

            let parsed_headers = parse_header_lines(headers_raw.as_deref().unwrap_or(""));
            let has_explicit_auth = parsed_headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("authorization"));
            let resp_res = match op.as_str() {
                "POST" => {
                    let mut req = agent.post(&target);
                    if !has_explicit_auth && let Some(ref auth) = basic_auth {
                        req = req.header("Authorization", auth);
                    }
                    for (k, v) in &parsed_headers {
                        req = req.header(k, v);
                    }
                    req.send(data.unwrap_or_default())
                }
                "PUT" => {
                    let mut req = agent.put(&target);
                    if !has_explicit_auth && let Some(ref auth) = basic_auth {
                        req = req.header("Authorization", auth);
                    }
                    for (k, v) in &parsed_headers {
                        req = req.header(k, v);
                    }
                    req.send(data.unwrap_or_default())
                }
                "DELETE" => {
                    let mut req = agent.delete(&target);
                    if !has_explicit_auth && let Some(ref auth) = basic_auth {
                        req = req.header("Authorization", auth);
                    }
                    for (k, v) in &parsed_headers {
                        req = req.header(k, v);
                    }
                    req.call()
                }
                "HEAD" => {
                    let mut req = agent.head(&target);
                    if !has_explicit_auth && let Some(ref auth) = basic_auth {
                        req = req.header("Authorization", auth);
                    }
                    for (k, v) in &parsed_headers {
                        req = req.header(k, v);
                    }
                    req.call()
                }
                _ => {
                    let mut req = agent.get(&target);
                    if !has_explicit_auth && let Some(ref auth) = basic_auth {
                        req = req.header("Authorization", auth);
                    }
                    for (k, v) in &parsed_headers {
                        req = req.header(k, v);
                    }
                    req.call()
                }
            };

            match resp_res {
                Ok(mut resp) => {
                    let _ = tx.send(InetAsyncMsg::State(6)); // icRequestSent
                    let _ = tx.send(InetAsyncMsg::State(7)); // icReceivingResponse
                    let code = resp.status().as_u16() as i64;
                    let mut headers = HashMap::new();
                    for (k, v) in resp.headers() {
                        if let Ok(vs) = v.to_str() {
                            headers.insert(k.as_str().to_ascii_lowercase(), vs.to_string());
                        }
                    }
                    match resp.body_mut().read_to_vec() {
                        Ok(body) => {
                            let _ = tx.send(InetAsyncMsg::State(8)); // icResponseReceived
                            let _ = tx.send(InetAsyncMsg::Completed {
                                code,
                                info: format!("HTTP {code}"),
                                headers,
                                body,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(InetAsyncMsg::Failed {
                                code: 35756,
                                info: e.to_string(),
                            });
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(InetAsyncMsg::Failed {
                        code: 35754,
                        info: e.to_string(),
                    });
                }
            }
        });

        Ok(())
    }

    pub fn poll(&mut self) -> Vec<i16> {
        let mut states = Vec::new();
        let Some(ref rx) = self.pending_rx else {
            return states;
        };
        let mut finished = false;
        while let Ok(msg) = rx.try_recv() {
            match msg {
                InetAsyncMsg::State(s) => states.push(s),
                InetAsyncMsg::Completed {
                    code,
                    info,
                    headers,
                    body,
                } => {
                    self.response_code = code;
                    self.response_info = info;
                    self.response_headers = headers;
                    self.document = body;
                    self.still_executing = false;
                    states.push(12); // icResponseCompleted
                    finished = true;
                }
                InetAsyncMsg::Failed { code, info } => {
                    self.response_code = code;
                    self.response_info = info;
                    self.still_executing = false;
                    states.push(11); // icError
                    finished = true;
                }
            }
        }
        if finished {
            self.pending_rx = None;
        }
        states
    }

    pub fn get_chunk(&mut self, size: usize, as_bytes: bool) -> Variant {
        if self.chunk_cursor >= self.document.len() || size == 0 {
            return if as_bytes {
                Variant::Array(shared(VbArray::new(
                    vec![ArrayBounds { lower: 0, upper: -1 }],
                    VarTypeSpec::Byte,
                )))
            } else {
                Variant::String(String::new())
            };
        }
        let end = (self.chunk_cursor + size).min(self.document.len());
        let slice = &self.document[self.chunk_cursor..end];
        self.chunk_cursor = end;
        if as_bytes {
            let data: Vec<Variant> = slice.iter().map(|&b| Variant::Byte(b)).collect();
            let upper = (data.len() as i64) - 1;
            Variant::Array(shared(VbArray {
                bounds: vec![ArrayBounds { lower: 0, upper }],
                data,
                elem_type: VarTypeSpec::Byte,
            }))
        } else {
            Variant::String(String::from_utf8_lossy(slice).to_string())
        }
    }

    pub fn get_header(&self, name: Option<&str>) -> String {
        if let Some(n) = name
            && !n.trim().is_empty()
        {
            return self
                .response_headers
                .get(&n.trim().to_ascii_lowercase())
                .cloned()
                .unwrap_or_default();
        }
        let mut lines: Vec<String> = self
            .response_headers
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect();
        lines.sort();
        lines.join("\r\n")
    }

    pub fn cancel(&mut self) {
        self.pending_rx = None;
        self.still_executing = false;
    }
}

fn parse_header_lines(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        if let Some((k, v)) = line.split_once(':') {
            let kt = k.trim();
            if !kt.is_empty() {
                out.push((kt.to_string(), v.trim().to_string()));
            }
        }
    }
    out
}

#[derive(Debug, Clone)]
pub enum WinsockEvent {
    Connect,
    ConnectionRequest(i64),
    DataArrival(usize),
    SendComplete,
    Close,
    Error(i16, String),
}

pub struct WinsockState {
    pub protocol: i64, // 0=TCP, 1=UDP
    pub state: i64,    // sckClosed..sckError
    pub remote_host: String,
    pub remote_port: u16,
    pub local_port: u16,
    pub local_ip: String,
    pub stream: Option<TcpStream>,
    pub listener: Option<TcpListener>,
    pub udp: Option<UdpSocket>,
    pub recv_buf: Vec<u8>,
}

impl Default for WinsockState {
    fn default() -> Self {
        Self {
            protocol: 0,
            state: 0, // sckClosed
            remote_host: String::new(),
            remote_port: 0,
            local_port: 0,
            local_ip: "127.0.0.1".to_string(),
            stream: None,
            listener: None,
            udp: None,
            recv_buf: Vec::new(),
        }
    }
}

impl WinsockState {
    pub fn close(&mut self) {
        self.stream = None;
        self.listener = None;
        self.udp = None;
        self.recv_buf.clear();
        self.state = 0; // sckClosed
    }

    pub fn listen(&mut self) -> Result<(), RuntimeError> {
        self.close();
        let addr = format!("0.0.0.0:{}", self.local_port);
        let listener = TcpListener::bind(&addr)
            .map_err(|e| RuntimeError::new(10048, format!("Winsock Listen failed on {addr}: {e}")))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| RuntimeError::new(10048, format!("Winsock nonblocking failed: {e}")))?;
        if let Ok(local) = listener.local_addr() {
            self.local_port = local.port();
            self.local_ip = local.ip().to_string();
        }
        self.listener = Some(listener);
        self.state = 2; // sckListening
        Ok(())
    }

    pub fn bind(&mut self, port: Option<u16>, ip: Option<&str>) -> Result<(), RuntimeError> {
        if let Some(p) = port {
            self.local_port = p;
        }
        let host = ip.filter(|s| !s.is_empty()).unwrap_or("0.0.0.0");
        let addr = format!("{host}:{}", self.local_port);
        let sock = UdpSocket::bind(&addr)
            .map_err(|e| RuntimeError::new(10048, format!("Winsock Bind failed on {addr}: {e}")))?;
        sock.set_nonblocking(true)
            .map_err(|e| RuntimeError::new(10048, format!("Winsock nonblocking failed: {e}")))?;
        if let Ok(local) = sock.local_addr() {
            self.local_port = local.port();
            self.local_ip = local.ip().to_string();
        }
        self.udp = Some(sock);
        self.state = 1; // sckOpen
        Ok(())
    }

    pub fn connect(&mut self, host: Option<&str>, port: Option<u16>) -> Result<Vec<WinsockEvent>, RuntimeError> {
        if let Some(h) = host
            && !h.is_empty()
        {
            self.remote_host = h.to_string();
        }
        if let Some(p) = port {
            self.remote_port = p;
        }
        if self.protocol == 1 {
            if self.udp.is_none() {
                self.bind(Some(self.local_port), None)?;
            }
            return Ok(Vec::new());
        }
        let target = format!("{}:{}", self.remote_host, self.remote_port);
        let stream = TcpStream::connect(&target)
            .map_err(|e| RuntimeError::new(10061, format!("Winsock Connect failed to {target}: {e}")))?;
        stream
            .set_nonblocking(true)
            .map_err(|e| RuntimeError::new(10061, format!("Winsock nonblocking failed: {e}")))?;
        if let Ok(local) = stream.local_addr() {
            self.local_port = local.port();
            self.local_ip = local.ip().to_string();
        }
        self.stream = Some(stream);
        self.state = 7; // sckConnected
        Ok(vec![WinsockEvent::Connect])
    }

    pub fn accept(&mut self, stream: TcpStream) -> Result<(), RuntimeError> {
        self.close();
        stream
            .set_nonblocking(true)
            .map_err(|e| RuntimeError::new(10053, format!("Winsock Accept failed: {e}")))?;
        if let Ok(peer) = stream.peer_addr() {
            self.remote_host = peer.ip().to_string();
            self.remote_port = peer.port();
        }
        if let Ok(local) = stream.local_addr() {
            self.local_port = local.port();
            self.local_ip = local.ip().to_string();
        }
        self.stream = Some(stream);
        self.state = 7; // sckConnected
        Ok(())
    }

    pub fn send_bytes(&mut self, bytes: &[u8]) -> Result<Vec<WinsockEvent>, RuntimeError> {
        if self.protocol == 1 {
            if self.udp.is_none() {
                self.bind(Some(self.local_port), None)?;
            }
            let Some(ref sock) = self.udp else {
                return Err(RuntimeError::new(10057, "UDP socket is not open"));
            };
            let target = format!("{}:{}", self.remote_host, self.remote_port);
            sock.send_to(bytes, &target)
                .map_err(|e| RuntimeError::new(10057, format!("Winsock UDP SendData failed: {e}")))?;
            return Ok(vec![WinsockEvent::SendComplete]);
        }
        let Some(ref mut stream) = self.stream else {
            return Err(RuntimeError::new(40006, "Wrong protocol or connection state for requested transaction"));
        };
        stream
            .write_all(bytes)
            .map_err(|e| RuntimeError::new(10054, format!("Winsock SendData failed: {e}")))?;
        Ok(vec![WinsockEvent::SendComplete])
    }

    pub fn read_data(&mut self, max_len: Option<usize>, peek: bool, as_bytes: bool) -> Variant {
        let take = max_len.unwrap_or(self.recv_buf.len()).min(self.recv_buf.len());
        let chunk: Vec<u8> = if peek {
            self.recv_buf[..take].to_vec()
        } else {
            self.recv_buf.drain(..take).collect()
        };
        if as_bytes {
            let data: Vec<Variant> = chunk.iter().map(|&b| Variant::Byte(b)).collect();
            let upper = (data.len() as i64) - 1;
            Variant::Array(shared(VbArray {
                bounds: vec![ArrayBounds { lower: 0, upper }],
                data,
                elem_type: VarTypeSpec::Byte,
            }))
        } else {
            Variant::String(String::from_utf8_lossy(&chunk).to_string())
        }
    }

    pub fn poll(&mut self, pending_accepts: &mut HashMap<i64, TcpStream>, next_req_id: &mut i64) -> Vec<WinsockEvent> {
        let mut events = Vec::new();
        if let Some(ref listener) = self.listener {
            loop {
                match listener.accept() {
                    Ok((stream, _peer)) => {
                        let req_id = *next_req_id;
                        *next_req_id += 1;
                        pending_accepts.insert(req_id, stream);
                        events.push(WinsockEvent::ConnectionRequest(req_id));
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) => {
                        self.state = 9; // sckError
                        events.push(WinsockEvent::Error(10050, e.to_string()));
                        break;
                    }
                }
            }
        }
        if let Some(ref mut stream) = self.stream {
            let mut buf = [0u8; 4096];
            let mut got = 0usize;
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => {
                        self.state = 8; // sckClosing
                        self.stream = None;
                        events.push(WinsockEvent::Close);
                        break;
                    }
                    Ok(n) => {
                        self.recv_buf.extend_from_slice(&buf[..n]);
                        got += n;
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) => {
                        self.state = 9;
                        events.push(WinsockEvent::Error(10054, e.to_string()));
                        break;
                    }
                }
            }
            if got > 0 {
                events.push(WinsockEvent::DataArrival(self.recv_buf.len()));
            }
        }
        if let Some(ref sock) = self.udp {
            let mut buf = [0u8; 4096];
            let mut got = 0usize;
            loop {
                match sock.recv_from(&mut buf) {
                    Ok((n, peer)) => {
                        self.remote_host = peer.ip().to_string();
                        self.remote_port = peer.port();
                        self.recv_buf.extend_from_slice(&buf[..n]);
                        got += n;
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) => {
                        events.push(WinsockEvent::Error(10054, e.to_string()));
                        break;
                    }
                }
            }
            if got > 0 {
                events.push(WinsockEvent::DataArrival(self.recv_buf.len()));
            }
        }
        events
    }
}

pub struct NetManager {
    pub inets: HashMap<(String, usize), InetState>,
    pub winsocks: HashMap<(String, usize), WinsockState>,
    pub browsers: HashMap<(String, usize), WebBrowserState>,
    pub pending_accepts: HashMap<i64, TcpStream>,
    pub next_req_id: i64,
}

impl Default for NetManager {
    fn default() -> Self {
        Self {
            inets: HashMap::new(),
            winsocks: HashMap::new(),
            browsers: HashMap::new(),
            pending_accepts: HashMap::new(),
            next_req_id: 1,
        }
    }
}
