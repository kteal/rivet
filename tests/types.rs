use rivet::types::{FunctionType, IntegerProperties, IntegerRank, Type, TypeTable};

// C23: 5.2.5.3.2/widths, 6.2.5/integers
// ABI: ABI.2/layout
#[test]
fn rv32_integer_properties_match_storage_and_rank() {
    let types = TypeTable::default();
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
        assert_eq!(
            types.size(&ty) * 8,
            usize::try_from(width).unwrap(),
            "{ty:?}"
        );
    }
}

// C23: 6.3.1.1/rank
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
    ] {
        assert_eq!(ty.integer_properties(), None, "{ty:?}");
        assert!(!ty.is_integer(), "{ty:?}");
        assert!(!ty.is_unsigned_integer(), "{ty:?}");
        assert_eq!(ty.promoted(), None, "{ty:?}");
    }
}

// C23: 6.2.5/void, 6.2.6.1/storage
#[test]
fn object_storage_requires_a_complete_object_type() {
    let types = TypeTable::default();
    assert!(types.is_complete_object_type(&Type::Int));
    assert!(types.is_complete_object_type(&Type::Pointer(Box::new(Type::Void))));
    assert!(!types.is_complete_object_type(&Type::Void));
    assert!(!types.is_complete_object_type(&Type::IncompleteArray {
        element: Box::new(Type::Int),
    }));
    assert!(
        !types.is_complete_object_type(&Type::Function(Box::new(FunctionType {
            return_type: Box::new(Type::Int),
            params: vec![],
        })))
    );
}

// C23: 6.3.2.3/void
#[test]
fn void_pointer_converts_both_ways_with_pointer_to_incomplete_array() {
    let generic = Type::Pointer(Box::new(Type::Void));
    let array_ptr = Type::Pointer(Box::new(Type::IncompleteArray {
        element: Box::new(Type::Int),
    }));
    assert!(generic.is_assignable_from(&array_ptr));
    assert!(array_ptr.is_assignable_from(&generic));
}

// C23: 6.3.1.1/promotions
#[test]
fn rv32_characters_promote_to_int() {
    for ty in [Type::Char, Type::SignedChar, Type::UnsignedChar] {
        assert_eq!(ty.promoted(), Some(Type::Int), "{ty:?}");
    }
}

// C23: 6.3.1.1/rank
#[test]
fn promotion_preserves_int_and_long_signedness_and_rank() {
    for ty in [Type::Int, Type::UnsignedInt, Type::Long, Type::UnsignedLong] {
        assert_eq!(ty.promoted().as_ref(), Some(&ty), "{ty:?}");
    }
}

// C23: 6.3.1.8/integer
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
            assert_eq!(Type::usual_arithmetic_type(a, b), expected, "{a:?} + {b:?}");
        }
    }
}

// C23: 6.2.6.2/representations, 6.3.1.3/narrowing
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

// C23: 6.3.1.1/promotions
#[test]
fn rv32_bool_promotes_to_int_and_has_byte_alignment() {
    assert_eq!(Type::Bool.promoted(), Some(Type::Int));
    assert_eq!(TypeTable::default().align(&Type::Bool), 1);
}

#[test]
fn bool_conversion_tests_the_full_value_before_narrowing() {
    let properties = Type::Bool.integer_properties().unwrap();
    for (input, expected) in [(0, 0), (1, 1), (-1, 1), (256, 1)] {
        assert_eq!(properties.convert_value(input), expected, "{input}");
    }
}

// C23: 5.2.5.3.2/widths
// ABI: ABI.2/layout
#[test]
fn rv32_shorts_are_halfwords_and_promote_to_int() {
    let types = TypeTable::default();
    for ty in [Type::Short, Type::UnsignedShort] {
        assert_eq!(types.size(&ty), 2);
        assert_eq!(types.align(&ty), 2);
        assert_eq!(ty.promoted(), Some(Type::Int));
        assert_eq!(Type::usual_arithmetic_type(&ty, &ty), Type::Int);
    }
}

#[test]
fn composite_type_preserves_equal_types_and_rejects_different_scalars() {
    for ty in [
        Type::Int,
        Type::IncompleteArray {
            element: Box::new(Type::Int),
        },
        Type::Array {
            element: Box::new(Type::Int),
            len: 10,
        },
    ] {
        assert_eq!(ty.composite_type(&ty), Some(ty));
    }
    assert_eq!(Type::Int.composite_type(&Type::Char), None);
}

// C23: 6.2.7/composite
#[test]
fn composite_array_type_keeps_the_known_bound_in_either_order() {
    let unknown = Type::IncompleteArray {
        element: Box::new(Type::Int),
    };
    let known = Type::Array {
        element: Box::new(Type::Int),
        len: 10,
    };
    assert_eq!(unknown.composite_type(&known), Some(known.clone()));
    assert_eq!(known.composite_type(&unknown), Some(known));
}

// C23: 6.2.7/composite
#[test]
fn composite_array_type_rejects_conflicting_elements_or_bounds() {
    let known = Type::Array {
        element: Box::new(Type::Int),
        len: 10,
    };
    for incompatible in [
        Type::IncompleteArray {
            element: Box::new(Type::Char),
        },
        Type::Array {
            element: Box::new(Type::Int),
            len: 20,
        },
    ] {
        assert_eq!(known.composite_type(&incompatible), None);
        assert_eq!(incompatible.composite_type(&known), None);
    }
}
