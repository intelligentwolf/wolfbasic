use crate::error::RuntimeError;
use crate::wolfkit::WolfComponentInstance;
use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wb_compiler::{ConstValue, VarTypeSpec};
use wb_syntax::ast::{BinOp, CompareMode};

pub type Shared<T> = Rc<RefCell<T>>;

pub fn shared<T>(v: T) -> Shared<T> {
    Rc::new(RefCell::new(v))
}

#[derive(Debug, Clone, Default)]
pub enum Variant {
    #[default]
    Empty,
    Null,
    Missing,
    Bool(bool),
    Byte(u8),
    Integer(i16),
    Long(i32),
    Single(f32),
    Double(f64),
    Currency(i64), // scaled by 10_000 (4 decimal places)
    Date(f64),     // OLE Automation days since 1899-12-30
    String(String),
    Array(Shared<VbArray>),
    Udt(Shared<VbUdt>),
    Object(Option<ObjectRef>),
}

#[derive(Debug, Clone)]
pub struct ArrayBounds {
    pub lower: i64,
    pub upper: i64,
}

impl ArrayBounds {
    pub fn len(&self) -> usize {
        if self.upper < self.lower {
            0
        } else {
            (self.upper - self.lower + 1) as usize
        }
    }

    pub fn is_empty(&self) -> bool {
        self.upper < self.lower
    }
}

#[derive(Debug, Clone)]
pub struct VbArray {
    pub bounds: Vec<ArrayBounds>,
    pub data: Vec<Variant>,
    pub elem_type: VarTypeSpec,
}

impl VbArray {
    pub fn new(bounds: Vec<ArrayBounds>, elem_type: VarTypeSpec) -> Self {
        let total = bounds
            .iter()
            .fold(1usize, |acc, b| acc.saturating_mul(b.len()));
        let default_elem = default_for_type(&elem_type);
        Self {
            bounds,
            data: vec![default_elem; total],
            elem_type,
        }
    }

    pub fn flat_index(&self, indices: &[i64]) -> Result<usize, RuntimeError> {
        if indices.len() != self.bounds.len() {
            return Err(RuntimeError::subscript_out_of_range());
        }
        let mut idx = 0usize;
        let mut stride = 1usize;
        for (b, &i) in self.bounds.iter().zip(indices.iter()) {
            if i < b.lower || i > b.upper {
                return Err(RuntimeError::subscript_out_of_range());
            }
            let offset = (i - b.lower) as usize;
            idx += offset * stride;
            stride *= b.len();
        }
        Ok(idx)
    }

    pub fn get(&self, indices: &[i64]) -> Result<Variant, RuntimeError> {
        let idx = self.flat_index(indices)?;
        Ok(self.data[idx].clone())
    }

    pub fn set(&mut self, indices: &[i64], val: Variant) -> Result<(), RuntimeError> {
        let idx = self.flat_index(indices)?;
        self.data[idx] = coerce_to_type(val, &self.elem_type)?;
        Ok(())
    }

    pub fn redim_preserve(&mut self, new_bounds: Vec<ArrayBounds>) -> Result<(), RuntimeError> {
        if self.bounds.is_empty() {
            *self = Self::new(new_bounds, self.elem_type.clone());
            return Ok(());
        }
        if new_bounds.len() != self.bounds.len() {
            return Err(RuntimeError::subscript_out_of_range());
        }
        let mut next = Self::new(new_bounds.clone(), self.elem_type.clone());
        let old_last = self.bounds.len() - 1;
        for i in 0..old_last {
            if self.bounds[i].lower != new_bounds[i].lower
                || self.bounds[i].upper != new_bounds[i].upper
            {
                return Err(RuntimeError::subscript_out_of_range());
            }
        }
        let copy_len = self.data.len().min(next.data.len());
        next.data[..copy_len].clone_from_slice(&self.data[..copy_len]);
        *self = next;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct VbUdt {
    pub type_name: String,
    pub fields: HashMap<String, Variant>,
}

#[derive(Debug, Clone)]
pub struct VbCollection {
    pub items: Vec<(Option<String>, Variant)>,
}

impl VbCollection {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn add(
        &mut self,
        item: Variant,
        key: Option<String>,
        before: Option<Variant>,
        after: Option<Variant>,
    ) -> Result<(), RuntimeError> {
        if let Some(ref k) = key
            && self
                .items
                .iter()
                .any(|(ek, _)| ek.as_ref().is_some_and(|s| s.eq_ignore_ascii_case(k)))
        {
            return Err(RuntimeError::new(
                457,
                "This key is already associated with an element of this collection",
            ));
        }
        let insert_idx = if let Some(b) = before {
            self.resolve_index(&b)?
        } else if let Some(a) = after {
            self.resolve_index(&a)? + 1
        } else {
            self.items.len()
        };
        self.items.insert(insert_idx.min(self.items.len()), (key, item));
        Ok(())
    }

    pub fn resolve_index(&self, key_or_idx: &Variant) -> Result<usize, RuntimeError> {
        match key_or_idx {
            Variant::String(k) => self
                .items
                .iter()
                .position(|(ek, _)| ek.as_ref().is_some_and(|s| s.eq_ignore_ascii_case(k)))
                .ok_or_else(|| RuntimeError::invalid_proc_call("Collection key not found")),
            other => {
                let idx = other.to_long()?; // 1-based in VB6!
                if idx < 1 || (idx as usize) > self.items.len() {
                    return Err(RuntimeError::subscript_out_of_range());
                }
                Ok((idx - 1) as usize)
            }
        }
    }
}

impl Default for VbCollection {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct VbClassInstance {
    pub instance_id: u64,
    pub class_name: String,
    pub fields: HashMap<String, Variant>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubCollectionKind {
    ListItems,
    ColumnHeaders,
    TreeNodes,
    Tabs,
    StatusPanels,
    DataGridColumns,
    RecordsetFields,
    WebLinks,
    WebImages,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubItemKind {
    ListItem,
    ColumnHeader,
    TreeNode,
    Tab,
    StatusPanel,
    DataGridColumn,
    ListSubItems,
    DataRecordset,
    DataField,
    WebDocument,
    WebBody,
    WebElement,
    WebLinkItem,
    WebImageItem,
}

#[derive(Debug, Clone)]
pub enum ObjectRef {
    Form(String),
    Module(String),
    Control {
        form_name: String,
        control_name: String,
        index: Option<i64>,
    },
    ControlArray {
        form_name: String,
        control_name: String,
    },
    ControlSubCollection {
        form_name: String,
        control_id: usize,
        kind: SubCollectionKind,
    },
    ControlSubItem {
        form_name: String,
        control_id: usize,
        kind: SubItemKind,
        item_idx: usize,
    },
    Class(Shared<VbClassInstance>),
    Collection(Shared<VbCollection>),
    WolfComponent(Shared<WolfComponentInstance>),
    ErrObj,
    DebugObj,
    AppObj,
    ScreenObj,
    ClipboardObj,
    ConsoleObj,
}

impl Variant {
    pub fn from_const(c: &ConstValue) -> Self {
        match c {
            ConstValue::Empty => Self::Empty,
            ConstValue::Null => Self::Null,
            ConstValue::Nothing => Self::Object(None),
            ConstValue::Missing => Self::Missing,
            ConstValue::Bool(b) => Self::Bool(*b),
            ConstValue::Int(n) => {
                if *n >= i16::MIN as i64 && *n <= i16::MAX as i64 {
                    Self::Integer(*n as i16)
                } else {
                    Self::Long(*n as i32)
                }
            }
            ConstValue::Float(f) => Self::Double(*f),
            ConstValue::String(s) => Self::String(s.clone()),
            ConstValue::Date(d) => Self::Date(parse_vb_date(d).unwrap_or(0.0)),
        }
    }

    pub fn var_type_code(&self) -> i64 {
        match self {
            Self::Empty => 0,
            Self::Null => 1,
            Self::Missing => 10,
            Self::Integer(_) => 2,
            Self::Long(_) => 3,
            Self::Single(_) => 4,
            Self::Double(_) => 5,
            Self::Currency(_) => 6,
            Self::Date(_) => 7,
            Self::String(_) => 8,
            Self::Object(_) => 9,
            Self::Bool(_) => 11,
            Self::Byte(_) => 17,
            Self::Array(_) => 8192 + 12,
            Self::Udt(_) => 36,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Empty => "Empty",
            Self::Null => "Null",
            Self::Missing => "Error",
            Self::Bool(_) => "Boolean",
            Self::Byte(_) => "Byte",
            Self::Integer(_) => "Integer",
            Self::Long(_) => "Long",
            Self::Single(_) => "Single",
            Self::Double(_) => "Double",
            Self::Currency(_) => "Currency",
            Self::Date(_) => "Date",
            Self::String(_) => "String",
            Self::Array(_) => "Variant()",
            Self::Udt(_) => "UserDefinedType",
            Self::Object(None) => "Nothing",
            Self::Object(Some(ObjectRef::Form(_))) => "Form",
            Self::Object(Some(ObjectRef::Module(_))) => "Module",
            Self::Object(Some(ObjectRef::Control { .. })) => "Control",
            Self::Object(Some(ObjectRef::ControlArray { .. })) => "Object",
            Self::Object(Some(ObjectRef::ControlSubCollection { .. })) => "Collection",
            Self::Object(Some(ObjectRef::ControlSubItem { .. })) => "Object",
            Self::Object(Some(ObjectRef::Class(_))) => "Object",
            Self::Object(Some(ObjectRef::Collection(_))) => "Collection",
            Self::Object(Some(ObjectRef::WolfComponent(inst))) => inst.borrow().class_name(),
            Self::Object(Some(ObjectRef::ErrObj)) => "ErrObject",
            Self::Object(Some(ObjectRef::DebugObj)) => "Debug",
            Self::Object(Some(ObjectRef::AppObj)) => "App",
            Self::Object(Some(ObjectRef::ScreenObj)) => "Screen",
            Self::Object(Some(ObjectRef::ClipboardObj)) => "Clipboard",
            Self::Object(Some(ObjectRef::ConsoleObj)) => "Console",
        }
    }

    pub fn is_numeric(&self) -> bool {
        match self {
            Self::Empty
            | Self::Bool(_)
            | Self::Byte(_)
            | Self::Integer(_)
            | Self::Long(_)
            | Self::Single(_)
            | Self::Double(_)
            | Self::Currency(_)
            | Self::Date(_) => true,
            Self::String(s) => s.trim().parse::<f64>().is_ok(),
            _ => false,
        }
    }

    pub fn to_bool(&self) -> Result<bool, RuntimeError> {
        match self {
            Self::Empty => Ok(false),
            Self::Null => Err(RuntimeError::new(94, "Invalid use of Null")),
            Self::Bool(b) => Ok(*b),
            Self::Byte(b) => Ok(*b != 0),
            Self::Integer(n) => Ok(*n != 0),
            Self::Long(n) => Ok(*n != 0),
            Self::Single(f) => Ok(*f != 0.0),
            Self::Double(f) => Ok(*f != 0.0),
            Self::Currency(c) => Ok(*c != 0),
            Self::Date(d) => Ok(*d != 0.0),
            Self::String(s) => {
                let t = s.trim();
                if t.eq_ignore_ascii_case("true") {
                    Ok(true)
                } else if t.eq_ignore_ascii_case("false") {
                    Ok(false)
                } else if let Ok(n) = t.parse::<f64>() {
                    Ok(n != 0.0)
                } else {
                    Err(RuntimeError::type_mismatch(format!(
                        "Cannot convert `{s}` to Boolean"
                    )))
                }
            }
            _ => Err(RuntimeError::type_mismatch("Cannot convert value to Boolean")),
        }
    }

    pub fn to_double(&self) -> Result<f64, RuntimeError> {
        match self {
            Self::Empty => Ok(0.0),
            Self::Null => Err(RuntimeError::new(94, "Invalid use of Null")),
            Self::Bool(b) => Ok(if *b { -1.0 } else { 0.0 }),
            Self::Byte(b) => Ok(*b as f64),
            Self::Integer(n) => Ok(*n as f64),
            Self::Long(n) => Ok(*n as f64),
            Self::Single(f) => Ok(*f as f64),
            Self::Double(f) => Ok(*f),
            Self::Currency(c) => Ok(*c as f64 / 10_000.0),
            Self::Date(d) => Ok(*d),
            Self::String(s) => {
                let t = s.trim();
                if t.is_empty() {
                    return Err(RuntimeError::type_mismatch("Type mismatch: empty String to Double"));
                }
                t.parse::<f64>().map_err(|_| {
                    RuntimeError::type_mismatch(format!("Type mismatch: `{s}` is not numeric"))
                })
            }
            _ => Err(RuntimeError::type_mismatch("Type mismatch")),
        }
    }

    pub fn to_long(&self) -> Result<i32, RuntimeError> {
        let f = self.to_double()?;
        let rounded = banker_round(f);
        if rounded < i32::MIN as f64 || rounded > i32::MAX as f64 {
            return Err(RuntimeError::overflow());
        }
        Ok(rounded as i32)
    }

    pub fn to_i64(&self) -> Result<i64, RuntimeError> {
        match self {
            Self::Empty => Ok(0),
            Self::Bool(b) => Ok(if *b { -1 } else { 0 }),
            Self::Byte(b) => Ok(*b as i64),
            Self::Integer(n) => Ok(*n as i64),
            Self::Long(n) => Ok(*n as i64),
            _ => Ok(banker_round(self.to_double()?) as i64),
        }
    }

    pub fn to_integer(&self) -> Result<i16, RuntimeError> {
        let n = self.to_long()?;
        if n < i16::MIN as i32 || n > i16::MAX as i32 {
            return Err(RuntimeError::overflow());
        }
        Ok(n as i16)
    }

    pub fn to_vb_string(&self) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Null => "Null".to_string(),
            Self::Missing => String::new(),
            Self::Bool(true) => "True".to_string(),
            Self::Bool(false) => "False".to_string(),
            Self::Byte(b) => b.to_string(),
            Self::Integer(n) => n.to_string(),
            Self::Long(n) => n.to_string(),
            Self::Single(f) => format_float(*f as f64),
            Self::Double(f) => format_float(*f),
            Self::Currency(c) => {
                let f = *c as f64 / 10_000.0;
                format_float(f)
            }
            Self::Date(d) => format_vb_date(*d),
            Self::String(s) => s.clone(),
            Self::Array(_) => "<Array>".to_string(),
            Self::Udt(u) => format!("<Type {}>", u.borrow().type_name),
            Self::Object(None) => "Nothing".to_string(),
            Self::Object(Some(o)) => format!("<{:?}>", o),
        }
    }
}

pub fn format_float(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e15 {
        format!("{}", f as i64)
    } else {
        // Avoid noisy IEEE-754 trailing dust like 0.30000000000000004
        let s = format!("{f:.12}");
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    }
}

pub fn banker_round(x: f64) -> f64 {
    let f = x.floor();
    let frac = x - f;
    if (frac - 0.5).abs() < 1e-12 {
        if (f as i64) % 2 == 0 { f } else { f + 1.0 }
    } else {
        x.round()
    }
}

pub fn default_for_type(ty: &VarTypeSpec) -> Variant {
    match ty {
        VarTypeSpec::Variant => Variant::Empty,
        VarTypeSpec::Boolean => Variant::Bool(false),
        VarTypeSpec::Byte => Variant::Byte(0),
        VarTypeSpec::Integer => Variant::Integer(0),
        VarTypeSpec::Long => Variant::Long(0),
        VarTypeSpec::Single => Variant::Single(0.0),
        VarTypeSpec::Double => Variant::Double(0.0),
        VarTypeSpec::Currency => Variant::Currency(0),
        VarTypeSpec::Date => Variant::Date(0.0),
        VarTypeSpec::String(Some(len)) => Variant::String(" ".repeat(*len)),
        VarTypeSpec::String(None) => Variant::String(String::new()),
        VarTypeSpec::Object | VarTypeSpec::Named(_) => Variant::Object(None),
    }
}

pub fn coerce_to_type(val: Variant, ty: &VarTypeSpec) -> Result<Variant, RuntimeError> {
    match ty {
        VarTypeSpec::Variant => Ok(val),
        VarTypeSpec::Boolean => Ok(Variant::Bool(val.to_bool()?)),
        VarTypeSpec::Byte => {
            let n = val.to_long()?;
            if !(0..=255).contains(&n) {
                return Err(RuntimeError::overflow());
            }
            Ok(Variant::Byte(n as u8))
        }
        VarTypeSpec::Integer => Ok(Variant::Integer(val.to_integer()?)),
        VarTypeSpec::Long => Ok(Variant::Long(val.to_long()?)),
        VarTypeSpec::Single => Ok(Variant::Single(val.to_double()? as f32)),
        VarTypeSpec::Double => Ok(Variant::Double(val.to_double()?)),
        VarTypeSpec::Currency => {
            let f = val.to_double()?;
            Ok(Variant::Currency((f * 10_000.0).round() as i64))
        }
        VarTypeSpec::Date => match val {
            Variant::Date(d) => Ok(Variant::Date(d)),
            Variant::String(s) => Ok(Variant::Date(parse_vb_date(&s)?)),
            other => Ok(Variant::Date(other.to_double()?)),
        },
        VarTypeSpec::String(fixed) => {
            let mut s = val.to_vb_string();
            if let Some(len) = fixed {
                let cur: Vec<char> = s.chars().collect();
                if cur.len() > *len {
                    s = cur[..*len].iter().collect();
                } else if cur.len() < *len {
                    s.extend(std::iter::repeat_n(' ', *len - cur.len()));
                }
            }
            Ok(Variant::String(s))
        }
        VarTypeSpec::Object | VarTypeSpec::Named(_) => Ok(val),
    }
}

pub fn ole_epoch() -> NaiveDate {
    NaiveDate::from_ymd_opt(1899, 12, 30).expect("valid OLE epoch")
}

pub fn naive_datetime_to_ole(dt: NaiveDateTime) -> f64 {
    let days = (dt.date() - ole_epoch()).num_days() as f64;
    let secs = dt.time().num_seconds_from_midnight() as f64;
    if days >= 0.0 {
        days + secs / 86_400.0
    } else {
        days - secs / 86_400.0
    }
}

pub fn ole_to_naive_datetime(serial: f64) -> NaiveDateTime {
    let days = serial.trunc() as i64;
    let frac = serial.fract().abs();
    let secs = (frac * 86_400.0).round() as u32 % 86_400;
    let date = ole_epoch() + chrono::Duration::days(days);
    let time = NaiveTime::from_num_seconds_from_midnight_opt(secs, 0).unwrap_or_default();
    NaiveDateTime::new(date, time)
}

pub fn parse_vb_date(s: &str) -> Result<f64, RuntimeError> {
    let t = s.trim();
    for fmt in [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d",
        "%m/%d/%Y %H:%M:%S",
        "%m/%d/%Y %I:%M:%S %p",
        "%m/%d/%Y",
        "%d-%b-%Y",
    ] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(t, fmt) {
            return Ok(naive_datetime_to_ole(dt));
        }
        if let Ok(d) = NaiveDate::parse_from_str(t, fmt) {
            return Ok(naive_datetime_to_ole(d.and_hms_opt(0, 0, 0).unwrap()));
        }
    }
    if let Ok(tm) = NaiveTime::parse_from_str(t, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(t, "%I:%M:%S %p"))
        .or_else(|_| NaiveTime::parse_from_str(t, "%H:%M"))
    {
        return Ok(tm.num_seconds_from_midnight() as f64 / 86_400.0);
    }
    Err(RuntimeError::type_mismatch(format!(
        "Invalid date literal `{s}`"
    )))
}

pub fn format_vb_date(serial: f64) -> String {
    let dt = ole_to_naive_datetime(serial);
    if serial.fract().abs() < 1e-9 {
        format!("{:04}-{:02}-{:02}", dt.year(), dt.month(), dt.day())
    } else if serial.trunc() == 0.0 {
        format!("{:02}:{:02}:{:02}", dt.hour(), dt.minute(), dt.second())
    } else {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            dt.year(),
            dt.month(),
            dt.day(),
            dt.hour(),
            dt.minute(),
            dt.second()
        )
    }
}

pub fn eval_binary(
    op: BinOp,
    lhs: Variant,
    rhs: Variant,
    cmp_mode: CompareMode,
) -> Result<Variant, RuntimeError> {
    if matches!(op, BinOp::Is) {
        let same = match (&lhs, &rhs) {
            (Variant::Object(None), Variant::Object(None)) => true,
            (Variant::Object(Some(a)), Variant::Object(Some(b))) => object_ptr_eq(a, b),
            (Variant::Empty, Variant::Object(None)) | (Variant::Object(None), Variant::Empty) => true,
            _ => false,
        };
        return Ok(Variant::Bool(same));
    }

    if matches!(op, BinOp::Concat) {
        let ls = if matches!(lhs, Variant::Null) {
            String::new()
        } else {
            lhs.to_vb_string()
        };
        let rs = if matches!(rhs, Variant::Null) {
            String::new()
        } else {
            rhs.to_vb_string()
        };
        return Ok(Variant::String(format!("{ls}{rs}")));
    }

    if matches!(op, BinOp::Like) {
        let text = lhs.to_vb_string();
        let pat = rhs.to_vb_string();
        return Ok(Variant::Bool(vb_like(&text, &pat, cmp_mode)));
    }

    if matches!(lhs, Variant::Null) || matches!(rhs, Variant::Null) {
        return Ok(Variant::Null);
    }

    match op {
        BinOp::Add => {
            if matches!(lhs, Variant::String(_)) && matches!(rhs, Variant::String(_)) {
                return Ok(Variant::String(format!(
                    "{}{}",
                    lhs.to_vb_string(),
                    rhs.to_vb_string()
                )));
            }
            numeric_add(lhs, rhs)
        }
        BinOp::Sub => numeric_sub(lhs, rhs),
        BinOp::Mul => numeric_mul(lhs, rhs),
        BinOp::Div => {
            let a = lhs.to_double()?;
            let b = rhs.to_double()?;
            if b == 0.0 {
                return Err(RuntimeError::division_by_zero());
            }
            Ok(Variant::Double(a / b))
        }
        BinOp::IntDiv => {
            let a = lhs.to_long()?;
            let b = rhs.to_long()?;
            if b == 0 {
                return Err(RuntimeError::division_by_zero());
            }
            Ok(Variant::Long(a / b))
        }
        BinOp::Mod => {
            let a = lhs.to_long()?;
            let b = rhs.to_long()?;
            if b == 0 {
                return Err(RuntimeError::division_by_zero());
            }
            Ok(Variant::Long(a % b))
        }
        BinOp::Pow => {
            let a = lhs.to_double()?;
            let b = rhs.to_double()?;
            Ok(Variant::Double(a.powf(b)))
        }
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            let ord = compare_variants(&lhs, &rhs, cmp_mode)?;
            let res = match op {
                BinOp::Eq => ord == std::cmp::Ordering::Equal,
                BinOp::Ne => ord != std::cmp::Ordering::Equal,
                BinOp::Lt => ord == std::cmp::Ordering::Less,
                BinOp::Le => ord != std::cmp::Ordering::Greater,
                BinOp::Gt => ord == std::cmp::Ordering::Greater,
                BinOp::Ge => ord != std::cmp::Ordering::Less,
                _ => unreachable!(),
            };
            Ok(Variant::Bool(res))
        }
        BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Eqv | BinOp::Imp => {
            if matches!(lhs, Variant::Bool(_)) && matches!(rhs, Variant::Bool(_)) {
                let a = lhs.to_bool()?;
                let b = rhs.to_bool()?;
                let r = match op {
                    BinOp::And => a && b,
                    BinOp::Or => a || b,
                    BinOp::Xor => a ^ b,
                    BinOp::Eqv => a == b,
                    BinOp::Imp => !a || b,
                    _ => unreachable!(),
                };
                Ok(Variant::Bool(r))
            } else {
                // Bitwise on Long in VB6!
                let a = lhs.to_long()?;
                let b = rhs.to_long()?;
                let r = match op {
                    BinOp::And => a & b,
                    BinOp::Or => a | b,
                    BinOp::Xor => a ^ b,
                    BinOp::Eqv => !(a ^ b),
                    BinOp::Imp => (!a) | b,
                    _ => unreachable!(),
                };
                Ok(Variant::Long(r))
            }
        }
        BinOp::Concat | BinOp::Is | BinOp::Like => unreachable!(),
    }
}

fn object_ptr_eq(a: &ObjectRef, b: &ObjectRef) -> bool {
    match (a, b) {
        (ObjectRef::Form(fa), ObjectRef::Form(fb)) => fa.eq_ignore_ascii_case(fb),
        (ObjectRef::Module(ma), ObjectRef::Module(mb)) => ma.eq_ignore_ascii_case(mb),
        (
            ObjectRef::Control {
                form_name: fa,
                control_name: ca,
                index: ia,
            },
            ObjectRef::Control {
                form_name: fb,
                control_name: cb,
                index: ib,
            },
        ) => fa.eq_ignore_ascii_case(fb) && ca.eq_ignore_ascii_case(cb) && ia == ib,
        (ObjectRef::Class(ca), ObjectRef::Class(cb)) => Rc::ptr_eq(ca, cb),
        (ObjectRef::Collection(ca), ObjectRef::Collection(cb)) => Rc::ptr_eq(ca, cb),
        (ObjectRef::WolfComponent(ca), ObjectRef::WolfComponent(cb)) => Rc::ptr_eq(ca, cb),
        (
            ObjectRef::ControlSubCollection {
                form_name: fa,
                control_id: ca,
                kind: ka,
            },
            ObjectRef::ControlSubCollection {
                form_name: fb,
                control_id: cb,
                kind: kb,
            },
        ) => fa.eq_ignore_ascii_case(fb) && ca == cb && ka == kb,
        (
            ObjectRef::ControlSubItem {
                form_name: fa,
                control_id: ca,
                kind: ka,
                item_idx: ia,
            },
            ObjectRef::ControlSubItem {
                form_name: fb,
                control_id: cb,
                kind: kb,
                item_idx: ib,
            },
        ) => fa.eq_ignore_ascii_case(fb) && ca == cb && ka == kb && ia == ib,
        (ObjectRef::ErrObj, ObjectRef::ErrObj)
        | (ObjectRef::DebugObj, ObjectRef::DebugObj)
        | (ObjectRef::AppObj, ObjectRef::AppObj)
        | (ObjectRef::ScreenObj, ObjectRef::ScreenObj)
        | (ObjectRef::ClipboardObj, ObjectRef::ClipboardObj)
        | (ObjectRef::ConsoleObj, ObjectRef::ConsoleObj) => true,
        _ => false,
    }
}

fn is_integral_variant(v: &Variant) -> bool {
    matches!(
        v,
        Variant::Empty | Variant::Bool(_) | Variant::Byte(_) | Variant::Integer(_) | Variant::Long(_)
    )
}

fn numeric_add(lhs: Variant, rhs: Variant) -> Result<Variant, RuntimeError> {
    if is_integral_variant(&lhs) && is_integral_variant(&rhs) {
        let sum = lhs.to_i64()? + rhs.to_i64()?;
        if sum >= i32::MIN as i64 && sum <= i32::MAX as i64 {
            return Ok(Variant::Long(sum as i32));
        }
        return Ok(Variant::Double(sum as f64));
    }
    Ok(Variant::Double(lhs.to_double()? + rhs.to_double()?))
}

fn numeric_sub(lhs: Variant, rhs: Variant) -> Result<Variant, RuntimeError> {
    if is_integral_variant(&lhs) && is_integral_variant(&rhs) {
        let diff = lhs.to_i64()? - rhs.to_i64()?;
        if diff >= i32::MIN as i64 && diff <= i32::MAX as i64 {
            return Ok(Variant::Long(diff as i32));
        }
        return Ok(Variant::Double(diff as f64));
    }
    Ok(Variant::Double(lhs.to_double()? - rhs.to_double()?))
}

fn numeric_mul(lhs: Variant, rhs: Variant) -> Result<Variant, RuntimeError> {
    if is_integral_variant(&lhs) && is_integral_variant(&rhs) {
        let prod = lhs.to_i64()? * rhs.to_i64()?;
        if prod >= i32::MIN as i64 && prod <= i32::MAX as i64 {
            return Ok(Variant::Long(prod as i32));
        }
        return Ok(Variant::Double(prod as f64));
    }
    Ok(Variant::Double(lhs.to_double()? * rhs.to_double()?))
}

pub fn compare_variants(
    lhs: &Variant,
    rhs: &Variant,
    cmp_mode: CompareMode,
) -> Result<std::cmp::Ordering, RuntimeError> {
    match (lhs, rhs) {
        (Variant::String(a), Variant::String(b)) => {
            if cmp_mode == CompareMode::Text {
                Ok(a.to_lowercase().cmp(&b.to_lowercase()))
            } else {
                Ok(a.cmp(b))
            }
        }
        (Variant::Empty, Variant::String(b)) => Ok("".cmp(b.as_str())),
        (Variant::String(a), Variant::Empty) => Ok(a.as_str().cmp("")),
        _ => {
            let a = lhs.to_double()?;
            let b = rhs.to_double()?;
            a.partial_cmp(&b)
                .ok_or_else(|| RuntimeError::type_mismatch("Cannot compare NaN values"))
        }
    }
}

/// VB6 `Like` operator supporting `*`, `?`, `#`, `[abc]`, `[a-z]`, `[!abc]`.
pub fn vb_like(text: &str, pattern: &str, mode: CompareMode) -> bool {
    let t: Vec<char> = if mode == CompareMode::Text {
        text.to_lowercase().chars().collect()
    } else {
        text.chars().collect()
    };
    let p: Vec<char> = if mode == CompareMode::Text {
        pattern.to_lowercase().chars().collect()
    } else {
        pattern.chars().collect()
    };
    like_match(&t, &p)
}

fn like_match(t: &[char], p: &[char]) -> bool {
    if p.is_empty() {
        return t.is_empty();
    }
    match p[0] {
        '*' => {
            for i in 0..=t.len() {
                if like_match(&t[i..], &p[1..]) {
                    return true;
                }
            }
            false
        }
        '?' => !t.is_empty() && like_match(&t[1..], &p[1..]),
        '#' => !t.is_empty() && t[0].is_ascii_digit() && like_match(&t[1..], &p[1..]),
        '[' => {
            if t.is_empty() {
                return false;
            }
            if let Some(close) = p[1..].iter().position(|&c| c == ']') {
                let spec = &p[1..1 + close];
                let matched = match_char_class(t[0], spec);
                matched && like_match(&t[1..], &p[2 + close..])
            } else {
                t[0] == '[' && like_match(&t[1..], &p[1..])
            }
        }
        c => !t.is_empty() && t[0] == c && like_match(&t[1..], &p[1..]),
    }
}

fn match_char_class(ch: char, spec: &[char]) -> bool {
    if spec.is_empty() {
        return false;
    }
    let (negated, items) = if spec[0] == '!' {
        (true, &spec[1..])
    } else {
        (false, spec)
    };
    let mut hit = false;
    let mut i = 0;
    while i < items.len() {
        if i + 2 < items.len() && items[i + 1] == '-' {
            if ch >= items[i] && ch <= items[i + 2] {
                hit = true;
                break;
            }
            i += 3;
        } else {
            if ch == items[i] {
                hit = true;
                break;
            }
            i += 1;
        }
    }
    if negated { !hit } else { hit }
}
