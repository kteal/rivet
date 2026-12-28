use std::fmt;

use crate::ast::{BinaryOp, UnaryOp};
use crate::const_eval::{ConstEvalError, ConstEvalErrorKind};
use crate::source::{SourceMap, Span};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: ErrorKind,
    pub span: Span,
}

impl Diagnostic {
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        self.kind.code()
    }

    /// # Panics
    ///
    /// Panics if the span's file ID does not belong to this source map.
    #[must_use]
    pub fn render(&self, sources: &SourceMap) -> String {
        let loc = sources.location(self.span);
        format!(
            "{}:{}:{}: error[{}]: {}",
            loc.path.display(),
            loc.line,
            loc.column,
            self.code(),
            self.kind
        )
    }
}

impl ErrorKind {
    #[must_use]
    pub const fn at(self, span: Span) -> Diagnostic {
        Diagnostic { kind: self, span }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Callee {
    Named(String),
    NamedPointer(String),
    Indirect,
}

impl fmt::Display for Callee {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Named(name) => write!(f, "function '{name}'"),
            Self::NamedPointer(name) => write!(f, "function pointer '{name}'"),
            Self::Indirect => f.write_str("function pointer"),
        }
    }
}

macro_rules! diagnostics {
    ($($number:literal $name:ident $({ $($field:ident: $ty:ty),+ })? => $message:literal;)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(u16)]
        pub enum ErrorCode {
            $($name = $number,)+
        }

        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum ErrorKind {
            $($name $({ $($field: $ty),+ })?,)+
        }

        impl ErrorKind {
            #[must_use]
            pub const fn code(&self) -> ErrorCode {
                match self {
                    $(Self::$name $({ $($field: _),+ })? => ErrorCode::$name,)+
                }
            }
        }

        impl fmt::Display for ErrorKind {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $(Self::$name $({ $($field),+ })? => write!(f, $message $(, $($field = $field),+)?),)+
                }
            }
        }
    };
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "E{:04}", *self as u16)
    }
}

impl From<ConstEvalError> for Diagnostic {
    fn from(error: ConstEvalError) -> Self {
        let kind = match error.kind {
            ConstEvalErrorKind::DivisionByZero => ErrorKind::ConstantDivisionByZero,
            ConstEvalErrorKind::RemainderByZero => ErrorKind::ConstantRemainderByZero,
            ConstEvalErrorKind::InvalidShift => ErrorKind::InvalidConstantShift,
            ConstEvalErrorKind::Overflow => ErrorKind::ConstantOverflow,
            ConstEvalErrorKind::NotConstant => ErrorKind::NotConstant,
        };
        kind.at(error.span)
    }
}

diagnostics! {
    // Lexing
    1 UnexpectedCharacter { ch: char } => "unexpected character '{ch}'";
    2 ExpectedHexDigit { hex_x: char } => "expected hex digit after '0{hex_x}'";
    3 DuplicateUnsignedSuffix => "duplicate 'U' integer suffix";
    4 UnsupportedLongLongSuffix => "'long long' integer suffix is not supported";
    5 IntegerLiteralOutOfRange { text: String } => "integer literal out of range: {text}";
    6 OctalEscapeOutOfRange => "octal escape sequence out of range";
    7 MissingHexEscapeDigit => "hexadecimal escape sequence requires at least one digit";
    8 HexEscapeOutOfRange => "hexadecimal escape sequence out of range";
    9 UnterminatedEscape => "unterminated escape sequence";
    10 UnknownEscape { c: char } => "unknown escape sequence '\\{c}'";
    11 UnterminatedCharacter => "unterminated character constant";
    12 EmptyCharacter => "empty character constant";
    13 UnsupportedMultiCharacter => "multi-character constants are not supported";
    14 UnterminatedString => "unterminated string literal";
    15 UnsupportedNonAsciiString => "non-ASCII string literals are not supported";
    16 UnterminatedComment => "unterminated block comment";

    // Preprocessing
    101 UnexpectedEndOfInput => "reached EOF";
    102 UnterminatedMacroInvocation => "reached unterminated '(' in macro invocation";
    103 UnterminatedParenthesis => "unterminated '(' (reached EOF), needs ')'";
    104 ExpectedTokenInIf { expected: String } =>
        "expected {expected}, reached end of #if expression";
    105 ExpectedIfExpression => "expected #if expression";
    106 UnexpectedIfToken { found: String } => "unexpected token in #if expression: {found}";
    107 ExpectedParenthesizedMacroName => "expected macro name after 'defined('";
    108 ExpectedDefinedMacroName => "expected macro name after 'defined'";
    109 UnsupportedIfReplacement => "unsupported #if macro replacement";
    110 UnsupportedIfExpression => "unsupported #if expression";
    111 InvalidIncludeEncoding => "failed to convert bytes to string";
    112 UnexpectedIncludeToken { found: String } => "unexpected '{found}' in include path";
    113 EmptyIncludePath => "empty angle include path";
    114 ExpectedIncludePath => "expected include path";
    115 MissingIncludeContext => "cannot resolve quoted include without source file path";
    116 UnknownSystemHeader { file_name: String } =>
        "cannot resolve angle include '<{file_name}>'";
    117 ElseWithoutIf => "cannot use #else without opening conditional macro";
    118 DuplicateElse => "cannot use duplicate #else";
    119 EndifWithoutIf => "cannot use #endif without opening conditional macro";
    120 ElifWithoutIf => "cannot use #elif without opening conditional macro";
    121 ElifAfterElse => "cannot use #elif after #else";
    122 MacroArgumentCount { parameters: usize, arguments: usize } =>
        "macro was defined with '{parameters}' parameters, cannot be called with '{arguments}' arguments";
    123 UnsupportedDirective { name: String } => "unsupported preprocessor directive '{name}'";
    124 ExpectedDirective { kind: String } =>
        "expected preprocessor directive after '#', got '{kind}'";
    125 UnterminatedConditional => "unterminated conditional directive";
    126 IncludeReadFailure { path: String, reason: String } =>
        "cannot read included file '{path}': {reason}";

    // Syntax
    201 ExpectedToken { expected: String, found: String } =>
        "expected {expected}, found {found}";
    202 ExpectedDeclarator => "expected declarator";
    203 RepeatedSpecifier { category: String } => "multiple {category} specifiers";
    204 ExpectedIdentifier { found: String } => "expected identifier token, got '{found}'";
    205 DuplicateTypedefName { name: String } => "duplicate typedef with name '{name}'";
    206 TrailingComma => "trailing comma";
    207 ExpectedFunctionDeclarator => "expected function declarator before function body";
    208 EmptyStruct => "struct must have at least one field";
    209 ExpectedStructTag => "expected struct tag name or '{{' after 'struct'";
    210 EmptyEnum => "enum must have at least one enumerator";
    211 ExpectedEnumTag => "expected enum tag name or '{{' after 'enum'";
    212 MultipleStorageClasses => "multiple storage classes in declaration specifier";
    213 ConflictingStructSpecifiers => "cannot combine struct with other type specifiers";
    214 ConflictingEnumSpecifiers => "cannot combine enum with other type specifiers";
    215 ExpectedDeclarationSpecifier { found: String } =>
        "expected declaration specifier, found {found}";
    216 MultipleTypedefNames => "multiple typedef names in declaration specifier";
    217 MultipleStructSpecifiers => "multiple struct specifiers";
    218 MultipleEnumSpecifiers => "multiple enum specifiers";
    219 ConflictingTypedefSpecifiers =>
        "cannot combine typedef name with other type specifiers";
    220 MissingTypeSpecifier => "type specifier required";
    221 InvalidTypeCombination => "unsupported or invalid type specifier combination";
    222 TypedefInitializer => "typedef declarator cannot have an initializer";
    223 FieldInitializer => "struct field cannot have initializer";
    224 ExpectedExpression { found: String } => "expected expression, found {found}";
    225 UnsupportedLocalStorageClass => "storage class is not supported in local declarations";

    // Types and conversions
    301 InvalidCast { source: String, target: String } =>
        "cannot cast type '{source}' to '{target}'";
    302 NotObjectType { ty: String } => "'{ty}' type is not an object type";
    303 NonScalarOperands { op: BinaryOp, left: String, right: String } =>
        "operator '{op}' requires scalar operands, got '{left}' and '{right}'";
    304 InvalidBinaryOperation { op: BinaryOp, left: String, right: String } =>
        "cannot perform binary operation '{op}' on types '{left}' and '{right}'";
    305 InvalidBinaryOperands { op: BinaryOp, left: String, right: String } =>
        "invalid operands to binary operator '{op}'\nleft operand has type '{left}'\nright operand has type '{right}'";
    306 DereferenceNonPointer { ty: String } => "cannot dereference non-pointer type '{ty}'";
    307 IntegerLiteralTooLarge { value: u64, ty: String } =>
        "integer literal '{value}' is too large for type '{ty}'";
    308 InvalidIncrement { ty: String } => "cannot increment or decrement value of type '{ty}'";
    309 InvalidUnaryOperand { op: UnaryOp, ty: String } =>
        "cannot perform unary operation '{op}' on non-integer type '{ty}'";
    310 NotCallable { ty: String } => "type '{ty}' is not callable";
    311 ArgumentCount { callee: Callee, actual: usize, expected: usize } =>
        "call to {callee} has {actual} arguments, declaration has {expected}";
    312 InvalidArgument { source: String, target: String } =>
        "cannot pass value of type '{source}' to parameter of type '{target}'";
    313 NonIntegerIndex { ty: String } => "array index must be integer type, found '{ty}'";
    314 NotIndexable { ty: String } => "cannot index expression of type '{ty}'";
    315 MemberOfNonPointer { field: String, ty: String } =>
        "cannot access field '{field}' through non-pointer type '{ty}'";
    316 MemberOfNonStruct { field: String, ty: String } =>
        "cannot access field '{field}' through pointer to non-struct type '{ty}'";
    317 UnknownField { field: String, ty: String } =>
        "type '{ty}' has no field named '{field}'";
    318 NonScalarCondition { ty: String } =>
        "conditional operator must have scalar type, found '{ty}'";
    319 IncompatibleConditionalOperands { left: String, right: String } =>
        "incompatible operand types in conditional expression ('{left}' and '{right}')";
    320 UnsupportedStructConditional =>
        "struct-valued conditional expressions are not yet supported";
    321 InvalidAssignment { source: String, target: String } =>
        "cannot assign value of type '{source}' to variable of type '{target}'";
    322 InvalidStringInitializer { ty: String } =>
        "cannot initialize array of type '{ty}' from string literal";
    323 StringInitializerTooLong { initialized_len: usize, array_len: usize } =>
        "string literal initializer has {initialized_len} bytes including NUL, but array has length {array_len}";
    324 ExcessArrayInitializers { array_len: usize, count: usize } =>
        "array initializer list must have <= '{array_len}' elements, has '{count}' elements";
    325 InvalidArrayElement { source: String, target: String } =>
        "cannot assign value of type '{source}' to array of type '{target}'";
    326 ExpectedArrayInitializerList => "array must be initialized with list";
    327 ScalarInitializerList { ty: String } =>
        "cannot initialize scalar type '{ty}' with list";
    328 UnsupportedStructInitializer => "struct initializers are not supported";
    329 NonIntegerSwitch { ty: String } =>
        "switch condition must be integer type, found '{ty}'";
    330 UnexpectedReturnValue { ty: String } =>
        "function returning '{ty}' cannot have a return value";
    331 InvalidReturnType { source: String, target: String } =>
        "cannot return value of type '{source}' from function returning '{target}'";
    332 MissingReturnValue { ty: String } =>
        "function returning '{ty}' requires a return value";
    333 SizeofFunction => "invalid application of 'sizeof' to a function type";
    334 SizeofIncomplete { ty: String } =>
        "invalid application of 'sizeof' to incomplete type '{ty}'";

    // Declarations and names
    401 UndeclaredIdentifier { name: String } => "undeclared identifier '{name}'";
    402 MissingArrayBound => "array size must be specified or inferred from an initializer";
    403 DuplicateLocal { name: String } => "duplicate local variable '{name}'";
    404 NotAnObject { name: String } => "'{name}' is not an object";
    405 DuplicateOrdinaryIdentifier { name: String } =>
        "duplicate ordinary identifier '{name}'";
    406 EnumeratorOutOfRange { name: String } =>
        "enum constant '{name}' is outside range of int";
    407 EnumRedefinition { name: String } => "redefinition of enum '{name}'";
    408 TagPreviouslyStruct { name: String } =>
        "tag '{name}' was previously declared as a struct";
    409 UnknownEnumTag { name: String } => "unknown enum tag '{name}'";
    410 AnonymousEnumWithoutEnumerators => "anonymous enum must define enumerators";
    411 TagPreviouslyEnum { name: String } => "tag '{name}' was previously declared as an enum";
    412 StructRedefinition { name: String } => "redefinition of struct '{name}'";
    413 AnonymousStructWithoutFields => "anonymous struct must have a definition";
    414 UnknownTypedef { name: String } => "unknown typedef '{name}'";
    415 VoidParameter => "cannot have 'void' parameter type";
    416 FunctionArrayElement => "array element cannot have function type";
    417 IncompleteArrayElement { ty: String } => "array element has incomplete type '{ty}'";
    418 NonPositiveArrayLength { array_len: i64 } =>
        "array length must be greater than 0, got '{array_len}'";
    419 ArrayReturnType => "function cannot return an array";
    420 FunctionReturnType => "function cannot return a function";
    421 FunctionConflictsWithObject { name: String } =>
        "function '{name}' conflicts with existing global variable declaration";
    422 ConflictingReturnTypes { previous: String, current: String } =>
        "function declaration and definition must have same return type, got '{previous}' and '{current}'";
    423 ConflictingParameterTypes { previous: String, current: String } =>
        "function declaration and definition must have same parameter types, got '{previous}' and '{current}'";
    424 ConflictingLinkage { name: String } =>
        "function '{name}' declared with conflicting linkage";
    425 DuplicateFunctionDefinition { name: String } =>
        "duplicate function definition '{name}'";
    426 FunctionConflictsWithEnumerator { name: String } =>
        "function '{name}' conflicts with existing enum constant";
    427 FunctionConflictsWithTypedef { name: String } =>
        "function '{name}' conflicts with existing typedef";
    428 DuplicateGlobalDefinition { name: String } => "duplicate global definition '{name}'";
    429 ObjectConflictsWithFunction { name: String } =>
        "global variable '{name}' conflicts with existing function declaration";
    430 ObjectConflictsWithEnumerator { name: String } =>
        "global variable '{name}' conflicts with existing enum constant";
    431 ObjectConflictsWithTypedef { name: String } =>
        "global variable '{name}' conflicts with existing typedef";
    432 DuplicateEnumerator { name: String } => "duplicate enumerator '{name}'";
    433 DuplicateTypedef { name: String } => "duplicate typedef '{name}'";
    434 UnsupportedBlockFunction => "function declarations are not supported inside blocks";
    435 MissingParameterName => "expected parameter name in function definition";
    436 MissingMain => "no 'main' function found";
    437 FunctionInitializer => "function declaration cannot have an initializer";

    // Expressions and statements
    501 AssignmentToNonLvalue => "cannot assign to non-lvalue expression";
    502 AssignmentToArray => "cannot assign to array expression";
    503 CaseOutsideSwitch => "cannot declare 'case' outside of 'switch' context";
    504 DuplicateCase { promoted_value: i64 } => "duplicate case value '{promoted_value}'";
    505 DefaultOutsideSwitch => "cannot declare 'default' outside of 'switch' context";
    506 DuplicateDefault => "duplicate default label";
    507 BreakOutsideLoop => "cannot use 'break' outside of a loop or switch";
    508 ContinueOutsideLoop => "cannot use 'continue' outside of a loop";

    // Constant evaluation
    601 ConstantDivisionByZero => "division by zero in integer constant expression";
    602 ConstantRemainderByZero => "remainder by zero in integer constant expression";
    603 ConstantOverflow => "integer overflow in constant expression";
    604 InvalidConstantShift => "invalid shift in integer constant expression";
    605 NotConstant => "expression is not an integer constant expression";
    606 NonIntegerConstant { ty: String } =>
        "expected integer constant expression, found type '{ty}'";

    // RV32 limits
    701 StackFrameOverflow => "stack frame exceeds supported size";
    702 ArraySizeOverflow => "array size exceeds the RV32 address space";
    703 TooManyParameters { name: String, count: usize } =>
        "too many parameters in function {name}, got {count}, max 8";
    704 TooManyArguments { callee: Callee, count: usize } =>
        "too many arguments in call to {callee}, got {count}, max 8";
    705 MemberOffsetOverflow => "struct member offset exceeds the RV32 address space";
}
