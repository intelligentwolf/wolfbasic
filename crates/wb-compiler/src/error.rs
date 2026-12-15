use thiserror::Error;
use wb_syntax::Span;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("{span}: {message}")]
pub struct CompileError {
    pub span: Span,
    pub message: String,
}

impl CompileError {
    pub fn new(file: impl Into<String>, line: usize, col: usize, message: impl Into<String>) -> Self {
        Self {
            span: Span::new(file, line, col),
            message: message.into(),
        }
    }
}

impl From<wb_syntax::SyntaxError> for CompileError {
    fn from(err: wb_syntax::SyntaxError) -> Self {
        Self {
            span: err.span,
            message: err.message,
        }
    }
}
