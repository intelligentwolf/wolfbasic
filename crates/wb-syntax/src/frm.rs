use crate::encoding::decode_vb6_bytes;
use crate::error::SyntaxError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 15 twips = 1 logical pixel at 96 DPI (standard VB6 conversion).
pub const TWIPS_PER_PIXEL: f32 = 15.0;

pub fn twips_to_px(twips: i64) -> f32 {
    twips as f32 / TWIPS_PER_PIXEL
}

pub fn px_to_twips(px: f32) -> i64 {
    (px * TWIPS_PER_PIXEL).round() as i64
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PropValue {
    String(String),
    Int(i64),
    Float(f64),
    HexColor(u32),
    Bool(bool),
    SubProps(BTreeMap<String, PropValue>),
}

impl PropValue {
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(n) => Some(*n),
            Self::Float(f) => Some(*f as i64),
            Self::Bool(b) => Some(if *b { -1 } else { 0 }),
            Self::HexColor(c) => Some(*c as i64),
            Self::String(s) => s.trim().parse::<i64>().ok(),
            Self::SubProps(_) => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            Self::Int(n) => Some(*n != 0),
            Self::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "-1" => Some(true),
                "false" | "0" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_color(&self) -> Option<u32> {
        match self {
            Self::HexColor(c) => Some(*c),
            Self::Int(n) => Some(*n as u32),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlDef {
    pub control_type: String,
    pub name: String,
    pub properties: BTreeMap<String, PropValue>,
    pub children: Vec<ControlDef>,
}

impl ControlDef {
    pub fn new(control_type: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            control_type: control_type.into(),
            name: name.into(),
            properties: BTreeMap::new(),
            children: Vec::new(),
        }
    }

    pub fn get_prop(&self, key: &str) -> Option<&PropValue> {
        self.properties
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    pub fn get_i64(&self, key: &str, default: i64) -> i64 {
        self.get_prop(key).and_then(PropValue::as_i64).unwrap_or(default)
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        self.get_prop(key).and_then(PropValue::as_bool).unwrap_or(default)
    }

    pub fn get_str<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        self.get_prop(key).and_then(PropValue::as_str).unwrap_or(default)
    }

    pub fn get_i64_ci(&self, key: &str) -> Option<i64> {
        self.get_prop(key).and_then(PropValue::as_i64)
    }
}

/// Parsed `.frm` form layout + extracted code section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormDef {
    pub version: String,
    pub name: String,
    pub properties: BTreeMap<String, PropValue>,
    pub controls: Vec<ControlDef>,
    pub attributes: Vec<(String, String)>,
    pub code: String,
    pub code_start_line: usize,
}

pub type FlatControlMeta = (usize, String, String, Option<i64>, Option<String>);

impl FormDef {
    /// Returns pre-order flattened control metadata matching `RuntimeForm::from_def`'s traversal:
    /// `(flat_idx, name, control_type, index_prop, parent_name)`.
    pub fn flat_controls_meta(&self) -> Vec<FlatControlMeta> {
        fn walk(
            defs: &[ControlDef],
            parent: Option<&str>,
            next_idx: &mut usize,
            out: &mut Vec<FlatControlMeta>,
        ) {
            for d in defs {
                let idx = *next_idx;
                *next_idx += 1;
                out.push((
                    idx,
                    d.name.clone(),
                    d.control_type.clone(),
                    d.get_i64_ci("Index"),
                    parent.map(|s| s.to_string()),
                ));
                if !d.children.is_empty() {
                    walk(&d.children, Some(&d.name), next_idx, out);
                }
            }
        }
        let mut out = Vec::new();
        let mut next_idx = 0usize;
        walk(&self.controls, None, &mut next_idx, &mut out);
        out
    }

    pub fn control_by_flat_idx(&self, target: usize) -> Option<&ControlDef> {
        fn walk<'a>(defs: &'a [ControlDef], target: usize, cur: &mut usize) -> Option<&'a ControlDef> {
            for d in defs {
                if *cur == target {
                    return Some(d);
                }
                *cur += 1;
                if let Some(found) = walk(&d.children, target, cur) {
                    return Some(found);
                }
            }
            None
        }
        let mut cur = 0usize;
        walk(&self.controls, target, &mut cur)
    }

    pub fn control_by_flat_idx_mut(&mut self, target: usize) -> Option<&mut ControlDef> {
        fn walk<'a>(
            defs: &'a mut [ControlDef],
            target: usize,
            cur: &mut usize,
        ) -> Option<&'a mut ControlDef> {
            for d in defs {
                if *cur == target {
                    return Some(d);
                }
                *cur += 1;
                if let Some(found) = walk(&mut d.children, target, cur) {
                    return Some(found);
                }
            }
            None
        }
        let mut cur = 0usize;
        walk(&mut self.controls, target, &mut cur)
    }

    pub fn parent_name_by_flat_idx(&self, target: usize) -> Option<String> {
        fn walk(
            defs: &[ControlDef],
            parent: Option<&str>,
            target: usize,
            cur: &mut usize,
        ) -> Option<Option<String>> {
            for d in defs {
                if *cur == target {
                    return Some(parent.map(|s| s.to_string()));
                }
                *cur += 1;
                if let Some(found) = walk(&d.children, Some(&d.name), target, cur) {
                    return Some(found);
                }
            }
            None
        }
        let mut cur = 0usize;
        walk(&self.controls, None, target, &mut cur).flatten()
    }

    pub fn remove_control_by_flat_idx(&mut self, target: usize) -> bool {
        fn walk(defs: &mut Vec<ControlDef>, target: usize, cur: &mut usize) -> bool {
            for i in 0..defs.len() {
                if *cur == target {
                    defs.remove(i);
                    return true;
                }
                *cur += 1;
                if walk(&mut defs[i].children, target, cur) {
                    return true;
                }
            }
            false
        }
        let mut cur = 0usize;
        walk(&mut self.controls, target, &mut cur)
    }
}

impl Default for FormDef {
    fn default() -> Self {
        let mut properties = BTreeMap::new();
        properties.insert("Caption".to_string(), PropValue::String("Form1".to_string()));
        properties.insert("ClientHeight".to_string(), PropValue::Int(4800));
        properties.insert("ClientLeft".to_string(), PropValue::Int(120));
        properties.insert("ClientTop".to_string(), PropValue::Int(450));
        properties.insert("ClientWidth".to_string(), PropValue::Int(7200));
        properties.insert("ScaleHeight".to_string(), PropValue::Int(4800));
        properties.insert("ScaleWidth".to_string(), PropValue::Int(7200));
        Self {
            version: "5.00".to_string(),
            name: "Form1".to_string(),
            properties,
            controls: Vec::new(),
            attributes: vec![
                ("VB_Name".to_string(), "\"Form1\"".to_string()),
                ("VB_GlobalNameSpace".to_string(), "False".to_string()),
                ("VB_Creatable".to_string(), "False".to_string()),
                ("VB_PredeclaredId".to_string(), "True".to_string()),
                ("VB_Exposed".to_string(), "False".to_string()),
            ],
            code: String::new(),
            code_start_line: 1,
        }
    }
}

/// Parsed `.bas` or `.cls` module header + code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeModuleFile {
    pub name: String,
    pub is_class: bool,
    pub attributes: Vec<(String, String)>,
    pub code: String,
    pub code_start_line: usize,
}

pub fn parse_frm(bytes: &[u8], file_name: &str) -> Result<FormDef, SyntaxError> {
    let text = decode_vb6_bytes(bytes);
    let lines: Vec<&str> = text.lines().collect();
    let mut cursor = 0usize;
    let mut version = "5.00".to_string();

    while cursor < lines.len() {
        let trimmed = lines[cursor].trim();
        if trimmed.is_empty() {
            cursor += 1;
            continue;
        }
        if let Some(rest) = strip_prefix_ci(trimmed, "VERSION ") {
            version = rest.trim().to_string();
            cursor += 1;
            continue;
        }
        if trimmed.eq_ignore_ascii_case("Object") || strip_prefix_ci(trimmed, "Object =").is_some() {
            cursor += 1;
            continue;
        }
        break;
    }

    if cursor >= lines.len() {
        return Err(SyntaxError::new(file_name, 1, 1, "Empty .frm file"));
    }

    let first_trimmed = lines[cursor].trim();
    if let Some((kind, form_name)) = parse_begin_header(first_trimmed) {
        if !kind.eq_ignore_ascii_case("VB.Form") && !kind.eq_ignore_ascii_case("Form") {
            return Err(SyntaxError::new(
                file_name,
                cursor + 1,
                1,
                format!("Expected `Begin VB.Form ...`, found `{first_trimmed}`"),
            ));
        }
        cursor += 1;
        let (properties, controls) = parse_block(&lines, &mut cursor, file_name)?;
        let (attributes, code, code_start_line) = extract_attributes_and_code(&lines, cursor, &form_name);
        let name = attributes
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("VB_Name"))
            .map(|(_, v)| v.trim_matches('"').to_string())
            .unwrap_or(form_name);

        Ok(FormDef {
            version,
            name,
            properties,
            controls,
            attributes,
            code,
            code_start_line,
        })
    } else {
        Err(SyntaxError::new(
            file_name,
            cursor + 1,
            1,
            format!("Expected `Begin VB.Form <Name>`, found `{first_trimmed}`"),
        ))
    }
}

pub fn parse_code_file(bytes: &[u8], file_name: &str, is_class: bool) -> Result<CodeModuleFile, SyntaxError> {
    let text = decode_vb6_bytes(bytes);
    let lines: Vec<&str> = text.lines().collect();
    let mut cursor = 0usize;

    while cursor < lines.len() {
        let t = lines[cursor].trim();
        if t.is_empty()
            || strip_prefix_ci(t, "VERSION ").is_some()
            || t.eq_ignore_ascii_case("BEGIN")
            || t.eq_ignore_ascii_case("END")
            || strip_prefix_ci(t, "MultiUse").is_some()
            || strip_prefix_ci(t, "Persistable").is_some()
            || strip_prefix_ci(t, "DataBindingBehavior").is_some()
            || strip_prefix_ci(t, "DataSourceBehavior").is_some()
            || strip_prefix_ci(t, "MTSTransactionMode").is_some()
        {
            cursor += 1;
            continue;
        }
        break;
    }

    let fallback_name = file_name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(file_name)
        .split('.')
        .next()
        .unwrap_or("Module1")
        .to_string();

    let (attributes, code, code_start_line) = extract_attributes_and_code(&lines, cursor, &fallback_name);
    let name = attributes
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("VB_Name"))
        .map(|(_, v)| v.trim_matches('"').to_string())
        .unwrap_or(fallback_name);

    Ok(CodeModuleFile {
        name,
        is_class,
        attributes,
        code,
        code_start_line,
    })
}

fn extract_attributes_and_code(
    lines: &[&str],
    mut cursor: usize,
    default_name: &str,
) -> (Vec<(String, String)>, String, usize) {
    let mut attributes = Vec::new();
    while cursor < lines.len() {
        let t = lines[cursor].trim();
        if t.is_empty() {
            cursor += 1;
            continue;
        }
        if let Some(rest) = strip_prefix_ci(t, "Attribute ") {
            if let Some((k, v)) = rest.split_once('=') {
                attributes.push((k.trim().to_string(), v.trim().to_string()));
            }
            cursor += 1;
            continue;
        }
        break;
    }

    if attributes.is_empty() {
        attributes.push(("VB_Name".to_string(), format!("\"{default_name}\"")));
    }

    let code_start_line = cursor + 1;
    let code = if cursor < lines.len() {
        lines[cursor..].join("\n")
    } else {
        String::new()
    };
    (attributes, code, code_start_line)
}

fn parse_block(
    lines: &[&str],
    cursor: &mut usize,
    file_name: &str,
) -> Result<(BTreeMap<String, PropValue>, Vec<ControlDef>), SyntaxError> {
    let mut props = BTreeMap::new();
    let mut children = Vec::new();

    while *cursor < lines.len() {
        let line = lines[*cursor].trim();
        if line.is_empty() {
            *cursor += 1;
            continue;
        }
        if line.eq_ignore_ascii_case("End") {
            *cursor += 1;
            return Ok((props, children));
        }
        if let Some(sub_name) = strip_prefix_ci(line, "BeginProperty ") {
            let sub_name = sub_name.split('{').next().unwrap_or(sub_name).trim().to_string();
            *cursor += 1;
            let sub_props = parse_sub_property_block(lines, cursor, file_name)?;
            props.insert(sub_name, PropValue::SubProps(sub_props));
            continue;
        }
        if let Some((ctrl_type, ctrl_name)) = parse_begin_header(line) {
            *cursor += 1;
            let (ctrl_props, ctrl_children) = parse_block(lines, cursor, file_name)?;
            children.push(ControlDef {
                control_type: ctrl_type,
                name: ctrl_name,
                properties: ctrl_props,
                children: ctrl_children,
            });
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_string();
            let val_part = strip_inline_comment(v.trim());
            props.insert(key, parse_prop_value(val_part));
        }
        *cursor += 1;
    }

    Err(SyntaxError::new(
        file_name,
        lines.len(),
        1,
        "Unexpected end of .frm block: missing `End`",
    ))
}

fn parse_sub_property_block(
    lines: &[&str],
    cursor: &mut usize,
    file_name: &str,
) -> Result<BTreeMap<String, PropValue>, SyntaxError> {
    let mut props = BTreeMap::new();
    while *cursor < lines.len() {
        let line = lines[*cursor].trim();
        if line.is_empty() {
            *cursor += 1;
            continue;
        }
        if line.eq_ignore_ascii_case("EndProperty") {
            *cursor += 1;
            return Ok(props);
        }
        if let Some(sub_name) = strip_prefix_ci(line, "BeginProperty ") {
            let sub_name = sub_name.split('{').next().unwrap_or(sub_name).trim().to_string();
            *cursor += 1;
            let sub_props = parse_sub_property_block(lines, cursor, file_name)?;
            props.insert(sub_name, PropValue::SubProps(sub_props));
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_string();
            let val_part = strip_inline_comment(v.trim());
            props.insert(key, parse_prop_value(val_part));
        }
        *cursor += 1;
    }
    Err(SyntaxError::new(
        file_name,
        lines.len(),
        1,
        "Unexpected end of BeginProperty block: missing `EndProperty`",
    ))
}

fn parse_begin_header(line: &str) -> Option<(String, String)> {
    let rest = strip_prefix_ci(line, "Begin ")?;
    let mut parts = rest.split_whitespace();
    let kind = parts.next()?.to_string();
    let name = parts.next()?.to_string();
    Some((kind, name))
}

fn strip_inline_comment(val: &str) -> &str {
    let mut in_str = false;
    let bytes = val.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            in_str = !in_str;
        } else if !in_str && bytes[i] == b'\'' {
            return val[..i].trim();
        }
        i += 1;
    }
    val.trim()
}

pub fn parse_prop_value(raw: &str) -> PropValue {
    let s = raw.trim();
    if s.starts_with('"') && s.ends_with('"') && s.len() >= 2 {
        let inner = &s[1..s.len() - 1];
        return PropValue::String(inner.replace("\"\"", "\""));
    }
    if s.eq_ignore_ascii_case("True") {
        return PropValue::Bool(true);
    }
    if s.eq_ignore_ascii_case("False") {
        return PropValue::Bool(false);
    }
    if let Some(hex) = strip_prefix_ci(s, "&H") {
        let hex = hex.trim_end_matches('&');
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            return PropValue::HexColor(v);
        }
    }
    if let Ok(n) = s.parse::<i64>() {
        return PropValue::Int(n);
    }
    if let Ok(f) = s.parse::<f64>() {
        return PropValue::Float(f);
    }
    PropValue::String(s.to_string())
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

pub fn serialize_frm(form: &FormDef) -> String {
    let mut out = String::new();
    out.push_str(&format!("VERSION {}\n", form.version));
    out.push_str(&format!("Begin VB.Form {}\n", form.name));
    write_props(&mut out, &form.properties, 3);
    for ctrl in &form.controls {
        write_control(&mut out, ctrl, 3);
    }
    out.push_str("End\n");
    if form.attributes.is_empty() {
        out.push_str(&format!("Attribute VB_Name = \"{}\"\n", form.name));
    } else {
        for (k, v) in &form.attributes {
            if k.eq_ignore_ascii_case("VB_Name") {
                out.push_str(&format!("Attribute VB_Name = \"{}\"\n", form.name));
            } else {
                out.push_str(&format!("Attribute {k} = {v}\n"));
            }
        }
    }
    if !form.code.is_empty() {
        out.push_str(&form.code);
        if !form.code.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

fn write_control(out: &mut String, ctrl: &ControlDef, indent: usize) {
    let pad = " ".repeat(indent);
    out.push_str(&format!("{pad}Begin {} {}\n", ctrl.control_type, ctrl.name));
    write_props(out, &ctrl.properties, indent + 3);
    for child in &ctrl.children {
        write_control(out, child, indent + 3);
    }
    out.push_str(&format!("{pad}End\n"));
}

fn write_props(out: &mut String, props: &BTreeMap<String, PropValue>, indent: usize) {
    let pad = " ".repeat(indent);
    for (k, v) in props {
        match v {
            PropValue::String(s) => {
                let escaped = s.replace('"', "\"\"");
                out.push_str(&format!("{pad}{k} = \"{escaped}\"\n"));
            }
            PropValue::Int(n) => out.push_str(&format!("{pad}{k} = {n}\n")),
            PropValue::Float(f) => out.push_str(&format!("{pad}{k} = {f}\n")),
            PropValue::HexColor(c) => out.push_str(&format!("{pad}{k} = &H{c:08X}&\n")),
            PropValue::Bool(b) => out.push_str(&format!(
                "{pad}{k} = {}\n",
                if *b { "-1  'True" } else { "0   'False" }
            )),
            PropValue::SubProps(sub) => {
                out.push_str(&format!("{pad}BeginProperty {k}\n"));
                write_props(out, sub, indent + 3);
                out.push_str(&format!("{pad}EndProperty\n"));
            }
        }
    }
}
