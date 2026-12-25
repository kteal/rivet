use crate::source::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub declarations: Vec<ExternalDecl>,
    pub eof_span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExternalDecl {
    Declaration(DeclarationGroup),
    FunctionDef(FunctionDef),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionDef {
    pub base_ty: ParsedType,
    pub spec_span: Span,
    pub storage_class: Option<StorageClass>,
    pub declarator: Declarator,
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamDecl {
    pub base_ty: ParsedType,
    pub spec_span: Span,
    pub declarator: Declarator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enumerator {
    pub name: String,
    pub name_span: Span,
    pub value: Option<Expr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    Decl(DeclarationGroup),
    Return {
        expr: Option<Expr>,
        span: Span,
    },
    Block(Vec<Self>),
    If {
        cond: Expr,
        then_branch: Box<Self>,
        else_branch: Option<Box<Self>>,
    },
    While {
        cond: Expr,
        body: Box<Self>,
    },
    DoWhile {
        body: Box<Self>,
        cond: Expr,
    },
    ExprStatement(Expr),
    Empty,
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
    For {
        init: Option<Box<Self>>, // VarDecl, Assign, ExprStatement, Empty
        cond: Option<Expr>,
        post: Option<Expr>,
        body: Box<Self>,
    },
    Switch {
        cond: Expr,
        body: Box<Self>,
        span: Span,
    },
    Case {
        value: Expr,
        body: Box<Self>,
        span: Span,
    },
    Default {
        body: Box<Self>,
        span: Span,
    },
    Typedef(DeclarationGroup),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Initializer {
    Expr(Expr),
    List(Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberAccessKind {
    Direct,
    Pointer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    IntLiteral {
        value: u64,
        suffix: IntLiteralSuffix,
        base: IntLiteralBase,
        span: Span,
    },
    Variable {
        name: String,
        span: Span,
    },
    Binary {
        op: BinaryOp,
        op_span: Span,
        left: Box<Self>,
        right: Box<Self>,
    },
    Unary {
        op: UnaryOp,
        op_span: Span,
        expr: Box<Self>,
    },
    Call {
        callee: Box<Self>,
        args: Vec<Self>,
        span: Span,
    },
    Assign {
        target: Box<Self>,
        op_span: Span,
        value: Box<Self>,
    },
    CompoundAssign {
        target: Box<Self>,
        op: BinaryOp,
        op_span: Span,
        value: Box<Self>,
    },
    PrefixInc {
        expr: Box<Self>,
        op_span: Span,
    },
    PrefixDec {
        expr: Box<Self>,
        op_span: Span,
    },
    PostfixInc {
        expr: Box<Self>,
        op_span: Span,
    },
    PostfixDec {
        expr: Box<Self>,
        op_span: Span,
    },
    Index {
        base: Box<Self>,
        index: Box<Self>,
        span: Span,
    },
    Cast {
        ty: ParsedType,
        expr: Box<Self>,
        span: Span,
    },
    SizeOfType {
        ty: ParsedType,
        span: Span,
    },
    SizeOfExpr {
        expr: Box<Self>,
        span: Span,
    },
    StringLiteral {
        bytes: Vec<u8>,
        span: Span,
    },
    Member {
        base: Box<Self>,
        access: MemberAccessKind,
        field: String,
        field_span: Span,
        op_span: Span,
    },
    Conditional {
        condition: Box<Self>,
        true_expr: Box<Self>,
        false_expr: Box<Self>,
        span: Span,
    },
    BoolLiteral {
        value: bool,
        span: Span,
    },
}

impl Expr {
    #[must_use]
    pub const fn diagnostic_span(&self) -> Span {
        match self {
            Self::IntLiteral { span, .. }
            | Self::Variable { span, .. }
            | Self::Index { span, .. }
            | Self::Cast { span, .. }
            | Self::Call { span, .. }
            | Self::SizeOfType { span, .. }
            | Self::SizeOfExpr { span, .. }
            | Self::StringLiteral { span, .. }
            | Self::Conditional { span, .. }
            | Self::BoolLiteral { span, .. } => *span,
            Self::Unary { op_span, .. }
            | Self::Binary { op_span, .. }
            | Self::Assign { op_span, .. }
            | Self::CompoundAssign { op_span, .. }
            | Self::PrefixInc { op_span, .. }
            | Self::PrefixDec { op_span, .. }
            | Self::PostfixInc { op_span, .. }
            | Self::PostfixDec { op_span, .. }
            | Self::Member { op_span, .. } => *op_span,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    BitAnd,
    BitXor,
    BitOr,
    ShiftLeft,
    ShiftRight,
    LogicalAnd,
    LogicalOr,
    Comma,
}

impl std::fmt::Display for BinaryOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let op = match self {
            Self::Add => "+",
            Self::Subtract => "-",
            Self::Multiply => "*",
            Self::Divide => "/",
            Self::Remainder => "%",
            Self::Equal => "==",
            Self::NotEqual => "!=",
            Self::Less => "<",
            Self::LessEqual => "<=",
            Self::Greater => ">",
            Self::GreaterEqual => ">=",
            Self::BitAnd => "&",
            Self::BitOr => "|",
            Self::BitXor => "^",
            Self::ShiftLeft => "<<",
            Self::ShiftRight => ">>",
            Self::LogicalAnd => "&&",
            Self::LogicalOr => "||",
            Self::Comma => ",",
        };

        write!(f, "{op}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    LogicalNot,
    BitwiseNot,
    Dereference,
    AddressOf,
}

impl std::fmt::Display for UnaryOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let op = match self {
            Self::Negate => "-",
            Self::LogicalNot => "!",
            Self::BitwiseNot => "~",
            Self::AddressOf => "&",
            Self::Dereference => "*",
        };

        write!(f, "{op}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntLiteralSuffix {
    None,
    Unsigned,
    Long,
    UnsignedLong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntLiteralBase {
    Decimal,
    Hex,
}

impl IntLiteralBase {
    #[must_use]
    pub const fn radix(&self) -> u32 {
        match self {
            Self::Decimal => 10,
            Self::Hex => 16,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedType {
    Int,
    UnsignedInt,
    Char,
    SignedChar,
    UnsignedChar,
    Long,
    UnsignedLong,
    Short,
    UnsignedShort,
    Bool,
    Void,
    Pointer(Box<Self>),
    Array {
        element: Box<Self>,
        len: Option<Box<Expr>>,
    },
    TypedefName {
        name: String,
        span: Span,
    },
    Function {
        return_type: Box<Self>,
        params: Vec<ParamDecl>,
    },
    Struct {
        name: Option<String>,
        fields: Option<Vec<DeclarationGroup>>,
    },
    Enum {
        name: Option<String>,
        enumerators: Option<Vec<Enumerator>>,
    },
}

// One declarator inside a declaration, plus its optional initializer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitDeclarator {
    pub declarator: Declarator,
    pub initializer: Option<Initializer>,
}

// The part of a declaration that contains the name and pointer/array shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declarator {
    pub kind: DeclaratorKind,
}

impl Declarator {
    pub(crate) fn name(&self) -> Option<(&str, Span)> {
        match &self.kind {
            DeclaratorKind::Name { name, name_span } => Some((name, *name_span)),
            DeclaratorKind::Pointer(inner)
            | DeclaratorKind::Array { inner, .. }
            | DeclaratorKind::Function { inner, .. }
            | DeclaratorKind::Grouped(inner) => inner.name(),
            DeclaratorKind::Abstract => None,
        }
    }

    fn innermost_derived(&self) -> Option<&DeclaratorKind> {
        match &self.kind {
            DeclaratorKind::Name { .. } | DeclaratorKind::Abstract => None,
            DeclaratorKind::Grouped(inner) => inner.innermost_derived(),
            DeclaratorKind::Pointer(inner)
            | DeclaratorKind::Array { inner, .. }
            | DeclaratorKind::Function { inner, .. } => {
                inner.innermost_derived().or(Some(&self.kind))
            }
        }
    }

    pub(crate) fn function_params(&self) -> Option<&[ParamDecl]> {
        match self.innermost_derived() {
            Some(DeclaratorKind::Function { params, .. }) => Some(params),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclaratorKind {
    Name {
        name: String,
        name_span: Span,
    },
    Pointer(Box<Declarator>),
    Array {
        inner: Box<Declarator>,
        len: Option<Box<Expr>>,
    },
    Function {
        inner: Box<Declarator>,
        params: Vec<ParamDecl>,
    },
    Grouped(Box<Declarator>),
    Abstract,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageClass {
    Typedef,
    Static,
    Extern,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclarationGroup {
    pub base_ty: ParsedType,
    pub spec_span: Span,
    pub declarators: Vec<InitDeclarator>,
    pub storage_class: Option<StorageClass>,
}
