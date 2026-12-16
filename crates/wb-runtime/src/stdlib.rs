use crate::error::RuntimeError;
use crate::value::{
    ArrayBounds, Variant, VbArray, banker_round, format_float,
    naive_datetime_to_ole, ole_to_naive_datetime, parse_vb_date, shared,
};
use chrono::{Datelike, Local, NaiveDate, NaiveTime, Timelike};
use std::path::Path;
use wb_compiler::VarTypeSpec;

pub trait StdlibRuntimeContext {
    fn msg_box(&mut self, prompt: &str, buttons: i64, title: &str) -> i64;
    fn input_box(&mut self, prompt: &str, title: &str, default: &str) -> String;
    fn do_events(&mut self);
    fn beep(&mut self);
    fn free_file(&self) -> i64;
    fn file_eof(&self, file_num: i64) -> Result<bool, RuntimeError>;
    fn file_lof(&self, file_num: i64) -> Result<i64, RuntimeError>;
    fn next_rnd(&mut self, seed_arg: Option<f64>) -> f64;
    fn randomize(&mut self, seed: Option<f64>);
    fn last_dir_query(&mut self, pattern: Option<&str>, attrs: i64) -> String;
    fn command_line(&self) -> String;
}

pub fn call_builtin(
    name: &str,
    args: &[Variant],
    ctx: &mut dyn StdlibRuntimeContext,
) -> Result<Option<Variant>, RuntimeError> {
    let low = name.to_ascii_lowercase();
    let res = match low.as_str() {
        // String functions
        "len" | "lenb" => {
            let a = req_arg(args, 0, "Len")?;
            match a {
                Variant::Null => Variant::Null,
                Variant::String(s) => Variant::Long(s.chars().count() as i32),
                other => Variant::Long(other.to_vb_string().chars().count() as i32),
            }
        }
        "left" | "left$" => {
            let s = req_arg(args, 0, "Left")?.to_vb_string();
            let n = req_arg(args, 1, "Left")?.to_long()?.max(0) as usize;
            Variant::String(s.chars().take(n).collect())
        }
        "right" | "right$" => {
            let s = req_arg(args, 0, "Right")?.to_vb_string();
            let n = req_arg(args, 1, "Right")?.to_long()?.max(0) as usize;
            let chars: Vec<char> = s.chars().collect();
            let start = chars.len().saturating_sub(n);
            Variant::String(chars[start..].iter().collect())
        }
        "mid" | "mid$" => {
            let s = req_arg(args, 0, "Mid")?.to_vb_string();
            let start_1 = req_arg(args, 1, "Mid")?.to_long()?;
            if start_1 < 1 {
                return Err(RuntimeError::invalid_proc_call("Mid start must be >= 1"));
            }
            let chars: Vec<char> = s.chars().collect();
            let start = (start_1 - 1) as usize;
            if start >= chars.len() {
                Variant::String(String::new())
            } else if let Some(len_arg) = opt_arg(args, 2) {
                let len = len_arg.to_long()?.max(0) as usize;
                Variant::String(chars[start..].iter().take(len).collect())
            } else {
                Variant::String(chars[start..].iter().collect())
            }
        }
        "instr" => vb_instr(args)?,
        "instrrev" => vb_instrrev(args)?,
        "replace" => vb_replace(args)?,
        "split" => vb_split(args)?,
        "join" => vb_join(args)?,
        "trim" | "trim$" => Variant::String(req_arg(args, 0, "Trim")?.to_vb_string().trim().to_string()),
        "ltrim" | "ltrim$" => {
            Variant::String(req_arg(args, 0, "LTrim")?.to_vb_string().trim_start().to_string())
        }
        "rtrim" | "rtrim$" => {
            Variant::String(req_arg(args, 0, "RTrim")?.to_vb_string().trim_end().to_string())
        }
        "ucase" | "ucase$" => Variant::String(req_arg(args, 0, "UCase")?.to_vb_string().to_uppercase()),
        "lcase" | "lcase$" => Variant::String(req_arg(args, 0, "LCase")?.to_vb_string().to_lowercase()),
        "space" | "space$" => {
            let n = req_arg(args, 0, "Space")?.to_long()?.max(0) as usize;
            Variant::String(" ".repeat(n))
        }
        "string" | "string$" => {
            let n = req_arg(args, 0, "String")?.to_long()?.max(0) as usize;
            let ch_arg = req_arg(args, 1, "String")?;
            let ch = match ch_arg {
                Variant::String(s) => s.chars().next().unwrap_or('\0'),
                other => char::from_u32(other.to_long()? as u32 & 0xFF).unwrap_or('\0'),
            };
            Variant::String(std::iter::repeat_n(ch, n).collect())
        }
        "strreverse" => {
            let s = req_arg(args, 0, "StrReverse")?.to_vb_string();
            Variant::String(s.chars().rev().collect())
        }
        "strcomp" => {
            let a = req_arg(args, 0, "StrComp")?.to_vb_string();
            let b = req_arg(args, 1, "StrComp")?.to_vb_string();
            let mode = opt_arg(args, 2).and_then(|v| v.to_long().ok()).unwrap_or(0);
            let ord = if mode == 1 {
                a.to_lowercase().cmp(&b.to_lowercase())
            } else {
                a.cmp(&b)
            };
            Variant::Integer(match ord {
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            })
        }
        "asc" => {
            let s = req_arg(args, 0, "Asc")?.to_vb_string();
            let ch = s
                .chars()
                .next()
                .ok_or_else(|| RuntimeError::invalid_proc_call("Asc: empty string"))?;
            Variant::Integer(ch as i16)
        }
        "chr" | "chr$" => {
            let code = req_arg(args, 0, "Chr")?.to_long()?;
            let ch = char::from_u32(code as u32)
                .ok_or_else(|| RuntimeError::invalid_proc_call("Invalid character code"))?;
            Variant::String(ch.to_string())
        }
        "val" => {
            let s = req_arg(args, 0, "Val")?.to_vb_string();
            Variant::Double(vb_val(&s))
        }
        "str" | "str$" => {
            let n = req_arg(args, 0, "Str")?.to_double()?;
            if n >= 0.0 {
                Variant::String(format!(" {}", format_float(n)))
            } else {
                Variant::String(format_float(n))
            }
        }
        "hex" | "hex$" => {
            let n = req_arg(args, 0, "Hex")?.to_long()?;
            Variant::String(format!("{:X}", n))
        }
        "oct" | "oct$" => {
            let n = req_arg(args, 0, "Oct")?.to_long()?;
            Variant::String(format!("{:o}", n))
        }
        "format" | "format$" => {
            let val = req_arg(args, 0, "Format")?;
            let fmt = opt_arg(args, 1).map(Variant::to_vb_string).unwrap_or_default();
            Variant::String(vb_format(val, &fmt))
        }
        "formatnumber" => {
            let v = req_arg(args, 0, "FormatNumber")?.to_double()?;
            let digits = opt_arg(args, 1).and_then(|x| x.to_long().ok()).unwrap_or(2).max(0) as usize;
            Variant::String(format!("{:.1$}", v, digits))
        }
        "formatcurrency" => {
            let v = req_arg(args, 0, "FormatCurrency")?.to_double()?;
            let digits = opt_arg(args, 1).and_then(|x| x.to_long().ok()).unwrap_or(2).max(0) as usize;
            Variant::String(format!("${:.1$}", v, digits))
        }
        "formatpercent" => {
            let v = req_arg(args, 0, "FormatPercent")?.to_double()? * 100.0;
            let digits = opt_arg(args, 1).and_then(|x| x.to_long().ok()).unwrap_or(2).max(0) as usize;
            Variant::String(format!("{:.1$}%", v, digits))
        }

        // Math
        "abs" => {
            let a = req_arg(args, 0, "Abs")?;
            match a {
                Variant::Integer(n) => Variant::Integer(n.wrapping_abs()),
                Variant::Long(n) => Variant::Long(n.wrapping_abs()),
                _ => Variant::Double(a.to_double()?.abs()),
            }
        }
        "int" => Variant::Double(req_arg(args, 0, "Int")?.to_double()?.floor()),
        "fix" => Variant::Double(req_arg(args, 0, "Fix")?.to_double()?.trunc()),
        "sgn" => {
            let f = req_arg(args, 0, "Sgn")?.to_double()?;
            Variant::Integer(if f > 0.0 { 1 } else if f < 0.0 { -1 } else { 0 })
        }
        "sqr" => {
            let f = req_arg(args, 0, "Sqr")?.to_double()?;
            if f < 0.0 {
                return Err(RuntimeError::invalid_proc_call("Sqr of negative number"));
            }
            Variant::Double(f.sqrt())
        }
        "sin" => Variant::Double(req_arg(args, 0, "Sin")?.to_double()?.sin()),
        "cos" => Variant::Double(req_arg(args, 0, "Cos")?.to_double()?.cos()),
        "tan" => Variant::Double(req_arg(args, 0, "Tan")?.to_double()?.tan()),
        "atn" => Variant::Double(req_arg(args, 0, "Atn")?.to_double()?.atan()),
        "exp" => Variant::Double(req_arg(args, 0, "Exp")?.to_double()?.exp()),
        "log" => {
            let f = req_arg(args, 0, "Log")?.to_double()?;
            if f <= 0.0 {
                return Err(RuntimeError::invalid_proc_call("Log of non-positive number"));
            }
            Variant::Double(f.ln())
        }
        "round" => {
            let f = req_arg(args, 0, "Round")?.to_double()?;
            let digits = opt_arg(args, 1).and_then(|x| x.to_long().ok()).unwrap_or(0).max(0) as u32;
            let scale = 10f64.powi(digits as i32);
            Variant::Double(banker_round(f * scale) / scale)
        }
        "rnd" => {
            let seed = opt_arg(args, 0).and_then(|v| v.to_double().ok());
            Variant::Single(ctx.next_rnd(seed) as f32)
        }
        "randomize" => {
            let seed = opt_arg(args, 0).and_then(|v| v.to_double().ok());
            ctx.randomize(seed);
            Variant::Empty
        }

        // Conversions
        "cbool" => Variant::Bool(req_arg(args, 0, "CBool")?.to_bool()?),
        "cbyte" => {
            let n = req_arg(args, 0, "CByte")?.to_long()?;
            if !(0..=255).contains(&n) {
                return Err(RuntimeError::overflow());
            }
            Variant::Byte(n as u8)
        }
        "cint" => Variant::Integer(req_arg(args, 0, "CInt")?.to_integer()?),
        "clng" => Variant::Long(req_arg(args, 0, "CLng")?.to_long()?),
        "csng" => Variant::Single(req_arg(args, 0, "CSng")?.to_double()? as f32),
        "cdbl" => Variant::Double(req_arg(args, 0, "CDbl")?.to_double()?),
        "ccur" => {
            let f = req_arg(args, 0, "CCur")?.to_double()?;
            Variant::Currency((f * 10_000.0).round() as i64)
        }
        "cstr" => Variant::String(req_arg(args, 0, "CStr")?.to_vb_string()),
        "cdate" => match req_arg(args, 0, "CDate")? {
            Variant::Date(d) => Variant::Date(*d),
            Variant::String(s) => Variant::Date(parse_vb_date(s)?),
            other => Variant::Date(other.to_double()?),
        },
        "cvar" => req_arg(args, 0, "CVar")?.clone(),

        // Inspection
        "isnumeric" => Variant::Bool(req_arg(args, 0, "IsNumeric")?.is_numeric()),
        "isdate" => {
            let a = req_arg(args, 0, "IsDate")?;
            let ok = match a {
                Variant::Date(_) => true,
                Variant::String(s) => parse_vb_date(s).is_ok(),
                _ => false,
            };
            Variant::Bool(ok)
        }
        "isempty" => Variant::Bool(matches!(req_arg(args, 0, "IsEmpty")?, Variant::Empty)),
        "isnull" => Variant::Bool(matches!(req_arg(args, 0, "IsNull")?, Variant::Null)),
        "ismissing" => Variant::Bool(matches!(req_arg(args, 0, "IsMissing")?, Variant::Missing)),
        "isarray" => Variant::Bool(matches!(req_arg(args, 0, "IsArray")?, Variant::Array(_))),
        "isobject" => Variant::Bool(matches!(req_arg(args, 0, "IsObject")?, Variant::Object(_))),
        "vartype" => Variant::Integer(req_arg(args, 0, "VarType")?.var_type_code() as i16),
        "typename" => Variant::String(req_arg(args, 0, "TypeName")?.type_name().to_string()),

        // Control / Array helpers
        "iif" => {
            let cond = req_arg(args, 0, "IIf")?.to_bool()?;
            if cond {
                req_arg(args, 1, "IIf")?.clone()
            } else {
                req_arg(args, 2, "IIf")?.clone()
            }
        }
        "choose" => {
            let idx = req_arg(args, 0, "Choose")?.to_long()?;
            if idx >= 1 && (idx as usize) < args.len() {
                args[idx as usize].clone()
            } else {
                Variant::Null
            }
        }
        "switch" => {
            let mut res = Variant::Null;
            let mut i = 0;
            while i + 1 < args.len() {
                if args[i].to_bool()? {
                    res = args[i + 1].clone();
                    break;
                }
                i += 2;
            }
            res
        }
        "array" => {
            let upper = (args.len() as i64) - 1;
            let arr = VbArray {
                bounds: vec![ArrayBounds { lower: 0, upper }],
                data: args.to_vec(),
                elem_type: VarTypeSpec::Variant,
            };
            Variant::Array(shared(arr))
        }
        "lbound" => {
            let Variant::Array(arr) = req_arg(args, 0, "LBound")? else {
                return Err(RuntimeError::type_mismatch("LBound requires an array"));
            };
            let dim = opt_arg(args, 1).and_then(|v| v.to_long().ok()).unwrap_or(1) as usize;
            let a = arr.borrow();
            let b = a
                .bounds
                .get(dim.saturating_sub(1))
                .ok_or_else(RuntimeError::subscript_out_of_range)?;
            Variant::Long(b.lower as i32)
        }
        "ubound" => {
            let Variant::Array(arr) = req_arg(args, 0, "UBound")? else {
                return Err(RuntimeError::type_mismatch("UBound requires an array"));
            };
            let dim = opt_arg(args, 1).and_then(|v| v.to_long().ok()).unwrap_or(1) as usize;
            let a = arr.borrow();
            let b = a
                .bounds
                .get(dim.saturating_sub(1))
                .ok_or_else(RuntimeError::subscript_out_of_range)?;
            Variant::Long(b.upper as i32)
        }

        // Color
        "rgb" => {
            let r = req_arg(args, 0, "RGB")?.to_long()?.clamp(0, 255);
            let g = req_arg(args, 1, "RGB")?.to_long()?.clamp(0, 255);
            let b = req_arg(args, 2, "RGB")?.to_long()?.clamp(0, 255);
            Variant::Long(r | (g << 8) | (b << 16))
        }
        "qbcolor" => {
            let idx = req_arg(args, 0, "QBColor")?.to_long()?;
            const QBCOLORS: [i32; 16] = [
                0x000000, 0x800000, 0x008000, 0x808000, 0x000080, 0x800080, 0x008080, 0xC0C0C0,
                0x808080, 0xFF0000, 0x00FF00, 0xFFFF00, 0x0000FF, 0xFF00FF, 0x00FFFF, 0xFFFFFF,
            ];
            let c = *QBCOLORS
                .get(idx as usize)
                .ok_or_else(|| RuntimeError::invalid_proc_call("QBColor must be 0..15"))?;
            Variant::Long(c)
        }

        // Date / Time
        "now" => Variant::Date(naive_datetime_to_ole(Local::now().naive_local())),
        "date" | "date$" => {
            let today = Local::now().naive_local().date();
            if low == "date$" {
                Variant::String(today.format("%m-%d-%Y").to_string())
            } else {
                Variant::Date(naive_datetime_to_ole(today.and_hms_opt(0, 0, 0).unwrap()))
            }
        }
        "time" | "time$" => {
            let t = Local::now().naive_local().time();
            if low == "time$" {
                Variant::String(t.format("%H:%M:%S").to_string())
            } else {
                Variant::Date(t.num_seconds_from_midnight() as f64 / 86_400.0)
            }
        }
        "timer" => {
            let t = Local::now().naive_local().time();
            let secs = t.num_seconds_from_midnight() as f64
                + (t.nanosecond() as f64 / 1_000_000_000.0);
            Variant::Single(secs as f32)
        }
        "year" => {
            let dt = ole_to_naive_datetime(arg_to_ole_date(req_arg(args, 0, "Year")?)?);
            Variant::Integer(dt.year() as i16)
        }
        "month" => {
            let dt = ole_to_naive_datetime(arg_to_ole_date(req_arg(args, 0, "Month")?)?);
            Variant::Integer(dt.month() as i16)
        }
        "day" => {
            let dt = ole_to_naive_datetime(arg_to_ole_date(req_arg(args, 0, "Day")?)?);
            Variant::Integer(dt.day() as i16)
        }
        "hour" => {
            let dt = ole_to_naive_datetime(arg_to_ole_date(req_arg(args, 0, "Hour")?)?);
            Variant::Integer(dt.hour() as i16)
        }
        "minute" => {
            let dt = ole_to_naive_datetime(arg_to_ole_date(req_arg(args, 0, "Minute")?)?);
            Variant::Integer(dt.minute() as i16)
        }
        "second" => {
            let dt = ole_to_naive_datetime(arg_to_ole_date(req_arg(args, 0, "Second")?)?);
            Variant::Integer(dt.second() as i16)
        }
        "weekday" => {
            let dt = ole_to_naive_datetime(arg_to_ole_date(req_arg(args, 0, "Weekday")?)?);
            Variant::Integer((dt.weekday().num_days_from_sunday() + 1) as i16)
        }
        "dateserial" => {
            let y = req_arg(args, 0, "DateSerial")?.to_long()?;
            let m = req_arg(args, 1, "DateSerial")?.to_long()?;
            let d = req_arg(args, 2, "DateSerial")?.to_long()?;
            let year = if (0..100).contains(&y) { 1900 + y } else { y };
            let base = NaiveDate::from_ymd_opt(year, 1, 1)
                .ok_or_else(|| RuntimeError::invalid_proc_call("Invalid year in DateSerial"))?;
            let date = base
                .checked_add_months(chrono::Months::new((m - 1).max(0) as u32))
                .unwrap_or(base)
                + chrono::Duration::days((d - 1) as i64);
            Variant::Date(naive_datetime_to_ole(date.and_hms_opt(0, 0, 0).unwrap()))
        }
        "timeserial" => {
            let h = req_arg(args, 0, "TimeSerial")?.to_long()?;
            let m = req_arg(args, 1, "TimeSerial")?.to_long()?;
            let s = req_arg(args, 2, "TimeSerial")?.to_long()?;
            let total = (h * 3600 + m * 60 + s).rem_euclid(86400) as u32;
            let tm = NaiveTime::from_num_seconds_from_midnight_opt(total, 0).unwrap_or_default();
            Variant::Date(tm.num_seconds_from_midnight() as f64 / 86_400.0)
        }
        "datevalue" => {
            let s = req_arg(args, 0, "DateValue")?.to_vb_string();
            Variant::Date(parse_vb_date(&s)?.trunc())
        }
        "timevalue" => {
            let s = req_arg(args, 0, "TimeValue")?.to_vb_string();
            Variant::Date(parse_vb_date(&s)?.fract())
        }
        "dateadd" => vb_date_add(args)?,
        "datediff" => vb_date_diff(args)?,

        // System / Files
        "curdir" | "curdir$" => Variant::String(
            std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
        ),
        "command" | "command$" => Variant::String(ctx.command_line()),
        "environ" | "environ$" => {
            let a = req_arg(args, 0, "Environ")?;
            let val = match a {
                Variant::String(name) => std::env::var(name).unwrap_or_default(),
                other => {
                    let idx = other.to_long()?.max(1) as usize - 1;
                    std::env::vars()
                        .nth(idx)
                        .map(|(k, v)| format!("{k}={v}"))
                        .unwrap_or_default()
                }
            };
            Variant::String(val)
        }
        "dir" | "dir$" => {
            let pat = opt_arg(args, 0).map(Variant::to_vb_string);
            let attrs = opt_arg(args, 1).and_then(|v| v.to_long().ok()).unwrap_or(0) as i64;
            Variant::String(ctx.last_dir_query(pat.as_deref(), attrs))
        }
        "filelen" => {
            let p = req_arg(args, 0, "FileLen")?.to_vb_string();
            let meta = std::fs::metadata(&p).map_err(|_| RuntimeError::file_not_found(&p))?;
            Variant::Long(meta.len() as i32)
        }
        "mkdir" => {
            let p = req_arg(args, 0, "MkDir")?.to_vb_string();
            std::fs::create_dir_all(&p)
                .map_err(|e| RuntimeError::new(75, format!("MkDir failed: {e}")))?;
            Variant::Empty
        }
        "rmdir" => {
            let p = req_arg(args, 0, "RmDir")?.to_vb_string();
            std::fs::remove_dir(&p)
                .map_err(|e| RuntimeError::new(75, format!("RmDir failed: {e}")))?;
            Variant::Empty
        }
        "kill" => {
            let p = req_arg(args, 0, "Kill")?.to_vb_string();
            std::fs::remove_file(Path::new(&p)).map_err(|_| RuntimeError::file_not_found(&p))?;
            Variant::Empty
        }
        "freefile" => Variant::Integer(ctx.free_file() as i16),
        "eof" => {
            let n = req_arg(args, 0, "EOF")?.to_long()? as i64;
            Variant::Bool(ctx.file_eof(n)?)
        }
        "lof" => {
            let n = req_arg(args, 0, "LOF")?.to_long()? as i64;
            Variant::Long(ctx.file_lof(n)? as i32)
        }

        // Interaction
        "msgbox" => {
            let prompt = req_arg(args, 0, "MsgBox")?.to_vb_string();
            let buttons = opt_arg(args, 1).and_then(|v| v.to_long().ok()).unwrap_or(0) as i64;
            let title = opt_arg(args, 2)
                .map(Variant::to_vb_string)
                .unwrap_or_else(|| "Wolf Basic".to_string());
            Variant::Integer(ctx.msg_box(&prompt, buttons, &title) as i16)
        }
        "inputbox" => {
            let prompt = req_arg(args, 0, "InputBox")?.to_vb_string();
            let title = opt_arg(args, 1)
                .map(Variant::to_vb_string)
                .unwrap_or_else(|| "Wolf Basic".to_string());
            let def = opt_arg(args, 2).map(Variant::to_vb_string).unwrap_or_default();
            Variant::String(ctx.input_box(&prompt, &title, &def))
        }
        "doevents" => {
            ctx.do_events();
            Variant::Integer(0)
        }
        "beep" => {
            ctx.beep();
            Variant::Empty
        }

        _ => return Ok(None),
    };
    Ok(Some(res))
}

fn req_arg<'a>(args: &'a [Variant], idx: usize, fn_name: &str) -> Result<&'a Variant, RuntimeError> {
    args.get(idx)
        .filter(|v| !matches!(v, Variant::Missing))
        .ok_or_else(|| {
            RuntimeError::invalid_proc_call(format!("{fn_name}: missing argument {}", idx + 1))
        })
}

fn opt_arg(args: &[Variant], idx: usize) -> Option<&Variant> {
    args.get(idx).filter(|v| !matches!(v, Variant::Missing))
}

fn arg_to_ole_date(v: &Variant) -> Result<f64, RuntimeError> {
    match v {
        Variant::Date(d) => Ok(*d),
        Variant::String(s) => parse_vb_date(s),
        other => other.to_double(),
    }
}

fn vb_instr(args: &[Variant]) -> Result<Variant, RuntimeError> {
    // InStr([start, ]string1, string2[, compare])
    let (start_1, s1, s2, compare) = if args.len() >= 2 && args[0].is_numeric() && !matches!(args[0], Variant::String(_)) {
        let st = args[0].to_long()?;
        let s1 = req_arg(args, 1, "InStr")?.to_vb_string();
        let s2 = req_arg(args, 2, "InStr")?.to_vb_string();
        let cmp = opt_arg(args, 3).and_then(|v| v.to_long().ok()).unwrap_or(0);
        (st, s1, s2, cmp)
    } else {
        let s1 = req_arg(args, 0, "InStr")?.to_vb_string();
        let s2 = req_arg(args, 1, "InStr")?.to_vb_string();
        let cmp = opt_arg(args, 2).and_then(|v| v.to_long().ok()).unwrap_or(0);
        (1, s1, s2, cmp)
    };
    if start_1 < 1 {
        return Err(RuntimeError::invalid_proc_call("InStr start must be >= 1"));
    }
    if s2.is_empty() {
        return Ok(Variant::Long(start_1));
    }
    let hay: Vec<char> = if compare == 1 {
        s1.to_lowercase().chars().collect()
    } else {
        s1.chars().collect()
    };
    let needle: Vec<char> = if compare == 1 {
        s2.to_lowercase().chars().collect()
    } else {
        s2.chars().collect()
    };
    let start_idx = (start_1 - 1) as usize;
    if start_idx + needle.len() > hay.len() {
        return Ok(Variant::Long(0));
    }
    for i in start_idx..=hay.len() - needle.len() {
        if hay[i..i + needle.len()] == needle[..] {
            return Ok(Variant::Long((i + 1) as i32));
        }
    }
    Ok(Variant::Long(0))
}

fn vb_instrrev(args: &[Variant]) -> Result<Variant, RuntimeError> {
    let s1 = req_arg(args, 0, "InStrRev")?.to_vb_string();
    let s2 = req_arg(args, 1, "InStrRev")?.to_vb_string();
    let start = opt_arg(args, 2).and_then(|v| v.to_long().ok()).unwrap_or(-1);
    let cmp = opt_arg(args, 3).and_then(|v| v.to_long().ok()).unwrap_or(0);
    let hay: Vec<char> = if cmp == 1 {
        s1.to_lowercase().chars().collect()
    } else {
        s1.chars().collect()
    };
    let needle: Vec<char> = if cmp == 1 {
        s2.to_lowercase().chars().collect()
    } else {
        s2.chars().collect()
    };
    if needle.is_empty() {
        return Ok(Variant::Long(if start == -1 { hay.len() as i32 } else { start }));
    }
    let max_end = if start <= 0 {
        hay.len()
    } else {
        (start as usize).min(hay.len())
    };
    if max_end < needle.len() {
        return Ok(Variant::Long(0));
    }
    for i in (0..=max_end - needle.len()).rev() {
        if hay[i..i + needle.len()] == needle[..] {
            return Ok(Variant::Long((i + 1) as i32));
        }
    }
    Ok(Variant::Long(0))
}

fn vb_replace(args: &[Variant]) -> Result<Variant, RuntimeError> {
    let expr = req_arg(args, 0, "Replace")?.to_vb_string();
    let find = req_arg(args, 1, "Replace")?.to_vb_string();
    let repl = req_arg(args, 2, "Replace")?.to_vb_string();
    let start = opt_arg(args, 3).and_then(|v| v.to_long().ok()).unwrap_or(1).max(1) as usize;
    let count = opt_arg(args, 4).and_then(|v| v.to_long().ok()).unwrap_or(-1);
    let chars: Vec<char> = expr.chars().collect();
    if start > chars.len() || find.is_empty() {
        return Ok(Variant::String(expr));
    }
    let tail: String = chars[start - 1..].iter().collect();
    let replaced = if count < 0 {
        tail.replace(&find, &repl)
    } else {
        tail.replacen(&find, &repl, count as usize)
    };
    Ok(Variant::String(replaced))
}

fn vb_split(args: &[Variant]) -> Result<Variant, RuntimeError> {
    let expr = req_arg(args, 0, "Split")?.to_vb_string();
    let delim = opt_arg(args, 1)
        .map(Variant::to_vb_string)
        .unwrap_or_else(|| " ".to_string());
    let limit = opt_arg(args, 2).and_then(|v| v.to_long().ok()).unwrap_or(-1);
    let parts: Vec<Variant> = if expr.is_empty() {
        Vec::new()
    } else if delim.is_empty() {
        vec![Variant::String(expr)]
    } else if limit > 0 {
        expr.splitn(limit as usize, &delim)
            .map(|s| Variant::String(s.to_string()))
            .collect()
    } else {
        expr.split(&delim)
            .map(|s| Variant::String(s.to_string()))
            .collect()
    };
    let upper = (parts.len() as i64) - 1;
    let arr = VbArray {
        bounds: vec![ArrayBounds { lower: 0, upper }],
        data: parts,
        elem_type: VarTypeSpec::String(None),
    };
    Ok(Variant::Array(shared(arr)))
}

fn vb_join(args: &[Variant]) -> Result<Variant, RuntimeError> {
    let Variant::Array(arr) = req_arg(args, 0, "Join")? else {
        return Err(RuntimeError::type_mismatch("Join requires an array"));
    };
    let delim = opt_arg(args, 1)
        .map(Variant::to_vb_string)
        .unwrap_or_else(|| " ".to_string());
    let parts: Vec<String> = arr.borrow().data.iter().map(Variant::to_vb_string).collect();
    Ok(Variant::String(parts.join(&delim)))
}

pub fn vb_val(s: &str) -> f64 {
    let trimmed: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if let Some(hex) = trimmed.strip_prefix("&H").or_else(|| trimmed.strip_prefix("&h")) {
        let digits: String = hex.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        return i64::from_str_radix(&digits, 16).unwrap_or(0) as f64;
    }
    let mut num = String::new();
    let mut seen_dot = false;
    for (i, c) in trimmed.chars().enumerate() {
        if ((c == '+' || c == '-') && i == 0) || c.is_ascii_digit() {
            num.push(c);
        } else if c == '.' && !seen_dot {
            seen_dot = true;
            num.push(c);
        } else {
            break;
        }
    }
    num.parse::<f64>().unwrap_or(0.0)
}

fn vb_format(val: &Variant, fmt: &str) -> String {
    if fmt.is_empty() {
        return val.to_vb_string();
    }
    let low = fmt.to_ascii_lowercase();
    if let Variant::Date(serial) = val {
        let dt = ole_to_naive_datetime(*serial);
        return match low.as_str() {
            "short date" => dt.format("%Y-%m-%d").to_string(),
            "long date" => dt.format("%A, %B %d, %Y").to_string(),
            "short time" => dt.format("%H:%M").to_string(),
            "long time" => dt.format("%H:%M:%S").to_string(),
            _ => {
                let mut out = fmt.to_string();
                out = out.replace("yyyy", &format!("{:04}", dt.year()));
                out = out.replace("yy", &format!("{:02}", dt.year() % 100));
                out = out.replace("mm", &format!("{:02}", dt.month()));
                out = out.replace("dd", &format!("{:02}", dt.day()));
                out = out.replace("hh", &format!("{:02}", dt.hour()));
                out = out.replace("nn", &format!("{:02}", dt.minute()));
                out = out.replace("ss", &format!("{:02}", dt.second()));
                out
            }
        };
    }

    if let Ok(n) = val.to_double() {
        match low.as_str() {
            "standard" => return format_with_commas(n, 2),
            "currency" => return format!("${}", format_with_commas(n, 2)),
            "percent" => return format!("{:.2}%", n * 100.0),
            "fixed" => return format!("{n:.2}"),
            "yes/no" => return if n != 0.0 { "Yes" } else { "No" }.to_string(),
            "true/false" => return if n != 0.0 { "True" } else { "False" }.to_string(),
            _ => {}
        }
        if fmt.contains('0') || fmt.contains('#') {
            let decimals = fmt
                .split('.')
                .nth(1)
                .map(|d| d.chars().filter(|&c| c == '0' || c == '#').count())
                .unwrap_or(0);
            let has_comma = fmt.contains(',');
            let s = if has_comma {
                format_with_commas(n, decimals)
            } else {
                format!("{n:.decimals$}")
            };
            if fmt.contains('%') {
                return format!("{:.*}%", decimals, n * 100.0);
            }
            return s;
        }
    }
    val.to_vb_string()
}

fn format_with_commas(n: f64, decimals: usize) -> String {
    let neg = n < 0.0;
    let s = format!("{:.*}", decimals, n.abs());
    let (int_part, frac_part) = match s.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (s.as_str(), None),
    };
    let mut rev_grouped = String::new();
    for (idx, ch) in int_part.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            rev_grouped.push(',');
        }
        rev_grouped.push(ch);
    }
    let grouped: String = rev_grouped.chars().rev().collect();
    let mut out = if neg { format!("-{grouped}") } else { grouped };
    if let Some(f) = frac_part {
        out.push('.');
        out.push_str(f);
    }
    out
}

fn vb_date_add(args: &[Variant]) -> Result<Variant, RuntimeError> {
    let interval = req_arg(args, 0, "DateAdd")?.to_vb_string().to_ascii_lowercase();
    let num = req_arg(args, 1, "DateAdd")?.to_long()? as i64;
    let d = arg_to_ole_date(req_arg(args, 2, "DateAdd")?)?;
    let dt = ole_to_naive_datetime(d);
    let next = match interval.as_str() {
        "d" | "y" | "w" => dt + chrono::Duration::days(num),
        "ww" => dt + chrono::Duration::weeks(num),
        "h" => dt + chrono::Duration::hours(num),
        "n" => dt + chrono::Duration::minutes(num),
        "s" => dt + chrono::Duration::seconds(num),
        "m" => {
            let total_months = (dt.year() * 12 + (dt.month() as i32 - 1)) + num as i32;
            let ny = total_months.div_euclid(12);
            let nm = total_months.rem_euclid(12) as u32 + 1;
            let day = dt.day().min(28);
            NaiveDate::from_ymd_opt(ny, nm, day)
                .unwrap_or(dt.date())
                .and_time(dt.time())
        }
        "yyyy" => NaiveDate::from_ymd_opt(dt.year() + num as i32, dt.month(), dt.day().min(28))
            .unwrap_or(dt.date())
            .and_time(dt.time()),
        _ => return Err(RuntimeError::invalid_proc_call("Invalid DateAdd interval")),
    };
    Ok(Variant::Date(naive_datetime_to_ole(next)))
}

fn vb_date_diff(args: &[Variant]) -> Result<Variant, RuntimeError> {
    let interval = req_arg(args, 0, "DateDiff")?.to_vb_string().to_ascii_lowercase();
    let d1 = ole_to_naive_datetime(arg_to_ole_date(req_arg(args, 1, "DateDiff")?)?);
    let d2 = ole_to_naive_datetime(arg_to_ole_date(req_arg(args, 2, "DateDiff")?)?);
    let diff = d2 - d1;
    let res = match interval.as_str() {
        "d" | "y" => diff.num_days(),
        "w" | "ww" => diff.num_weeks(),
        "h" => diff.num_hours(),
        "n" => diff.num_minutes(),
        "s" => diff.num_seconds(),
        "m" => ((d2.year() - d1.year()) * 12 + (d2.month() as i32 - d1.month() as i32)) as i64,
        "yyyy" => (d2.year() - d1.year()) as i64,
        _ => return Err(RuntimeError::invalid_proc_call("Invalid DateDiff interval")),
    };
    Ok(Variant::Long(res as i32))
}
