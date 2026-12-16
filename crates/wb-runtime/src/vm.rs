use crate::data::{DataBackendKind, DataConfig, DataManager, detect_backend};
use crate::error::RuntimeError;
use crate::forms::{
    DrawCommand, LvColumn, LvItem, RuntimeControl, RuntimeForm, StatusPanelItem, TabItem, TvNode,
};
use crate::net::{NetManager, WinsockEvent};
use crate::stdlib::{StdlibRuntimeContext, call_builtin};
use crate::value::{
    ArrayBounds, ObjectRef, SubCollectionKind, SubItemKind, Variant, VbArray, VbClassInstance,
    VbCollection, VbUdt, coerce_to_type, compare_variants, default_for_type, eval_binary, shared,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Seek, Write};
use std::rc::{Rc, Weak};
use wb_compiler::{
    ByRefTarget, CompiledProc, ErrorHandlerTarget, Op, ProcOwner, ProgramBundle,
    StartupTarget, VarTypeSpec,
};
use wb_syntax::ast::{BinOp, CompareMode, FileOpenMode, ProcKind, UnaryOp};

pub trait RuntimeHost {
    fn msg_box(&mut self, prompt: &str, buttons: i64, title: &str) -> i64;
    fn input_box(&mut self, prompt: &str, title: &str, default: &str) -> String;
    fn debug_print(&mut self, text: &str);
    fn beep(&mut self);
    fn do_events(&mut self);
    fn clipboard_get_text(&mut self) -> String;
    fn clipboard_set_text(&mut self, text: &str);
    fn on_end(&mut self);
    fn console_write(&mut self, text: &str) {
        self.debug_print(text);
    }
    fn console_write_line(&mut self, text: &str) {
        self.debug_print(text);
    }
    fn console_write_error(&mut self, text: &str) {
        self.debug_print(text);
    }
    fn console_read_line(&mut self) -> Option<String> {
        None
    }
    fn console_clear(&mut self) {}
    fn should_abort(&self) -> bool {
        false
    }
    fn common_dialog_open(
        &mut self,
        _filter: &str,
        _title: &str,
        _default_ext: &str,
        _init_dir: &str,
    ) -> Option<String> {
        None
    }
    fn common_dialog_save(
        &mut self,
        _filter: &str,
        _title: &str,
        _default_ext: &str,
        _init_dir: &str,
        _default_name: &str,
    ) -> Option<String> {
        None
    }
}

#[derive(Debug, Default)]
pub struct HeadlessHost {
    pub debug_output: Vec<String>,
    pub console_output: Vec<String>,
    pub console_errors: Vec<String>,
    pub console_input_queue: VecDeque<String>,
    stdout_line_open: bool,
    pub msg_boxes: Vec<(String, i64, String)>,
    pub msg_box_reply: i64,
    pub input_box_reply: Option<String>,
    pub common_dialog_reply: Option<String>,
    pub clipboard: String,
    pub ended: bool,
}

impl HeadlessHost {
    pub fn new() -> Self {
        Self {
            msg_box_reply: 1, // vbOK
            ..Default::default()
        }
    }

    pub fn push_input_line(&mut self, line: impl Into<String>) {
        self.console_input_queue.push_back(line.into());
    }
}

impl RuntimeHost for HeadlessHost {
    fn msg_box(&mut self, prompt: &str, buttons: i64, title: &str) -> i64 {
        self.msg_boxes
            .push((prompt.to_string(), buttons, title.to_string()));
        if (buttons & 0x0F) == 4 { 6 } else { self.msg_box_reply }
    }

    fn input_box(&mut self, _prompt: &str, _title: &str, default: &str) -> String {
        self.input_box_reply
            .clone()
            .unwrap_or_else(|| default.to_string())
    }

    fn debug_print(&mut self, text: &str) {
        self.debug_output.push(text.to_string());
    }

    fn console_write(&mut self, text: &str) {
        if self.stdout_line_open {
            if let Some(last) = self.console_output.last_mut() {
                last.push_str(text);
            } else {
                self.console_output.push(text.to_string());
            }
        } else {
            self.console_output.push(text.to_string());
        }
        self.stdout_line_open = true;
    }

    fn console_write_line(&mut self, text: &str) {
        if self.stdout_line_open {
            if let Some(last) = self.console_output.last_mut() {
                last.push_str(text);
            } else {
                self.console_output.push(text.to_string());
            }
            self.stdout_line_open = false;
        } else {
            self.console_output.push(text.to_string());
        }
    }

    fn console_write_error(&mut self, text: &str) {
        self.console_errors.push(text.to_string());
    }

    fn console_read_line(&mut self) -> Option<String> {
        self.console_input_queue.pop_front()
    }

    fn console_clear(&mut self) {
        self.console_output.clear();
        self.stdout_line_open = false;
    }

    fn beep(&mut self) {}
    fn do_events(&mut self) {}

    fn clipboard_get_text(&mut self) -> String {
        self.clipboard.clone()
    }

    fn clipboard_set_text(&mut self, text: &str) {
        self.clipboard = text.to_string();
    }

    fn on_end(&mut self) {
        self.ended = true;
    }

    fn common_dialog_open(
        &mut self,
        _filter: &str,
        _title: &str,
        _default_ext: &str,
        _init_dir: &str,
    ) -> Option<String> {
        self.common_dialog_reply.clone()
    }

    fn common_dialog_save(
        &mut self,
        _filter: &str,
        _title: &str,
        _default_ext: &str,
        _init_dir: &str,
        _default_name: &str,
    ) -> Option<String> {
        self.common_dialog_reply.clone()
    }
}

/// Pure terminal host for windowless Wolf Basic console applications.
#[derive(Debug, Default)]
pub struct ConsoleHost {
    pub clipboard: String,
    pub ended: bool,
}

impl ConsoleHost {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RuntimeHost for ConsoleHost {
    fn msg_box(&mut self, prompt: &str, buttons: i64, title: &str) -> i64 {
        if title.is_empty() {
            println!("{prompt}");
        } else {
            println!("[{title}] {prompt}");
        }
        let _ = std::io::stdout().flush();
        if (buttons & 0x0F) == 4 { 6 } else { 1 }
    }

    fn input_box(&mut self, prompt: &str, _title: &str, default: &str) -> String {
        if default.is_empty() {
            print!("{prompt}: ");
        } else {
            print!("{prompt} [{default}]: ");
        }
        let _ = std::io::stdout().flush();
        match self.console_read_line() {
            Some(line) if !line.is_empty() => line,
            _ => default.to_string(),
        }
    }

    fn debug_print(&mut self, text: &str) {
        println!("{text}");
        let _ = std::io::stdout().flush();
    }

    fn console_write(&mut self, text: &str) {
        print!("{text}");
        let _ = std::io::stdout().flush();
    }

    fn console_write_line(&mut self, text: &str) {
        println!("{text}");
        let _ = std::io::stdout().flush();
    }

    fn console_write_error(&mut self, text: &str) {
        eprintln!("{text}");
        let _ = std::io::stderr().flush();
    }

    fn console_read_line(&mut self) -> Option<String> {
        let mut buf = String::new();
        match std::io::stdin().read_line(&mut buf) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                while buf.ends_with('\n') || buf.ends_with('\r') {
                    buf.pop();
                }
                Some(buf)
            }
        }
    }

    fn console_clear(&mut self) {
        print!("\x1B[2J\x1B[1;1H");
        let _ = std::io::stdout().flush();
    }

    fn beep(&mut self) {
        print!("\x07");
        let _ = std::io::stdout().flush();
    }

    fn do_events(&mut self) {}

    fn clipboard_get_text(&mut self) -> String {
        self.clipboard.clone()
    }

    fn clipboard_set_text(&mut self, text: &str) {
        self.clipboard = text.to_string();
    }

    fn on_end(&mut self) {
        self.ended = true;
    }
}

#[derive(Debug, Default, Clone)]
pub struct ErrState {
    pub number: i64,
    pub description: String,
    pub source: String,
    pub erl: usize,
}

impl ErrState {
    pub fn clear(&mut self) {
        self.number = 0;
        self.description.clear();
        self.source.clear();
        self.erl = 0;
    }
}

enum OpenFileHandle {
    Reader(BufReader<File>),
    Writer(File),
}

struct Frame {
    proc_id: usize,
    pc: usize,
    locals: Vec<Variant>,
    gosub_stack: Vec<usize>,
    with_stack: Vec<Variant>,
    error_handler: ErrorHandlerTarget,
    last_err_stmt_pc: usize,
    last_err_next_pc: usize,
    last_err_stack_len: usize,
    in_error_handler: bool,
    me_obj: Option<ObjectRef>,
    /// `(callee_slot, caller_target)` for `ByRef` copy-back when this frame returns.
    byref_writebacks: Vec<(usize, ByRefTarget)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum EventSourceKey {
    ClassInstance(u64),
    Form(String),
}

#[derive(Debug, Clone)]
enum EventSinkRef {
    Form(String),
    Class(Weak<std::cell::RefCell<VbClassInstance>>, u64),
}

impl EventSinkRef {
    fn same_sink_identity(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Form(a), Self::Form(b)) => a.eq_ignore_ascii_case(b),
            (Self::Class(_, id_a), Self::Class(_, id_b)) => id_a == id_b,
            _ => false,
        }
    }
}

#[derive(Debug, Clone)]
struct EventSubscription {
    source: EventSourceKey,
    sink: EventSinkRef,
    var_name: String,
}

pub struct Vm {
    pub bundle: ProgramBundle,
    pub forms: Vec<RuntimeForm>,
    pub form_order: Vec<String>,
    pub globals: HashMap<String, Variant>,
    pub statics: Vec<Variant>,
    pub err: ErrState,
    pub ended: bool,
    pub active_form: Option<String>,
    pub last_runtime_error: Option<RuntimeError>,
    files: HashMap<i64, OpenFileHandle>,
    rng_state: u64,
    dir_entries: VecDeque<String>,
    next_instance_id: u64,
    event_subscriptions: Vec<EventSubscription>,
    in_change_guard: HashSet<(String, usize)>,
    pub net: NetManager,
    pub data: DataManager,
    pub dirty_bound_controls: HashSet<(String, usize)>,
    pub command_args: Vec<String>,
    pub exit_code: i32,
    in_timer_tick: bool,
    last_doevents_tick: Option<std::time::Instant>,
}

impl Vm {
    pub fn new(bundle: ProgramBundle) -> Self {
        let mut forms = Vec::new();
        let mut form_order = Vec::new();
        for cf in &bundle.forms {
            form_order.push(cf.form.name.clone());
            forms.push(RuntimeForm::from_def(&cf.form));
        }

        let mut globals = HashMap::new();
        for cm in &bundle.modules {
            for v in &cm.vars {
                let init = if v.is_dynamic_array {
                    Variant::Empty
                } else if !v.dims.is_empty() {
                    let bounds = v
                        .dims
                        .iter()
                        .map(|(lo, hi)| ArrayBounds {
                            lower: lo.unwrap_or(0),
                            upper: *hi,
                        })
                        .collect();
                    Variant::Array(shared(VbArray::new(bounds, v.ty.clone())))
                } else {
                    default_for_type(&v.ty)
                };
                globals.insert(v.name.to_ascii_lowercase(), init);
            }
        }

        let statics = vec![Variant::Empty; bundle.total_static_slots];

        Self {
            bundle,
            forms,
            form_order,
            globals,
            statics,
            err: ErrState::default(),
            ended: false,
            active_form: None,
            last_runtime_error: None,
            files: HashMap::new(),
            rng_state: 0x5DEECE66D,
            dir_entries: VecDeque::new(),
            next_instance_id: 1,
            event_subscriptions: Vec::new(),
            in_change_guard: HashSet::new(),
            net: NetManager::default(),
            data: DataManager::default(),
            dirty_bound_controls: HashSet::new(),
            command_args: Vec::new(),
            exit_code: 0,
            in_timer_tick: false,
            last_doevents_tick: None,
        }
    }

    pub fn set_command_args(&mut self, args: Vec<String>) {
        self.command_args = args;
    }

    pub fn form(&self, name: &str) -> Option<&RuntimeForm> {
        self.forms.iter().find(|f| f.name.eq_ignore_ascii_case(name))
    }

    pub fn form_mut(&mut self, name: &str) -> Option<&mut RuntimeForm> {
        self.forms
            .iter_mut()
            .find(|f| f.name.eq_ignore_ascii_case(name))
    }

    pub fn visible_forms(&self) -> impl Iterator<Item = &RuntimeForm> {
        self.forms.iter().filter(|f| f.loaded && f.visible)
    }

    pub fn start(&mut self, host: &mut dyn RuntimeHost) -> Result<(), RuntimeError> {
        self.ended = false;
        match self.bundle.startup.clone() {
            StartupTarget::Form(name) => {
                let target = if self.form(&name).is_some() {
                    name
                } else if let Some(first) = self.forms.first() {
                    first.name.clone()
                } else {
                    return Ok(());
                };
                self.show_form(&target, host)
            }
            StartupTarget::SubMain => {
                if let Some(pid) = self.find_module_proc("Main") {
                    self.run_proc(pid, Vec::new(), None, host)?;
                }
                Ok(())
            }
        }
    }

    pub fn show_form(&mut self, form_name: &str, host: &mut dyn RuntimeHost) -> Result<(), RuntimeError> {
        self.load_form(form_name, host)?;
        if self.bundle.is_console {
            if let Some(f) = self.form_mut(form_name) {
                f.visible = false;
            }
            return Ok(());
        }
        let prev_active = self.active_form.clone();
        if let Some(prev) = prev_active
            && !prev.eq_ignore_ascii_case(form_name)
        {
            self.fire_form_event(&prev, "Deactivate", Vec::new(), host)?;
        }
        if let Some(f) = self.form_mut(form_name) {
            f.visible = true;
            self.active_form = Some(f.name.clone());
        }
        self.fire_form_event(form_name, "Resize", Vec::new(), host)?;
        self.fire_form_event(form_name, "Activate", Vec::new(), host)?;
        self.fire_form_event(form_name, "Paint", Vec::new(), host)?;
        Ok(())
    }

    pub fn load_form(&mut self, form_name: &str, host: &mut dyn RuntimeHost) -> Result<(), RuntimeError> {
        let already_loaded = self.form(form_name).is_some_and(|f| f.loaded);
        if already_loaded {
            return Ok(());
        }
        if let Some(cf) = self
            .bundle
            .forms
            .iter()
            .find(|cf| cf.form.name.eq_ignore_ascii_case(form_name))
            .cloned()
        {
            let is_console = self.bundle.is_console;
            if let Some(rf) = self.form_mut(form_name) {
                rf.loaded = true;
                if is_console {
                    rf.visible = false;
                }
                for v in &cf.fields {
                    rf.fields
                        .insert(v.name.to_ascii_lowercase(), default_for_type(&v.ty));
                }
            }
            let auto_sources: Vec<usize> = self
                .form(form_name)
                .map(|f| {
                    f.controls
                        .iter()
                        .filter(|c| {
                            if !is_data_control(&c.control_type) {
                                return false;
                            }
                            let cfg = data_config_from_ctrl(c);
                            let has_source = !cfg.effective_conn().is_empty();
                            let needs_rs = !matches!(
                                detect_backend(&cfg),
                                DataBackendKind::JsonFile | DataBackendKind::CsvFile
                            );
                            has_source && (!needs_rs || !cfg.record_source.trim().is_empty())
                        })
                        .map(|c| c.id)
                        .collect()
                })
                .unwrap_or_default();
            for cid in auto_sources {
                let _ = self.data_refresh(form_name, cid, host);
            }
            self.fire_form_event(form_name, "Initialize", Vec::new(), host)?;
            self.fire_form_event(form_name, "Load", Vec::new(), host)?;
        }
        Ok(())
    }

    pub fn unload_form(&mut self, form_name: &str, host: &mut dyn RuntimeHost) -> Result<(), RuntimeError> {
        let _ = self.unload_form_with_mode(form_name, 1, host)?;
        Ok(())
    }

    /// Unloads a form with VB6 `UnloadMode` (0 = vbFormControlMenu, 1 = vbFormCode, ...).
    /// Returns `Ok(true)` if unloaded, `Ok(false)` if cancelled by `QueryUnload` or `Unload`.
    pub fn unload_form_with_mode(
        &mut self,
        form_name: &str,
        unload_mode: i16,
        host: &mut dyn RuntimeHost,
    ) -> Result<bool, RuntimeError> {
        if !self.form(form_name).is_some_and(|f| f.loaded) {
            return Ok(true);
        }
        let mut qu_args = [Variant::Integer(0), Variant::Integer(unload_mode)];
        self.fire_form_event_mut(form_name, "QueryUnload", &mut qu_args, host)?;
        if qu_args[0].to_i64().unwrap_or(0) != 0 {
            return Ok(false);
        }
        let mut un_args = [Variant::Integer(0)];
        self.fire_form_event_mut(form_name, "Unload", &mut un_args, host)?;
        if un_args[0].to_i64().unwrap_or(0) != 0 {
            return Ok(false);
        }

        if let Some(f) = self.form_mut(form_name) {
            f.visible = false;
            f.loaded = false;
            f.fields.clear();
        }
        self.event_subscriptions.retain(|sub| {
            !matches!(&sub.sink, EventSinkRef::Form(n) if n.eq_ignore_ascii_case(form_name))
                && !matches!(&sub.source, EventSourceKey::Form(n) if n.eq_ignore_ascii_case(form_name))
        });
        let _ = self.fire_form_event(form_name, "Terminate", Vec::new(), host);

        if !self.forms.iter().any(|f| f.loaded && f.visible) {
            self.ended = true;
            host.on_end();
        }
        Ok(true)
    }

    pub fn fire_form_event(
        &mut self,
        form_name: &str,
        event: &str,
        args: Vec<Variant>,
        host: &mut dyn RuntimeHost,
    ) -> Result<(), RuntimeError> {
        let mut owned = args;
        self.fire_form_event_mut(form_name, event, &mut owned, host)
    }

    pub fn fire_form_event_mut(
        &mut self,
        form_name: &str,
        event: &str,
        args: &mut [Variant],
        host: &mut dyn RuntimeHost,
    ) -> Result<(), RuntimeError> {
        let proc_name = format!("Form_{event}");
        if let Some(pid) = self.find_form_proc(form_name, &proc_name) {
            let me = Some(ObjectRef::Form(form_name.to_string()));
            self.run_proc_with_byref_out(pid, args, me, host)?;
        }
        Ok(())
    }

    pub fn fire_control_event(
        &mut self,
        form_name: &str,
        control_name: &str,
        control_index: Option<i64>,
        event: &str,
        mut extra_args: Vec<Variant>,
        host: &mut dyn RuntimeHost,
    ) -> Result<(), RuntimeError> {
        self.fire_control_event_mut(
            form_name,
            control_name,
            control_index,
            event,
            &mut extra_args,
            host,
        )
    }

    pub fn fire_control_event_mut(
        &mut self,
        form_name: &str,
        control_name: &str,
        control_index: Option<i64>,
        event: &str,
        extra_args: &mut [Variant],
        host: &mut dyn RuntimeHost,
    ) -> Result<(), RuntimeError> {
        let proc_name = format!("{control_name}_{event}");
        if let Some(pid) = self.find_form_proc(form_name, &proc_name) {
            let me = Some(ObjectRef::Form(form_name.to_string()));
            if let Some(idx) = control_index {
                let mut combined = Vec::with_capacity(1 + extra_args.len());
                combined.push(Variant::Integer(idx as i16));
                combined.extend_from_slice(extra_args);
                self.run_proc_with_byref_out(pid, &mut combined, me, host)?;
                for (i, slot) in extra_args.iter_mut().enumerate() {
                    if let Some(v) = combined.get(i + 1) {
                        *slot = v.clone();
                    }
                }
            } else {
                self.run_proc_with_byref_out(pid, extra_args, me, host)?;
            }
        }
        Ok(())
    }

    /// Moves focus on `form_name` honoring `CausesValidation` -> `Validate(Cancel)` -> `LostFocus` -> `GotFocus`.
    pub fn set_focus(
        &mut self,
        form_name: &str,
        new_control_id: Option<usize>,
        host: &mut dyn RuntimeHost,
    ) -> Result<bool, RuntimeError> {
        let cur_id = self.form(form_name).and_then(|f| f.focused_control);
        if cur_id == new_control_id {
            return Ok(true);
        }

        if let Some(old_id) = cur_id {
            let old_info = self.form(form_name).and_then(|f| {
                f.controls
                    .iter()
                    .find(|c| c.id == old_id)
                    .map(|c| (c.name.clone(), c.index, c.get_bool("causesvalidation", true)))
            });
            let new_causes_val = new_control_id
                .and_then(|nid| {
                    self.form(form_name).and_then(|f| {
                        f.controls
                            .iter()
                            .find(|c| c.id == nid)
                            .map(|c| c.get_bool("causesvalidation", true))
                    })
                })
                .unwrap_or(true);

            if let Some((old_name, old_idx, _)) = old_info {
                if new_causes_val {
                    let mut val_args = [Variant::Bool(false)];
                    self.fire_control_event_mut(
                        form_name,
                        &old_name,
                        old_idx,
                        "Validate",
                        &mut val_args,
                        host,
                    )?;
                    if val_args[0].to_bool().unwrap_or(false) {
                        return Ok(false);
                    }
                }
                self.fire_control_event(
                    form_name,
                    &old_name,
                    old_idx,
                    "LostFocus",
                    Vec::new(),
                    host,
                )?;
            }
        } else if new_control_id.is_some() {
            self.fire_form_event(form_name, "LostFocus", Vec::new(), host)?;
        }

        if let Some(f) = self.form_mut(form_name) {
            f.focused_control = new_control_id;
        }

        if let Some(nid) = new_control_id {
            let new_info = self.form(form_name).and_then(|f| {
                f.controls
                    .iter()
                    .find(|c| c.id == nid)
                    .map(|c| (c.name.clone(), c.index))
            });
            if let Some((new_name, new_idx)) = new_info {
                self.fire_control_event(
                    form_name,
                    &new_name,
                    new_idx,
                    "GotFocus",
                    Vec::new(),
                    host,
                )?;
            }
        } else {
            self.fire_form_event(form_name, "GotFocus", Vec::new(), host)?;
        }
        Ok(true)
    }

    pub fn dispatch_key_press(
        &mut self,
        form_name: &str,
        control: Option<(&str, Option<i64>)>,
        key_ascii: i16,
        host: &mut dyn RuntimeHost,
    ) -> Result<i16, RuntimeError> {
        let mut args = [Variant::Integer(key_ascii)];
        let key_preview = self
            .form(form_name)
            .is_some_and(|f| f.get_bool("keypreview", false));
        if key_preview || control.is_none() {
            self.fire_form_event_mut(form_name, "KeyPress", &mut args, host)?;
            if args[0].to_i64().unwrap_or(0) == 0 {
                return Ok(0);
            }
        }
        if let Some((cname, cidx)) = control {
            self.fire_control_event_mut(form_name, cname, cidx, "KeyPress", &mut args, host)?;
        }
        Ok(args[0].to_i64().unwrap_or(0) as i16)
    }

    pub fn dispatch_key_down_up(
        &mut self,
        form_name: &str,
        control: Option<(&str, Option<i64>)>,
        is_down: bool,
        key_code: i16,
        shift: i16,
        host: &mut dyn RuntimeHost,
    ) -> Result<i16, RuntimeError> {
        let ev = if is_down { "KeyDown" } else { "KeyUp" };
        let mut args = [Variant::Integer(key_code), Variant::Integer(shift)];
        let key_preview = self
            .form(form_name)
            .is_some_and(|f| f.get_bool("keypreview", false));
        if key_preview || control.is_none() {
            self.fire_form_event_mut(form_name, ev, &mut args, host)?;
            if args[0].to_i64().unwrap_or(0) == 0 {
                return Ok(0);
            }
        }
        if let Some((cname, cidx)) = control {
            self.fire_control_event_mut(form_name, cname, cidx, ev, &mut args, host)?;
        }
        Ok(args[0].to_i64().unwrap_or(0) as i16)
    }

    pub fn tick_timers(&mut self, delta_ms: f64, host: &mut dyn RuntimeHost) -> Result<(), RuntimeError> {
        if self.in_timer_tick {
            return Ok(());
        }
        self.in_timer_tick = true;
        let res = (|| {
            let mut due: Vec<(String, String, Option<i64>)> = Vec::new();
            for f in &mut self.forms {
                if !f.loaded {
                    continue;
                }
                for c in &f.controls {
                    if c.control_type.eq_ignore_ascii_case("VB.Timer")
                        && c.get_bool("enabled", true)
                    {
                        let interval = c.get_i64("interval", 0);
                        if interval > 0 {
                            let acc = f.timer_accum_ms.entry(c.id).or_insert(0.0);
                            *acc += delta_ms;
                            if *acc >= interval as f64 {
                                *acc -= interval as f64;
                                due.push((f.name.clone(), c.name.clone(), c.index));
                            }
                        }
                    }
                }
            }
            for (fname, cname, idx) in due {
                self.fire_control_event(&fname, &cname, idx, "Timer", Vec::new(), host)?;
            }
            self.poll_async_controls(host)?;
            Ok(())
        })();
        self.in_timer_tick = false;
        res
    }

    pub fn has_active_console_background_work(&self) -> bool {
        if self.ended {
            return false;
        }
        for f in &self.forms {
            if !f.loaded {
                continue;
            }
            let form_low = f.name.to_ascii_lowercase();
            for c in &f.controls {
                let ty = c.control_type.to_ascii_lowercase();
                if ty == "vb.timer" && c.get_bool("enabled", true) && c.get_i64("interval", 0) > 0 {
                    return true;
                }
                if (ty == "inetctlsobjects.inet" || ty == "inet")
                    && self
                        .net
                        .inets
                        .get(&(form_low.clone(), c.id))
                        .is_some_and(|st| st.still_executing)
                {
                    return true;
                }
                if (ty == "mswinsocklib.winsock" || ty == "winsock")
                    && self.net.winsocks.get(&(form_low.clone(), c.id)).is_some_and(
                        |ws| ws.listener.is_some() || ws.stream.is_some() || ws.udp.is_some(),
                    )
                {
                    return true;
                }
            }
        }
        false
    }

    pub fn run_console_loop(&mut self, host: &mut dyn RuntimeHost) -> Result<(), RuntimeError> {
        let mut last = std::time::Instant::now();
        while !self.ended && !host.should_abort() && self.has_active_console_background_work() {
            std::thread::sleep(std::time::Duration::from_millis(15));
            let delta_ms = last.elapsed().as_secs_f64() * 1000.0;
            last = std::time::Instant::now();
            self.tick_timers(delta_ms, host)?;
        }
        Ok(())
    }

    pub fn poll_async_controls(&mut self, host: &mut dyn RuntimeHost) -> Result<(), RuntimeError> {
        let mut net_controls: Vec<(String, String, Option<i64>, usize, String)> = Vec::new();
        for f in &self.forms {
            if !f.loaded {
                continue;
            }
            for c in &f.controls {
                let ty = c.control_type.to_ascii_lowercase();
                if matches!(
                    ty.as_str(),
                    "inetctlsobjects.inet" | "inet" | "mswinsocklib.winsock" | "winsock"
                ) {
                    net_controls.push((f.name.clone(), c.name.clone(), c.index, c.id, ty));
                }
            }
        }
        for (fname, cname, cidx, cid, ty) in net_controls {
            let key = (fname.to_ascii_lowercase(), cid);
            if ty == "inetctlsobjects.inet" || ty == "inet" {
                let states = self.net.inets.get_mut(&key).map(|st| st.poll()).unwrap_or_default();
                for s in states {
                    self.fire_control_event(
                        &fname,
                        &cname,
                        cidx,
                        "StateChanged",
                        vec![Variant::Integer(s)],
                        host,
                    )?;
                }
            } else {
                let events = {
                    let NetManager {
                        winsocks,
                        pending_accepts,
                        next_req_id,
                        ..
                    } = &mut self.net;
                    winsocks
                        .get_mut(&key)
                        .map(|ws| ws.poll(pending_accepts, next_req_id))
                        .unwrap_or_default()
                };
                if !events.is_empty() {
                    self.sync_winsock_ctrl_props(&fname, cid);
                    self.dispatch_winsock_events(&fname, &cname, cidx, &events, host)?;
                }
            }
        }
        Ok(())
    }

    fn dispatch_winsock_events(
        &mut self,
        form_name: &str,
        control_name: &str,
        control_index: Option<i64>,
        events: &[WinsockEvent],
        host: &mut dyn RuntimeHost,
    ) -> Result<(), RuntimeError> {
        for ev in events {
            match ev {
                WinsockEvent::Connect => {
                    self.fire_control_event(form_name, control_name, control_index, "Connect", Vec::new(), host)?;
                }
                WinsockEvent::ConnectionRequest(req_id) => {
                    self.fire_control_event(
                        form_name,
                        control_name,
                        control_index,
                        "ConnectionRequest",
                        vec![Variant::Long(*req_id as i32)],
                        host,
                    )?;
                }
                WinsockEvent::DataArrival(bytes_total) => {
                    self.fire_control_event(
                        form_name,
                        control_name,
                        control_index,
                        "DataArrival",
                        vec![Variant::Long(*bytes_total as i32)],
                        host,
                    )?;
                }
                WinsockEvent::SendComplete => {
                    self.fire_control_event(
                        form_name,
                        control_name,
                        control_index,
                        "SendComplete",
                        Vec::new(),
                        host,
                    )?;
                }
                WinsockEvent::Close => {
                    self.fire_control_event(form_name, control_name, control_index, "Close", Vec::new(), host)?;
                }
                WinsockEvent::Error(num, desc) => {
                    self.fire_control_event(
                        form_name,
                        control_name,
                        control_index,
                        "Error",
                        vec![
                            Variant::Integer(*num),
                            Variant::String(desc.clone()),
                            Variant::Long(*num as i32),
                            Variant::String("Winsock".to_string()),
                            Variant::String(String::new()),
                            Variant::Long(0),
                            Variant::Bool(false),
                        ],
                        host,
                    )?;
                }
            }
        }
        Ok(())
    }

    fn sync_winsock_ctrl_props(&mut self, form_name: &str, cid: usize) {
        let key = (form_name.to_ascii_lowercase(), cid);
        let Some(ws) = self.net.winsocks.get(&key) else {
            return;
        };
        let (state, local_port, local_ip, remote_host, remote_port, protocol) = (
            ws.state,
            ws.local_port,
            ws.local_ip.clone(),
            ws.remote_host.clone(),
            ws.remote_port,
            ws.protocol,
        );
        if let Some(f) = self.form_mut(form_name)
            && let Some(c) = f.controls.iter_mut().find(|c| c.id == cid)
        {
            c.props.insert("state".to_string(), Variant::Long(state as i32));
            c.props.insert("localport".to_string(), Variant::Long(local_port as i32));
            c.props.insert("localip".to_string(), Variant::String(local_ip));
            c.props.insert("remotehost".to_string(), Variant::String(remote_host));
            c.props.insert("remoteport".to_string(), Variant::Long(remote_port as i32));
            c.props.insert("protocol".to_string(), Variant::Long(protocol as i32));
        }
    }

    pub fn data_refresh(
        &mut self,
        form_name: &str,
        ctrl_id: usize,
        host: &mut dyn RuntimeHost,
    ) -> Result<(), RuntimeError> {
        let Some((ctrl_name, cidx, cfg)) = self
            .form(form_name)
            .and_then(|f| {
                f.controls
                    .iter()
                    .find(|c| c.id == ctrl_id)
                    .map(|c| (c.name.clone(), c.index, data_config_from_ctrl(c)))
            })
        else {
            return Err(RuntimeError::object_not_set());
        };
        let key = (form_name.to_ascii_lowercase(), ctrl_id);
        let res = {
            let ds = self.data.sources.entry(key).or_default();
            ds.config = cfg;
            ds.refresh()
        };
        if let Err(e) = res {
            let mut err_args = [Variant::Integer(e.number as i16), Variant::Integer(1)];
            self.fire_control_event_mut(form_name, &ctrl_name, cidx, "Error", &mut err_args, host)?;
            if err_args[1].to_i64().unwrap_or(1) == 0 {
                return Ok(());
            }
            return Err(e);
        }
        self.sync_bound_controls_for_ctrl_id(form_name, ctrl_id);
        self.fire_control_event(form_name, &ctrl_name, cidx, "Reposition", Vec::new(), host)?;
        Ok(())
    }

    fn data_validate_and_save(
        &mut self,
        form_name: &str,
        ctrl_id: usize,
        action: i16,
        host: &mut dyn RuntimeHost,
    ) -> Result<bool, RuntimeError> {
        let Some((ds_name, cidx)) = self.form(form_name).and_then(|f| {
            f.controls
                .iter()
                .find(|c| c.id == ctrl_id)
                .map(|c| (c.name.clone(), c.index))
        }) else {
            return Ok(true);
        };
        let form_low = form_name.to_ascii_lowercase();
        let has_dirty_bound = self.form(form_name).is_some_and(|f| {
            f.controls.iter().any(|c| {
                c.get_str("datasource").eq_ignore_ascii_case(&ds_name)
                    && self.dirty_bound_controls.contains(&(form_low.clone(), c.id))
            })
        });
        let ds_dirty = self
            .data
            .sources
            .get(&(form_low.clone(), ctrl_id))
            .is_some_and(|d| d.dirty);
        let save_flag: i16 = if has_dirty_bound || ds_dirty { -1 } else { 0 };
        let mut args = [Variant::Integer(action), Variant::Integer(save_flag)];
        self.fire_control_event_mut(form_name, &ds_name, cidx, "Validate", &mut args, host)?;
        if args[0].to_i64().unwrap_or(action as i64) == 0 {
            return Ok(false);
        }
        if args[1].to_i64().unwrap_or(0) != 0 {
            self.data_update_record(form_name, ctrl_id)?;
        } else {
            self.clear_dirty_bound_for_ds(form_name, &ds_name);
            if let Some(ds) = self.data.sources.get_mut(&(form_low, ctrl_id)) {
                ds.cancel_update();
            }
        }
        Ok(true)
    }

    /// Navigates a Data control (`1=First, 2=Prev, 3=Next, 4=Last`) with `Validate` & `Reposition`.
    pub fn data_navigate(
        &mut self,
        form_name: &str,
        ctrl_id: usize,
        action: i16,
        host: &mut dyn RuntimeHost,
    ) -> Result<(), RuntimeError> {
        if !self.data_validate_and_save(form_name, ctrl_id, action, host)? {
            return Ok(());
        }
        let Some((ctrl_name, cidx)) = self.form(form_name).and_then(|f| {
            f.controls
                .iter()
                .find(|c| c.id == ctrl_id)
                .map(|c| (c.name.clone(), c.index))
        }) else {
            return Ok(());
        };
        let key = (form_name.to_ascii_lowercase(), ctrl_id);
        if let Some(ds) = self.data.sources.get_mut(&key) {
            match action {
                1 => ds.move_first(),
                2 => ds.nav_previous(),
                3 => ds.nav_next()?,
                4 => ds.move_last(),
                _ => {}
            }
        }
        self.sync_bound_controls_for_ctrl_id(form_name, ctrl_id);
        self.fire_control_event(form_name, &ctrl_name, cidx, "Reposition", Vec::new(), host)?;
        Ok(())
    }

    pub fn data_update_record(&mut self, form_name: &str, ctrl_id: usize) -> Result<(), RuntimeError> {
        self.pull_bound_controls(form_name, ctrl_id)?;
        let key = (form_name.to_ascii_lowercase(), ctrl_id);
        if let Some(ds) = self.data.sources.get_mut(&key) {
            ds.update()?;
        }
        self.sync_bound_controls_for_ctrl_id(form_name, ctrl_id);
        Ok(())
    }

    pub fn data_update_controls(&mut self, form_name: &str, ctrl_id: usize) {
        self.sync_bound_controls_for_ctrl_id(form_name, ctrl_id);
    }

    fn pull_bound_controls(&mut self, form_name: &str, ds_ctrl_id: usize) -> Result<(), RuntimeError> {
        let Some(ds_name) = self
            .form(form_name)
            .and_then(|f| f.controls.iter().find(|c| c.id == ds_ctrl_id).map(|c| c.name.clone()))
        else {
            return Ok(());
        };
        let form_low = form_name.to_ascii_lowercase();
        let mut updates: Vec<(String, Variant, usize)> = Vec::new();
        if let Some(f) = self.form(form_name) {
            for c in &f.controls {
                if !c.get_str("datasource").eq_ignore_ascii_case(&ds_name) {
                    continue;
                }
                let df = c.get_str("datafield");
                if df.is_empty() || !self.dirty_bound_controls.contains(&(form_low.clone(), c.id)) {
                    continue;
                }
                let ty = c.control_type.to_ascii_lowercase();
                let val = match ty.as_str() {
                    "vb.label" | "vb.frame" => Variant::String(c.get_str("caption")),
                    "vb.checkbox" => Variant::Bool(c.get_i64("value", 0) != 0),
                    "vb.optionbutton" => Variant::Bool(c.get_bool("value", false)),
                    "vb.hscrollbar" | "vb.vscrollbar" | "mscomctllib.slider" | "slider"
                    | "mscomctllib.progressbar" | "progressbar" => {
                        Variant::Long(c.get_i64("value", 0) as i32)
                    }
                    _ => Variant::String(c.get_str("text")),
                };
                updates.push((df, val, c.id));
            }
        }
        if updates.is_empty() {
            return Ok(());
        }
        let key = (form_low.clone(), ds_ctrl_id);
        let Some(ds) = self.data.sources.get_mut(&key) else {
            return Ok(());
        };
        for (field_name, val, cid) in updates {
            if let Ok(fidx) = ds.field_index(&Variant::String(field_name)) {
                ds.set_field(fidx, val)?;
            }
            self.dirty_bound_controls.remove(&(form_low.clone(), cid));
        }
        Ok(())
    }

    fn clear_dirty_bound_for_ds(&mut self, form_name: &str, ds_name: &str) {
        let form_low = form_name.to_ascii_lowercase();
        if let Some(f) = self
            .forms
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(form_name))
        {
            for c in &f.controls {
                if c.get_str("datasource").eq_ignore_ascii_case(ds_name) {
                    self.dirty_bound_controls.remove(&(form_low.clone(), c.id));
                }
            }
        }
    }

    pub fn sync_bound_controls_for_ctrl_id(&mut self, form_name: &str, ds_ctrl_id: usize) {
        let form_low = form_name.to_ascii_lowercase();
        let Some(ds_name) = self
            .form(form_name)
            .and_then(|f| f.controls.iter().find(|c| c.id == ds_ctrl_id).map(|c| c.name.clone()))
        else {
            return;
        };
        let key = (form_low.clone(), ds_ctrl_id);
        let (cols, all_rows, cur_row_vals, pos, count, cur_cursor) = {
            let Some(ds) = self.data.sources.get(&key) else {
                return;
            };
            let cur_vals = if let Some(ref pend) = ds.pending_row {
                pend.clone()
            } else if !ds.bof() && !ds.eof() {
                ds.rows[ds.cursor as usize].clone()
            } else {
                vec![Variant::Empty; ds.columns.len()]
            };
            (
                ds.columns.clone(),
                ds.rows.clone(),
                cur_vals,
                ds.absolute_position(),
                ds.record_count(),
                ds.cursor,
            )
        };

        if let Some(f) = self.forms.iter_mut().find(|f| f.name.eq_ignore_ascii_case(form_name)) {
            for c in &mut f.controls {
                if c.id == ds_ctrl_id {
                    c.data_record_pos = pos;
                    c.data_record_count = count;
                    continue;
                }
                if !c.get_str("datasource").eq_ignore_ascii_case(&ds_name) {
                    continue;
                }
                self.dirty_bound_controls.remove(&(form_low.clone(), c.id));
                let ctype = c.control_type.to_ascii_lowercase();
                if matches!(
                    ctype.as_str(),
                    "msdatagridlib.datagrid" | "datagrid" | "msflexgridlib.msflexgrid" | "msflexgrid"
                ) {
                    let ncols = cols.len().max(1);
                    let nrows = all_rows.len() + 1;
                    c.grid.resize(nrows, ncols);
                    c.grid.fixed_rows = 1;
                    c.grid.col_captions = cols.clone();
                    for (ci, cname) in cols.iter().enumerate() {
                        c.grid.set_cell(0, ci, cname.clone());
                    }
                    for (ri, r) in all_rows.iter().enumerate() {
                        for ci in 0..cols.len() {
                            let s = r.get(ci).map(Variant::to_vb_string).unwrap_or_default();
                            c.grid.set_cell(ri + 1, ci, s);
                        }
                    }
                    if cur_cursor >= 0 && (cur_cursor as usize + 1) < c.grid.rows {
                        c.grid.cur_row = cur_cursor as usize + 1;
                    } else {
                        c.grid.cur_row = (c.grid.rows - 1).min(1);
                    }
                    c.props.insert("rows".to_string(), Variant::Long(c.grid.rows as i32));
                    c.props.insert("cols".to_string(), Variant::Long(c.grid.cols as i32));
                    continue;
                }
                let df = c.get_str("datafield");
                if df.is_empty() {
                    continue;
                }
                let val = cols
                    .iter()
                    .position(|cn| cn.eq_ignore_ascii_case(&df))
                    .and_then(|idx| cur_row_vals.get(idx))
                    .cloned()
                    .unwrap_or(Variant::Empty);
                match ctype.as_str() {
                    "vb.label" => {
                        let _ = c.set_prop("caption", Variant::String(val.to_vb_string()));
                    }
                    "vb.checkbox" => {
                        let b = val.to_bool().unwrap_or(false);
                        let _ = c.set_prop("value", Variant::Long(if b { 1 } else { 0 }));
                    }
                    "vb.optionbutton" => {
                        let b = val.to_bool().unwrap_or(false);
                        let _ = c.set_prop("value", Variant::Bool(b));
                    }
                    "vb.hscrollbar" | "vb.vscrollbar" | "mscomctllib.slider" | "slider"
                    | "mscomctllib.progressbar" | "progressbar" => {
                        let n = val.to_i64().unwrap_or(0);
                        let _ = c.set_prop("value", Variant::Long(n as i32));
                    }
                    _ => {
                        let _ = c.set_prop("text", Variant::String(val.to_vb_string()));
                    }
                }
            }
        }
    }

    pub fn on_bound_control_edited_by_name(
        &mut self,
        form_name: &str,
        control_name: &str,
        index: Option<i64>,
    ) {
        if let Some(f) = self.form(form_name)
            && let Some(cidx) = f.find_control_idx(control_name, index)
        {
            let c = &f.controls[cidx];
            if !c.get_str("datasource").is_empty() && !c.get_str("datafield").is_empty() {
                self.dirty_bound_controls
                    .insert((form_name.to_ascii_lowercase(), c.id));
            }
        }
    }

    pub fn on_bound_grid_cell_edited(
        &mut self,
        form_name: &str,
        grid_name: &str,
        index: Option<i64>,
        row_idx: usize,
        col_idx: usize,
        new_val: String,
    ) -> Result<(), RuntimeError> {
        if row_idx == 0 {
            return Ok(());
        }
        let Some((ds_name, ds_id)) = self.form(form_name).and_then(|f| {
            let cidx = f.find_control_idx(grid_name, index)?;
            let ds_name = f.controls[cidx].get_str("datasource");
            if ds_name.is_empty() {
                return None;
            }
            let ds_id = f
                .controls
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(&ds_name))
                .map(|c| c.id)?;
            Some((ds_name, ds_id))
        }) else {
            return Ok(());
        };
        let _ = ds_name;
        let key = (form_name.to_ascii_lowercase(), ds_id);
        if let Some(ds) = self.data.sources.get_mut(&key) {
            let data_row = row_idx - 1;
            if data_row < ds.rows.len() {
                ds.cursor = data_row as isize;
                ds.set_field(col_idx, Variant::String(new_val))?;
                ds.update()?;
            }
        }
        self.sync_bound_controls_for_ctrl_id(form_name, ds_id);
        Ok(())
    }

    pub fn on_bound_grid_row_selected(
        &mut self,
        form_name: &str,
        grid_name: &str,
        index: Option<i64>,
        new_row: usize,
        host: &mut dyn RuntimeHost,
    ) -> Result<(), RuntimeError> {
        if new_row == 0 {
            return Ok(());
        }
        let Some((ds_name, ds_cidx, ds_id)) = self.form(form_name).and_then(|f| {
            let cidx = f.find_control_idx(grid_name, index)?;
            let ds_name = f.controls[cidx].get_str("datasource");
            if ds_name.is_empty() {
                return None;
            }
            let ds_ctrl = f
                .controls
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(&ds_name))?;
            Some((ds_ctrl.name.clone(), ds_ctrl.index, ds_ctrl.id))
        }) else {
            return Ok(());
        };
        let target_cursor = (new_row - 1) as isize;
        let key = (form_name.to_ascii_lowercase(), ds_id);
        let cur_cursor = self.data.sources.get(&key).map(|d| d.cursor);
        if cur_cursor == Some(target_cursor) {
            return Ok(());
        }
        if !self.data_validate_and_save(form_name, ds_id, 9, host)? {
            return Ok(());
        }
        if let Some(ds) = self.data.sources.get_mut(&key)
            && (target_cursor as usize) < ds.rows.len()
        {
            ds.cursor = target_cursor;
        }
        self.sync_bound_controls_for_ctrl_id(form_name, ds_id);
        self.fire_control_event(form_name, &ds_name, ds_cidx, "Reposition", Vec::new(), host)?;
        Ok(())
    }

    fn get_recordset_member(
        &mut self,
        form_name: &str,
        ctrl_id: usize,
        member: &str,
        args: &[Variant],
        host: &mut dyn RuntimeHost,
    ) -> Result<Variant, RuntimeError> {
        let low = member.to_ascii_lowercase();
        let form_low = form_name.to_ascii_lowercase();
        let key = (form_low, ctrl_id);
        let Some((ctrl_name, ctrl_idx)) = self.form(form_name).and_then(|f| {
            f.controls
                .iter()
                .find(|c| c.id == ctrl_id)
                .map(|c| (c.name.clone(), c.index))
        }) else {
            return Err(RuntimeError::object_not_set());
        };

        match low.as_str() {
            "movefirst" => {
                self.data_navigate(form_name, ctrl_id, 1, host)?;
                return Ok(Variant::Empty);
            }
            "moveprevious" => {
                if !self.data_validate_and_save(form_name, ctrl_id, 2, host)? {
                    return Ok(Variant::Empty);
                }
                if let Some(ds) = self.data.sources.get_mut(&key) {
                    ds.move_previous();
                }
                self.sync_bound_controls_for_ctrl_id(form_name, ctrl_id);
                self.fire_control_event(form_name, &ctrl_name, ctrl_idx, "Reposition", Vec::new(), host)?;
                return Ok(Variant::Empty);
            }
            "movenext" => {
                if !self.data_validate_and_save(form_name, ctrl_id, 3, host)? {
                    return Ok(Variant::Empty);
                }
                if let Some(ds) = self.data.sources.get_mut(&key) {
                    ds.move_next();
                }
                self.sync_bound_controls_for_ctrl_id(form_name, ctrl_id);
                self.fire_control_event(form_name, &ctrl_name, ctrl_idx, "Reposition", Vec::new(), host)?;
                return Ok(Variant::Empty);
            }
            "movelast" => {
                self.data_navigate(form_name, ctrl_id, 4, host)?;
                return Ok(Variant::Empty);
            }
            "move" => {
                let offset = args.first().and_then(|v| v.to_i64().ok()).unwrap_or(0) as isize;
                if !self.data_validate_and_save(form_name, ctrl_id, 9, host)? {
                    return Ok(Variant::Empty);
                }
                if let Some(ds) = self.data.sources.get_mut(&key) {
                    ds.move_by(offset);
                }
                self.sync_bound_controls_for_ctrl_id(form_name, ctrl_id);
                self.fire_control_event(form_name, &ctrl_name, ctrl_idx, "Reposition", Vec::new(), host)?;
                return Ok(Variant::Empty);
            }
            "addnew" => {
                if !self.data_validate_and_save(form_name, ctrl_id, 5, host)? {
                    return Ok(Variant::Empty);
                }
                let ds = self.data.sources.get_mut(&key).ok_or_else(RuntimeError::object_not_set)?;
                ds.add_new()?;
                self.sync_bound_controls_for_ctrl_id(form_name, ctrl_id);
                return Ok(Variant::Empty);
            }
            "edit" => {
                let ds = self.data.sources.get_mut(&key).ok_or_else(RuntimeError::object_not_set)?;
                ds.edit()?;
                return Ok(Variant::Empty);
            }
            "update" => {
                self.data_update_record(form_name, ctrl_id)?;
                return Ok(Variant::Empty);
            }
            "cancelupdate" => {
                if let Some(ds) = self.data.sources.get_mut(&key) {
                    ds.cancel_update();
                }
                self.sync_bound_controls_for_ctrl_id(form_name, ctrl_id);
                return Ok(Variant::Empty);
            }
            "delete" => {
                let ds = self.data.sources.get_mut(&key).ok_or_else(RuntimeError::object_not_set)?;
                ds.delete()?;
                self.sync_bound_controls_for_ctrl_id(form_name, ctrl_id);
                self.fire_control_event(form_name, &ctrl_name, ctrl_idx, "Reposition", Vec::new(), host)?;
                return Ok(Variant::Empty);
            }
            "requery" => {
                self.data_refresh(form_name, ctrl_id, host)?;
                return Ok(Variant::Empty);
            }
            "findfirst" => {
                let crit = args.first().map(Variant::to_vb_string).unwrap_or_default();
                let found = self
                    .data
                    .sources
                    .get_mut(&key)
                    .is_some_and(|ds| ds.find_first(&crit));
                if found {
                    self.sync_bound_controls_for_ctrl_id(form_name, ctrl_id);
                    self.fire_control_event(form_name, &ctrl_name, ctrl_idx, "Reposition", Vec::new(), host)?;
                }
                return Ok(Variant::Bool(found));
            }
            _ => {}
        }

        let ds = self
            .data
            .sources
            .get(&key)
            .ok_or_else(RuntimeError::object_not_set)?;
        match low.as_str() {
            "bof" => Ok(Variant::Bool(ds.bof())),
            "eof" => Ok(Variant::Bool(ds.eof())),
            "recordcount" => Ok(Variant::Long(ds.record_count() as i32)),
            "absoluteposition" | "bookmark" => Ok(Variant::Long(ds.absolute_position() as i32)),
            "editmode" => Ok(Variant::Long(ds.edit_mode as i32)),
            "nomatch" => Ok(Variant::Bool(ds.no_match)),
            "fields" => {
                if args.is_empty() {
                    Ok(Variant::Object(Some(ObjectRef::ControlSubCollection {
                        form_name: form_name.to_string(),
                        control_id: ctrl_id,
                        kind: SubCollectionKind::RecordsetFields,
                    })))
                } else {
                    let fidx = ds.field_index(&args[0])?;
                    Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form_name.to_string(),
                        control_id: ctrl_id,
                        kind: SubItemKind::DataField,
                        item_idx: fidx,
                    })))
                }
            }
            _ => {
                let fidx = ds.field_index(&Variant::String(member.to_string()))?;
                ds.get_field(fidx)
            }
        }
    }

    pub fn eval_immediate(
        &mut self,
        proc_def: &CompiledProc,
        host: &mut dyn RuntimeHost,
    ) -> Result<Variant, RuntimeError> {
        let me = self.active_form.clone().map(ObjectRef::Form);
        self.execute_compiled_proc(proc_def, &mut [], me, host)
    }

    fn find_module_proc(&self, name: &str) -> Option<usize> {
        self.bundle
            .procs
            .iter()
            .find(|p| matches!(p.owner, ProcOwner::Module(_)) && p.name.eq_ignore_ascii_case(name))
            .map(|p| p.id)
    }

    fn find_module_proc_in(&self, mod_name: &str, name: &str) -> Option<usize> {
        self.bundle
            .procs
            .iter()
            .find(|p| {
                matches!(&p.owner, ProcOwner::Module(m) if m.eq_ignore_ascii_case(mod_name))
                    && p.name.eq_ignore_ascii_case(name)
            })
            .map(|p| p.id)
    }

    fn raise_event(
        &mut self,
        source: &EventSourceKey,
        event_name: &str,
        args: &mut [Variant],
        host: &mut dyn RuntimeHost,
    ) -> Result<(), RuntimeError> {
        self.event_subscriptions.retain(|sub| match &sub.sink {
            EventSinkRef::Class(w, _) => w.strong_count() > 0,
            EventSinkRef::Form(_) => true,
        });
        let matching: Vec<EventSubscription> = self
            .event_subscriptions
            .iter()
            .filter(|sub| &sub.source == source)
            .cloned()
            .collect();
        for sub in matching {
            let handler_name = format!("{}_{event_name}", sub.var_name);
            match sub.sink {
                EventSinkRef::Form(fname) => {
                    if self.form(&fname).is_some_and(|f| f.loaded)
                        && let Some(pid) = self.find_form_proc(&fname, &handler_name)
                    {
                        self.run_proc_with_byref_out(
                            pid,
                            args,
                            Some(ObjectRef::Form(fname)),
                            host,
                        )?;
                    }
                }
                EventSinkRef::Class(weak, _) => {
                    if let Some(inst) = weak.upgrade() {
                        let cname = inst.borrow().class_name.clone();
                        if let Some(pid) = self
                            .find_class_proc(&cname, &handler_name, ProcKind::Sub)
                            .or_else(|| self.find_class_proc(&cname, &handler_name, ProcKind::Function))
                        {
                            self.run_proc_with_byref_out(
                                pid,
                                args,
                                Some(ObjectRef::Class(inst)),
                                host,
                            )?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn maybe_terminate_class(&mut self, old_val: Variant, host: &mut dyn RuntimeHost) {
        if let Variant::Object(Some(ObjectRef::Class(inst))) = old_val
            && Rc::strong_count(&inst) == 1
        {
            let inst_id = inst.borrow().instance_id;
            let cls_name = inst.borrow().class_name.clone();
            self.event_subscriptions.retain(|sub| {
                !matches!(sub.source, EventSourceKey::ClassInstance(id) if id == inst_id)
                    && !matches!(sub.sink, EventSinkRef::Class(_, id) if id == inst_id)
            });
            if let Some(pid) = self.find_class_proc(&cls_name, "Class_Terminate", ProcKind::Sub) {
                let _ = self.run_proc(pid, Vec::new(), Some(ObjectRef::Class(inst)), host);
            }
        }
    }

    fn is_withevents_field(&self, me: Option<&ObjectRef>, var_name: &str) -> bool {
        match me {
            Some(ObjectRef::Form(fname)) => self
                .bundle
                .forms
                .iter()
                .find(|cf| cf.form.name.eq_ignore_ascii_case(fname))
                .is_some_and(|cf| {
                    cf.fields
                        .iter()
                        .any(|v| v.with_events && v.name.eq_ignore_ascii_case(var_name))
                }),
            Some(ObjectRef::Class(inst)) => {
                let cname = inst.borrow().class_name.clone();
                self.bundle
                    .classes
                    .iter()
                    .find(|cc| cc.name.eq_ignore_ascii_case(&cname))
                    .is_some_and(|cc| {
                        cc.fields
                            .iter()
                            .any(|v| v.with_events && v.name.eq_ignore_ascii_case(var_name))
                    })
            }
            _ => false,
        }
    }

    fn update_withevents_binding(
        &mut self,
        me: Option<&ObjectRef>,
        var_name: &str,
        new_val: &Variant,
    ) {
        let Some(sink_ref) = (match me {
            Some(ObjectRef::Form(fname)) => Some(EventSinkRef::Form(fname.clone())),
            Some(ObjectRef::Class(inst)) => {
                let id = inst.borrow().instance_id;
                Some(EventSinkRef::Class(Rc::downgrade(inst), id))
            }
            _ => None,
        }) else {
            return;
        };
        if !self.is_withevents_field(me, var_name) {
            return;
        }
        self.event_subscriptions.retain(|sub| {
            !(sub.sink.same_sink_identity(&sink_ref)
                && sub.var_name.eq_ignore_ascii_case(var_name))
        });
        let source_key = match new_val {
            Variant::Object(Some(ObjectRef::Class(src))) => {
                Some(EventSourceKey::ClassInstance(src.borrow().instance_id))
            }
            Variant::Object(Some(ObjectRef::Form(fname))) => {
                Some(EventSourceKey::Form(fname.clone()))
            }
            _ => None,
        };
        if let Some(source) = source_key {
            self.event_subscriptions.push(EventSubscription {
                source,
                sink: sink_ref,
                var_name: var_name.to_string(),
            });
        }
    }

    fn find_form_proc(&self, form_name: &str, proc_name: &str) -> Option<usize> {
        self.bundle
            .procs
            .iter()
            .find(|p| {
                matches!(&p.owner, ProcOwner::Form(f) if f.eq_ignore_ascii_case(form_name))
                    && p.name.eq_ignore_ascii_case(proc_name)
            })
            .map(|p| p.id)
    }

    fn find_class_proc(&self, class_name: &str, proc_name: &str, kind: ProcKind) -> Option<usize> {
        self.bundle
            .procs
            .iter()
            .find(|p| {
                matches!(&p.owner, ProcOwner::Class(c) if c.eq_ignore_ascii_case(class_name))
                    && p.name.eq_ignore_ascii_case(proc_name)
                    && p.kind == kind
            })
            .map(|p| p.id)
    }

    fn find_callable_proc(&self, caller_owner: &ProcOwner, name: &str) -> Option<usize> {
        // 1. Same owner (Sub/Function/PropertyGet)
        if let Some(p) = self.bundle.procs.iter().find(|p| {
            &p.owner == caller_owner
                && p.name.eq_ignore_ascii_case(name)
                && matches!(p.kind, ProcKind::Sub | ProcKind::Function | ProcKind::PropertyGet)
        }) {
            return Some(p.id);
        }
        // 2. Public procedures in any standard module
        self.bundle
            .procs
            .iter()
            .find(|p| {
                matches!(p.owner, ProcOwner::Module(_))
                    && p.is_public
                    && p.name.eq_ignore_ascii_case(name)
            })
            .map(|p| p.id)
    }

    pub fn run_proc(
        &mut self,
        proc_id: usize,
        args: Vec<Variant>,
        me_obj: Option<ObjectRef>,
        host: &mut dyn RuntimeHost,
    ) -> Result<Variant, RuntimeError> {
        let proc_def = self.bundle.procs[proc_id].clone();
        let mut owned = args;
        self.execute_compiled_proc(&proc_def, &mut owned, me_obj, host)
    }

    pub fn run_proc_with_byref_out(
        &mut self,
        proc_id: usize,
        args: &mut [Variant],
        me_obj: Option<ObjectRef>,
        host: &mut dyn RuntimeHost,
    ) -> Result<Variant, RuntimeError> {
        let proc_def = self.bundle.procs[proc_id].clone();
        self.execute_compiled_proc(&proc_def, args, me_obj, host)
    }

    fn execute_compiled_proc(
        &mut self,
        entry_proc: &CompiledProc,
        args: &mut [Variant],
        me_obj: Option<ObjectRef>,
        host: &mut dyn RuntimeHost,
    ) -> Result<Variant, RuntimeError> {
        let mut stack: Vec<Variant> = Vec::new();
        let mut frames: Vec<Frame> = vec![self.make_frame(entry_proc, args, me_obj, Vec::new())?];

        loop {
            if self.ended || frames.is_empty() {
                break;
            }
            let frame_idx = frames.len() - 1;
            let proc_id = frames[frame_idx].proc_id;
            let proc_def: &CompiledProc = if proc_id == entry_proc.id && entry_proc.name == "__Immediate" {
                entry_proc
            } else {
                &self.bundle.procs[proc_id]
            };

            if frames[frame_idx].pc >= proc_def.code.len() {
                let ret = if let Some(slot) = proc_def.return_slot {
                    frames[frame_idx].locals[slot].clone()
                } else {
                    Variant::Empty
                };
                let popped = frames.pop().unwrap();
                self.apply_byref_writebacks(&popped, frames.last_mut())?;
                if frames.is_empty() {
                    write_root_byref_args(entry_proc, &popped, args);
                    for v in popped.locals {
                        self.maybe_terminate_class(v, host);
                    }
                    return Ok(ret);
                }
                for v in popped.locals {
                    self.maybe_terminate_class(v, host);
                }
                stack.push(ret);
                continue;
            }

            let pc = frames[frame_idx].pc;
            let op = proc_def.code[pc].clone();
            let line = proc_def.lines.get(pc).copied().unwrap_or(1);
            let proc_owner = proc_def.owner.clone();
            let proc_name = proc_def.name.clone();
            let file_name = proc_def.file_name.clone();
            let return_slot = proc_def.return_slot;
            frames[frame_idx].pc += 1;

            let step_res: Result<Option<Frame>, RuntimeError> = (|| {
                match op {
                    Op::StmtBoundary { line: sline, next_stmt_pc } => {
                        if host.should_abort() {
                            self.ended = true;
                            host.on_end();
                            return Ok(None);
                        }
                        let f = &mut frames[frame_idx];
                        if !f.in_error_handler {
                            f.last_err_stmt_pc = pc;
                            f.last_err_next_pc = next_stmt_pc;
                            f.last_err_stack_len = stack.len();
                        }
                        let _ = sline;
                    }
                    Op::PushConst(cv) => {
                        stack.push(Variant::from_const(&cv));
                    }
                    Op::Pop => {
                        let _ = stack.pop();
                    }
                    Op::Dup => {
                        let v = stack.last().cloned().unwrap_or(Variant::Empty);
                        stack.push(v);
                    }
                    Op::LoadLocal(slot) => {
                        stack.push(frames[frame_idx].locals[slot].clone());
                    }
                    Op::StoreLocal { slot, is_set } => {
                        let raw = stack.pop().unwrap_or(Variant::Empty);
                        let val = if !is_set {
                            self.coerce_default_assign(raw)
                        } else {
                            raw
                        };
                        let old = std::mem::replace(&mut frames[frame_idx].locals[slot], val);
                        self.maybe_terminate_class(old, host);
                    }
                    Op::LoadStatic(slot) => {
                        stack.push(self.statics[slot].clone());
                    }
                    Op::StoreStatic { slot, is_set } => {
                        let raw = stack.pop().unwrap_or(Variant::Empty);
                        let val = if !is_set {
                            self.coerce_default_assign(raw)
                        } else {
                            raw
                        };
                        let old = std::mem::replace(&mut self.statics[slot], val);
                        self.maybe_terminate_class(old, host);
                    }
                    Op::LoadGlobal(name) => {
                        let val = self.read_global_or_member(&name, frames[frame_idx].me_obj.as_ref())?;
                        stack.push(val);
                    }
                    Op::StoreGlobal { name, is_set } => {
                        let raw = stack.pop().unwrap_or(Variant::Empty);
                        let val = if !is_set {
                            self.coerce_default_assign(raw)
                        } else {
                            raw
                        };
                        if let Some(old) = self.write_global_or_member(
                            &name,
                            val,
                            frames[frame_idx].me_obj.as_ref(),
                        )? {
                            self.maybe_terminate_class(old, host);
                        }
                    }
                    Op::LoadMe => {
                        stack.push(Variant::Object(frames[frame_idx].me_obj.clone()));
                    }
                    Op::PushWith => {
                        let val = stack.pop().unwrap_or(Variant::Empty);
                        frames[frame_idx].with_stack.push(val);
                    }
                    Op::PopWith => {
                        frames[frame_idx].with_stack.pop();
                    }
                    Op::LoadWith => {
                        let val = frames[frame_idx]
                            .with_stack
                            .last()
                            .cloned()
                            .ok_or_else(RuntimeError::object_not_set)?;
                        stack.push(val);
                    }
                    Op::LoadMember { member } => {
                        let obj = stack.pop().unwrap_or(Variant::Empty);
                        let res = self.get_member(obj, &member, &mut [], host)?;
                        stack.push(res);
                    }
                    Op::StoreMember { member, is_set } => {
                        let raw = stack.pop().unwrap_or(Variant::Empty);
                        let val = if !is_set {
                            self.coerce_default_assign(raw)
                        } else {
                            raw
                        };
                        let obj = stack.pop().unwrap_or(Variant::Empty);
                        self.set_member(obj, &member, Vec::new(), val, host)?;
                    }
                    Op::NewObject(ty_name) => {
                        let v = self.instantiate_type(&ty_name, host)?;
                        stack.push(v);
                    }
                    Op::TypeOfIs(ty_name) => {
                        let v = stack.pop().unwrap_or(Variant::Empty);
                        let matches = match v {
                            Variant::Object(Some(ObjectRef::Control { form_name, control_name, index })) => {
                                self.form(&form_name)
                                    .and_then(|f| f.find_control_idx(&control_name, index).map(|i| &f.controls[i]))
                                    .is_some_and(|c| {
                                        c.control_type.eq_ignore_ascii_case(&ty_name)
                                            || c.control_type
                                                .split('.')
                                                .next_back()
                                                .is_some_and(|s| s.eq_ignore_ascii_case(&ty_name))
                                    })
                            }
                            Variant::Object(Some(ObjectRef::Class(c))) => {
                                c.borrow().class_name.eq_ignore_ascii_case(&ty_name)
                            }
                            Variant::Object(Some(ObjectRef::Form(_))) => {
                                ty_name.eq_ignore_ascii_case("Form")
                            }
                            _ => false,
                        };
                        stack.push(Variant::Bool(matches));
                    }
                    Op::InitVar {
                        slot,
                        is_static,
                        ty,
                        is_new,
                        ..
                    } => {
                        let v = if is_new {
                            if let VarTypeSpec::Named(ref nm) = ty {
                                self.instantiate_type(nm, host)?
                            } else {
                                default_for_type(&ty)
                            }
                        } else {
                            default_for_type(&ty)
                        };
                        if is_static {
                            if matches!(self.statics[slot], Variant::Empty) {
                                self.statics[slot] = v;
                            }
                        } else {
                            frames[frame_idx].locals[slot] = v;
                        }
                    }
                    Op::AllocArray {
                        slot,
                        is_static,
                        is_global,
                        global_name,
                        preserve,
                        dims,
                        ty,
                        option_base,
                    } => {
                        let mut bounds = Vec::with_capacity(dims.len());
                        let mut raw_vals = Vec::with_capacity(dims.len());
                        for d in dims.iter().rev() {
                            let upper = stack.pop().unwrap_or(Variant::Long(0)).to_i64()?;
                            let lower = if d.has_lower {
                                stack.pop().unwrap_or(Variant::Long(0)).to_i64()?
                            } else {
                                option_base
                            };
                            raw_vals.push(ArrayBounds { lower, upper });
                        }
                        raw_vals.reverse();
                        bounds.extend(raw_vals);

                        let existing = if is_global {
                            global_name
                                .as_ref()
                                .and_then(|n| self.globals.get(&n.to_ascii_lowercase()))
                                .cloned()
                        } else if is_static {
                            Some(self.statics[slot].clone())
                        } else {
                            Some(frames[frame_idx].locals[slot].clone())
                        };

                        let new_arr = if preserve {
                            if let Some(Variant::Array(arr)) = existing {
                                arr.borrow_mut().redim_preserve(bounds)?;
                                Variant::Array(arr)
                            } else {
                                Variant::Array(shared(VbArray::new(bounds, ty)))
                            }
                        } else {
                            Variant::Array(shared(VbArray::new(bounds, ty)))
                        };

                        if is_global {
                            if let Some(n) = global_name {
                                self.globals.insert(n.to_ascii_lowercase(), new_arr);
                            }
                        } else if is_static {
                            self.statics[slot] = new_arr;
                        } else {
                            frames[frame_idx].locals[slot] = new_arr;
                        }
                    }
                    Op::EraseVar { slot, global_name } => {
                        if let Some(s) = slot {
                            frames[frame_idx].locals[s] = Variant::Empty;
                        } else if let Some(n) = global_name {
                            self.globals.insert(n.to_ascii_lowercase(), Variant::Empty);
                        }
                    }
                    Op::Unary(uop) => {
                        let raw = stack.pop().unwrap_or(Variant::Empty);
                        let v = self.coerce_value_context(raw);
                        let r = match uop {
                            UnaryOp::Pos => Variant::Double(v.to_double()?),
                            UnaryOp::Neg => match v {
                                Variant::Integer(n) => Variant::Integer(n.wrapping_neg()),
                                Variant::Long(n) => Variant::Long(n.wrapping_neg()),
                                other => Variant::Double(-other.to_double()?),
                            },
                            UnaryOp::Not => {
                                if matches!(v, Variant::Bool(_)) {
                                    Variant::Bool(!v.to_bool()?)
                                } else {
                                    Variant::Long(!v.to_long()?)
                                }
                            }
                        };
                        stack.push(r);
                    }
                    Op::Binary { op, compare_mode } => {
                        let raw_rhs = stack.pop().unwrap_or(Variant::Empty);
                        let raw_lhs = stack.pop().unwrap_or(Variant::Empty);
                        let (lhs, rhs) = if matches!(op, BinOp::Is) {
                            (raw_lhs, raw_rhs)
                        } else {
                            (
                                self.coerce_value_context(raw_lhs),
                                self.coerce_value_context(raw_rhs),
                            )
                        };
                        stack.push(eval_binary(op, lhs, rhs, compare_mode)?);
                    }
                    Op::CaseRangeTest { compare_mode } => {
                        let hi = self.coerce_value_context(stack.pop().unwrap_or(Variant::Empty));
                        let lo = self.coerce_value_context(stack.pop().unwrap_or(Variant::Empty));
                        let scr = self.coerce_value_context(stack.pop().unwrap_or(Variant::Empty));
                        let ge_lo = compare_variants(&scr, &lo, compare_mode)?
                            != std::cmp::Ordering::Less;
                        let le_hi = compare_variants(&scr, &hi, compare_mode)?
                            != std::cmp::Ordering::Greater;
                        stack.push(Variant::Bool(ge_lo && le_hi));
                    }
                    Op::Jump(target) => {
                        frames[frame_idx].pc = target;
                    }
                    Op::JumpIfFalse(target) => {
                        let cond = stack.pop().unwrap_or(Variant::Bool(false)).to_bool()?;
                        if !cond {
                            frames[frame_idx].pc = target;
                        }
                    }
                    Op::JumpIfTrue(target) => {
                        let cond = stack.pop().unwrap_or(Variant::Bool(false)).to_bool()?;
                        if cond {
                            frames[frame_idx].pc = target;
                        }
                    }
                    Op::GoSub(target) => {
                        let ret_pc = frames[frame_idx].pc;
                        frames[frame_idx].gosub_stack.push(ret_pc);
                        frames[frame_idx].pc = target;
                    }
                    Op::ReturnFromGoSub => {
                        let ret_pc = frames[frame_idx]
                            .gosub_stack
                            .pop()
                            .ok_or_else(|| RuntimeError::new(3, "Return without GoSub"))?;
                        frames[frame_idx].pc = ret_pc;
                    }
                    Op::SetErrorHandler(target) => {
                        frames[frame_idx].error_handler = target;
                    }
                    Op::ResumeRetry => {
                        let f = &mut frames[frame_idx];
                        f.in_error_handler = false;
                        self.err.clear();
                        f.pc = f.last_err_stmt_pc;
                    }
                    Op::ResumeNextStmt => {
                        let f = &mut frames[frame_idx];
                        f.in_error_handler = false;
                        self.err.clear();
                        f.pc = f.last_err_next_pc;
                    }
                    Op::ResumePc(target) => {
                        let f = &mut frames[frame_idx];
                        f.in_error_handler = false;
                        self.err.clear();
                        f.pc = target;
                    }
                    Op::CallNamed {
                        name,
                        arg_count,
                        arg_names: _,
                        byref_targets,
                    } => {
                        let mut args = Vec::with_capacity(arg_count);
                        for _ in 0..arg_count {
                            args.push(stack.pop().unwrap_or(Variant::Empty));
                        }
                        args.reverse();

                        // 1. Check if `name` is an Array, Collection, or ControlArray in scope
                        if let Some(target_var) =
                            self.try_read_indexable_named(&name, frames[frame_idx].me_obj.as_ref())
                        {
                            let val = self.index_variant(target_var, &args)?;
                            stack.push(val);
                            return Ok(None);
                        }

                        // 2. Check user procedure in current module/form/class or public module
                        if let Some(target_pid) = self.find_callable_proc(&proc_owner, &name) {
                            let target_proc = self.bundle.procs[target_pid].clone();
                            let mut writebacks = Vec::new();
                            for (i, param) in target_proc.params.iter().enumerate() {
                                if param.by_ref
                                    && let Some(tgt) = byref_targets.get(i)
                                    && !matches!(tgt, ByRefTarget::None)
                                {
                                    writebacks.push((param.slot, tgt.clone()));
                                }
                            }
                            let child_me = match &target_proc.owner {
                                ProcOwner::Form(f) => Some(ObjectRef::Form(f.clone())),
                                _ => frames[frame_idx].me_obj.clone(),
                            };
                            let new_frame = self.make_frame(&target_proc, &args, child_me, writebacks)?;
                            return Ok(Some(new_frame));
                        }

                        // 3. Built-in stdlib
                        let coerced_args: Vec<Variant> = args
                            .into_iter()
                            .map(|a| self.coerce_value_context(a))
                            .collect();
                        let mut ctx = VmStdlibCtx { vm: self, host };
                        if let Some(res) = call_builtin(&name, &coerced_args, &mut ctx)? {
                            stack.push(res);
                        } else {
                            return Err(RuntimeError::new(
                                424,
                                format!("Unknown procedure or function `{name}`"),
                            ));
                        }
                    }
                    Op::IndexLocal { slot, arg_count } => {
                        let mut args = Vec::with_capacity(arg_count);
                        for _ in 0..arg_count {
                            args.push(stack.pop().unwrap_or(Variant::Empty));
                        }
                        args.reverse();
                        let target = frames[frame_idx].locals[slot].clone();
                        let val = self.index_variant(target, &args)?;
                        stack.push(val);
                    }
                    Op::IndexStatic { slot, arg_count } => {
                        let mut args = Vec::with_capacity(arg_count);
                        for _ in 0..arg_count {
                            args.push(stack.pop().unwrap_or(Variant::Empty));
                        }
                        args.reverse();
                        let target = self.statics[slot].clone();
                        let val = self.index_variant(target, &args)?;
                        stack.push(val);
                    }
                    Op::CallMember {
                        member,
                        arg_count,
                        arg_names: _,
                        byref_targets,
                    } => {
                        let mut args = Vec::with_capacity(arg_count);
                        for _ in 0..arg_count {
                            args.push(stack.pop().unwrap_or(Variant::Empty));
                        }
                        args.reverse();
                        let obj = stack.pop().unwrap_or(Variant::Empty);
                        let res = self.get_member(obj, &member, &mut args, host)?;
                        for (i, tgt) in byref_targets.iter().enumerate() {
                            if !matches!(tgt, ByRefTarget::None)
                                && let Some(val) = args.get(i).cloned()
                            {
                                self.write_byref_target(tgt, val, Some(&mut frames[frame_idx]))?;
                            }
                        }
                        stack.push(res);
                    }
                    Op::AssignIndexedLocal {
                        slot,
                        arg_count,
                        is_set: _,
                    } => {
                        let val = stack.pop().unwrap_or(Variant::Empty);
                        let mut indices = Vec::with_capacity(arg_count);
                        for _ in 0..arg_count {
                            indices.push(stack.pop().unwrap_or(Variant::Empty));
                        }
                        indices.reverse();
                        let target = frames[frame_idx].locals[slot].clone();
                        self.assign_indexed_variant(target, &indices, val)?;
                    }
                    Op::AssignIndexedStatic {
                        slot,
                        arg_count,
                        is_set: _,
                    } => {
                        let val = stack.pop().unwrap_or(Variant::Empty);
                        let mut indices = Vec::with_capacity(arg_count);
                        for _ in 0..arg_count {
                            indices.push(stack.pop().unwrap_or(Variant::Empty));
                        }
                        indices.reverse();
                        let target = self.statics[slot].clone();
                        self.assign_indexed_variant(target, &indices, val)?;
                    }
                    Op::AssignIndexedGlobal {
                        name,
                        arg_count,
                        is_set: _,
                    } => {
                        let val = stack.pop().unwrap_or(Variant::Empty);
                        let mut indices = Vec::with_capacity(arg_count);
                        for _ in 0..arg_count {
                            indices.push(stack.pop().unwrap_or(Variant::Empty));
                        }
                        indices.reverse();
                        let target = self.read_global_or_member(&name, frames[frame_idx].me_obj.as_ref())?;
                        self.assign_indexed_variant(target, &indices, val)?;
                    }
                    Op::AssignIndexedMember {
                        member,
                        arg_count,
                        is_set: _,
                    } => {
                        let val = stack.pop().unwrap_or(Variant::Empty);
                        let mut indices = Vec::with_capacity(arg_count);
                        for _ in 0..arg_count {
                            indices.push(stack.pop().unwrap_or(Variant::Empty));
                        }
                        indices.reverse();
                        let obj = stack.pop().unwrap_or(Variant::Empty);
                        self.set_member(obj, &member, indices, val, host)?;
                    }
                    Op::ForStepCheck {
                        var_slot,
                        global_name,
                        end_slot,
                        step_slot,
                        exit_pc,
                    } => {
                        let cur = if let Some(s) = var_slot {
                            frames[frame_idx].locals[s].to_double()?
                        } else if let Some(ref gn) = global_name {
                            self.read_global_or_member(gn, frames[frame_idx].me_obj.as_ref())?
                                .to_double()?
                        } else {
                            0.0
                        };
                        let end_v = frames[frame_idx].locals[end_slot].to_double()?;
                        let step_v = frames[frame_idx].locals[step_slot].to_double()?;
                        let keep_going = if step_v >= 0.0 {
                            cur <= end_v + 1e-12
                        } else {
                            cur >= end_v - 1e-12
                        };
                        if !keep_going {
                            frames[frame_idx].pc = exit_pc;
                        }
                    }
                    Op::ForAdvance {
                        var_slot,
                        global_name,
                        step_slot,
                        check_pc,
                    } => {
                        let step_v = frames[frame_idx].locals[step_slot].clone();
                        if let Some(s) = var_slot {
                            let cur = frames[frame_idx].locals[s].clone();
                            let next = eval_binary(BinOp::Add, cur, step_v, CompareMode::Binary)?;
                            frames[frame_idx].locals[s] = next;
                        } else if let Some(ref gn) = global_name {
                            let cur = self.read_global_or_member(gn, frames[frame_idx].me_obj.as_ref())?;
                            let next = eval_binary(BinOp::Add, cur, step_v, CompareMode::Binary)?;
                            self.write_global_or_member(gn, next, frames[frame_idx].me_obj.as_ref())?;
                        }
                        frames[frame_idx].pc = check_pc;
                    }
                    Op::ForEachInit {
                        elem_slot,
                        iter_slot,
                        end_pc,
                    } => {
                        let iterable = frames[frame_idx].locals[iter_slot].clone();
                        let items = self.collect_iterable(iterable)?;
                        if items.is_empty() {
                            frames[frame_idx].pc = end_pc;
                        } else {
                            frames[frame_idx].locals[elem_slot] = items[0].clone();
                            let arr = VbArray {
                                bounds: vec![
                                    ArrayBounds { lower: 0, upper: items.len() as i64 },
                                ],
                                data: std::iter::once(Variant::Long(2)).chain(items).collect(),
                                elem_type: VarTypeSpec::Variant,
                            };
                            frames[frame_idx].locals[iter_slot] = Variant::Array(shared(arr));
                        }
                    }
                    Op::ForEachStep {
                        elem_slot,
                        iter_slot,
                        body_pc,
                        end_pc,
                    } => {
                        let state = frames[frame_idx].locals[iter_slot].clone();
                        let Variant::Array(arr) = state else {
                            frames[frame_idx].pc = end_pc;
                            return Ok(None);
                        };
                        let mut borrowed = arr.borrow_mut();
                        let idx = borrowed.data[0].to_long()? as usize;
                        if idx < borrowed.data.len() {
                            let next_val = borrowed.data[idx].clone();
                            borrowed.data[0] = Variant::Long((idx + 1) as i32);
                            drop(borrowed);
                            frames[frame_idx].locals[elem_slot] = next_val;
                            frames[frame_idx].pc = body_pc;
                        } else {
                            frames[frame_idx].pc = end_pc;
                        }
                    }
                    Op::LoadForm => {
                        let target = stack.pop().unwrap_or(Variant::Empty);
                        if let Variant::Object(Some(ObjectRef::Form(fname))) = target {
                            self.load_form(&fname, host)?;
                        }
                    }
                    Op::UnloadForm => {
                        let target = stack.pop().unwrap_or(Variant::Empty);
                        if let Variant::Object(Some(ObjectRef::Form(fname))) = target {
                            self.unload_form(&fname, host)?;
                        } else if let Variant::Object(Some(ObjectRef::Control {
                            form_name,
                            control_name,
                            index: Some(idx),
                        })) = target
                            && let Some(f) = self.form_mut(&form_name)
                        {
                            f.controls.retain(|c| {
                                !(c.name.eq_ignore_ascii_case(&control_name)
                                    && c.index == Some(idx)
                                    && c.loaded_dynamically)
                            });
                        }
                    }
                    Op::RaiseEvent {
                        name,
                        arg_count,
                        byref_targets,
                    } => {
                        let mut ev_args = Vec::with_capacity(arg_count);
                        for _ in 0..arg_count {
                            ev_args.push(stack.pop().unwrap_or(Variant::Empty));
                        }
                        ev_args.reverse();
                        let source = match frames[frame_idx].me_obj.as_ref() {
                            Some(ObjectRef::Class(inst)) => {
                                Some(EventSourceKey::ClassInstance(inst.borrow().instance_id))
                            }
                            Some(ObjectRef::Form(fname)) => {
                                Some(EventSourceKey::Form(fname.clone()))
                            }
                            _ => None,
                        };
                        if let Some(src) = source {
                            self.raise_event(&src, &name, &mut ev_args, host)?;
                            for (i, tgt) in byref_targets.iter().enumerate() {
                                if !matches!(tgt, ByRefTarget::None)
                                    && let Some(val) = ev_args.get(i).cloned()
                                {
                                    self.write_byref_target(
                                        tgt,
                                        val,
                                        Some(&mut frames[frame_idx]),
                                    )?;
                                }
                            }
                        }
                    }
                    Op::EndProgram => {
                        self.ended = true;
                        host.on_end();
                    }
                    Op::ReturnProc => {
                        frames[frame_idx].pc = usize::MAX;
                    }
                    Op::FileOpen { mode } => {
                        let fnum = stack.pop().unwrap_or(Variant::Long(1)).to_i64()?;
                        let path = stack.pop().unwrap_or(Variant::Empty).to_vb_string();
                        self.file_open(&path, mode, fnum)?;
                    }
                    Op::FileClose { count } => {
                        if count == 0 {
                            self.files.clear();
                        } else {
                            for _ in 0..count {
                                let n = stack.pop().unwrap_or(Variant::Long(1)).to_i64()?;
                                self.files.remove(&n);
                            }
                        }
                    }
                    Op::FilePrint {
                        count,
                        trailing_semicolon,
                    } => {
                        let mut vals = Vec::with_capacity(count);
                        for _ in 0..count {
                            vals.push(stack.pop().unwrap_or(Variant::Empty));
                        }
                        vals.reverse();
                        let fnum = stack.pop().unwrap_or(Variant::Long(1)).to_i64()?;
                        self.file_print(fnum, &vals, trailing_semicolon)?;
                    }
                    Op::FileWrite { count } => {
                        let mut vals = Vec::with_capacity(count);
                        for _ in 0..count {
                            vals.push(stack.pop().unwrap_or(Variant::Empty));
                        }
                        vals.reverse();
                        let fnum = stack.pop().unwrap_or(Variant::Long(1)).to_i64()?;
                        self.file_write(fnum, &vals)?;
                    }
                    Op::FileLineInput { target } => {
                        let fnum = stack.pop().unwrap_or(Variant::Long(1)).to_i64()?;
                        let line_text = self.file_line_input(fnum)?;
                        self.write_byref_target(
                            &target,
                            Variant::String(line_text),
                            Some(&mut frames[frame_idx]),
                        )?;
                    }
                    Op::FileInput { targets } => {
                        let fnum = stack.pop().unwrap_or(Variant::Long(1)).to_i64()?;
                        for tgt in targets {
                            let val = self.file_input_value(fnum)?;
                            self.write_byref_target(&tgt, val, Some(&mut frames[frame_idx]))?;
                        }
                    }
                }
                Ok(None)
            })();

            match step_res {
                Ok(Some(child_frame)) => {
                    frames.push(child_frame);
                }
                Ok(None) => {
                    if let Some(popped) = frames.pop_if(|top| top.pc == usize::MAX) {
                        let ret = if let Some(slot) = return_slot {
                            popped.locals[slot].clone()
                        } else {
                            Variant::Empty
                        };
                        self.apply_byref_writebacks(&popped, frames.last_mut())?;
                        if frames.is_empty() {
                            write_root_byref_args(entry_proc, &popped, args);
                            for v in popped.locals {
                                self.maybe_terminate_class(v, host);
                            }
                            return Ok(ret);
                        }
                        for v in popped.locals {
                            self.maybe_terminate_class(v, host);
                        }
                        stack.push(ret);
                    }
                }
                Err(raw_err) => {
                    let err = raw_err.with_loc(format!("{file_name}:{proc_name}"), line);
                    self.err = ErrState {
                        number: err.number,
                        description: err.description.clone(),
                        source: err.source_name.clone(),
                        erl: err.line,
                    };
                    let handler = frames[frame_idx].error_handler.clone();
                    let in_handler = frames[frame_idx].in_error_handler;
                    match handler {
                        ErrorHandlerTarget::ResumeNext if !in_handler => {
                            stack.truncate(frames[frame_idx].last_err_stack_len);
                            let next_pc = frames[frame_idx].last_err_next_pc;
                            frames[frame_idx].pc = next_pc;
                        }
                        ErrorHandlerTarget::Pc(target_pc) if !in_handler => {
                            stack.truncate(frames[frame_idx].last_err_stack_len);
                            frames[frame_idx].in_error_handler = true;
                            frames[frame_idx].pc = target_pc;
                        }
                        _ => {
                            // Propagate to caller frame if it has an error handler!
                            let mut handled = false;
                            frames.pop();
                            while let Some(caller) = frames.last_mut() {
                                if !caller.in_error_handler {
                                    match caller.error_handler {
                                        ErrorHandlerTarget::ResumeNext => {
                                            stack.truncate(caller.last_err_stack_len);
                                            caller.pc = caller.last_err_next_pc;
                                            handled = true;
                                            break;
                                        }
                                        ErrorHandlerTarget::Pc(target_pc) => {
                                            stack.truncate(caller.last_err_stack_len);
                                            caller.in_error_handler = true;
                                            caller.pc = target_pc;
                                            handled = true;
                                            break;
                                        }
                                        ErrorHandlerTarget::Zero => {}
                                    }
                                }
                                frames.pop();
                            }
                            if !handled {
                                self.last_runtime_error = Some(err.clone());
                                return Err(err);
                            }
                        }
                    }
                }
            }
        }

        Ok(Variant::Empty)
    }

    fn make_frame(
        &self,
        proc_def: &CompiledProc,
        args: &[Variant],
        me_obj: Option<ObjectRef>,
        byref_writebacks: Vec<(usize, ByRefTarget)>,
    ) -> Result<Frame, RuntimeError> {
        let mut locals = vec![Variant::Empty; proc_def.local_count];
        for (slot, ty, _) in &proc_def.local_inits {
            locals[*slot] = default_for_type(ty);
        }
        for (i, p) in proc_def.params.iter().enumerate() {
            let arg_val = args.get(i).cloned().unwrap_or(Variant::Missing);
            let final_val = if matches!(arg_val, Variant::Missing) {
                if let Some(ref dc) = p.default_const {
                    Variant::from_const(dc)
                } else {
                    Variant::Missing
                }
            } else {
                coerce_to_type(arg_val, &p.ty)?
            };
            locals[p.slot] = final_val;
        }
        Ok(Frame {
            proc_id: proc_def.id,
            pc: 0,
            locals,
            gosub_stack: Vec::new(),
            with_stack: Vec::new(),
            error_handler: ErrorHandlerTarget::Zero,
            last_err_stmt_pc: 0,
            last_err_next_pc: 0,
            last_err_stack_len: 0,
            in_error_handler: false,
            me_obj,
            byref_writebacks,
        })
    }

    fn apply_byref_writebacks(
        &mut self,
        callee: &Frame,
        caller: Option<&mut Frame>,
    ) -> Result<(), RuntimeError> {
        let Some(caller_frame) = caller else {
            return Ok(());
        };
        for (callee_slot, target) in &callee.byref_writebacks {
            let val = callee.locals[*callee_slot].clone();
            self.write_byref_target(target, val, Some(caller_frame))?;
        }
        Ok(())
    }

    fn write_byref_target(
        &mut self,
        target: &ByRefTarget,
        val: Variant,
        frame: Option<&mut Frame>,
    ) -> Result<(), RuntimeError> {
        match target {
            ByRefTarget::None => {}
            ByRefTarget::Local(slot) => {
                if let Some(f) = frame {
                    f.locals[*slot] = val;
                }
            }
            ByRefTarget::Static(slot) => {
                self.statics[*slot] = val;
            }
            ByRefTarget::Global(name) => {
                self.globals.insert(name.to_ascii_lowercase(), val);
            }
            ByRefTarget::FormField(name) => {
                if let Some(f) = frame {
                    let me = f.me_obj.clone();
                    self.write_global_or_member(name, val, me.as_ref())?;
                }
            }
        }
        Ok(())
    }

    fn read_global_or_member(
        &self,
        name: &str,
        me: Option<&ObjectRef>,
    ) -> Result<Variant, RuntimeError> {
        let low = name.to_ascii_lowercase();
        match low.as_str() {
            "err" => return Ok(Variant::Object(Some(ObjectRef::ErrObj))),
            "debug" => return Ok(Variant::Object(Some(ObjectRef::DebugObj))),
            "app" => return Ok(Variant::Object(Some(ObjectRef::AppObj))),
            "screen" => return Ok(Variant::Object(Some(ObjectRef::ScreenObj))),
            "clipboard" => return Ok(Variant::Object(Some(ObjectRef::ClipboardObj))),
            "console" => return Ok(Variant::Object(Some(ObjectRef::ConsoleObj))),
            _ => {}
        }

        if let Some(ObjectRef::Form(fname)) = me
            && let Some(form) = self.form(fname)
        {
            if let Some(v) = form.fields.get(&low) {
                return Ok(v.clone());
            }
            if form.is_control_array(name) {
                return Ok(Variant::Object(Some(ObjectRef::ControlArray {
                    form_name: form.name.clone(),
                    control_name: name.to_string(),
                })));
            }
            if let Some(idx) = form.find_control_idx(name, None) {
                let c = &form.controls[idx];
                return Ok(Variant::Object(Some(ObjectRef::Control {
                    form_name: form.name.clone(),
                    control_name: c.name.clone(),
                    index: c.index,
                })));
            }
        }

        if let Some(ObjectRef::Class(cls)) = me
            && let Some(v) = cls.borrow().fields.get(&low)
        {
            return Ok(v.clone());
        }

        if let Some(f) = self.form(name) {
            return Ok(Variant::Object(Some(ObjectRef::Form(f.name.clone()))));
        }

        if let Some(v) = self.globals.get(&low) {
            return Ok(v.clone());
        }
        if let Some(cm) = self
            .bundle
            .modules
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(name))
        {
            return Ok(Variant::Object(Some(ObjectRef::Module(cm.name.clone()))));
        }
        Ok(Variant::Empty)
    }

    fn write_global_or_member(
        &mut self,
        name: &str,
        val: Variant,
        me: Option<&ObjectRef>,
    ) -> Result<Option<Variant>, RuntimeError> {
        let low = name.to_ascii_lowercase();
        if let Some(ObjectRef::Form(fname)) = me {
            let has_field = self
                .form(fname)
                .is_some_and(|f| f.fields.contains_key(&low));
            if has_field {
                self.update_withevents_binding(me, name, &val);
                if let Some(form) = self.form_mut(fname) {
                    return Ok(form.fields.insert(low, val));
                }
            }
        }
        if let Some(ObjectRef::Class(cls)) = me {
            let has_field = cls.borrow().fields.contains_key(&low);
            if has_field {
                self.update_withevents_binding(me, name, &val);
                return Ok(cls.borrow_mut().fields.insert(low, val));
            }
        }
        Ok(self.globals.insert(low, val))
    }

    fn try_read_indexable_named(&self, name: &str, me: Option<&ObjectRef>) -> Option<Variant> {
        let low = name.to_ascii_lowercase();
        if let Some(ObjectRef::Form(fname)) = me
            && let Some(form) = self.form(fname)
        {
            if form.is_control_array(name) {
                return Some(Variant::Object(Some(ObjectRef::ControlArray {
                    form_name: form.name.clone(),
                    control_name: name.to_string(),
                })));
            }
            if let Some(Variant::Array(a)) = form.fields.get(&low) {
                return Some(Variant::Array(a.clone()));
            }
        }
        match self.globals.get(&low) {
            Some(v @ Variant::Array(_)) => Some(v.clone()),
            Some(v @ Variant::Object(Some(ObjectRef::Collection(_)))) => Some(v.clone()),
            _ => None,
        }
    }

    fn coerce_default_assign(&self, v: Variant) -> Variant {
        match v {
            Variant::Object(Some(
                ObjectRef::Control { .. }
                | ObjectRef::ControlSubItem {
                    kind: SubItemKind::DataField,
                    ..
                },
            )) => self.coerce_value_context(v),
            other => other,
        }
    }

    fn coerce_value_context(&self, v: Variant) -> Variant {
        match &v {
            Variant::Object(Some(ObjectRef::Control {
                form_name,
                control_name,
                index,
            })) => {
                if let Some(form) = self.form(form_name)
                    && let Some(cidx) = form.find_control_idx(control_name, *index)
                {
                    return form.controls[cidx].get_prop("__default__");
                }
            }
            Variant::Object(Some(ObjectRef::ControlSubItem {
                form_name,
                control_id,
                kind: SubItemKind::DataField,
                item_idx,
            })) => {
                let key = (form_name.to_ascii_lowercase(), *control_id);
                if let Some(ds) = self.data.sources.get(&key)
                    && let Ok(val) = ds.get_field(*item_idx)
                {
                    return val;
                }
            }
            _ => {}
        }
        v
    }

    fn index_variant(&self, target: Variant, args: &[Variant]) -> Result<Variant, RuntimeError> {
        match target {
            Variant::Array(arr) => {
                let mut indices = Vec::with_capacity(args.len());
                for a in args {
                    indices.push(a.to_i64()?);
                }
                arr.borrow().get(&indices)
            }
            Variant::Object(Some(ObjectRef::Collection(col))) => {
                let key = args
                    .first()
                    .ok_or_else(|| RuntimeError::invalid_proc_call("Collection index missing"))?;
                let c = col.borrow();
                let idx = c.resolve_index(key)?;
                Ok(c.items[idx].1.clone())
            }
            Variant::Object(Some(ObjectRef::ControlArray {
                form_name,
                control_name,
            })) => {
                let idx = args
                    .first()
                    .ok_or_else(|| RuntimeError::invalid_proc_call("Control array index missing"))?
                    .to_i64()?;
                let form = self
                    .form(&form_name)
                    .ok_or_else(RuntimeError::object_not_set)?;
                let cidx = form
                    .find_control_idx(&control_name, Some(idx))
                    .ok_or_else(RuntimeError::subscript_out_of_range)?;
                let c = &form.controls[cidx];
                Ok(Variant::Object(Some(ObjectRef::Control {
                    form_name: form.name.clone(),
                    control_name: c.name.clone(),
                    index: c.index,
                })))
            }
            Variant::Object(Some(ObjectRef::ControlSubCollection {
                form_name,
                control_id,
                kind,
            })) => {
                if kind == SubCollectionKind::RecordsetFields {
                    let ds_key = (form_name.to_ascii_lowercase(), control_id);
                    let ds = self
                        .data
                        .sources
                        .get(&ds_key)
                        .ok_or_else(RuntimeError::object_not_set)?;
                    let key = args
                        .first()
                        .ok_or_else(|| RuntimeError::invalid_proc_call("Fields index missing"))?;
                    let fidx = ds.field_index(key)?;
                    return Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name,
                        control_id,
                        kind: SubItemKind::DataField,
                        item_idx: fidx,
                    })));
                }
                let form = self.form(&form_name).ok_or_else(RuntimeError::object_not_set)?;
                let ctrl = form
                    .controls
                    .iter()
                    .find(|c| c.id == control_id)
                    .ok_or_else(RuntimeError::object_not_set)?;
                let key = args
                    .first()
                    .ok_or_else(|| RuntimeError::invalid_proc_call("Collection index missing"))?;
                resolve_subcollection_item(ctrl, &form_name, kind, key)
            }
            Variant::Object(Some(ObjectRef::ControlSubItem {
                form_name,
                control_id,
                kind: SubItemKind::DataRecordset,
                ..
            })) => {
                let ds_key = (form_name.to_ascii_lowercase(), control_id);
                let ds = self
                    .data
                    .sources
                    .get(&ds_key)
                    .ok_or_else(RuntimeError::object_not_set)?;
                let key = args
                    .first()
                    .ok_or_else(|| RuntimeError::invalid_proc_call("Recordset field index missing"))?;
                let fidx = ds.field_index(key)?;
                Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                    form_name,
                    control_id,
                    kind: SubItemKind::DataField,
                    item_idx: fidx,
                })))
            }
            _ => Err(RuntimeError::type_mismatch("Expression is not indexable")),
        }
    }

    fn assign_indexed_variant(
        &mut self,
        target: Variant,
        indices: &[Variant],
        val: Variant,
    ) -> Result<(), RuntimeError> {
        match target {
            Variant::Array(arr) => {
                let mut idxs = Vec::with_capacity(indices.len());
                for i in indices {
                    idxs.push(i.to_i64()?);
                }
                arr.borrow_mut().set(&idxs, val)
            }
            Variant::Object(Some(ObjectRef::ControlSubItem {
                form_name,
                control_id,
                kind: SubItemKind::DataRecordset,
                ..
            })) => {
                let key = indices
                    .first()
                    .ok_or_else(|| RuntimeError::invalid_proc_call("Recordset field key missing"))?;
                let clean = self.coerce_default_assign(val);
                let ds_key = (form_name.to_ascii_lowercase(), control_id);
                let ds = self
                    .data
                    .sources
                    .get_mut(&ds_key)
                    .ok_or_else(RuntimeError::object_not_set)?;
                let fidx = ds.field_index(key)?;
                ds.set_field(fidx, clean)
            }
            _ => Err(RuntimeError::type_mismatch("Target is not an array")),
        }
    }

    fn collect_iterable(&self, iterable: Variant) -> Result<Vec<Variant>, RuntimeError> {
        match iterable {
            Variant::Array(arr) => Ok(arr.borrow().data.clone()),
            Variant::Object(Some(ObjectRef::Collection(col))) => {
                Ok(col.borrow().items.iter().map(|(_, v)| v.clone()).collect())
            }
            Variant::Object(Some(ObjectRef::Form(fname))) => {
                let form = self.form(&fname).ok_or_else(RuntimeError::object_not_set)?;
                Ok(form
                    .controls
                    .iter()
                    .map(|c| {
                        Variant::Object(Some(ObjectRef::Control {
                            form_name: form.name.clone(),
                            control_name: c.name.clone(),
                            index: c.index,
                        }))
                    })
                    .collect())
            }
            _ => Err(RuntimeError::type_mismatch("For Each requires collection or array")),
        }
    }

    fn instantiate_type(
        &mut self,
        ty_name: &str,
        host: &mut dyn RuntimeHost,
    ) -> Result<Variant, RuntimeError> {
        if ty_name.eq_ignore_ascii_case("Collection") {
            return Ok(Variant::Object(Some(ObjectRef::Collection(shared(
                VbCollection::new(),
            )))));
        }
        if let Some(udt) = self
            .bundle
            .udts
            .iter()
            .find(|u| u.name.eq_ignore_ascii_case(ty_name))
        {
            let mut fields = HashMap::new();
            for f in &udt.fields {
                fields.insert(f.name.to_ascii_lowercase(), default_for_type(&f.ty));
            }
            return Ok(Variant::Udt(shared(VbUdt {
                type_name: udt.name.clone(),
                fields,
            })));
        }
        if let Some(cls) = self
            .bundle
            .classes
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(ty_name))
            .cloned()
        {
            let mut fields = HashMap::new();
            for f in &cls.fields {
                fields.insert(f.name.to_ascii_lowercase(), default_for_type(&f.ty));
            }
            let instance_id = self.next_instance_id;
            self.next_instance_id += 1;
            let inst = shared(VbClassInstance {
                instance_id,
                class_name: cls.name.clone(),
                fields,
            });
            let obj_ref = ObjectRef::Class(inst.clone());
            if let Some(pid) = self.find_class_proc(&cls.name, "Class_Initialize", ProcKind::Sub) {
                self.run_proc(pid, Vec::new(), Some(obj_ref.clone()), host)?;
            }
            return Ok(Variant::Object(Some(obj_ref)));
        }
        if let Some(f) = self.form(ty_name) {
            return Ok(Variant::Object(Some(ObjectRef::Form(f.name.clone()))));
        }
        Err(RuntimeError::new(
            429,
            format!("Cannot create object of type `{ty_name}`"),
        ))
    }

    fn get_member(
        &mut self,
        obj: Variant,
        member: &str,
        args: &mut [Variant],
        host: &mut dyn RuntimeHost,
    ) -> Result<Variant, RuntimeError> {
        if let Variant::Udt(udt) = obj {
            let key = member.to_ascii_lowercase();
            return Ok(udt
                .borrow()
                .fields
                .get(&key)
                .cloned()
                .unwrap_or(Variant::Empty));
        }

        let Variant::Object(Some(obj_ref)) = obj else {
            return Err(RuntimeError::object_required());
        };
        let low = member.to_ascii_lowercase();

        match obj_ref {
            ObjectRef::ErrObj => match low.as_str() {
                "number" => Ok(Variant::Long(self.err.number as i32)),
                "description" => Ok(Variant::String(self.err.description.clone())),
                "source" => Ok(Variant::String(self.err.source.clone())),
                "erl" => Ok(Variant::Long(self.err.erl as i32)),
                "clear" => {
                    self.err.clear();
                    Ok(Variant::Empty)
                }
                "raise" => {
                    let num = args
                        .first()
                        .and_then(|v| v.to_i64().ok())
                        .unwrap_or(5);
                    let src = args.get(1).map(Variant::to_vb_string).unwrap_or_default();
                    let desc = args
                        .get(2)
                        .map(Variant::to_vb_string)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("User error {num}"));
                    Err(RuntimeError::new(num, desc).with_loc(src, 0))
                }
                _ => Err(RuntimeError::invalid_proc_call(format!(
                    "Unknown Err member `{member}`"
                ))),
            },
            ObjectRef::DebugObj => {
                if low == "print" {
                    let text: Vec<String> = args.iter().map(Variant::to_vb_string).collect();
                    host.debug_print(&text.join(" "));
                    Ok(Variant::Empty)
                } else {
                    Ok(Variant::Empty)
                }
            }
            ObjectRef::AppObj => match low.as_str() {
                "title" => Ok(Variant::String(self.bundle.project_title.clone())),
                "exename" => Ok(Variant::String(self.bundle.project_name.clone())),
                "path" => Ok(Variant::String(
                    std::env::current_dir()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default(),
                )),
                "major" => Ok(Variant::Integer(1)),
                "minor" => Ok(Variant::Integer(0)),
                "revision" => Ok(Variant::Integer(0)),
                _ => Ok(Variant::Empty),
            },
            ObjectRef::ScreenObj => match low.as_str() {
                "width" => Ok(Variant::Long(1920 * 15)),
                "height" => Ok(Variant::Long(1080 * 15)),
                "twipsperpixelx" | "twipsperpixely" => Ok(Variant::Single(15.0)),
                _ => Ok(Variant::Empty),
            },
            ObjectRef::ClipboardObj => match low.as_str() {
                "gettext" => Ok(Variant::String(host.clipboard_get_text())),
                "settext" => {
                    let s = args.first().map(Variant::to_vb_string).unwrap_or_default();
                    host.clipboard_set_text(&s);
                    Ok(Variant::Empty)
                }
                "clear" => {
                    host.clipboard_set_text("");
                    Ok(Variant::Empty)
                }
                _ => Ok(Variant::Empty),
            },
            ObjectRef::ConsoleObj => match low.as_str() {
                "writeline" | "print" => {
                    let text: Vec<String> = args.iter().map(Variant::to_vb_string).collect();
                    host.console_write_line(&text.join(" "));
                    Ok(Variant::Empty)
                }
                "write" => {
                    let text: Vec<String> = args.iter().map(Variant::to_vb_string).collect();
                    host.console_write(&text.join(""));
                    Ok(Variant::Empty)
                }
                "writeerror" | "errorwriteline" => {
                    let text: Vec<String> = args.iter().map(Variant::to_vb_string).collect();
                    host.console_write_error(&text.join(" "));
                    Ok(Variant::Empty)
                }
                "readline" => Ok(Variant::String(
                    host.console_read_line().unwrap_or_default(),
                )),
                "clear" => {
                    host.console_clear();
                    Ok(Variant::Empty)
                }
                "argcount" => Ok(Variant::Long(self.command_args.len() as i32)),
                "arg" => {
                    let idx = args.first().and_then(|v| v.to_i64().ok()).unwrap_or(0);
                    if idx == 0 {
                        let exe = std::env::args()
                            .next()
                            .unwrap_or_else(|| self.bundle.project_name.clone());
                        Ok(Variant::String(exe))
                    } else if idx > 0 && ((idx - 1) as usize) < self.command_args.len() {
                        Ok(Variant::String(self.command_args[(idx - 1) as usize].clone()))
                    } else {
                        Ok(Variant::String(String::new()))
                    }
                }
                "exitcode" => Ok(Variant::Long(self.exit_code)),
                "env" => {
                    let key = args.first().map(Variant::to_vb_string).unwrap_or_default();
                    Ok(Variant::String(std::env::var(&key).unwrap_or_default()))
                }
                "sleep" => {
                    let mut rem = args
                        .first()
                        .and_then(|v| v.to_i64().ok())
                        .unwrap_or(0)
                        .max(0) as u64;
                    while rem > 0 && !host.should_abort() {
                        let step = rem.min(50);
                        std::thread::sleep(std::time::Duration::from_millis(step));
                        rem -= step;
                    }
                    Ok(Variant::Empty)
                }
                "quit" => {
                    if let Some(code) = args.first() {
                        self.exit_code = code.to_long().unwrap_or(0);
                    }
                    self.ended = true;
                    host.on_end();
                    Ok(Variant::Empty)
                }
                _ => Err(RuntimeError::invalid_proc_call(format!(
                    "Unknown Console member `{member}`"
                ))),
            },
            ObjectRef::Collection(col) => match low.as_str() {
                "count" => Ok(Variant::Long(col.borrow().items.len() as i32)),
                "item" => {
                    let key = args
                        .first()
                        .ok_or_else(|| RuntimeError::invalid_proc_call("Collection.Item requires key"))?;
                    let c = col.borrow();
                    let idx = c.resolve_index(key)?;
                    Ok(c.items[idx].1.clone())
                }
                "add" => {
                    let item = args
                        .first()
                        .cloned()
                        .ok_or_else(|| RuntimeError::invalid_proc_call("Collection.Add requires item"))?;
                    let key = args
                        .get(1)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .map(Variant::to_vb_string);
                    let before = args.get(2).filter(|v| !matches!(v, Variant::Missing)).cloned();
                    let after = args.get(3).filter(|v| !matches!(v, Variant::Missing)).cloned();
                    col.borrow_mut().add(item, key, before, after)?;
                    Ok(Variant::Empty)
                }
                "remove" => {
                    let key = args
                        .first()
                        .ok_or_else(|| RuntimeError::invalid_proc_call("Collection.Remove requires key"))?;
                    let mut c = col.borrow_mut();
                    let idx = c.resolve_index(key)?;
                    c.items.remove(idx);
                    Ok(Variant::Empty)
                }
                _ => Err(RuntimeError::invalid_proc_call(format!(
                    "Unknown Collection member `{member}`"
                ))),
            },
            ObjectRef::Class(inst) => {
                let class_name = inst.borrow().class_name.clone();
                if let Some(pid) = self
                    .find_class_proc(&class_name, member, ProcKind::PropertyGet)
                    .or_else(|| self.find_class_proc(&class_name, member, ProcKind::Function))
                    .or_else(|| self.find_class_proc(&class_name, member, ProcKind::Sub))
                {
                    return self.run_proc_with_byref_out(pid, args, Some(ObjectRef::Class(inst)), host);
                }
                Ok(inst
                    .borrow()
                    .fields
                    .get(&low)
                    .cloned()
                    .unwrap_or(Variant::Empty))
            }
            ObjectRef::Module(mname) => {
                if let Some(pid) = self.find_module_proc_in(&mname, member) {
                    return self.run_proc_with_byref_out(pid, args, None, host);
                }
                let has_var = self
                    .bundle
                    .modules
                    .iter()
                    .find(|m| m.name.eq_ignore_ascii_case(&mname))
                    .is_some_and(|m| m.vars.iter().any(|v| v.name.eq_ignore_ascii_case(member)));
                if has_var {
                    return Ok(self.globals.get(&low).cloned().unwrap_or(Variant::Empty));
                }
                Err(RuntimeError::invalid_proc_call(format!(
                    "Unknown module member `{mname}.{member}`"
                )))
            }
            ObjectRef::Form(fname) => {
                if low != "hide" && !self.form(&fname).is_some_and(|f| f.loaded) {
                    self.load_form(&fname, host)?;
                }
                match low.as_str() {
                    "show" => {
                        self.show_form(&fname, host)?;
                        return Ok(Variant::Empty);
                    }
                    "hide" => {
                        if let Some(f) = self.form_mut(&fname) {
                            f.visible = false;
                        }
                        return Ok(Variant::Empty);
                    }
                    "cls" => {
                        if let Some(f) = self.form_mut(&fname) {
                            f.draw_commands.clear();
                            f.cursor_x = 0.0;
                            f.cursor_y = 0.0;
                        }
                        return Ok(Variant::Empty);
                    }
                    "refresh" => return Ok(Variant::Empty),
                    "print" => {
                        let text = args
                            .iter()
                            .map(Variant::to_vb_string)
                            .collect::<Vec<_>>()
                            .join(" ");
                        if let Some(f) = self.form_mut(&fname) {
                            let color = f.get_i64("forecolor", 0) as u32;
                            let x = f.cursor_x;
                            let y = f.cursor_y;
                            f.draw_commands.push(DrawCommand::PrintText { x, y, text, color });
                            f.cursor_y += 240.0;
                        }
                        return Ok(Variant::Empty);
                    }
                    _ => {}
                }
                if let Some(pid) = self
                    .find_form_proc(&fname, member)
                    .or_else(|| self.find_form_proc_get(&fname, member))
                {
                    return self.run_proc_with_byref_out(pid, args, Some(ObjectRef::Form(fname)), host);
                }
                let form = self.form(&fname).ok_or_else(RuntimeError::object_not_set)?;
                if let Some(v) = form.get_prop(member) {
                    return Ok(v);
                }
                if form.is_control_array(member) {
                    return Ok(Variant::Object(Some(ObjectRef::ControlArray {
                        form_name: fname,
                        control_name: member.to_string(),
                    })));
                }
                if let Some(idx) = form.find_control_idx(member, None) {
                    let c = &form.controls[idx];
                    return Ok(Variant::Object(Some(ObjectRef::Control {
                        form_name: fname,
                        control_name: c.name.clone(),
                        index: c.index,
                    })));
                }
                Ok(form.fields.get(&low).cloned().unwrap_or(Variant::Empty))
            }
            ObjectRef::ControlArray {
                form_name,
                control_name,
            } => match low.as_str() {
                "count" => {
                    let form = self.form(&form_name).ok_or_else(RuntimeError::object_not_set)?;
                    let cnt = form
                        .controls
                        .iter()
                        .filter(|c| c.name.eq_ignore_ascii_case(&control_name))
                        .count();
                    Ok(Variant::Long(cnt as i32))
                }
                "lbound" => {
                    let form = self.form(&form_name).ok_or_else(RuntimeError::object_not_set)?;
                    let min = form
                        .controls
                        .iter()
                        .filter(|c| c.name.eq_ignore_ascii_case(&control_name))
                        .filter_map(|c| c.index)
                        .min()
                        .unwrap_or(0);
                    Ok(Variant::Long(min as i32))
                }
                "ubound" => {
                    let form = self.form(&form_name).ok_or_else(RuntimeError::object_not_set)?;
                    let max = form
                        .controls
                        .iter()
                        .filter(|c| c.name.eq_ignore_ascii_case(&control_name))
                        .filter_map(|c| c.index)
                        .max()
                        .unwrap_or(0);
                    Ok(Variant::Long(max as i32))
                }
                "item" => {
                    let idx = args
                        .first()
                        .ok_or_else(|| RuntimeError::invalid_proc_call("Missing control index"))?
                        .to_i64()?;
                    let form = self.form(&form_name).ok_or_else(RuntimeError::object_not_set)?;
                    let cidx = form
                        .find_control_idx(&control_name, Some(idx))
                        .ok_or_else(RuntimeError::subscript_out_of_range)?;
                    let c = &form.controls[cidx];
                    Ok(Variant::Object(Some(ObjectRef::Control {
                        form_name,
                        control_name: c.name.clone(),
                        index: c.index,
                    })))
                }
                _ => Err(RuntimeError::invalid_proc_call(format!(
                    "Unknown control array member `{member}`"
                ))),
            },
            ObjectRef::Control {
                form_name,
                control_name,
                index,
            } => self.call_or_get_control_member(&form_name, &control_name, index, member, args, host),
            ObjectRef::ControlSubCollection {
                form_name,
                control_id,
                kind,
            } => self.call_or_get_subcollection(&form_name, control_id, kind, member, args),
            ObjectRef::ControlSubItem {
                form_name,
                control_id,
                kind,
                item_idx,
            } => self.get_subitem_member(&form_name, control_id, kind, item_idx, member, args, host),
        }
    }

    fn find_form_proc_get(&self, form_name: &str, name: &str) -> Option<usize> {
        self.bundle
            .procs
            .iter()
            .find(|p| {
                matches!(&p.owner, ProcOwner::Form(f) if f.eq_ignore_ascii_case(form_name))
                    && p.name.eq_ignore_ascii_case(name)
                    && p.kind == ProcKind::PropertyGet
            })
            .map(|p| p.id)
    }

    fn call_or_get_control_member(
        &mut self,
        form_name: &str,
        control_name: &str,
        index: Option<i64>,
        member: &str,
        args: &mut [Variant],
        host: &mut dyn RuntimeHost,
    ) -> Result<Variant, RuntimeError> {
        let low = member.to_ascii_lowercase();
        let (ctrl_id, ctrl_type) = {
            let form = self
                .form(form_name)
                .ok_or_else(RuntimeError::object_not_set)?;
            let cidx = form
                .find_control_idx(control_name, index)
                .ok_or_else(RuntimeError::object_not_set)?;
            (form.controls[cidx].id, form.controls[cidx].control_type.to_ascii_lowercase())
        };

        // Sub-collection properties on ListView / TreeView / TabStrip / StatusBar / DataGrid
        let sub_kind = match low.as_str() {
            "listitems" => Some(SubCollectionKind::ListItems),
            "columnheaders" => Some(SubCollectionKind::ColumnHeaders),
            "nodes" => Some(SubCollectionKind::TreeNodes),
            "tabs" => Some(SubCollectionKind::Tabs),
            "panels" => Some(SubCollectionKind::StatusPanels),
            "columns" => Some(SubCollectionKind::DataGridColumns),
            _ => None,
        };
        if let Some(kind) = sub_kind {
            if args.is_empty() {
                return Ok(Variant::Object(Some(ObjectRef::ControlSubCollection {
                    form_name: form_name.to_string(),
                    control_id: ctrl_id,
                    kind,
                })));
            }
            return self.call_or_get_subcollection(form_name, ctrl_id, kind, "item", args);
        }

        if low == "selecteditem" {
            let form = self.form(form_name).ok_or_else(RuntimeError::object_not_set)?;
            let ctrl = form.controls.iter().find(|c| c.id == ctrl_id).ok_or_else(RuntimeError::object_not_set)?;
            if ctrl_type.ends_with("listview") {
                return Ok(match ctrl.list_view.selected_idx {
                    Some(idx) if idx < ctrl.list_view.items.len() => Variant::Object(Some(
                        ObjectRef::ControlSubItem {
                            form_name: form_name.to_string(),
                            control_id: ctrl_id,
                            kind: SubItemKind::ListItem,
                            item_idx: idx,
                        },
                    )),
                    _ => Variant::Object(None),
                });
            }
            if ctrl_type.ends_with("treeview") {
                return Ok(match ctrl.tree_view.selected_id {
                    Some(nid) => Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form_name.to_string(),
                        control_id: ctrl_id,
                        kind: SubItemKind::TreeNode,
                        item_idx: nid,
                    })),
                    None => Variant::Object(None),
                });
            }
            if ctrl_type.ends_with("tabstrip") {
                return Ok(if ctrl.selected_tab < ctrl.tabs.len() {
                    Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form_name.to_string(),
                        control_id: ctrl_id,
                        kind: SubItemKind::Tab,
                        item_idx: ctrl.selected_tab,
                    }))
                } else {
                    Variant::Object(None)
                });
            }
        }

        // Inet control methods & runtime state
        if ctrl_type == "inetctlsobjects.inet" || ctrl_type == "inet" {
            let key = (form_name.to_ascii_lowercase(), ctrl_id);
            {
                let form = self
                    .forms
                    .iter()
                    .find(|f| f.name.eq_ignore_ascii_case(form_name))
                    .ok_or_else(RuntimeError::object_not_set)?;
                let ctrl = form.controls.iter().find(|c| c.id == ctrl_id).ok_or_else(RuntimeError::object_not_set)?;
                let st = self.net.inets.entry(key.clone()).or_default();
                sync_inet_from_ctrl(st, ctrl);
            }
            match low.as_str() {
                "openurl" => {
                    let url_opt = args.first().filter(|v| !matches!(v, Variant::Missing | Variant::Empty)).map(Variant::to_vb_string);
                    let as_bytes = args.get(1).and_then(|v| v.to_i64().ok()).is_some_and(|dt| dt == 1);
                    let (body, states) = self.net.inets.entry(key).or_default().open_url(url_opt.as_deref())?;
                    for s in states {
                        self.fire_control_event(
                            form_name,
                            control_name,
                            index,
                            "StateChanged",
                            vec![Variant::Integer(s)],
                            host,
                        )?;
                    }
                    return Ok(if as_bytes {
                        let data: Vec<Variant> = body.iter().map(|&b| Variant::Byte(b)).collect();
                        let upper = (data.len() as i64) - 1;
                        Variant::Array(shared(VbArray {
                            bounds: vec![ArrayBounds { lower: 0, upper }],
                            data,
                            elem_type: VarTypeSpec::Byte,
                        }))
                    } else {
                        Variant::String(String::from_utf8_lossy(&body).to_string())
                    });
                }
                "execute" | "executesql" => {
                    let url_opt = args.first().filter(|v| !matches!(v, Variant::Missing | Variant::Empty)).map(Variant::to_vb_string);
                    let op_opt = args.get(1).filter(|v| !matches!(v, Variant::Missing | Variant::Empty)).map(Variant::to_vb_string);
                    let data_opt = args.get(2).filter(|v| !matches!(v, Variant::Missing | Variant::Empty)).map(Variant::to_vb_string);
                    let hdr_opt = args.get(3).filter(|v| !matches!(v, Variant::Missing | Variant::Empty)).map(Variant::to_vb_string);
                    self.net.inets.entry(key).or_default().execute(
                        url_opt.as_deref(),
                        op_opt.as_deref(),
                        data_opt,
                        hdr_opt,
                    )?;
                    return Ok(Variant::Empty);
                }
                "getchunk" => {
                    let size = args.first().and_then(|v| v.to_i64().ok()).unwrap_or(1024).max(0) as usize;
                    let as_bytes = args.get(1).and_then(|v| v.to_i64().ok()).is_some_and(|dt| dt == 1);
                    return Ok(self.net.inets.entry(key).or_default().get_chunk(size, as_bytes));
                }
                "getheader" => {
                    let hdr_opt = args.first().filter(|v| !matches!(v, Variant::Missing | Variant::Empty)).map(Variant::to_vb_string);
                    return Ok(Variant::String(
                        self.net.inets.entry(key).or_default().get_header(hdr_opt.as_deref()),
                    ));
                }
                "cancel" => {
                    self.net.inets.entry(key).or_default().cancel();
                    return Ok(Variant::Empty);
                }
                "stillexecuting" => {
                    let _ = self.net.inets.entry(key.clone()).or_default().poll();
                    return Ok(Variant::Bool(self.net.inets.entry(key).or_default().still_executing));
                }
                "responsecode" => {
                    return Ok(Variant::Long(self.net.inets.entry(key).or_default().response_code as i32));
                }
                "responseinfo" => {
                    return Ok(Variant::String(self.net.inets.entry(key).or_default().response_info.clone()));
                }
                _ => {}
            }
        }

        // Winsock control methods & runtime state
        if ctrl_type == "mswinsocklib.winsock" || ctrl_type == "winsock" {
            let key = (form_name.to_ascii_lowercase(), ctrl_id);
            {
                let form = self
                    .forms
                    .iter()
                    .find(|f| f.name.eq_ignore_ascii_case(form_name))
                    .ok_or_else(RuntimeError::object_not_set)?;
                let ctrl = form.controls.iter().find(|c| c.id == ctrl_id).ok_or_else(RuntimeError::object_not_set)?;
                let ws = self.net.winsocks.entry(key.clone()).or_default();
                sync_winsock_from_ctrl(ws, ctrl);
            }
            match low.as_str() {
                "listen" => {
                    self.net.winsocks.entry(key).or_default().listen()?;
                    self.sync_winsock_ctrl_props(form_name, ctrl_id);
                    return Ok(Variant::Empty);
                }
                "bind" => {
                    let port_opt = args.first().and_then(|v| v.to_i64().ok()).map(|p| p as u16);
                    let ip_opt = args.get(1).filter(|v| !matches!(v, Variant::Missing | Variant::Empty)).map(Variant::to_vb_string);
                    self.net.winsocks.entry(key).or_default().bind(port_opt, ip_opt.as_deref())?;
                    self.sync_winsock_ctrl_props(form_name, ctrl_id);
                    return Ok(Variant::Empty);
                }
                "connect" => {
                    let host_opt = args.first().filter(|v| !matches!(v, Variant::Missing | Variant::Empty)).map(Variant::to_vb_string);
                    let port_opt = args.get(1).and_then(|v| v.to_i64().ok()).map(|p| p as u16);
                    let evs = self.net.winsocks.entry(key).or_default().connect(host_opt.as_deref(), port_opt)?;
                    self.sync_winsock_ctrl_props(form_name, ctrl_id);
                    self.dispatch_winsock_events(form_name, control_name, index, &evs, host)?;
                    return Ok(Variant::Empty);
                }
                "accept" => {
                    let req_id = args
                        .first()
                        .ok_or_else(|| RuntimeError::invalid_proc_call("Winsock.Accept requires requestID"))?
                        .to_i64()?;
                    let stream = self
                        .net
                        .pending_accepts
                        .remove(&req_id)
                        .ok_or_else(|| RuntimeError::invalid_proc_call("Invalid Winsock requestID"))?;
                    self.net.winsocks.entry(key).or_default().accept(stream)?;
                    self.sync_winsock_ctrl_props(form_name, ctrl_id);
                    return Ok(Variant::Empty);
                }
                "senddata" => {
                    let bytes: Vec<u8> = match args.first() {
                        Some(Variant::Array(arr)) => {
                            arr.borrow().data.iter().map(|v| v.to_i64().unwrap_or(0) as u8).collect()
                        }
                        Some(other) => other.to_vb_string().into_bytes(),
                        None => Vec::new(),
                    };
                    let evs = self.net.winsocks.entry(key).or_default().send_bytes(&bytes)?;
                    self.dispatch_winsock_events(form_name, control_name, index, &evs, host)?;
                    return Ok(Variant::Empty);
                }
                "getdata" | "peekdata" => {
                    let peek = low == "peekdata";
                    let as_bytes = args
                        .get(1)
                        .and_then(|v| v.to_i64().ok())
                        .is_some_and(|t| t == 8209 || t == 17);
                    let max_len = args
                        .get(2)
                        .and_then(|v| v.to_i64().ok())
                        .filter(|&n| n >= 0)
                        .map(|n| n as usize);
                    let val = self.net.winsocks.entry(key).or_default().read_data(max_len, peek, as_bytes);
                    if !args.is_empty() {
                        args[0] = val.clone();
                    }
                    return Ok(val);
                }
                "close" => {
                    self.net.winsocks.entry(key).or_default().close();
                    self.sync_winsock_ctrl_props(form_name, ctrl_id);
                    return Ok(Variant::Empty);
                }
                "state" => {
                    return Ok(Variant::Long(self.net.winsocks.entry(key).or_default().state as i32));
                }
                "bytesreceived" => {
                    return Ok(Variant::Long(self.net.winsocks.entry(key).or_default().recv_buf.len() as i32));
                }
                "localport" => {
                    return Ok(Variant::Long(self.net.winsocks.entry(key).or_default().local_port as i32));
                }
                "localip" => {
                    return Ok(Variant::String(self.net.winsocks.entry(key).or_default().local_ip.clone()));
                }
                _ => {}
            }
        }

        // CommonDialog ShowOpen / ShowSave
        if ctrl_type == "mscomdlg.commondialog" || ctrl_type == "commondialog" {
            match low.as_str() {
                "showopen" | "showsave" => {
                    let (filter, title, default_ext, init_dir, filename, cancel_err) = {
                        let form = self.form(form_name).ok_or_else(RuntimeError::object_not_set)?;
                        let ctrl = form.controls.iter().find(|c| c.id == ctrl_id).ok_or_else(RuntimeError::object_not_set)?;
                        (
                            ctrl.get_str("filter"),
                            ctrl.get_str("dialogtitle"),
                            ctrl.get_str("defaultext"),
                            ctrl.get_str("initdir"),
                            ctrl.get_str("filename"),
                            ctrl.get_bool("cancelerror", false),
                        )
                    };
                    let picked = if low == "showopen" {
                        host.common_dialog_open(&filter, &title, &default_ext, &init_dir)
                    } else {
                        host.common_dialog_save(&filter, &title, &default_ext, &init_dir, &filename)
                    };
                    if let Some(path) = picked {
                        if let Some(form) = self.form_mut(form_name)
                            && let Some(ctrl) = form.controls.iter_mut().find(|c| c.id == ctrl_id)
                        {
                            ctrl.set_prop("filename", Variant::String(path))?;
                        }
                    } else if cancel_err {
                        return Err(RuntimeError::new(32755, "Cancel was selected"));
                    }
                    return Ok(Variant::Empty);
                }
                "showcolor" | "showfont" | "showprinter" | "showhelp" => {
                    return Ok(Variant::Empty);
                }
                _ => {}
            }
        }

        // VB.Data / MSAdodcLib.Adodc Data Source Control
        if is_data_control(&ctrl_type) {
            match low.as_str() {
                "refresh" => {
                    self.data_refresh(form_name, ctrl_id, host)?;
                    return Ok(Variant::Empty);
                }
                "updaterecord" => {
                    self.data_update_record(form_name, ctrl_id)?;
                    return Ok(Variant::Empty);
                }
                "updatecontrols" => {
                    self.data_update_controls(form_name, ctrl_id);
                    return Ok(Variant::Empty);
                }
                "execute" | "executesql" => {
                    let sql = args.first().map(Variant::to_vb_string).unwrap_or_default();
                    let cfg = {
                        let form = self.form(form_name).ok_or_else(RuntimeError::object_not_set)?;
                        let ctrl = form.controls.iter().find(|c| c.id == ctrl_id).ok_or_else(RuntimeError::object_not_set)?;
                        data_config_from_ctrl(ctrl)
                    };
                    let key = (form_name.to_ascii_lowercase(), ctrl_id);
                    let ds = self.data.sources.entry(key).or_default();
                    ds.config = cfg;
                    ds.execute_sql(&sql)?;
                    return Ok(Variant::Empty);
                }
                "recordset" => {
                    let key = (form_name.to_ascii_lowercase(), ctrl_id);
                    if !self.data.sources.contains_key(&key) {
                        let cfg = {
                            let form = self.form(form_name).ok_or_else(RuntimeError::object_not_set)?;
                            let ctrl = form.controls.iter().find(|c| c.id == ctrl_id).ok_or_else(RuntimeError::object_not_set)?;
                            data_config_from_ctrl(ctrl)
                        };
                        let ds = self.data.sources.entry(key.clone()).or_default();
                        ds.config = cfg;
                    }
                    if let Some(arg0) = args.first() {
                        let ds = self.data.sources.get(&key).ok_or_else(RuntimeError::object_not_set)?;
                        let fidx = ds.field_index(arg0)?;
                        return Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                            form_name: form_name.to_string(),
                            control_id: ctrl_id,
                            kind: SubItemKind::DataField,
                            item_idx: fidx,
                        })));
                    }
                    return Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form_name.to_string(),
                        control_id: ctrl_id,
                        kind: SubItemKind::DataRecordset,
                        item_idx: 0,
                    })));
                }
                "lasterror" => {
                    let key = (form_name.to_ascii_lowercase(), ctrl_id);
                    let msg = self
                        .data
                        .sources
                        .get(&key)
                        .map(|d| d.last_error.clone())
                        .unwrap_or_default();
                    return Ok(Variant::String(msg));
                }
                _ => {}
            }
        }

        let form = self
            .form_mut(form_name)
            .ok_or_else(RuntimeError::object_not_set)?;
        let cidx = form
            .find_control_idx(control_name, index)
            .ok_or_else(RuntimeError::object_not_set)?;
        let is_grid = matches!(
            ctrl_type.as_str(),
            "msflexgridlib.msflexgrid" | "msflexgrid" | "msdatagridlib.datagrid" | "datagrid"
        );
        match low.as_str() {
            "textmatrix" => {
                let r = args.first().and_then(|v| v.to_i64().ok()).unwrap_or(0).max(0) as usize;
                let c = args.get(1).and_then(|v| v.to_i64().ok()).unwrap_or(0).max(0) as usize;
                Ok(Variant::String(form.controls[cidx].grid.get_cell(r, c)))
            }
            "colwidth" => {
                let c = args.first().and_then(|v| v.to_i64().ok()).unwrap_or(0).max(0) as usize;
                let w = form.controls[cidx].grid.col_widths.get(c).copied().unwrap_or(96.0);
                Ok(Variant::Double(w as f64))
            }
            "additem" if is_grid => {
                let item = args.first().map(Variant::to_vb_string).unwrap_or_default();
                let pos = args
                    .get(1)
                    .and_then(|v| v.to_i64().ok())
                    .filter(|&p| p >= 0)
                    .map(|p| p as usize);
                let ctrl = &mut form.controls[cidx];
                ctrl.grid.add_item(&item, pos);
                let rows = ctrl.grid.rows as i32;
                ctrl.props.insert("rows".to_string(), Variant::Long(rows));
                Ok(Variant::Empty)
            }
            "removeitem" if is_grid => {
                let pos = args.first().and_then(|v| v.to_i64().ok()).unwrap_or(0);
                if pos < 0 || !form.controls[cidx].grid.remove_item(pos as usize) {
                    return Err(RuntimeError::subscript_out_of_range());
                }
                let rows = form.controls[cidx].grid.rows as i32;
                form.controls[cidx].props.insert("rows".to_string(), Variant::Long(rows));
                Ok(Variant::Empty)
            }
            "clear" if is_grid => {
                form.controls[cidx].grid.clear();
                Ok(Variant::Empty)
            }
            "additem" => {
                let item = args.first().map(Variant::to_vb_string).unwrap_or_default();
                let ctrl = &mut form.controls[cidx];
                if let Some(pos) = args.get(1).and_then(|v| v.to_long().ok()) {
                    let p = (pos.max(0) as usize).min(ctrl.list_items.len());
                    ctrl.list_items.insert(p, item);
                } else {
                    ctrl.list_items.push(item);
                }
                Ok(Variant::Empty)
            }
            "removeitem" => {
                let pos = args.first().and_then(|v| v.to_long().ok()).unwrap_or(0);
                let ctrl = &mut form.controls[cidx];
                if pos < 0 || (pos as usize) >= ctrl.list_items.len() {
                    return Err(RuntimeError::subscript_out_of_range());
                }
                ctrl.list_items.remove(pos as usize);
                Ok(Variant::Empty)
            }
            "clear" => {
                form.controls[cidx].list_items.clear();
                let _ = form.controls[cidx].set_prop("listindex", Variant::Long(-1));
                Ok(Variant::Empty)
            }
            "list" => {
                let idx = args
                    .first()
                    .ok_or_else(|| RuntimeError::invalid_proc_call("List index required"))?
                    .to_long()?;
                let ctrl = &form.controls[cidx];
                let s = ctrl
                    .list_items
                    .get(idx as usize)
                    .cloned()
                    .ok_or_else(RuntimeError::subscript_out_of_range)?;
                Ok(Variant::String(s))
            }
            "setfocus" => {
                let cid = form.controls[cidx].id;
                let _ = self.set_focus(form_name, Some(cid), host)?;
                Ok(Variant::Empty)
            }
            "refresh" => Ok(Variant::Empty),
            "move" => {
                let ctrl = &mut form.controls[cidx];
                if let Some(l) = args.first().filter(|v| !matches!(v, Variant::Missing)) {
                    ctrl.set_prop("left", l.clone())?;
                }
                if let Some(t) = args.get(1).filter(|v| !matches!(v, Variant::Missing)) {
                    ctrl.set_prop("top", t.clone())?;
                }
                if let Some(w) = args.get(2).filter(|v| !matches!(v, Variant::Missing)) {
                    ctrl.set_prop("width", w.clone())?;
                }
                if let Some(h) = args.get(3).filter(|v| !matches!(v, Variant::Missing)) {
                    ctrl.set_prop("height", h.clone())?;
                }
                Ok(Variant::Empty)
            }
            "cls" => {
                let ctrl = &mut form.controls[cidx];
                ctrl.draw_commands.clear();
                ctrl.cursor_x = 0.0;
                ctrl.cursor_y = 0.0;
                Ok(Variant::Empty)
            }
            "pset" => {
                let x = args.first().and_then(|v| v.to_double().ok()).unwrap_or(0.0) as f32;
                let y = args.get(1).and_then(|v| v.to_double().ok()).unwrap_or(0.0) as f32;
                let ctrl = &mut form.controls[cidx];
                let color = args
                    .get(2)
                    .and_then(|v| v.to_i64().ok())
                    .unwrap_or_else(|| ctrl.get_i64("forecolor", 0)) as u32;
                ctrl.draw_commands.push(DrawCommand::PSet { x, y, color });
                Ok(Variant::Empty)
            }
            "line" => {
                let x1 = args.first().and_then(|v| v.to_double().ok()).unwrap_or(0.0) as f32;
                let y1 = args.get(1).and_then(|v| v.to_double().ok()).unwrap_or(0.0) as f32;
                let x2 = args.get(2).and_then(|v| v.to_double().ok()).unwrap_or(0.0) as f32;
                let y2 = args.get(3).and_then(|v| v.to_double().ok()).unwrap_or(0.0) as f32;
                let ctrl = &mut form.controls[cidx];
                let color = args
                    .get(4)
                    .and_then(|v| v.to_i64().ok())
                    .unwrap_or_else(|| ctrl.get_i64("forecolor", 0)) as u32;
                let style = args.get(5).map(Variant::to_vb_string).unwrap_or_default();
                let filled_box = style.eq_ignore_ascii_case("bf");
                let box_only = style.eq_ignore_ascii_case("b");
                ctrl.draw_commands.push(DrawCommand::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    color,
                    filled_box,
                    box_only,
                });
                Ok(Variant::Empty)
            }
            "circle" => {
                let cx = args.first().and_then(|v| v.to_double().ok()).unwrap_or(0.0) as f32;
                let cy = args.get(1).and_then(|v| v.to_double().ok()).unwrap_or(0.0) as f32;
                let radius = args.get(2).and_then(|v| v.to_double().ok()).unwrap_or(100.0) as f32;
                let ctrl = &mut form.controls[cidx];
                let color = args
                    .get(3)
                    .and_then(|v| v.to_i64().ok())
                    .unwrap_or_else(|| ctrl.get_i64("forecolor", 0)) as u32;
                ctrl.draw_commands.push(DrawCommand::Circle {
                    cx,
                    cy,
                    radius,
                    color,
                });
                Ok(Variant::Empty)
            }
            "print" => {
                let text = args
                    .iter()
                    .map(Variant::to_vb_string)
                    .collect::<Vec<_>>()
                    .join(" ");
                let ctrl = &mut form.controls[cidx];
                let color = ctrl.get_i64("forecolor", 0) as u32;
                let x = ctrl.cursor_x;
                let y = ctrl.cursor_y;
                ctrl.draw_commands
                    .push(DrawCommand::PrintText { x, y, text, color });
                ctrl.cursor_y += 240.0;
                Ok(Variant::Empty)
            }
            _ => Ok(form.controls[cidx].get_prop(member)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn call_or_get_subcollection(
        &mut self,
        form_name: &str,
        control_id: usize,
        kind: SubCollectionKind,
        member: &str,
        args: &mut [Variant],
    ) -> Result<Variant, RuntimeError> {
        let low = member.to_ascii_lowercase();
        if kind == SubCollectionKind::RecordsetFields {
            let ds_key = (form_name.to_ascii_lowercase(), control_id);
            let ds = self
                .data
                .sources
                .get(&ds_key)
                .ok_or_else(RuntimeError::object_not_set)?;
            return match low.as_str() {
                "count" => Ok(Variant::Long(ds.columns.len() as i32)),
                "item" => {
                    let key = args
                        .first()
                        .ok_or_else(|| RuntimeError::invalid_proc_call("Fields.Item requires name or index"))?;
                    let fidx = ds.field_index(key)?;
                    Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form_name.to_string(),
                        control_id,
                        kind: SubItemKind::DataField,
                        item_idx: fidx,
                    })))
                }
                _ => Err(RuntimeError::invalid_proc_call(format!(
                    "Unknown Fields member `{member}`"
                ))),
            };
        }
        let form = self
            .form_mut(form_name)
            .ok_or_else(RuntimeError::object_not_set)?;
        let ctrl = form
            .controls
            .iter_mut()
            .find(|c| c.id == control_id)
            .ok_or_else(RuntimeError::object_not_set)?;

        match low.as_str() {
            "count" => {
                let n = match kind {
                    SubCollectionKind::ListItems => ctrl.list_view.items.len(),
                    SubCollectionKind::ColumnHeaders => ctrl.list_view.columns.len(),
                    SubCollectionKind::TreeNodes => ctrl.tree_view.nodes.len(),
                    SubCollectionKind::Tabs => ctrl.tabs.len(),
                    SubCollectionKind::StatusPanels => ctrl.status_panels.len(),
                    SubCollectionKind::DataGridColumns => ctrl.grid.cols,
                    SubCollectionKind::RecordsetFields => 0,
                };
                Ok(Variant::Long(n as i32))
            }
            "clear" => {
                match kind {
                    SubCollectionKind::ListItems => {
                        ctrl.list_view.items.clear();
                        ctrl.list_view.selected_idx = None;
                    }
                    SubCollectionKind::ColumnHeaders => ctrl.list_view.columns.clear(),
                    SubCollectionKind::TreeNodes => {
                        ctrl.tree_view.nodes.clear();
                        ctrl.tree_view.selected_id = None;
                    }
                    SubCollectionKind::Tabs => {
                        ctrl.tabs.clear();
                        ctrl.selected_tab = 0;
                    }
                    SubCollectionKind::StatusPanels => ctrl.status_panels.clear(),
                    SubCollectionKind::DataGridColumns | SubCollectionKind::RecordsetFields => {}
                }
                Ok(Variant::Empty)
            }
            "item" => {
                let key = args
                    .first()
                    .ok_or_else(|| RuntimeError::invalid_proc_call("Collection index missing"))?;
                resolve_subcollection_item(ctrl, form_name, kind, key)
            }
            "remove" => {
                let key = args
                    .first()
                    .ok_or_else(|| RuntimeError::invalid_proc_call("Collection.Remove requires key/index"))?;
                match kind {
                    SubCollectionKind::ListItems => {
                        let idx = resolve_key_or_one_based(
                            key,
                            ctrl.list_view.items.len(),
                            |i| &ctrl.list_view.items[i].key,
                        )?;
                        ctrl.list_view.items.remove(idx);
                        ctrl.list_view.selected_idx = None;
                    }
                    SubCollectionKind::ColumnHeaders => {
                        let idx = resolve_key_or_one_based(
                            key,
                            ctrl.list_view.columns.len(),
                            |i| &ctrl.list_view.columns[i].key,
                        )?;
                        ctrl.list_view.columns.remove(idx);
                    }
                    SubCollectionKind::TreeNodes => {
                        let idx = resolve_key_or_one_based(
                            key,
                            ctrl.tree_view.nodes.len(),
                            |i| &ctrl.tree_view.nodes[i].key,
                        )?;
                        let rm_id = ctrl.tree_view.nodes[idx].id;
                        let mut to_remove = vec![rm_id];
                        let mut i = 0;
                        while i < to_remove.len() {
                            let cur = to_remove[i];
                            for n in &ctrl.tree_view.nodes {
                                if n.parent_id == Some(cur) && !to_remove.contains(&n.id) {
                                    to_remove.push(n.id);
                                }
                            }
                            i += 1;
                        }
                        ctrl.tree_view.nodes.retain(|n| !to_remove.contains(&n.id));
                        if ctrl.tree_view.selected_id.is_some_and(|s| to_remove.contains(&s)) {
                            ctrl.tree_view.selected_id = None;
                        }
                    }
                    SubCollectionKind::Tabs => {
                        let idx = resolve_key_or_one_based(key, ctrl.tabs.len(), |i| &ctrl.tabs[i].key)?;
                        ctrl.tabs.remove(idx);
                        if ctrl.selected_tab >= ctrl.tabs.len() {
                            ctrl.selected_tab = ctrl.tabs.len().saturating_sub(1);
                        }
                    }
                    SubCollectionKind::StatusPanels => {
                        let idx = resolve_key_or_one_based(
                            key,
                            ctrl.status_panels.len(),
                            |i| &ctrl.status_panels[i].key,
                        )?;
                        ctrl.status_panels.remove(idx);
                    }
                    SubCollectionKind::DataGridColumns | SubCollectionKind::RecordsetFields => {}
                }
                Ok(Variant::Empty)
            }
            "add" => match kind {
                SubCollectionKind::ListItems => {
                    let pos_opt = args
                        .first()
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .and_then(|v| v.to_i64().ok())
                        .map(|n| (n.max(1) - 1) as usize);
                    let key = args
                        .get(1)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .map(Variant::to_vb_string)
                        .unwrap_or_default();
                    let text = args
                        .get(2)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .map(Variant::to_vb_string)
                        .unwrap_or_default();
                    let item = LvItem {
                        key,
                        text,
                        sub_items: Vec::new(),
                        selected: false,
                        checked: false,
                    };
                    let idx = if let Some(p) = pos_opt {
                        let p = p.min(ctrl.list_view.items.len());
                        ctrl.list_view.items.insert(p, item);
                        p
                    } else {
                        ctrl.list_view.items.push(item);
                        ctrl.list_view.items.len() - 1
                    };
                    Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form_name.to_string(),
                        control_id,
                        kind: SubItemKind::ListItem,
                        item_idx: idx,
                    })))
                }
                SubCollectionKind::ColumnHeaders => {
                    let pos_opt = args
                        .first()
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .and_then(|v| v.to_i64().ok())
                        .map(|n| (n.max(1) - 1) as usize);
                    let key = args
                        .get(1)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .map(Variant::to_vb_string)
                        .unwrap_or_default();
                    let text = args
                        .get(2)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .map(Variant::to_vb_string)
                        .unwrap_or_default();
                    let width = args
                        .get(3)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .and_then(|v| v.to_double().ok())
                        .unwrap_or(120.0) as f32;
                    let col = LvColumn { key, text, width };
                    let idx = if let Some(p) = pos_opt {
                        let p = p.min(ctrl.list_view.columns.len());
                        ctrl.list_view.columns.insert(p, col);
                        p
                    } else {
                        ctrl.list_view.columns.push(col);
                        ctrl.list_view.columns.len() - 1
                    };
                    Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form_name.to_string(),
                        control_id,
                        kind: SubItemKind::ColumnHeader,
                        item_idx: idx,
                    })))
                }
                SubCollectionKind::TreeNodes => {
                    // Nodes.Add([Relative], [Relationship], [Key], [Text])
                    let rel = args
                        .first()
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty));
                    let relationship = args
                        .get(1)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .and_then(|v| v.to_i64().ok())
                        .unwrap_or(4);
                    let key = args
                        .get(2)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .map(Variant::to_vb_string)
                        .unwrap_or_default();
                    let text = args
                        .get(3)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .map(Variant::to_vb_string)
                        .unwrap_or_default();

                    let rel_id = rel.and_then(|rv| {
                        let idx_res = resolve_key_or_one_based(
                            rv,
                            ctrl.tree_view.nodes.len(),
                            |i| &ctrl.tree_view.nodes[i].key,
                        );
                        idx_res.ok().map(|i| ctrl.tree_view.nodes[i].id)
                    });
                    let parent_id = match (rel_id, relationship) {
                        (Some(rid), 4) => Some(rid), // tvwChild
                        (Some(rid), _) => ctrl
                            .tree_view
                            .nodes
                            .iter()
                            .find(|n| n.id == rid)
                            .and_then(|n| n.parent_id),
                        (None, _) => None,
                    };
                    ctrl.tree_view.next_id += 1;
                    let new_id = ctrl.tree_view.next_id;
                    ctrl.tree_view.nodes.push(TvNode {
                        id: new_id,
                        parent_id,
                        key,
                        text,
                        expanded: true,
                    });
                    Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form_name.to_string(),
                        control_id,
                        kind: SubItemKind::TreeNode,
                        item_idx: new_id,
                    })))
                }
                SubCollectionKind::Tabs => {
                    let pos_opt = args
                        .first()
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .and_then(|v| v.to_i64().ok())
                        .map(|n| (n.max(1) - 1) as usize);
                    let key = args
                        .get(1)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .map(Variant::to_vb_string)
                        .unwrap_or_default();
                    let caption = args
                        .get(2)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .map(Variant::to_vb_string)
                        .unwrap_or_default();
                    let tab = TabItem { key, caption };
                    let idx = if let Some(p) = pos_opt {
                        let p = p.min(ctrl.tabs.len());
                        ctrl.tabs.insert(p, tab);
                        p
                    } else {
                        ctrl.tabs.push(tab);
                        ctrl.tabs.len() - 1
                    };
                    Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form_name.to_string(),
                        control_id,
                        kind: SubItemKind::Tab,
                        item_idx: idx,
                    })))
                }
                SubCollectionKind::StatusPanels => {
                    let pos_opt = args
                        .first()
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .and_then(|v| v.to_i64().ok())
                        .map(|n| (n.max(1) - 1) as usize);
                    let key = args
                        .get(1)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .map(Variant::to_vb_string)
                        .unwrap_or_default();
                    let text = args
                        .get(2)
                        .filter(|v| !matches!(v, Variant::Missing | Variant::Empty))
                        .map(Variant::to_vb_string)
                        .unwrap_or_default();
                    let panel = StatusPanelItem {
                        key,
                        text,
                        width: 120.0,
                    };
                    let idx = if let Some(p) = pos_opt {
                        let p = p.min(ctrl.status_panels.len());
                        ctrl.status_panels.insert(p, panel);
                        p
                    } else {
                        ctrl.status_panels.push(panel);
                        ctrl.status_panels.len() - 1
                    };
                    Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form_name.to_string(),
                        control_id,
                        kind: SubItemKind::StatusPanel,
                        item_idx: idx,
                    })))
                }
                SubCollectionKind::DataGridColumns | SubCollectionKind::RecordsetFields => {
                    Err(RuntimeError::invalid_proc_call(
                        "Cannot call Add on this collection",
                    ))
                }
            },
            _ => Err(RuntimeError::invalid_proc_call(format!(
                "Unknown collection member `{member}`"
            ))),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn get_subitem_member(
        &mut self,
        form_name: &str,
        control_id: usize,
        kind: SubItemKind,
        item_idx: usize,
        member: &str,
        args: &[Variant],
        host: &mut dyn RuntimeHost,
    ) -> Result<Variant, RuntimeError> {
        let low = member.to_ascii_lowercase();
        if kind == SubItemKind::DataRecordset {
            return self.get_recordset_member(form_name, control_id, member, args, host);
        }
        if kind == SubItemKind::DataField {
            let ds_key = (form_name.to_ascii_lowercase(), control_id);
            let ds = self
                .data
                .sources
                .get(&ds_key)
                .ok_or_else(RuntimeError::object_not_set)?;
            return match low.as_str() {
                "value" | "__default__" => ds.get_field(item_idx),
                "name" => Ok(Variant::String(
                    ds.columns.get(item_idx).cloned().unwrap_or_default(),
                )),
                _ => Err(RuntimeError::invalid_proc_call(format!(
                    "Unknown Field member `{member}`"
                ))),
            };
        }
        let form = self
            .form(form_name)
            .ok_or_else(RuntimeError::object_not_set)?;
        let ctrl = form
            .controls
            .iter()
            .find(|c| c.id == control_id)
            .ok_or_else(RuntimeError::object_not_set)?;

        match kind {
            SubItemKind::ListItem => {
                let item = ctrl
                    .list_view
                    .items
                    .get(item_idx)
                    .ok_or_else(RuntimeError::subscript_out_of_range)?;
                match low.as_str() {
                    "text" | "__default__" => Ok(Variant::String(item.text.clone())),
                    "key" => Ok(Variant::String(item.key.clone())),
                    "selected" => Ok(Variant::Bool(item.selected)),
                    "checked" => Ok(Variant::Bool(item.checked)),
                    "index" => Ok(Variant::Long((item_idx + 1) as i32)),
                    "subitems" => {
                        let sub_i = args
                            .first()
                            .and_then(|v| v.to_i64().ok())
                            .unwrap_or(1)
                            .max(1) as usize;
                        Ok(Variant::String(
                            item.sub_items.get(sub_i - 1).cloned().unwrap_or_default(),
                        ))
                    }
                    "listsubitems" => {
                        if args.is_empty() {
                            Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
                                form_name: form_name.to_string(),
                                control_id,
                                kind: SubItemKind::ListSubItems,
                                item_idx,
                            })))
                        } else {
                            let sub_i = args[0].to_i64()?.max(1) as usize;
                            Ok(Variant::String(
                                item.sub_items.get(sub_i - 1).cloned().unwrap_or_default(),
                            ))
                        }
                    }
                    "ensurevisible" => Ok(Variant::Empty),
                    _ => Err(RuntimeError::invalid_proc_call(format!(
                        "Unknown ListItem member `{member}`"
                    ))),
                }
            }
            SubItemKind::ListSubItems => {
                let item = ctrl
                    .list_view
                    .items
                    .get(item_idx)
                    .ok_or_else(RuntimeError::subscript_out_of_range)?;
                match low.as_str() {
                    "count" => Ok(Variant::Long(item.sub_items.len() as i32)),
                    "item" => {
                        let sub_i = args
                            .first()
                            .and_then(|v| v.to_i64().ok())
                            .unwrap_or(1)
                            .max(1) as usize;
                        Ok(Variant::String(
                            item.sub_items.get(sub_i - 1).cloned().unwrap_or_default(),
                        ))
                    }
                    _ => Err(RuntimeError::invalid_proc_call(format!(
                        "Unknown ListSubItems member `{member}`"
                    ))),
                }
            }
            SubItemKind::ColumnHeader => {
                let col = ctrl
                    .list_view
                    .columns
                    .get(item_idx)
                    .ok_or_else(RuntimeError::subscript_out_of_range)?;
                match low.as_str() {
                    "text" | "__default__" => Ok(Variant::String(col.text.clone())),
                    "key" => Ok(Variant::String(col.key.clone())),
                    "width" => Ok(Variant::Double(col.width as f64)),
                    "index" => Ok(Variant::Long((item_idx + 1) as i32)),
                    _ => Err(RuntimeError::invalid_proc_call(format!(
                        "Unknown ColumnHeader member `{member}`"
                    ))),
                }
            }
            SubItemKind::TreeNode => {
                let node = ctrl
                    .tree_view
                    .nodes
                    .iter()
                    .find(|n| n.id == item_idx)
                    .ok_or_else(RuntimeError::object_not_set)?;
                match low.as_str() {
                    "text" | "__default__" => Ok(Variant::String(node.text.clone())),
                    "key" => Ok(Variant::String(node.key.clone())),
                    "expanded" => Ok(Variant::Bool(node.expanded)),
                    "selected" => Ok(Variant::Bool(ctrl.tree_view.selected_id == Some(item_idx))),
                    "children" => {
                        let c = ctrl
                            .tree_view
                            .nodes
                            .iter()
                            .filter(|n| n.parent_id == Some(item_idx))
                            .count();
                        Ok(Variant::Long(c as i32))
                    }
                    "parent" => Ok(match node.parent_id {
                        Some(pid) => Variant::Object(Some(ObjectRef::ControlSubItem {
                            form_name: form_name.to_string(),
                            control_id,
                            kind: SubItemKind::TreeNode,
                            item_idx: pid,
                        })),
                        None => Variant::Object(None),
                    }),
                    "fullpath" => {
                        let mut parts = vec![node.text.clone()];
                        let mut cur = node.parent_id;
                        while let Some(pid) = cur {
                            if let Some(pnode) = ctrl.tree_view.nodes.iter().find(|n| n.id == pid) {
                                parts.push(pnode.text.clone());
                                cur = pnode.parent_id;
                            } else {
                                break;
                            }
                        }
                        parts.reverse();
                        Ok(Variant::String(parts.join("\\")))
                    }
                    "index" => {
                        let pos = ctrl
                            .tree_view
                            .nodes
                            .iter()
                            .position(|n| n.id == item_idx)
                            .map(|p| (p + 1) as i32)
                            .unwrap_or(0);
                        Ok(Variant::Long(pos))
                    }
                    "ensurevisible" => Ok(Variant::Empty),
                    _ => Err(RuntimeError::invalid_proc_call(format!(
                        "Unknown TreeNode member `{member}`"
                    ))),
                }
            }
            SubItemKind::Tab => {
                let tab = ctrl
                    .tabs
                    .get(item_idx)
                    .ok_or_else(RuntimeError::subscript_out_of_range)?;
                match low.as_str() {
                    "caption" | "text" | "__default__" => Ok(Variant::String(tab.caption.clone())),
                    "key" => Ok(Variant::String(tab.key.clone())),
                    "index" => Ok(Variant::Long((item_idx + 1) as i32)),
                    "selected" => Ok(Variant::Bool(ctrl.selected_tab == item_idx)),
                    _ => Err(RuntimeError::invalid_proc_call(format!(
                        "Unknown Tab member `{member}`"
                    ))),
                }
            }
            SubItemKind::StatusPanel => {
                let panel = ctrl
                    .status_panels
                    .get(item_idx)
                    .ok_or_else(RuntimeError::subscript_out_of_range)?;
                match low.as_str() {
                    "text" | "__default__" => Ok(Variant::String(panel.text.clone())),
                    "key" => Ok(Variant::String(panel.key.clone())),
                    "width" => Ok(Variant::Double(panel.width as f64)),
                    "index" => Ok(Variant::Long((item_idx + 1) as i32)),
                    _ => Err(RuntimeError::invalid_proc_call(format!(
                        "Unknown Panel member `{member}`"
                    ))),
                }
            }
            SubItemKind::DataGridColumn => match low.as_str() {
                "caption" | "text" | "__default__" => {
                    let cap = ctrl
                        .grid
                        .col_captions
                        .get(item_idx)
                        .cloned()
                        .unwrap_or_default();
                    Ok(Variant::String(cap))
                }
                "width" => {
                    let w = ctrl.grid.col_widths.get(item_idx).copied().unwrap_or(96.0);
                    Ok(Variant::Double(w as f64))
                }
                "index" => Ok(Variant::Long(item_idx as i32)),
                _ => Err(RuntimeError::invalid_proc_call(format!(
                    "Unknown DataGrid Column member `{member}`"
                ))),
            },
            SubItemKind::DataRecordset | SubItemKind::DataField => unreachable!(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn set_subitem_member(
        &mut self,
        form_name: &str,
        control_id: usize,
        kind: SubItemKind,
        item_idx: usize,
        member: &str,
        indices: &[Variant],
        val: Variant,
    ) -> Result<(), RuntimeError> {
        let low = member.to_ascii_lowercase();
        let clean_val = self.coerce_default_assign(val);
        if kind == SubItemKind::DataRecordset {
            let ds_key = (form_name.to_ascii_lowercase(), control_id);
            let ds = self
                .data
                .sources
                .get_mut(&ds_key)
                .ok_or_else(RuntimeError::object_not_set)?;
            if low == "bookmark" {
                let b = clean_val.to_i64()?;
                if b >= 1 && (b as usize) <= ds.rows.len() {
                    ds.cursor = (b - 1) as isize;
                }
                self.sync_bound_controls_for_ctrl_id(form_name, control_id);
                return Ok(());
            }
            if low == "fields"
                && let Some(k) = indices.first()
            {
                let fidx = ds.field_index(k)?;
                return ds.set_field(fidx, clean_val);
            }
            let fidx = ds.field_index(&Variant::String(member.to_string()))?;
            return ds.set_field(fidx, clean_val);
        }
        if kind == SubItemKind::DataField {
            let ds_key = (form_name.to_ascii_lowercase(), control_id);
            let ds = self
                .data
                .sources
                .get_mut(&ds_key)
                .ok_or_else(RuntimeError::object_not_set)?;
            return match low.as_str() {
                "value" | "__default__" => ds.set_field(item_idx, clean_val),
                _ => Err(RuntimeError::invalid_proc_call(format!(
                    "Cannot assign Field member `{member}`"
                ))),
            };
        }
        let val = clean_val;
        let form = self
            .form_mut(form_name)
            .ok_or_else(RuntimeError::object_not_set)?;
        let ctrl = form
            .controls
            .iter_mut()
            .find(|c| c.id == control_id)
            .ok_or_else(RuntimeError::object_not_set)?;

        match kind {
            SubItemKind::ListItem => {
                let item = ctrl
                    .list_view
                    .items
                    .get_mut(item_idx)
                    .ok_or_else(RuntimeError::subscript_out_of_range)?;
                match low.as_str() {
                    "text" | "__default__" => item.text = val.to_vb_string(),
                    "key" => item.key = val.to_vb_string(),
                    "selected" => {
                        let b = val.to_bool()?;
                        item.selected = b;
                        if b {
                            ctrl.list_view.selected_idx = Some(item_idx);
                        }
                    }
                    "checked" => item.checked = val.to_bool()?,
                    "subitems" => {
                        let sub_i = indices
                            .first()
                            .and_then(|v| v.to_i64().ok())
                            .unwrap_or(1)
                            .max(1) as usize;
                        if item.sub_items.len() < sub_i {
                            item.sub_items.resize(sub_i, String::new());
                        }
                        item.sub_items[sub_i - 1] = val.to_vb_string();
                    }
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Cannot assign ListItem member `{member}`"
                        )));
                    }
                }
            }
            SubItemKind::ListSubItems => {
                if low == "add" || low == "item" {
                    let item = ctrl
                        .list_view
                        .items
                        .get_mut(item_idx)
                        .ok_or_else(RuntimeError::subscript_out_of_range)?;
                    if low == "item" {
                        let sub_i = indices
                            .first()
                            .and_then(|v| v.to_i64().ok())
                            .unwrap_or(1)
                            .max(1) as usize;
                        if item.sub_items.len() < sub_i {
                            item.sub_items.resize(sub_i, String::new());
                        }
                        item.sub_items[sub_i - 1] = val.to_vb_string();
                    } else {
                        item.sub_items.push(val.to_vb_string());
                    }
                }
            }
            SubItemKind::ColumnHeader => {
                let col = ctrl
                    .list_view
                    .columns
                    .get_mut(item_idx)
                    .ok_or_else(RuntimeError::subscript_out_of_range)?;
                match low.as_str() {
                    "text" | "__default__" => col.text = val.to_vb_string(),
                    "key" => col.key = val.to_vb_string(),
                    "width" => col.width = val.to_double()? as f32,
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Cannot assign ColumnHeader member `{member}`"
                        )));
                    }
                }
            }
            SubItemKind::TreeNode => {
                if low == "selected" {
                    let b = val.to_bool()?;
                    if b {
                        ctrl.tree_view.selected_id = Some(item_idx);
                    } else if ctrl.tree_view.selected_id == Some(item_idx) {
                        ctrl.tree_view.selected_id = None;
                    }
                    return Ok(());
                }
                let node = ctrl
                    .tree_view
                    .nodes
                    .iter_mut()
                    .find(|n| n.id == item_idx)
                    .ok_or_else(RuntimeError::object_not_set)?;
                match low.as_str() {
                    "text" | "__default__" => node.text = val.to_vb_string(),
                    "key" => node.key = val.to_vb_string(),
                    "expanded" => node.expanded = val.to_bool()?,
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Cannot assign TreeNode member `{member}`"
                        )));
                    }
                }
            }
            SubItemKind::Tab => {
                if low == "selected" {
                    if val.to_bool()? {
                        ctrl.selected_tab = item_idx;
                    }
                    return Ok(());
                }
                let tab = ctrl
                    .tabs
                    .get_mut(item_idx)
                    .ok_or_else(RuntimeError::subscript_out_of_range)?;
                match low.as_str() {
                    "caption" | "text" | "__default__" => tab.caption = val.to_vb_string(),
                    "key" => tab.key = val.to_vb_string(),
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Cannot assign Tab member `{member}`"
                        )));
                    }
                }
            }
            SubItemKind::StatusPanel => {
                let panel = ctrl
                    .status_panels
                    .get_mut(item_idx)
                    .ok_or_else(RuntimeError::subscript_out_of_range)?;
                match low.as_str() {
                    "text" | "__default__" => panel.text = val.to_vb_string(),
                    "key" => panel.key = val.to_vb_string(),
                    "width" => panel.width = val.to_double()? as f32,
                    _ => {
                        return Err(RuntimeError::invalid_proc_call(format!(
                            "Cannot assign Panel member `{member}`"
                        )));
                    }
                }
            }
            SubItemKind::DataGridColumn => match low.as_str() {
                "caption" | "text" | "__default__" => {
                    let s = val.to_vb_string();
                    if item_idx < ctrl.grid.col_captions.len() {
                        ctrl.grid.col_captions[item_idx] = s.clone();
                    }
                    ctrl.grid.set_cell(0, item_idx, s);
                }
                "width" => {
                    if item_idx >= ctrl.grid.col_widths.len() {
                        ctrl.grid.col_widths.resize(item_idx + 1, 96.0);
                    }
                    ctrl.grid.col_widths[item_idx] = val.to_double()? as f32;
                }
                _ => {
                    return Err(RuntimeError::invalid_proc_call(format!(
                        "Cannot assign DataGrid Column member `{member}`"
                    )));
                }
            },
            SubItemKind::DataRecordset | SubItemKind::DataField => unreachable!(),
        }
        Ok(())
    }

    fn set_member(
        &mut self,
        obj: Variant,
        member: &str,
        indices: Vec<Variant>,
        val: Variant,
        host: &mut dyn RuntimeHost,
    ) -> Result<(), RuntimeError> {
        if let Variant::Udt(udt) = obj {
            udt.borrow_mut()
                .fields
                .insert(member.to_ascii_lowercase(), val);
            return Ok(());
        }
        let Variant::Object(Some(obj_ref)) = obj else {
            return Err(RuntimeError::object_required());
        };
        let low = member.to_ascii_lowercase();
        match obj_ref {
            ObjectRef::ErrObj => match low.as_str() {
                "number" => self.err.number = val.to_i64()?,
                "description" => self.err.description = val.to_vb_string(),
                "source" => self.err.source = val.to_vb_string(),
                _ => {}
            },
            ObjectRef::ConsoleObj => {
                if low == "exitcode" {
                    self.exit_code = val.to_long()?;
                }
            }
            ObjectRef::Class(inst) => {
                let class_name = inst.borrow().class_name.clone();
                if let Some(pid) = self
                    .find_class_proc(&class_name, member, ProcKind::PropertyLet)
                    .or_else(|| self.find_class_proc(&class_name, member, ProcKind::PropertySet))
                {
                    let mut args = indices;
                    args.push(val);
                    self.run_proc(pid, args, Some(ObjectRef::Class(inst)), host)?;
                    return Ok(());
                }
                self.update_withevents_binding(Some(&ObjectRef::Class(inst.clone())), member, &val);
                if let Some(old) = inst.borrow_mut().fields.insert(low, val) {
                    self.maybe_terminate_class(old, host);
                }
            }
            ObjectRef::Module(mname) => {
                if let Some(pid) = self.bundle.procs.iter().find(|p| {
                    matches!(&p.owner, ProcOwner::Module(m) if m.eq_ignore_ascii_case(&mname))
                        && p.name.eq_ignore_ascii_case(member)
                        && matches!(p.kind, ProcKind::PropertyLet | ProcKind::PropertySet)
                }).map(|p| p.id) {
                    let mut args = indices;
                    args.push(val);
                    self.run_proc(pid, args, None, host)?;
                    return Ok(());
                }
                let has_var = self
                    .bundle
                    .modules
                    .iter()
                    .find(|m| m.name.eq_ignore_ascii_case(&mname))
                    .is_some_and(|m| m.vars.iter().any(|v| v.name.eq_ignore_ascii_case(member)));
                if has_var {
                    if let Some(old) = self.globals.insert(low, val) {
                        self.maybe_terminate_class(old, host);
                    }
                    return Ok(());
                }
                return Err(RuntimeError::invalid_proc_call(format!(
                    "Cannot assign module member `{mname}.{member}`"
                )));
            }
            ObjectRef::Form(fname) => {
                if let Some(pid) = self
                    .bundle
                    .procs
                    .iter()
                    .find(|p| {
                        matches!(&p.owner, ProcOwner::Form(f) if f.eq_ignore_ascii_case(&fname))
                            && p.name.eq_ignore_ascii_case(member)
                            && matches!(p.kind, ProcKind::PropertyLet | ProcKind::PropertySet)
                    })
                    .map(|p| p.id)
                {
                    let mut args = indices;
                    args.push(val);
                    self.run_proc(pid, args, Some(ObjectRef::Form(fname)), host)?;
                    return Ok(());
                }
                let has_field = self
                    .form(&fname)
                    .is_some_and(|f| f.fields.contains_key(&low));
                if has_field {
                    self.update_withevents_binding(
                        Some(&ObjectRef::Form(fname.clone())),
                        member,
                        &val,
                    );
                    let old = self
                        .form_mut(&fname)
                        .and_then(|f| f.fields.insert(low, val));
                    if let Some(old_val) = old {
                        self.maybe_terminate_class(old_val, host);
                    }
                } else {
                    let form = self
                        .form_mut(&fname)
                        .ok_or_else(RuntimeError::object_not_set)?;
                    form.set_prop(member, val)?;
                }
            }
            ObjectRef::ControlSubItem {
                form_name,
                control_id,
                kind,
                item_idx,
            } => {
                self.set_subitem_member(&form_name, control_id, kind, item_idx, member, &indices, val)?;
            }
            ObjectRef::Control {
                form_name,
                control_name,
                index,
            } => {
                let (ctrl_id, ctrl_type, prev_text) = {
                    let form = self
                        .forms
                        .iter_mut()
                        .find(|f| f.name.eq_ignore_ascii_case(&form_name))
                        .ok_or_else(RuntimeError::object_not_set)?;
                    let cidx = form
                        .find_control_idx(&control_name, index)
                        .ok_or_else(RuntimeError::object_not_set)?;
                    let cid = form.controls[cidx].id;
                    let ctype = form.controls[cidx].control_type.to_ascii_lowercase();
                    let ptext = form.controls[cidx].get_str("text");

                    if low == "list" && !indices.is_empty() {
                        let pos = indices[0].to_long()? as usize;
                        let ctrl = &mut form.controls[cidx];
                        if pos >= ctrl.list_items.len() {
                            return Err(RuntimeError::subscript_out_of_range());
                        }
                        ctrl.list_items[pos] = val.to_vb_string();
                        return Ok(());
                    }
                    if low == "textmatrix" && indices.len() >= 2 {
                        let r = indices[0].to_i64()?.max(0) as usize;
                        let c = indices[1].to_i64()?.max(0) as usize;
                        form.controls[cidx].grid.set_cell(r, c, val.to_vb_string());
                        let rows = form.controls[cidx].grid.rows as i32;
                        let cols = form.controls[cidx].grid.cols as i32;
                        form.controls[cidx].props.insert("rows".to_string(), Variant::Long(rows));
                        form.controls[cidx].props.insert("cols".to_string(), Variant::Long(cols));
                        return Ok(());
                    }
                    if low == "colwidth" && !indices.is_empty() {
                        let c = indices[0].to_i64()?.max(0) as usize;
                        let w = val.to_double()? as f32;
                        let ctrl = &mut form.controls[cidx];
                        if c >= ctrl.grid.col_widths.len() {
                            ctrl.grid.col_widths.resize(c + 1, 96.0);
                        }
                        ctrl.grid.col_widths[c] = w;
                        return Ok(());
                    }
                    if low == "selecteditem" {
                        let ctrl = &mut form.controls[cidx];
                        match val {
                            Variant::Object(Some(ObjectRef::ControlSubItem { kind: SubItemKind::ListItem, item_idx, .. })) => {
                                ctrl.list_view.selected_idx = Some(item_idx);
                            }
                            Variant::Object(Some(ObjectRef::ControlSubItem { kind: SubItemKind::TreeNode, item_idx, .. })) => {
                                ctrl.tree_view.selected_id = Some(item_idx);
                            }
                            Variant::Object(Some(ObjectRef::ControlSubItem { kind: SubItemKind::Tab, item_idx, .. })) => {
                                ctrl.selected_tab = item_idx;
                            }
                            Variant::Object(None) => {
                                ctrl.list_view.selected_idx = None;
                                ctrl.tree_view.selected_id = None;
                            }
                            _ => {}
                        }
                        return Ok(());
                    }
                    // OptionButton mutual exclusion inside same parent container
                    let is_opt_true = ctype == "vb.optionbutton"
                        && low == "value"
                        && val.to_bool().unwrap_or(false);
                    if is_opt_true {
                        let parent = form.controls[cidx].parent_name.clone();
                        for other in &mut form.controls {
                            if other.id != cid
                                && other.control_type.eq_ignore_ascii_case("VB.OptionButton")
                                && other.parent_name == parent
                            {
                                let _ = other.set_prop("value", Variant::Bool(false));
                            }
                        }
                    }
                    form.controls[cidx].set_prop(member, val.clone())?;
                    if ctype == "inetctlsobjects.inet" || ctype == "inet" {
                        let st = self.net.inets.entry((form_name.to_ascii_lowercase(), cid)).or_default();
                        sync_inet_from_ctrl(st, &form.controls[cidx]);
                    } else if ctype == "mswinsocklib.winsock" || ctype == "winsock" {
                        let ws = self.net.winsocks.entry((form_name.to_ascii_lowercase(), cid)).or_default();
                        sync_winsock_from_ctrl(ws, &form.controls[cidx]);
                    } else if is_data_control(&ctype) {
                        let ds = self.data.sources.entry((form_name.to_ascii_lowercase(), cid)).or_default();
                        ds.config = data_config_from_ctrl(&form.controls[cidx]);
                        ds.backend = detect_backend(&ds.config);
                    } else if matches!(low.as_str(), "text" | "value" | "caption" | "__default__")
                        && !form.controls[cidx].get_str("datasource").is_empty()
                        && !form.controls[cidx].get_str("datafield").is_empty()
                    {
                        self.dirty_bound_controls
                            .insert((form_name.to_ascii_lowercase(), cid));
                    }
                    (cid, ctype, ptext)
                };

                if ctrl_type == "vb.textbox" && (low == "text" || low == "__default__") {
                    let new_text = val.to_vb_string();
                    if new_text != prev_text {
                        let gk = (form_name.to_ascii_lowercase(), ctrl_id);
                        if self.in_change_guard.insert(gk.clone()) {
                            let res = self.fire_control_event(
                                &form_name,
                                &control_name,
                                index,
                                "Change",
                                Vec::new(),
                                host,
                            );
                            self.in_change_guard.remove(&gk);
                            res?;
                        }
                    }
                } else if ctrl_type == "vb.commandbutton"
                    && low == "value"
                    && val.to_bool().unwrap_or(false)
                {
                    self.fire_control_event(
                        &form_name,
                        &control_name,
                        index,
                        "Click",
                        Vec::new(),
                        host,
                    )?;
                }
            }
            _ => {
                return Err(RuntimeError::invalid_proc_call(format!(
                    "Cannot assign member `{member}`"
                )));
            }
        }
        Ok(())
    }

    pub fn load_control_array_element(
        &mut self,
        form_name: &str,
        control_name: &str,
        new_index: i64,
    ) -> Result<(), RuntimeError> {
        let form = self
            .form_mut(form_name)
            .ok_or_else(RuntimeError::object_not_set)?;
        if form.find_control_idx(control_name, Some(new_index)).is_some() {
            return Err(RuntimeError::new(360, "Object already loaded"));
        }
        let template_idx = form
            .find_control_idx(control_name, None)
            .ok_or_else(RuntimeError::object_not_set)?;
        let next_id = form.controls.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        let mut cloned: RuntimeControl = form.controls[template_idx].clone();
        cloned.id = next_id;
        cloned.index = Some(new_index);
        cloned.loaded_dynamically = true;
        cloned.props.insert("visible".to_string(), Variant::Bool(false));
        form.controls.push(cloned);
        Ok(())
    }

    // File I/O
    fn file_open(&mut self, path: &str, mode: FileOpenMode, fnum: i64) -> Result<(), RuntimeError> {
        if self.files.contains_key(&fnum) {
            return Err(RuntimeError::new(55, "File already open"));
        }
        let handle = match mode {
            FileOpenMode::Input | FileOpenMode::Binary | FileOpenMode::Random => {
                let f = File::open(path).map_err(|_| RuntimeError::file_not_found(path))?;
                OpenFileHandle::Reader(BufReader::new(f))
            }
            FileOpenMode::Output => {
                let f = File::create(path)
                    .map_err(|e| RuntimeError::new(75, format!("Cannot create {path}: {e}")))?;
                OpenFileHandle::Writer(f)
            }
            FileOpenMode::Append => {
                let f = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .map_err(|e| RuntimeError::new(75, format!("Cannot append {path}: {e}")))?;
                OpenFileHandle::Writer(f)
            }
        };
        self.files.insert(fnum, handle);
        Ok(())
    }

    fn file_print(
        &mut self,
        fnum: i64,
        vals: &[Variant],
        trailing_semicolon: bool,
    ) -> Result<(), RuntimeError> {
        let Some(OpenFileHandle::Writer(f)) = self.files.get_mut(&fnum) else {
            return Err(RuntimeError::new(52, "Bad file name or number"));
        };
        let line: String = vals.iter().map(Variant::to_vb_string).collect::<Vec<_>>().join("");
        if trailing_semicolon {
            write!(f, "{line}").map_err(|e| RuntimeError::new(57, format!("I/O error: {e}")))?;
        } else {
            writeln!(f, "{line}").map_err(|e| RuntimeError::new(57, format!("I/O error: {e}")))?;
        }
        Ok(())
    }

    fn file_write(&mut self, fnum: i64, vals: &[Variant]) -> Result<(), RuntimeError> {
        let Some(OpenFileHandle::Writer(f)) = self.files.get_mut(&fnum) else {
            return Err(RuntimeError::new(52, "Bad file name or number"));
        };
        let parts: Vec<String> = vals
            .iter()
            .map(|v| match v {
                Variant::String(s) => format!("\"{s}\""),
                Variant::Bool(true) => "#TRUE#".to_string(),
                Variant::Bool(false) => "#FALSE#".to_string(),
                other => other.to_vb_string(),
            })
            .collect();
        writeln!(f, "{}", parts.join(","))
            .map_err(|e| RuntimeError::new(57, format!("I/O error: {e}")))?;
        Ok(())
    }

    fn file_line_input(&mut self, fnum: i64) -> Result<String, RuntimeError> {
        let Some(OpenFileHandle::Reader(reader)) = self.files.get_mut(&fnum) else {
            return Err(RuntimeError::new(52, "Bad file name or number"));
        };
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| RuntimeError::new(57, format!("I/O error: {e}")))?;
        if n == 0 {
            return Err(RuntimeError::new(62, "Input past end of file"));
        }
        Ok(line.trim_end_matches(['\r', '\n']).to_string())
    }

    fn file_input_value(&mut self, fnum: i64) -> Result<Variant, RuntimeError> {
        let line = self.file_line_input(fnum)?;
        let trimmed = line.trim();
        if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
            return Ok(Variant::String(trimmed[1..trimmed.len() - 1].to_string()));
        }
        if let Ok(n) = trimmed.parse::<i64>() {
            return Ok(Variant::Long(n as i32));
        }
        if let Ok(f) = trimmed.parse::<f64>() {
            return Ok(Variant::Double(f));
        }
        Ok(Variant::String(trimmed.to_string()))
    }
}

struct VmStdlibCtx<'a> {
    vm: &'a mut Vm,
    host: &'a mut dyn RuntimeHost,
}

impl StdlibRuntimeContext for VmStdlibCtx<'_> {
    fn msg_box(&mut self, prompt: &str, buttons: i64, title: &str) -> i64 {
        self.host.msg_box(prompt, buttons, title)
    }

    fn input_box(&mut self, prompt: &str, title: &str, default: &str) -> String {
        self.host.input_box(prompt, title, default)
    }

    fn do_events(&mut self) {
        let now = std::time::Instant::now();
        let delta_ms = self
            .vm
            .last_doevents_tick
            .map(|prev| now.duration_since(prev).as_secs_f64() * 1000.0)
            .unwrap_or(16.0);
        self.vm.last_doevents_tick = Some(now);
        let _ = self.vm.tick_timers(delta_ms, self.host);
        self.host.do_events();
    }

    fn beep(&mut self) {
        self.host.beep();
    }

    fn free_file(&self) -> i64 {
        let mut n = 1i64;
        while self.vm.files.contains_key(&n) {
            n += 1;
        }
        n
    }

    fn file_eof(&self, file_num: i64) -> Result<bool, RuntimeError> {
        let Some(handle) = self.vm.files.get(&file_num) else {
            return Err(RuntimeError::new(52, "Bad file name or number"));
        };
        match handle {
            OpenFileHandle::Writer(_) => Ok(true),
            OpenFileHandle::Reader(reader) => Ok(reader.buffer().is_empty() && {
                let inner = reader.get_ref();
                let cur = inner
                    .try_clone()
                    .and_then(|mut f| f.stream_position())
                    .unwrap_or(0);
                let len = inner.metadata().map(|m| m.len()).unwrap_or(0);
                cur >= len
            }),
        }
    }

    fn file_lof(&self, file_num: i64) -> Result<i64, RuntimeError> {
        let Some(handle) = self.vm.files.get(&file_num) else {
            return Err(RuntimeError::new(52, "Bad file name or number"));
        };
        let len = match handle {
            OpenFileHandle::Reader(r) => r.get_ref().metadata().map(|m| m.len()).unwrap_or(0),
            OpenFileHandle::Writer(f) => f.metadata().map(|m| m.len()).unwrap_or(0),
        };
        Ok(len as i64)
    }

    fn next_rnd(&mut self, seed_arg: Option<f64>) -> f64 {
        if let Some(s) = seed_arg {
            if s < 0.0 {
                self.vm.rng_state = s.to_bits() ^ 0x5DEECE66D;
            } else if s == 0.0 {
                return ((self.vm.rng_state >> 16) as f64) / (u32::MAX as f64);
            }
        }
        self.vm.rng_state = self
            .vm
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.vm.rng_state >> 32) as f64) / (u32::MAX as f64)
    }

    fn randomize(&mut self, seed: Option<f64>) {
        if let Some(s) = seed {
            self.vm.rng_state = s.to_bits();
        } else {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as u64)
                .unwrap_or(1234567);
            self.vm.rng_state = nanos;
        }
    }

    fn last_dir_query(&mut self, pattern: Option<&str>, _attrs: i64) -> String {
        if let Some(pat) = pattern {
            self.vm.dir_entries.clear();
            let p = std::path::Path::new(pat);
            let parent = p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
            let file_pat = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "*".to_string());
            if let Ok(rd) = std::fs::read_dir(parent) {
                let mut list: Vec<String> = rd
                    .filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let nm = e.file_name().to_string_lossy().to_string();
                        if crate::value::vb_like(&nm, &file_pat, CompareMode::Text) {
                            Some(nm)
                        } else {
                            None
                        }
                    })
                    .collect();
                list.sort();
                self.vm.dir_entries.extend(list);
            }
        }
        self.vm.dir_entries.pop_front().unwrap_or_default()
    }

    fn command_line(&self) -> String {
        self.vm.command_args.join(" ")
    }
}

// Keep unused Seek import happy if needed in file_eof
fn _keep_seek_trait<T: Seek>(_t: &mut T) -> std::io::Result<u64> {
    _t.stream_position()
}

fn write_root_byref_args(entry_proc: &CompiledProc, popped: &Frame, args: &mut [Variant]) {
    for (i, p) in entry_proc.params.iter().enumerate() {
        if p.by_ref && i < args.len() {
            args[i] = popped.locals[p.slot].clone();
        }
    }
}

fn resolve_key_or_one_based<'a>(
    key: &Variant,
    len: usize,
    get_key: impl Fn(usize) -> &'a str,
) -> Result<usize, RuntimeError> {
    match key {
        Variant::String(k) => {
            for i in 0..len {
                if !get_key(i).is_empty() && get_key(i).eq_ignore_ascii_case(k) {
                    return Ok(i);
                }
            }
            if let Ok(n) = k.trim().parse::<i64>()
                && n >= 1
                && (n as usize) <= len
            {
                return Ok((n - 1) as usize);
            }
            Err(RuntimeError::invalid_proc_call(format!(
                "Element `{k}` not found"
            )))
        }
        other => {
            let idx = other.to_i64()?;
            if idx < 1 || (idx as usize) > len {
                return Err(RuntimeError::subscript_out_of_range());
            }
            Ok((idx - 1) as usize)
        }
    }
}

fn resolve_subcollection_item(
    ctrl: &RuntimeControl,
    form_name: &str,
    kind: SubCollectionKind,
    key: &Variant,
) -> Result<Variant, RuntimeError> {
    let (item_kind, item_idx) = match kind {
        SubCollectionKind::ListItems => {
            let idx = resolve_key_or_one_based(key, ctrl.list_view.items.len(), |i| {
                &ctrl.list_view.items[i].key
            })?;
            (SubItemKind::ListItem, idx)
        }
        SubCollectionKind::ColumnHeaders => {
            let idx = resolve_key_or_one_based(key, ctrl.list_view.columns.len(), |i| {
                &ctrl.list_view.columns[i].key
            })?;
            (SubItemKind::ColumnHeader, idx)
        }
        SubCollectionKind::TreeNodes => {
            let idx = resolve_key_or_one_based(key, ctrl.tree_view.nodes.len(), |i| {
                &ctrl.tree_view.nodes[i].key
            })?;
            (SubItemKind::TreeNode, ctrl.tree_view.nodes[idx].id)
        }
        SubCollectionKind::Tabs => {
            let idx = resolve_key_or_one_based(key, ctrl.tabs.len(), |i| &ctrl.tabs[i].key)?;
            (SubItemKind::Tab, idx)
        }
        SubCollectionKind::StatusPanels => {
            let idx = resolve_key_or_one_based(key, ctrl.status_panels.len(), |i| {
                &ctrl.status_panels[i].key
            })?;
            (SubItemKind::StatusPanel, idx)
        }
        SubCollectionKind::DataGridColumns => {
            let col = key.to_i64()?;
            if col < 0 || (col as usize) >= ctrl.grid.cols {
                return Err(RuntimeError::subscript_out_of_range());
            }
            (SubItemKind::DataGridColumn, col as usize)
        }
        SubCollectionKind::RecordsetFields => {
            return Err(RuntimeError::invalid_proc_call("Fields indexed via DataSource"));
        }
    };
    Ok(Variant::Object(Some(ObjectRef::ControlSubItem {
        form_name: form_name.to_string(),
        control_id: ctrl.id,
        kind: item_kind,
        item_idx,
    })))
}

fn sync_inet_from_ctrl(st: &mut crate::net::InetState, ctrl: &RuntimeControl) {
    let url = ctrl.get_str("url");
    if !url.is_empty() {
        st.url = url;
    }
    st.protocol = ctrl.get_i64("protocol", st.protocol);
    st.access_type = ctrl.get_i64("accesstype", st.access_type);
    st.remote_host = ctrl.get_str("remotehost");
    let rp = ctrl.get_i64("remoteport", st.remote_port as i64);
    if rp > 0 {
        st.remote_port = rp as u16;
    }
    st.user_name = ctrl.get_str("username");
    st.password = ctrl.get_str("password");
    st.proxy = ctrl.get_str("proxy");
    let to = ctrl.get_i64("requesttimeout", st.timeout_secs as i64);
    if to > 0 {
        st.timeout_secs = to as u64;
    }
}

fn sync_winsock_from_ctrl(ws: &mut crate::net::WinsockState, ctrl: &RuntimeControl) {
    ws.protocol = ctrl.get_i64("protocol", ws.protocol);
    let lp = ctrl.get_i64("localport", ws.local_port as i64);
    if lp >= 0 && ws.state == 0 {
        ws.local_port = lp as u16;
    }
    let rh = ctrl.get_str("remotehost");
    if !rh.is_empty() {
        ws.remote_host = rh;
    }
    let rp = ctrl.get_i64("remoteport", ws.remote_port as i64);
    if rp > 0 {
        ws.remote_port = rp as u16;
    }
}

fn is_data_control(control_type: &str) -> bool {
    matches!(
        control_type.to_ascii_lowercase().as_str(),
        "vb.data" | "data" | "msadodclib.adodc" | "adodc"
    )
}

fn data_config_from_ctrl(ctrl: &RuntimeControl) -> DataConfig {
    DataConfig {
        connect: ctrl.get_str("connect"),
        connection_string: ctrl.get_str("connectionstring"),
        database_name: ctrl.get_str("databasename"),
        record_source: ctrl.get_str("recordsource"),
        headers: ctrl.get_str("headers"),
        method: ctrl.get_str("method"),
        user_name: ctrl.get_str("username"),
        password: ctrl.get_str("password"),
        read_only: ctrl.get_bool("readonly", false),
        bof_action: ctrl.get_i64("bofaction", 0),
        eof_action: ctrl.get_i64("eofaction", 0),
    }
}
