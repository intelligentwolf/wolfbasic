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
        // Track `Set x = CreateObject("Wolf.Http")` or `Set x = New WolfHttp`
        if let Some(set_rest_low) = low.strip_prefix("set ") {
            let set_orig = &trimmed[trimmed.len() - set_rest_low.len()..];
            if let Some((lhs_raw, rhs_raw)) = set_orig.split_once('=') {
                let var_nm = lhs_raw.trim();
                let rhs = rhs_raw.trim();
                let rhs_low = rhs.to_ascii_lowercase();
                if is_valid_ident(var_nm) {
                    if let Some(after_co) = rhs_low.strip_prefix("createobject(") {
                        let inner = &rhs[rhs.len() - after_co.len()..];
                        if let Some(q1) = inner.find('"')
                            && let Some(q2_rel) = inner[q1 + 1..].find('"')
                        {
                            let prog_id = inner[q1 + 1..q1 + 1 + q2_rel].trim();
                            if !prog_id.is_empty() {
                                var_types.insert(var_nm.to_ascii_lowercase(), prog_id.to_string());
                            }
                        }
                    } else if let Some(after_new) = rhs_low.strip_prefix("new ") {
                        let ty_raw = rhs[rhs.len() - after_new.len()..].trim();
                        if let Some(tok) = ty_raw.split_whitespace().next()
                            && is_valid_type_ident(tok)
                        {
                            var_types.insert(var_nm.to_ascii_lowercase(), tok.to_string());
                        }
                    }
                }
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
            && is_valid_type_ident(t)
        {
            ty_name = Some(t.to_string());
            var_types.insert(name.to_ascii_lowercase(), t.to_string());
        }
    }
    vars.push((name.to_string(), ty_name));
}

fn is_valid_type_ident(s: &str) -> bool {
    !s.is_empty() && s.split('.').all(is_valid_ident)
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

    // Chained `<wbCtrl>.Document` HTML DOM object
    if q_low == "document" || q_low.ends_with(".document") {
        for (name, kind, detail) in WEB_DOCUMENT_MEMBERS {
            push_item(out, *name, *kind, *detail);
        }
        return;
    }

    // `Wolf.<Class>` namespace completion (e.g. `Dim x As New Wolf.`)
    if q_low == "wolf" || q_low == "wolfkit" {
        for (short_nm, desc) in WOLF_NAMESPACE_CLASSES {
            push_item(out, *short_nm, CompletionKind::Class, *desc);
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
        for (_, cname, ctype, _, _) in fentry.form.flat_controls_meta() {
            push_item(out, cname, CompletionKind::Control, ctype);
        }
        return;
    }

    // Form-qualified control (e.g. `Form1.http1.` or `frmConsole.crypt1.` or `Me.txtName.`)
    if let Some((form_part, ctrl_part)) = qual.split_once('.')
        && !ctrl_part.contains('.')
    {
        let f_opt = if form_part.eq_ignore_ascii_case("me") || form_part.eq_ignore_ascii_case("form") {
            ctx.active_form_idx.and_then(|i| ctx.project.forms.get(i))
        } else {
            ctx.project
                .forms
                .iter()
                .find(|f| f.form.name.eq_ignore_ascii_case(form_part))
        };
        if let Some(fentry) = f_opt
            && let Some((_, _, ctype, _, _)) = fentry
                .form
                .flat_controls_meta()
                .into_iter()
                .find(|(_, n, _, _, _)| n.eq_ignore_ascii_case(ctrl_part))
        {
            push_control_completions(&ctype, out);
            return;
        }
    }

    // Control on active form (including nested controls inside Frame/PictureBox/SSTab)
    if let Some(fidx) = ctx.active_form_idx
        && let Some(fentry) = ctx.project.forms.get(fidx)
        && let Some((_, _, ctype, _, _)) = fentry
            .form
            .flat_controls_meta()
            .into_iter()
            .find(|(_, n, _, _, _)| n.eq_ignore_ascii_case(qual))
    {
        push_control_completions(&ctype, out);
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

    // Variable typed as a project Class Module (.cls), Wolf.* component, or direct class name
    let class_name = decls
        .var_types
        .get(&q_low)
        .map(String::as_str)
        .unwrap_or(qual);
    if let Some(wolf_members) = wolf_component_members(class_name) {
        for (m, kind, detail) in WOLF_COMMON_MEMBERS {
            push_item(out, *m, *kind, *detail);
        }
        for (m, kind, detail) in wolf_members {
            push_item(out, *m, *kind, *detail);
        }
        return;
    }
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
        for (_, cname, ctype, _, _) in fentry.form.flat_controls_meta() {
            push_item(out, cname, CompletionKind::Control, ctype);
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
    for (wcls, wdesc) in WOLF_GLOBAL_CLASSES {
        push_item(out, *wcls, CompletionKind::Class, *wdesc);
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

fn push_control_completions(control_type: &str, out: &mut Vec<CompletionItem>) {
    for spec in specs_for_type(control_type) {
        push_item(out, spec.key, CompletionKind::Property, spec.description);
    }
    if let Some(wolf_members) = wolf_component_members(control_type) {
        for (m, kind, detail) in WOLF_COMMON_MEMBERS {
            push_item(out, *m, *kind, *detail);
        }
        for (m, kind, detail) in wolf_members {
            push_item(out, *m, *kind, *detail);
        }
        return;
    }
    for (m, kind, detail) in control_extra_members(control_type) {
        push_item(out, *m, *kind, *detail);
    }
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
        "shdocvwctl.webbrowser" | "shdocvw.webbrowser" | "vb.webbrowser" | "webbrowser" => &[
            ("Navigate", CompletionKind::Method, "Navigate(URL, [Flags], [TargetFrameName], [PostData], [Headers])"),
            ("Navigate2", CompletionKind::Method, "Navigate2(URL, [Flags], [TargetFrameName], [PostData], [Headers])"),
            ("GoBack", CompletionKind::Method, "Navigate backward in session history"),
            ("GoForward", CompletionKind::Method, "Navigate forward in session history"),
            ("GoHome", CompletionKind::Method, "Navigate to configured HomeURL"),
            ("GoSearch", CompletionKind::Method, "Navigate to search page"),
            ("Refresh", CompletionKind::Method, "Reload current page"),
            ("Refresh2", CompletionKind::Method, "Refresh2([Level]) reload current page"),
            ("Stop", CompletionKind::Method, "Cancel in-progress download"),
            ("LoadHTML", CompletionKind::Method, "LoadHTML(HtmlString, [BaseURL]) render HTML string directly"),
            ("LocationURL", CompletionKind::Property, "Current loaded URL (String)"),
            ("LocationName", CompletionKind::Property, "Current page <title> or URL (String)"),
            ("Busy", CompletionKind::Property, "True while navigation is in progress (Boolean)"),
            ("ReadyState", CompletionKind::Property, "READYSTATE_UNINITIALIZED (0) .. READYSTATE_COMPLETE (4)"),
            ("CanGoBack", CompletionKind::Property, "True when Back history is available"),
            ("CanGoForward", CompletionKind::Property, "True when Forward history is available"),
            ("StatusText", CompletionKind::Property, "Current browser status bar message"),
            ("StatusCode", CompletionKind::Property, "Last HTTP status code (e.g. 200, 404)"),
            ("Document", CompletionKind::Property, "HTML Document DOM object (Title, Body, Links, GetElementById, Write)"),
            ("DocumentHTML", CompletionKind::Property, "Raw HTML source of the loaded document"),
            ("DocumentText", CompletionKind::Property, "Extracted plain text of the loaded document"),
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
    ("CreateObject", "CreateObject(Class) As Object — e.g. CreateObject(\"Wolf.Http\")"),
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
    ("READYSTATE_UNINITIALIZED", "WebBrowser ReadyState uninitialized (0)"),
    ("READYSTATE_LOADING", "WebBrowser ReadyState loading (1)"),
    ("READYSTATE_LOADED", "WebBrowser ReadyState loaded (2)"),
    ("READYSTATE_INTERACTIVE", "WebBrowser ReadyState interactive (3)"),
    ("READYSTATE_COMPLETE", "WebBrowser ReadyState complete (4)"),
    ("CSC_UPDATECOMMANDS", "CommandStateChange update commands (-1)"),
    ("CSC_NAVIGATEFORWARD", "CommandStateChange Forward state (1)"),
    ("CSC_NAVIGATEBACK", "CommandStateChange Back state (2)"),
    ("navOpenInNewWindow", "WebBrowser.Navigate flag: open in new window (1)"),
    ("navNoHistory", "WebBrowser.Navigate flag: do not add to history (2)"),
    ("REFRESH_NORMAL", "WebBrowser.Refresh2 normal refresh (0)"),
    ("REFRESH_COMPLETELY", "WebBrowser.Refresh2 full reload (3)"),
];

const WEB_DOCUMENT_MEMBERS: &[(&str, CompletionKind, &str)] = &[
    ("Title", CompletionKind::Property, "Document <title> string (read/write)"),
    ("URL", CompletionKind::Property, "Loaded document URL"),
    ("Domain", CompletionKind::Property, "Document hostname"),
    ("Cookie", CompletionKind::Property, "Document cookie string (read/write)"),
    ("ReadyState", CompletionKind::Property, "\"complete\", \"interactive\", or \"loading\""),
    ("Body", CompletionKind::Property, "HTMLBody element (InnerText, InnerHTML, OuterHTML)"),
    ("DocumentElement", CompletionKind::Property, "Root HTML element"),
    ("Links", CompletionKind::Property, "0-based collection of <a href> links (Length, Item)"),
    ("Images", CompletionKind::Property, "0-based collection of <img> elements (Length, Item)"),
    ("Open", CompletionKind::Method, "Open() — clear write stream buffer"),
    ("Write", CompletionKind::Method, "Write(Html) — write HTML into document"),
    ("WriteLn", CompletionKind::Method, "WriteLn(Html) — write HTML line into document"),
    ("Close", CompletionKind::Method, "Close() — finalize written HTML document"),
    ("GetElementById", CompletionKind::Method, "GetElementById(Id) As HTMLElement (InnerText, InnerHTML, Value, GetAttribute)"),
];

const WOLF_NAMESPACE_CLASSES: &[(&str, &str)] = &[
    ("Global", "Wolf.Global — engine configuration & status"),
    ("Http", "Wolf.Http — HTTPS/TLS 1.3 REST & web client"),
    ("HttpRequest", "Wolf.HttpRequest — structured HTTP request builder"),
    ("HttpResponse", "Wolf.HttpResponse — HTTP response status, headers & body"),
    ("JsonObject", "Wolf.JsonObject — nested JSON parser, query & builder"),
    ("JsonArray", "Wolf.JsonArray — JSON array parser & builder"),
    ("Crypt", "Wolf.Crypt — AES-128/192/256, SHA-2, HMAC & Base64/Hex"),
    ("Jwt", "Wolf.Jwt — HS256/HS384/HS512 JSON Web Token signer & verifier"),
    ("Zip", "Wolf.Zip — pure-Rust PKZIP archive creator & extractor"),
    ("Gzip", "Wolf.Gzip — Gzip file, string & binary compressor"),
    ("Csv", "Wolf.Csv — RFC-4180 CSV/TSV parser & serializer"),
    ("Xml", "Wolf.Xml — XML DOM parser, builder & path query engine"),
    ("Ftp", "Wolf.Ftp — FTP & Explicit/Implicit FTPS TLS client"),
    ("MailMan", "Wolf.MailMan — SMTP / SMTPS / STARTTLS mail transport"),
    ("Email", "Wolf.Email — MIME multipart email & attachment builder"),
    ("StringBuilder", "Wolf.StringBuilder — high-speed UTF-8 text buffer"),
    ("BinData", "Wolf.BinData — binary byte buffer & hex/base64 codec"),
];

const WOLF_GLOBAL_CLASSES: &[(&str, &str)] = &[
    ("WolfGlobal", "Wolf.* Global runtime settings component"),
    ("WolfHttp", "Wolf.* HTTPS/TLS 1.3 REST & web client"),
    ("WolfHttpRequest", "Wolf.* structured HTTP request builder"),
    ("WolfHttpResponse", "Wolf.* HTTP response object"),
    ("WolfJsonObject", "Wolf.* hierarchical JSON object parser & builder"),
    ("WolfJsonArray", "Wolf.* JSON array component"),
    ("WolfCrypt", "Wolf.* AES-256, SHA-256/384/512, HMAC & Base64/Hex engine"),
    ("WolfJwt", "Wolf.* HS256/HS384/HS512 JWT signer & verifier"),
    ("WolfZip", "Wolf.* PKZIP archive writer & reader"),
    ("WolfZipEntry", "Wolf.* PKZIP entry handle"),
    ("WolfGzip", "Wolf.* Gzip file & memory compressor"),
    ("WolfCsv", "Wolf.* RFC-4180 CSV/TSV table component"),
    ("WolfXml", "Wolf.* XML DOM & path query component"),
    ("WolfFtp", "Wolf.* FTP & Explicit/Implicit FTPS client"),
    ("WolfMailMan", "Wolf.* SMTP / SMTPS / STARTTLS transport"),
    ("WolfEmail", "Wolf.* RFC 5322 MIME email & attachments"),
    ("WolfStringBuilder", "Wolf.* mutable UTF-8 string builder"),
    ("WolfBinData", "Wolf.* binary payload buffer"),
];

const WOLF_COMMON_MEMBERS: &[(&str, CompletionKind, &str)] = &[
    ("LastMethodSuccess", CompletionKind::Property, "1 if last method succeeded, 0 on failure (Long)"),
    ("LastErrorText", CompletionKind::Property, "Diagnostic details from the last method call (String)"),
    ("Version", CompletionKind::Property, "Wolf Native Component Engine version"),
];

fn wolf_component_members(ty: &str) -> Option<&'static [(&'static str, CompletionKind, &'static str)]> {
    let low = ty.trim().to_ascii_lowercase();
    let short = low
        .strip_prefix("wolf.")
        .or_else(|| low.strip_prefix("wolfkit."))
        .or_else(|| low.strip_prefix("wolf"))?;
    match short {
        "global" => Some(&[
            ("UnlockComponent", CompletionKind::Method, "UnlockComponent(Code) As Long (always unlocked in Wolf Basic)"),
            ("UnlockStatus", CompletionKind::Property, "Unlock status (2 = unlocked)"),
            ("DefaultUtf8", CompletionKind::Property, "Use UTF-8 string encoding by default"),
        ]),
        "stringbuilder" => Some(&[
            ("Append", CompletionKind::Method, "Append(Value) As Long"),
            ("AppendLine", CompletionKind::Method, "AppendLine(Value, [Crlf]) As Long"),
            ("AppendInt", CompletionKind::Method, "AppendInt(Value) As Long"),
            ("AppendSb", CompletionKind::Method, "AppendSb(OtherSb) As Long"),
            ("Clear", CompletionKind::Method, "Clear buffer"),
            ("GetAsString", CompletionKind::Method, "GetAsString() As String"),
            ("Replace", CompletionKind::Method, "Replace(OldStr, NewStr) As Long (replacements count)"),
            ("Contains", CompletionKind::Method, "Contains(Substr, [CaseSensitive]) As Boolean"),
            ("LoadFile", CompletionKind::Method, "LoadFile(Path, [Charset]) As Long"),
            ("WriteFile", CompletionKind::Method, "WriteFile(Path, [Charset], [EmitBom]) As Long"),
            ("Encode", CompletionKind::Method, "Encode(Encoding, Charset) — base64, hex, url"),
            ("Decode", CompletionKind::Method, "Decode(Encoding, Charset) — base64, hex, url"),
            ("Length", CompletionKind::Property, "Character length of buffer"),
        ]),
        "bindata" => Some(&[
            ("AppendBinary", CompletionKind::Method, "AppendBinary(Bytes) As Long"),
            ("AppendBd", CompletionKind::Method, "AppendBd(OtherBinData) As Long"),
            ("AppendString", CompletionKind::Method, "AppendString(Text, [Charset]) As Long"),
            ("AppendEncoded", CompletionKind::Method, "AppendEncoded(EncodedText, Encoding) As Long"),
            ("AppendByte", CompletionKind::Method, "AppendByte(ByteVal) As Long"),
            ("GetBinary", CompletionKind::Method, "GetBinary() As Byte()"),
            ("GetEncoded", CompletionKind::Method, "GetEncoded(Encoding) As String (hex, base64, base64url)"),
            ("GetString", CompletionKind::Method, "GetString([Charset]) As String"),
            ("LoadFile", CompletionKind::Method, "LoadFile(Path) As Long"),
            ("WriteFile", CompletionKind::Method, "WriteFile(Path) As Long"),
            ("Clear", CompletionKind::Method, "Clear binary buffer"),
            ("NumBytes", CompletionKind::Property, "Byte length in buffer"),
        ]),
        "jsonobject" | "json" => Some(&[
            ("Load", CompletionKind::Method, "Load(JsonText) As Long"),
            ("LoadFile", CompletionKind::Method, "LoadFile(Path) As Long"),
            ("Emit", CompletionKind::Method, "Emit() As String — serialize JSON"),
            ("EmitCompact", CompletionKind::Property, "True for compact JSON, False for pretty-printed"),
            ("StringOf", CompletionKind::Method, "StringOf(JsonPath) As String (e.g. \"user.items[0].name\")"),
            ("IntOf", CompletionKind::Method, "IntOf(JsonPath) As Long"),
            ("BoolOf", CompletionKind::Method, "BoolOf(JsonPath) As Boolean"),
            ("HasMember", CompletionKind::Method, "HasMember(JsonPath) As Boolean"),
            ("SizeOfArray", CompletionKind::Method, "SizeOfArray(JsonPath) As Long"),
            ("UpdateString", CompletionKind::Method, "UpdateString(JsonPath, Value) As Long"),
            ("UpdateInt", CompletionKind::Method, "UpdateInt(JsonPath, Value) As Long"),
            ("UpdateNumber", CompletionKind::Method, "UpdateNumber(JsonPath, NumericStr) As Long"),
            ("UpdateBool", CompletionKind::Method, "UpdateBool(JsonPath, Value) As Long"),
            ("UpdateNull", CompletionKind::Method, "UpdateNull(JsonPath) As Long"),
            ("UpdateNewObject", CompletionKind::Method, "UpdateNewObject(JsonPath) As Long"),
            ("UpdateNewArray", CompletionKind::Method, "UpdateNewArray(JsonPath) As Long"),
            ("ObjectOf", CompletionKind::Method, "ObjectOf(JsonPath) As WolfJsonObject"),
            ("ArrayOf", CompletionKind::Method, "ArrayOf(JsonPath) As WolfJsonArray"),
            ("DeleteRecord", CompletionKind::Method, "DeleteRecord(Key) As Long"),
            ("WriteFile", CompletionKind::Method, "WriteFile(Path) As Long"),
        ]),
        "jsonarray" => Some(&[
            ("Load", CompletionKind::Method, "Load(JsonArrayText) As Long"),
            ("Emit", CompletionKind::Method, "Emit() As String"),
            ("EmitCompact", CompletionKind::Property, "True for compact JSON, False for indented"),
            ("Size", CompletionKind::Property, "Number of elements in JSON array"),
            ("StringAt", CompletionKind::Method, "StringAt(Index) As String"),
            ("IntAt", CompletionKind::Method, "IntAt(Index) As Long"),
            ("BoolAt", CompletionKind::Method, "BoolAt(Index) As Boolean"),
            ("ObjectAt", CompletionKind::Method, "ObjectAt(Index) As WolfJsonObject"),
            ("AddStringAt", CompletionKind::Method, "AddStringAt(Index, Value) As Long (-1 appends)"),
            ("AddIntAt", CompletionKind::Method, "AddIntAt(Index, Value) As Long (-1 appends)"),
            ("AddBoolAt", CompletionKind::Method, "AddBoolAt(Index, Value) As Long (-1 appends)"),
            ("AddObjectAt", CompletionKind::Method, "AddObjectAt(Index) As Long"),
            ("DeleteAt", CompletionKind::Method, "DeleteAt(Index) As Long"),
            ("Clear", CompletionKind::Method, "Clear all items"),
        ]),
        "crypt" | "crypt2" => Some(&[
            ("CryptAlgorithm", CompletionKind::Property, "Cipher algorithm (\"aes\")"),
            ("CipherMode", CompletionKind::Property, "Block cipher mode (\"cbc\" or \"ecb\")"),
            ("KeyLength", CompletionKind::Property, "AES key length in bits (128, 192, or 256)"),
            ("EncodingMode", CompletionKind::Property, "Output encoding (\"hex\", \"base64\", \"base64url\")"),
            ("HashAlgorithm", CompletionKind::Property, "Digest algorithm (\"sha256\", \"sha384\", \"sha512\", \"sha1\", \"md5\")"),
            ("SetEncodedKey", CompletionKind::Method, "SetEncodedKey(KeyStr, Encoding)"),
            ("SetEncodedIV", CompletionKind::Method, "SetEncodedIV(IvStr, Encoding)"),
            ("SetHmacKeyEncoded", CompletionKind::Method, "SetHmacKeyEncoded(KeyStr, Encoding)"),
            ("SetHmacKeyString", CompletionKind::Method, "SetHmacKeyString(KeyStr)"),
            ("EncryptStringENC", CompletionKind::Method, "EncryptStringENC(PlainText) As String"),
            ("DecryptStringENC", CompletionKind::Method, "DecryptStringENC(CipherText) As String"),
            ("EncryptBytesENC", CompletionKind::Method, "EncryptBytesENC(Bytes) As String"),
            ("DecryptBytesENC", CompletionKind::Method, "DecryptBytesENC(CipherText) As Byte()"),
            ("HashStringENC", CompletionKind::Method, "HashStringENC(Text) As String"),
            ("HashFileENC", CompletionKind::Method, "HashFileENC(Path) As String"),
            ("HmacStringENC", CompletionKind::Method, "HmacStringENC(Text) As String"),
            ("EncodeString", CompletionKind::Method, "EncodeString(Text, Charset, Encoding) As String"),
            ("DecodeString", CompletionKind::Method, "DecodeString(Encoded, Charset, Encoding) As String"),
            ("GenerateRandomBytesENC", CompletionKind::Method, "GenerateRandomBytesENC(NumBytes) As String"),
            ("GenRandomBytesENC", CompletionKind::Method, "GenRandomBytesENC(NumBytes) As String"),
        ]),
        "jwt" => Some(&[
            ("CreateJwt", CompletionKind::Method, "CreateJwt(HeaderJson, PayloadJson, SecretPassword) As String"),
            ("VerifyJwt", CompletionKind::Method, "VerifyJwt(Token, SecretPassword) As Boolean"),
            ("GetHeader", CompletionKind::Method, "GetHeader(Token) As String"),
            ("GetPayload", CompletionKind::Method, "GetPayload(Token) As String"),
            ("GenNumericDate", CompletionKind::Method, "GenNumericDate(OffsetSeconds) As Long"),
            ("IsTimeValid", CompletionKind::Method, "IsTimeValid(Token, LeewaySeconds) As Boolean"),
        ]),
        "http" => Some(&[
            ("QuickGetStr", CompletionKind::Method, "QuickGetStr(URL) As String"),
            ("QuickGetSb", CompletionKind::Method, "QuickGetSb(URL, SbOut) As Long"),
            ("QuickGetBd", CompletionKind::Method, "QuickGetBd(URL, BdOut) As Long"),
            ("Download", CompletionKind::Method, "Download(URL, LocalFilePath) As Long"),
            ("PostJson2", CompletionKind::Method, "PostJson2(URL, ContentType, JsonText) As WolfHttpResponse"),
            ("PostJson3", CompletionKind::Method, "PostJson3(URL, ContentType, JsonObj) As WolfHttpResponse"),
            ("PText", CompletionKind::Method, "PText(Verb, URL, TextBody, Charset, ContentType, Md5, Gzip) As WolfHttpResponse"),
            ("PostUrlEncoded", CompletionKind::Method, "PostUrlEncoded(URL, WolfHttpRequest) As WolfHttpResponse"),
            ("SetRequestHeader", CompletionKind::Method, "SetRequestHeader(Name, Value)"),
            ("ClearHeaders", CompletionKind::Method, "Clear custom request headers"),
            ("UrlEncode", CompletionKind::Method, "UrlEncode(Text) As String"),
            ("AuthToken", CompletionKind::Property, "Bearer token automatically sent in Authorization header"),
            ("BasicAuth", CompletionKind::Property, "Enable HTTP Basic authentication using Login & Password"),
            ("Login", CompletionKind::Property, "HTTP Basic auth username"),
            ("Password", CompletionKind::Property, "HTTP Basic auth password"),
            ("UserAgent", CompletionKind::Property, "Custom User-Agent header"),
            ("ConnectTimeout", CompletionKind::Property, "Connection timeout in seconds"),
            ("ReadTimeout", CompletionKind::Property, "Read timeout in seconds"),
            ("LastStatus", CompletionKind::Property, "Last HTTP response status code"),
            ("LastHeader", CompletionKind::Property, "Raw headers from last HTTP response"),
        ]),
        "httprequest" => Some(&[
            ("HttpVerb", CompletionKind::Property, "HTTP method (GET, POST, PUT, DELETE)"),
            ("Path", CompletionKind::Property, "Request path"),
            ("ContentType", CompletionKind::Property, "Request Content-Type"),
            ("AddParam", CompletionKind::Method, "AddParam(Name, Value)"),
            ("AddHeader", CompletionKind::Method, "AddHeader(Name, Value)"),
            ("LoadBodyFromString", CompletionKind::Method, "LoadBodyFromString(Body, Charset) As Long"),
        ]),
        "httpresponse" => Some(&[
            ("StatusCode", CompletionKind::Property, "HTTP status code (Long)"),
            ("StatusLine", CompletionKind::Property, "Full HTTP status line"),
            ("BodyStr", CompletionKind::Property, "Response body decoded as UTF-8 String"),
            ("ContentLength", CompletionKind::Property, "Response payload length in bytes"),
            ("GetHeaderField", CompletionKind::Method, "GetHeaderField(HeaderName) As String"),
            ("GetBodySb", CompletionKind::Method, "GetBodySb(WolfStringBuilder) As Long"),
            ("GetBodyBd", CompletionKind::Method, "GetBodyBd(WolfBinData) As Long"),
        ]),
        "zip" => Some(&[
            ("NewZip", CompletionKind::Method, "NewZip(ZipFilePath) As Long"),
            ("OpenZip", CompletionKind::Method, "OpenZip(ZipFilePath) As Long"),
            ("AppendString", CompletionKind::Method, "AppendString(EntryName, Text) As Long"),
            ("AppendBd", CompletionKind::Method, "AppendBd(EntryName, WolfBinData) As Long"),
            ("AppendOneFileOrDir", CompletionKind::Method, "AppendOneFileOrDir(LocalPath, SaveExtraPath) As Long"),
            ("AppendFiles", CompletionKind::Method, "AppendFiles(DirOrPattern, Recurse) As Long"),
            ("WriteZipAndClose", CompletionKind::Method, "WriteZipAndClose() As Long"),
            ("WriteBd", CompletionKind::Method, "WriteBd(WolfBinData) As Long"),
            ("Unzip", CompletionKind::Method, "Unzip(DestDirPath) As Long (returns extracted count)"),
            ("GetEntryByIndex", CompletionKind::Method, "GetEntryByIndex(Index) As WolfZipEntry"),
            ("GetEntryByName", CompletionKind::Method, "GetEntryByName(EntryName) As WolfZipEntry"),
            ("CloseZip", CompletionKind::Method, "Close current archive"),
            ("NumEntries", CompletionKind::Property, "Number of entries in archive"),
            ("FileName", CompletionKind::Property, "Current archive file path"),
        ]),
        "zipentry" => Some(&[
            ("FileName", CompletionKind::Property, "Archive entry relative path"),
            ("IsDirectory", CompletionKind::Property, "True if entry is a directory"),
            ("UncompressedLength", CompletionKind::Property, "Uncompressed byte length"),
            ("UnzipToString", CompletionKind::Method, "UnzipToString(LineEndingBehavior, SrcCharset) As String"),
            ("UnzipToBd", CompletionKind::Method, "UnzipToBd(WolfBinData) As Long"),
            ("Extract", CompletionKind::Method, "Extract(DestDirPath) As Long"),
        ]),
        "gzip" => Some(&[
            ("CompressFile", CompletionKind::Method, "CompressFile(SrcPath, DestGzPath) As Long"),
            ("UncompressFile", CompletionKind::Method, "UncompressFile(SrcGzPath, DestPath) As Long"),
            ("CompressStringENC", CompletionKind::Method, "CompressStringENC(Text, Charset, Encoding) As String"),
            ("UncompressStringENC", CompletionKind::Method, "UncompressStringENC(EncodedGz, Charset, Encoding) As String"),
            ("CompressBd", CompletionKind::Method, "CompressBd(WolfBinData) As Long"),
            ("UncompressBd", CompletionKind::Method, "UncompressBd(WolfBinData) As Long"),
        ]),
        "csv" => Some(&[
            ("HasColumnNames", CompletionKind::Property, "True when row 0 stores column headers"),
            ("Delimiter", CompletionKind::Property, "Column delimiter character (default \",\")"),
            ("NumRows", CompletionKind::Property, "Data row count"),
            ("NumColumns", CompletionKind::Property, "Column count"),
            ("LoadFromString", CompletionKind::Method, "LoadFromString(CsvText) As Long"),
            ("LoadFile", CompletionKind::Method, "LoadFile(Path) As Long"),
            ("SaveToString", CompletionKind::Method, "SaveToString() As String"),
            ("SaveFile", CompletionKind::Method, "SaveFile(Path) As Long"),
            ("GetColumnName", CompletionKind::Method, "GetColumnName(ColIndex) As String"),
            ("SetColumnName", CompletionKind::Method, "SetColumnName(ColIndex, Name) As Long"),
            ("GetCell", CompletionKind::Method, "GetCell(Row, Col) As String"),
            ("GetCellByName", CompletionKind::Method, "GetCellByName(Row, ColumnName) As String"),
            ("SetCell", CompletionKind::Method, "SetCell(Row, Col, Value) As Long"),
            ("SetCellByName", CompletionKind::Method, "SetCellByName(Row, ColumnName, Value) As Long"),
        ]),
        "xml" => Some(&[
            ("Tag", CompletionKind::Property, "Element tag name"),
            ("Content", CompletionKind::Property, "Element text content"),
            ("NumChildren", CompletionKind::Property, "Direct child element count"),
            ("LoadXml", CompletionKind::Method, "LoadXml(XmlString) As Long"),
            ("LoadXmlFile", CompletionKind::Method, "LoadXmlFile(Path) As Long"),
            ("GetXml", CompletionKind::Method, "GetXml() As String"),
            ("SaveXml", CompletionKind::Method, "SaveXml(Path) As Long"),
            ("NewChild2", CompletionKind::Method, "NewChild2(Tag, Content)"),
            ("NewChild", CompletionKind::Method, "NewChild(Tag, Content) As WolfXml"),
            ("GetChildWithTag", CompletionKind::Method, "GetChildWithTag(Tag) As WolfXml"),
            ("GetChild", CompletionKind::Method, "GetChild(Index) As WolfXml"),
            ("GetAttrValue", CompletionKind::Method, "GetAttrValue(AttrName) As String"),
            ("AddAttribute", CompletionKind::Method, "AddAttribute(Name, Value) As Long"),
            ("UpdateChildContent", CompletionKind::Method, "UpdateChildContent(TagPath, Text)"),
            ("GetChildContent", CompletionKind::Method, "GetChildContent(TagPath) As String"),
            ("FindPath", CompletionKind::Method, "FindPath(\"a|b|(attr)\") As String"),
        ]),
        "ftp" | "ftp2" => Some(&[
            ("Hostname", CompletionKind::Property, "FTP/FTPS server hostname"),
            ("Port", CompletionKind::Property, "Server TCP port (default 21)"),
            ("Username", CompletionKind::Property, "Account username"),
            ("Password", CompletionKind::Property, "Account password"),
            ("AuthTls", CompletionKind::Property, "Explicit FTPS (AUTH TLS + PROT P)"),
            ("Ssl", CompletionKind::Property, "Implicit FTPS over TLS"),
            ("Passive", CompletionKind::Property, "Use PASV passive data transfers"),
            ("Connect", CompletionKind::Method, "Connect() As Long"),
            ("Disconnect", CompletionKind::Method, "Disconnect() As Long"),
            ("ChangeRemoteDir", CompletionKind::Method, "ChangeRemoteDir(RemoteDir) As Long"),
            ("GetCurrentRemoteDir", CompletionKind::Method, "GetCurrentRemoteDir() As String"),
            ("CreateRemoteDir", CompletionKind::Method, "CreateRemoteDir(DirName) As Long"),
            ("PutFile", CompletionKind::Method, "PutFile(LocalPath, RemoteFilename) As Long"),
            ("PutFileFromTextData", CompletionKind::Method, "PutFileFromTextData(RemoteFilename, Text, [Charset]) As Long"),
            ("GetFile", CompletionKind::Method, "GetFile(RemoteFilename, LocalPath) As Long"),
            ("GetRemoteFileTextData", CompletionKind::Method, "GetRemoteFileTextData(RemoteFilename) As String"),
            ("DeleteRemoteFile", CompletionKind::Method, "DeleteRemoteFile(RemoteFilename) As Long"),
            ("GetDirList", CompletionKind::Method, "GetDirList() As String"),
            ("GetSizeByName", CompletionKind::Method, "GetSizeByName(RemoteFilename) As Long"),
        ]),
        "mailman" => Some(&[
            ("SmtpHost", CompletionKind::Property, "SMTP server hostname"),
            ("SmtpPort", CompletionKind::Property, "SMTP TCP port (587 STARTTLS, 465 SMTPS, 25 plain)"),
            ("SmtpUsername", CompletionKind::Property, "SMTP AUTH username"),
            ("SmtpPassword", CompletionKind::Property, "SMTP AUTH password"),
            ("StartTLS", CompletionKind::Property, "Upgrade connection via STARTTLS"),
            ("SmtpSsl", CompletionKind::Property, "Implicit TLS (port 465)"),
            ("SendEmail", CompletionKind::Method, "SendEmail(WolfEmail) As Long"),
            ("VerifySmtpConnection", CompletionKind::Method, "VerifySmtpConnection() As Long"),
            ("RenderToMime", CompletionKind::Method, "RenderToMime(WolfEmail) As String"),
        ]),
        "email" => Some(&[
            ("Subject", CompletionKind::Property, "Email Subject header"),
            ("From", CompletionKind::Property, "Sender address (e.g. \"Name <user@example.com>\")"),
            ("Body", CompletionKind::Property, "Plain-text body"),
            ("HtmlBody", CompletionKind::Property, "HTML alternative body"),
            ("ReplyTo", CompletionKind::Property, "Reply-To address"),
            ("AddTo", CompletionKind::Method, "AddTo(FriendlyName, EmailAddress) As Long"),
            ("AddCC", CompletionKind::Method, "AddCC(FriendlyName, EmailAddress) As Long"),
            ("AddBcc", CompletionKind::Method, "AddBcc(FriendlyName, EmailAddress) As Long"),
            ("SetHtmlBody", CompletionKind::Method, "SetHtmlBody(Html) As Long"),
            ("AddFileAttachment", CompletionKind::Method, "AddFileAttachment(Path) As String"),
            ("AddStringAttachment", CompletionKind::Method, "AddStringAttachment(Filename, Content) As Long"),
            ("GetMime", CompletionKind::Method, "GetMime() As String — render RFC 5322 MIME message"),
        ]),
        _ => None,
    }
}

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

    #[test]
    fn webbrowser_and_wolf_component_completions_work() {
        let mut proj = sample_project();
        proj.forms[0]
            .form
            .controls
            .push(ControlDef::new("SHDocVwCtl.WebBrowser", "wbMain"));
        let ctx = EditorCompletionContext {
            project: &proj,
            active_form_idx: Some(0),
        };

        let c_wb = "wbMain.Nav";
        let (_, wb_items) = compute_completions(c_wb, c_wb.chars().count(), &ctx, false).unwrap();
        assert!(wb_items.iter().any(|i| i.label == "Navigate"));
        assert!(wb_items.iter().any(|i| i.label == "Navigate2"));

        let c_doc = "wbMain.Document.Get";
        let (_, doc_items) =
            compute_completions(c_doc, c_doc.chars().count(), &ctx, false).unwrap();
        assert!(doc_items.iter().any(|i| i.label == "GetElementById"));

        let c_ns = "Dim h As New Wolf.Ht";
        let (_, ns_items) = compute_completions(c_ns, c_ns.chars().count(), &ctx, false).unwrap();
        assert!(ns_items.iter().any(|i| i.label == "Http"));

        let c_co = "Dim http As Object\nSet http = CreateObject(\"Wolf.Http\")\nhttp.Quick";
        let (_, co_items) = compute_completions(c_co, c_co.chars().count(), &ctx, false).unwrap();
        assert!(co_items.iter().any(|i| i.label == "QuickGetStr"));

        let c_dot = "Dim cr As New Wolf.Crypt\ncr.Encrypt";
        let (_, cr_items) =
            compute_completions(c_dot, c_dot.chars().count(), &ctx, false).unwrap();
        assert!(cr_items.iter().any(|i| i.label == "EncryptStringENC"));

        // Dropped Wolf.* form control & nested Frame control & form-qualified completion
        let mut fra = ControlDef::new("VB.Frame", "fraNet");
        fra.children.push(ControlDef::new("Wolf.Http", "http1"));
        proj.forms[0].form.controls.push(fra);
        let form_name = proj.forms[0].form.name.clone();
        let ctx2 = EditorCompletionContext {
            project: &proj,
            active_form_idx: Some(0),
        };
        let c_ctrl = "http1.Quick";
        let (_, h_items) =
            compute_completions(c_ctrl, c_ctrl.chars().count(), &ctx2, false).unwrap();
        assert!(h_items.iter().any(|i| i.label == "QuickGetStr"));
        assert!(h_items.iter().any(|i| i.label == "QuickGetSb"));

        let c_qual = format!("{form_name}.http1.Auth");
        let (_, q_items) =
            compute_completions(&c_qual, c_qual.chars().count(), &ctx2, false).unwrap();
        assert!(q_items.iter().any(|i| i.label == "AuthToken"));
    }
}
