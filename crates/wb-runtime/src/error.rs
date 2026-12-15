use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("Runtime error {number} ({source_name}:{line}): {description}")]
pub struct RuntimeError {
    pub number: i64,
    pub description: String,
    pub source_name: String,
    pub line: usize,
}

impl RuntimeError {
    pub fn new(number: i64, description: impl Into<String>) -> Self {
        Self {
            number,
            description: description.into(),
            source_name: String::new(),
            line: 0,
        }
    }

    pub fn with_loc(mut self, source: impl Into<String>, line: usize) -> Self {
        if self.source_name.is_empty() {
            self.source_name = source.into();
        }
        if self.line == 0 {
            self.line = line;
        }
        self
    }

    pub fn invalid_proc_call(msg: impl Into<String>) -> Self {
        Self::new(5, msg)
    }

    pub fn overflow() -> Self {
        Self::new(6, "Overflow")
    }

    pub fn subscript_out_of_range() -> Self {
        Self::new(9, "Subscript out of range")
    }

    pub fn division_by_zero() -> Self {
        Self::new(11, "Division by zero")
    }

    pub fn type_mismatch(msg: impl Into<String>) -> Self {
        Self::new(13, msg)
    }

    pub fn file_not_found(path: &str) -> Self {
        Self::new(53, format!("File not found: {path}"))
    }

    pub fn object_not_set() -> Self {
        Self::new(91, "Object variable or With block variable not set")
    }

    pub fn object_required() -> Self {
        Self::new(424, "Object required")
    }
}
