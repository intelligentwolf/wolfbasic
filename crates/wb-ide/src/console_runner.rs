use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use wb_compiler::ProgramBundle;
use wb_runtime::{RuntimeHost, Vm};

#[derive(Debug, Clone)]
pub enum ConsoleEvent {
    StdoutWrite(String),
    StdoutLine(String),
    StderrLine(String),
    DebugLine(String),
    Clear,
    Finished { exit_code: i32, error: Option<String> },
}

pub struct IdeConsoleHost {
    tx: Sender<ConsoleEvent>,
    input_rx: Receiver<String>,
    abort_flag: Arc<AtomicBool>,
    awaiting_input: Arc<AtomicBool>,
    clipboard: String,
}

impl RuntimeHost for IdeConsoleHost {
    fn msg_box(&mut self, prompt: &str, buttons: i64, title: &str) -> i64 {
        let line = if title.is_empty() {
            prompt.to_string()
        } else {
            format!("[{title}] {prompt}")
        };
        let _ = self.tx.send(ConsoleEvent::StdoutLine(line));
        if (buttons & 0x0F) == 4 { 6 } else { 1 }
    }

    fn input_box(&mut self, prompt: &str, _title: &str, default: &str) -> String {
        let prefix = if default.is_empty() {
            format!("{prompt}: ")
        } else {
            format!("{prompt} [{default}]: ")
        };
        let _ = self.tx.send(ConsoleEvent::StdoutWrite(prefix));
        match self.console_read_line() {
            Some(line) if !line.is_empty() => line,
            _ => default.to_string(),
        }
    }

    fn debug_print(&mut self, text: &str) {
        let _ = self.tx.send(ConsoleEvent::DebugLine(text.to_string()));
    }

    fn console_write(&mut self, text: &str) {
        let _ = self.tx.send(ConsoleEvent::StdoutWrite(text.to_string()));
    }

    fn console_write_line(&mut self, text: &str) {
        let _ = self.tx.send(ConsoleEvent::StdoutLine(text.to_string()));
    }

    fn console_write_error(&mut self, text: &str) {
        let _ = self.tx.send(ConsoleEvent::StderrLine(text.to_string()));
    }

    fn console_read_line(&mut self) -> Option<String> {
        self.awaiting_input.store(true, Ordering::SeqCst);
        let result = loop {
            if self.abort_flag.load(Ordering::SeqCst) {
                break None;
            }
            match self.input_rx.recv_timeout(Duration::from_millis(50)) {
                Ok(line) => break Some(line),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break None,
            }
        };
        self.awaiting_input.store(false, Ordering::SeqCst);
        result
    }

    fn console_clear(&mut self) {
        let _ = self.tx.send(ConsoleEvent::Clear);
    }

    fn should_abort(&self) -> bool {
        self.abort_flag.load(Ordering::SeqCst)
    }

    fn beep(&mut self) {}
    fn do_events(&mut self) {}

    fn clipboard_get_text(&mut self) -> String {
        self.clipboard.clone()
    }

    fn clipboard_set_text(&mut self, text: &str) {
        self.clipboard = text.to_string();
    }

    fn on_end(&mut self) {}
}

pub struct IdeConsoleRunner {
    event_rx: Receiver<ConsoleEvent>,
    input_tx: Option<Sender<String>>,
    abort_flag: Arc<AtomicBool>,
    awaiting_input: Arc<AtomicBool>,
}

impl IdeConsoleRunner {
    pub fn start(bundle: ProgramBundle, args: Vec<String>) -> Self {
        let (event_tx, event_rx) = mpsc::channel();
        let (input_tx, input_rx) = mpsc::channel();
        let abort_flag = Arc::new(AtomicBool::new(false));
        let awaiting_input = Arc::new(AtomicBool::new(false));

        let host_abort = Arc::clone(&abort_flag);
        let host_awaiting = Arc::clone(&awaiting_input);
        std::thread::spawn(move || {
            let mut vm = Vm::new(bundle);
            vm.set_command_args(args);
            let mut host = IdeConsoleHost {
                tx: event_tx.clone(),
                input_rx,
                abort_flag: host_abort,
                awaiting_input: host_awaiting,
                clipboard: String::new(),
            };
            let err = vm
                .start(&mut host)
                .and_then(|()| vm.run_console_loop(&mut host))
                .err()
                .map(|e| e.to_string());
            let _ = event_tx.send(ConsoleEvent::Finished {
                exit_code: vm.exit_code,
                error: err,
            });
        });

        Self {
            event_rx,
            input_tx: Some(input_tx),
            abort_flag,
            awaiting_input,
        }
    }

    pub fn drain_events(&mut self) -> Vec<ConsoleEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.event_rx.try_recv() {
            out.push(ev);
        }
        out
    }

    pub fn send_input(&self, line: String) {
        if let Some(ref tx) = self.input_tx {
            let _ = tx.send(line);
        }
    }

    pub fn is_awaiting_input(&self) -> bool {
        self.awaiting_input.load(Ordering::SeqCst)
    }

    pub fn stop(&mut self) {
        self.abort_flag.store(true, Ordering::SeqCst);
        self.input_tx.take();
    }
}

impl Drop for IdeConsoleRunner {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Splits a shell-style command-line argument string with single/double quote support.
pub fn split_command_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = raw.chars().peekable();

    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == '\\'
                    && q == '"'
                    && let Some(&next) = chars.peek()
                    && (next == '"' || next == '\\')
                {
                    cur.push(chars.next().unwrap());
                    continue;
                }
                if ch == q {
                    quote = None;
                } else {
                    cur.push(ch);
                }
            }
            None => {
                if ch.is_whitespace() {
                    if in_token {
                        args.push(std::mem::take(&mut cur));
                        in_token = false;
                    }
                } else if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                    in_token = true;
                } else {
                    cur.push(ch);
                    in_token = true;
                }
            }
        }
    }
    if in_token {
        args.push(cur);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::split_command_args;

    #[test]
    fn splits_quoted_and_unquoted_args() {
        assert_eq!(split_command_args(""), Vec::<String>::new());
        assert_eq!(
            split_command_args(r#"--file "hello world.log" 'two words' 42"#),
            vec!["--file", "hello world.log", "two words", "42"]
        );
        assert_eq!(
            split_command_args(r#"add "Read \"quoted\" text""#),
            vec!["add", r#"Read "quoted" text"#]
        );
    }
}
