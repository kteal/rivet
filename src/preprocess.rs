use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::diagnostics::{Diagnostic, ErrorKind};
use crate::lexer::{Token, TokenKind, lex};
use crate::source::{SourceMap, Span};

#[derive(Debug)]
pub enum PreprocessFileError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Diagnostic(Diagnostic),
}

impl From<Diagnostic> for PreprocessFileError {
    fn from(value: Diagnostic) -> Self {
        Self::Diagnostic(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MacroDef {
    ObjectLike(Vec<Token>),
    FunctionLike {
        params: Vec<String>,
        replacement: Vec<Token>,
    },
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ConditionalFrame {
    parent_active: bool,
    current_active: bool,
    branch_taken: bool,
    saw_else: bool,
}

struct TokenScanner {
    tokens: Vec<Token>,
    pos: usize,
}

impl TokenScanner {
    const fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    const fn is_done(&self) -> bool {
        self.pos == self.tokens.len()
    }

    fn peek(&self) -> Option<&Token> {
        if self.is_done() {
            None
        } else {
            Some(&self.tokens[self.pos])
        }
    }

    fn peek_kind(&self) -> Option<&TokenKind> {
        self.peek().map(|token| &token.kind)
    }

    fn advance(&mut self) -> Option<Token> {
        if self.is_done() {
            None
        } else {
            let token = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(token)
        }
    }

    fn expect(&mut self, expected: &TokenKind, name_span: Span) -> Result<Token, Diagnostic> {
        let token = self.advance();

        if let Some(token) = &token
            && &token.kind == expected
        {
            Ok(token.clone())
        } else if let Some(token) = token {
            Err(ErrorKind::ExpectedToken {
                expected: format!("{expected:?}"),
                found: format!("{:?}", token.kind),
            }
            .at(token.span))
        } else {
            Err(ErrorKind::UnexpectedEndOfInput.at(name_span))
        }
    }

    fn parse_macro_args(&mut self, name_span: Span) -> Result<Vec<Vec<Token>>, Diagnostic> {
        let open_token = self.expect(&TokenKind::LParen, name_span)?;
        let mut args = vec![];
        let mut current_arg = vec![];
        let mut paren_depth = 0;

        if self.peek_kind() == Some(&TokenKind::RParen) {
            self.advance();
            return Ok(args);
        }

        loop {
            let Some(token) = self.advance() else {
                return Err(ErrorKind::UnterminatedMacroInvocation.at(name_span));
            };

            if token.kind == TokenKind::LParen {
                paren_depth += 1;
                current_arg.push(token);
            } else if token.kind == TokenKind::RParen {
                if paren_depth == 0 {
                    args.push(current_arg);
                    break;
                }
                paren_depth -= 1;
                current_arg.push(token);
            } else if token.kind == TokenKind::Comma && paren_depth == 0 {
                args.push(current_arg);
                current_arg = vec![];
            } else if token.kind == TokenKind::Eof {
                return Err(ErrorKind::UnterminatedParenthesis.at(open_token.span));
            } else {
                current_arg.push(token);
            }
        }
        Ok(args)
    }
}

enum IncludeKind {
    Quoted,
    Angle,
}

struct IncludeName {
    kind: IncludeKind,
    name: String,
    span: Span,
}

struct IfExprParser<'a> {
    tokens: &'a [Token],
    pos: usize,
    macros: &'a HashMap<String, MacroDef>,
    fallback_span: Span,
}

impl<'a> IfExprParser<'a> {
    const fn new(
        tokens: &'a [Token],
        macros: &'a HashMap<String, MacroDef>,
        fallback_span: Span,
    ) -> Self {
        Self {
            tokens,
            pos: 0,
            macros,
            fallback_span,
        }
    }

    const fn is_done(&self) -> bool {
        self.pos == self.tokens.len()
    }

    fn peek(&self) -> Option<&'a Token> {
        if self.is_done() {
            None
        } else {
            Some(&self.tokens[self.pos])
        }
    }

    fn peek_kind(&self) -> Option<&'a TokenKind> {
        self.peek().map(|token| &token.kind)
    }

    fn advance(&mut self) -> Option<&'a Token> {
        if self.is_done() {
            None
        } else {
            let token = &self.tokens[self.pos];
            self.pos += 1;
            Some(token)
        }
    }

    fn expect(&mut self, expected: &TokenKind, span: Span) -> Result<(), Diagnostic> {
        let Some(token) = self.advance() else {
            return Err(ErrorKind::ExpectedTokenInIf {
                expected: format!("{expected:?}"),
            }
            .at(span));
        };

        if &token.kind == expected {
            Ok(())
        } else {
            Err(ErrorKind::ExpectedToken {
                expected: format!("{expected:?}"),
                found: format!("{:?}", token.kind),
            }
            .at(token.span))
        }
    }

    fn parse(mut self) -> Result<u64, Diagnostic> {
        if self.is_done() {
            return Err(ErrorKind::ExpectedIfExpression.at(self.fallback_span));
        }

        let value = self.parse_logical_or()?;
        if let Some(token) = self.peek() {
            return Err(ErrorKind::UnexpectedIfToken {
                found: format!("{:?}", token.kind),
            }
            .at(token.span));
        }
        Ok(value)
    }

    fn parse_logical_or(&mut self) -> Result<u64, Diagnostic> {
        let mut value = self.parse_logical_and()?;
        while self.peek_kind() == Some(&TokenKind::PipePipe) {
            self.advance();
            let right = self.parse_logical_and()?;
            value = u64::from(value != 0 || right != 0);
        }
        Ok(value)
    }

    fn parse_logical_and(&mut self) -> Result<u64, Diagnostic> {
        let mut value = self.parse_equality()?;
        while self.peek_kind() == Some(&TokenKind::AmpersandAmpersand) {
            self.advance();
            let right = self.parse_equality()?;
            value = u64::from(value != 0 && right != 0);
        }
        Ok(value)
    }

    fn parse_equality(&mut self) -> Result<u64, Diagnostic> {
        let mut value = self.parse_relational()?;
        loop {
            match self.peek_kind() {
                Some(TokenKind::EqualEqual) => {
                    self.advance();
                    let right = self.parse_relational()?;
                    value = u64::from(value == right);
                }
                Some(TokenKind::BangEqual) => {
                    self.advance();
                    let right = self.parse_relational()?;
                    value = u64::from(value != right);
                }
                _ => return Ok(value),
            }
        }
    }

    fn parse_relational(&mut self) -> Result<u64, Diagnostic> {
        let mut value = self.parse_unary()?;
        loop {
            match self.peek_kind() {
                Some(TokenKind::Less) => {
                    self.advance();
                    let right = self.parse_unary()?;
                    value = u64::from(value < right);
                }
                Some(TokenKind::LessEqual) => {
                    self.advance();
                    let right = self.parse_unary()?;
                    value = u64::from(value <= right);
                }
                Some(TokenKind::Greater) => {
                    self.advance();
                    let right = self.parse_unary()?;
                    value = u64::from(value > right);
                }
                Some(TokenKind::GreaterEqual) => {
                    self.advance();
                    let right = self.parse_unary()?;
                    value = u64::from(value >= right);
                }
                _ => return Ok(value),
            }
        }
    }

    fn parse_unary(&mut self) -> Result<u64, Diagnostic> {
        if self.peek_kind() == Some(&TokenKind::Bang) {
            self.advance();
            let value = self.parse_unary()?;
            return Ok(u64::from(value == 0));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<u64, Diagnostic> {
        let Some(token) = self.advance() else {
            return Err(ErrorKind::ExpectedIfExpression.at(self.fallback_span));
        };

        match &token.kind {
            TokenKind::IntLiteral { value, .. } => Ok(*value),
            TokenKind::Ident(name) if name == "defined" => self.parse_defined(token.span),
            TokenKind::Ident(name) => self.eval_identifier(name, token.span),
            TokenKind::LParen => {
                let value = self.parse_logical_or()?;
                self.expect(&TokenKind::RParen, token.span)?;
                Ok(value)
            }
            _ => Err(ErrorKind::UnexpectedIfToken {
                found: format!("{:?}", token.kind),
            }
            .at(token.span)),
        }
    }

    fn parse_defined(&mut self, defined_span: Span) -> Result<u64, Diagnostic> {
        if self.peek_kind() == Some(&TokenKind::LParen) {
            self.advance();
            let Some(token) = self.advance() else {
                return Err(ErrorKind::ExpectedParenthesizedMacroName.at(defined_span));
            };
            let TokenKind::Ident(name) = &token.kind else {
                return Err(ErrorKind::ExpectedParenthesizedMacroName.at(token.span));
            };
            let is_defined = self.macros.contains_key(name);
            self.expect(&TokenKind::RParen, token.span)?;
            return Ok(u64::from(is_defined));
        }

        let Some(token) = self.advance() else {
            return Err(ErrorKind::ExpectedDefinedMacroName.at(defined_span));
        };
        let TokenKind::Ident(name) = &token.kind else {
            return Err(ErrorKind::ExpectedDefinedMacroName.at(token.span));
        };
        Ok(u64::from(self.macros.contains_key(name)))
    }

    fn eval_identifier(&self, name: &str, span: Span) -> Result<u64, Diagnostic> {
        let Some(macro_def) = self.macros.get(name) else {
            return Ok(0);
        };

        match macro_def {
            MacroDef::ObjectLike(replacement) => match replacement.as_slice() {
                [
                    Token {
                        kind: TokenKind::IntLiteral { value, .. },
                        ..
                    },
                ] => Ok(*value),
                [] => Ok(0),
                _ => Err(ErrorKind::UnsupportedIfReplacement.at(span)),
            },
            MacroDef::FunctionLike { .. } => Err(ErrorKind::UnsupportedIfExpression.at(span)),
        }
    }
}

struct InputScanner {
    tokens: Vec<Token>,
    pos: usize,
}

impl InputScanner {
    const fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek_nth(&self, n: usize) -> &Token {
        self.tokens.get(self.pos + n).unwrap_or_else(|| {
            self.tokens
                .last()
                .expect("parser token stream should end with EOF")
        })
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.pos].clone();
        self.pos += 1;
        token
    }

    fn advance_if(&mut self, token: &TokenKind) -> Option<Token> {
        if self.peek_kind() == token {
            let out_token = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(out_token)
        } else {
            None
        }
    }

    fn expect(&mut self, expected: &TokenKind) -> Result<Token, Diagnostic> {
        let token = self.advance();

        if &token.kind == expected {
            Ok(token)
        } else {
            Err(ErrorKind::ExpectedToken {
                expected: format!("{expected:?}"),
                found: format!("{:?}", token.kind),
            }
            .at(token.span))
        }
    }

    fn expect_ident(&mut self) -> Result<(String, Span), Diagnostic> {
        let token = self.advance();

        match token {
            Token {
                kind: TokenKind::Ident(name),
                span,
            } => Ok((name, span)),

            token => Err(ErrorKind::ExpectedIdentifier {
                found: format!("{:?}", token.kind),
            }
            .at(token.span)),
        }
    }

    fn expect_include_name(&mut self) -> Result<IncludeName, Diagnostic> {
        let token = self.advance();
        match token {
            Token {
                kind: TokenKind::StringLiteral(bytes),
                span,
            } => {
                let name = String::from_utf8(bytes)
                    .map_err(|_| ErrorKind::InvalidIncludeEncoding.at(span))?;
                Ok(IncludeName {
                    kind: IncludeKind::Quoted,
                    name,
                    span,
                })
            }
            Token {
                kind: TokenKind::Less,
                span,
            } => {
                let mut include_path = String::new();
                loop {
                    match self.peek() {
                        Token {
                            kind: TokenKind::Ident(name),
                            ..
                        } => {
                            include_path.push_str(name);
                            self.advance();
                        }
                        Token {
                            kind: TokenKind::Dot,
                            ..
                        } => {
                            include_path.push('.');
                            self.advance();
                        }
                        Token {
                            kind: TokenKind::IntLiteral { value, .. },
                            ..
                        } => {
                            include_path.push_str(&value.to_string());
                            self.advance();
                        }
                        Token {
                            kind: TokenKind::Slash,
                            ..
                        } => {
                            include_path.push('/');
                            self.advance();
                        }
                        Token {
                            kind: TokenKind::Greater,
                            ..
                        } => {
                            self.advance();
                            break;
                        }
                        token => {
                            return Err(ErrorKind::UnexpectedIncludeToken {
                                found: format!("{:?}", token.kind),
                            }
                            .at(token.span));
                        }
                    }
                }
                if include_path.is_empty() {
                    return Err(ErrorKind::EmptyIncludePath.at(span));
                }
                Ok(IncludeName {
                    kind: IncludeKind::Angle,
                    name: include_path,
                    span,
                })
            }
            token => Err(ErrorKind::ExpectedIncludePath.at(token.span)),
        }
    }

    fn collect_until_newline(&mut self) -> Vec<Token> {
        let mut replacement = vec![];
        while !matches!(self.peek_kind(), TokenKind::Newline | TokenKind::Eof) {
            replacement.push(self.advance());
        }
        // We should only consume a newline, not eof
        self.advance_if(&TokenKind::Newline);
        replacement
    }

    fn skip_until_newline(&mut self) {
        while !matches!(self.peek_kind(), TokenKind::Newline | TokenKind::Eof) {
            self.advance();
        }
        // We should only consume a newline, not eof
        self.advance_if(&TokenKind::Newline);
    }

    fn collect_normal_tokens(&mut self) -> Vec<Token> {
        let mut output = vec![];
        while !matches!(
            self.peek_kind(),
            TokenKind::Newline | TokenKind::Hash | TokenKind::Eof
        ) {
            output.push(self.advance());
        }
        output
    }
}

struct Preprocessor<'a> {
    macros: HashMap<String, MacroDef>,
    conditionals: Vec<ConditionalFrame>,
    source_map: &'a mut SourceMap,
    include_dirs: Vec<PathBuf>,
}

impl<'a> Preprocessor<'a> {
    fn new(source_map: &'a mut SourceMap) -> Self {
        Self {
            macros: HashMap::new(),
            conditionals: vec![],
            source_map,
            include_dirs: vec![PathBuf::from("tests/programs/include")],
        }
    }

    fn is_active(&self) -> bool {
        self.conditionals
            .last()
            .is_none_or(|frame| frame.current_active)
    }

    fn resolve_angle_include_path(
        &self,
        file_name: &str,
        span: Span,
    ) -> Result<PathBuf, Diagnostic> {
        for dir in &self.include_dirs {
            let candidate = dir.join(file_name);
            if candidate.exists() {
                return Ok(candidate);
            }
        }
        Err(ErrorKind::UnknownSystemHeader {
            file_name: file_name.to_string(),
        }
        .at(span))
    }

    fn parse_macro_params(scanner: &mut InputScanner) -> Result<Vec<String>, Diagnostic> {
        scanner.expect(&TokenKind::LParen)?;
        let mut params = vec![];

        if scanner.peek_kind() == &TokenKind::RParen {
            scanner.advance();
            return Ok(params);
        }

        loop {
            let (param, _) = scanner.expect_ident()?;
            params.push(param);

            if scanner.peek_kind() == &TokenKind::Comma {
                scanner.advance();
                if scanner.peek_kind() == &TokenKind::RParen {
                    let token = scanner.peek();
                    return Err(ErrorKind::TrailingComma.at(token.span));
                }
                continue;
            }

            scanner.expect(&TokenKind::RParen)?;
            return Ok(params);
        }
    }

    fn parse_define(&mut self, scanner: &mut InputScanner) -> Result<(), Diagnostic> {
        if !self.is_active() {
            scanner.skip_until_newline();
            return Ok(());
        }
        scanner.expect(&TokenKind::Hash)?;
        scanner.expect_ident()?; // "define"
        let (macro_name, macro_name_span) = scanner.expect_ident()?;

        // FunctionLike macro definition
        let is_function_like = matches!(scanner.peek_kind(), TokenKind::LParen)
            && scanner.peek().span.start == macro_name_span.end;
        if is_function_like {
            let params = Self::parse_macro_params(scanner)?;
            let replacement = scanner.collect_until_newline();
            self.macros.insert(
                macro_name,
                MacroDef::FunctionLike {
                    params,
                    replacement,
                },
            );
        } else {
            let replacement = scanner.collect_until_newline();
            self.macros
                .insert(macro_name, MacroDef::ObjectLike(replacement));
        }
        Ok(())
    }

    fn parse_ifdef(
        &mut self,
        scanner: &mut InputScanner,
        inverted: bool,
    ) -> Result<(), Diagnostic> {
        scanner.expect(&TokenKind::Hash)?;
        scanner.expect_ident()?; // "ifdef" or "ifndef"
        let (macro_name, _) = scanner.expect_ident()?;
        scanner.skip_until_newline();

        let condition_met = self.macros.contains_key(&macro_name) ^ inverted;
        let parent_active = self.is_active();
        self.conditionals.push(ConditionalFrame {
            parent_active,
            current_active: parent_active && condition_met,
            branch_taken: condition_met,
            saw_else: false,
        });
        Ok(())
    }

    fn parse_else(&mut self, scanner: &mut InputScanner) -> Result<(), Diagnostic> {
        scanner.expect(&TokenKind::Hash)?;
        let else_token = scanner.expect(&TokenKind::KwElse)?; // "else"
        if self.conditionals.is_empty() {
            return Err(ErrorKind::ElseWithoutIf.at(else_token.span));
        }
        if let Some(frame) = self.conditionals.last()
            && frame.saw_else
        {
            return Err(ErrorKind::DuplicateElse.at(else_token.span));
        }
        if let Some(frame) = self.conditionals.last_mut() {
            frame.current_active = frame.parent_active && !frame.branch_taken;
            frame.branch_taken = true;
            frame.saw_else = true;
        }
        scanner.skip_until_newline();
        Ok(())
    }

    fn parse_endif(&mut self, scanner: &mut InputScanner) -> Result<(), Diagnostic> {
        scanner.expect(&TokenKind::Hash)?;
        let (_, span) = scanner.expect_ident()?; // "endif"
        if self.conditionals.is_empty() {
            return Err(ErrorKind::EndifWithoutIf.at(span));
        }
        self.conditionals.pop();
        scanner.skip_until_newline();
        Ok(())
    }

    fn parse_include(&mut self, scanner: &mut InputScanner) -> Result<Vec<Token>, Diagnostic> {
        if !self.is_active() {
            scanner.skip_until_newline();
            return Ok(vec![]);
        }

        scanner.expect(&TokenKind::Hash)?;
        scanner.expect_ident()?; // "include"
        let include = scanner.expect_include_name()?;
        scanner.skip_until_newline();

        let resolved_path = match include.kind {
            IncludeKind::Quoted => self
                .source_map
                .file(include.span.file_id)
                .path
                .parent()
                .ok_or_else(|| ErrorKind::MissingIncludeContext.at(include.span))?
                .join(&include.name),
            IncludeKind::Angle => self.resolve_angle_include_path(&include.name, include.span)?,
        };
        let source = fs::read_to_string(&resolved_path).map_err(|err| {
            ErrorKind::IncludeReadFailure {
                path: resolved_path.display().to_string(),
                reason: err.to_string(),
            }
            .at(include.span)
        })?;
        let mut included_tokens = self.process_source(&resolved_path, &source)?;
        if included_tokens.last().expect("got no included tokens").kind == TokenKind::Eof {
            included_tokens.pop();
        }
        Ok(included_tokens)
    }

    fn parse_if(&mut self, scanner: &mut InputScanner) -> Result<(), Diagnostic> {
        scanner.expect(&TokenKind::Hash)?;
        let if_token = scanner.expect(&TokenKind::KwIf)?;
        let tokens = scanner.collect_until_newline();

        let condition_met = IfExprParser::new(&tokens, &self.macros, if_token.span).parse()? != 0;
        let parent_active = self.is_active();
        self.conditionals.push(ConditionalFrame {
            parent_active,
            current_active: parent_active && condition_met,
            branch_taken: condition_met,
            saw_else: false,
        });
        Ok(())
    }

    fn parse_elif(&mut self, scanner: &mut InputScanner) -> Result<(), Diagnostic> {
        scanner.expect(&TokenKind::Hash)?;
        let (_, elif_span) = scanner.expect_ident()?; // "elif"

        if self.conditionals.is_empty() {
            scanner.skip_until_newline();
            return Err(ErrorKind::ElifWithoutIf.at(elif_span));
        }
        if let Some(frame) = self.conditionals.last()
            && frame.saw_else
        {
            scanner.skip_until_newline();
            return Err(ErrorKind::ElifAfterElse.at(elif_span));
        }
        let tokens = scanner.collect_until_newline();
        let frame = self.conditionals.last().expect("checked non-empty");
        let parent_active = frame.parent_active;
        let branch_taken = frame.branch_taken;

        let condition_met = if branch_taken {
            false
        } else {
            IfExprParser::new(&tokens, &self.macros, elif_span).parse()? != 0
        };

        let frame = self.conditionals.last_mut().expect("checked non-empty");
        frame.current_active = parent_active && !branch_taken && condition_met;
        frame.branch_taken = branch_taken || condition_met;
        Ok(())
    }

    fn expand_function_like(
        params: &[String],
        replacement: &[Token],
        args: &[Vec<Token>],
        call_span: Span,
    ) -> Result<Vec<Token>, Diagnostic> {
        if params.len() != args.len() {
            return Err(ErrorKind::MacroArgumentCount {
                parameters: params.len(),
                arguments: args.len(),
            }
            .at(call_span));
        }
        let map: HashMap<&String, &Vec<Token>> = params.iter().zip(args.iter()).collect();

        let mut output = vec![];
        for token in replacement {
            if let TokenKind::Ident(name) = &token.kind
                && let Some(arg) = map.get(&name)
            {
                output.extend(arg.iter().cloned());
            } else {
                output.push(token.clone());
            }
        }
        Ok(output)
    }

    fn expand_macro_use(
        &self,
        scanner: &mut TokenScanner,
        name: &str,
        name_token: Token,
    ) -> Result<Vec<Token>, Diagnostic> {
        match self.macros.get(name).unwrap().clone() {
            MacroDef::ObjectLike(replacement) => Ok(replacement),
            MacroDef::FunctionLike {
                params,
                replacement,
            } => {
                if scanner.peek_kind() != Some(&TokenKind::LParen) {
                    return Ok(vec![name_token]);
                }

                let args = scanner.parse_macro_args(name_token.span)?;
                let expanded_replacement =
                    Self::expand_function_like(&params, &replacement, &args, name_token.span)?;
                Ok(expanded_replacement)
            }
        }
    }

    fn expand_tokens(
        &mut self,
        tokens: Vec<Token>,
        active_macros: &mut HashSet<String>,
    ) -> Result<Vec<Token>, Diagnostic> {
        let mut scanner = TokenScanner::new(tokens);
        let mut output = vec![];

        while !scanner.is_done() {
            let token = scanner.advance().expect("should not have reached EOF");

            if let TokenKind::Ident(name) = &token.kind
                && self.macros.contains_key(name)
            {
                if active_macros.contains(name) {
                    output.push(token);
                } else {
                    active_macros.insert(name.clone());
                    let replacement = self.expand_macro_use(&mut scanner, name, token.clone())?;
                    let rescanned = self.expand_tokens(replacement, active_macros)?;
                    active_macros.remove(name);
                    output.extend(rescanned.iter().cloned());
                }
            } else {
                output.push(token);
            }
        }

        Ok(output)
    }

    fn process_scanner(&mut self, scanner: &mut InputScanner) -> Result<Vec<Token>, Diagnostic> {
        let mut output = vec![];
        let conditional_depth = self.conditionals.len();
        while scanner.peek_kind() != &TokenKind::Eof {
            match scanner.peek_kind() {
                TokenKind::Hash => {
                    let token = scanner.peek_nth(1).clone();

                    match token.kind {
                        TokenKind::Ident(name) => match name.as_str() {
                            "define" => self.parse_define(scanner)?,
                            "ifdef" => self.parse_ifdef(scanner, false)?,
                            "ifndef" => self.parse_ifdef(scanner, true)?,
                            "endif" => self.parse_endif(scanner)?,
                            "include" => {
                                let included = self.parse_include(scanner)?;
                                output.extend(included);
                            }
                            "elif" => self.parse_elif(scanner)?,
                            _ => {
                                if self.is_active() {
                                    return Err(
                                        ErrorKind::UnsupportedDirective { name }.at(token.span)
                                    );
                                }
                                scanner.skip_until_newline();
                            }
                        },
                        TokenKind::KwElse => self.parse_else(scanner)?,
                        TokenKind::KwIf => self.parse_if(scanner)?,
                        kind => {
                            return Err(ErrorKind::ExpectedDirective {
                                kind: format!("{kind:?}"),
                            }
                            .at(token.span));
                        }
                    }
                }
                TokenKind::Newline => {
                    scanner.advance();
                }
                // macros used after definition
                _ => {
                    let chunk = scanner.collect_normal_tokens();
                    if self.is_active() {
                        let expanded = self.expand_tokens(chunk, &mut HashSet::new())?;
                        output.extend(expanded.iter().cloned());
                    }
                }
            }
        }

        let eof = scanner.expect(&TokenKind::Eof)?;
        if self.conditionals.len() != conditional_depth {
            return Err(ErrorKind::UnterminatedConditional.at(eof.span));
        }
        output.push(eof);
        Ok(output)
    }

    fn process_source(&mut self, path: &Path, source: &str) -> Result<Vec<Token>, Diagnostic> {
        let file_id = self
            .source_map
            .add_file(path, splice_escaped_newlines(source));
        let tokens = lex(&self.source_map.file(file_id).text, file_id)?;
        self.process_scanner(&mut InputScanner::new(tokens))
    }
}

/// Expands directives in tokens lexed from a file registered in `sources`.
/// Included files are registered in the same map, even on failure.
///
/// # Errors
///
/// Returns a [`Diagnostic`] for malformed directives or failed includes.
///
/// # Panics
///
/// The token stream must end with EOF and its file IDs must belong to `sources`.
pub fn preprocess(tokens: Vec<Token>, sources: &mut SourceMap) -> Result<Vec<Token>, Diagnostic> {
    Preprocessor::new(sources).process_scanner(&mut InputScanner::new(tokens))
}

/// Reads the root file and registers it and its includes in `sources`.
/// The caller retains the map even if preprocessing fails.
///
/// # Errors
///
/// Returns a [`PreprocessFileError`] for an unreadable root file or a
/// source diagnostic from lexing or preprocessing.
pub fn preprocess_file(
    path: &Path,
    sources: &mut SourceMap,
) -> Result<Vec<Token>, PreprocessFileError> {
    let source = fs::read_to_string(path).map_err(|source| PreprocessFileError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(Preprocessor::new(sources).process_source(path, &source)?)
}

#[must_use]
pub fn splice_escaped_newlines(source: &str) -> String {
    source.replace("\\\r\n", "").replace("\\\n", "")
}
