use crate::error::SyntaxError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TokenKind {
    Ident(String),
    Keyword(Keyword),
    IntLit(i64),
    FloatLit(f64),
    StringLit(String),
    DateLit(String),
    Newline,
    Colon,     // :
    Comma,     // ,
    Semicolon, // ;
    Dot,       // .
    Bang,      // !
    Hash,      // #
    LParen,    // (
    RParen,    // )
    Plus,      // +
    Minus,     // -
    Star,      // *
    Slash,     // /
    Backslash, // \
    Caret,     // ^
    Amp,       // &
    Eq,        // =
    Ne,        // <>
    Lt,        // <
    Le,        // <=
    Gt,        // >
    Ge,        // >=
    Eof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Keyword {
    Option,
    Explicit,
    Base,
    Compare,
    Binary,
    Text,
    Public,
    Private,
    Global,
    Friend,
    Dim,
    Static,
    Const,
    ReDim,
    Preserve,
    Erase,
    As,
    New,
    Type,
    Enum,
    Event,
    Sub,
    Function,
    Property,
    Get,
    Let,
    Set,
    ByVal,
    ByRef,
    Optional,
    ParamArray,
    End,
    Exit,
    Call,
    If,
    Then,
    Else,
    ElseIf,
    Select,
    Case,
    To,
    Is,
    For,
    Each,
    In,
    Step,
    Next,
    Do,
    While,
    Until,
    Loop,
    Wend,
    With,
    GoTo,
    GoSub,
    Return,
    On,
    Error,
    Resume,
    RaiseEvent,
    Load,
    Unload,
    Open,
    Close,
    Print,
    Write,
    Input,
    Line,
    Output,
    Append,
    Random,
    Access,
    Read,
    Shared,
    Lock,
    And,
    Or,
    Xor,
    Not,
    Eqv,
    Imp,
    Mod,
    Like,
    True,
    False,
    Null,
    Empty,
    Nothing,
    Me,
    TypeOf,
    AddressOf,
    WithEvents,
}

impl Keyword {
    pub fn from_ident(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "option" => Some(Self::Option),
            "explicit" => Some(Self::Explicit),
            "base" => Some(Self::Base),
            "compare" => Some(Self::Compare),
            "binary" => Some(Self::Binary),
            "text" => Some(Self::Text),
            "public" => Some(Self::Public),
            "private" => Some(Self::Private),
            "global" => Some(Self::Global),
            "friend" => Some(Self::Friend),
            "dim" => Some(Self::Dim),
            "static" => Some(Self::Static),
            "const" => Some(Self::Const),
            "redim" => Some(Self::ReDim),
            "preserve" => Some(Self::Preserve),
            "erase" => Some(Self::Erase),
            "as" => Some(Self::As),
            "new" => Some(Self::New),
            "type" => Some(Self::Type),
            "enum" => Some(Self::Enum),
            "event" => Some(Self::Event),
            "sub" => Some(Self::Sub),
            "function" => Some(Self::Function),
            "property" => Some(Self::Property),
            "get" => Some(Self::Get),
            "let" => Some(Self::Let),
            "set" => Some(Self::Set),
            "byval" => Some(Self::ByVal),
            "byref" => Some(Self::ByRef),
            "optional" => Some(Self::Optional),
            "paramarray" => Some(Self::ParamArray),
            "end" => Some(Self::End),
            "exit" => Some(Self::Exit),
            "call" => Some(Self::Call),
            "if" => Some(Self::If),
            "then" => Some(Self::Then),
            "else" => Some(Self::Else),
            "elseif" => Some(Self::ElseIf),
            "select" => Some(Self::Select),
            "case" => Some(Self::Case),
            "to" => Some(Self::To),
            "is" => Some(Self::Is),
            "for" => Some(Self::For),
            "each" => Some(Self::Each),
            "in" => Some(Self::In),
            "step" => Some(Self::Step),
            "next" => Some(Self::Next),
            "do" => Some(Self::Do),
            "while" => Some(Self::While),
            "until" => Some(Self::Until),
            "loop" => Some(Self::Loop),
            "wend" => Some(Self::Wend),
            "with" => Some(Self::With),
            "goto" => Some(Self::GoTo),
            "gosub" => Some(Self::GoSub),
            "return" => Some(Self::Return),
            "on" => Some(Self::On),
            "error" => Some(Self::Error),
            "resume" => Some(Self::Resume),
            "raiseevent" => Some(Self::RaiseEvent),
            "load" => Some(Self::Load),
            "unload" => Some(Self::Unload),
            "open" => Some(Self::Open),
            "close" => Some(Self::Close),
            "print" => Some(Self::Print),
            "write" => Some(Self::Write),
            "input" => Some(Self::Input),
            "line" => Some(Self::Line),
            "output" => Some(Self::Output),
            "append" => Some(Self::Append),
            "random" => Some(Self::Random),
            "access" => Some(Self::Access),
            "read" => Some(Self::Read),
            "shared" => Some(Self::Shared),
            "lock" => Some(Self::Lock),
            "and" => Some(Self::And),
            "or" => Some(Self::Or),
            "xor" => Some(Self::Xor),
            "not" => Some(Self::Not),
            "eqv" => Some(Self::Eqv),
            "imp" => Some(Self::Imp),
            "mod" => Some(Self::Mod),
            "like" => Some(Self::Like),
            "true" => Some(Self::True),
            "false" => Some(Self::False),
            "null" => Some(Self::Null),
            "empty" => Some(Self::Empty),
            "nothing" => Some(Self::Nothing),
            "me" => Some(Self::Me),
            "typeof" => Some(Self::TypeOf),
            "addressof" => Some(Self::AddressOf),
            "withevents" => Some(Self::WithEvents),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Option => "Option",
            Self::Explicit => "Explicit",
            Self::Base => "Base",
            Self::Compare => "Compare",
            Self::Binary => "Binary",
            Self::Text => "Text",
            Self::Public => "Public",
            Self::Private => "Private",
            Self::Global => "Global",
            Self::Friend => "Friend",
            Self::Dim => "Dim",
            Self::Static => "Static",
            Self::Const => "Const",
            Self::ReDim => "ReDim",
            Self::Preserve => "Preserve",
            Self::Erase => "Erase",
            Self::As => "As",
            Self::New => "New",
            Self::Type => "Type",
            Self::Enum => "Enum",
            Self::Event => "Event",
            Self::Sub => "Sub",
            Self::Function => "Function",
            Self::Property => "Property",
            Self::Get => "Get",
            Self::Let => "Let",
            Self::Set => "Set",
            Self::ByVal => "ByVal",
            Self::ByRef => "ByRef",
            Self::Optional => "Optional",
            Self::ParamArray => "ParamArray",
            Self::End => "End",
            Self::Exit => "Exit",
            Self::Call => "Call",
            Self::If => "If",
            Self::Then => "Then",
            Self::Else => "Else",
            Self::ElseIf => "ElseIf",
            Self::Select => "Select",
            Self::Case => "Case",
            Self::To => "To",
            Self::Is => "Is",
            Self::For => "For",
            Self::Each => "Each",
            Self::In => "In",
            Self::Step => "Step",
            Self::Next => "Next",
            Self::Do => "Do",
            Self::While => "While",
            Self::Until => "Until",
            Self::Loop => "Loop",
            Self::Wend => "Wend",
            Self::With => "With",
            Self::GoTo => "GoTo",
            Self::GoSub => "GoSub",
            Self::Return => "Return",
            Self::On => "On",
            Self::Error => "Error",
            Self::Resume => "Resume",
            Self::RaiseEvent => "RaiseEvent",
            Self::Load => "Load",
            Self::Unload => "Unload",
            Self::Open => "Open",
            Self::Close => "Close",
            Self::Print => "Print",
            Self::Write => "Write",
            Self::Input => "Input",
            Self::Line => "Line",
            Self::Output => "Output",
            Self::Append => "Append",
            Self::Random => "Random",
            Self::Access => "Access",
            Self::Read => "Read",
            Self::Shared => "Shared",
            Self::Lock => "Lock",
            Self::And => "And",
            Self::Or => "Or",
            Self::Xor => "Xor",
            Self::Not => "Not",
            Self::Eqv => "Eqv",
            Self::Imp => "Imp",
            Self::Mod => "Mod",
            Self::Like => "Like",
            Self::True => "True",
            Self::False => "False",
            Self::Null => "Null",
            Self::Empty => "Empty",
            Self::Nothing => "Nothing",
            Self::Me => "Me",
            Self::TypeOf => "TypeOf",
            Self::AddressOf => "AddressOf",
            Self::WithEvents => "WithEvents",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub lexeme: String,
    pub line: usize,
    pub col: usize,
}

pub fn tokenize(src: &str, file_name: &str, start_line: usize) -> Result<Vec<Token>, SyntaxError> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    let mut line = start_line;
    let mut col = 1usize;
    let mut tokens = Vec::new();
    let mut at_stmt_start = true;

    while i < chars.len() {
        let ch = chars[i];

        if ch == '\r' {
            i += 1;
            continue;
        }
        if ch == '\n' {
            tokens.push(Token {
                kind: TokenKind::Newline,
                lexeme: "\n".to_string(),
                line,
                col,
            });
            i += 1;
            line += 1;
            col = 1;
            at_stmt_start = true;
            continue;
        }
        if ch == ' ' || ch == '\t' {
            i += 1;
            col += 1;
            continue;
        }

        // Line continuation: `_` preceded by whitespace (or at start) followed by optional spaces + comment/newline
        if ch == '_'
            && (i == 0 || chars[i - 1].is_whitespace())
            && is_line_continuation(&chars, i + 1)
        {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            if i < chars.len() && chars[i] == '\n' {
                i += 1;
                line += 1;
                col = 1;
            }
            continue;
        }

        // Single-quote comment
        if ch == '\'' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }

        // String literal
        if ch == '"' {
            let start_col = col;
            let start_l = line;
            i += 1;
            col += 1;
            let mut val = String::new();
            let mut closed = false;
            while i < chars.len() {
                if chars[i] == '\n' {
                    break;
                }
                if chars[i] == '"' {
                    if i + 1 < chars.len() && chars[i + 1] == '"' {
                        val.push('"');
                        i += 2;
                        col += 2;
                        continue;
                    }
                    i += 1;
                    col += 1;
                    closed = true;
                    break;
                }
                val.push(chars[i]);
                i += 1;
                col += 1;
            }
            if !closed {
                return Err(SyntaxError::new(
                    file_name,
                    start_l,
                    start_col,
                    "Unterminated string literal",
                ));
            }
            tokens.push(Token {
                kind: TokenKind::StringLit(val.clone()),
                lexeme: val,
                line: start_l,
                col: start_col,
            });
            at_stmt_start = false;
            continue;
        }

        // `#` can be a file number prefix (`#1`) OR a date literal (`#2026-12-11#`)
        if ch == '#' {
            if let Some((date_str, next_i, consumed_cols)) = try_lex_date_literal(&chars, i) {
                tokens.push(Token {
                    kind: TokenKind::DateLit(date_str.clone()),
                    lexeme: format!("#{date_str}#"),
                    line,
                    col,
                });
                i = next_i;
                col += consumed_cols;
                at_stmt_start = false;
                continue;
            }
            tokens.push(Token {
                kind: TokenKind::Hash,
                lexeme: "#".to_string(),
                line,
                col,
            });
            i += 1;
            col += 1;
            at_stmt_start = false;
            continue;
        }

        // `&H` hex or `&O` octal or `&` concat
        if ch == '&' {
            if i + 1 < chars.len() && (chars[i + 1] == 'H' || chars[i + 1] == 'h') {
                let start_col = col;
                i += 2;
                col += 2;
                let mut digits = String::new();
                while i < chars.len() && chars[i].is_ascii_hexdigit() {
                    digits.push(chars[i]);
                    i += 1;
                    col += 1;
                }
                if i < chars.len() && (chars[i] == '&' || chars[i] == '%') {
                    i += 1;
                    col += 1;
                }
                if digits.is_empty() {
                    return Err(SyntaxError::new(
                        file_name,
                        line,
                        start_col,
                        "Expected hex digits after `&H`",
                    ));
                }
                let val = u64::from_str_radix(&digits, 16).map_err(|_| {
                    SyntaxError::new(file_name, line, start_col, "Invalid hex literal")
                })?;
                let signed = if digits.len() <= 4 && !matches!(chars.get(i.wrapping_sub(1)), Some('&')) {
                    (val as u16) as i16 as i64
                } else {
                    (val as u32) as i32 as i64
                };
                tokens.push(Token {
                    kind: TokenKind::IntLit(signed),
                    lexeme: format!("&H{digits}"),
                    line,
                    col: start_col,
                });
                at_stmt_start = false;
                continue;
            }
            if i + 1 < chars.len() && (chars[i + 1] == 'O' || chars[i + 1] == 'o') {
                let start_col = col;
                i += 2;
                col += 2;
                let mut digits = String::new();
                while i < chars.len() && matches!(chars[i], '0'..='7') {
                    digits.push(chars[i]);
                    i += 1;
                    col += 1;
                }
                if i < chars.len() && (chars[i] == '&' || chars[i] == '%') {
                    i += 1;
                    col += 1;
                }
                if digits.is_empty() {
                    return Err(SyntaxError::new(
                        file_name,
                        line,
                        start_col,
                        "Expected octal digits after `&O`",
                    ));
                }
                let val = i64::from_str_radix(&digits, 8).map_err(|_| {
                    SyntaxError::new(file_name, line, start_col, "Invalid octal literal")
                })?;
                tokens.push(Token {
                    kind: TokenKind::IntLit(val),
                    lexeme: format!("&O{digits}"),
                    line,
                    col: start_col,
                });
                at_stmt_start = false;
                continue;
            }
            tokens.push(Token {
                kind: TokenKind::Amp,
                lexeme: "&".to_string(),
                line,
                col,
            });
            i += 1;
            col += 1;
            at_stmt_start = false;
            continue;
        }

        // Numeric literal (digits or `.digit`)
        if ch.is_ascii_digit()
            || (ch == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit())
        {
            let start_col = col;
            let mut num = String::new();
            let mut is_float = false;
            if ch == '.' {
                is_float = true;
                num.push('.');
                i += 1;
                col += 1;
            }
            while i < chars.len() && chars[i].is_ascii_digit() {
                num.push(chars[i]);
                i += 1;
                col += 1;
            }
            if i < chars.len() && chars[i] == '.' && !is_float {
                is_float = true;
                num.push('.');
                i += 1;
                col += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    num.push(chars[i]);
                    i += 1;
                    col += 1;
                }
            }
            if i < chars.len() && (chars[i] == 'E' || chars[i] == 'e' || chars[i] == 'D' || chars[i] == 'd') {
                // Only treat as exponent if followed by optional +/- and digit
                let next = chars.get(i + 1).copied();
                let next2 = chars.get(i + 2).copied();
                let is_exp = matches!(next, Some(c) if c.is_ascii_digit())
                    || (matches!(next, Some('+') | Some('-')) && matches!(next2, Some(c) if c.is_ascii_digit()));
                if is_exp {
                    is_float = true;
                    num.push('e');
                    i += 1;
                    col += 1;
                    if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                        num.push(chars[i]);
                        i += 1;
                        col += 1;
                    }
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        num.push(chars[i]);
                        i += 1;
                        col += 1;
                    }
                }
            }
            // Optional VB6 type suffix: % & ! # @
            let mut suffix = None;
            if i < chars.len() && matches!(chars[i], '%' | '&' | '!' | '#' | '@') {
                suffix = Some(chars[i]);
                i += 1;
                col += 1;
            }
            if is_float || matches!(suffix, Some('!') | Some('#') | Some('@')) {
                let f = num.parse::<f64>().map_err(|_| {
                    SyntaxError::new(file_name, line, start_col, format!("Invalid float `{num}`"))
                })?;
                tokens.push(Token {
                    kind: TokenKind::FloatLit(f),
                    lexeme: num,
                    line,
                    col: start_col,
                });
            } else {
                let n = num.parse::<i64>().map_err(|_| {
                    SyntaxError::new(file_name, line, start_col, format!("Invalid integer `{num}`"))
                })?;
                tokens.push(Token {
                    kind: TokenKind::IntLit(n),
                    lexeme: num,
                    line,
                    col: start_col,
                });
            }
            at_stmt_start = false;
            continue;
        }

        // Identifier or keyword (note: `Rem` comment at statement start!)
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start_col = col;
            let mut ident = String::new();
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                ident.push(chars[i]);
                i += 1;
                col += 1;
            }
            // Optional string/numeric type-declaration character suffix on identifier (`Left$`, `Mid$`, `Count%`)
            let mut has_suffix = false;
            if i < chars.len() && matches!(chars[i], '$' | '%' | '&' | '!' | '#' | '@') {
                // Only attach `$` as part of name (`Left$`, `Format$`), or strip type sigils when not operator
                if chars[i] == '$' {
                    ident.push('$');
                    i += 1;
                    col += 1;
                    has_suffix = true;
                } else if matches!(chars[i], '%' | '!' | '@' | '#') {
                    // Only consume sigil if followed by whitespace, delimiter, or EOF (not identifier)
                    let next_is_ident = chars
                        .get(i + 1)
                        .is_some_and(|c| c.is_ascii_alphabetic() || *c == '_');
                    if !(chars[i] == '!' && next_is_ident) {
                        i += 1;
                        col += 1;
                        has_suffix = true;
                    }
                }
            }

            if at_stmt_start
                && !has_suffix
                && ident.eq_ignore_ascii_case("rem")
                && (i >= chars.len() || chars[i].is_whitespace())
            {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }

            if !has_suffix
                && let Some(kw) = Keyword::from_ident(&ident)
            {
                tokens.push(Token {
                    kind: TokenKind::Keyword(kw),
                    lexeme: ident,
                    line,
                    col: start_col,
                });
                at_stmt_start = false;
                continue;
            }

            tokens.push(Token {
                kind: TokenKind::Ident(ident.clone()),
                lexeme: ident,
                line,
                col: start_col,
            });
            at_stmt_start = false;
            continue;
        }

        // Punctuation & relational operators
        let start_col = col;
        let next = chars.get(i + 1).copied();
        let (kind, len, lex) = match (ch, next) {
            ('<', Some('>')) => (TokenKind::Ne, 2, "<>"),
            ('<', Some('=')) => (TokenKind::Le, 2, "<="),
            ('>', Some('=')) => (TokenKind::Ge, 2, ">="),
            ('<', _) => (TokenKind::Lt, 1, "<"),
            ('>', _) => (TokenKind::Gt, 1, ">"),
            ('=', _) => (TokenKind::Eq, 1, "="),
            (':', _) => (TokenKind::Colon, 1, ":"),
            (',', _) => (TokenKind::Comma, 1, ","),
            (';', _) => (TokenKind::Semicolon, 1, ";"),
            ('.', _) => (TokenKind::Dot, 1, "."),
            ('!', _) => (TokenKind::Bang, 1, "!"),
            ('(', _) => (TokenKind::LParen, 1, "("),
            (')', _) => (TokenKind::RParen, 1, ")"),
            ('+', _) => (TokenKind::Plus, 1, "+"),
            ('-', _) => (TokenKind::Minus, 1, "-"),
            ('*', _) => (TokenKind::Star, 1, "*"),
            ('/', _) => (TokenKind::Slash, 1, "/"),
            ('\\', _) => (TokenKind::Backslash, 1, "\\"),
            ('^', _) => (TokenKind::Caret, 1, "^"),
            _ => {
                return Err(SyntaxError::new(
                    file_name,
                    line,
                    start_col,
                    format!("Unexpected character `{ch}`"),
                ));
            }
        };

        at_stmt_start = matches!(kind, TokenKind::Colon);
        tokens.push(Token {
            kind,
            lexeme: lex.to_string(),
            line,
            col: start_col,
        });
        i += len;
        col += len;
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        lexeme: String::new(),
        line,
        col,
    });
    Ok(tokens)
}

fn is_line_continuation(chars: &[char], mut j: usize) -> bool {
    while j < chars.len() {
        match chars[j] {
            ' ' | '\t' | '\r' => j += 1,
            '\n' | '\'' => return true,
            _ => return false,
        }
    }
    true
}

fn try_lex_date_literal(chars: &[char], start: usize) -> Option<(String, usize, usize)> {
    let mut j = start + 1;
    let mut buf = String::new();
    let mut has_date_punct = false;
    while j < chars.len() {
        let c = chars[j];
        if c == '\n' {
            return None;
        }
        if c == '#' {
            if has_date_punct && !buf.trim().is_empty() {
                return Some((buf.trim().to_string(), j + 1, j - start + 1));
            }
            return None;
        }
        if matches!(c, '/' | '-' | ':') {
            has_date_punct = true;
        }
        buf.push(c);
        j += 1;
    }
    None
}
