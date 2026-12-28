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
    (
        enum ErrorKind {
            $(
                #[error($number:literal, $message:literal)]
                $name:ident $({ $($field:ident: $ty:ty),+ $(,)? })?,
            )+
        }
    ) => {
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

diagnostics!(
    enum ErrorKind {
        // Lexing
        #[error(1, "unexpected character '{ch}'")]
        UnexpectedCharacter { ch: char },
        #[error(2, "expected hex digit after '0{hex_x}'")]
        ExpectedHexDigit { hex_x: char },
        #[error(3, "duplicate 'U' integer suffix")]
        DuplicateUnsignedSuffix,
        #[error(4, "'long long' integer suffix is not supported")]
        UnsupportedLongLongSuffix,
        #[error(5, "integer literal out of range: {text}")]
        IntegerLiteralOutOfRange { text: String },
        #[error(6, "octal escape sequence out of range")]
        OctalEscapeOutOfRange,
        #[error(7, "hexadecimal escape sequence requires at least one digit")]
        MissingHexEscapeDigit,
        #[error(8, "hexadecimal escape sequence out of range")]
        HexEscapeOutOfRange,
        #[error(9, "unterminated escape sequence")]
        UnterminatedEscape,
        #[error(10, "unknown escape sequence '\\{c}'")]
        UnknownEscape { c: char },
        #[error(11, "unterminated character constant")]
        UnterminatedCharacter,
        #[error(12, "empty character constant")]
        EmptyCharacter,
        #[error(13, "multi-character constants are not supported")]
        UnsupportedMultiCharacter,
        #[error(14, "unterminated string literal")]
        UnterminatedString,
        #[error(15, "non-ASCII string literals are not supported")]
        UnsupportedNonAsciiString,
        #[error(16, "unterminated block comment")]
        UnterminatedComment,

        // Preprocessing
        #[error(101, "reached EOF")]
        UnexpectedEndOfInput,
        #[error(102, "reached unterminated '(' in macro invocation")]
        UnterminatedMacroInvocation,
        #[error(103, "unterminated '(' (reached EOF), needs ')'")]
        UnterminatedParenthesis,
        #[error(104, "expected {expected}, reached end of #if expression")]
        ExpectedTokenInIf { expected: String },
        #[error(105, "expected #if expression")]
        ExpectedIfExpression,
        #[error(106, "unexpected token in #if expression: {found}")]
        UnexpectedIfToken { found: String },
        #[error(107, "expected macro name after 'defined('")]
        ExpectedParenthesizedMacroName,
        #[error(108, "expected macro name after 'defined'")]
        ExpectedDefinedMacroName,
        #[error(109, "unsupported #if macro replacement")]
        UnsupportedIfReplacement,
        #[error(110, "unsupported #if expression")]
        UnsupportedIfExpression,
        #[error(111, "failed to convert bytes to string")]
        InvalidIncludeEncoding,
        #[error(112, "unexpected '{found}' in include path")]
        UnexpectedIncludeToken { found: String },
        #[error(113, "empty angle include path")]
        EmptyIncludePath,
        #[error(114, "expected include path")]
        ExpectedIncludePath,
        #[error(115, "cannot resolve quoted include without source file path")]
        MissingIncludeContext,
        #[error(116, "cannot resolve angle include '<{file_name}>'")]
        UnknownSystemHeader { file_name: String },
        #[error(117, "cannot use #else without opening conditional macro")]
        ElseWithoutIf,
        #[error(118, "cannot use duplicate #else")]
        DuplicateElse,
        #[error(119, "cannot use #endif without opening conditional macro")]
        EndifWithoutIf,
        #[error(120, "cannot use #elif without opening conditional macro")]
        ElifWithoutIf,
        #[error(121, "cannot use #elif after #else")]
        ElifAfterElse,
        #[error(
            122,
            "macro was defined with '{parameters}' parameters, cannot be called with '{arguments}' arguments"
        )]
        MacroArgumentCount { parameters: usize, arguments: usize },
        #[error(123, "unsupported preprocessor directive '{name}'")]
        UnsupportedDirective { name: String },
        #[error(124, "expected preprocessor directive after '#', got '{kind}'")]
        ExpectedDirective { kind: String },
        #[error(125, "unterminated conditional directive")]
        UnterminatedConditional,
        #[error(126, "cannot read included file '{path}': {reason}")]
        IncludeReadFailure { path: String, reason: String },

        // Syntax
        #[error(201, "expected {expected}, found {found}")]
        ExpectedToken { expected: String, found: String },
        #[error(202, "expected declarator")]
        ExpectedDeclarator,
        #[error(203, "multiple {category} specifiers")]
        RepeatedSpecifier { category: String },
        #[error(204, "expected identifier token, got '{found}'")]
        ExpectedIdentifier { found: String },
        #[error(205, "duplicate typedef with name '{name}'")]
        DuplicateTypedefName { name: String },
        #[error(206, "trailing comma")]
        TrailingComma,
        #[error(207, "expected function declarator before function body")]
        ExpectedFunctionDeclarator,
        #[error(208, "struct must have at least one field")]
        EmptyStruct,
        #[error(209, "expected struct tag name or '{{' after 'struct'")]
        ExpectedStructTag,
        #[error(210, "enum must have at least one enumerator")]
        EmptyEnum,
        #[error(211, "expected enum tag name or '{{' after 'enum'")]
        ExpectedEnumTag,
        #[error(212, "multiple storage classes in declaration specifier")]
        MultipleStorageClasses,
        #[error(213, "cannot combine struct with other type specifiers")]
        ConflictingStructSpecifiers,
        #[error(214, "cannot combine enum with other type specifiers")]
        ConflictingEnumSpecifiers,
        #[error(215, "expected declaration specifier, found {found}")]
        ExpectedDeclarationSpecifier { found: String },
        #[error(216, "multiple typedef names in declaration specifier")]
        MultipleTypedefNames,
        #[error(217, "multiple struct specifiers")]
        MultipleStructSpecifiers,
        #[error(218, "multiple enum specifiers")]
        MultipleEnumSpecifiers,
        #[error(219, "cannot combine typedef name with other type specifiers")]
        ConflictingTypedefSpecifiers,
        #[error(220, "type specifier required")]
        MissingTypeSpecifier,
        #[error(221, "unsupported or invalid type specifier combination")]
        InvalidTypeCombination,
        #[error(222, "typedef declarator cannot have an initializer")]
        TypedefInitializer,
        #[error(223, "struct field cannot have initializer")]
        FieldInitializer,
        #[error(224, "expected expression, found {found}")]
        ExpectedExpression { found: String },
        #[error(225, "storage class is not supported in local declarations")]
        UnsupportedLocalStorageClass,

        // Types and conversions
        #[error(301, "cannot cast type '{source}' to '{target}'")]
        InvalidCast { source: String, target: String },
        #[error(302, "'{ty}' type is not an object type")]
        NotObjectType { ty: String },
        #[error(
            303,
            "operator '{op}' requires scalar operands, got '{left}' and '{right}'"
        )]
        NonScalarOperands {
            op: BinaryOp,
            left: String,
            right: String,
        },
        #[error(
            304,
            "cannot perform binary operation '{op}' on types '{left}' and '{right}'"
        )]
        InvalidBinaryOperation {
            op: BinaryOp,
            left: String,
            right: String,
        },
        #[error(
            305,
            "invalid operands to binary operator '{op}'\nleft operand has type '{left}'\nright operand has type '{right}'"
        )]
        InvalidBinaryOperands {
            op: BinaryOp,
            left: String,
            right: String,
        },
        #[error(306, "cannot dereference non-pointer type '{ty}'")]
        DereferenceNonPointer { ty: String },
        #[error(307, "integer literal '{value}' is too large for type '{ty}'")]
        IntegerLiteralTooLarge { value: u64, ty: String },
        #[error(308, "cannot increment or decrement value of type '{ty}'")]
        InvalidIncrement { ty: String },
        #[error(
            309,
            "cannot perform unary operation '{op}' on non-integer type '{ty}'"
        )]
        InvalidUnaryOperand { op: UnaryOp, ty: String },
        #[error(310, "type '{ty}' is not callable")]
        NotCallable { ty: String },
        #[error(
            311,
            "call to {callee} has {actual} arguments, declaration has {expected}"
        )]
        ArgumentCount {
            callee: Callee,
            actual: usize,
            expected: usize,
        },
        #[error(
            312,
            "cannot pass value of type '{source}' to parameter of type '{target}'"
        )]
        InvalidArgument { source: String, target: String },
        #[error(313, "array index must be integer type, found '{ty}'")]
        NonIntegerIndex { ty: String },
        #[error(314, "cannot index expression of type '{ty}'")]
        NotIndexable { ty: String },
        #[error(315, "cannot access field '{field}' through non-pointer type '{ty}'")]
        MemberOfNonPointer { field: String, ty: String },
        #[error(
            316,
            "cannot access field '{field}' through pointer to non-struct type '{ty}'"
        )]
        MemberOfNonStruct { field: String, ty: String },
        #[error(317, "type '{ty}' has no field named '{field}'")]
        UnknownField { field: String, ty: String },
        #[error(318, "conditional operator must have scalar type, found '{ty}'")]
        NonScalarCondition { ty: String },
        #[error(
            319,
            "incompatible operand types in conditional expression ('{left}' and '{right}')"
        )]
        IncompatibleConditionalOperands { left: String, right: String },
        #[error(320, "struct-valued conditional expressions are not yet supported")]
        UnsupportedStructConditional,
        #[error(
            321,
            "cannot assign value of type '{source}' to variable of type '{target}'"
        )]
        InvalidAssignment { source: String, target: String },
        #[error(322, "cannot initialize array of type '{ty}' from string literal")]
        InvalidStringInitializer { ty: String },
        #[error(
            323,
            "string literal initializer has {initialized_len} bytes including NUL, but array has length {array_len}"
        )]
        StringInitializerTooLong {
            initialized_len: usize,
            array_len: usize,
        },
        #[error(
            324,
            "array initializer list must have <= '{array_len}' elements, has '{count}' elements"
        )]
        ExcessArrayInitializers { array_len: usize, count: usize },
        #[error(
            325,
            "cannot assign value of type '{source}' to array of type '{target}'"
        )]
        InvalidArrayElement { source: String, target: String },
        #[error(326, "array must be initialized with list")]
        ExpectedArrayInitializerList,
        #[error(327, "cannot initialize scalar type '{ty}' with list")]
        ScalarInitializerList { ty: String },
        #[error(328, "struct initializers are not supported")]
        UnsupportedStructInitializer,
        #[error(329, "switch condition must be integer type, found '{ty}'")]
        NonIntegerSwitch { ty: String },
        #[error(330, "function returning '{ty}' cannot have a return value")]
        UnexpectedReturnValue { ty: String },
        #[error(
            331,
            "cannot return value of type '{source}' from function returning '{target}'"
        )]
        InvalidReturnType { source: String, target: String },
        #[error(332, "function returning '{ty}' requires a return value")]
        MissingReturnValue { ty: String },
        #[error(333, "invalid application of 'sizeof' to a function type")]
        SizeofFunction,
        #[error(334, "invalid application of 'sizeof' to incomplete type '{ty}'")]
        SizeofIncomplete { ty: String },

        // Declarations and names
        #[error(401, "undeclared identifier '{name}'")]
        UndeclaredIdentifier { name: String },
        #[error(402, "array size must be specified or inferred from an initializer")]
        MissingArrayBound,
        #[error(403, "duplicate local variable '{name}'")]
        DuplicateLocal { name: String },
        #[error(404, "'{name}' is not an object")]
        NotAnObject { name: String },
        #[error(405, "duplicate ordinary identifier '{name}'")]
        DuplicateOrdinaryIdentifier { name: String },
        #[error(406, "enum constant '{name}' is outside range of int")]
        EnumeratorOutOfRange { name: String },
        #[error(407, "redefinition of enum '{name}'")]
        EnumRedefinition { name: String },
        #[error(408, "tag '{name}' was previously declared as a struct")]
        TagPreviouslyStruct { name: String },
        #[error(409, "unknown enum tag '{name}'")]
        UnknownEnumTag { name: String },
        #[error(410, "anonymous enum must define enumerators")]
        AnonymousEnumWithoutEnumerators,
        #[error(411, "tag '{name}' was previously declared as an enum")]
        TagPreviouslyEnum { name: String },
        #[error(412, "redefinition of struct '{name}'")]
        StructRedefinition { name: String },
        #[error(413, "anonymous struct must have a definition")]
        AnonymousStructWithoutFields,
        #[error(414, "unknown typedef '{name}'")]
        UnknownTypedef { name: String },
        #[error(415, "cannot have 'void' parameter type")]
        VoidParameter,
        #[error(416, "array element cannot have function type")]
        FunctionArrayElement,
        #[error(417, "array element has incomplete type '{ty}'")]
        IncompleteArrayElement { ty: String },
        #[error(418, "array length must be greater than 0, got '{array_len}'")]
        NonPositiveArrayLength { array_len: i64 },
        #[error(419, "function cannot return an array")]
        ArrayReturnType,
        #[error(420, "function cannot return a function")]
        FunctionReturnType,
        #[error(
            421,
            "function '{name}' conflicts with existing global variable declaration"
        )]
        FunctionConflictsWithObject { name: String },
        #[error(
            422,
            "function declaration and definition must have same return type, got '{previous}' and '{current}'"
        )]
        ConflictingReturnTypes { previous: String, current: String },
        #[error(
            423,
            "function declaration and definition must have same parameter types, got '{previous}' and '{current}'"
        )]
        ConflictingParameterTypes { previous: String, current: String },
        #[error(424, "function '{name}' declared with conflicting linkage")]
        ConflictingLinkage { name: String },
        #[error(425, "duplicate function definition '{name}'")]
        DuplicateFunctionDefinition { name: String },
        #[error(426, "function '{name}' conflicts with existing enum constant")]
        FunctionConflictsWithEnumerator { name: String },
        #[error(427, "function '{name}' conflicts with existing typedef")]
        FunctionConflictsWithTypedef { name: String },
        #[error(428, "duplicate global definition '{name}'")]
        DuplicateGlobalDefinition { name: String },
        #[error(
            429,
            "global variable '{name}' conflicts with existing function declaration"
        )]
        ObjectConflictsWithFunction { name: String },
        #[error(430, "global variable '{name}' conflicts with existing enum constant")]
        ObjectConflictsWithEnumerator { name: String },
        #[error(431, "global variable '{name}' conflicts with existing typedef")]
        ObjectConflictsWithTypedef { name: String },
        #[error(432, "duplicate enumerator '{name}'")]
        DuplicateEnumerator { name: String },
        #[error(433, "duplicate typedef '{name}'")]
        DuplicateTypedef { name: String },
        #[error(434, "function declarations are not supported inside blocks")]
        UnsupportedBlockFunction,
        #[error(435, "expected parameter name in function definition")]
        MissingParameterName,
        #[error(436, "no 'main' function found")]
        MissingMain,
        #[error(437, "function declaration cannot have an initializer")]
        FunctionInitializer,
        #[error(
            438,
            "conflicting types for global variable '{name}': previously '{previous}', now '{current}'"
        )]
        ConflictingGlobalTypes {
            name: String,
            previous: String,
            current: String,
        },
        #[error(439, "global variable '{name}' declared with conflicting linkage")]
        ConflictingGlobalLinkage { name: String },

        // Expressions and statements
        #[error(501, "cannot assign to non-lvalue expression")]
        AssignmentToNonLvalue,
        #[error(502, "cannot assign to array expression")]
        AssignmentToArray,
        #[error(503, "cannot declare 'case' outside of 'switch' context")]
        CaseOutsideSwitch,
        #[error(504, "duplicate case value '{promoted_value}'")]
        DuplicateCase { promoted_value: i64 },
        #[error(505, "cannot declare 'default' outside of 'switch' context")]
        DefaultOutsideSwitch,
        #[error(506, "duplicate default label")]
        DuplicateDefault,
        #[error(507, "cannot use 'break' outside of a loop or switch")]
        BreakOutsideLoop,
        #[error(508, "cannot use 'continue' outside of a loop")]
        ContinueOutsideLoop,

        // Constant evaluation
        #[error(601, "division by zero in integer constant expression")]
        ConstantDivisionByZero,
        #[error(602, "remainder by zero in integer constant expression")]
        ConstantRemainderByZero,
        #[error(603, "integer overflow in constant expression")]
        ConstantOverflow,
        #[error(604, "invalid shift in integer constant expression")]
        InvalidConstantShift,
        #[error(605, "expression is not an integer constant expression")]
        NotConstant,
        #[error(606, "expected integer constant expression, found type '{ty}'")]
        NonIntegerConstant { ty: String },

        // RV32 limits
        #[error(701, "stack frame exceeds supported size")]
        StackFrameOverflow,
        #[error(702, "array size exceeds the RV32 address space")]
        ArraySizeOverflow,
        #[error(703, "too many parameters in function {name}, got {count}, max 8")]
        TooManyParameters { name: String, count: usize },
        #[error(704, "too many arguments in call to {callee}, got {count}, max 8")]
        TooManyArguments { callee: Callee, count: usize },
        #[error(705, "struct member offset exceeds the RV32 address space")]
        MemberOffsetOverflow,
    }
);
