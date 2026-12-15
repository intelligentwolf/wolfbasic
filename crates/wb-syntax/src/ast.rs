use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Visibility {
    Public,
    Private,
    Friend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompareMode {
    Binary,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeRef {
    pub name: String,
    pub is_new: bool,
    pub fixed_len: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArrayBound {
    pub lower: Option<Expr>,
    pub upper: Expr,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VarDeclItem {
    pub name: String,
    pub dimensions: Option<Vec<ArrayBound>>, // Some(vec![]) = dynamic array `a()`
    pub ty: Option<TypeRef>,
    pub with_events: bool,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConstDecl {
    pub visibility: Visibility,
    pub name: String,
    pub ty: Option<TypeRef>,
    pub value: Expr,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UdtField {
    pub name: String,
    pub dimensions: Option<Vec<ArrayBound>>,
    pub ty: TypeRef,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UdtDecl {
    pub visibility: Visibility,
    pub name: String,
    pub fields: Vec<UdtField>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnumMember {
    pub name: String,
    pub value: Option<Expr>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnumDecl {
    pub visibility: Visibility,
    pub name: String,
    pub members: Vec<EnumMember>,
    pub line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamPassing {
    ByRef,
    ByVal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamDecl {
    pub name: String,
    pub passing: ParamPassing,
    pub is_optional: bool,
    pub is_param_array: bool,
    pub is_array: bool,
    pub ty: Option<TypeRef>,
    pub default_value: Option<Expr>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcKind {
    Sub,
    Function,
    PropertyGet,
    PropertyLet,
    PropertySet,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcDecl {
    pub visibility: Visibility,
    pub is_static: bool,
    pub kind: ProcKind,
    pub name: String,
    pub params: Vec<ParamDecl>,
    pub return_type: Option<TypeRef>,
    pub body: Vec<Stmt>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleAst {
    pub option_explicit: bool,
    pub option_base: i64,
    pub option_compare: CompareMode,
    pub vars: Vec<(Visibility, bool, Vec<VarDeclItem>)>, // (vis, is_static, items)
    pub consts: Vec<ConstDecl>,
    pub types: Vec<UdtDecl>,
    pub enums: Vec<EnumDecl>,
    pub events: Vec<(Visibility, String, Vec<ParamDecl>)>,
    pub procs: Vec<ProcDecl>,
}

impl Default for ModuleAst {
    fn default() -> Self {
        Self {
            option_explicit: false,
            option_base: 0,
            option_compare: CompareMode::Binary,
            vars: Vec::new(),
            consts: Vec::new(),
            types: Vec::new(),
            enums: Vec::new(),
            events: Vec::new(),
            procs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stmt {
    pub line: usize,
    pub kind: StmtKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExitTarget {
    Sub,
    Function,
    Property,
    For,
    Do,
    While,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorAction {
    GoToLabel(u32), // placeholder, see ErrorHandlerSpec
    ResumeNext,
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorHandlerSpec {
    Label(String),
    Zero,
    ResumeNext,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResumeTarget {
    Retry,
    Next,
    Label(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileOpenMode {
    Input,
    Output,
    Append,
    Binary,
    Random,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CasePattern {
    Value(Expr),
    Range(Expr, Expr),
    Is(BinOp, Expr),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseArm {
    pub patterns: Vec<CasePattern>, // empty = Case Else
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StmtKind {
    Label(String),
    Dim {
        is_static: bool,
        items: Vec<VarDeclItem>,
    },
    Const(ConstDecl),
    ReDim {
        preserve: bool,
        items: Vec<VarDeclItem>,
    },
    Erase(Vec<String>),
    Assign {
        is_set: bool,
        target: Expr,
        value: Expr,
    },
    ExprCall(Expr),
    If {
        branches: Vec<(Expr, Vec<Stmt>)>,
        else_body: Vec<Stmt>,
    },
    SelectCase {
        scrutinee: Expr,
        arms: Vec<CaseArm>,
    },
    For {
        var: String,
        start: Expr,
        end: Expr,
        step: Option<Expr>,
        body: Vec<Stmt>,
    },
    ForEach {
        var: String,
        iterable: Expr,
        body: Vec<Stmt>,
    },
    DoLoop {
        cond_at_start: bool,
        is_until: bool,
        cond: Option<Expr>,
        body: Vec<Stmt>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    With {
        target: Expr,
        body: Vec<Stmt>,
    },
    GoTo(String),
    GoSub(String),
    Return,
    OnError(ErrorHandlerSpec),
    Resume(ResumeTarget),
    Exit(ExitTarget),
    End,
    RaiseEvent {
        name: String,
        args: Vec<Expr>,
    },
    Load(Expr),
    Unload(Expr),
    Open {
        path: Expr,
        mode: FileOpenMode,
        file_num: Expr,
    },
    Close(Vec<Expr>),
    PrintFile {
        file_num: Expr,
        items: Vec<Expr>,
        trailing_semicolon: bool,
    },
    WriteFile {
        file_num: Expr,
        items: Vec<Expr>,
    },
    LineInputFile {
        file_num: Expr,
        target: Expr,
    },
    InputFile {
        file_num: Expr,
        targets: Vec<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Expr {
    pub line: usize,
    pub kind: ExprKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    Neg,
    Pos,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinOp {
    Pow,
    Mul,
    Div,
    IntDiv,
    Mod,
    Add,
    Sub,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Is,
    Like,
    And,
    Or,
    Xor,
    Eqv,
    Imp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CallArg {
    Positional(Expr),
    Named(String, Expr),
    Missing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    String(String),
    Date(String),
    Bool(bool),
    Null,
    Empty,
    Nothing,
    Me,
    Ident(String),
    WithMember(String),
    New(String),
    TypeOfIs(Box<Expr>, String),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Member {
        object: Box<Expr>,
        member: String,
        is_bang: bool,
    },
    CallOrIndex {
        callee: Box<Expr>,
        args: Vec<CallArg>,
    },
    NamedArg {
        name: String,
        value: Box<Expr>,
    },
}
