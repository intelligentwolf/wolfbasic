use crate::ast::*;
use crate::error::SyntaxError;
use crate::lexer::{Keyword, Token, TokenKind, tokenize};

pub fn parse_module_code(
    src: &str,
    file_name: &str,
    start_line: usize,
) -> Result<ModuleAst, SyntaxError> {
    let tokens = tokenize(src, file_name, start_line)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        file_name: file_name.to_string(),
    };
    parser.parse_module()
}

pub fn parse_expr_snippet(src: &str, file_name: &str) -> Result<Expr, SyntaxError> {
    let tokens = tokenize(src, file_name, 1)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        file_name: file_name.to_string(),
    };
    parser.skip_trivia();
    let expr = parser.parse_expr()?;
    parser.skip_trivia();
    if !parser.is_eof() {
        let tok = parser.peek();
        return Err(SyntaxError::new(
            &parser.file_name,
            tok.line,
            tok.col,
            format!("Unexpected token `{}` in expression", tok.lexeme),
        ));
    }
    Ok(expr)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    file_name: String,
}

impl Parser {
    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("lexer always emits Eof"))
    }

    fn peek_n(&self, offset: usize) -> &Token {
        self.tokens
            .get(self.pos + offset)
            .unwrap_or_else(|| self.tokens.last().expect("lexer always emits Eof"))
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    fn is_stmt_end(&self) -> bool {
        matches!(
            self.peek().kind,
            TokenKind::Newline | TokenKind::Colon | TokenKind::Eof
        )
    }

    fn is_kw(&self, kw: Keyword) -> bool {
        matches!(self.peek().kind, TokenKind::Keyword(k) if k == kw)
    }

    fn is_end_kw(&self, kw: Keyword) -> bool {
        matches!(self.peek().kind, TokenKind::Keyword(Keyword::End))
            && matches!(self.peek_n(1).kind, TokenKind::Keyword(k) if k == kw)
    }

    fn eat_kw(&mut self, kw: Keyword) -> bool {
        if self.is_kw(kw) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn eat_kind(&mut self, kind: &TokenKind) -> bool {
        if &self.peek().kind == kind {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_kw(&mut self, kw: Keyword) -> Result<Token, SyntaxError> {
        if self.is_kw(kw) {
            Ok(self.advance())
        } else {
            let t = self.peek().clone();
            Err(self.err(&t, format!("Expected keyword `{}`", kw.as_str())))
        }
    }

    fn expect_ident(&mut self) -> Result<String, SyntaxError> {
        let t = self.peek().clone();
        match t.kind {
            TokenKind::Ident(s) => {
                self.advance();
                Ok(s)
            }
            TokenKind::Keyword(kw) if is_contextual_ident_kw(kw) => {
                let s = t.lexeme.clone();
                self.advance();
                Ok(s)
            }
            _ => Err(self.err(&t, format!("Expected identifier, found `{}`", t.lexeme))),
        }
    }

    fn expect_member_name(&mut self) -> Result<String, SyntaxError> {
        let t = self.peek().clone();
        match t.kind {
            TokenKind::Ident(s) => {
                self.advance();
                Ok(s)
            }
            TokenKind::Keyword(kw) => {
                self.advance();
                Ok(kw.as_str().to_string())
            }
            _ => Err(self.err(&t, format!("Expected member name, found `{}`", t.lexeme))),
        }
    }

    fn expect_stmt_end(&mut self) -> Result<(), SyntaxError> {
        if self.is_stmt_end() {
            while matches!(self.peek().kind, TokenKind::Newline | TokenKind::Colon) {
                self.advance();
            }
            Ok(())
        } else {
            let t = self.peek().clone();
            Err(self.err(
                &t,
                format!("Expected end of statement, found `{}`", t.lexeme),
            ))
        }
    }

    fn skip_trivia(&mut self) {
        while matches!(self.peek().kind, TokenKind::Newline | TokenKind::Colon) {
            self.advance();
        }
    }

    fn err(&self, tok: &Token, msg: impl Into<String>) -> SyntaxError {
        SyntaxError::new(&self.file_name, tok.line, tok.col, msg)
    }

    fn parse_module(&mut self) -> Result<ModuleAst, SyntaxError> {
        let mut module = ModuleAst::default();
        self.skip_trivia();

        while !self.is_eof() {
            if self.is_kw(Keyword::Option) {
                self.advance();
                if self.eat_kw(Keyword::Explicit) {
                    module.option_explicit = true;
                } else if self.eat_kw(Keyword::Base) {
                    let t = self.advance();
                    match t.kind {
                        TokenKind::IntLit(0) => module.option_base = 0,
                        TokenKind::IntLit(1) => module.option_base = 1,
                        _ => return Err(self.err(&t, "Option Base must be 0 or 1")),
                    }
                } else if self.eat_kw(Keyword::Compare) {
                    if self.eat_kw(Keyword::Binary) {
                        module.option_compare = CompareMode::Binary;
                    } else if self.eat_kw(Keyword::Text) {
                        module.option_compare = CompareMode::Text;
                    } else {
                        let t = self.peek().clone();
                        return Err(self.err(&t, "Option Compare must be Binary or Text"));
                    }
                } else {
                    let t = self.peek().clone();
                    return Err(self.err(&t, "Unknown Option directive"));
                }
                self.expect_stmt_end()?;
                continue;
            }

            let vis = self.try_parse_visibility();
            let line = self.peek().line;

            if self.eat_kw(Keyword::Const) {
                let decl = self.parse_const_decl(vis.unwrap_or(Visibility::Private), line)?;
                module.consts.push(decl);
                self.expect_stmt_end()?;
                continue;
            }
            if self.eat_kw(Keyword::Type) {
                let udt = self.parse_udt_decl(vis.unwrap_or(Visibility::Public), line)?;
                module.types.push(udt);
                continue;
            }
            if self.eat_kw(Keyword::Enum) {
                let en = self.parse_enum_decl(vis.unwrap_or(Visibility::Public), line)?;
                module.enums.push(en);
                continue;
            }
            if self.eat_kw(Keyword::Event) {
                let name = self.expect_ident()?;
                let params = self.parse_param_list()?;
                module
                    .events
                    .push((vis.unwrap_or(Visibility::Public), name, params));
                self.expect_stmt_end()?;
                continue;
            }

            let is_static = self.eat_kw(Keyword::Static);

            if let Some(kind) = self.try_parse_proc_kind() {
                let proc_decl =
                    self.parse_proc_decl(vis.unwrap_or(Visibility::Public), is_static, kind, line)?;
                module.procs.push(proc_decl);
                continue;
            }

            // Module-level variable declaration: Dim / Private / Public / Global / Static / WithEvents
            let has_dim = self.eat_kw(Keyword::Dim);
            let with_events = self.eat_kw(Keyword::WithEvents);
            if has_dim || with_events || vis.is_some() || is_static {
                let items = self.parse_var_decl_list(with_events)?;
                module
                    .vars
                    .push((vis.unwrap_or(Visibility::Private), is_static, items));
                self.expect_stmt_end()?;
                continue;
            }

            let t = self.peek().clone();
            return Err(self.err(
                &t,
                format!("Unexpected token `{}` at module level", t.lexeme),
            ));
        }

        Ok(module)
    }

    fn try_parse_visibility(&mut self) -> Option<Visibility> {
        if self.eat_kw(Keyword::Public) || self.eat_kw(Keyword::Global) {
            Some(Visibility::Public)
        } else if self.eat_kw(Keyword::Private) {
            Some(Visibility::Private)
        } else if self.eat_kw(Keyword::Friend) {
            Some(Visibility::Friend)
        } else {
            None
        }
    }

    fn try_parse_proc_kind(&mut self) -> Option<ProcKind> {
        if self.eat_kw(Keyword::Sub) {
            Some(ProcKind::Sub)
        } else if self.eat_kw(Keyword::Function) {
            Some(ProcKind::Function)
        } else if self.eat_kw(Keyword::Property) {
            if self.eat_kw(Keyword::Get) {
                Some(ProcKind::PropertyGet)
            } else if self.eat_kw(Keyword::Let) {
                Some(ProcKind::PropertyLet)
            } else if self.eat_kw(Keyword::Set) {
                Some(ProcKind::PropertySet)
            } else {
                None
            }
        } else {
            None
        }
    }

    fn parse_const_decl(
        &mut self,
        visibility: Visibility,
        line: usize,
    ) -> Result<ConstDecl, SyntaxError> {
        let name = self.expect_ident()?;
        let ty = if self.eat_kw(Keyword::As) {
            Some(self.parse_type_ref()?)
        } else {
            None
        };
        if !self.eat_kind(&TokenKind::Eq) {
            let t = self.peek().clone();
            return Err(self.err(&t, "Expected `=` in Const declaration"));
        }
        let value = self.parse_expr()?;
        Ok(ConstDecl {
            visibility,
            name,
            ty,
            value,
            line,
        })
    }

    fn parse_udt_decl(
        &mut self,
        visibility: Visibility,
        line: usize,
    ) -> Result<UdtDecl, SyntaxError> {
        let name = self.expect_ident()?;
        self.expect_stmt_end()?;
        let mut fields = Vec::new();
        while !self.is_eof() && !self.is_end_kw(Keyword::Type) {
            let f_line = self.peek().line;
            let f_name = self.expect_ident()?;
            let dimensions = if self.eat_kind(&TokenKind::LParen) {
                Some(self.parse_array_bounds()?)
            } else {
                None
            };
            self.expect_kw(Keyword::As)?;
            let ty = self.parse_type_ref()?;
            fields.push(UdtField {
                name: f_name,
                dimensions,
                ty,
                line: f_line,
            });
            self.expect_stmt_end()?;
        }
        self.expect_kw(Keyword::End)?;
        self.expect_kw(Keyword::Type)?;
        self.expect_stmt_end()?;
        Ok(UdtDecl {
            visibility,
            name,
            fields,
            line,
        })
    }

    fn parse_enum_decl(
        &mut self,
        visibility: Visibility,
        line: usize,
    ) -> Result<EnumDecl, SyntaxError> {
        let name = self.expect_ident()?;
        self.expect_stmt_end()?;
        let mut members = Vec::new();
        while !self.is_eof() && !self.is_end_kw(Keyword::Enum) {
            let m_line = self.peek().line;
            let m_name = self.expect_ident()?;
            let value = if self.eat_kind(&TokenKind::Eq) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            members.push(EnumMember {
                name: m_name,
                value,
                line: m_line,
            });
            self.expect_stmt_end()?;
        }
        self.expect_kw(Keyword::End)?;
        self.expect_kw(Keyword::Enum)?;
        self.expect_stmt_end()?;
        Ok(EnumDecl {
            visibility,
            name,
            members,
            line,
        })
    }

    fn parse_proc_decl(
        &mut self,
        visibility: Visibility,
        is_static: bool,
        kind: ProcKind,
        line: usize,
    ) -> Result<ProcDecl, SyntaxError> {
        let name = self.expect_ident()?;
        let params = self.parse_param_list()?;
        let return_type = if self.eat_kw(Keyword::As) {
            Some(self.parse_type_ref()?)
        } else {
            None
        };
        self.expect_stmt_end()?;

        let end_kw = match kind {
            ProcKind::Sub => Keyword::Sub,
            ProcKind::Function => Keyword::Function,
            ProcKind::PropertyGet | ProcKind::PropertyLet | ProcKind::PropertySet => {
                Keyword::Property
            }
        };

        let mut body = Vec::new();
        while !self.is_eof() && !self.is_end_kw(end_kw) {
            body.push(self.parse_stmt()?);
            self.skip_trivia();
        }
        if !self.is_end_kw(end_kw) {
            let t = self.peek().clone();
            return Err(self.err(&t, format!("Missing `End {}` for `{name}`", end_kw.as_str())));
        }
        self.advance(); // End
        self.advance(); // Sub/Function/Property
        self.expect_stmt_end()?;

        Ok(ProcDecl {
            visibility,
            is_static,
            kind,
            name,
            params,
            return_type,
            body,
            line,
        })
    }

    fn parse_param_list(&mut self) -> Result<Vec<ParamDecl>, SyntaxError> {
        let mut params = Vec::new();
        if !self.eat_kind(&TokenKind::LParen) {
            return Ok(params);
        }
        if self.eat_kind(&TokenKind::RParen) {
            return Ok(params);
        }
        loop {
            let is_optional = self.eat_kw(Keyword::Optional);
            let is_param_array = self.eat_kw(Keyword::ParamArray);
            let passing = if self.eat_kw(Keyword::ByVal) {
                ParamPassing::ByVal
            } else {
                self.eat_kw(Keyword::ByRef);
                ParamPassing::ByRef
            };
            let name = self.expect_ident()?;
            let is_array = if self.eat_kind(&TokenKind::LParen) {
                if !self.eat_kind(&TokenKind::RParen) {
                    let t = self.peek().clone();
                    return Err(self.err(&t, "Expected `)` in array parameter"));
                }
                true
            } else {
                false
            };
            let ty = if self.eat_kw(Keyword::As) {
                Some(self.parse_type_ref()?)
            } else {
                None
            };
            let default_value = if self.eat_kind(&TokenKind::Eq) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            params.push(ParamDecl {
                name,
                passing,
                is_optional,
                is_param_array,
                is_array,
                ty,
                default_value,
            });
            if !self.eat_kind(&TokenKind::Comma) {
                break;
            }
        }
        if !self.eat_kind(&TokenKind::RParen) {
            let t = self.peek().clone();
            return Err(self.err(&t, "Expected `)` after parameter list"));
        }
        Ok(params)
    }

    fn parse_type_ref(&mut self) -> Result<TypeRef, SyntaxError> {
        let is_new = self.eat_kw(Keyword::New);
        let mut name = self.expect_member_name()?;
        while self.eat_kind(&TokenKind::Dot) {
            let seg = self.expect_member_name()?;
            name.push('.');
            name.push_str(&seg);
        }
        let fixed_len = if name.eq_ignore_ascii_case("String") && self.eat_kind(&TokenKind::Star) {
            let t = self.advance();
            match t.kind {
                TokenKind::IntLit(n) if n >= 0 => Some(n as usize),
                _ => return Err(self.err(&t, "Expected string length after `String *`")),
            }
        } else {
            None
        };
        Ok(TypeRef {
            name,
            is_new,
            fixed_len,
        })
    }

    fn parse_var_decl_list(&mut self, with_events: bool) -> Result<Vec<VarDeclItem>, SyntaxError> {
        let mut items = Vec::new();
        loop {
            let line = self.peek().line;
            let item_we = with_events || self.eat_kw(Keyword::WithEvents);
            let name = self.expect_ident()?;
            let dimensions = if self.eat_kind(&TokenKind::LParen) {
                if self.eat_kind(&TokenKind::RParen) {
                    Some(Vec::new())
                } else {
                    Some(self.parse_array_bounds()?)
                }
            } else {
                None
            };
            let ty = if self.eat_kw(Keyword::As) {
                Some(self.parse_type_ref()?)
            } else {
                None
            };
            if item_we && ty.as_ref().is_some_and(|t| t.is_new) {
                return Err(SyntaxError::new(
                    &self.file_name,
                    line,
                    1,
                    "`WithEvents` variables cannot use `As New`",
                ));
            }
            items.push(VarDeclItem {
                name,
                dimensions,
                ty,
                with_events: item_we,
                line,
            });
            if !self.eat_kind(&TokenKind::Comma) {
                break;
            }
        }
        Ok(items)
    }

    fn parse_array_bounds(&mut self) -> Result<Vec<ArrayBound>, SyntaxError> {
        let mut bounds = Vec::new();
        loop {
            let first = self.parse_expr()?;
            if self.eat_kw(Keyword::To) {
                let upper = self.parse_expr()?;
                bounds.push(ArrayBound {
                    lower: Some(first),
                    upper,
                });
            } else {
                bounds.push(ArrayBound {
                    lower: None,
                    upper: first,
                });
            }
            if !self.eat_kind(&TokenKind::Comma) {
                break;
            }
        }
        if !self.eat_kind(&TokenKind::RParen) {
            let t = self.peek().clone();
            return Err(self.err(&t, "Expected `)` after array bounds"));
        }
        Ok(bounds)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, SyntaxError> {
        let line = self.peek().line;

        // Line number label: `100 ...`
        if let TokenKind::IntLit(n) = self.peek().kind {
            self.advance();
            self.eat_kind(&TokenKind::Colon);
            return Ok(Stmt {
                line,
                kind: StmtKind::Label(n.to_string()),
            });
        }

        // Named label: `ErrHandler:`
        if let TokenKind::Ident(name) = &self.peek().kind
            && matches!(self.peek_n(1).kind, TokenKind::Colon)
        {
            let label_name = name.clone();
            let is_stmt_after = !matches!(
                self.peek_n(2).kind,
                TokenKind::Newline | TokenKind::Eof
            );
            let known_zero_arg = matches!(
                label_name.to_ascii_lowercase().as_str(),
                "doevents" | "beep" | "cls" | "randomize" | "stop"
            );
            if !(is_stmt_after && known_zero_arg) {
                self.advance(); // Ident
                self.advance(); // Colon
                return Ok(Stmt {
                    line,
                    kind: StmtKind::Label(label_name),
                });
            }
        }

        if self.eat_kw(Keyword::Dim) {
            let items = self.parse_var_decl_list(false)?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Dim {
                    is_static: false,
                    items,
                },
            });
        }
        if self.eat_kw(Keyword::Static) {
            let items = self.parse_var_decl_list(false)?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Dim {
                    is_static: true,
                    items,
                },
            });
        }
        if self.eat_kw(Keyword::Const) {
            let decl = self.parse_const_decl(Visibility::Private, line)?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Const(decl),
            });
        }
        if self.eat_kw(Keyword::ReDim) {
            let preserve = self.eat_kw(Keyword::Preserve);
            let items = self.parse_var_decl_list(false)?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::ReDim { preserve, items },
            });
        }
        if self.eat_kw(Keyword::Erase) {
            let mut names = vec![self.expect_ident()?];
            while self.eat_kind(&TokenKind::Comma) {
                names.push(self.expect_ident()?);
            }
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Erase(names),
            });
        }

        if self.eat_kw(Keyword::Set) {
            let target = self.parse_postfix_expr()?;
            if !self.eat_kind(&TokenKind::Eq) {
                let t = self.peek().clone();
                return Err(self.err(&t, "Expected `=` in Set statement"));
            }
            let value = self.parse_expr()?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Assign {
                    is_set: true,
                    target,
                    value,
                },
            });
        }

        if self.eat_kw(Keyword::Let) {
            let target = self.parse_postfix_expr()?;
            if !self.eat_kind(&TokenKind::Eq) {
                let t = self.peek().clone();
                return Err(self.err(&t, "Expected `=` in Let statement"));
            }
            let value = self.parse_expr()?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Assign {
                    is_set: false,
                    target,
                    value,
                },
            });
        }

        if self.eat_kw(Keyword::Call) {
            let expr = self.parse_postfix_expr()?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::ExprCall(expr),
            });
        }

        if self.eat_kw(Keyword::If) {
            return self.parse_if_stmt(line);
        }

        if self.eat_kw(Keyword::Select) {
            return self.parse_select_stmt(line);
        }

        if self.eat_kw(Keyword::For) {
            return self.parse_for_stmt(line);
        }

        if self.eat_kw(Keyword::Do) {
            return self.parse_do_stmt(line);
        }

        if self.eat_kw(Keyword::While) {
            let cond = self.parse_expr()?;
            self.expect_stmt_end()?;
            let mut body = Vec::new();
            while !self.is_eof() && !self.is_kw(Keyword::Wend) {
                body.push(self.parse_stmt()?);
                self.skip_trivia();
            }
            self.expect_kw(Keyword::Wend)?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::While { cond, body },
            });
        }

        if self.eat_kw(Keyword::With) {
            let target = self.parse_expr()?;
            self.expect_stmt_end()?;
            let mut body = Vec::new();
            while !self.is_eof() && !self.is_end_kw(Keyword::With) {
                body.push(self.parse_stmt()?);
                self.skip_trivia();
            }
            self.expect_kw(Keyword::End)?;
            self.expect_kw(Keyword::With)?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::With { target, body },
            });
        }

        if self.eat_kw(Keyword::GoTo) {
            let label = self.expect_label_target()?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::GoTo(label),
            });
        }

        if self.eat_kw(Keyword::GoSub) {
            let label = self.expect_label_target()?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::GoSub(label),
            });
        }

        if self.eat_kw(Keyword::Return) {
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Return,
            });
        }

        if self.eat_kw(Keyword::On) {
            self.expect_kw(Keyword::Error)?;
            let spec = if self.eat_kw(Keyword::Resume) {
                self.expect_kw(Keyword::Next)?;
                ErrorHandlerSpec::ResumeNext
            } else if self.eat_kw(Keyword::GoTo) {
                if matches!(self.peek().kind, TokenKind::IntLit(0)) {
                    self.advance();
                    ErrorHandlerSpec::Zero
                } else {
                    ErrorHandlerSpec::Label(self.expect_label_target()?)
                }
            } else {
                let t = self.peek().clone();
                return Err(self.err(&t, "Expected `GoTo` or `Resume Next` after `On Error`"));
            };
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::OnError(spec),
            });
        }

        if self.eat_kw(Keyword::Resume) {
            let target = if self.eat_kw(Keyword::Next) {
                ResumeTarget::Next
            } else if self.is_stmt_end() || self.is_kw(Keyword::Else) {
                ResumeTarget::Retry
            } else {
                ResumeTarget::Label(self.expect_label_target()?)
            };
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Resume(target),
            });
        }

        if self.eat_kw(Keyword::Exit) {
            let target = if self.eat_kw(Keyword::Sub) {
                ExitTarget::Sub
            } else if self.eat_kw(Keyword::Function) {
                ExitTarget::Function
            } else if self.eat_kw(Keyword::Property) {
                ExitTarget::Property
            } else if self.eat_kw(Keyword::For) {
                ExitTarget::For
            } else if self.eat_kw(Keyword::Do) {
                ExitTarget::Do
            } else if self.eat_kw(Keyword::While) {
                ExitTarget::While
            } else {
                let t = self.peek().clone();
                return Err(self.err(&t, "Expected Sub/Function/Property/For/Do/While after Exit"));
            };
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Exit(target),
            });
        }

        if self.eat_kw(Keyword::End) {
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::End,
            });
        }

        if self.eat_kw(Keyword::RaiseEvent) {
            let name = self.expect_ident()?;
            let mut args = Vec::new();
            if self.eat_kind(&TokenKind::LParen) && !self.eat_kind(&TokenKind::RParen) {
                loop {
                    args.push(self.parse_expr()?);
                    if !self.eat_kind(&TokenKind::Comma) {
                        break;
                    }
                }
                if !self.eat_kind(&TokenKind::RParen) {
                    let t = self.peek().clone();
                    return Err(self.err(&t, "Expected `)` after RaiseEvent arguments"));
                }
            }
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::RaiseEvent { name, args },
            });
        }

        if self.eat_kw(Keyword::Load) {
            let target = self.parse_expr()?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Load(target),
            });
        }

        if self.eat_kw(Keyword::Unload) {
            let target = self.parse_expr()?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Unload(target),
            });
        }

        // File I/O statements
        if self.eat_kw(Keyword::Open) {
            let path = self.parse_expr()?;
            self.expect_kw(Keyword::For)?;
            let mode = if self.eat_kw(Keyword::Input) {
                FileOpenMode::Input
            } else if self.eat_kw(Keyword::Output) {
                FileOpenMode::Output
            } else if self.eat_kw(Keyword::Append) {
                FileOpenMode::Append
            } else if self.eat_kw(Keyword::Binary) {
                FileOpenMode::Binary
            } else if self.eat_kw(Keyword::Random) {
                FileOpenMode::Random
            } else {
                let t = self.peek().clone();
                return Err(self.err(&t, "Expected Input/Output/Append/Binary/Random in Open"));
            };
            // Optional Access Read/Write / Shared / Lock clauses before As
            while !self.is_kw(Keyword::As) && !self.is_stmt_end() {
                self.advance();
            }
            self.expect_kw(Keyword::As)?;
            self.eat_kind(&TokenKind::Hash);
            let file_num = self.parse_expr()?;
            // Optional Len = ...
            if let TokenKind::Ident(s) = &self.peek().kind
                && s.eq_ignore_ascii_case("len")
            {
                self.advance();
                self.eat_kind(&TokenKind::Eq);
                let _ = self.parse_expr()?;
            }
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Open {
                    path,
                    mode,
                    file_num,
                },
            });
        }

        if self.eat_kw(Keyword::Close) {
            let mut nums = Vec::new();
            while !self.is_stmt_end() && !self.is_kw(Keyword::Else) {
                self.eat_kind(&TokenKind::Hash);
                nums.push(self.parse_expr()?);
                if !self.eat_kind(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Close(nums),
            });
        }

        if self.eat_kw(Keyword::Print) {
            if self.eat_kind(&TokenKind::Hash) {
                let file_num = self.parse_expr()?;
                self.eat_kind(&TokenKind::Comma);
                let (items, trailing_semicolon) = self.parse_print_list()?;
                self.expect_stmt_end()?;
                return Ok(Stmt {
                    line,
                    kind: StmtKind::PrintFile {
                        file_num,
                        items,
                        trailing_semicolon,
                    },
                });
            }
            let (items, _) = self.parse_print_list()?;
            self.expect_stmt_end()?;
            let call = Expr {
                line,
                kind: ExprKind::CallOrIndex {
                    callee: Box::new(Expr {
                        line,
                        kind: ExprKind::Member {
                            object: Box::new(Expr {
                                line,
                                kind: ExprKind::Me,
                            }),
                            member: "Print".to_string(),
                            is_bang: false,
                        },
                    }),
                    args: items.into_iter().map(CallArg::Positional).collect(),
                },
            };
            return Ok(Stmt {
                line,
                kind: StmtKind::ExprCall(call),
            });
        }

        if self.eat_kw(Keyword::Write) {
            self.eat_kind(&TokenKind::Hash);
            let file_num = self.parse_expr()?;
            let mut items = Vec::new();
            if self.eat_kind(&TokenKind::Comma) {
                while !self.is_stmt_end() && !self.is_kw(Keyword::Else) {
                    items.push(self.parse_expr()?);
                    if !self.eat_kind(&TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::WriteFile { file_num, items },
            });
        }

        if self.is_kw(Keyword::Line) && matches!(self.peek_n(1).kind, TokenKind::Keyword(Keyword::Input)) {
            self.advance(); // Line
            self.advance(); // Input
            self.eat_kind(&TokenKind::Hash);
            let file_num = self.parse_expr()?;
            if !self.eat_kind(&TokenKind::Comma) {
                let t = self.peek().clone();
                return Err(self.err(&t, "Expected `,` in Line Input #"));
            }
            let target = self.parse_postfix_expr()?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::LineInputFile { file_num, target },
            });
        }

        if self.eat_kw(Keyword::Input) {
            self.eat_kind(&TokenKind::Hash);
            let file_num = self.parse_expr()?;
            let mut targets = Vec::new();
            if self.eat_kind(&TokenKind::Comma) {
                loop {
                    targets.push(self.parse_postfix_expr()?);
                    if !self.eat_kind(&TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::InputFile { file_num, targets },
            });
        }

        // Assignment or Sub/Method call
        let lhs = self.parse_postfix_expr()?;
        if self.eat_kind(&TokenKind::Eq) {
            let value = self.parse_expr()?;
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Assign {
                    is_set: false,
                    target: lhs,
                    value,
                },
            });
        }

        // Check for bare arguments (without outer parens): `MsgBox "Hi", vbOKOnly` or `Debug.Print x; y`
        let call_expr = if !self.is_stmt_end() && !self.is_kw(Keyword::Else) {
            let args = self.parse_bare_call_args()?;
            Expr {
                line,
                kind: ExprKind::CallOrIndex {
                    callee: Box::new(lhs),
                    args,
                },
            }
        } else {
            lhs
        };

        self.expect_stmt_end()?;
        Ok(Stmt {
            line,
            kind: StmtKind::ExprCall(call_expr),
        })
    }

    fn expect_label_target(&mut self) -> Result<String, SyntaxError> {
        let t = self.peek().clone();
        match t.kind {
            TokenKind::Ident(s) => {
                self.advance();
                Ok(s)
            }
            TokenKind::IntLit(n) => {
                self.advance();
                Ok(n.to_string())
            }
            _ => Err(self.err(&t, format!("Expected label name or line number, found `{}`", t.lexeme))),
        }
    }

    fn parse_print_list(&mut self) -> Result<(Vec<Expr>, bool), SyntaxError> {
        let mut items = Vec::new();
        let mut trailing_semi = false;
        while !self.is_stmt_end() && !self.is_kw(Keyword::Else) {
            trailing_semi = false;
            items.push(self.parse_expr()?);
            if self.eat_kind(&TokenKind::Semicolon) {
                trailing_semi = true;
                continue;
            }
            if self.eat_kind(&TokenKind::Comma) {
                continue;
            }
            break;
        }
        Ok((items, trailing_semi))
    }

    fn parse_bare_call_args(&mut self) -> Result<Vec<CallArg>, SyntaxError> {
        let mut args = Vec::new();
        loop {
            if self.is_stmt_end() || self.is_kw(Keyword::Else) {
                break;
            }
            if self.eat_kind(&TokenKind::Comma) {
                args.push(CallArg::Missing);
                continue;
            }
            if self.eat_kind(&TokenKind::Semicolon) {
                continue;
            }
            // Handle coordinate pair syntax like Picture1.Line (x1, y1)-(x2, y2), color
            if matches!(self.peek().kind, TokenKind::LParen) {
                let first = self.parse_expr()?;
                args.push(CallArg::Positional(first));
                if self.eat_kind(&TokenKind::Minus) {
                    let second = self.parse_expr()?;
                    args.push(CallArg::Positional(second));
                }
            } else if let (TokenKind::Ident(name), TokenKind::Colon, TokenKind::Eq) = (
                &self.peek().kind,
                &self.peek_n(1).kind,
                &self.peek_n(2).kind,
            ) {
                let arg_name = name.clone();
                self.advance();
                self.advance();
                self.advance();
                let val = self.parse_expr()?;
                args.push(CallArg::Named(arg_name, val));
            } else {
                let val = self.parse_expr()?;
                args.push(CallArg::Positional(val));
            }

            if self.eat_kind(&TokenKind::Comma) || self.eat_kind(&TokenKind::Semicolon) {
                if self.is_stmt_end() || self.is_kw(Keyword::Else) {
                    break;
                }
                continue;
            }
            break;
        }
        Ok(args)
    }

    fn parse_if_stmt(&mut self, line: usize) -> Result<Stmt, SyntaxError> {
        let cond = self.parse_expr()?;
        self.expect_kw(Keyword::Then)?;

        // Single-line If vs Block If
        if !matches!(self.peek().kind, TokenKind::Newline | TokenKind::Eof) {
            let mut then_body = Vec::new();
            while !matches!(
                self.peek().kind,
                TokenKind::Newline | TokenKind::Eof | TokenKind::Keyword(Keyword::Else)
            ) {
                then_body.push(self.parse_single_line_substmt()?);
                if self.eat_kind(&TokenKind::Colon) {
                    continue;
                }
                break;
            }
            let mut else_body = Vec::new();
            if self.eat_kw(Keyword::Else) {
                while !matches!(self.peek().kind, TokenKind::Newline | TokenKind::Eof) {
                    else_body.push(self.parse_single_line_substmt()?);
                    if self.eat_kind(&TokenKind::Colon) {
                        continue;
                    }
                    break;
                }
            }
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::If {
                    branches: vec![(cond, then_body)],
                    else_body,
                },
            });
        }

        self.expect_stmt_end()?;
        let mut branches = Vec::new();
        let mut first_body = Vec::new();
        while !self.is_eof()
            && !self.is_kw(Keyword::ElseIf)
            && !self.is_kw(Keyword::Else)
            && !self.is_end_kw(Keyword::If)
        {
            first_body.push(self.parse_stmt()?);
            self.skip_trivia();
        }
        branches.push((cond, first_body));

        while self.eat_kw(Keyword::ElseIf) {
            let c = self.parse_expr()?;
            self.expect_kw(Keyword::Then)?;
            self.expect_stmt_end()?;
            let mut b = Vec::new();
            while !self.is_eof()
                && !self.is_kw(Keyword::ElseIf)
                && !self.is_kw(Keyword::Else)
                && !self.is_end_kw(Keyword::If)
            {
                b.push(self.parse_stmt()?);
                self.skip_trivia();
            }
            branches.push((c, b));
        }

        let mut else_body = Vec::new();
        if self.eat_kw(Keyword::Else) {
            self.expect_stmt_end()?;
            while !self.is_eof() && !self.is_end_kw(Keyword::If) {
                else_body.push(self.parse_stmt()?);
                self.skip_trivia();
            }
        }

        self.expect_kw(Keyword::End)?;
        self.expect_kw(Keyword::If)?;
        self.expect_stmt_end()?;
        Ok(Stmt {
            line,
            kind: StmtKind::If {
                branches,
                else_body,
            },
        })
    }

    /// Parses one statement inside a single-line `If ... Then s1 : s2 Else s3` without consuming trailing `\n`.
    fn parse_single_line_substmt(&mut self) -> Result<Stmt, SyntaxError> {
        let line = self.peek().line;
        if self.eat_kw(Keyword::Exit) {
            let target = if self.eat_kw(Keyword::Sub) {
                ExitTarget::Sub
            } else if self.eat_kw(Keyword::Function) {
                ExitTarget::Function
            } else if self.eat_kw(Keyword::Property) {
                ExitTarget::Property
            } else if self.eat_kw(Keyword::For) {
                ExitTarget::For
            } else if self.eat_kw(Keyword::Do) {
                ExitTarget::Do
            } else {
                ExitTarget::While
            };
            return Ok(Stmt {
                line,
                kind: StmtKind::Exit(target),
            });
        }
        if self.eat_kw(Keyword::GoTo) {
            return Ok(Stmt {
                line,
                kind: StmtKind::GoTo(self.expect_label_target()?),
            });
        }
        if self.eat_kw(Keyword::End) {
            return Ok(Stmt {
                line,
                kind: StmtKind::End,
            });
        }
        if self.eat_kw(Keyword::Set) {
            let target = self.parse_postfix_expr()?;
            if !self.eat_kind(&TokenKind::Eq) {
                let t = self.peek().clone();
                return Err(self.err(&t, "Expected `=` in Set"));
            }
            let value = self.parse_expr()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Assign {
                    is_set: true,
                    target,
                    value,
                },
            });
        }
        let lhs = self.parse_postfix_expr()?;
        if self.eat_kind(&TokenKind::Eq) {
            let value = self.parse_expr()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::Assign {
                    is_set: false,
                    target: lhs,
                    value,
                },
            });
        }
        let call_expr = if !self.is_stmt_end() && !self.is_kw(Keyword::Else) {
            let args = self.parse_bare_call_args()?;
            Expr {
                line,
                kind: ExprKind::CallOrIndex {
                    callee: Box::new(lhs),
                    args,
                },
            }
        } else {
            lhs
        };
        Ok(Stmt {
            line,
            kind: StmtKind::ExprCall(call_expr),
        })
    }

    fn parse_select_stmt(&mut self, line: usize) -> Result<Stmt, SyntaxError> {
        self.expect_kw(Keyword::Case)?;
        let scrutinee = self.parse_expr()?;
        self.expect_stmt_end()?;

        let mut arms = Vec::new();
        while !self.is_eof() && !self.is_end_kw(Keyword::Select) {
            self.expect_kw(Keyword::Case)?;
            let mut patterns = Vec::new();
            if !self.eat_kw(Keyword::Else) {
                loop {
                    if self.eat_kw(Keyword::Is) {
                        let op = self.parse_rel_op()?;
                        let rhs = self.parse_expr()?;
                        patterns.push(CasePattern::Is(op, rhs));
                    } else {
                        let first = self.parse_expr()?;
                        if self.eat_kw(Keyword::To) {
                            let upper = self.parse_expr()?;
                            patterns.push(CasePattern::Range(first, upper));
                        } else {
                            patterns.push(CasePattern::Value(first));
                        }
                    }
                    if !self.eat_kind(&TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.expect_stmt_end()?;
            let mut body = Vec::new();
            while !self.is_eof() && !self.is_kw(Keyword::Case) && !self.is_end_kw(Keyword::Select) {
                body.push(self.parse_stmt()?);
                self.skip_trivia();
            }
            arms.push(CaseArm { patterns, body });
        }

        self.expect_kw(Keyword::End)?;
        self.expect_kw(Keyword::Select)?;
        self.expect_stmt_end()?;
        Ok(Stmt {
            line,
            kind: StmtKind::SelectCase { scrutinee, arms },
        })
    }

    fn parse_rel_op(&mut self) -> Result<BinOp, SyntaxError> {
        let t = self.advance();
        match t.kind {
            TokenKind::Eq => Ok(BinOp::Eq),
            TokenKind::Ne => Ok(BinOp::Ne),
            TokenKind::Lt => Ok(BinOp::Lt),
            TokenKind::Le => Ok(BinOp::Le),
            TokenKind::Gt => Ok(BinOp::Gt),
            TokenKind::Ge => Ok(BinOp::Ge),
            TokenKind::Keyword(Keyword::Like) => Ok(BinOp::Like),
            _ => Err(self.err(&t, "Expected relational operator after `Case Is`")),
        }
    }

    fn parse_for_stmt(&mut self, line: usize) -> Result<Stmt, SyntaxError> {
        if self.eat_kw(Keyword::Each) {
            let var = self.expect_ident()?;
            self.expect_kw(Keyword::In)?;
            let iterable = self.parse_expr()?;
            self.expect_stmt_end()?;
            let mut body = Vec::new();
            while !self.is_eof() && !self.is_kw(Keyword::Next) {
                body.push(self.parse_stmt()?);
                self.skip_trivia();
            }
            self.expect_kw(Keyword::Next)?;
            if !self.is_stmt_end() {
                let _ = self.expect_ident()?;
            }
            self.expect_stmt_end()?;
            return Ok(Stmt {
                line,
                kind: StmtKind::ForEach {
                    var,
                    iterable,
                    body,
                },
            });
        }

        let var = self.expect_ident()?;
        if !self.eat_kind(&TokenKind::Eq) {
            let t = self.peek().clone();
            return Err(self.err(&t, "Expected `=` in For loop"));
        }
        let start = self.parse_expr()?;
        self.expect_kw(Keyword::To)?;
        let end = self.parse_expr()?;
        let step = if self.eat_kw(Keyword::Step) {
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect_stmt_end()?;
        let mut body = Vec::new();
        while !self.is_eof() && !self.is_kw(Keyword::Next) {
            body.push(self.parse_stmt()?);
            self.skip_trivia();
        }
        self.expect_kw(Keyword::Next)?;
        if !self.is_stmt_end() {
            let _ = self.expect_ident()?;
        }
        self.expect_stmt_end()?;
        Ok(Stmt {
            line,
            kind: StmtKind::For {
                var,
                start,
                end,
                step,
                body,
            },
        })
    }

    fn parse_do_stmt(&mut self, line: usize) -> Result<Stmt, SyntaxError> {
        let mut cond_at_start = false;
        let mut is_until = false;
        let mut cond = None;

        if self.eat_kw(Keyword::While) {
            cond_at_start = true;
            is_until = false;
            cond = Some(self.parse_expr()?);
        } else if self.eat_kw(Keyword::Until) {
            cond_at_start = true;
            is_until = true;
            cond = Some(self.parse_expr()?);
        }
        self.expect_stmt_end()?;

        let mut body = Vec::new();
        while !self.is_eof() && !self.is_kw(Keyword::Loop) {
            body.push(self.parse_stmt()?);
            self.skip_trivia();
        }
        self.expect_kw(Keyword::Loop)?;
        if cond.is_none() {
            if self.eat_kw(Keyword::While) {
                is_until = false;
                cond = Some(self.parse_expr()?);
            } else if self.eat_kw(Keyword::Until) {
                is_until = true;
                cond = Some(self.parse_expr()?);
            }
        }
        self.expect_stmt_end()?;
        Ok(Stmt {
            line,
            kind: StmtKind::DoLoop {
                cond_at_start,
                is_until,
                cond,
                body,
            },
        })
    }

    fn parse_expr(&mut self) -> Result<Expr, SyntaxError> {
        self.parse_bp(1)
    }

    /// Pratt parser following official VB6 operator precedence (lowest to highest):
    /// 1: Imp, 2: Eqv, 3: Xor, 4: Or, 5: And, 6: Not (prefix),
    /// 7: = <> < <= > >= Is Like, 8: &, 9: + -, 10: Mod, 11: \, 12: * /,
    /// 13: unary +/-, 14: ^ (right-assoc)
    fn parse_bp(&mut self, min_bp: u8) -> Result<Expr, SyntaxError> {
        let mut lhs = self.parse_prefix_expr()?;

        loop {
            if self.is_kw(Keyword::Is)
                && matches!(lhs.kind, ExprKind::TypeOfIs(_, _))
            {
                break;
            }
            let Some((op, l_bp, r_bp)) = self.peek_bin_op() else {
                break;
            };
            if l_bp < min_bp {
                break;
            }
            let line = self.peek().line;
            self.advance();
            let rhs = self.parse_bp(r_bp)?;
            lhs = Expr {
                line,
                kind: ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)),
            };
        }

        Ok(lhs)
    }

    fn peek_bin_op(&self) -> Option<(BinOp, u8, u8)> {
        match &self.peek().kind {
            TokenKind::Keyword(Keyword::Imp) => Some((BinOp::Imp, 1, 2)),
            TokenKind::Keyword(Keyword::Eqv) => Some((BinOp::Eqv, 3, 4)),
            TokenKind::Keyword(Keyword::Xor) => Some((BinOp::Xor, 5, 6)),
            TokenKind::Keyword(Keyword::Or) => Some((BinOp::Or, 7, 8)),
            TokenKind::Keyword(Keyword::And) => Some((BinOp::And, 9, 10)),
            TokenKind::Eq => Some((BinOp::Eq, 13, 14)),
            TokenKind::Ne => Some((BinOp::Ne, 13, 14)),
            TokenKind::Lt => Some((BinOp::Lt, 13, 14)),
            TokenKind::Le => Some((BinOp::Le, 13, 14)),
            TokenKind::Gt => Some((BinOp::Gt, 13, 14)),
            TokenKind::Ge => Some((BinOp::Ge, 13, 14)),
            TokenKind::Keyword(Keyword::Is) => Some((BinOp::Is, 13, 14)),
            TokenKind::Keyword(Keyword::Like) => Some((BinOp::Like, 13, 14)),
            TokenKind::Amp => Some((BinOp::Concat, 15, 16)),
            TokenKind::Plus => Some((BinOp::Add, 17, 18)),
            TokenKind::Minus => Some((BinOp::Sub, 17, 18)),
            TokenKind::Keyword(Keyword::Mod) => Some((BinOp::Mod, 19, 20)),
            TokenKind::Backslash => Some((BinOp::IntDiv, 21, 22)),
            TokenKind::Star => Some((BinOp::Mul, 23, 24)),
            TokenKind::Slash => Some((BinOp::Div, 23, 24)),
            TokenKind::Caret => Some((BinOp::Pow, 27, 26)), // right-associative
            _ => None,
        }
    }

    fn parse_prefix_expr(&mut self) -> Result<Expr, SyntaxError> {
        let line = self.peek().line;
        if self.eat_kw(Keyword::Not) {
            let rhs = self.parse_bp(12)?;
            return Ok(Expr {
                line,
                kind: ExprKind::Unary(UnaryOp::Not, Box::new(rhs)),
            });
        }
        if self.eat_kind(&TokenKind::Minus) {
            let rhs = self.parse_bp(25)?;
            return Ok(Expr {
                line,
                kind: ExprKind::Unary(UnaryOp::Neg, Box::new(rhs)),
            });
        }
        if self.eat_kind(&TokenKind::Plus) {
            let rhs = self.parse_bp(25)?;
            return Ok(Expr {
                line,
                kind: ExprKind::Unary(UnaryOp::Pos, Box::new(rhs)),
            });
        }
        self.parse_postfix_expr()
    }

    fn parse_postfix_expr(&mut self) -> Result<Expr, SyntaxError> {
        let mut expr = self.parse_primary_expr()?;
        loop {
            let line = self.peek().line;
            if self.eat_kind(&TokenKind::Dot) {
                let member = self.expect_member_name()?;
                expr = Expr {
                    line,
                    kind: ExprKind::Member {
                        object: Box::new(expr),
                        member,
                        is_bang: false,
                    },
                };
            } else if self.eat_kind(&TokenKind::Bang) {
                let member = self.expect_member_name()?;
                expr = Expr {
                    line,
                    kind: ExprKind::Member {
                        object: Box::new(expr),
                        member,
                        is_bang: true,
                    },
                };
            } else if self.eat_kind(&TokenKind::LParen) {
                let args = self.parse_paren_args()?;
                expr = Expr {
                    line,
                    kind: ExprKind::CallOrIndex {
                        callee: Box::new(expr),
                        args,
                    },
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_paren_args(&mut self) -> Result<Vec<CallArg>, SyntaxError> {
        let mut args = Vec::new();
        if self.eat_kind(&TokenKind::RParen) {
            return Ok(args);
        }
        loop {
            if matches!(self.peek().kind, TokenKind::Comma) {
                self.advance();
                args.push(CallArg::Missing);
                if self.eat_kind(&TokenKind::RParen) {
                    args.push(CallArg::Missing);
                    return Ok(args);
                }
                continue;
            }
            if let (TokenKind::Ident(name), TokenKind::Colon, TokenKind::Eq) = (
                &self.peek().kind,
                &self.peek_n(1).kind,
                &self.peek_n(2).kind,
            ) {
                let arg_name = name.clone();
                self.advance();
                self.advance();
                self.advance();
                let val = self.parse_expr()?;
                args.push(CallArg::Named(arg_name, val));
            } else {
                let val = self.parse_expr()?;
                args.push(CallArg::Positional(val));
            }
            if !self.eat_kind(&TokenKind::Comma) {
                break;
            }
            if self.eat_kind(&TokenKind::RParen) {
                args.push(CallArg::Missing);
                return Ok(args);
            }
        }
        if !self.eat_kind(&TokenKind::RParen) {
            let t = self.peek().clone();
            return Err(self.err(&t, "Expected `)` after arguments"));
        }
        Ok(args)
    }

    fn parse_primary_expr(&mut self) -> Result<Expr, SyntaxError> {
        let tok = self.peek().clone();
        let line = tok.line;
        match tok.kind {
            TokenKind::IntLit(n) => {
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::Int(n),
                })
            }
            TokenKind::FloatLit(f) => {
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::Float(f),
                })
            }
            TokenKind::StringLit(s) => {
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::String(s),
                })
            }
            TokenKind::DateLit(d) => {
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::Date(d),
                })
            }
            TokenKind::Keyword(Keyword::True) => {
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::Bool(true),
                })
            }
            TokenKind::Keyword(Keyword::False) => {
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::Bool(false),
                })
            }
            TokenKind::Keyword(Keyword::Null) => {
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::Null,
                })
            }
            TokenKind::Keyword(Keyword::Empty) => {
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::Empty,
                })
            }
            TokenKind::Keyword(Keyword::Nothing) => {
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::Nothing,
                })
            }
            TokenKind::Keyword(Keyword::Me) => {
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::Me,
                })
            }
            TokenKind::Keyword(Keyword::New) => {
                self.advance();
                let mut ty = self.expect_member_name()?;
                while self.eat_kind(&TokenKind::Dot) {
                    ty.push('.');
                    ty.push_str(&self.expect_member_name()?);
                }
                Ok(Expr {
                    line,
                    kind: ExprKind::New(ty),
                })
            }
            TokenKind::Keyword(Keyword::TypeOf) => {
                self.advance();
                let inner = self.parse_postfix_expr()?;
                self.expect_kw(Keyword::Is)?;
                let mut ty = self.expect_member_name()?;
                while self.eat_kind(&TokenKind::Dot) {
                    ty.push('.');
                    ty.push_str(&self.expect_member_name()?);
                }
                Ok(Expr {
                    line,
                    kind: ExprKind::TypeOfIs(Box::new(inner), ty),
                })
            }
            TokenKind::Ident(s) => {
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::Ident(s),
                })
            }
            // Contextual keywords (`Text`, `Input`, `Output`, `Binary`, `Read`, etc.) valid as identifiers/calls
            TokenKind::Keyword(kw) if is_contextual_ident_kw(kw) => {
                let s = tok.lexeme.clone();
                self.advance();
                Ok(Expr {
                    line,
                    kind: ExprKind::Ident(s),
                })
            }
            TokenKind::Dot => {
                self.advance();
                let member = self.expect_member_name()?;
                Ok(Expr {
                    line,
                    kind: ExprKind::WithMember(member),
                })
            }
            TokenKind::LParen => {
                self.advance();
                let inner = self.parse_expr()?;
                if !self.eat_kind(&TokenKind::RParen) {
                    let t = self.peek().clone();
                    return Err(self.err(&t, "Expected `)`"));
                }
                Ok(inner)
            }
            _ => Err(self.err(&tok, format!("Unexpected token `{}` in expression", tok.lexeme))),
        }
    }
}

fn is_contextual_ident_kw(kw: Keyword) -> bool {
    matches!(
        kw,
        Keyword::Text
            | Keyword::Binary
            | Keyword::Compare
            | Keyword::Base
            | Keyword::Explicit
            | Keyword::Input
            | Keyword::Output
            | Keyword::Append
            | Keyword::Random
            | Keyword::Access
            | Keyword::Read
            | Keyword::Shared
            | Keyword::Lock
    )
}
