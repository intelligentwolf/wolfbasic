use crate::bytecode::*;
use crate::error::CompileError;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use wb_syntax::ast::*;
use wb_syntax::{
    CodeModuleFile, FormDef, VbProject, parse_code_file, parse_expr_snippet, parse_frm,
    parse_module_code, parse_vbp,
};

#[derive(Debug, Clone)]
pub struct ProjectSources {
    pub project: VbProject,
    pub forms: Vec<(String, FormDef)>,
    pub modules: Vec<(String, CodeModuleFile)>,
    pub classes: Vec<(String, CodeModuleFile)>,
}

pub fn compile_vbp_file(vbp_path: &Path) -> Result<ProgramBundle, CompileError> {
    let bytes = std::fs::read(vbp_path).map_err(|e| {
        CompileError::new(
            vbp_path.display().to_string(),
            1,
            1,
            format!("Cannot read project file: {e}"),
        )
    })?;
    let vbp_name = vbp_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "project.vbp".to_string());
    let project = parse_vbp(&bytes, &vbp_name)?;
    let base_dir = vbp_path.parent().unwrap_or_else(|| Path::new("."));

    let mut forms = Vec::new();
    for rel in &project.forms {
        let p = base_dir.join(rel);
        let b = std::fs::read(&p).map_err(|e| {
            CompileError::new(rel, 1, 1, format!("Cannot read form `{}`: {e}", p.display()))
        })?;
        let form = parse_frm(&b, rel)?;
        forms.push((rel.clone(), form));
    }

    let mut modules = Vec::new();
    for m in &project.modules {
        let p = base_dir.join(&m.path);
        let b = std::fs::read(&p).map_err(|e| {
            CompileError::new(
                &m.path,
                1,
                1,
                format!("Cannot read module `{}`: {e}", p.display()),
            )
        })?;
        let mut cm = parse_code_file(&b, &m.path, false)?;
        if !m.name.is_empty() {
            cm.name = m.name.clone();
        }
        modules.push((m.path.clone(), cm));
    }

    let mut classes = Vec::new();
    for c in &project.classes {
        let p = base_dir.join(&c.path);
        let b = std::fs::read(&p).map_err(|e| {
            CompileError::new(
                &c.path,
                1,
                1,
                format!("Cannot read class `{}`: {e}", p.display()),
            )
        })?;
        let mut cm = parse_code_file(&b, &c.path, true)?;
        if !c.name.is_empty() {
            cm.name = c.name.clone();
        }
        classes.push((c.path.clone(), cm));
    }

    compile_project(&ProjectSources {
        project,
        forms,
        modules,
        classes,
    })
}

pub fn compile_single_bas_file(bas_path: &Path) -> Result<ProgramBundle, CompileError> {
    let bytes = std::fs::read(bas_path).map_err(|e| {
        CompileError::new(
            bas_path.display().to_string(),
            1,
            1,
            format!("Cannot read file: {e}"),
        )
    })?;
    let fname = bas_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Module1.bas".to_string());
    let cm = parse_code_file(&bytes, &fname, false)?;
    let project = VbProject {
        project_type: wb_syntax::ProjectType::Console,
        name: cm.name.clone(),
        title: cm.name.clone(),
        startup: "Sub Main".to_string(),
        ..Default::default()
    };
    compile_project(&ProjectSources {
        project,
        forms: Vec::new(),
        modules: vec![(fname, cm)],
        classes: Vec::new(),
    })
}

pub fn compile_project(sources: &ProjectSources) -> Result<ProgramBundle, CompileError> {
    let mut parsed_forms = Vec::new();
    for (file_name, form) in &sources.forms {
        let ast = parse_module_code(&form.code, file_name, form.code_start_line)?;
        parsed_forms.push((file_name.clone(), form.clone(), ast));
    }

    let mut parsed_modules = Vec::new();
    for (file_name, cm) in &sources.modules {
        let ast = parse_module_code(&cm.code, file_name, cm.code_start_line)?;
        parsed_modules.push((file_name.clone(), cm.clone(), ast));
    }

    let mut parsed_classes = Vec::new();
    for (file_name, cm) in &sources.classes {
        let ast = parse_module_code(&cm.code, file_name, cm.code_start_line)?;
        parsed_classes.push((file_name.clone(), cm.clone(), ast));
    }

    // Collect project-wide symbols: UDTs, Enums, Public Consts, Public Globals, Forms, Classes, Procs
    let mut udts = Vec::new();
    let mut enums_map: HashMap<String, i64> = HashMap::new();
    let mut enums_list: Vec<(String, i64)> = Vec::new();
    let mut global_consts: HashMap<String, ConstValue> = HashMap::new();
    let mut global_vars: HashSet<String> = HashSet::new();
    let mut known_procs: HashSet<String> = HashSet::new();
    let mut form_names: HashSet<String> = HashSet::new();
    let mut module_names: HashSet<String> = HashSet::new();

    for (_, form, ast) in &parsed_forms {
        form_names.insert(form.name.to_ascii_lowercase());
        collect_module_symbols(
            ast,
            true,
            &mut udts,
            &mut enums_map,
            &mut enums_list,
            &mut global_consts,
            &mut global_vars,
            &mut known_procs,
        )?;
    }
    for (_, cm, ast) in &parsed_modules {
        module_names.insert(cm.name.to_ascii_lowercase());
        collect_module_symbols(
            ast,
            false,
            &mut udts,
            &mut enums_map,
            &mut enums_list,
            &mut global_consts,
            &mut global_vars,
            &mut known_procs,
        )?;
    }
    for (_, _, ast) in &parsed_classes {
        collect_module_symbols(
            ast,
            true,
            &mut udts,
            &mut enums_map,
            &mut enums_list,
            &mut global_consts,
            &mut global_vars,
            &mut known_procs,
        )?;
    }

    let mut static_counter = 0usize;
    let mut compiled_procs = Vec::new();
    let mut compiled_forms = Vec::new();
    let mut compiled_modules = Vec::new();
    let mut compiled_classes = Vec::new();

    let ctx = ProjectScope {
        enums: enums_map,
        global_consts,
        global_vars,
        known_procs,
        form_names,
        module_names,
    };

    for (file_name, form, ast) in parsed_forms {
        let mut proc_ids = Vec::new();
        let mut control_names = HashSet::new();
        collect_control_names(&form.controls, &mut control_names);
        let module_consts = eval_module_consts(&ast, &ctx.enums)?;
        let module_vars = lower_var_defs(&ast.vars, ast.option_base);
        let local_procs: HashSet<String> = ast
            .procs
            .iter()
            .map(|p| p.name.to_ascii_lowercase())
            .collect();
        let local_vars: HashSet<String> = module_vars
            .iter()
            .map(|v| v.name.to_ascii_lowercase())
            .collect();

        for proc_decl in &ast.procs {
            let id = compiled_procs.len();
            proc_ids.push(id);
            let cp = compile_proc(
                id,
                ProcOwner::Form(form.name.clone()),
                proc_decl,
                &ast,
                file_name.clone(),
                &ctx,
                &module_consts,
                &local_vars,
                &local_procs,
                &control_names,
                &mut static_counter,
            )?;
            compiled_procs.push(cp);
        }

        let events = lower_event_defs(&ast.events, &ctx.enums, &module_consts)?;
        compiled_forms.push(CompiledForm {
            form,
            fields: module_vars,
            consts: module_consts.into_iter().collect(),
            events,
            proc_ids,
        });
    }

    for (file_name, cm, ast) in parsed_modules {
        if !ast.events.is_empty() {
            return Err(CompileError::new(
                &file_name,
                1,
                1,
                "`Event` declarations are only valid in Form or Class modules",
            ));
        }
        if let Some(we_item) = ast
            .vars
            .iter()
            .flat_map(|(_, _, items)| items.iter())
            .find(|it| it.with_events)
        {
            return Err(CompileError::new(
                &file_name,
                we_item.line,
                1,
                "`WithEvents` variables are only valid in Form or Class modules",
            ));
        }
        let mut proc_ids = Vec::new();
        let module_consts = eval_module_consts(&ast, &ctx.enums)?;
        let module_vars = lower_var_defs(&ast.vars, ast.option_base);
        let local_procs: HashSet<String> = ast
            .procs
            .iter()
            .map(|p| p.name.to_ascii_lowercase())
            .collect();
        let local_vars: HashSet<String> = module_vars
            .iter()
            .map(|v| v.name.to_ascii_lowercase())
            .collect();
        let empty_controls = HashSet::new();

        for proc_decl in &ast.procs {
            let id = compiled_procs.len();
            proc_ids.push(id);
            let cp = compile_proc(
                id,
                ProcOwner::Module(cm.name.clone()),
                proc_decl,
                &ast,
                file_name.clone(),
                &ctx,
                &module_consts,
                &local_vars,
                &local_procs,
                &empty_controls,
                &mut static_counter,
            )?;
            compiled_procs.push(cp);
        }

        compiled_modules.push(CompiledModule {
            name: cm.name,
            vars: module_vars,
            consts: module_consts.into_iter().collect(),
            proc_ids,
        });
    }

    for (file_name, cm, ast) in parsed_classes {
        let mut proc_ids = Vec::new();
        let module_consts = eval_module_consts(&ast, &ctx.enums)?;
        let module_vars = lower_var_defs(&ast.vars, ast.option_base);
        let local_procs: HashSet<String> = ast
            .procs
            .iter()
            .map(|p| p.name.to_ascii_lowercase())
            .collect();
        let local_vars: HashSet<String> = module_vars
            .iter()
            .map(|v| v.name.to_ascii_lowercase())
            .collect();
        let empty_controls = HashSet::new();

        for proc_decl in &ast.procs {
            let id = compiled_procs.len();
            proc_ids.push(id);
            let cp = compile_proc(
                id,
                ProcOwner::Class(cm.name.clone()),
                proc_decl,
                &ast,
                file_name.clone(),
                &ctx,
                &module_consts,
                &local_vars,
                &local_procs,
                &empty_controls,
                &mut static_counter,
            )?;
            compiled_procs.push(cp);
        }

        let events = lower_event_defs(&ast.events, &ctx.enums, &module_consts)?;
        compiled_classes.push(CompiledClass {
            name: cm.name,
            fields: module_vars,
            consts: module_consts.into_iter().collect(),
            events,
            proc_ids,
        });
    }

    let is_console = sources.project.project_type == wb_syntax::ProjectType::Console
        || (sources.forms.is_empty()
            && sources.project.startup.eq_ignore_ascii_case("Sub Main"));

    let startup = if is_console || sources.project.startup.eq_ignore_ascii_case("Sub Main") {
        StartupTarget::SubMain
    } else {
        StartupTarget::Form(sources.project.startup.clone())
    };

    if sources.project.project_type == wb_syntax::ProjectType::Console {
        let has_sub_main = compiled_procs.iter().any(|p| {
            matches!(p.owner, ProcOwner::Module(_)) && p.name.eq_ignore_ascii_case("Main")
        });
        if !has_sub_main {
            let err_file = compiled_modules
                .first()
                .map(|m| m.name.clone())
                .unwrap_or_else(|| sources.project.name.clone());
            return Err(CompileError::new(
                err_file,
                1,
                1,
                "Console application requires a `Sub Main()` procedure in a standard module (.bas)",
            ));
        }
    }

    Ok(ProgramBundle {
        project_name: sources.project.name.clone(),
        project_title: sources.project.title.clone(),
        is_console,
        startup,
        forms: compiled_forms,
        modules: compiled_modules,
        classes: compiled_classes,
        udts,
        enums: enums_list,
        procs: compiled_procs,
        total_static_slots: static_counter,
    })
}

/// Compiles an Immediate Window expression (`? <expr>`) into a standalone `CompiledProc`.
pub fn compile_immediate_expr(expr_src: &str) -> Result<CompiledProc, CompileError> {
    let expr = parse_expr_snippet(expr_src, "<immediate>")?;
    let empty_ast = ModuleAst::default();
    let ctx = ProjectScope::default();
    let empty_consts = HashMap::new();
    let empty_set = HashSet::new();
    let mut static_counter = 0usize;

    let proc_decl = ProcDecl {
        visibility: Visibility::Public,
        is_static: false,
        kind: ProcKind::Function,
        name: "__Immediate".to_string(),
        params: Vec::new(),
        return_type: None,
        body: vec![Stmt {
            line: 1,
            kind: StmtKind::Assign {
                is_set: false,
                target: Expr {
                    line: 1,
                    kind: ExprKind::Ident("__Immediate".to_string()),
                },
                value: expr,
            },
        }],
        line: 1,
    };

    compile_proc(
        0,
        ProcOwner::Module("__Immediate".to_string()),
        &proc_decl,
        &empty_ast,
        "<immediate>".to_string(),
        &ctx,
        &empty_consts,
        &empty_set,
        &empty_set,
        &empty_set,
        &mut static_counter,
    )
}

#[derive(Default)]
struct ProjectScope {
    enums: HashMap<String, i64>,
    global_consts: HashMap<String, ConstValue>,
    global_vars: HashSet<String>,
    known_procs: HashSet<String>,
    form_names: HashSet<String>,
    module_names: HashSet<String>,
}

fn collect_control_names(controls: &[wb_syntax::ControlDef], out: &mut HashSet<String>) {
    for c in controls {
        out.insert(c.name.to_ascii_lowercase());
        collect_control_names(&c.children, out);
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_module_symbols(
    ast: &ModuleAst,
    is_instance_module: bool,
    udts: &mut Vec<CompiledUdt>,
    enums_map: &mut HashMap<String, i64>,
    enums_list: &mut Vec<(String, i64)>,
    global_consts: &mut HashMap<String, ConstValue>,
    global_vars: &mut HashSet<String>,
    known_procs: &mut HashSet<String>,
) -> Result<(), CompileError> {
    for u in &ast.types {
        udts.push(CompiledUdt {
            name: u.name.clone(),
            fields: u
                .fields
                .iter()
                .map(|f| CompiledUdtField {
                    name: f.name.clone(),
                    ty: lower_type_ref(Some(&f.ty)),
                })
                .collect(),
        });
    }

    for en in &ast.enums {
        let mut next_val = 0i64;
        for m in &en.members {
            let v = if let Some(expr) = &m.value {
                eval_const_int(expr, enums_map).unwrap_or(next_val)
            } else {
                next_val
            };
            enums_map.insert(m.name.to_ascii_lowercase(), v);
            enums_list.push((m.name.clone(), v));
            next_val = v + 1;
        }
    }

    for c in &ast.consts {
        if c.visibility == Visibility::Public {
            let cv = eval_const_expr(&c.value, enums_map, global_consts)?;
            global_consts.insert(c.name.to_ascii_lowercase(), cv);
        }
    }

    if !is_instance_module {
        for (vis, _, items) in &ast.vars {
            if *vis == Visibility::Public {
                for item in items {
                    global_vars.insert(item.name.to_ascii_lowercase());
                }
            }
        }
        for p in &ast.procs {
            if p.visibility == Visibility::Public {
                known_procs.insert(p.name.to_ascii_lowercase());
            }
        }
    }
    Ok(())
}

fn eval_module_consts(
    ast: &ModuleAst,
    enums: &HashMap<String, i64>,
) -> Result<HashMap<String, ConstValue>, CompileError> {
    let mut map = HashMap::new();
    for c in &ast.consts {
        let cv = eval_const_expr(&c.value, enums, &map)?;
        map.insert(c.name.to_ascii_lowercase(), cv);
    }
    Ok(map)
}

fn eval_const_int(expr: &Expr, enums: &HashMap<String, i64>) -> Option<i64> {
    match &expr.kind {
        ExprKind::Int(n) => Some(*n),
        ExprKind::Unary(UnaryOp::Neg, inner) => eval_const_int(inner, enums).map(|v| -v),
        ExprKind::Unary(UnaryOp::Pos, inner) => eval_const_int(inner, enums),
        ExprKind::Ident(name) => enums.get(&name.to_ascii_lowercase()).copied(),
        ExprKind::Binary(op, l, r) => {
            let a = eval_const_int(l, enums)?;
            let b = eval_const_int(r, enums)?;
            match op {
                BinOp::Add => Some(a + b),
                BinOp::Sub => Some(a - b),
                BinOp::Mul => Some(a * b),
                BinOp::IntDiv if b != 0 => Some(a / b),
                BinOp::Or => Some(a | b),
                BinOp::And => Some(a & b),
                _ => None,
            }
        }
        _ => None,
    }
}

fn eval_const_expr(
    expr: &Expr,
    enums: &HashMap<String, i64>,
    consts: &HashMap<String, ConstValue>,
) -> Result<ConstValue, CompileError> {
    match &expr.kind {
        ExprKind::Int(n) => Ok(ConstValue::Int(*n)),
        ExprKind::Float(f) => Ok(ConstValue::Float(*f)),
        ExprKind::String(s) => Ok(ConstValue::String(s.clone())),
        ExprKind::Date(d) => Ok(ConstValue::Date(d.clone())),
        ExprKind::Bool(b) => Ok(ConstValue::Bool(*b)),
        ExprKind::Null => Ok(ConstValue::Null),
        ExprKind::Empty => Ok(ConstValue::Empty),
        ExprKind::Nothing => Ok(ConstValue::Nothing),
        ExprKind::Ident(s) => {
            let low = s.to_ascii_lowercase();
            if let Some(v) = consts.get(&low) {
                Ok(v.clone())
            } else if let Some(n) = enums.get(&low) {
                Ok(ConstValue::Int(*n))
            } else if let Some(cv) = builtin_const_value(&low) {
                Ok(cv)
            } else {
                Ok(ConstValue::Empty)
            }
        }
        ExprKind::Unary(UnaryOp::Neg, inner) => {
            match eval_const_expr(inner, enums, consts)? {
                ConstValue::Int(n) => Ok(ConstValue::Int(-n)),
                ConstValue::Float(f) => Ok(ConstValue::Float(-f)),
                _ => Ok(ConstValue::Int(0)),
            }
        }
        ExprKind::Unary(UnaryOp::Pos, inner) => eval_const_expr(inner, enums, consts),
        ExprKind::Binary(op, l, r) => {
            let lv = eval_const_expr(l, enums, consts)?;
            let rv = eval_const_expr(r, enums, consts)?;
            match (op, lv, rv) {
                (BinOp::Concat, ConstValue::String(a), ConstValue::String(b)) => {
                    Ok(ConstValue::String(format!("{a}{b}")))
                }
                (BinOp::Add, ConstValue::Int(a), ConstValue::Int(b)) => Ok(ConstValue::Int(a + b)),
                (BinOp::Sub, ConstValue::Int(a), ConstValue::Int(b)) => Ok(ConstValue::Int(a - b)),
                (BinOp::Mul, ConstValue::Int(a), ConstValue::Int(b)) => Ok(ConstValue::Int(a * b)),
                (BinOp::Div, ConstValue::Int(a), ConstValue::Int(b)) if b != 0 => {
                    Ok(ConstValue::Float(a as f64 / b as f64))
                }
                _ => Ok(ConstValue::Empty),
            }
        }
        _ => Ok(ConstValue::Empty),
    }
}

fn lower_type_ref(ty: Option<&TypeRef>) -> VarTypeSpec {
    let Some(t) = ty else {
        return VarTypeSpec::Variant;
    };
    match t.name.to_ascii_lowercase().as_str() {
        "variant" => VarTypeSpec::Variant,
        "boolean" => VarTypeSpec::Boolean,
        "byte" => VarTypeSpec::Byte,
        "integer" => VarTypeSpec::Integer,
        "long" => VarTypeSpec::Long,
        "single" => VarTypeSpec::Single,
        "double" => VarTypeSpec::Double,
        "currency" => VarTypeSpec::Currency,
        "date" => VarTypeSpec::Date,
        "string" => VarTypeSpec::String(t.fixed_len),
        "object" => VarTypeSpec::Object,
        _ => VarTypeSpec::Named(t.name.clone()),
    }
}

fn lower_var_defs(vars: &[(Visibility, bool, Vec<VarDeclItem>)], _option_base: i64) -> Vec<CompiledVarDef> {
    let mut out = Vec::new();
    for (vis, _, items) in vars {
        for item in items {
            let ty_spec = lower_type_ref(item.ty.as_ref());
            let is_new = item.ty.as_ref().is_some_and(|t| t.is_new);
            let (is_dynamic_array, dims) = match &item.dimensions {
                None => (false, Vec::new()),
                Some(d) if d.is_empty() => (true, Vec::new()),
                Some(d) => (
                    false,
                    d.iter()
                        .map(|b| {
                            let l = b.lower.as_ref().and_then(|e| eval_const_int(e, &HashMap::new()));
                            let u = eval_const_int(&b.upper, &HashMap::new()).unwrap_or(0);
                            (l, u)
                        })
                        .collect(),
                ),
            };
            out.push(CompiledVarDef {
                name: item.name.clone(),
                is_public: *vis == Visibility::Public,
                ty: ty_spec,
                is_new,
                with_events: item.with_events,
                is_dynamic_array,
                dims,
            });
        }
    }
    out
}

fn lower_event_defs(
    events: &[(Visibility, String, Vec<ParamDecl>)],
    enums: &HashMap<String, i64>,
    consts: &HashMap<String, ConstValue>,
) -> Result<Vec<CompiledEventDef>, CompileError> {
    let mut out = Vec::with_capacity(events.len());
    for (_, name, params) in events {
        let mut cparams = Vec::with_capacity(params.len());
        for (slot, p) in params.iter().enumerate() {
            let default_const = if let Some(ref d) = p.default_value {
                Some(eval_const_expr(d, enums, consts)?)
            } else {
                None
            };
            cparams.push(ParamDef {
                name: p.name.clone(),
                slot,
                by_ref: p.passing == ParamPassing::ByRef,
                is_optional: p.is_optional,
                is_param_array: p.is_param_array,
                is_array: p.is_array,
                ty: lower_type_ref(p.ty.as_ref()),
                default_pc: None,
                default_const,
            });
        }
        out.push(CompiledEventDef {
            name: name.clone(),
            params: cparams,
        });
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LoopKind {
    For,
    Do,
    While,
}

#[derive(Clone)]
enum LocalSlotKind {
    Local(usize),
    Static(usize),
}

struct ProcCompiler<'a> {
    owner: ProcOwner,
    ast: &'a ModuleAst,
    file_name: String,
    scope: &'a ProjectScope,
    module_consts: &'a HashMap<String, ConstValue>,
    module_vars: &'a HashSet<String>,
    module_procs: &'a HashSet<String>,
    control_names: &'a HashSet<String>,
    local_consts: HashMap<String, ConstValue>,
    locals: HashMap<String, LocalSlotKind>,
    local_inits: Vec<(usize, VarTypeSpec, bool)>,
    local_count: usize,
    static_base: usize,
    static_count: usize,
    code: Vec<Op>,
    lines: Vec<usize>,
    labels: HashMap<String, usize>,
    pending_jumps: Vec<(usize, String, usize)>, // (op_idx, label, line)
    exit_proc_jumps: Vec<usize>,
    loop_exits: Vec<(LoopKind, Vec<usize>)>,
    with_depth: usize,
}

#[allow(clippy::too_many_arguments)]
fn compile_proc(
    id: usize,
    owner: ProcOwner,
    decl: &ProcDecl,
    ast: &ModuleAst,
    file_name: String,
    scope: &ProjectScope,
    module_consts: &HashMap<String, ConstValue>,
    module_vars: &HashSet<String>,
    module_procs: &HashSet<String>,
    control_names: &HashSet<String>,
    static_counter: &mut usize,
) -> Result<CompiledProc, CompileError> {
    let static_base = *static_counter;
    let mut c = ProcCompiler {
        owner: owner.clone(),
        ast,
        file_name: file_name.clone(),
        scope,
        module_consts,
        module_vars,
        module_procs,
        control_names,
        local_consts: HashMap::new(),
        locals: HashMap::new(),
        local_inits: Vec::new(),
        local_count: 0,
        static_base,
        static_count: 0,
        code: Vec::new(),
        lines: Vec::new(),
        labels: HashMap::new(),
        pending_jumps: Vec::new(),
        exit_proc_jumps: Vec::new(),
        loop_exits: Vec::new(),
        with_depth: 0,
    };

    let mut params = Vec::new();
    for p in &decl.params {
        let slot = c.alloc_local(&p.name);
        let ty = lower_type_ref(p.ty.as_ref());
        let default_const = if let Some(def) = &p.default_value {
            Some(eval_const_expr(def, &scope.enums, module_consts)?)
        } else {
            None
        };
        params.push(ParamDef {
            name: p.name.clone(),
            slot,
            by_ref: p.passing == ParamPassing::ByRef,
            is_optional: p.is_optional,
            is_param_array: p.is_param_array,
            is_array: p.is_array,
            ty,
            default_pc: None,
            default_const,
        });
    }

    let return_type = lower_type_ref(decl.return_type.as_ref());
    let return_slot = if matches!(decl.kind, ProcKind::Function | ProcKind::PropertyGet) {
        let slot = c.alloc_local(&decl.name);
        c.local_inits.push((slot, return_type.clone(), false));
        Some(slot)
    } else {
        None
    };

    for stmt in &decl.body {
        c.compile_stmt(stmt)?;
    }

    let return_pc = c.code.len();
    c.emit(Op::ReturnProc, decl.line);

    for idx in c.exit_proc_jumps {
        match &mut c.code[idx] {
            Op::Jump(target) => *target = return_pc,
            _ => unreachable!(),
        }
    }

    for (op_idx, label, line) in c.pending_jumps {
        let Some(&target_pc) = c.labels.get(&label.to_ascii_lowercase()) else {
            return Err(CompileError::new(
                &c.file_name,
                line,
                1,
                format!("Undefined label `{label}`"),
            ));
        };
        match &mut c.code[op_idx] {
            Op::Jump(t) | Op::GoSub(t) | Op::ResumePc(t) => *t = target_pc,
            Op::SetErrorHandler(ErrorHandlerTarget::Pc(t)) => *t = target_pc,
            _ => unreachable!(),
        }
    }

    *static_counter += c.static_count;

    Ok(CompiledProc {
        id,
        owner,
        name: decl.name.clone(),
        kind: decl.kind,
        is_public: decl.visibility == Visibility::Public,
        params,
        return_slot,
        return_type,
        local_count: c.local_count,
        local_inits: c.local_inits,
        static_base,
        static_count: c.static_count,
        option_compare: ast.option_compare,
        option_base: ast.option_base,
        code: c.code,
        lines: c.lines,
        file_name,
    })
}

impl<'a> ProcCompiler<'a> {
    fn alloc_local(&mut self, name: &str) -> usize {
        let key = name.to_ascii_lowercase();
        if let Some(LocalSlotKind::Local(slot)) = self.locals.get(&key) {
            return *slot;
        }
        let slot = self.local_count;
        self.local_count += 1;
        self.locals.insert(key, LocalSlotKind::Local(slot));
        slot
    }

    fn alloc_temp(&mut self) -> usize {
        let slot = self.local_count;
        self.local_count += 1;
        slot
    }

    fn alloc_static(&mut self, name: &str) -> usize {
        let key = name.to_ascii_lowercase();
        if let Some(LocalSlotKind::Static(slot)) = self.locals.get(&key) {
            return *slot;
        }
        let slot = self.static_base + self.static_count;
        self.static_count += 1;
        self.locals.insert(key, LocalSlotKind::Static(slot));
        slot
    }

    fn emit(&mut self, op: Op, line: usize) -> usize {
        let idx = self.code.len();
        self.code.push(op);
        self.lines.push(line);
        idx
    }

    fn patch_jump(&mut self, op_idx: usize, target: usize) {
        match &mut self.code[op_idx] {
            Op::Jump(t)
            | Op::JumpIfFalse(t)
            | Op::JumpIfTrue(t)
            | Op::ForEachInit { end_pc: t, .. }
            | Op::ForEachStep { end_pc: t, .. }
            | Op::ForStepCheck { exit_pc: t, .. } => *t = target,
            _ => unreachable!("attempted to patch non-jump op"),
        }
    }

    fn compile_stmt(&mut self, stmt: &Stmt) -> Result<(), CompileError> {
        let line = stmt.line;
        if let StmtKind::Label(name) = &stmt.kind {
            self.labels.insert(name.to_ascii_lowercase(), self.code.len());
            return Ok(());
        }

        let boundary_idx = self.emit(
            Op::StmtBoundary {
                line,
                next_stmt_pc: 0,
            },
            line,
        );

        match &stmt.kind {
            StmtKind::Label(_) => unreachable!(),
            StmtKind::Dim { is_static, items } => {
                let proc_is_static = *is_static;
                for item in items {
                    let ty = lower_type_ref(item.ty.as_ref());
                    let is_new = item.ty.as_ref().is_some_and(|t| t.is_new);
                    let slot = if proc_is_static {
                        self.alloc_static(&item.name)
                    } else {
                        self.alloc_local(&item.name)
                    };
                    if let Some(dims) = &item.dimensions {
                        if dims.is_empty() {
                            self.emit(
                                Op::InitVar {
                                    slot,
                                    is_static: proc_is_static,
                                    is_global: false,
                                    global_name: None,
                                    ty: VarTypeSpec::Variant,
                                    is_new: false,
                                },
                                item.line,
                            );
                        } else {
                            let mut dim_specs = Vec::new();
                            for b in dims {
                                if let Some(l) = &b.lower {
                                    self.compile_expr(l)?;
                                }
                                self.compile_expr(&b.upper)?;
                                dim_specs.push(ArrayDimSpec {
                                    has_lower: b.lower.is_some(),
                                });
                            }
                            self.emit(
                                Op::AllocArray {
                                    slot,
                                    is_static: proc_is_static,
                                    is_global: false,
                                    global_name: None,
                                    preserve: false,
                                    dims: dim_specs,
                                    ty,
                                    option_base: self.ast.option_base,
                                },
                                item.line,
                            );
                        }
                    } else {
                        self.emit(
                            Op::InitVar {
                                slot,
                                is_static: proc_is_static,
                                is_global: false,
                                global_name: None,
                                ty,
                                is_new,
                            },
                            item.line,
                        );
                    }
                }
            }
            StmtKind::Const(decl) => {
                let cv = eval_const_expr(&decl.value, &self.scope.enums, self.module_consts)?;
                self.local_consts.insert(decl.name.to_ascii_lowercase(), cv);
            }
            StmtKind::ReDim { preserve, items } => {
                for item in items {
                    let ty = lower_type_ref(item.ty.as_ref());
                    let dims = item.dimensions.as_deref().unwrap_or(&[]);
                    let mut dim_specs = Vec::new();
                    for b in dims {
                        if let Some(l) = &b.lower {
                            self.compile_expr(l)?;
                        }
                        self.compile_expr(&b.upper)?;
                        dim_specs.push(ArrayDimSpec {
                            has_lower: b.lower.is_some(),
                        });
                    }
                    let key = item.name.to_ascii_lowercase();
                    if let Some(slot_kind) = self.locals.get(&key).cloned() {
                        let (slot, is_static) = match slot_kind {
                            LocalSlotKind::Local(s) => (s, false),
                            LocalSlotKind::Static(s) => (s, true),
                        };
                        self.emit(
                            Op::AllocArray {
                                slot,
                                is_static,
                                is_global: false,
                                global_name: None,
                                preserve: *preserve,
                                dims: dim_specs,
                                ty,
                                option_base: self.ast.option_base,
                            },
                            item.line,
                        );
                    } else if self.is_module_or_global_var(&key) {
                        self.emit(
                            Op::AllocArray {
                                slot: 0,
                                is_static: false,
                                is_global: true,
                                global_name: Some(item.name.clone()),
                                preserve: *preserve,
                                dims: dim_specs,
                                ty,
                                option_base: self.ast.option_base,
                            },
                            item.line,
                        );
                    } else if !self.ast.option_explicit {
                        let slot = self.alloc_local(&item.name);
                        self.emit(
                            Op::AllocArray {
                                slot,
                                is_static: false,
                                is_global: false,
                                global_name: None,
                                preserve: *preserve,
                                dims: dim_specs,
                                ty,
                                option_base: self.ast.option_base,
                            },
                            item.line,
                        );
                    } else {
                        return Err(CompileError::new(
                            &self.file_name,
                            item.line,
                            1,
                            format!("Variable not defined: `{}`", item.name),
                        ));
                    }
                }
            }
            StmtKind::Erase(names) => {
                for name in names {
                    let key = name.to_ascii_lowercase();
                    if let Some(LocalSlotKind::Local(s)) = self.locals.get(&key) {
                        self.emit(
                            Op::EraseVar {
                                slot: Some(*s),
                                global_name: None,
                            },
                            line,
                        );
                    } else {
                        self.emit(
                            Op::EraseVar {
                                slot: None,
                                global_name: Some(name.clone()),
                            },
                            line,
                        );
                    }
                }
            }
            StmtKind::Assign {
                is_set,
                target,
                value,
            } => {
                self.compile_assignment(*is_set, target, value, line)?;
            }
            StmtKind::ExprCall(expr) => {
                self.compile_expr(expr)?;
                self.emit(Op::Pop, line);
            }
            StmtKind::If {
                branches,
                else_body,
            } => {
                let mut end_jumps = Vec::new();
                for (cond, body) in branches {
                    self.compile_expr(cond)?;
                    let skip_branch = self.emit(Op::JumpIfFalse(0), cond.line);
                    for s in body {
                        self.compile_stmt(s)?;
                    }
                    end_jumps.push(self.emit(Op::Jump(0), cond.line));
                    let next_pc = self.code.len();
                    self.patch_jump(skip_branch, next_pc);
                }
                for s in else_body {
                    self.compile_stmt(s)?;
                }
                let end_pc = self.code.len();
                for j in end_jumps {
                    self.patch_jump(j, end_pc);
                }
            }
            StmtKind::SelectCase { scrutinee, arms } => {
                let scr_slot = self.alloc_temp();
                self.compile_expr(scrutinee)?;
                self.emit(
                    Op::StoreLocal {
                        slot: scr_slot,
                        is_set: false,
                    },
                    scrutinee.line,
                );
                let mut end_jumps = Vec::new();
                for arm in arms {
                    if arm.patterns.is_empty() {
                        for s in &arm.body {
                            self.compile_stmt(s)?;
                        }
                        break;
                    }
                    let mut hit_jumps = Vec::new();
                    for pat in &arm.patterns {
                        match pat {
                            CasePattern::Value(v) => {
                                self.emit(Op::LoadLocal(scr_slot), v.line);
                                self.compile_expr(v)?;
                                self.emit(
                                    Op::Binary {
                                        op: BinOp::Eq,
                                        compare_mode: self.ast.option_compare,
                                    },
                                    v.line,
                                );
                            }
                            CasePattern::Is(op, rhs) => {
                                self.emit(Op::LoadLocal(scr_slot), rhs.line);
                                self.compile_expr(rhs)?;
                                self.emit(
                                    Op::Binary {
                                        op: *op,
                                        compare_mode: self.ast.option_compare,
                                    },
                                    rhs.line,
                                );
                            }
                            CasePattern::Range(lo, hi) => {
                                self.emit(Op::LoadLocal(scr_slot), lo.line);
                                self.compile_expr(lo)?;
                                self.compile_expr(hi)?;
                                self.emit(
                                    Op::CaseRangeTest {
                                        compare_mode: self.ast.option_compare,
                                    },
                                    lo.line,
                                );
                            }
                        }
                        hit_jumps.push(self.emit(Op::JumpIfTrue(0), line));
                    }
                    let skip_arm = self.emit(Op::Jump(0), line);
                    let arm_pc = self.code.len();
                    for hj in hit_jumps {
                        self.patch_jump(hj, arm_pc);
                    }
                    for s in &arm.body {
                        self.compile_stmt(s)?;
                    }
                    end_jumps.push(self.emit(Op::Jump(0), line));
                    let next_arm = self.code.len();
                    self.patch_jump(skip_arm, next_arm);
                }
                let end_pc = self.code.len();
                for j in end_jumps {
                    self.patch_jump(j, end_pc);
                }
            }
            StmtKind::For {
                var,
                start,
                end,
                step,
                body,
            } => {
                let (var_slot, global_name) = self.resolve_for_var(var, line)?;
                let end_slot = self.alloc_temp();
                let step_slot = self.alloc_temp();

                self.compile_expr(start)?;
                self.emit_store_var_slot(var_slot, global_name.clone(), line);

                self.compile_expr(end)?;
                self.emit(
                    Op::StoreLocal {
                        slot: end_slot,
                        is_set: false,
                    },
                    line,
                );

                if let Some(st) = step {
                    self.compile_expr(st)?;
                } else {
                    self.emit(Op::PushConst(ConstValue::Int(1)), line);
                }
                self.emit(
                    Op::StoreLocal {
                        slot: step_slot,
                        is_set: false,
                    },
                    line,
                );

                let check_pc = self.code.len();
                let exit_jump = self.emit(
                    Op::ForStepCheck {
                        var_slot,
                        global_name: global_name.clone(),
                        end_slot,
                        step_slot,
                        exit_pc: 0,
                    },
                    line,
                );

                self.loop_exits.push((LoopKind::For, Vec::new()));
                for s in body {
                    self.compile_stmt(s)?;
                }
                self.emit(
                    Op::ForAdvance {
                        var_slot,
                        global_name,
                        step_slot,
                        check_pc,
                    },
                    line,
                );
                let after_pc = self.code.len();
                self.patch_jump(exit_jump, after_pc);
                let (_, exits) = self.loop_exits.pop().expect("loop stack");
                for ex in exits {
                    self.patch_jump(ex, after_pc);
                }
            }
            StmtKind::ForEach {
                var,
                iterable,
                body,
            } => {
                let elem_slot = match self.resolve_for_var(var, line)? {
                    (Some(s), None) => s,
                    _ => self.alloc_local(var),
                };
                let iter_slot = self.alloc_temp();
                self.compile_expr(iterable)?;
                self.emit(
                    Op::StoreLocal {
                        slot: iter_slot,
                        is_set: false,
                    },
                    line,
                );
                let init_jump = self.emit(
                    Op::ForEachInit {
                        elem_slot,
                        iter_slot,
                        end_pc: 0,
                    },
                    line,
                );
                let body_pc = self.code.len();
                self.loop_exits.push((LoopKind::For, Vec::new()));
                for s in body {
                    self.compile_stmt(s)?;
                }
                let step_idx = self.emit(
                    Op::ForEachStep {
                        elem_slot,
                        iter_slot,
                        body_pc,
                        end_pc: 0,
                    },
                    line,
                );
                let after_pc = self.code.len();
                self.patch_jump(init_jump, after_pc);
                self.patch_jump(step_idx, after_pc);
                let (_, exits) = self.loop_exits.pop().expect("loop stack");
                for ex in exits {
                    self.patch_jump(ex, after_pc);
                }
            }
            StmtKind::DoLoop {
                cond_at_start,
                is_until,
                cond,
                body,
            } => {
                let top_pc = self.code.len();
                let mut start_exit = None;
                if *cond_at_start
                    && let Some(c) = cond
                {
                    self.compile_expr(c)?;
                    start_exit = Some(if *is_until {
                        self.emit(Op::JumpIfTrue(0), c.line)
                    } else {
                        self.emit(Op::JumpIfFalse(0), c.line)
                    });
                }
                self.loop_exits.push((LoopKind::Do, Vec::new()));
                for s in body {
                    self.compile_stmt(s)?;
                }
                if !*cond_at_start {
                    if let Some(c) = cond {
                        self.compile_expr(c)?;
                        if *is_until {
                            let j = self.emit(Op::JumpIfFalse(top_pc), c.line);
                            let _ = j;
                        } else {
                            self.emit(Op::JumpIfTrue(top_pc), c.line);
                        }
                    } else {
                        self.emit(Op::Jump(top_pc), line);
                    }
                } else {
                    self.emit(Op::Jump(top_pc), line);
                }
                let after_pc = self.code.len();
                if let Some(j) = start_exit {
                    self.patch_jump(j, after_pc);
                }
                let (_, exits) = self.loop_exits.pop().expect("loop stack");
                for ex in exits {
                    self.patch_jump(ex, after_pc);
                }
            }
            StmtKind::While { cond, body } => {
                let top_pc = self.code.len();
                self.compile_expr(cond)?;
                let exit_j = self.emit(Op::JumpIfFalse(0), cond.line);
                self.loop_exits.push((LoopKind::While, Vec::new()));
                for s in body {
                    self.compile_stmt(s)?;
                }
                self.emit(Op::Jump(top_pc), line);
                let after_pc = self.code.len();
                self.patch_jump(exit_j, after_pc);
                let (_, exits) = self.loop_exits.pop().expect("loop stack");
                for ex in exits {
                    self.patch_jump(ex, after_pc);
                }
            }
            StmtKind::With { target, body } => {
                self.compile_expr(target)?;
                self.emit(Op::PushWith, line);
                self.with_depth += 1;
                for s in body {
                    self.compile_stmt(s)?;
                }
                self.with_depth -= 1;
                self.emit(Op::PopWith, line);
            }
            StmtKind::GoTo(label) => {
                let idx = self.emit(Op::Jump(0), line);
                self.pending_jumps.push((idx, label.clone(), line));
            }
            StmtKind::GoSub(label) => {
                let idx = self.emit(Op::GoSub(0), line);
                self.pending_jumps.push((idx, label.clone(), line));
            }
            StmtKind::Return => {
                self.emit(Op::ReturnFromGoSub, line);
            }
            StmtKind::OnError(spec) => match spec {
                ErrorHandlerSpec::Zero => {
                    self.emit(Op::SetErrorHandler(ErrorHandlerTarget::Zero), line);
                }
                ErrorHandlerSpec::ResumeNext => {
                    self.emit(Op::SetErrorHandler(ErrorHandlerTarget::ResumeNext), line);
                }
                ErrorHandlerSpec::Label(lbl) => {
                    let idx = self.emit(Op::SetErrorHandler(ErrorHandlerTarget::Pc(0)), line);
                    self.pending_jumps.push((idx, lbl.clone(), line));
                }
            },
            StmtKind::Resume(target) => match target {
                ResumeTarget::Retry => {
                    self.emit(Op::ResumeRetry, line);
                }
                ResumeTarget::Next => {
                    self.emit(Op::ResumeNextStmt, line);
                }
                ResumeTarget::Label(lbl) => {
                    let idx = self.emit(Op::ResumePc(0), line);
                    self.pending_jumps.push((idx, lbl.clone(), line));
                }
            },
            StmtKind::Exit(target) => match target {
                ExitTarget::Sub | ExitTarget::Function | ExitTarget::Property => {
                    let j = self.emit(Op::Jump(0), line);
                    self.exit_proc_jumps.push(j);
                }
                ExitTarget::For => self.emit_loop_exit(LoopKind::For, line)?,
                ExitTarget::Do => self.emit_loop_exit(LoopKind::Do, line)?,
                ExitTarget::While => self.emit_loop_exit(LoopKind::While, line)?,
            },
            StmtKind::End => {
                self.emit(Op::EndProgram, line);
            }
            StmtKind::RaiseEvent { name, args } => {
                if matches!(self.owner, ProcOwner::Module(_)) {
                    return Err(CompileError::new(
                        &self.file_name,
                        line,
                        1,
                        "`RaiseEvent` is only valid in Form or Class modules",
                    ));
                }
                let mut byref_targets = Vec::with_capacity(args.len());
                for a in args {
                    self.compile_expr(a)?;
                    byref_targets.push(self.expr_to_byref_target(a));
                }
                self.emit(
                    Op::RaiseEvent {
                        name: name.clone(),
                        arg_count: args.len(),
                        byref_targets,
                    },
                    line,
                );
            }
            StmtKind::Load(target) => {
                self.compile_expr(target)?;
                self.emit(Op::LoadForm, line);
            }
            StmtKind::Unload(target) => {
                self.compile_expr(target)?;
                self.emit(Op::UnloadForm, line);
            }
            StmtKind::Open {
                path,
                mode,
                file_num,
            } => {
                self.compile_expr(path)?;
                self.compile_expr(file_num)?;
                self.emit(Op::FileOpen { mode: *mode }, line);
            }
            StmtKind::Close(nums) => {
                for n in nums {
                    self.compile_expr(n)?;
                }
                self.emit(Op::FileClose { count: nums.len() }, line);
            }
            StmtKind::PrintFile {
                file_num,
                items,
                trailing_semicolon,
            } => {
                self.compile_expr(file_num)?;
                for it in items {
                    self.compile_expr(it)?;
                }
                self.emit(
                    Op::FilePrint {
                        count: items.len(),
                        trailing_semicolon: *trailing_semicolon,
                    },
                    line,
                );
            }
            StmtKind::WriteFile { file_num, items } => {
                self.compile_expr(file_num)?;
                for it in items {
                    self.compile_expr(it)?;
                }
                self.emit(Op::FileWrite { count: items.len() }, line);
            }
            StmtKind::LineInputFile { file_num, target } => {
                self.compile_expr(file_num)?;
                let tgt = self.expr_to_byref_target(target);
                if matches!(tgt, ByRefTarget::None) {
                    return Err(CompileError::new(
                        &self.file_name,
                        line,
                        1,
                        "Line Input # target must be a variable",
                    ));
                }
                self.emit(Op::FileLineInput { target: tgt }, line);
            }
            StmtKind::InputFile { file_num, targets } => {
                self.compile_expr(file_num)?;
                let mut byrefs = Vec::new();
                for t in targets {
                    let tgt = self.expr_to_byref_target(t);
                    if matches!(tgt, ByRefTarget::None) {
                        return Err(CompileError::new(
                            &self.file_name,
                            line,
                            1,
                            "Input # target must be a variable",
                        ));
                    }
                    byrefs.push(tgt);
                }
                self.emit(Op::FileInput { targets: byrefs }, line);
            }
        }

        let after_stmt = self.code.len();
        if let Op::StmtBoundary { next_stmt_pc, .. } = &mut self.code[boundary_idx] {
            *next_stmt_pc = after_stmt;
        }
        Ok(())
    }

    fn emit_loop_exit(&mut self, kind: LoopKind, line: usize) -> Result<(), CompileError> {
        let j = self.emit(Op::Jump(0), line);
        for (lk, list) in self.loop_exits.iter_mut().rev() {
            if *lk == kind {
                list.push(j);
                return Ok(());
            }
        }
        Err(CompileError::new(
            &self.file_name,
            line,
            1,
            "Exit loop statement outside matching loop",
        ))
    }

    fn resolve_for_var(
        &mut self,
        var: &str,
        line: usize,
    ) -> Result<(Option<usize>, Option<String>), CompileError> {
        let key = var.to_ascii_lowercase();
        if let Some(LocalSlotKind::Local(s)) = self.locals.get(&key) {
            return Ok((Some(*s), None));
        }
        if self.is_module_or_global_var(&key) {
            return Ok((None, Some(var.to_string())));
        }
        if !self.ast.option_explicit {
            let s = self.alloc_local(var);
            return Ok((Some(s), None));
        }
        Err(CompileError::new(
            &self.file_name,
            line,
            1,
            format!("Variable not defined: `{var}`"),
        ))
    }

    fn emit_store_var_slot(&mut self, var_slot: Option<usize>, global_name: Option<String>, line: usize) {
        if let Some(slot) = var_slot {
            self.emit(
                Op::StoreLocal {
                    slot,
                    is_set: false,
                },
                line,
            );
        } else if let Some(name) = global_name {
            self.emit(
                Op::StoreGlobal {
                    name,
                    is_set: false,
                },
                line,
            );
        }
    }

    fn compile_assignment(
        &mut self,
        is_set: bool,
        target: &Expr,
        value: &Expr,
        line: usize,
    ) -> Result<(), CompileError> {
        match &target.kind {
            ExprKind::Ident(name) => {
                let key = name.to_ascii_lowercase();
                if let Some(slot_kind) = self.locals.get(&key).cloned() {
                    self.compile_expr(value)?;
                    match slot_kind {
                        LocalSlotKind::Local(slot) => {
                            self.emit(Op::StoreLocal { slot, is_set }, line);
                        }
                        LocalSlotKind::Static(slot) => {
                            self.emit(Op::StoreStatic { slot, is_set }, line);
                        }
                    }
                    return Ok(());
                }
                if self.control_names.contains(&key) && !is_set {
                    self.emit(Op::LoadGlobal(name.clone()), line);
                    self.compile_expr(value)?;
                    self.emit(
                        Op::StoreMember {
                            member: "__default__".to_string(),
                            is_set: false,
                        },
                        line,
                    );
                    return Ok(());
                }
                if self.is_module_or_global_var(&key)
                    || self.control_names.contains(&key)
                    || self.module_procs.contains(&key)
                    || self.scope.known_procs.contains(&key)
                {
                    self.compile_expr(value)?;
                    self.emit(
                        Op::StoreGlobal {
                            name: name.clone(),
                            is_set,
                        },
                        line,
                    );
                    return Ok(());
                }
                if !self.ast.option_explicit {
                    self.compile_expr(value)?;
                    let slot = self.alloc_local(name);
                    self.emit(Op::StoreLocal { slot, is_set }, line);
                    return Ok(());
                }
                Err(CompileError::new(
                    &self.file_name,
                    line,
                    1,
                    format!("Variable not defined: `{name}`"),
                ))
            }
            ExprKind::WithMember(member) => {
                if self.with_depth == 0 {
                    return Err(CompileError::new(
                        &self.file_name,
                        line,
                        1,
                        "`.Member` used outside `With` block",
                    ));
                }
                self.emit(Op::LoadWith, line);
                self.compile_expr(value)?;
                self.emit(
                    Op::StoreMember {
                        member: member.clone(),
                        is_set,
                    },
                    line,
                );
                Ok(())
            }
            ExprKind::Member { object, member, .. } => {
                self.compile_expr(object)?;
                self.compile_expr(value)?;
                self.emit(
                    Op::StoreMember {
                        member: member.clone(),
                        is_set,
                    },
                    line,
                );
                Ok(())
            }
            ExprKind::CallOrIndex { callee, args } => match &callee.kind {
                ExprKind::Ident(name) => {
                    for a in args {
                        self.compile_call_arg(a, line)?;
                    }
                    self.compile_expr(value)?;
                    let key = name.to_ascii_lowercase();
                    match self.locals.get(&key).cloned() {
                        Some(LocalSlotKind::Local(slot)) => {
                            self.emit(
                                Op::AssignIndexedLocal {
                                    slot,
                                    arg_count: args.len(),
                                    is_set,
                                },
                                line,
                            );
                        }
                        Some(LocalSlotKind::Static(slot)) => {
                            self.emit(
                                Op::AssignIndexedStatic {
                                    slot,
                                    arg_count: args.len(),
                                    is_set,
                                },
                                line,
                            );
                        }
                        None => {
                            if !self.is_module_or_global_var(&key)
                                && !self.control_names.contains(&key)
                                && self.ast.option_explicit
                            {
                                return Err(CompileError::new(
                                    &self.file_name,
                                    line,
                                    1,
                                    format!("Variable not defined: `{name}`"),
                                ));
                            }
                            self.emit(
                                Op::AssignIndexedGlobal {
                                    name: name.clone(),
                                    arg_count: args.len(),
                                    is_set,
                                },
                                line,
                            );
                        }
                    }
                    Ok(())
                }
                ExprKind::Member { object, member, .. } => {
                    self.compile_expr(object)?;
                    for a in args {
                        self.compile_call_arg(a, line)?;
                    }
                    self.compile_expr(value)?;
                    self.emit(
                        Op::AssignIndexedMember {
                            member: member.clone(),
                            arg_count: args.len(),
                            is_set,
                        },
                        line,
                    );
                    Ok(())
                }
                ExprKind::WithMember(member) => {
                    if self.with_depth == 0 {
                        return Err(CompileError::new(
                            &self.file_name,
                            line,
                            1,
                            "`.Member` used outside `With` block",
                        ));
                    }
                    self.emit(Op::LoadWith, line);
                    for a in args {
                        self.compile_call_arg(a, line)?;
                    }
                    self.compile_expr(value)?;
                    self.emit(
                        Op::AssignIndexedMember {
                            member: member.clone(),
                            arg_count: args.len(),
                            is_set,
                        },
                        line,
                    );
                    Ok(())
                }
                _ => Err(CompileError::new(
                    &self.file_name,
                    line,
                    1,
                    "Invalid assignment target",
                )),
            },
            _ => Err(CompileError::new(
                &self.file_name,
                line,
                1,
                "Invalid assignment target",
            )),
        }
    }

    fn is_module_or_global_var(&self, key: &str) -> bool {
        self.module_vars.contains(key) || self.scope.global_vars.contains(key)
    }

    fn expr_to_byref_target(&mut self, expr: &Expr) -> ByRefTarget {
        if let ExprKind::Ident(name) = &expr.kind {
            let key = name.to_ascii_lowercase();
            if let Some(LocalSlotKind::Local(slot)) = self.locals.get(&key) {
                return ByRefTarget::Local(*slot);
            }
            if let Some(LocalSlotKind::Static(slot)) = self.locals.get(&key) {
                return ByRefTarget::Static(*slot);
            }
            if self.module_vars.contains(&key) {
                if matches!(self.owner, ProcOwner::Form(_)) {
                    return ByRefTarget::FormField(name.clone());
                }
                return ByRefTarget::Global(name.clone());
            }
            if self.scope.global_vars.contains(&key) {
                return ByRefTarget::Global(name.clone());
            }
            if !self.ast.option_explicit {
                let slot = self.alloc_local(name);
                return ByRefTarget::Local(slot);
            }
        }
        ByRefTarget::None
    }

    fn compile_call_arg(&mut self, arg: &CallArg, line: usize) -> Result<Option<String>, CompileError> {
        match arg {
            CallArg::Positional(e) => {
                self.compile_expr(e)?;
                Ok(None)
            }
            CallArg::Named(name, e) => {
                self.compile_expr(e)?;
                Ok(Some(name.clone()))
            }
            CallArg::Missing => {
                self.emit(Op::PushConst(ConstValue::Missing), line);
                Ok(None)
            }
        }
    }

    fn compile_expr(&mut self, expr: &Expr) -> Result<(), CompileError> {
        let line = expr.line;
        match &expr.kind {
            ExprKind::Int(n) => {
                self.emit(Op::PushConst(ConstValue::Int(*n)), line);
            }
            ExprKind::Float(f) => {
                self.emit(Op::PushConst(ConstValue::Float(*f)), line);
            }
            ExprKind::String(s) => {
                self.emit(Op::PushConst(ConstValue::String(s.clone())), line);
            }
            ExprKind::Date(d) => {
                self.emit(Op::PushConst(ConstValue::Date(d.clone())), line);
            }
            ExprKind::Bool(b) => {
                self.emit(Op::PushConst(ConstValue::Bool(*b)), line);
            }
            ExprKind::Null => {
                self.emit(Op::PushConst(ConstValue::Null), line);
            }
            ExprKind::Empty => {
                self.emit(Op::PushConst(ConstValue::Empty), line);
            }
            ExprKind::Nothing => {
                self.emit(Op::PushConst(ConstValue::Nothing), line);
            }
            ExprKind::Me => {
                self.emit(Op::LoadMe, line);
            }
            ExprKind::WithMember(member) => {
                if self.with_depth == 0 {
                    return Err(CompileError::new(
                        &self.file_name,
                        line,
                        1,
                        "`.Member` used outside `With` block",
                    ));
                }
                self.emit(Op::LoadWith, line);
                self.emit(
                    Op::LoadMember {
                        member: member.clone(),
                    },
                    line,
                );
            }
            ExprKind::New(ty) => {
                self.emit(Op::NewObject(ty.clone()), line);
            }
            ExprKind::TypeOfIs(inner, ty) => {
                self.compile_expr(inner)?;
                self.emit(Op::TypeOfIs(ty.clone()), line);
            }
            ExprKind::Unary(op, inner) => {
                self.compile_expr(inner)?;
                self.emit(Op::Unary(*op), line);
            }
            ExprKind::Binary(op, lhs, rhs) => {
                self.compile_expr(lhs)?;
                self.compile_expr(rhs)?;
                self.emit(
                    Op::Binary {
                        op: *op,
                        compare_mode: self.ast.option_compare,
                    },
                    line,
                );
            }
            ExprKind::Ident(name) => {
                let key = name.to_ascii_lowercase();
                if let Some(cv) = self
                    .local_consts
                    .get(&key)
                    .or_else(|| self.module_consts.get(&key))
                    .or_else(|| self.scope.global_consts.get(&key))
                {
                    self.emit(Op::PushConst(cv.clone()), line);
                    return Ok(());
                }
                if let Some(&ev) = self.scope.enums.get(&key) {
                    self.emit(Op::PushConst(ConstValue::Int(ev)), line);
                    return Ok(());
                }
                if let Some(cv) = builtin_const_value(&key) {
                    self.emit(Op::PushConst(cv), line);
                    return Ok(());
                }
                if let Some(slot_kind) = self.locals.get(&key).cloned() {
                    match slot_kind {
                        LocalSlotKind::Local(slot) => self.emit(Op::LoadLocal(slot), line),
                        LocalSlotKind::Static(slot) => self.emit(Op::LoadStatic(slot), line),
                    };
                    return Ok(());
                }
                if self.is_module_or_global_var(&key)
                    || self.control_names.contains(&key)
                    || self.scope.form_names.contains(&key)
                    || self.scope.module_names.contains(&key)
                    || is_builtin_object(&key)
                {
                    self.emit(Op::LoadGlobal(name.clone()), line);
                    return Ok(());
                }
                if self.module_procs.contains(&key)
                    || self.scope.known_procs.contains(&key)
                    || is_builtin_func(&key)
                {
                    self.emit(
                        Op::CallNamed {
                            name: name.clone(),
                            arg_count: 0,
                            arg_names: Vec::new(),
                            byref_targets: Vec::new(),
                        },
                        line,
                    );
                    return Ok(());
                }
                if self.file_name == "<immediate>" {
                    self.emit(Op::LoadGlobal(name.clone()), line);
                    return Ok(());
                }
                if !self.ast.option_explicit {
                    let slot = self.alloc_local(name);
                    self.emit(Op::LoadLocal(slot), line);
                    return Ok(());
                }
                return Err(CompileError::new(
                    &self.file_name,
                    line,
                    1,
                    format!("Variable or procedure not defined: `{name}`"),
                ));
            }
            ExprKind::Member { object, member, .. } => {
                if let ExprKind::Ident(obj_name) = &object.kind {
                    let obj_low = obj_name.to_ascii_lowercase();
                    let mem_low = member.to_ascii_lowercase();
                    if !self.locals.contains_key(&obj_low)
                        && !self.is_module_or_global_var(&obj_low)
                        && !self.control_names.contains(&obj_low)
                        && !self.scope.form_names.contains(&obj_low)
                        && !self.scope.module_names.contains(&obj_low)
                        && !is_builtin_object(&obj_low)
                        && let Some(&ev) = self.scope.enums.get(&mem_low)
                    {
                        self.emit(Op::PushConst(ConstValue::Int(ev)), line);
                        return Ok(());
                    }
                }
                self.compile_expr(object)?;
                self.emit(
                    Op::LoadMember {
                        member: member.clone(),
                    },
                    line,
                );
            }
            ExprKind::CallOrIndex { callee, args } => match &callee.kind {
                ExprKind::Ident(name) => {
                    let key = name.to_ascii_lowercase();
                    if let Some(slot_kind) = self.locals.get(&key).cloned() {
                        for a in args {
                            self.compile_call_arg(a, line)?;
                        }
                        match slot_kind {
                            LocalSlotKind::Local(slot) => {
                                self.emit(
                                    Op::IndexLocal {
                                        slot,
                                        arg_count: args.len(),
                                    },
                                    line,
                                );
                            }
                            LocalSlotKind::Static(slot) => {
                                self.emit(
                                    Op::IndexStatic {
                                        slot,
                                        arg_count: args.len(),
                                    },
                                    line,
                                );
                            }
                        }
                        return Ok(());
                    }
                    let mut arg_names = Vec::with_capacity(args.len());
                    let mut targets = Vec::with_capacity(args.len());
                    for a in args {
                        let nm = self.compile_call_arg(a, line)?;
                        arg_names.push(nm);
                        let tgt = match a {
                            CallArg::Positional(e) | CallArg::Named(_, e) => {
                                self.expr_to_byref_target(e)
                            }
                            CallArg::Missing => ByRefTarget::None,
                        };
                        targets.push(tgt);
                    }
                    self.emit(
                        Op::CallNamed {
                            name: name.clone(),
                            arg_count: args.len(),
                            arg_names,
                            byref_targets: targets,
                        },
                        line,
                    );
                }
                ExprKind::Member { object, member, .. } => {
                    self.compile_expr(object)?;
                    let mut arg_names = Vec::with_capacity(args.len());
                    let mut byref_targets = Vec::with_capacity(args.len());
                    for a in args {
                        arg_names.push(self.compile_call_arg(a, line)?);
                        let tgt = match a {
                            CallArg::Positional(e) | CallArg::Named(_, e) => {
                                self.expr_to_byref_target(e)
                            }
                            CallArg::Missing => ByRefTarget::None,
                        };
                        byref_targets.push(tgt);
                    }
                    self.emit(
                        Op::CallMember {
                            member: member.clone(),
                            arg_count: args.len(),
                            arg_names,
                            byref_targets,
                        },
                        line,
                    );
                }
                ExprKind::WithMember(member) => {
                    if self.with_depth == 0 {
                        return Err(CompileError::new(
                            &self.file_name,
                            line,
                            1,
                            "`.Member` used outside `With` block",
                        ));
                    }
                    self.emit(Op::LoadWith, line);
                    let mut arg_names = Vec::with_capacity(args.len());
                    let mut byref_targets = Vec::with_capacity(args.len());
                    for a in args {
                        arg_names.push(self.compile_call_arg(a, line)?);
                        let tgt = match a {
                            CallArg::Positional(e) | CallArg::Named(_, e) => {
                                self.expr_to_byref_target(e)
                            }
                            CallArg::Missing => ByRefTarget::None,
                        };
                        byref_targets.push(tgt);
                    }
                    self.emit(
                        Op::CallMember {
                            member: member.clone(),
                            arg_count: args.len(),
                            arg_names,
                            byref_targets,
                        },
                        line,
                    );
                }
                _ => {
                    return Err(CompileError::new(
                        &self.file_name,
                        line,
                        1,
                        "Unsupported call/index target",
                    ));
                }
            },
            ExprKind::NamedArg { value, .. } => {
                self.compile_expr(value)?;
            }
        }
        Ok(())
    }
}

fn is_builtin_object(low: &str) -> bool {
    matches!(low, "err" | "debug" | "app" | "screen" | "clipboard" | "console")
}

fn is_builtin_func(low: &str) -> bool {
    matches!(
        low,
        "abs"
            | "asc"
            | "atn"
            | "cbool"
            | "cbyte"
            | "ccur"
            | "cdate"
            | "cdbl"
            | "choose"
            | "chr"
            | "chr$"
            | "cint"
            | "clng"
            | "command"
            | "command$"
            | "cos"
            | "createobject"
            | "csng"
            | "cstr"
            | "curdir"
            | "curdir$"
            | "cvar"
            | "date"
            | "date$"
            | "dateadd"
            | "datediff"
            | "datepart"
            | "dateserial"
            | "datevalue"
            | "day"
            | "dir"
            | "dir$"
            | "doevents"
            | "environ"
            | "environ$"
            | "eof"
            | "error"
            | "error$"
            | "exp"
            | "filedatetime"
            | "filelen"
            | "filter"
            | "fix"
            | "format"
            | "format$"
            | "formatcurrency"
            | "formatdatetime"
            | "formatnumber"
            | "formatpercent"
            | "freefile"
            | "hex"
            | "hex$"
            | "hour"
            | "iif"
            | "inputbox"
            | "instr"
            | "instrrev"
            | "int"
            | "isarray"
            | "isdate"
            | "isempty"
            | "iserror"
            | "ismissing"
            | "isnull"
            | "isnumeric"
            | "isobject"
            | "join"
            | "lbound"
            | "lcase"
            | "lcase$"
            | "left"
            | "left$"
            | "len"
            | "lenb"
            | "lof"
            | "log"
            | "ltrim"
            | "ltrim$"
            | "mid"
            | "mid$"
            | "minute"
            | "month"
            | "monthname"
            | "msgbox"
            | "now"
            | "oct"
            | "oct$"
            | "qbcolor"
            | "randomize"
            | "replace"
            | "rgb"
            | "right"
            | "right$"
            | "rnd"
            | "round"
            | "rtrim"
            | "rtrim$"
            | "second"
            | "sgn"
            | "sin"
            | "space"
            | "space$"
            | "split"
            | "sqr"
            | "str"
            | "str$"
            | "strcomp"
            | "string"
            | "string$"
            | "strreverse"
            | "switch"
            | "tab"
            | "tan"
            | "time"
            | "time$"
            | "timer"
            | "timeserial"
            | "timevalue"
            | "trim"
            | "trim$"
            | "typename"
            | "ubound"
            | "ucase"
            | "ucase$"
            | "val"
            | "vartype"
            | "weekday"
            | "weekdayname"
            | "year"
            | "beep"
            | "mkdir"
            | "rmdir"
            | "kill"
            | "name"
            | "array"
    )
}

fn builtin_const_value(low: &str) -> Option<ConstValue> {
    match low {
        "vbcrlf" => Some(ConstValue::String("\r\n".to_string())),
        "vbcr" => Some(ConstValue::String("\r".to_string())),
        "vblf" => Some(ConstValue::String("\n".to_string())),
        "vbnewline" => Some(ConstValue::String("\n".to_string())),
        "vbtab" => Some(ConstValue::String("\t".to_string())),
        "vbnullstring" => Some(ConstValue::String(String::new())),
        "vbnullchar" => Some(ConstValue::String("\0".to_string())),
        // MsgBox buttons & results
        "vbokonly" => Some(ConstValue::Int(0)),
        "vbokcancel" => Some(ConstValue::Int(1)),
        "vbabortretryignore" => Some(ConstValue::Int(2)),
        "vbyesnocancel" => Some(ConstValue::Int(3)),
        "vbyesno" => Some(ConstValue::Int(4)),
        "vbretrycancel" => Some(ConstValue::Int(5)),
        "vbcritical" => Some(ConstValue::Int(16)),
        "vbquestion" => Some(ConstValue::Int(32)),
        "vbexclamation" => Some(ConstValue::Int(48)),
        "vbinformation" => Some(ConstValue::Int(64)),
        "vbok" => Some(ConstValue::Int(1)),
        "vbcancel" => Some(ConstValue::Int(2)),
        "vbabort" => Some(ConstValue::Int(3)),
        "vbretry" => Some(ConstValue::Int(4)),
        "vbignore" => Some(ConstValue::Int(5)),
        "vbyes" => Some(ConstValue::Int(6)),
        "vbno" => Some(ConstValue::Int(7)),
        // Colors (OLE BGR)
        "vbblack" => Some(ConstValue::Int(0x000000)),
        "vbred" => Some(ConstValue::Int(0x0000FF)),
        "vbgreen" => Some(ConstValue::Int(0x00FF00)),
        "vbyellow" => Some(ConstValue::Int(0x00FFFF)),
        "vbblue" => Some(ConstValue::Int(0xFF0000)),
        "vbmagenta" => Some(ConstValue::Int(0xFF00FF)),
        "vbcyan" => Some(ConstValue::Int(0xFFFF00)),
        "vbwhite" => Some(ConstValue::Int(0xFFFFFF)),
        // Compare modes
        "vbbinarycompare" => Some(ConstValue::Int(0)),
        "vbtextcompare" => Some(ConstValue::Int(1)),
        // CheckBox / Alignment / BorderStyle
        "vbunchecked" => Some(ConstValue::Int(0)),
        "vbchecked" => Some(ConstValue::Int(1)),
        "vbgrayed" => Some(ConstValue::Int(2)),
        "vbleftjustify" => Some(ConstValue::Int(0)),
        "vbrightjustify" => Some(ConstValue::Int(1)),
        "vbcenter" => Some(ConstValue::Int(2)),
        // VarType constants
        "vbempty" => Some(ConstValue::Int(0)),
        "vbnull" => Some(ConstValue::Int(1)),
        "vbinteger" => Some(ConstValue::Int(2)),
        "vblong" => Some(ConstValue::Int(3)),
        "vbsingle" => Some(ConstValue::Int(4)),
        "vbdouble" => Some(ConstValue::Int(5)),
        "vbcurrency" => Some(ConstValue::Int(6)),
        "vbdate" => Some(ConstValue::Int(7)),
        "vbstring" => Some(ConstValue::Int(8)),
        "vbobject" => Some(ConstValue::Int(9)),
        "vbboolean" => Some(ConstValue::Int(11)),
        "vbvariant" => Some(ConstValue::Int(12)),
        "vbbyte" => Some(ConstValue::Int(17)),
        "vbarray" => Some(ConstValue::Int(8192)),
        "vbobjecterror" => Some(ConstValue::Int(-2147221504)),
        // QueryUnloadConstants
        "vbformcontrolmenu" => Some(ConstValue::Int(0)),
        "vbformcode" => Some(ConstValue::Int(1)),
        "vbappwindows" => Some(ConstValue::Int(2)),
        "vbapptaskmanager" => Some(ConstValue::Int(3)),
        "vbformmdiform" => Some(ConstValue::Int(4)),
        "vbformowner" => Some(ConstValue::Int(5)),
        // FormShowConstants
        "vbmodeless" => Some(ConstValue::Int(0)),
        "vbmodal" => Some(ConstValue::Int(1)),
        // SHDocVwCtl.WebBrowser ReadyState / CommandStateChange / BrowserNavConstants / RefreshConstants
        "readystate_uninitialized" => Some(ConstValue::Int(0)),
        "readystate_loading" => Some(ConstValue::Int(1)),
        "readystate_loaded" => Some(ConstValue::Int(2)),
        "readystate_interactive" => Some(ConstValue::Int(3)),
        "readystate_complete" => Some(ConstValue::Int(4)),
        "csc_updatecommands" => Some(ConstValue::Int(-1)),
        "csc_navigateforward" => Some(ConstValue::Int(1)),
        "csc_navigateback" => Some(ConstValue::Int(2)),
        "navopeninnewwindow" => Some(ConstValue::Int(1)),
        "navnohistory" => Some(ConstValue::Int(2)),
        "navnoreadfromcache" => Some(ConstValue::Int(4)),
        "navnowritetocache" => Some(ConstValue::Int(8)),
        "navallowautosearch" => Some(ConstValue::Int(16)),
        "navbrowserbar" => Some(ConstValue::Int(32)),
        "navhyperlink" => Some(ConstValue::Int(64)),
        "navenforcerestricted" => Some(ConstValue::Int(128)),
        "refresh_normal" => Some(ConstValue::Int(0)),
        "refresh_ifexpired" => Some(ConstValue::Int(1)),
        "refresh_completely" => Some(ConstValue::Int(3)),
        // Shift & MouseButton masks
        "vbshiftmask" => Some(ConstValue::Int(1)),
        "vbctrlmask" => Some(ConstValue::Int(2)),
        "vbaltmask" => Some(ConstValue::Int(4)),
        "vbleftbutton" => Some(ConstValue::Int(1)),
        "vbrightbutton" => Some(ConstValue::Int(2)),
        "vbmiddlebutton" => Some(ConstValue::Int(4)),
        // KeyCodeConstants
        "vbkeylbutton" => Some(ConstValue::Int(1)),
        "vbkeyrbutton" => Some(ConstValue::Int(2)),
        "vbkeycancel" => Some(ConstValue::Int(3)),
        "vbkeymbutton" => Some(ConstValue::Int(4)),
        "vbkeyback" => Some(ConstValue::Int(8)),
        "vbkeytab" => Some(ConstValue::Int(9)),
        "vbkeyclear" => Some(ConstValue::Int(12)),
        "vbkeyreturn" => Some(ConstValue::Int(13)),
        "vbkeyshift" => Some(ConstValue::Int(16)),
        "vbkeycontrol" => Some(ConstValue::Int(17)),
        "vbkeymenu" => Some(ConstValue::Int(18)),
        "vbkeypause" => Some(ConstValue::Int(19)),
        "vbkeycapital" => Some(ConstValue::Int(20)),
        "vbkeyescape" => Some(ConstValue::Int(27)),
        "vbkeyspace" => Some(ConstValue::Int(32)),
        "vbkeypageup" => Some(ConstValue::Int(33)),
        "vbkeypagedown" => Some(ConstValue::Int(34)),
        "vbkeyend" => Some(ConstValue::Int(35)),
        "vbkeyhome" => Some(ConstValue::Int(36)),
        "vbkeyleft" => Some(ConstValue::Int(37)),
        "vbkeyup" => Some(ConstValue::Int(38)),
        "vbkeyright" => Some(ConstValue::Int(39)),
        "vbkeydown" => Some(ConstValue::Int(40)),
        "vbkeyselect" => Some(ConstValue::Int(41)),
        "vbkeyprint" => Some(ConstValue::Int(42)),
        "vbkeyexecute" => Some(ConstValue::Int(43)),
        "vbkeysnapshot" => Some(ConstValue::Int(44)),
        "vbkeyinsert" => Some(ConstValue::Int(45)),
        "vbkeydelete" => Some(ConstValue::Int(46)),
        "vbkeyhelp" => Some(ConstValue::Int(47)),
        "vbkey0" => Some(ConstValue::Int(48)),
        "vbkey1" => Some(ConstValue::Int(49)),
        "vbkey2" => Some(ConstValue::Int(50)),
        "vbkey3" => Some(ConstValue::Int(51)),
        "vbkey4" => Some(ConstValue::Int(52)),
        "vbkey5" => Some(ConstValue::Int(53)),
        "vbkey6" => Some(ConstValue::Int(54)),
        "vbkey7" => Some(ConstValue::Int(55)),
        "vbkey8" => Some(ConstValue::Int(56)),
        "vbkey9" => Some(ConstValue::Int(57)),
        "vbkeya" => Some(ConstValue::Int(65)),
        "vbkeyb" => Some(ConstValue::Int(66)),
        "vbkeyc" => Some(ConstValue::Int(67)),
        "vbkeyd" => Some(ConstValue::Int(68)),
        "vbkeye" => Some(ConstValue::Int(69)),
        "vbkeyf" => Some(ConstValue::Int(70)),
        "vbkeyg" => Some(ConstValue::Int(71)),
        "vbkeyh" => Some(ConstValue::Int(72)),
        "vbkeyi" => Some(ConstValue::Int(73)),
        "vbkeyj" => Some(ConstValue::Int(74)),
        "vbkeyk" => Some(ConstValue::Int(75)),
        "vbkeyl" => Some(ConstValue::Int(76)),
        "vbkeym" => Some(ConstValue::Int(77)),
        "vbkeyn" => Some(ConstValue::Int(78)),
        "vbkeyo" => Some(ConstValue::Int(79)),
        "vbkeyp" => Some(ConstValue::Int(80)),
        "vbkeyq" => Some(ConstValue::Int(81)),
        "vbkeyr" => Some(ConstValue::Int(82)),
        "vbkeys" => Some(ConstValue::Int(83)),
        "vbkeyt" => Some(ConstValue::Int(84)),
        "vbkeyu" => Some(ConstValue::Int(85)),
        "vbkeyv" => Some(ConstValue::Int(86)),
        "vbkeyw" => Some(ConstValue::Int(87)),
        "vbkeyx" => Some(ConstValue::Int(88)),
        "vbkeyy" => Some(ConstValue::Int(89)),
        "vbkeyz" => Some(ConstValue::Int(90)),
        "vbkeynumpad0" => Some(ConstValue::Int(96)),
        "vbkeynumpad1" => Some(ConstValue::Int(97)),
        "vbkeynumpad2" => Some(ConstValue::Int(98)),
        "vbkeynumpad3" => Some(ConstValue::Int(99)),
        "vbkeynumpad4" => Some(ConstValue::Int(100)),
        "vbkeynumpad5" => Some(ConstValue::Int(101)),
        "vbkeynumpad6" => Some(ConstValue::Int(102)),
        "vbkeynumpad7" => Some(ConstValue::Int(103)),
        "vbkeynumpad8" => Some(ConstValue::Int(104)),
        "vbkeynumpad9" => Some(ConstValue::Int(105)),
        "vbkeymultiply" => Some(ConstValue::Int(106)),
        "vbkeyadd" => Some(ConstValue::Int(107)),
        "vbkeyseparator" => Some(ConstValue::Int(108)),
        "vbkeysubtract" => Some(ConstValue::Int(109)),
        "vbkeydecimal" => Some(ConstValue::Int(110)),
        "vbkeydivide" => Some(ConstValue::Int(111)),
        "vbkeyf1" => Some(ConstValue::Int(112)),
        "vbkeyf2" => Some(ConstValue::Int(113)),
        "vbkeyf3" => Some(ConstValue::Int(114)),
        "vbkeyf4" => Some(ConstValue::Int(115)),
        "vbkeyf5" => Some(ConstValue::Int(116)),
        "vbkeyf6" => Some(ConstValue::Int(117)),
        "vbkeyf7" => Some(ConstValue::Int(118)),
        "vbkeyf8" => Some(ConstValue::Int(119)),
        "vbkeyf9" => Some(ConstValue::Int(120)),
        "vbkeyf10" => Some(ConstValue::Int(121)),
        "vbkeyf11" => Some(ConstValue::Int(122)),
        "vbkeyf12" => Some(ConstValue::Int(123)),
        // Inet Constants (MSINET)
        "icnone" => Some(ConstValue::Int(0)),
        "ichostresolvinghost" => Some(ConstValue::Int(1)),
        "ichostresolved" => Some(ConstValue::Int(2)),
        "icconnecting" => Some(ConstValue::Int(3)),
        "icconnected" => Some(ConstValue::Int(4)),
        "icrequesting" => Some(ConstValue::Int(5)),
        "icrequestsent" => Some(ConstValue::Int(6)),
        "icreceivingresponse" => Some(ConstValue::Int(7)),
        "icresponsereceived" => Some(ConstValue::Int(8)),
        "icdisconnecting" => Some(ConstValue::Int(9)),
        "icdisconnected" => Some(ConstValue::Int(10)),
        "icerror" => Some(ConstValue::Int(11)),
        "icresponsecompleted" => Some(ConstValue::Int(12)),
        "icstring" => Some(ConstValue::Int(0)),
        "icbytearray" => Some(ConstValue::Int(1)),
        "icdefault" => Some(ConstValue::Int(0)),
        "icftp" => Some(ConstValue::Int(1)),
        "ichttp" => Some(ConstValue::Int(4)),
        "ichttps" => Some(ConstValue::Int(5)),
        "icusedefault" => Some(ConstValue::Int(0)),
        "icdirect" => Some(ConstValue::Int(1)),
        "icnamedproxy" => Some(ConstValue::Int(2)),
        // Winsock Constants
        "sckclosed" => Some(ConstValue::Int(0)),
        "sckopen" => Some(ConstValue::Int(1)),
        "scklistening" => Some(ConstValue::Int(2)),
        "sckconnectionpending" => Some(ConstValue::Int(3)),
        "sckresolvinghost" => Some(ConstValue::Int(4)),
        "sckhostresolved" => Some(ConstValue::Int(5)),
        "sckconnecting" => Some(ConstValue::Int(6)),
        "sckconnected" => Some(ConstValue::Int(7)),
        "sckclosing" => Some(ConstValue::Int(8)),
        "sckerror" => Some(ConstValue::Int(9)),
        "scktcpprotocol" => Some(ConstValue::Int(0)),
        "sckudpprotocol" => Some(ConstValue::Int(1)),
        // Common Controls / Grids / Dialogs
        "lvwicon" => Some(ConstValue::Int(0)),
        "lvwsmallicon" => Some(ConstValue::Int(1)),
        "lvwlist" => Some(ConstValue::Int(2)),
        "lvwreport" => Some(ConstValue::Int(3)),
        "tvwfirst" => Some(ConstValue::Int(0)),
        "tvwlast" => Some(ConstValue::Int(1)),
        "tvwnext" => Some(ConstValue::Int(2)),
        "tvwprevious" => Some(ConstValue::Int(3)),
        "tvwchild" => Some(ConstValue::Int(4)),
        "sbrnormal" => Some(ConstValue::Int(0)),
        "sbrsimple" => Some(ConstValue::Int(1)),
        "cchorizontal" => Some(ConstValue::Int(0)),
        "ccvertical" => Some(ConstValue::Int(1)),
        "ccstandard" => Some(ConstValue::Int(0)),
        "ccsmooth" => Some(ConstValue::Int(1)),
        "cdlcancel" => Some(ConstValue::Int(32755)),
        // Data / DAO / ADO Constants
        "vbdataactioncancel" => Some(ConstValue::Int(0)),
        "vbdataactionmovefirst" => Some(ConstValue::Int(1)),
        "vbdataactionmoveprevious" => Some(ConstValue::Int(2)),
        "vbdataactionmovenext" => Some(ConstValue::Int(3)),
        "vbdataactionmovelast" => Some(ConstValue::Int(4)),
        "vbdataactionaddnew" => Some(ConstValue::Int(5)),
        "vbdataactionupdate" => Some(ConstValue::Int(6)),
        "vbdataactiondelete" => Some(ConstValue::Int(7)),
        "vbdataactionfind" => Some(ConstValue::Int(8)),
        "vbdataactionbookmark" => Some(ConstValue::Int(9)),
        "vbdataactionclose" => Some(ConstValue::Int(10)),
        "vbdataactionunload" => Some(ConstValue::Int(11)),
        "vbdataerrcontinue" => Some(ConstValue::Int(0)),
        "vbdataerrdisplay" => Some(ConstValue::Int(1)),
        "dbeditnone" => Some(ConstValue::Int(0)),
        "dbeditinprogress" => Some(ConstValue::Int(1)),
        "dbeditadd" => Some(ConstValue::Int(2)),
        _ => None,
    }
}
