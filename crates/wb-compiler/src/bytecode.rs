use serde::{Deserialize, Serialize};
use wb_syntax::ast::{BinOp, CompareMode, FileOpenMode, ProcKind, UnaryOp};
use wb_syntax::FormDef;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StartupTarget {
    Form(String),
    SubMain,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConstValue {
    Empty,
    Null,
    Nothing,
    Missing,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Date(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum VarTypeSpec {
    Variant,
    Boolean,
    Byte,
    Integer,
    Long,
    Single,
    Double,
    Currency,
    Date,
    String(Option<usize>),
    Object,
    Named(String), // UDT, Class, Form, or Control
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamDef {
    pub name: String,
    pub slot: usize,
    pub by_ref: bool,
    pub is_optional: bool,
    pub is_param_array: bool,
    pub is_array: bool,
    pub ty: VarTypeSpec,
    pub default_pc: Option<usize>, // inline const/default evaluation or None
    pub default_const: Option<ConstValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcOwner {
    Module(String),
    Form(String),
    Class(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorHandlerTarget {
    Zero,
    ResumeNext,
    Pc(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ByRefTarget {
    None,
    Local(usize),
    Static(usize),
    Global(String),
    FormField(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrayDimSpec {
    pub has_lower: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Op {
    /// Marks statement boundary for exact `On Error Resume Next` / `Resume` / `Resume Next`.
    StmtBoundary {
        line: usize,
        next_stmt_pc: usize,
    },
    PushConst(ConstValue),
    Pop,
    Dup,

    LoadLocal(usize),
    StoreLocal {
        slot: usize,
        is_set: bool,
    },
    LoadStatic(usize),
    StoreStatic {
        slot: usize,
        is_set: bool,
    },
    LoadGlobal(String),
    StoreGlobal {
        name: String,
        is_set: bool,
    },
    LoadMe,
    LoadWith,
    PushWith,
    PopWith,

    LoadMember {
        member: String,
    },
    StoreMember {
        member: String,
        is_set: bool,
    },

    NewObject(String),
    TypeOfIs(String),

    InitVar {
        slot: usize,
        is_static: bool,
        is_global: bool,
        global_name: Option<String>,
        ty: VarTypeSpec,
        is_new: bool,
    },
    AllocArray {
        slot: usize,
        is_static: bool,
        is_global: bool,
        global_name: Option<String>,
        preserve: bool,
        dims: Vec<ArrayDimSpec>,
        ty: VarTypeSpec,
        option_base: i64,
    },
    EraseVar {
        slot: Option<usize>,
        global_name: Option<String>,
    },

    Unary(UnaryOp),
    Binary {
        op: BinOp,
        compare_mode: CompareMode,
    },
    /// Pops `rhs` and `lhs`, compares using VB6 `Select Case` semantics (returns Bool).
    CaseRangeTest {
        compare_mode: CompareMode,
    },

    Jump(usize),
    JumpIfFalse(usize),
    JumpIfTrue(usize),
    GoSub(usize),
    ReturnFromGoSub,

    SetErrorHandler(ErrorHandlerTarget),
    ResumeRetry,
    ResumeNextStmt,
    ResumePc(usize),

    CallNamed {
        name: String,
        arg_count: usize,
        arg_names: Vec<Option<String>>,
        byref_targets: Vec<ByRefTarget>,
    },
    IndexLocal {
        slot: usize,
        arg_count: usize,
    },
    IndexStatic {
        slot: usize,
        arg_count: usize,
    },
    CallMember {
        member: String,
        arg_count: usize,
        arg_names: Vec<Option<String>>,
        byref_targets: Vec<ByRefTarget>,
    },
    AssignIndexedLocal {
        slot: usize,
        arg_count: usize,
        is_set: bool,
    },
    AssignIndexedStatic {
        slot: usize,
        arg_count: usize,
        is_set: bool,
    },
    AssignIndexedGlobal {
        name: String,
        arg_count: usize,
        is_set: bool,
    },
    AssignIndexedMember {
        member: String,
        arg_count: usize,
        is_set: bool,
    },

    ForEachInit {
        elem_slot: usize,
        iter_slot: usize,
        end_pc: usize,
    },
    ForEachStep {
        elem_slot: usize,
        iter_slot: usize,
        body_pc: usize,
        end_pc: usize,
    },
    ForStepCheck {
        var_slot: Option<usize>,
        global_name: Option<String>,
        end_slot: usize,
        step_slot: usize,
        exit_pc: usize,
    },
    ForAdvance {
        var_slot: Option<usize>,
        global_name: Option<String>,
        step_slot: usize,
        check_pc: usize,
    },

    LoadForm,
    UnloadForm,
    RaiseEvent {
        name: String,
        arg_count: usize,
        byref_targets: Vec<ByRefTarget>,
    },
    EndProgram,
    ReturnProc,

    FileOpen {
        mode: FileOpenMode,
    },
    FileClose {
        count: usize,
    },
    FilePrint {
        count: usize,
        trailing_semicolon: bool,
    },
    FileWrite {
        count: usize,
    },
    FileLineInput {
        target: ByRefTarget,
    },
    FileInput {
        targets: Vec<ByRefTarget>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledProc {
    pub id: usize,
    pub owner: ProcOwner,
    pub name: String,
    pub kind: ProcKind,
    pub is_public: bool,
    pub params: Vec<ParamDef>,
    pub return_slot: Option<usize>,
    pub return_type: VarTypeSpec,
    pub local_count: usize,
    pub local_inits: Vec<(usize, VarTypeSpec, bool)>,
    pub static_base: usize,
    pub static_count: usize,
    pub option_compare: CompareMode,
    pub option_base: i64,
    pub code: Vec<Op>,
    pub lines: Vec<usize>,
    pub file_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledVarDef {
    pub name: String,
    pub is_public: bool,
    pub ty: VarTypeSpec,
    pub is_new: bool,
    pub with_events: bool,
    pub is_dynamic_array: bool,
    pub dims: Vec<(Option<i64>, i64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledEventDef {
    pub name: String,
    pub params: Vec<ParamDef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledUdtField {
    pub name: String,
    pub ty: VarTypeSpec,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledUdt {
    pub name: String,
    pub fields: Vec<CompiledUdtField>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledModule {
    pub name: String,
    pub vars: Vec<CompiledVarDef>,
    pub consts: Vec<(String, ConstValue)>,
    pub proc_ids: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledClass {
    pub name: String,
    pub fields: Vec<CompiledVarDef>,
    pub consts: Vec<(String, ConstValue)>,
    pub events: Vec<CompiledEventDef>,
    pub proc_ids: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledForm {
    pub form: FormDef,
    pub fields: Vec<CompiledVarDef>,
    pub consts: Vec<(String, ConstValue)>,
    pub events: Vec<CompiledEventDef>,
    pub proc_ids: Vec<usize>,
}

/// Complete compiled Wolf Basic application payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgramBundle {
    pub project_name: String,
    pub project_title: String,
    #[serde(default)]
    pub is_console: bool,
    pub startup: StartupTarget,
    pub forms: Vec<CompiledForm>,
    pub modules: Vec<CompiledModule>,
    pub classes: Vec<CompiledClass>,
    pub udts: Vec<CompiledUdt>,
    pub enums: Vec<(String, i64)>,
    pub procs: Vec<CompiledProc>,
    pub total_static_slots: usize,
}
