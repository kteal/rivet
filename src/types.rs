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
struct StructDef {
    name: Option<String>,
    fields: Option<Vec<StructField>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedEnumerator {
    pub(crate) name: String,
    pub(crate) value: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EnumDef {
    name: Option<String>,
    enumerators: Option<Vec<ResolvedEnumerator>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StructId(usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EnumId(usize);

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TypeTable {
    structs: Vec<StructDef>,
    enums: Vec<EnumDef>,
}

impl TypeTable {
    pub(crate) fn alloc_struct(&mut self, name: Option<String>) -> StructId {
        let id = StructId(self.structs.len());
        self.structs.push(StructDef { name, fields: None });
        id
    }

    pub(crate) fn alloc_enum(&mut self, name: Option<String>) -> EnumId {
        let id = EnumId(self.enums.len());
        self.enums.push(EnumDef {
            name,
            enumerators: None,
        });
        id
    }

    pub(crate) fn complete_struct(&mut self, id: StructId, fields: Vec<StructField>) {
        debug_assert!(self.structs[id.0].fields.is_none());
        self.structs[id.0].fields = Some(fields);
    }

    pub(crate) fn complete_enum(&mut self, id: EnumId, enumerators: Vec<ResolvedEnumerator>) {
        debug_assert!(self.enums[id.0].enumerators.is_none());
        self.enums[id.0].enumerators = Some(enumerators);
    }

    pub(crate) fn struct_name(&self, id: StructId) -> Option<&str> {
        self.structs[id.0].name.as_deref()
    }

    pub(crate) fn struct_fields(&self, id: StructId) -> Option<&[StructField]> {
        self.structs[id.0].fields.as_deref()
    }

    pub(crate) fn enum_name(&self, id: EnumId) -> Option<&str> {
        self.enums[id.0].name.as_deref()
    }

    #[cfg(test)]
    pub(crate) fn enum_enumerators(&self, id: EnumId) -> Option<&[ResolvedEnumerator]> {
        self.enums[id.0].enumerators.as_deref()
    }

    #[must_use]
    pub const fn display<'a>(&'a self, ty: &'a Type) -> TypeDisplay<'a> {
        TypeDisplay { ty, types: self }
    }

    #[must_use]
    pub fn format_type_list(&self, types: &[Type]) -> String {
        types
            .iter()
            .map(|ty| self.display(ty).to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn struct_size(&self, fields: &[StructField]) -> usize {
        let mut offset = 0;
        let mut max_align = 1;
        for field in fields {
            let field_align = self.align(&field.ty);
            offset = align_to(offset, field_align);
            offset += self.size(&field.ty);
            max_align = max_align.max(field_align);
        }
        align_to(offset, max_align)
    }

    fn struct_align(&self, fields: &[StructField]) -> usize {
        fields
            .iter()
            .map(|field| self.align(&field.ty))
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
    pub fn size(&self, ty: &Type) -> usize {
        if let Some(properties) = ty.integer_properties() {
            return (properties.width / 8) as usize;
        }
        match ty {
            Type::Pointer(_) => 4,
            Type::Array { element, len } => self.size(element) * len,
            Type::Struct(id) => self.struct_size(
                self.struct_fields(*id)
                    .expect("cannot calculate size of incomplete struct"),
            ),
            Type::Function(_) | Type::IncompleteArray { .. } | Type::Void => {
                panic!("cannot calculate size of '{ty:?}' type")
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
    pub fn align(&self, ty: &Type) -> usize {
        match ty {
            Type::Char
            | Type::UnsignedChar
            | Type::SignedChar
            | Type::Int
            | Type::UnsignedInt
            | Type::Pointer(_)
            | Type::Long
            | Type::UnsignedLong
            | Type::Enum(_)
            | Type::Short
            | Type::UnsignedShort
            | Type::Bool => self.size(ty),
            Type::Array { element, .. } => self.align(element),
            Type::Struct(id) => self.struct_align(
                self.struct_fields(*id)
                    .expect("cannot calculate alignment of incomplete struct"),
            ),
            Type::Function(_) | Type::IncompleteArray { .. } | Type::Void => {
                panic!("cannot calculate alignment of '{ty:?}' type")
            }
        }
    }

    #[must_use]
    pub fn field_info(&self, ty: &Type, name: &str) -> Option<(Type, usize)> {
        match ty {
            Type::Struct(id) => {
                let mut offset = 0;
                let fields = self.struct_fields(*id)?;

                for field in fields {
                    offset = align_to(offset, self.align(&field.ty));

                    if field.name == name {
                        return Some((field.ty.clone(), offset));
                    }

                    offset += self.size(&field.ty);
                }

                None
            }
            _ => None,
        }
    }

    #[must_use]
    pub fn is_complete_object_type(&self, ty: &Type) -> bool {
        match ty {
            Type::Void | Type::Function(_) | Type::IncompleteArray { .. } => false,
            Type::Struct(id) => self.struct_fields(*id).is_some(),
            _ => true,
        }
    }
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
    Array { element: Box<Self>, len: usize },
    IncompleteArray { element: Box<Self> },
    Function(Box<FunctionType>),
    Void,
    Struct(StructId),
    Enum(EnumId),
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

        if properties.rank < IntegerRank::Int || matches!(self, Self::Enum(_)) {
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
        !matches!(self, Self::Void | Self::Function(_))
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
            Self::Int | Self::Enum(_) => Some(IntegerProperties::new(32, true, IntegerRank::Int)),
            Self::UnsignedInt => Some(IntegerProperties::new(32, false, IntegerRank::Int)),
            Self::Long => Some(IntegerProperties::new(32, true, IntegerRank::Long)),
            Self::UnsignedLong => Some(IntegerProperties::new(32, false, IntegerRank::Long)),
            _ => None,
        }
    }

    #[must_use]
    pub fn composite_type(&self, other: &Self) -> Option<Self> {
        if self == other {
            return Some(self.clone());
        }
        match (self, other) {
            (array @ Self::Array { element: a, .. }, Self::IncompleteArray { element: b })
            | (Self::IncompleteArray { element: b }, array @ Self::Array { element: a, .. })
                if a == b =>
            {
                Some(array.clone())
            }
            _ => None,
        }
    }
}

pub struct TypeDisplay<'a> {
    ty: &'a Type,
    types: &'a TypeTable,
}

impl<'a> std::fmt::Display for TypeDisplay<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let display = |ty: &'a Type| self.types.display(ty);
        match self.ty {
            Type::Int => write!(f, "int"),
            Type::UnsignedInt => write!(f, "unsigned int"),
            Type::Char => write!(f, "char"),
            Type::SignedChar => write!(f, "signed char"),
            Type::UnsignedChar => write!(f, "unsigned char"),
            Type::Long => write!(f, "long"),
            Type::UnsignedLong => write!(f, "unsigned long"),
            Type::Short => write!(f, "short"),
            Type::UnsignedShort => write!(f, "unsigned short"),
            Type::Bool => write!(f, "bool"),
            Type::Void => write!(f, "void"),
            Type::Pointer(inner) => write!(f, "{} *", display(inner)),
            Type::Array { element, len } => {
                write!(f, "{}[{len}]", display(element))
            }
            Type::IncompleteArray { element } => {
                write!(f, "{}[]", display(element))
            }
            Type::Function(function) => {
                write!(f, "{}(", display(&function.return_type))?;
                for (i, param) in function.params.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", display(param))?;
                }
                write!(f, ")")
            }
            Type::Struct(id) => {
                if let Some(name) = self.types.struct_name(*id) {
                    write!(f, "struct {name}")
                } else if let Some(fields) = self.types.struct_fields(*id) {
                    write!(f, "struct {{ ")?;
                    for (i, field) in fields.iter().enumerate() {
                        if i > 0 {
                            write!(f, " ")?;
                        }
                        write!(f, "{} {};", display(&field.ty), field.name)?;
                    }
                    write!(f, " }}")
                } else {
                    unreachable!("cannot declare a struct with no name or fields")
                }
            }
            Type::Enum(id) => {
                let name = self.types.enum_name(*id);
                write!(f, "enum {}", name.unwrap_or("<anonymous>"))
            }
        }
    }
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

#[cfg(test)]
mod tests {
    use super::{EnumId, ResolvedEnumerator, StructField, StructId, Type, TypeTable};
    use crate::source::{DUMMY_FILE_ID, Span};

    #[test]
    fn enum_and_struct_ids_advance_independently() {
        let mut table = TypeTable::default();
        assert_eq!(table.alloc_struct(None), StructId(0));
        assert_eq!(table.alloc_enum(None), EnumId(0));
        assert_eq!(table.alloc_enum(None), EnumId(1));
        assert_eq!(table.alloc_struct(None), StructId(1));
    }

    #[test]
    fn completing_a_struct_updates_only_the_selected_definition() {
        let mut table = TypeTable::default();
        let other = table.alloc_struct(None);
        let id = table.alloc_struct(Some("Point".into()));
        assert_eq!(table.struct_name(other), None);
        assert_eq!(table.struct_name(id), Some("Point"));
        assert_eq!(table.struct_fields(id), None);
        let field = StructField {
            name: "x".into(),
            ty: Type::Int,
            span: Span::new(DUMMY_FILE_ID, 0, 1),
        };
        table.complete_struct(id, vec![field.clone()]);
        assert_eq!(table.struct_fields(id), Some([field].as_slice()));
        assert_eq!(table.struct_fields(other), None);
    }

    #[test]
    fn completing_an_enum_updates_only_the_selected_definition() {
        let mut table = TypeTable::default();
        let other = table.alloc_enum(None);
        let id = table.alloc_enum(Some("Color".into()));
        assert_eq!(table.enum_name(other), None);
        assert_eq!(table.enum_name(id), Some("Color"));
        assert_eq!(table.enum_enumerators(id), None);
        let red = ResolvedEnumerator {
            name: "RED".into(),
            value: 3,
        };
        table.complete_enum(id, vec![red.clone()]);
        assert_eq!(table.enum_enumerators(id), Some([red].as_slice()));
        assert_eq!(table.enum_enumerators(other), None);
    }
}
