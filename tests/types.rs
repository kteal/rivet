use rivet::types::{FunctionType, IntegerProperties, IntegerRank, Type};

#[test]
fn rv32_integer_properties_match_storage_and_rank() {
    let enum_ty = Type::Enum {
        name: Some("Color".into()),
        enumerators: None,
    };
    for (ty, width, signed, rank) in [
        (Type::Bool, 8, false, IntegerRank::Bool),
        (Type::Char, 8, false, IntegerRank::Char),
        (Type::UnsignedChar, 8, false, IntegerRank::Char),
        (Type::SignedChar, 8, true, IntegerRank::Char),
        (Type::Short, 16, true, IntegerRank::Short),
        (Type::UnsignedShort, 16, false, IntegerRank::Short),
        (Type::Int, 32, true, IntegerRank::Int),
        (Type::UnsignedInt, 32, false, IntegerRank::Int),
        (Type::Long, 32, true, IntegerRank::Long),
        (Type::UnsignedLong, 32, false, IntegerRank::Long),
        (enum_ty, 32, true, IntegerRank::Int),
    ] {
        assert_eq!(
            ty.integer_properties(),
            Some(IntegerProperties {
                width,
                signed,
                rank
            }),
            "{ty:?}"
        );
        assert!(ty.is_integer(), "{ty:?}");
        assert_eq!(ty.is_unsigned_integer(), !signed, "{ty:?}");
        assert_eq!(ty.size() * 8, usize::try_from(width).unwrap(), "{ty:?}");
    }
}

#[test]
fn integer_rank_increases_even_when_int_and_long_have_equal_width() {
    assert!(IntegerRank::Bool < IntegerRank::Char);
    assert!(IntegerRank::Char < IntegerRank::Short);
    assert!(IntegerRank::Short < IntegerRank::Int);
    assert!(IntegerRank::Int < IntegerRank::Long);
}

#[test]
fn non_integer_types_have_no_integer_properties() {
    for ty in [
        Type::Void,
        Type::Pointer(Box::new(Type::Int)),
        Type::Array {
            element: Box::new(Type::Int),
            len: 2,
        },
        Type::IncompleteArray {
            element: Box::new(Type::Int),
        },
        Type::Function(Box::new(FunctionType {
            return_type: Box::new(Type::Int),
            params: vec![],
        })),
        Type::Struct { fields: vec![] },
        Type::StructTag {
            name: "Point".into(),
            fields: None,
        },
    ] {
        assert_eq!(ty.integer_properties(), None, "{ty:?}");
        assert!(!ty.is_integer(), "{ty:?}");
        assert!(!ty.is_unsigned_integer(), "{ty:?}");
        assert_eq!(ty.promoted(), None, "{ty:?}");
    }
}

#[test]
fn rv32_characters_and_enums_promote_to_int() {
    for ty in [
        Type::Char,
        Type::SignedChar,
        Type::UnsignedChar,
        Type::Enum {
            name: Some("Color".into()),
            enumerators: None,
        },
    ] {
        assert_eq!(ty.promoted(), Some(Type::Int), "{ty:?}");
    }
}

#[test]
fn promotion_preserves_int_and_long_signedness_and_rank() {
    for ty in [Type::Int, Type::UnsignedInt, Type::Long, Type::UnsignedLong] {
        assert_eq!(ty.promoted().as_ref(), Some(&ty), "{ty:?}");
    }
}

#[test]
fn rv32_usual_arithmetic_conversions_are_symmetric() {
    use Type::{Int, Long, UnsignedInt, UnsignedLong};

    for (left, right, expected) in [
        (Int, Int, Int),
        (Int, UnsignedInt, UnsignedInt),
        (Int, Long, Long),
        (Int, UnsignedLong, UnsignedLong),
        (UnsignedInt, UnsignedInt, UnsignedInt),
        (UnsignedInt, Long, UnsignedLong),
        (UnsignedInt, UnsignedLong, UnsignedLong),
        (Long, Long, Long),
        (Long, UnsignedLong, UnsignedLong),
        (UnsignedLong, UnsignedLong, UnsignedLong),
        (Type::UnsignedChar, Type::UnsignedChar, Int),
        (Type::SignedChar, Type::UnsignedChar, Int),
    ] {
        for (a, b) in [(&left, &right), (&right, &left)] {
            assert_eq!(Type::usual_arithmetic_type(a, b), expected, "{a} + {b}");
        }
    }
}

#[test]
fn integer_conversion_uses_destination_width_and_signedness() {
    for (ty, input, expected) in [
        (Type::SignedChar, 255, -1),
        (Type::UnsignedChar, 257, 1),
        (Type::Char, -1, 255),
        (Type::Int, 255, 255),
        (Type::UnsignedInt, 257, 257),
        (Type::Long, i64::from(u32::MAX), -1),
        (Type::UnsignedLong, -1, i64::from(u32::MAX)),
    ] {
        let properties = ty.integer_properties().unwrap();
        assert_eq!(properties.convert_value(input), expected, "{ty:?} {input}");
    }
}

#[test]
fn rv32_bool_promotes_to_int_and_has_byte_alignment() {
    assert_eq!(Type::Bool.promoted(), Some(Type::Int));
    assert_eq!(Type::Bool.align(), 1);
}

#[test]
fn bool_conversion_tests_the_full_value_before_narrowing() {
    let properties = Type::Bool.integer_properties().unwrap();
    for (input, expected) in [(0, 0), (1, 1), (-1, 1), (256, 1)] {
        assert_eq!(properties.convert_value(input), expected, "{input}");
    }
}

#[test]
fn rv32_shorts_are_halfwords_and_promote_to_int() {
    for ty in [Type::Short, Type::UnsignedShort] {
        assert_eq!(ty.size(), 2);
        assert_eq!(ty.align(), 2);
        assert_eq!(ty.promoted(), Some(Type::Int));
        assert_eq!(Type::usual_arithmetic_type(&ty, &ty), Type::Int);
    }
}
