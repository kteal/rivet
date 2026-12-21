use crate::ast::Enumerator;
use crate::source::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionType {
    pub return_type: Box<Type>,
    pub params: Vec<Type>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructField {
    pub name: String,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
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
    Pointer(Box<Self>),
    Array {
        element: Box<Self>,
        len: usize,
    },
    IncompleteArray {
        element: Box<Self>,
    },
    Function(Box<FunctionType>),
    Void,
    Struct {
        fields: Vec<StructField>,
    },
    StructTag {
        name: String,
        fields: Option<Vec<StructField>>,
    },
    Enum {
        name: Option<String>,
        enumerators: Option<Vec<Enumerator>>,
    },
}

impl Type {
    #[must_use]
    pub const fn is_integer(&self) -> bool {
        self.integer_properties().is_some()
    }

    #[must_use]
    pub const fn is_pointer(&self) -> bool {
        matches!(self, Self::Pointer(_))
    }

    #[must_use]
    pub const fn is_scalar(&self) -> bool {
        self.is_integer() || self.is_pointer()
    }

    #[must_use]
    pub const fn is_unsigned_integer(&self) -> bool {
        matches!(
            self.integer_properties(),
            Some(IntegerProperties { signed: false, .. })
        )
    }

    fn struct_size(fields: &[StructField]) -> usize {
        let mut offset = 0;
        let mut max_align = 1;
        for field in fields {
            let field_align = field.ty.align();
            offset = align_to(offset, field_align);
            offset += field.ty.size();
            max_align = max_align.max(field_align);
        }
        align_to(offset, max_align)
    }

    fn struct_align(fields: &[StructField]) -> usize {
        fields
            .iter()
            .map(|field| field.ty.align())
            .max()
            .unwrap_or(1)
    }

    #[must_use]
    /// Returns the size of values of this type in bytes.
    ///
    /// # Panics
    ///
    /// Panics for function types, `void`, incomplete arrays, and incomplete
    /// struct tags because none of those are complete object values.
    pub fn size(&self) -> usize {
        if let Some(properties) = self.integer_properties() {
            return (properties.width / 8) as usize;
        }
        match self {
            Self::Pointer(_) => 4,
            Self::Array { element, len } => element.size() * len,
            Self::Struct { fields } => Self::struct_size(fields),
            Self::StructTag { fields, .. } => fields.as_ref().map_or_else(
                || panic!("cannot calculate size of incomplete struct"),
                |fields| Self::struct_size(fields),
            ),
            Self::Function(_) | Self::IncompleteArray { .. } | Self::Void => {
                panic!("cannot calculate size of '{self}' type")
            }
            _ => unreachable!("integers should already be handled"),
        }
    }

    #[must_use]
    /// Returns the required alignment of objects of this type in bytes.
    ///
    /// # Panics
    ///
    /// Panics for function types, `void`, incomplete arrays, and incomplete
    /// struct tags because none of those are complete object values.
    pub fn align(&self) -> usize {
        match self {
            Self::Char
            | Self::UnsignedChar
            | Self::SignedChar
            | Self::Int
            | Self::UnsignedInt
            | Self::Pointer(_)
            | Self::Long
            | Self::UnsignedLong
            | Self::Enum { .. }
            | Self::Short
            | Self::UnsignedShort
            | Self::Bool => self.size(),
            Self::Array { element, .. } => element.align(),
            Self::Struct { fields } => Self::struct_align(fields),
            Self::StructTag { fields, .. } => fields.as_ref().map_or_else(
                || panic!("cannot calculate alignment of incomplete struct"),
                |fields| Self::struct_align(fields),
            ),
            Self::Function(_) | Self::IncompleteArray { .. } | Self::Void => {
                panic!("cannot calculate alignment of '{self}' type")
            }
        }
    }

    #[must_use]
    pub fn is_assignable_from(&self, value: &Self) -> bool {
        self == value
            || (self.is_integer() && value.is_integer())
            || self.is_void_pointer_compatible_with(value)
            || (*self == Self::Bool && value.is_scalar())
    }

    #[must_use]
    pub fn promoted(&self) -> Option<Self> {
        let properties = self.integer_properties()?;

        if properties.rank < IntegerRank::Int || matches!(self, Self::Enum { .. }) {
            Some(Self::Int)
        } else {
            Some(self.clone())
        }
    }

    /// Returns the common type after integer promotions and arithmetic conversions.
    ///
    /// # Panics
    ///
    /// Panics if either argument is not an integer type.
    #[must_use]
    pub fn usual_arithmetic_type(left: &Self, right: &Self) -> Self {
        let left = left.promoted().expect("left must be integer");
        let right = right.promoted().expect("right must be integer");

        if left == right {
            return left;
        }

        let left_properties = left.integer_properties().expect("left must be integer");
        let right_properties = right.integer_properties().expect("right must be integer");

        if left_properties.signed == right_properties.signed {
            if left_properties.rank > right_properties.rank {
                return left;
            }
            return right;
        }

        let (signed, unsigned, signed_properties, unsigned_properties) = if left_properties.signed {
            (left, right, left_properties, right_properties)
        } else {
            (right, left, right_properties, left_properties)
        };

        if unsigned_properties.rank >= signed_properties.rank {
            return unsigned;
        }

        if signed_properties.width > unsigned_properties.width {
            return signed;
        }

        signed_properties.rank.unsigned_type()
    }

    #[must_use]
    pub const fn is_object_type(&self) -> bool {
        !matches!(
            self,
            Self::Void
                | Self::Function(_)
                | Self::IncompleteArray { .. }
                | Self::StructTag { fields: None, .. }
        )
    }

    #[must_use]
    pub fn is_void_pointer_compatible_with(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::Pointer(left), Self::Pointer(right))
                if (left.as_ref() == &Self::Void && right.as_ref().is_void_pointer_pointee())
                || (right.as_ref() == &Self::Void && left.as_ref().is_void_pointer_pointee())
        )
    }

    #[must_use]
    pub const fn is_void_pointer_pointee(&self) -> bool {
        self.is_object_type() || matches!(self, Self::StructTag { fields: None, .. })
    }

    #[must_use]
    pub fn field_info(&self, name: &str) -> Option<(Self, usize)> {
        match self {
            Self::Struct { fields }
            | Self::StructTag {
                fields: Some(fields),
                ..
            } => {
                let mut offset = 0;

                for field in fields {
                    offset = align_to(offset, field.ty.align());

                    if field.name == name {
                        return Some((field.ty.clone(), offset));
                    }

                    offset += field.ty.size();
                }

                None
            }
            _ => None,
        }
    }

    #[must_use]
    pub fn pointee(&self) -> Option<&Self> {
        match self {
            Self::Pointer(inner) => Some(inner),
            _ => None,
        }
    }

    #[must_use]
    pub const fn integer_properties(&self) -> Option<IntegerProperties> {
        match self {
            Self::Bool => Some(IntegerProperties::new(8, false, IntegerRank::Bool)),
            Self::Char | Self::UnsignedChar => {
                Some(IntegerProperties::new(8, false, IntegerRank::Char))
            }
            Self::SignedChar => Some(IntegerProperties::new(8, true, IntegerRank::Char)),
            Self::Short => Some(IntegerProperties::new(16, true, IntegerRank::Short)),
            Self::UnsignedShort => Some(IntegerProperties::new(16, false, IntegerRank::Short)),
            Self::Int | Self::Enum { .. } => {
                Some(IntegerProperties::new(32, true, IntegerRank::Int))
            }
            Self::UnsignedInt => Some(IntegerProperties::new(32, false, IntegerRank::Int)),
            Self::Long => Some(IntegerProperties::new(32, true, IntegerRank::Long)),
            Self::UnsignedLong => Some(IntegerProperties::new(32, false, IntegerRank::Long)),
            _ => None,
        }
    }
}

impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Int => write!(f, "int"),
            Self::UnsignedInt => write!(f, "unsigned int"),
            Self::Char => write!(f, "char"),
            Self::SignedChar => write!(f, "signed char"),
            Self::UnsignedChar => write!(f, "unsigned char"),
            Self::Long => write!(f, "long"),
            Self::UnsignedLong => write!(f, "unsigned long"),
            Self::Short => write!(f, "short"),
            Self::UnsignedShort => write!(f, "unsigned short"),
            Self::Bool => write!(f, "bool"),
            Self::Void => write!(f, "void"),
            Self::Pointer(inner) => write!(f, "{inner} *"),
            Self::Array { element, len } => {
                write!(f, "{element}[{len}]")
            }
            Self::IncompleteArray { element } => {
                write!(f, "{element}[]")
            }
            Self::Function(function) => {
                write!(f, "{}(", function.return_type)?;
                for (i, param) in function.params.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{param}")?;
                }
                write!(f, ")")
            }
            Self::Struct { fields } => {
                write!(f, "struct {{ ")?;
                for (i, field) in fields.iter().enumerate() {
                    if i > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{} {};", field.ty, field.name)?;
                }
                write!(f, " }}")
            }
            Self::StructTag { name, .. } => {
                write!(f, "struct {name}")
            }
            Self::Enum { name, .. } => {
                write!(f, "enum {}", name.as_deref().unwrap_or("<anonymous>"))
            }
        }
    }
}

pub fn format_type_list(types: &[Type]) -> String {
    types
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

#[must_use]
pub const fn align_to(value: usize, align: usize) -> usize {
    value.div_ceil(align) * align
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntegerRank {
    Bool,
    Char,
    Short,
    Int,
    Long,
}

impl IntegerRank {
    const fn unsigned_type(self) -> Type {
        match self {
            Self::Bool => Type::Bool,
            Self::Char => Type::UnsignedChar,
            Self::Short => Type::UnsignedShort,
            Self::Int => Type::UnsignedInt,
            Self::Long => Type::UnsignedLong,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntegerProperties {
    pub width: u32,
    pub signed: bool,
    pub rank: IntegerRank,
}

impl IntegerProperties {
    const fn new(width: u32, signed: bool, rank: IntegerRank) -> Self {
        Self {
            width,
            signed,
            rank,
        }
    }

    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    #[allow(clippy::cast_sign_loss)]
    pub fn convert_value(self, value: i64) -> i64 {
        match (self.width, self.signed) {
            (8, false) if self.rank == IntegerRank::Bool => i64::from(value != 0),
            (8, false) => i64::from(value as u8),
            (8, true) => i64::from(value as i8),
            (16, false) => i64::from(value as u16),
            (16, true) => i64::from(value as i16),
            (32, false) => i64::from(value as u32),
            (32, true) => i64::from(value as i32),
            _ => unreachable!("other integer widths not supported"),
        }
    }
}
