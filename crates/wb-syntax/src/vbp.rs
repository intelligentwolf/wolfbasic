use crate::encoding::decode_vb6_bytes;
use crate::error::SyntaxError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ProjectType {
    #[default]
    Exe,
    OleExe,
    OleDll,
    Control,
}

impl ProjectType {
    pub fn as_vbp_str(self) -> &'static str {
        match self {
            Self::Exe => "Exe",
            Self::OleExe => "OleExe",
            Self::OleDll => "OleDll",
            Self::Control => "Control",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedModuleRef {
    pub name: String,
    pub path: String,
}

/// Representation of a VB6 `.vbp` project file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VbProject {
    pub project_type: ProjectType,
    pub name: String,
    pub title: String,
    pub startup: String,
    pub forms: Vec<String>,
    pub modules: Vec<NamedModuleRef>,
    pub classes: Vec<NamedModuleRef>,
    pub exe_name32: Option<String>,
    pub major_ver: u16,
    pub minor_ver: u16,
    pub revision_ver: u16,
    pub extra_lines: Vec<String>,
}

impl Default for VbProject {
    fn default() -> Self {
        Self {
            project_type: ProjectType::Exe,
            name: "Project1".to_string(),
            title: "Project1".to_string(),
            startup: "Form1".to_string(),
            forms: Vec::new(),
            modules: Vec::new(),
            classes: Vec::new(),
            exe_name32: None,
            major_ver: 1,
            minor_ver: 0,
            revision_ver: 0,
            extra_lines: Vec::new(),
        }
    }
}

pub fn parse_vbp(bytes: &[u8], file_name: &str) -> Result<VbProject, SyntaxError> {
    let text = decode_vb6_bytes(bytes);
    let mut proj = VbProject::default();
    let mut saw_startup = false;

    for (idx, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('\'') || line.starts_with('[') {
            continue;
        }
        let Some((key, val_raw)) = line.split_once('=') else {
            return Err(SyntaxError::new(
                file_name,
                idx + 1,
                1,
                format!("Expected Key=Value in .vbp file, found `{line}`"),
            ));
        };
        let key = key.trim();
        let val = val_raw.trim();
        let unquoted = val.trim_matches('"');

        match key.to_ascii_lowercase().as_str() {
            "type" => {
                proj.project_type = match unquoted.to_ascii_lowercase().as_str() {
                    "exe" => ProjectType::Exe,
                    "oleexe" => ProjectType::OleExe,
                    "oledll" => ProjectType::OleDll,
                    "control" => ProjectType::Control,
                    other => {
                        return Err(SyntaxError::new(
                            file_name,
                            idx + 1,
                            1,
                            format!("Unknown VB6 project Type `{other}`"),
                        ));
                    }
                };
            }
            "name" => proj.name = unquoted.to_string(),
            "title" => proj.title = unquoted.to_string(),
            "startup" => {
                proj.startup = unquoted.to_string();
                saw_startup = true;
            }
            "form" => proj.forms.push(normalize_rel_path(unquoted)),
            "module" => proj.modules.push(parse_named_ref(val)),
            "class" => proj.classes.push(parse_named_ref(val)),
            "exename32" => proj.exe_name32 = Some(unquoted.to_string()),
            "majorver" => proj.major_ver = unquoted.parse().unwrap_or(1),
            "minorver" => proj.minor_ver = unquoted.parse().unwrap_or(0),
            "revisionver" => proj.revision_ver = unquoted.parse().unwrap_or(0),
            _ => proj.extra_lines.push(line.to_string()),
        }
    }

    if !saw_startup && !proj.forms.is_empty() {
        let first = &proj.forms[0];
        let stem = first
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(first)
            .split('.')
            .next()
            .unwrap_or("Form1");
        proj.startup = stem.to_string();
    }

    Ok(proj)
}

fn parse_named_ref(val: &str) -> NamedModuleRef {
    if let Some((name, path)) = val.split_once(';') {
        NamedModuleRef {
            name: name.trim().to_string(),
            path: normalize_rel_path(path.trim().trim_matches('"')),
        }
    } else {
        let p = normalize_rel_path(val.trim().trim_matches('"'));
        let name = p
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&p)
            .split('.')
            .next()
            .unwrap_or("Module1")
            .to_string();
        NamedModuleRef { name, path: p }
    }
}

fn normalize_rel_path(raw: &str) -> String {
    raw.replace('\\', "/")
}

pub fn serialize_vbp(proj: &VbProject) -> String {
    let mut out = String::new();
    out.push_str(&format!("Type={}\n", proj.project_type.as_vbp_str()));
    for f in &proj.forms {
        out.push_str(&format!("Form={f}\n"));
    }
    for m in &proj.modules {
        out.push_str(&format!("Module={}; {}\n", m.name, m.path));
    }
    for c in &proj.classes {
        out.push_str(&format!("Class={}; {}\n", c.name, c.path));
    }
    out.push_str(&format!("Startup=\"{}\"\n", proj.startup));
    if let Some(exe) = &proj.exe_name32 {
        out.push_str(&format!("ExeName32=\"{exe}\"\n"));
    }
    out.push_str(&format!("Name=\"{}\"\n", proj.name));
    out.push_str(&format!("Title=\"{}\"\n", proj.title));
    out.push_str(&format!("MajorVer={}\n", proj.major_ver));
    out.push_str(&format!("MinorVer={}\n", proj.minor_ver));
    out.push_str(&format!("RevisionVer={}\n", proj.revision_ver));
    for extra in &proj.extra_lines {
        out.push_str(extra);
        out.push('\n');
    }
    out
}
