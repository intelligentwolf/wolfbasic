use crate::project::{IdeProject, list_procs};
use crate::properties::specs_for_type;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Keyword,
    Function,
    Property,
    Method,
    Control,
    Variable,
    Module,
    Class,
    Constant,
    Field,
}

impl CompletionKind {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Keyword => "KW",
            Self::Function => "FN",
            Self::Property => "PR",
            Self::Method => "MT",
            Self::Control => "CT",
            Self::Variable => "VR",
            Self::Module => "MD",
            Self::Class => "CL",
            Self::Constant => "CN",
            Self::Field => "FD",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionItem {
    pub label: String,
    pub insert: String,
    pub kind: CompletionKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionTrigger {
    pub start_char: usize,
    pub end_char: usize,
    pub prefix: String,
    pub qualifier: Option<String>,
    pub is_bang: bool,
}

pub struct EditorCompletionContext<'a> {
    pub project: &'a IdeProject,
    pub active_form_idx: Option<usize>,
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'
}

fn is_in_comment_or_string(chars: &[char], cursor_char: usize) -> bool {
    let mut in_string = false;
    let mut in_comment = false;
    let mut i = 0usize;
    let limit = cursor_char.min(chars.len());
    while i < limit {
        let ch = chars[i];
        if ch == '\n' {
            in_string = false;
            in_comment = false;
            i += 1;
            continue;
        }
        if in_comment {
            i += 1;
            continue;
        }
        if in_string {
            if ch == '"' {
                if i + 1 < limit && chars[i + 1] == '"' {
                    i += 2;
                    continue;
                }
                in_string = false;
            }
            i += 1;
            continue;
        }
        if ch == '\'' {
            in_comment = true;
            i += 1;
            continue;
        }
        if ch == '"' {
            in_string = true;
        }
        i += 1;
    }
    in_string || in_comment
}

/// Detects an identifier, `.` member, or `!` bang completion trigger at `cursor_char`.
pub fn detect_trigger(
    code: &str,
    cursor_char: usize,
    force_open: bool,
) -> Option<CompletionTrigger> {
    let chars: Vec<char> = code.chars().collect();
    let cur = cursor_char.min(chars.len());
    if is_in_comment_or_string(&chars, cur) {
        return None;
    }

    let mut start = cur;
    while start > 0 && is_ident_char(chars[start - 1]) {
        start -= 1;
    }
    let prefix: String = chars[start..cur].iter().collect();

    if start > 0 && (chars[start - 1] == '.' || chars[start - 1] == '!') {
        let is_bang = chars[start - 1] == '!';
        let mut q_start = start - 1;
        while q_start > 0
            && (is_ident_char(chars[q_start - 1]) || chars[q_start - 1] == '.')
        {
            q_start -= 1;
        }
        let qual: String = chars[q_start..start - 1].iter().collect();
        let qual_trimmed = qual.trim_matches('.').to_string();
        if !qual_trimmed.is_empty() {
            return Some(CompletionTrigger {
                start_char: start,
                end_char: cur,
                prefix,
                qualifier: Some(qual_trimmed),
                is_bang,
            });
        }
    }

    if prefix.chars().count() >= 2 || force_open {
        return Some(CompletionTrigger {
            start_char: start,
            end_char: cur,
            prefix,
            qualifier: None,
            is_bang: false,
        });
    }

    None
}

/// Computes ranked, deduplicated completions for the caret position inside `code`.
pub fn compute_completions(
    code: &str,
    cursor_char: usize,
    ctx: &EditorCompletionContext<'_>,
    force_open: bool,
) -> Option<(CompletionTrigger, Vec<CompletionItem>)> {
    let trigger = detect_trigger(code, cursor_char, force_open)?;
    let mut raw = Vec::new();
    let decls = extract_code_decls(code);

    if trigger.is_bang {
        collect_bang_fields(ctx, &mut raw);
    } else if let Some(ref qual) = trigger.qualifier {
        collect_qualified_members(qual, &decls, ctx, &mut raw);
    } else {
        collect_general_items(code, &decls, ctx, &mut raw);
    }

    let items = filter_and_rank(raw, &trigger.prefix);
    if items.is_empty() && !force_open {
        return None;
    }
    Some((trigger, items))
}

/// Replaces `trigger.start_char..trigger.end_char` with `item.insert` and returns the new char cursor index.
pub fn apply_completion(
    code: &mut String,
    trigger: &CompletionTrigger,
    item: &CompletionItem,
) -> usize {
    let start_byte = char_to_byte_idx(code, trigger.start_char);
    let end_byte = char_to_byte_idx(code, trigger.end_char).max(start_byte);
    code.replace_range(start_byte..end_byte, &item.insert);
    trigger.start_char + item.insert.chars().count()
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

struct CodeDecls {
    vars: Vec<(String, Option<String>)>,
    consts: Vec<String>,
    var_types: HashMap<String, String>,
}

fn extract_code_decls(code: &str) -> CodeDecls {
    let mut vars = Vec::new();
    let mut consts = Vec::new();
    let mut var_types = HashMap::new();

    for line in code.lines() {
        let trimmed = line.trim();
        let low = trimmed.to_ascii_lowercase();
        if trimmed.is_empty() || trimmed.starts_with('\'') {
            continue;
        }
        // Extract Sub / Function / Property parameter names and types
        if (low.starts_with("private sub ")
            || low.starts_with("public sub ")
            || low.starts_with("sub ")
            || low.starts_with("private function ")
            || low.starts_with("public function ")
            || low.starts_with("function ")
            || low.starts_with("private property ")
            || low.starts_with("public property ")
            || low.starts_with("property "))
            && let (Some(open), Some(close)) = (trimmed.find('('), trimmed.rfind(')'))
            && close > open
        {
            for param in trimmed[open + 1..close].split(',') {
                parse_var_part(param, &mut vars, &mut var_types);
            }
            continue;
        }

        for kw in [
            "dim ",
            "private ",
            "public ",
            "global ",
            "static ",
        ] {
            if let Some(rest_low) = low.strip_prefix(kw) {
                let rest = &trimmed[trimmed.len() - rest_low.len()..];
                let rest_after_we = if let Some(after) = rest_low.strip_prefix("withevents ") {
                    &rest[rest.len() - after.len()..]
                } else {
                    rest
                };
                if let Some(c_after) = rest_after_we.strip_prefix("Const ").or_else(|| {
                    if rest_after_we.to_ascii_lowercase().starts_with("const ") {
                        Some(&rest_after_we[6..])
                    } else {
                        None
                    }
                }) {
                    if let Some(cname) = c_after.split(['=', ' ', ':']).next()
                        && is_valid_ident(cname)
                    {
                        consts.push(cname.to_string());
                    }
                } else if !rest_low.starts_with("sub ")
                    && !rest_low.starts_with("function ")
                    && !rest_low.starts_with("property ")
                    && !rest_low.starts_with("event ")
                    && !rest_low.starts_with("declare ")
                    && !rest_low.starts_with("type ")
                    && !rest_low.starts_with("enum ")
                {
                    for part in rest_after_we.split(',') {
                        parse_var_part(part, &mut vars, &mut var_types);
                    }
                }
                break;
            }
        }
        if let Some(c_after) = low.strip_prefix("const ") {
            let orig = &trimmed[trimmed.len() - c_after.len()..];
            if let Some(cname) = orig.split(['=', ' ', ':']).next()
                && is_valid_ident(cname)
            {
                consts.push(cname.to_string());
            }
        }
    }

    CodeDecls {
        vars,
        consts,
        var_types,
    }
}

fn parse_var_part(
    part: &str,
    vars: &mut Vec<(String, Option<String>)>,
    var_types: &mut HashMap<String, String>,
) {
    let mut p = part.trim();
    for prefix in ["byval ", "byref ", "optional ", "paramarray "] {
        if p.to_ascii_lowercase().starts_with(prefix) {
            p = p[prefix.len()..].trim();
        }
    }
    let Some(name_raw) = p.split(['(', '=', ' ']).next() else {
        return;
    };
    let name = name_raw.trim();
    if !is_valid_ident(name) {
        return;
    }
    let mut ty_name: Option<String> = None;
    let p_low = p.to_ascii_lowercase();
    if let Some(as_idx) = p_low.find(" as ") {
        let mut after_as = p[as_idx + 4..].trim();
        if after_as.to_ascii_lowercase().starts_with("new ") {
            after_as = after_as[4..].trim();
        }
        if let Some(t) = after_as.split([' ', '*', '=']).next()
            && is_valid_ident(t)
        {
            ty_name = Some(t.to_string());
            var_types.insert(name.to_ascii_lowercase(), t.to_string());
        }
    }
    vars.push((name.to_string(), ty_name));
}

fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_') && chars.all(is_ident_char)
}

fn push_item(
    out: &mut Vec<CompletionItem>,
    label: impl Into<String>,
    kind: CompletionKind,
    detail: impl Into<String>,
) {
    let label = label.into();
    out.push(CompletionItem {
        insert: label.clone(),
        label,
        kind,
        detail: detail.into(),
    });
}

fn collect_bang_fields(ctx: &EditorCompletionContext<'_>, out: &mut Vec<CompletionItem>) {
    if let Some(fidx) = ctx.active_form_idx
        && let Some(form) = ctx.project.forms.get(fidx)
    {
        for c in &form.form.controls {
            if let Some(df) = c.get_str("DataField", "").split_whitespace().next()
                && !df.is_empty()
            {
                let ds = c.get_str("DataSource", "");
                let detail = if ds.is_empty() {
                    format!("Field ({})", c.name)
                } else {
                    format!("Field on {ds} ({})", c.name)
                };
                push_item(out, df, CompletionKind::Field, detail);
            }
        }
    }
}

fn collect_qualified_members(
    qual: &str,
    decls: &CodeDecls,
    ctx: &EditorCompletionContext<'_>,
    out: &mut Vec<CompletionItem>,
) {
    let q_low = qual.to_ascii_lowercase();

    // Chained `<dataCtrl>.Recordset` or direct `Recordset`
    if q_low == "recordset" || q_low.ends_with(".recordset") {
        for (name, kind, detail) in RECORDSET_MEMBERS {
            push_item(out, *name, *kind, *detail);
        }
        return;
    }

    match q_low.as_str() {
        "debug" => {
            push_item(out, "Print", CompletionKind::Method, "Print output to Immediate Window");
            push_item(out, "Assert", CompletionKind::Method, "Conditional runtime assertion");
            return;
        }
        "console" => {
            push_item(out, "WriteLine", CompletionKind::Method, "Write line to standard output (stdout)");
            push_item(out, "Write", CompletionKind::Method, "Write text to stdout without trailing newline");
            push_item(out, "Print", CompletionKind::Method, "Alias for WriteLine");
            push_item(out, "WriteError", CompletionKind::Method, "Write line to standard error (stderr)");
            push_item(out, "ReadLine", CompletionKind::Method, "Read a line from standard input (stdin) As String");
            push_item(out, "Clear", CompletionKind::Method, "Clear the console terminal buffer");
            push_item(out, "ArgCount", CompletionKind::Property, "Number of command-line arguments (Long)");
            push_item(out, "Arg", CompletionKind::Method, "Arg(Index) As String (0 = executable, 1..N = args)");
            push_item(out, "Env", CompletionKind::Method, "Env(Name) As String — read system environment variable");
            push_item(out, "ExitCode", CompletionKind::Property, "Process exit code returned on completion (Long)");
            push_item(out, "Sleep", CompletionKind::Method, "Sleep(Milliseconds) pause execution");
            push_item(out, "Quit", CompletionKind::Method, "Quit([ExitCode]) exit console application");
            return;
        }
        "err" => {
            push_item(out, "Number", CompletionKind::Property, "Last error number (Long)");
            push_item(out, "Description", CompletionKind::Property, "Last error description (String)");
            push_item(out, "Source", CompletionKind::Property, "Procedure where error occurred");
            push_item(out, "Clear", CompletionKind::Method, "Reset Err object");
            push_item(out, "Raise", CompletionKind::Method, "Raise(Number, [Source], [Description])");
            return;
        }
        "app" => {
            push_item(out, "Path", CompletionKind::Property, "Application folder path");
            push_item(out, "Title", CompletionKind::Property, "Application title");
            push_item(out, "EXEName", CompletionKind::Property, "Executable name");
            push_item(out, "Major", CompletionKind::Property, "Major version");
            push_item(out, "Minor", CompletionKind::Property, "Minor version");
            push_item(out, "Revision", CompletionKind::Property, "Revision version");
            return;
        }
        "screen" => {
            push_item(out, "ActiveForm", CompletionKind::Property, "Currently active Form");
            push_item(out, "ActiveControl", CompletionKind::Property, "Focused control");
            push_item(out, "MousePointer", CompletionKind::Property, "Global cursor override");
            push_item(out, "Width", CompletionKind::Property, "Screen width in twips");
            push_item(out, "Height", CompletionKind::Property, "Screen height in twips");
            return;
        }
        _ => {}
    }

    // Form (`Me`, `Form`, or named Form)
    let matched_form = if q_low == "me" || q_low == "form" {
        ctx.active_form_idx.and_then(|i| ctx.project.forms.get(i))
    } else {
        ctx.project
            .forms
            .iter()
            .find(|f| f.form.name.eq_ignore_ascii_case(qual))
    };
    if let Some(fentry) = matched_form {
        for spec in specs_for_type("VB.Form") {
            push_item(out, spec.key, CompletionKind::Property, spec.description);
        }
        for (m, d) in FORM_METHODS {
            push_item(out, *m, CompletionKind::Method, *d);
        }
        for c in &fentry.form.controls {
            push_item(out, &c.name, CompletionKind::Control, c.control_type.clone());
        }
        return;
    }

    // Control on active form
    if let Some(fidx) = ctx.active_form_idx
        && let Some(fentry) = ctx.project.forms.get(fidx)
        && let Some(ctrl) = fentry
            .form
            .controls
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(qual))
    {
        for spec in specs_for_type(&ctrl.control_type) {
            push_item(out, spec.key, CompletionKind::Property, spec.description);
        }
        for (m, kind, detail) in control_extra_members(&ctrl.control_type) {
            push_item(out, *m, *kind, *detail);
        }
        return;
    }

    // Project Standard Module (.bas)
    if let Some(mentry) = ctx
        .project
        .modules
        .iter()
        .find(|m| m.module.name.eq_ignore_ascii_case(qual))
    {
        for (pname, _) in list_procs(&mentry.module.code) {
            push_item(
                out,
                pname,
                CompletionKind::Method,
                format!("{}.bas procedure", mentry.module.name),
            );
        }
        let mdecls = extract_code_decls(&mentry.module.code);
        for (vn, vt) in mdecls.vars {
            push_item(
                out,
                vn,
                CompletionKind::Variable,
                vt.unwrap_or_else(|| "Variant".to_string()),
            );
        }
        for cn in mdecls.consts {
            push_item(out, cn, CompletionKind::Constant, "Module constant");
        }
        return;
    }

    // Variable typed as a project Class Module (.cls) or direct class name
    let class_name = decls
        .var_types
        .get(&q_low)
        .map(String::as_str)
        .unwrap_or(qual);
    if let Some(centry) = ctx
        .project
        .classes
        .iter()
        .find(|c| c.module.name.eq_ignore_ascii_case(class_name))
    {
        for (pname, _) in list_procs(&centry.module.code) {
            push_item(
                out,
                pname,
                CompletionKind::Method,
                format!("{} member", centry.module.name),
            );
        }
        let cdecls = extract_code_decls(&centry.module.code);
        for (vn, vt) in cdecls.vars {
            push_item(
                out,
                vn,
                CompletionKind::Property,
                vt.unwrap_or_else(|| "Class field".to_string()),
            );
        }
    }
}

fn collect_general_items(
    code: &str,
    decls: &CodeDecls,
    ctx: &EditorCompletionContext<'_>,
    out: &mut Vec<CompletionItem>,
) {
    for (vname, vty) in &decls.vars {
        push_item(
            out,
            vname,
            CompletionKind::Variable,
            vty.as_deref().unwrap_or("Local / module variable"),
        );
    }
    for cname in &decls.consts {
        push_item(out, cname, CompletionKind::Constant, "Const");
    }
    for (pname, _) in list_procs(code) {
        push_item(out, pname, CompletionKind::Method, "Procedure in current module");
    }

    if let Some(fidx) = ctx.active_form_idx
        && let Some(fentry) = ctx.project.forms.get(fidx)
    {
        for c in &fentry.form.controls {
            push_item(out, &c.name, CompletionKind::Control, c.control_type.clone());
        }
    }

    for f in &ctx.project.forms {
        push_item(out, &f.form.name, CompletionKind::Module, "Form");
    }
    for m in &ctx.project.modules {
        push_item(out, &m.module.name, CompletionKind::Module, "Standard Module (.bas)");
    }
    for c in &ctx.project.classes {
        push_item(out, &c.module.name, CompletionKind::Class, "Class Module (.cls)");
    }

    for (name, detail) in GLOBAL_OBJECTS {
        push_item(out, *name, CompletionKind::Control, *detail);
    }
    for (name, sig) in VB_BUILTINS {
        push_item(out, *name, CompletionKind::Function, *sig);
    }
    for kw in VB_KEYWORDS {
        push_item(out, *kw, CompletionKind::Keyword, "VB6 keyword");
    }
    for (cn, desc) in VB_CONSTANTS {
        push_item(out, *cn, CompletionKind::Constant, *desc);
    }
}

fn filter_and_rank(raw: Vec<CompletionItem>, prefix: &str) -> Vec<CompletionItem> {
    let pre_low = prefix.to_ascii_lowercase();
    let mut seen = HashSet::new();
    let mut starts = Vec::new();
    let mut contains = Vec::new();

    for item in raw {
        let low = item.label.to_ascii_lowercase();
        if !pre_low.is_empty() && !low.contains(&pre_low) {
            continue;
        }
        if !seen.insert(low.clone()) {
            continue;
        }
        if pre_low.is_empty() || low.starts_with(&pre_low) {
            starts.push(item);
        } else {
            contains.push(item);
        }
    }

    starts.sort_by_key(|a| a.label.to_ascii_lowercase());
    contains.sort_by_key(|a| a.label.to_ascii_lowercase());
    starts.extend(contains);
    starts.truncate(60);
    starts
}

fn control_extra_members(control_type: &str) -> &'static [(&'static str, CompletionKind, &'static str)] {
    match control_type.to_ascii_lowercase().as_str() {
        "vb.data" | "data" | "msadodclib.adodc" | "adodc" => &[
            ("Refresh", CompletionKind::Method, "Re-query backend and sync bound controls"),
            ("UpdateRecord", CompletionKind::Method, "Save current edits to backend"),
            ("UpdateControls", CompletionKind::Method, "Reload bound controls from current row"),
            ("Execute", CompletionKind::Method, "Execute(sql) write SQL on SQLite/MariaDB"),
            ("ExecuteSql", CompletionKind::Method, "ExecuteSql(sql) write SQL on SQLite/MariaDB"),
            ("Recordset", CompletionKind::Property, "Bound Recordset object"),
            ("LastError", CompletionKind::Property, "Last data backend error message"),
        ],
        "msflexgridlib.msflexgrid" | "msflexgrid" => &[
            ("AddItem", CompletionKind::Method, "AddItem(Item, [Index])"),
            ("RemoveItem", CompletionKind::Method, "RemoveItem(Index)"),
            ("Clear", CompletionKind::Method, "Clear non-fixed cells"),
            ("TextMatrix", CompletionKind::Property, "TextMatrix(Row, Col)"),
            ("ColWidth", CompletionKind::Property, "ColWidth(Col)"),
            ("Row", CompletionKind::Property, "Active cell row"),
            ("Col", CompletionKind::Property, "Active cell column"),
            ("Text", CompletionKind::Property, "Active cell text"),
        ],
        "msdatagridlib.datagrid" | "datagrid" => &[
            ("Refresh", CompletionKind::Method, "Refresh grid contents"),
            ("ClearFields", CompletionKind::Method, "Clear grid bindings"),
            ("Row", CompletionKind::Property, "Active grid row"),
            ("Col", CompletionKind::Property, "Active grid column"),
            ("Text", CompletionKind::Property, "Active cell text"),
        ],
        "mscomctllib.listview" | "listview" => &[
            ("ListItems", CompletionKind::Property, "ListView items collection"),
            ("ColumnHeaders", CompletionKind::Property, "Column headers collection"),
            ("SelectedItem", CompletionKind::Property, "Currently selected ListItem"),
            ("Refresh", CompletionKind::Method, "Repaint ListView"),
        ],
        "mscomctllib.treeview" | "treeview" => &[
            ("Nodes", CompletionKind::Property, "TreeView nodes collection"),
            ("SelectedItem", CompletionKind::Property, "Currently selected Node"),
            ("Refresh", CompletionKind::Method, "Repaint TreeView"),
        ],
        "mscomctllib.tabstrip" | "tabstrip" => &[
            ("Tabs", CompletionKind::Property, "Tabs collection"),
            ("SelectedItem", CompletionKind::Property, "Currently active Tab"),
        ],
        "mscomctllib.statusbar" | "statusbar" => &[
            ("Panels", CompletionKind::Property, "StatusBar panels collection"),
        ],
        "vb.listbox" | "vb.combobox" => &[
            ("AddItem", CompletionKind::Method, "AddItem(Item, [Index])"),
            ("RemoveItem", CompletionKind::Method, "RemoveItem(Index)"),
            ("Clear", CompletionKind::Method, "Remove all items"),
            ("List", CompletionKind::Property, "List(Index)"),
            ("ListCount", CompletionKind::Property, "Number of items"),
            ("ListIndex", CompletionKind::Property, "Selected index (-1 = none)"),
            ("SetFocus", CompletionKind::Method, "Move keyboard focus to control"),
        ],
        "vb.picturebox" => &[
            ("Cls", CompletionKind::Method, "Clear drawn graphics"),
            ("Print", CompletionKind::Method, "Print text onto surface"),
            ("Line", CompletionKind::Method, "Line (x1, y1)-(x2, y2), [Color]"),
            ("Circle", CompletionKind::Method, "Circle (x, y), Radius, [Color]"),
            ("PSet", CompletionKind::Method, "PSet (x, y), [Color]"),
            ("Refresh", CompletionKind::Method, "Repaint control"),
            ("SetFocus", CompletionKind::Method, "Move keyboard focus"),
        ],
        "inetctlsobjects.inet" | "inet" => &[
            ("OpenURL", CompletionKind::Method, "OpenURL([URL], [DataType])"),
            ("Execute", CompletionKind::Method, "Execute([URL], [Operation], [InputData], [Headers])"),
            ("GetChunk", CompletionKind::Method, "GetChunk(Size, [DataType])"),
            ("Cancel", CompletionKind::Method, "Cancel active request"),
            ("StillExecuting", CompletionKind::Property, "True while async request runs"),
            ("ResponseCode", CompletionKind::Property, "HTTP status code"),
            ("ResponseInfo", CompletionKind::Property, "HTTP response status text"),
        ],
        "mswinsocklib.winsock" | "winsock" => &[
            ("Connect", CompletionKind::Method, "Connect([RemoteHost], [RemotePort])"),
            ("Listen", CompletionKind::Method, "Start listening on LocalPort"),
            ("Accept", CompletionKind::Method, "Accept(requestID)"),
            ("SendData", CompletionKind::Method, "SendData(Data)"),
            ("GetData", CompletionKind::Method, "GetData(Data, [Type])"),
            ("PeekData", CompletionKind::Method, "PeekData(Data, [Type])"),
            ("Bind", CompletionKind::Method, "Bind([LocalPort], [LocalIP])"),
            ("Close", CompletionKind::Method, "Close socket"),
            ("State", CompletionKind::Property, "Current Winsock connection state"),
            ("BytesReceived", CompletionKind::Property, "Bytes waiting in buffer"),
        ],
        "mscomdlg.commondialog" | "commondialog" => &[
            ("ShowOpen", CompletionKind::Method, "Display File Open dialog"),
            ("ShowSave", CompletionKind::Method, "Display File Save dialog"),
            ("ShowColor", CompletionKind::Method, "Display Color chooser dialog"),
            ("ShowFont", CompletionKind::Method, "Display Font chooser dialog"),
            ("ShowPrinter", CompletionKind::Method, "Display Print dialog"),
            ("ShowHelp", CompletionKind::Method, "Display Help"),
        ],
        _ => &[
            ("SetFocus", CompletionKind::Method, "Move keyboard focus to control"),
            ("Move", CompletionKind::Method, "Move(Left, [Top], [Width], [Height])"),
            ("Refresh", CompletionKind::Method, "Force control repaint"),
        ],
    }
}

const RECORDSET_MEMBERS: &[(&str, CompletionKind, &str)] = &[
    ("MoveFirst", CompletionKind::Method, "Move to first record"),
    ("MovePrevious", CompletionKind::Method, "Move to previous record"),
    ("MoveNext", CompletionKind::Method, "Move to next record"),
    ("MoveLast", CompletionKind::Method, "Move to last record"),
    ("AddNew", CompletionKind::Method, "Prepare a new blank record"),
    ("Edit", CompletionKind::Method, "Begin editing current record"),
    ("Update", CompletionKind::Method, "Commit pending AddNew/Edit changes"),
    ("CancelUpdate", CompletionKind::Method, "Discard pending AddNew/Edit changes"),
    ("Delete", CompletionKind::Method, "Delete current record from backend"),
    ("Requery", CompletionKind::Method, "Re-execute source query"),
    ("FindFirst", CompletionKind::Method, "FindFirst(\"Field = 'Value'\")"),
    ("Fields", CompletionKind::Property, "Fields(IndexOrName).Value collection"),
    ("BOF", CompletionKind::Property, "True before first record"),
    ("EOF", CompletionKind::Property, "True past last record"),
    ("NoMatch", CompletionKind::Property, "True if FindFirst found no match"),
    ("RecordCount", CompletionKind::Property, "Total rows in Recordset"),
    ("AbsolutePosition", CompletionKind::Property, "1-based current row index"),
    ("EditMode", CompletionKind::Property, "dbEditNone / dbEditInProgress / dbEditAdd"),
    ("Bookmark", CompletionKind::Property, "Current row bookmark"),
];

const FORM_METHODS: &[(&str, &str)] = &[
    ("Show", "Show([Modal]) — display form"),
    ("Hide", "Hide() — hide form without unloading"),
    ("Unload", "Unload form from memory"),
    ("Refresh", "Repaint form immediately"),
    ("SetFocus", "Move focus to form"),
    ("Move", "Move(Left, [Top], [Width], [Height])"),
    ("Cls", "Clear graphics drawn on form"),
    ("Print", "Print expression onto form"),
    ("Line", "Line (x1, y1)-(x2, y2), [Color]"),
    ("Circle", "Circle (x, y), Radius, [Color]"),
    ("PSet", "PSet (x, y), [Color]"),
];

const GLOBAL_OBJECTS: &[(&str, &str)] = &[
    ("Me", "Current Form or Class instance"),
    ("Console", "Windowless terminal I/O, args, and exit code (Console.WriteLine)"),
    ("Debug", "Immediate window logger (Debug.Print)"),
    ("Err", "Runtime error object (Number, Description, Clear, Raise)"),
    ("App", "Application metadata (Path, Title, EXEName)"),
    ("Screen", "ActiveForm, ActiveControl, Width, Height"),
];

const VB_BUILTINS: &[(&str, &str)] = &[
    ("MsgBox", "MsgBox(Prompt, [Buttons], [Title]) As Integer"),
    ("InputBox", "InputBox(Prompt, [Title], [Default]) As String"),
    ("Len", "Len(Expression) As Long"),
    ("Left", "Left(String, Length) As String"),
    ("Right", "Right(String, Length) As String"),
    ("Mid", "Mid(String, Start, [Length]) As String"),
    ("InStr", "InStr([Start], String1, String2, [Compare]) As Long"),
    ("InStrRev", "InStrRev(StringCheck, StringMatch, [Start], [Compare]) As Long"),
    ("Replace", "Replace(Expression, Find, ReplaceWith) As String"),
    ("Split", "Split(Expression, [Delimiter]) As Variant"),
    ("Join", "Join(SourceArray, [Delimiter]) As String"),
    ("Trim", "Trim(String) As String"),
    ("LTrim", "LTrim(String) As String"),
    ("RTrim", "RTrim(String) As String"),
    ("UCase", "UCase(String) As String"),
    ("LCase", "LCase(String) As String"),
    ("Space", "Space(Number) As String"),
    ("String", "String(Number, Character) As String"),
    ("StrReverse", "StrReverse(Expression) As String"),
    ("StrComp", "StrComp(String1, String2, [Compare]) As Integer"),
    ("Asc", "Asc(String) As Integer"),
    ("Chr", "Chr(CharCode) As String"),
    ("Val", "Val(String) As Double"),
    ("Str", "Str(Number) As String"),
    ("Hex", "Hex(Number) As String"),
    ("Oct", "Oct(Number) As String"),
    ("Format", "Format(Expression, [Format]) As String"),
    ("FormatNumber", "FormatNumber(Expression, [DigitsAfterDecimal]) As String"),
    ("FormatCurrency", "FormatCurrency(Expression, [DigitsAfterDecimal]) As String"),
    ("FormatPercent", "FormatPercent(Expression, [DigitsAfterDecimal]) As String"),
    ("Abs", "Abs(Number)"),
    ("Int", "Int(Number)"),
    ("Fix", "Fix(Number)"),
    ("Sgn", "Sgn(Number)"),
    ("Sqr", "Sqr(Number) As Double"),
    ("Sin", "Sin(Number) As Double"),
    ("Cos", "Cos(Number) As Double"),
    ("Tan", "Tan(Number) As Double"),
    ("Atn", "Atn(Number) As Double"),
    ("Exp", "Exp(Number) As Double"),
    ("Log", "Log(Number) As Double"),
    ("Round", "Round(Number, [NumDigitsAfterDecimal])"),
    ("Rnd", "Rnd([Number]) As Single"),
    ("Randomize", "Randomize([Number])"),
    ("CBool", "CBool(Expression) As Boolean"),
    ("CByte", "CByte(Expression) As Byte"),
    ("CInt", "CInt(Expression) As Integer"),
    ("CLng", "CLng(Expression) As Long"),
    ("CSng", "CSng(Expression) As Single"),
    ("CDbl", "CDbl(Expression) As Double"),
    ("CCur", "CCur(Expression) As Currency"),
    ("CStr", "CStr(Expression) As String"),
    ("CDate", "CDate(Expression) As Date"),
    ("CVar", "CVar(Expression) As Variant"),
    ("IsNumeric", "IsNumeric(Expression) As Boolean"),
    ("IsDate", "IsDate(Expression) As Boolean"),
    ("IsEmpty", "IsEmpty(Expression) As Boolean"),
    ("IsNull", "IsNull(Expression) As Boolean"),
    ("IsMissing", "IsMissing(ArgName) As Boolean"),
    ("IsArray", "IsArray(VarName) As Boolean"),
    ("IsObject", "IsObject(Identifier) As Boolean"),
    ("VarType", "VarType(VarName) As Integer"),
    ("TypeName", "TypeName(VarName) As String"),
    ("IIf", "IIf(Expression, TruePart, FalsePart)"),
    ("Choose", "Choose(Index, Choice1, ...)"),
    ("Switch", "Switch(Expr1, Value1, ...)"),
    ("Array", "Array(ArgList)"),
    ("LBound", "LBound(ArrayName, [Dimension]) As Long"),
    ("UBound", "UBound(ArrayName, [Dimension]) As Long"),
    ("RGB", "RGB(Red, Green, Blue) As Long"),
    ("QBColor", "QBColor(Color) As Long"),
    ("Now", "Now() As Date"),
    ("Date", "Date() As Date"),
    ("Time", "Time() As Date"),
    ("Timer", "Timer() As Single"),
    ("Year", "Year(Date) As Integer"),
    ("Month", "Month(Date) As Integer"),
    ("Day", "Day(Date) As Integer"),
    ("Hour", "Hour(Time) As Integer"),
    ("Minute", "Minute(Time) As Integer"),
    ("Second", "Second(Time) As Integer"),
    ("Weekday", "Weekday(Date, [FirstDayOfWeek]) As Integer"),
    ("DateSerial", "DateSerial(Year, Month, Day) As Date"),
    ("TimeSerial", "TimeSerial(Hour, Minute, Second) As Date"),
    ("DateValue", "DateValue(Date) As Date"),
    ("TimeValue", "TimeValue(Time) As Date"),
    ("DateAdd", "DateAdd(Interval, Number, Date) As Date"),
    ("DateDiff", "DateDiff(Interval, Date1, Date2) As Long"),
    ("CurDir", "CurDir([Drive]) As String"),
    ("Command$", "Command$() As String — raw command-line arguments"),
    ("Command", "Command() As String — raw command-line arguments"),
    ("Environ", "Environ(Expression) As String"),
    ("Dir", "Dir([Pathname], [Attributes]) As String"),
    ("FileLen", "FileLen(Pathname) As Long"),
    ("MkDir", "MkDir(Path)"),
    ("RmDir", "RmDir(Path)"),
    ("Kill", "Kill(Pathname)"),
    ("FreeFile", "FreeFile([RangeNumber]) As Integer"),
    ("EOF", "EOF(FileNumber) As Boolean"),
    ("LOF", "LOF(FileNumber) As Long"),
    ("DoEvents", "Yield to process pending UI events"),
    ("Beep", "Sound system alert"),
];

const VB_KEYWORDS: &[&str] = &[
    "Option Explicit",
    "Private",
    "Public",
    "Global",
    "Dim",
    "Static",
    "Const",
    "ReDim",
    "Preserve",
    "As",
    "New",
    "Set",
    "Sub",
    "Function",
    "Property Get",
    "Property Let",
    "Property Set",
    "Event",
    "RaiseEvent",
    "WithEvents",
    "ByVal",
    "ByRef",
    "Optional",
    "End Sub",
    "End Function",
    "End Property",
    "End If",
    "End Select",
    "End With",
    "End Type",
    "Exit Sub",
    "Exit Function",
    "Exit For",
    "Exit Do",
    "If",
    "Then",
    "Else",
    "ElseIf",
    "Select Case",
    "Case",
    "For",
    "For Each",
    "In",
    "To",
    "Step",
    "Next",
    "Do While",
    "Do Until",
    "Loop",
    "While",
    "Wend",
    "With",
    "On Error Resume Next",
    "On Error GoTo",
    "True",
    "False",
    "Nothing",
    "Null",
    "Empty",
    "Boolean",
    "Byte",
    "Integer",
    "Long",
    "Single",
    "Double",
    "Currency",
    "String",
    "Date",
    "Variant",
    "Object",
];

const VB_CONSTANTS: &[(&str, &str)] = &[
    ("vbCrLf", "Carriage return + line feed"),
    ("vbCr", "Carriage return"),
    ("vbLf", "Line feed"),
    ("vbNewLine", "Platform newline"),
    ("vbTab", "Horizontal tab"),
    ("vbNullString", "Zero-length string"),
    ("vbOKOnly", "MsgBox OK button (0)"),
    ("vbOKCancel", "MsgBox OK / Cancel buttons (1)"),
    ("vbYesNoCancel", "MsgBox Yes / No / Cancel buttons (3)"),
    ("vbYesNo", "MsgBox Yes / No buttons (4)"),
    ("vbInformation", "MsgBox information icon (64)"),
    ("vbQuestion", "MsgBox question icon (32)"),
    ("vbExclamation", "MsgBox warning icon (48)"),
    ("vbCritical", "MsgBox critical error icon (16)"),
    ("vbOK", "MsgBox OK result (1)"),
    ("vbCancel", "MsgBox Cancel result (2)"),
    ("vbYes", "MsgBox Yes result (6)"),
    ("vbNo", "MsgBox No result (7)"),
    ("vbBlack", "Color Black (&H000000)"),
    ("vbRed", "Color Red (&H0000FF)"),
    ("vbGreen", "Color Green (&H00FF00)"),
    ("vbYellow", "Color Yellow (&H00FFFF)"),
    ("vbBlue", "Color Blue (&HFF0000)"),
    ("vbWhite", "Color White (&HFFFFFF)"),
    ("vbChecked", "CheckBox checked (1)"),
    ("vbUnchecked", "CheckBox unchecked (0)"),
    ("vbBinaryCompare", "Binary string comparison (0)"),
    ("vbTextCompare", "Case-insensitive string comparison (1)"),
    ("dbEditNone", "No Recordset edit in progress (0)"),
    ("dbEditInProgress", "Recordset Edit in progress (1)"),
    ("dbEditAdd", "Recordset AddNew in progress (2)"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::IdeCodeEntry;
    use wb_syntax::{CodeModuleFile, ControlDef, PropValue};

    fn sample_project() -> IdeProject {
        let mut proj = IdeProject::new_starter();
        let mut txt = ControlDef::new("VB.TextBox", "txtName");
        txt.properties
            .insert("DataSource".to_string(), PropValue::String("datContacts".to_string()));
        txt.properties
            .insert("DataField".to_string(), PropValue::String("email".to_string()));
        let dat = ControlDef::new("VB.Data", "datContacts");
        proj.forms[0].form.controls.push(txt);
        proj.forms[0].form.controls.push(dat);
        proj.modules.push(IdeCodeEntry {
            rel_path: "modHelpers.bas".to_string(),
            module: CodeModuleFile {
                name: "modHelpers".to_string(),
                is_class: false,
                attributes: Vec::new(),
                code: "Public Const APP_NAME As String = \"Wolf\"\nPublic Function Greet(ByVal who As String) As String\nEnd Function\n".to_string(),
                code_start_line: 1,
            },
            dirty: false,
        });
        proj.classes.push(IdeCodeEntry {
            rel_path: "clsCounter.cls".to_string(),
            module: CodeModuleFile {
                name: "clsCounter".to_string(),
                is_class: true,
                attributes: Vec::new(),
                code: "Public StepCount As Long\nPublic Sub Increment()\nEnd Sub\n".to_string(),
                code_start_line: 1,
            },
            dirty: false,
        });
        proj
    }

    #[test]
    fn dot_completion_suggests_control_and_chained_recordset_members() {
        let proj = sample_project();
        let ctx = EditorCompletionContext {
            project: &proj,
            active_form_idx: Some(0),
        };

        let code1 = "txtName.Te";
        let (trig1, items1) = compute_completions(code1, code1.chars().count(), &ctx, false).unwrap();
        assert_eq!(trig1.qualifier.as_deref(), Some("txtName"));
        assert_eq!(trig1.prefix, "Te");
        assert!(items1.iter().any(|i| i.label == "Text"));

        let code2 = "datContacts.Recordset.Mo";
        let (trig2, items2) = compute_completions(code2, code2.chars().count(), &ctx, false).unwrap();
        assert_eq!(trig2.qualifier.as_deref(), Some("datContacts.Recordset"));
        assert!(items2.iter().any(|i| i.label == "MoveNext"));
        assert!(items2.iter().any(|i| i.label == "MoveFirst"));
    }

    #[test]
    fn bang_completion_suggests_bound_datafields() {
        let proj = sample_project();
        let ctx = EditorCompletionContext {
            project: &proj,
            active_form_idx: Some(0),
        };
        let code = "Debug.Print datContacts.Recordset!em";
        let (trig, items) = compute_completions(code, code.chars().count(), &ctx, false).unwrap();
        assert!(trig.is_bang);
        assert_eq!(trig.prefix, "em");
        assert!(items.iter().any(|i| i.label == "email"));
    }

    #[test]
    fn class_var_and_module_member_completion_work() {
        let proj = sample_project();
        let ctx = EditorCompletionContext {
            project: &proj,
            active_form_idx: Some(0),
        };
        let code = "Dim c As New clsCounter\nc.Inc";
        let (_, items) = compute_completions(code, code.chars().count(), &ctx, false).unwrap();
        assert!(items.iter().any(|i| i.label == "Increment"));

        let mcode = "modHelpers.Gr";
        let (_, mitems) = compute_completions(mcode, mcode.chars().count(), &ctx, false).unwrap();
        assert!(mitems.iter().any(|i| i.label == "Greet"));
    }

    #[test]
    fn suppressed_inside_comments_and_strings() {
        let proj = sample_project();
        let ctx = EditorCompletionContext {
            project: &proj,
            active_form_idx: Some(0),
        };
        let c1 = "' txtName.Te";
        assert!(compute_completions(c1, c1.chars().count(), &ctx, true).is_none());
        let c2 = "MsgBox \"txtName.Te";
        assert!(compute_completions(c2, c2.chars().count(), &ctx, true).is_none());
    }

    #[test]
    fn apply_completion_handles_utf8_prefix_safely() {
        let mut code = "' café\nMsgBox Left".to_string();
        let cur = code.chars().count();
        let trig = detect_trigger(&code, cur, false).unwrap();
        let item = CompletionItem {
            label: "Left".to_string(),
            insert: "Left$".to_string(),
            kind: CompletionKind::Function,
            detail: String::new(),
        };
        let new_cur = apply_completion(&mut code, &trig, &item);
        assert_eq!(code, "' café\nMsgBox Left$");
        assert_eq!(new_cur, code.chars().count());
    }
}
