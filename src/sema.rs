use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use crate::ast::{
    BinaryOp, DeclarationGroup, Declarator, DeclaratorKind, Enumerator, Expr, ExternalDecl,
    FunctionDef, InitDeclarator, Initializer, IntLiteralBase, IntLiteralSuffix, MemberAccessKind,
    ParamDecl, ParsedType, Program, Statement, StorageClass, UnaryOp,
};
use crate::source::Span;
use crate::types::{
    EnumId, FunctionType, ResolvedEnumerator, StructField, StructId, Type, TypeTable,
};

use crate::const_eval::{ConstEvalError, ConstEvalErrorKind};
use crate::typed_ast::{
    GlobalId, GlobalInitializer, Linkage, LocalId, ObjectId, TypedExpr, TypedExprKind,
    TypedExternalDecl, TypedFunction, TypedGlobalDecl, TypedInitializer, TypedLocalDecl,
    TypedParam, TypedProgram, TypedStatement,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticError {
    pub message: String,
    pub span: Span,
}

impl From<ConstEvalError> for SemanticError {
    fn from(e: ConstEvalError) -> Self {
        let message = match e.kind {
            ConstEvalErrorKind::DivisionByZero => {
                "division by zero in integer constant expression".to_string()
            }
            ConstEvalErrorKind::RemainderByZero => {
                "remainder by zero in integer constant expression".to_string()
            }
            ConstEvalErrorKind::InvalidShift => {
                "invalid shift in integer constant expression".to_string()
            }
            ConstEvalErrorKind::Overflow => "integer overflow in constant expression".to_string(),
            ConstEvalErrorKind::NotConstant => {
                "expression is not an integer constant expression".to_string()
            }
        };
        Self {
            message,
            span: e.span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FunctionInfo {
    return_type: Type,
    param_types: Vec<Type>,
    defined: bool,
    linkage: Linkage,
}

struct BinaryTypeInfo {
    operand_ty: Type,
    result_ty: Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LocalSymbol {
    id: LocalId,
    ty: Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GlobalSymbol {
    id: GlobalId,
    ty: Type,
    linkage: Linkage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ObjectSymbol {
    Local(LocalSymbol),
    Global(GlobalSymbol),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum GlobalOrdinarySymbol {
    GlobalObject(GlobalSymbol),
    Function(FunctionInfo),
    EnumConstant(i64),
    Typedef(Type),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LocalOrdinarySymbol {
    Object(LocalSymbol),
    EnumConstant(i64),
    Typedef(Type),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TagSymbol {
    Struct(StructId),
    Enum(EnumId),
}

impl ObjectSymbol {
    const fn ty(&self) -> &Type {
        match self {
            Self::Local(symbol) => &symbol.ty,
            Self::Global(symbol) => &symbol.ty,
        }
    }

    const fn id(&self) -> ObjectId {
        match self {
            Self::Local(symbol) => ObjectId::Local(symbol.id),
            Self::Global(symbol) => ObjectId::Global(symbol.id),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct SwitchContext {
    cases: HashSet<i64>,
    has_default: bool,
    condition_type: Type,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Scope {
    ordinary: HashMap<String, LocalOrdinarySymbol>,
    tags: HashMap<String, TagSymbol>,
}

struct Checker {
    scopes: Vec<Scope>,
    next_local_id: usize,
    next_global_id: usize,
    loop_depth: usize,
    current_function_return_type: Option<Type>,
    global_symbols: HashMap<String, GlobalOrdinarySymbol>,
    switch_stack: Vec<SwitchContext>,
    types: TypeTable,
}

impl Checker {
    fn new() -> Self {
        Self {
            scopes: vec![Scope::default()],
            next_local_id: 0,
            next_global_id: 0,
            loop_depth: 0,
            current_function_return_type: None,
            global_symbols: HashMap::new(),
            switch_stack: vec![],
            types: TypeTable::default(),
        }
    }

    const fn new_local_id(&mut self) -> LocalId {
        let id = LocalId(self.next_local_id);
        self.next_local_id += 1;
        id
    }

    const fn new_global_id(&mut self) -> GlobalId {
        let id = GlobalId(self.next_global_id);
        self.next_global_id += 1;
        id
    }

    const fn enter_loop(&mut self) {
        self.loop_depth += 1;
    }

    fn exit_loop(&mut self) {
        assert!(self.loop_depth != 0, "cannot have negative loop depth");
        self.loop_depth -= 1;
    }

    const fn in_loop(&self) -> bool {
        self.loop_depth > 0
    }

    fn enter_scope(&mut self) {
        self.scopes.push(Scope::default());
    }

    fn exit_scope(&mut self) {
        self.scopes.pop();
    }

    fn current_scope(&self) -> &Scope {
        self.scopes
            .last()
            .expect("semantic checker should have an active scope")
    }

    fn current_scope_mut(&mut self) -> &mut Scope {
        self.scopes
            .last_mut()
            .expect("semantic checker should have an active scope")
    }

    fn enter_switch(&mut self, ty: Type) {
        self.switch_stack.push(SwitchContext {
            cases: HashSet::new(),
            has_default: false,
            condition_type: ty,
        });
    }

    fn exit_switch(&mut self) {
        self.switch_stack.pop();
    }

    fn add_case_to_switch(&mut self, case: i64) -> bool {
        self.switch_stack
            .last_mut()
            .expect("cannot add case to empty switch stack")
            .cases
            .insert(case)
    }

    fn add_default_to_switch(&mut self) -> bool {
        let switch_context = self
            .switch_stack
            .last_mut()
            .expect("cannot add default to empty switch stack");
        if switch_context.has_default {
            false
        } else {
            switch_context.has_default = true;
            true
        }
    }

    fn switch_condition_type(&self) -> &Type {
        &self
            .switch_stack
            .last()
            .expect("cannot get type of empty switch stack")
            .condition_type
    }

    const fn in_switch(&self) -> bool {
        !self.switch_stack.is_empty()
    }

    fn validate_object_type(&self, ty: &Type, span: Span) -> Result<(), SemanticError> {
        if matches!(ty, Type::IncompleteArray { .. }) {
            return Err(SemanticError {
                message: "array size must be specified or inferred from an initializer".to_string(),
                span,
            });
        }
        if !self.types.is_complete_object_type(ty) {
            return Err(SemanticError {
                message: format!("'{}' type is not an object type", self.types.display(ty)),
                span,
            });
        }
        Ok(())
    }

    fn declare_local(
        &mut self,
        ty: &Type,
        name: &str,
        span: Span,
    ) -> Result<LocalSymbol, SemanticError> {
        self.validate_object_type(ty, span)?;
        if self.current_scope().ordinary.contains_key(name) {
            return Err(SemanticError {
                message: format!("duplicate local variable '{name}'"),
                span,
            });
        }
        let symbol = LocalSymbol {
            id: self.new_local_id(),
            ty: ty.clone(),
        };
        self.current_scope_mut().ordinary.insert(
            name.to_string(),
            LocalOrdinarySymbol::Object(symbol.clone()),
        );
        Ok(symbol)
    }

    fn lookup_local(&self, name: &str) -> Option<&LocalOrdinarySymbol> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.ordinary.get(name))
    }

    fn lookup_tag(&self, name: &str) -> Option<&TagSymbol> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.tags.get(name))
    }

    fn resolve_object(&self, name: &str, span: Span) -> Result<ObjectSymbol, SemanticError> {
        match self.lookup_local(name) {
            Some(LocalOrdinarySymbol::Object(local)) => Ok(ObjectSymbol::Local(local.clone())),
            Some(_) => Err(SemanticError {
                message: format!("'{name}' is not an object"),
                span,
            }),
            None => match self.global_symbols.get(name) {
                Some(GlobalOrdinarySymbol::GlobalObject(global)) => {
                    Ok(ObjectSymbol::Global(global.clone()))
                }
                _ => Err(SemanticError {
                    message: format!("undeclared variable '{name}'"),
                    span,
                }),
            },
        }
    }

    fn resolve_global_object(&self, name: &str, span: Span) -> Result<GlobalSymbol, SemanticError> {
        match self.global_symbols.get(name) {
            Some(GlobalOrdinarySymbol::GlobalObject(global)) => Ok(global.clone()),
            _ => Err(SemanticError {
                message: format!("undeclared global variable '{name}'"),
                span,
            }),
        }
    }

    fn resolve_function(&self, name: &str, span: Span) -> Result<&FunctionInfo, SemanticError> {
        match self.global_symbols.get(name) {
            Some(GlobalOrdinarySymbol::Function(function)) => Ok(function),
            _ => Err(SemanticError {
                message: format!("undeclared function '{name}'"),
                span,
            }),
        }
    }

    fn resolve_enum_constant(&self, name: &str) -> Option<i64> {
        match self.lookup_local(name) {
            Some(LocalOrdinarySymbol::EnumConstant(value)) => Some(*value),
            Some(_) => None,
            None => match self.global_symbols.get(name) {
                Some(GlobalOrdinarySymbol::EnumConstant(value)) => Some(*value),
                _ => None,
            },
        }
    }

    fn eval_integer_constant_expr(&mut self, expr: &Expr) -> Result<i64, SemanticError> {
        let typed_expr = self.check_expr(expr)?;
        self.eval_typed_integer_constant_expr(&typed_expr)
    }

    fn eval_typed_integer_constant_expr(&self, expr: &TypedExpr) -> Result<i64, SemanticError> {
        if !expr.ty.is_integer() {
            return Err(SemanticError {
                message: format!(
                    "expected integer constant expression, found type '{}'",
                    self.types.display(&expr.ty)
                ),
                span: expr.diagnostic_span(),
            });
        }
        expr.eval_integer_constant_expr().map_err(Into::into)
    }

    fn resolve_enumerators(
        &mut self,
        enumerators: &[Enumerator],
    ) -> Result<Vec<ResolvedEnumerator>, SemanticError> {
        let mut resolved = Vec::new();
        let mut next_value = 0;

        for enumerator in enumerators {
            let value = if let Some(expr) = &enumerator.value {
                self.eval_integer_constant_expr(expr)?
            } else {
                next_value
            };
            let value = i32::try_from(value).map_err(|_| SemanticError {
                message: format!(
                    "enum constant '{}' is outside range of int",
                    enumerator.name
                ),
                span: enumerator.name_span,
            })?;
            self.declare_enum_constant(&enumerator.name, enumerator.name_span, value.into())?;
            resolved.push(ResolvedEnumerator {
                name: enumerator.name.clone(),
                value: value.into(),
            });
            next_value = i64::from(value) + 1;
        }
        Ok(resolved)
    }

    fn resolve_enum(
        &mut self,
        name: Option<&str>,
        enumerators: Option<&[Enumerator]>,
        span: Span,
    ) -> Result<Type, SemanticError> {
        let id = match (name, enumerators) {
            (name, Some(enumerators)) => {
                let id = self.types.alloc_enum(name.map(str::to_string));
                let resolved = self.resolve_enumerators(enumerators)?;
                self.types.complete_enum(id, resolved);

                if let Some(name) = name {
                    match self.current_scope_mut().tags.entry(name.to_string()) {
                        Entry::Vacant(entry) => entry.insert(TagSymbol::Enum(id)),
                        Entry::Occupied(entry) => match entry.get() {
                            TagSymbol::Enum(_) => {
                                return Err(SemanticError {
                                    message: format!("redefinition of enum '{name}'"),
                                    span,
                                });
                            }
                            TagSymbol::Struct(_) => {
                                return Err(SemanticError {
                                    message: format!(
                                        "tag '{name}' was previously declared as a struct"
                                    ),
                                    span,
                                });
                            }
                        },
                    };
                }
                id
            }
            (Some(name), None) => match self.lookup_tag(name) {
                Some(TagSymbol::Enum(id)) => *id,
                Some(TagSymbol::Struct(_)) => {
                    return Err(SemanticError {
                        message: format!("tag '{name}' was previously declared as a struct"),
                        span,
                    });
                }
                None => {
                    return Err(SemanticError {
                        message: format!("unknown enum tag '{name}'"),
                        span,
                    });
                }
            },
            _ => {
                return Err(SemanticError {
                    message: "anonymous enum must define enumerators".to_string(),
                    span,
                });
            }
        };
        Ok(Type::Enum(id))
    }

    fn resolve_struct_fields(
        &mut self,
        groups: &[DeclarationGroup],
    ) -> Result<Vec<StructField>, SemanticError> {
        let mut fields = vec![];
        for decl_group in groups {
            let base_ty = self.resolve_type(&decl_group.base_ty, decl_group.spec_span)?;
            for decl in &decl_group.declarators {
                let (name, span) = decl.declarator.name().expect("requires named declarator");
                let ty = self.apply_declarator(base_ty.clone(), &decl.declarator, span)?;
                self.validate_object_type(&ty, span)?;
                fields.push(StructField {
                    name: name.to_string(),
                    ty,
                    span,
                });
            }
        }
        Ok(fields)
    }

    fn resolve_struct(
        &mut self,
        name: Option<&str>,
        fields: Option<&[DeclarationGroup]>,
        span: Span,
    ) -> Result<Type, SemanticError> {
        match (name, fields) {
            (None, Some(fields)) => {
                let id = self.types.alloc_struct(name.map(str::to_string));
                let fields = self.resolve_struct_fields(fields)?;
                self.types.complete_struct(id, fields);
                Ok(Type::Struct(id))
            }
            (Some(name), None) => match self.lookup_tag(name) {
                Some(TagSymbol::Struct(id)) => Ok(Type::Struct(*id)),
                Some(TagSymbol::Enum(_)) => Err(SemanticError {
                    message: format!("tag '{name}' was previously declared as an enum"),
                    span,
                }),
                None => {
                    let id = self.types.alloc_struct(Some(name.to_string()));
                    self.current_scope_mut()
                        .tags
                        .insert(name.to_string(), TagSymbol::Struct(id));

                    Ok(Type::Struct(id))
                }
            },
            (Some(name), Some(fields)) => {
                let id = match self.current_scope().tags.get(name) {
                    Some(TagSymbol::Struct(id)) if self.types.struct_fields(*id).is_none() => *id,
                    Some(TagSymbol::Struct(_)) => {
                        return Err(SemanticError {
                            message: format!("redefinition of struct '{name}'"),
                            span,
                        });
                    }
                    Some(TagSymbol::Enum(_)) => {
                        return Err(SemanticError {
                            message: format!("tag '{name}' was previously declared as an enum"),
                            span,
                        });
                    }
                    None => {
                        let id = self.types.alloc_struct(Some(name.to_string()));
                        self.current_scope_mut()
                            .tags
                            .insert(name.to_string(), TagSymbol::Struct(id));
                        id
                    }
                };
                let fields = self.resolve_struct_fields(fields)?;

                self.types.complete_struct(id, fields);
                Ok(Type::Struct(id))
            }
            (None, None) => Err(SemanticError {
                message: "anonymous struct must have a definition".to_string(),
                span,
            }),
        }
    }

    fn resolve_typedef(&self, name: &str, span: Span) -> Result<Type, SemanticError> {
        match self.lookup_local(name) {
            Some(LocalOrdinarySymbol::Typedef(ty)) => Ok(ty.clone()),
            Some(_) => Err(SemanticError {
                message: format!("unknown typedef '{name}'"),
                span,
            }),
            None => {
                if let Some(GlobalOrdinarySymbol::Typedef(ty)) = self.global_symbols.get(name) {
                    Ok(ty.clone())
                } else {
                    Err(SemanticError {
                        message: format!("unknown typedef '{name}'"),
                        span,
                    })
                }
            }
        }
    }

    fn resolve_params(&mut self, params: &[ParamDecl]) -> Result<Vec<Type>, SemanticError> {
        let mut resolved = vec![];
        for p in params {
            let resolved_base_ty = self.resolve_type(&p.base_ty, p.spec_span)?;
            let ty = self.apply_declarator(resolved_base_ty, &p.declarator, p.spec_span)?;
            match ty {
                Type::Void if p.declarator.name().is_none() && params.len() == 1 => break,
                Type::Void => {
                    return Err(SemanticError {
                        message: "cannot have 'void' parameter type".to_string(),
                        span: p.spec_span,
                    });
                }
                Type::Array { element, .. } | Type::IncompleteArray { element } => {
                    resolved.push(Type::Pointer(element));
                }
                Type::Function(_) => resolved.push(Type::Pointer(Box::new(ty))),
                _ => resolved.push(ty),
            }
        }
        Ok(resolved)
    }

    fn resolve_array_type(
        &mut self,
        element_ty: Type,
        len: Option<&Expr>,
        span: Span,
    ) -> Result<Type, SemanticError> {
        if matches!(element_ty, Type::Function(_)) {
            return Err(SemanticError {
                message: "array element cannot have function type".to_string(),
                span,
            });
        }
        if !self.types.is_complete_object_type(&element_ty) {
            return Err(SemanticError {
                message: format!(
                    "array element has incomplete type '{}'",
                    self.types.display(&element_ty)
                ),
                span,
            });
        }
        match len {
            None => Ok(Type::IncompleteArray {
                element: Box::new(element_ty),
            }),
            Some(expr) => {
                let array_len = self.eval_integer_constant_expr(expr)?;

                if array_len < 1 {
                    return Err(SemanticError {
                        message: format!("array length must be greater than 0, got '{array_len}'"),
                        span: expr.diagnostic_span(),
                    });
                }
                let len = usize::try_from(array_len).expect("checked i64 for negative values");
                let element_size = self.types.size(&element_ty);
                if len
                    .checked_mul(element_size)
                    .is_none_or(|v| u32::try_from(v).is_err())
                {
                    return Err(SemanticError {
                        message: "array size exceeds the RV32 address space".to_string(),
                        span: expr.diagnostic_span(),
                    });
                }
                Ok(Type::Array {
                    element: Box::new(element_ty),
                    len,
                })
            }
        }
    }

    fn resolve_function_type(
        &mut self,
        return_type: Type,
        params: &[ParamDecl],
        span: Span,
    ) -> Result<FunctionType, SemanticError> {
        if matches!(
            return_type,
            Type::Array { .. } | Type::IncompleteArray { .. }
        ) {
            return Err(SemanticError {
                message: "function cannot return an array".to_string(),
                span,
            });
        }
        if matches!(return_type, Type::Function(_)) {
            return Err(SemanticError {
                message: "function cannot return a function".to_string(),
                span,
            });
        }
        let resolved_params = self.resolve_params(params)?;

        Ok(FunctionType {
            return_type: Box::new(return_type),
            params: resolved_params,
        })
    }

    fn resolve_type(&mut self, ty: &ParsedType, span: Span) -> Result<Type, SemanticError> {
        match ty {
            ParsedType::Bool => Ok(Type::Bool),
            ParsedType::Char => Ok(Type::Char),
            ParsedType::SignedChar => Ok(Type::SignedChar),
            ParsedType::UnsignedChar => Ok(Type::UnsignedChar),
            ParsedType::Short => Ok(Type::Short),
            ParsedType::UnsignedShort => Ok(Type::UnsignedShort),
            ParsedType::Int => Ok(Type::Int),
            ParsedType::UnsignedInt => Ok(Type::UnsignedInt),
            ParsedType::Long => Ok(Type::Long),
            ParsedType::UnsignedLong => Ok(Type::UnsignedLong),
            ParsedType::Void => Ok(Type::Void),
            ParsedType::Pointer(inner) => {
                Ok(Type::Pointer(Box::new(self.resolve_type(inner, span)?)))
            }
            ParsedType::Array { element, len } => {
                let element_ty = self.resolve_type(element, span)?;
                self.resolve_array_type(element_ty, len.as_deref(), span)
            }
            ParsedType::Function {
                return_type,
                params,
            } => {
                let resolved_return_type = self.resolve_type(return_type, span)?;
                let ty = self.resolve_function_type(resolved_return_type, params, span)?;
                Ok(Type::Function(Box::new(ty)))
            }
            ParsedType::Enum { name, enumerators } => {
                self.resolve_enum(name.as_deref(), enumerators.as_deref(), span)
            }
            ParsedType::Struct { name, fields } => {
                self.resolve_struct(name.as_deref(), fields.as_deref(), span)
            }
            ParsedType::TypedefName { name, span } => self.resolve_typedef(name, *span),
        }
    }

    fn declare_function_signature(
        &mut self,
        name: &str,
        name_span: Span,
        function_type: FunctionType,
        linkage: Linkage,
        has_body: bool,
    ) -> Result<(), SemanticError> {
        match self.global_symbols.get_mut(name) {
            Some(GlobalOrdinarySymbol::GlobalObject(_)) => {
                return Err(SemanticError {
                    message: format!(
                        "function '{name}' conflicts with existing global variable declaration"
                    ),
                    span: name_span,
                });
            }
            Some(GlobalOrdinarySymbol::Function(function)) => {
                if function.return_type != *function_type.return_type {
                    return Err(SemanticError {
                        message: format!(
                            "function declaration and definition must have same return type, got '{}' and '{}'",
                            self.types.display(&function.return_type),
                            self.types.display(&function_type.return_type)
                        ),
                        span: name_span,
                    });
                }
                if function.param_types != function_type.params {
                    return Err(SemanticError {
                        message: format!(
                            "function declaration and definition must have same parameter types, got '{}' and '{}'",
                            self.types.format_type_list(&function.param_types),
                            self.types.format_type_list(&function_type.params)
                        ),
                        span: name_span,
                    });
                }
                if function.linkage != linkage {
                    return Err(SemanticError {
                        message: format!("function '{name}' declared with conflicting linkage"),
                        span: name_span,
                    });
                }
                if has_body && function.defined {
                    return Err(SemanticError {
                        message: format!("duplicate function definition '{name}'"),
                        span: name_span,
                    });
                }

                if has_body {
                    function.defined = true;
                }
            }
            Some(GlobalOrdinarySymbol::EnumConstant(_)) => {
                return Err(SemanticError {
                    message: format!("function '{name}' conflicts with existing enum constant"),
                    span: name_span,
                });
            }
            Some(GlobalOrdinarySymbol::Typedef(_)) => {
                return Err(SemanticError {
                    message: format!("function '{name}' conflicts with existing typedef"),
                    span: name_span,
                });
            }
            None => {
                // For now, limit to 8 args (no stack-passed arguments)
                if function_type.params.len() > 8 {
                    return Err(SemanticError {
                        message: format!(
                            "too many parameters in function {}, got {}, max 8",
                            name,
                            function_type.params.len()
                        ),
                        span: name_span,
                    });
                }
                self.global_symbols.insert(
                    name.to_string(),
                    GlobalOrdinarySymbol::Function(FunctionInfo {
                        return_type: *function_type.return_type,
                        param_types: function_type.params,
                        defined: has_body,
                        linkage,
                    }),
                );
            }
        }
        Ok(())
    }

    fn declare_global(
        &mut self,
        name: &str,
        span: Span,
        ty: Type,
        linkage: Linkage,
    ) -> Result<(), SemanticError> {
        self.validate_object_type(&ty, span)?;
        match self.global_symbols.get(name) {
            Some(GlobalOrdinarySymbol::GlobalObject(_)) => {
                return Err(SemanticError {
                    message: format!("duplicate global definition '{name}'"),
                    span,
                });
            }
            Some(GlobalOrdinarySymbol::Function(_)) => {
                return Err(SemanticError {
                    message: format!(
                        "global variable '{name}' conflicts with existing function declaration"
                    ),
                    span,
                });
            }
            Some(GlobalOrdinarySymbol::EnumConstant(_)) => {
                return Err(SemanticError {
                    message: format!(
                        "global variable '{name}' conflicts with existing enum constant"
                    ),
                    span,
                });
            }
            Some(GlobalOrdinarySymbol::Typedef(_)) => {
                return Err(SemanticError {
                    message: format!("global variable '{name}' conflicts with existing typedef"),
                    span,
                });
            }
            None => {
                let id = self.new_global_id();
                self.global_symbols.insert(
                    name.to_string(),
                    GlobalOrdinarySymbol::GlobalObject(GlobalSymbol { id, ty, linkage }),
                );
            }
        }
        Ok(())
    }

    fn declare_enum_constant(
        &mut self,
        name: &str,
        span: Span,
        value: i64,
    ) -> Result<(), SemanticError> {
        if self.current_function_return_type.is_some() {
            match self.current_scope_mut().ordinary.entry(name.to_string()) {
                Entry::Vacant(entry) => {
                    entry.insert(LocalOrdinarySymbol::EnumConstant(value));
                    Ok(())
                }
                Entry::Occupied(_) => Err(SemanticError {
                    message: format!("duplicate enum '{name}'"),
                    span,
                }),
            }
        } else {
            match self.global_symbols.entry(name.to_string()) {
                Entry::Vacant(entry) => {
                    entry.insert(GlobalOrdinarySymbol::EnumConstant(value));
                    Ok(())
                }
                Entry::Occupied(_) => Err(SemanticError {
                    message: format!("duplicate ordinary identifier '{name}'"),
                    span,
                }),
            }
        }
    }

    fn declare_typedef(&mut self, name: &str, ty: Type, span: Span) -> Result<(), SemanticError> {
        if self.current_function_return_type.is_some() {
            match self.current_scope_mut().ordinary.entry(name.to_string()) {
                Entry::Vacant(entry) => {
                    entry.insert(LocalOrdinarySymbol::Typedef(ty));
                    Ok(())
                }
                Entry::Occupied(_) => Err(SemanticError {
                    message: format!("duplicate typedef '{name}'"),
                    span,
                }),
            }
        } else {
            match self.global_symbols.entry(name.to_string()) {
                Entry::Vacant(entry) => {
                    entry.insert(GlobalOrdinarySymbol::Typedef(ty));
                    Ok(())
                }
                Entry::Occupied(_) => Err(SemanticError {
                    message: format!("duplicate ordinary identifier '{name}'"),
                    span,
                }),
            }
        }
    }

    const fn is_lvalue_expr(expr: &TypedExpr) -> bool {
        matches!(
            expr.kind,
            TypedExprKind::Variable { .. }
                | TypedExprKind::Unary {
                    op: UnaryOp::Dereference,
                    ..
                }
                | TypedExprKind::Index { .. }
                | TypedExprKind::Member { .. }
        )
    }

    fn lvalue_to_rvalue(expr: TypedExpr) -> TypedExpr {
        if Self::is_lvalue_expr(&expr) {
            TypedExpr {
                ty: expr.ty.clone(),
                kind: TypedExprKind::LvalueToRvalue {
                    span: expr.diagnostic_span(),
                    expr: Box::new(expr),
                },
            }
        } else {
            expr
        }
    }

    fn decay_function_to_pointer(expr: TypedExpr) -> TypedExpr {
        match expr.ty {
            Type::Function(_) => TypedExpr {
                ty: Type::Pointer(Box::new(expr.ty.clone())),
                kind: TypedExprKind::FunctionToPointer {
                    span: expr.diagnostic_span(),
                    expr: Box::new(expr),
                },
            },
            _ => expr,
        }
    }

    fn decay_array_to_pointer(expr: TypedExpr) -> TypedExpr {
        match expr.ty {
            Type::Array { ref element, .. } => TypedExpr {
                ty: Type::Pointer(Box::new(*element.clone())),
                kind: TypedExprKind::ArrayToPointer {
                    span: expr.diagnostic_span(),
                    expr: Box::new(expr),
                },
            },
            _ => expr,
        }
    }

    fn decay_expr(expr: TypedExpr) -> TypedExpr {
        let expr = Self::decay_function_to_pointer(expr);
        let expr = Self::decay_array_to_pointer(expr);
        Self::lvalue_to_rvalue(expr)
    }

    fn implicit_cast(expr: TypedExpr, target_ty: &Type) -> TypedExpr {
        if expr.ty == *target_ty {
            expr
        } else {
            TypedExpr {
                kind: TypedExprKind::Cast {
                    span: expr.diagnostic_span(),
                    expr: Box::new(expr),
                },
                ty: target_ty.clone(),
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn check_binary_op_types(
        &self,
        op: BinaryOp,
        op_span: Span,
        left_type: &Type,
        right_type: &Type,
    ) -> Result<BinaryTypeInfo, SemanticError> {
        if matches!(op, BinaryOp::Comma) {
            return Ok(BinaryTypeInfo {
                operand_ty: right_type.clone(),
                result_ty: right_type.clone(),
            });
        }

        if matches!(op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr) {
            if left_type.is_scalar() && right_type.is_scalar() {
                return Ok(BinaryTypeInfo {
                    operand_ty: Type::Int,
                    result_ty: Type::Int,
                });
            }

            return Err(SemanticError {
                message: format!(
                    "cannot perform operation {op} between non-scalar types '{}' and '{}'",
                    self.types.display(left_type),
                    self.types.display(right_type)
                ),
                span: op_span,
            });
        }

        if let Type::Pointer(inner) = left_type
            && right_type.is_integer()
        {
            if op == BinaryOp::Add || op == BinaryOp::Subtract {
                return Ok(BinaryTypeInfo {
                    operand_ty: Type::Pointer(inner.clone()),
                    result_ty: Type::Pointer(inner.clone()),
                });
            }
            return Err(SemanticError {
                message: format!(
                    "cannot perform binary operation '{op}' on types '{}' and '{}'",
                    self.types.display(left_type),
                    self.types.display(right_type)
                ),
                span: op_span,
            });
        }

        if let Type::Pointer(inner) = right_type
            && left_type.is_integer()
        {
            if op == BinaryOp::Add {
                return Ok(BinaryTypeInfo {
                    operand_ty: Type::Pointer(inner.clone()),
                    result_ty: Type::Pointer(inner.clone()),
                });
            }
            return Err(SemanticError {
                message: format!(
                    "cannot perform binary operation '{op}' on types '{}' and '{}'",
                    self.types.display(left_type),
                    self.types.display(right_type)
                ),
                span: op_span,
            });
        }

        if Self::are_compatible_pointer_types(left_type, right_type)
            && (matches!(op, BinaryOp::Equal | BinaryOp::NotEqual) || Self::is_relational_op(op))
        {
            return Ok(BinaryTypeInfo {
                operand_ty: left_type.clone(),
                result_ty: Type::Int,
            });
        }

        if !left_type.is_integer() || !right_type.is_integer() {
            return Err(SemanticError {
                message: format!(
                    "invalid operands to binary operator '{op}'\n\
                     left operand has type '{}'\n\
                     right operand has type '{}'",
                    self.types.display(left_type),
                    self.types.display(right_type)
                ),
                span: op_span,
            });
        }
        let mut operand_ty = Type::usual_arithmetic_type(left_type, right_type);
        let result_ty = if op == BinaryOp::ShiftLeft || op == BinaryOp::ShiftRight {
            left_type
                .promoted()
                .expect("semantic checker should only promote integer types")
        } else {
            match op {
                BinaryOp::Equal
                | BinaryOp::NotEqual
                | BinaryOp::Less
                | BinaryOp::LessEqual
                | BinaryOp::Greater
                | BinaryOp::GreaterEqual
                | BinaryOp::LogicalAnd
                | BinaryOp::LogicalOr => Type::Int,

                _ => operand_ty.clone(),
            }
        };
        if op == BinaryOp::ShiftLeft || op == BinaryOp::ShiftRight {
            operand_ty = left_type
                .promoted()
                .expect("semantic checker should only promote integer types");
        }

        Ok(BinaryTypeInfo {
            operand_ty,
            result_ty,
        })
    }

    const fn is_relational_op(op: BinaryOp) -> bool {
        matches!(
            op,
            BinaryOp::Less | BinaryOp::LessEqual | BinaryOp::Greater | BinaryOp::GreaterEqual
        )
    }

    #[allow(clippy::suspicious_operation_groupings)]
    fn are_compatible_pointer_types(left: &Type, right: &Type) -> bool {
        left.is_pointer()
            && right.is_pointer()
            && (left.is_assignable_from(right) || right.is_assignable_from(left))
    }

    fn is_assignable_expr(target_ty: &Type, value: &TypedExpr) -> bool {
        target_ty.is_assignable_from(&value.ty)
            || (target_ty.is_pointer() && value.is_null_pointer_constant())
    }

    const fn is_inc_dec_type(ty: &Type) -> bool {
        ty.is_integer() || matches!(ty, Type::Pointer(_))
    }

    fn check_addressable_lvalue(
        &mut self,
        expr: &Expr,
        op_span: Span,
    ) -> Result<TypedExpr, SemanticError> {
        match expr {
            Expr::Variable { name, span } => {
                let symbol = self.resolve_object(name, *span)?;

                Ok(TypedExpr {
                    kind: TypedExprKind::Variable {
                        id: symbol.id(),
                        name: name.clone(),
                        span: *span,
                    },
                    ty: symbol.ty().clone(),
                })
            }
            Expr::Unary {
                op: UnaryOp::Dereference,
                op_span,
                expr,
            } => {
                let typed_ptr = self.check_expr(expr)?;

                let Type::Pointer(inner) = &typed_ptr.ty.clone() else {
                    return Err(SemanticError {
                        message: format!(
                            "cannot dereference non-pointer type '{}'",
                            self.types.display(&typed_ptr.ty)
                        ),
                        span: *op_span,
                    });
                };

                Ok(TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: UnaryOp::Dereference,
                        op_span: *op_span,
                        expr: Box::new(typed_ptr),
                    },
                    ty: *inner.clone(),
                })
            }
            Expr::Index { base, index, span } => self.check_index_expr(base, index, *span),
            Expr::Member {
                base,
                access,
                field,
                field_span,
                op_span,
            } => self.check_member_expr(base, *access, field, *field_span, *op_span),
            _ => Err(SemanticError {
                message: "cannot assign to non-lvalue expression".to_string(),
                span: op_span,
            }),
        }
    }

    fn check_assignable_lvalue(
        &mut self,
        expr: &Expr,
        op_span: Span,
    ) -> Result<TypedExpr, SemanticError> {
        let typed = self.check_addressable_lvalue(expr, op_span)?;

        if matches!(typed.ty, Type::Array { .. }) {
            return Err(SemanticError {
                message: "cannot assign to array expression".to_string(),
                span: typed.diagnostic_span(),
            });
        }

        Ok(typed)
    }

    fn check_typedef_group(&mut self, group: &DeclarationGroup) -> Result<(), SemanticError> {
        let base_ty = self.resolve_type(&group.base_ty, group.spec_span)?;

        for decl in &group.declarators {
            let (name, span) = decl.declarator.name().expect("requires named declarator");
            let ty = self.apply_declarator(base_ty.clone(), &decl.declarator, span)?;
            self.declare_typedef(name, ty, span)?;
        }
        Ok(())
    }

    fn apply_declarator(
        &mut self,
        base_ty: Type,
        declarator: &Declarator,
        span: Span,
    ) -> Result<Type, SemanticError> {
        match &declarator.kind {
            DeclaratorKind::Name { .. } | DeclaratorKind::Abstract => Ok(base_ty),
            DeclaratorKind::Pointer(inner) => {
                self.apply_declarator(Type::Pointer(Box::new(base_ty)), inner, span)
            }
            DeclaratorKind::Grouped(inner) => self.apply_declarator(base_ty, inner, span),
            DeclaratorKind::Array { inner, len } => {
                let array_ty = self.resolve_array_type(base_ty, len.as_deref(), span)?;
                self.apply_declarator(array_ty, inner, span)
            }
            DeclaratorKind::Function { inner, params } => {
                let function_type = self.resolve_function_type(base_ty, params, span)?;
                self.apply_declarator(Type::Function(Box::new(function_type)), inner, span)
            }
        }
    }

    fn check_int_literal_expr(
        &self,
        value: u64,
        suffix: IntLiteralSuffix,
        base: IntLiteralBase,
        span: Span,
    ) -> Result<TypedExpr, SemanticError> {
        let ty = match (suffix, base) {
            (IntLiteralSuffix::None, IntLiteralBase::Decimal) => {
                if i32::try_from(value).is_ok() {
                    Type::Int
                } else {
                    return Err(SemanticError {
                        message: format!(
                            "integer literal '{value}' is too large for type '{}'",
                            self.types.display(&Type::Int)
                        ),
                        span,
                    });
                }
            }
            (IntLiteralSuffix::None, IntLiteralBase::Hex) => {
                if i32::try_from(value).is_ok() {
                    Type::Int
                } else if u32::try_from(value).is_ok() {
                    Type::UnsignedInt
                } else {
                    return Err(SemanticError {
                        message: format!(
                            "integer literal '{value}' is too large for type '{}'",
                            self.types.display(&Type::Int)
                        ),
                        span,
                    });
                }
            }
            (IntLiteralSuffix::Unsigned, _) => {
                if u32::try_from(value).is_ok() {
                    Type::UnsignedInt
                } else {
                    return Err(SemanticError {
                        message: format!(
                            "integer literal '{value}' is too large for type '{}'",
                            self.types.display(&Type::UnsignedInt)
                        ),
                        span,
                    });
                }
            }
            (IntLiteralSuffix::Long, _) => {
                if i32::try_from(value).is_ok() {
                    Type::Long
                } else {
                    return Err(SemanticError {
                        message: format!(
                            "integer literal '{value}' is too large for type '{}'",
                            self.types.display(&Type::Long)
                        ),
                        span,
                    });
                }
            }
            (IntLiteralSuffix::UnsignedLong, _) => {
                if u32::try_from(value).is_ok() {
                    Type::UnsignedLong
                } else {
                    return Err(SemanticError {
                        message: format!(
                            "integer literal '{value}' is too large for type '{}'",
                            self.types.display(&Type::UnsignedLong)
                        ),
                        span,
                    });
                }
            }
        };

        Ok(TypedExpr {
            kind: TypedExprKind::IntLiteral { value, span },
            ty,
        })
    }

    fn check_variable_expr(&self, name: &str, span: Span) -> Result<TypedExpr, SemanticError> {
        if let Ok(symbol) = self.resolve_object(name, span) {
            return Ok(TypedExpr {
                kind: TypedExprKind::Variable {
                    id: symbol.id(),
                    name: name.to_string(),
                    span,
                },
                ty: symbol.ty().clone(),
            });
        }
        if let Some(value) = self.resolve_enum_constant(name) {
            return Ok(TypedExpr {
                kind: TypedExprKind::IntLiteral {
                    value: value.cast_unsigned(),
                    span,
                },
                ty: Type::Int,
            });
        }
        if let Ok(symbol) = self.resolve_function(name, span) {
            return Ok(TypedExpr {
                kind: TypedExprKind::FunctionDesignator {
                    name: name.to_string(),
                    name_span: span,
                },
                ty: Type::Function(Box::new(FunctionType {
                    return_type: Box::new(symbol.return_type.clone()),
                    params: symbol.param_types.clone(),
                })),
            });
        }

        Err(SemanticError {
            message: format!("undeclared identifier '{name}'"),
            span,
        })
    }

    fn check_inc_dec_expr(
        &mut self,
        expr: &Expr,
        op_span: Span,
        make_kind: impl FnOnce(Box<TypedExpr>, Span) -> TypedExprKind,
    ) -> Result<TypedExpr, SemanticError> {
        let typed_lvalue = self.check_assignable_lvalue(expr, op_span)?;
        if !Self::is_inc_dec_type(&typed_lvalue.ty) {
            return Err(SemanticError {
                message: format!(
                    "cannot increment or decrement value of type '{}'",
                    self.types.display(&typed_lvalue.ty)
                ),
                span: op_span,
            });
        }
        let ty = typed_lvalue.ty.clone();
        Ok(TypedExpr {
            kind: make_kind(Box::new(typed_lvalue), op_span),
            ty,
        })
    }

    fn check_unary_expr(
        &mut self,
        op: UnaryOp,
        op_span: Span,
        expr: &Expr,
    ) -> Result<TypedExpr, SemanticError> {
        if matches!(op, UnaryOp::AddressOf) {
            let typed_expr = self.check_addressable_lvalue(expr, op_span)?;
            return Ok(TypedExpr {
                ty: Type::Pointer(Box::new(typed_expr.ty.clone())),
                kind: TypedExprKind::Unary {
                    op,
                    op_span,
                    expr: Box::new(typed_expr),
                },
            });
        }
        let typed_expr = self.check_expr(expr)?;
        let ty = match op {
            UnaryOp::LogicalNot => Type::Int,
            UnaryOp::BitwiseNot | UnaryOp::Negate => {
                if !typed_expr.ty.is_integer() {
                    return Err(SemanticError {
                        message: format!(
                            "cannot perform unary operation '{op}' on non-integer type '{}'",
                            self.types.display(&typed_expr.ty)
                        ),
                        span: op_span,
                    });
                }
                typed_expr
                    .ty
                    .promoted()
                    .expect("semantic checker should only promote integer types")
            }
            UnaryOp::Dereference => match &typed_expr.ty {
                Type::Pointer(inner) => *inner.clone(),
                _ => {
                    return Err(SemanticError {
                        message: format!(
                            "cannot dereference non-pointer type '{}'",
                            self.types.display(&typed_expr.ty)
                        ),
                        span: op_span,
                    });
                }
            },
            UnaryOp::AddressOf => unreachable!("handled above"),
        };
        Ok(TypedExpr {
            kind: TypedExprKind::Unary {
                op,
                op_span,
                expr: Box::new(typed_expr),
            },
            ty,
        })
    }

    fn check_call_expr(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        span: Span,
    ) -> Result<TypedExpr, SemanticError> {
        let typed_callee = self.check_expr_raw(callee)?;
        let typed_callee = match typed_callee.ty {
            Type::Function(_) => typed_callee,
            _ => Self::lvalue_to_rvalue(typed_callee),
        };
        let function_ty = match &typed_callee.ty {
            Type::Function(function_ty) => function_ty,
            Type::Pointer(inner) => match inner.as_ref() {
                Type::Function(function_ty) => function_ty,
                _ => {
                    return Err(SemanticError {
                        message: format!(
                            "type '{}' is not callable",
                            self.types.display(&typed_callee.ty)
                        ),
                        span,
                    });
                }
            },
            _ => {
                return Err(SemanticError {
                    message: format!(
                        "type '{}' is not callable",
                        self.types.display(&typed_callee.ty)
                    ),
                    span,
                });
            }
        };
        let callee_label = match callee {
            Expr::Variable { name, span } => Some((name.as_str(), *span)),
            _ => None,
        }
        .map_or_else(
            || "function pointer".to_string(),
            |(name, _)| format!("function '{name}'"),
        );

        if args.len() > 8 {
            return Err(SemanticError {
                message: format!(
                    "too many arguments in call to {callee_label}, got {}, max 8",
                    args.len()
                ),
                span: typed_callee.diagnostic_span(),
            });
        }

        if function_ty.params.len() != args.len() {
            return Err(SemanticError {
                message: format!(
                    "call to {callee_label} has {} arguments, declaration has {}",
                    args.len(),
                    function_ty.params.len()
                ),
                span: typed_callee.diagnostic_span(),
            });
        }

        let typed_args = args
            .iter()
            .zip(function_ty.params.iter())
            .map(|(arg, ty)| {
                let typed_arg = self.check_expr(arg)?;
                if !Self::is_assignable_expr(ty, &typed_arg) {
                    return Err(SemanticError {
                        message: format!(
                            "cannot pass value of type '{}' to parameter of type '{}'",
                            self.types.display(&typed_arg.ty),
                            self.types.display(ty)
                        ),
                        span: typed_arg.diagnostic_span(),
                    });
                }
                Ok(Self::implicit_cast(typed_arg, ty))
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(TypedExpr {
            ty: *function_ty.return_type.clone(),
            kind: TypedExprKind::Call {
                callee: Box::new(typed_callee),
                args: typed_args,
                span,
            },
        })
    }

    fn check_index_expr(
        &mut self,
        base: &Expr,
        index: &Expr,
        span: Span,
    ) -> Result<TypedExpr, SemanticError> {
        let typed_base = self.check_expr(base)?;
        let typed_index = self.check_expr(index)?;

        if !typed_index.ty.is_integer() {
            return Err(SemanticError {
                message: format!(
                    "array index must be integer type, found '{}'",
                    self.types.display(&typed_index.ty)
                ),
                span,
            });
        }

        let element_ty = match &typed_base.ty {
            Type::Array { element, .. } | Type::Pointer(element) => *element.clone(),
            ty => {
                return Err(SemanticError {
                    message: format!(
                        "cannot index expression of type '{}'",
                        self.types.display(ty)
                    ),
                    span,
                });
            }
        };

        Ok(TypedExpr {
            kind: TypedExprKind::Index {
                base: Box::new(typed_base),
                index: Box::new(typed_index),
                span,
            },
            ty: element_ty,
        })
    }

    const fn is_valid_cast(target: &Type, source: &Type) -> bool {
        (target.is_integer() || target.is_pointer()) && (source.is_integer() || source.is_pointer())
    }

    fn check_cast_expr(
        &mut self,
        ty: &Type,
        expr: &Expr,
        span: Span,
    ) -> Result<TypedExpr, SemanticError> {
        let typed_expr = self.check_expr(expr)?;

        if !Self::is_valid_cast(ty, &typed_expr.ty) {
            return Err(SemanticError {
                message: format!(
                    "cannot cast type '{}' to '{}'",
                    self.types.display(&typed_expr.ty),
                    self.types.display(ty)
                ),
                span,
            });
        }

        Ok(TypedExpr {
            ty: ty.clone(),
            kind: TypedExprKind::Cast {
                expr: Box::new(typed_expr),
                span,
            },
        })
    }

    fn check_sizeof_type_expr(&self, ty: &Type, span: Span) -> Result<TypedExpr, SemanticError> {
        if !self.types.is_complete_object_type(ty) {
            let msg = match ty {
                Type::Function(_) => {
                    "invalid application of 'sizeof' to a function type".to_string()
                }
                _ => format!(
                    "invalid application of 'sizeof' to incomplete type '{}'",
                    self.types.display(ty)
                ),
            };
            return Err(SemanticError { message: msg, span });
        }
        let value = self.types.size(ty);
        Ok(TypedExpr {
            kind: TypedExprKind::IntLiteral {
                value: value.try_into().expect("can't convert usize to u64"),
                span,
            },
            ty: Type::UnsignedLong,
        })
    }

    fn check_sizeof_expr_expr(
        &mut self,
        expr: &Expr,
        span: Span,
    ) -> Result<TypedExpr, SemanticError> {
        let typed_operand = self.check_expr_raw(expr)?;
        self.check_sizeof_type_expr(&typed_operand.ty, span)
    }

    fn check_member_expr(
        &mut self,
        base: &Expr,
        access: MemberAccessKind,
        field: &str,
        field_span: Span,
        op_span: Span,
    ) -> Result<TypedExpr, SemanticError> {
        let typed_base = match access {
            MemberAccessKind::Direct => self.check_expr_raw(base)?,
            MemberAccessKind::Pointer => self.check_expr(base)?,
        };

        let struct_ty = match access {
            MemberAccessKind::Direct => &typed_base.ty,
            MemberAccessKind::Pointer => {
                let Some(pointee_ty) = typed_base.ty.pointee() else {
                    return Err(SemanticError {
                        message: format!(
                            "cannot access field '{field}' through non-pointer type '{}'",
                            self.types.display(&typed_base.ty)
                        ),
                        span: op_span,
                    });
                };

                if !matches!(pointee_ty, Type::Struct(id) if self.types.struct_fields(*id).is_some())
                {
                    return Err(SemanticError {
                        message: format!(
                            "cannot access field '{field}' through pointer to non-struct type '{}'",
                            self.types.display(pointee_ty)
                        ),
                        span: op_span,
                    });
                }
                pointee_ty
            }
        };

        let Some((field_ty, offset)) = self.types.field_info(struct_ty, field) else {
            return Err(SemanticError {
                message: format!(
                    "type '{}' has no field named '{field}'",
                    self.types.display(struct_ty)
                ),
                span: field_span,
            });
        };

        let offset = u32::try_from(offset).map_err(|_| SemanticError {
            message: "struct member offset exceeds the RV32 address space".to_string(),
            span: op_span,
        })?;

        Ok(TypedExpr {
            ty: field_ty,
            kind: TypedExprKind::Member {
                base: Box::new(typed_base),
                access,
                field: field.to_string(),
                field_span,
                op_span,
                offset,
            },
        })
    }

    fn check_conditional_expr(
        &mut self,
        condition: &Expr,
        true_expr: &Expr,
        false_expr: &Expr,
        span: Span,
    ) -> Result<TypedExpr, SemanticError> {
        let typed_cond = self.check_expr(condition)?;
        let typed_true_expr = self.check_expr(true_expr)?;
        let typed_false_expr = self.check_expr(false_expr)?;

        if !typed_cond.ty.is_scalar() {
            return Err(SemanticError {
                message: format!(
                    "conditional operator must have scalar type, found '{}'",
                    self.types.display(&typed_cond.ty)
                ),
                span: typed_cond.diagnostic_span(),
            });
        }

        let result_type = if typed_true_expr.ty.is_integer() && typed_false_expr.ty.is_integer() {
            Type::usual_arithmetic_type(&typed_true_expr.ty, &typed_false_expr.ty)
        } else if typed_true_expr.ty == typed_false_expr.ty
            || (typed_true_expr.ty.is_pointer() && typed_false_expr.is_null_pointer_constant())
        {
            typed_true_expr.ty.clone()
        } else if typed_false_expr.ty.is_pointer() && typed_true_expr.is_null_pointer_constant() {
            typed_false_expr.ty.clone()
        } else if typed_true_expr
            .ty
            .is_void_pointer_compatible_with(&typed_false_expr.ty)
        {
            Type::Pointer(Box::new(Type::Void))
        } else {
            return Err(SemanticError {
                message: format!(
                    "incompatible operand types in conditional expression ('{}' and '{}')",
                    self.types.display(&typed_true_expr.ty),
                    self.types.display(&typed_false_expr.ty)
                ),
                span,
            });
        };

        if matches!(result_type, Type::Struct(_)) {
            Err(SemanticError {
                message: "struct-valued conditional expressions are not yet supported".to_string(),
                span,
            })
        } else {
            Ok(TypedExpr {
                kind: TypedExprKind::Conditional {
                    condition: Box::new(typed_cond),
                    true_expr: Box::new(typed_true_expr),
                    false_expr: Box::new(typed_false_expr),
                    span,
                },
                ty: result_type,
            })
        }
    }

    #[allow(clippy::too_many_lines)]
    fn check_expr_raw(&mut self, expr: &Expr) -> Result<TypedExpr, SemanticError> {
        match expr {
            Expr::IntLiteral {
                value,
                suffix,
                base,
                span,
            } => self.check_int_literal_expr(*value, *suffix, *base, *span),
            Expr::Variable { name, span } => self.check_variable_expr(name, *span),
            Expr::Unary { op, op_span, expr } => self.check_unary_expr(*op, *op_span, expr),
            Expr::Binary {
                op,
                op_span,
                left,
                right,
            } => {
                let typed_left = self.check_expr(left)?;
                let typed_right = self.check_expr(right)?;

                if matches!(op, BinaryOp::Equal | BinaryOp::NotEqual)
                    && ((typed_left.ty.is_pointer() && typed_right.is_null_pointer_constant())
                        || (typed_right.ty.is_pointer() && typed_left.is_null_pointer_constant()))
                {
                    let operand_ty = if typed_left.ty.is_pointer() {
                        typed_left.ty.clone()
                    } else {
                        typed_right.ty.clone()
                    };

                    return Ok(TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: *op,
                            op_span: *op_span,
                            operand_ty,
                            left: Box::new(typed_left),
                            right: Box::new(typed_right),
                        },
                        ty: Type::Int,
                    });
                }

                let type_info =
                    self.check_binary_op_types(*op, *op_span, &typed_left.ty, &typed_right.ty)?;

                Ok(TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: *op,
                        op_span: *op_span,
                        operand_ty: type_info.operand_ty,
                        left: Box::new(typed_left),
                        right: Box::new(typed_right),
                    },
                    ty: type_info.result_ty,
                })
            }
            Expr::Call { callee, args, span } => self.check_call_expr(callee, args, *span),
            Expr::Assign {
                target,
                op_span,
                value,
            } => {
                let typed_target = self.check_assignable_lvalue(target, *op_span)?;
                let typed_value = self.check_expr(value)?;

                if !Self::is_assignable_expr(&typed_target.ty, &typed_value) {
                    return Err(SemanticError {
                        message: format!(
                            "cannot assign value of type '{}' to variable of type '{}'",
                            self.types.display(&typed_value.ty),
                            self.types.display(&typed_target.ty)
                        ),
                        span: *op_span,
                    });
                }

                let ty = typed_target.ty.clone();
                Ok(TypedExpr {
                    kind: TypedExprKind::Assign {
                        target: Box::new(typed_target),
                        op_span: *op_span,
                        value: Box::new(Self::implicit_cast(typed_value, &ty)),
                    },
                    ty,
                })
            }
            Expr::CompoundAssign {
                target,
                op,
                op_span,
                value,
            } => {
                let typed_target = self.check_assignable_lvalue(target, *op_span)?;
                let typed_value = self.check_expr(value)?;

                let type_info =
                    self.check_binary_op_types(*op, *op_span, &typed_target.ty, &typed_value.ty)?;

                if !typed_target.ty.is_assignable_from(&type_info.result_ty) {
                    return Err(SemanticError {
                        message: format!(
                            "cannot assign value of type '{}' to variable of type '{}'",
                            self.types.display(&type_info.result_ty),
                            self.types.display(&typed_target.ty)
                        ),
                        span: *op_span,
                    });
                }

                let ty = typed_target.ty.clone();
                Ok(TypedExpr {
                    kind: TypedExprKind::CompoundAssign {
                        target: Box::new(typed_target),
                        op: *op,
                        op_span: *op_span,
                        operand_ty: type_info.operand_ty,
                        value: Box::new(typed_value),
                    },
                    ty,
                })
            }
            Expr::PrefixInc { expr, op_span } => {
                self.check_inc_dec_expr(expr, *op_span, |expr, op_span| TypedExprKind::PrefixInc {
                    expr,
                    op_span,
                })
            }
            Expr::PrefixDec { expr, op_span } => {
                self.check_inc_dec_expr(expr, *op_span, |expr, op_span| TypedExprKind::PrefixDec {
                    expr,
                    op_span,
                })
            }
            Expr::PostfixInc { expr, op_span } => {
                self.check_inc_dec_expr(expr, *op_span, |expr, op_span| TypedExprKind::PostfixInc {
                    expr,
                    op_span,
                })
            }
            Expr::PostfixDec { expr, op_span } => {
                self.check_inc_dec_expr(expr, *op_span, |expr, op_span| TypedExprKind::PostfixDec {
                    expr,
                    op_span,
                })
            }
            Expr::Index { base, index, span } => self.check_index_expr(base, index, *span),
            Expr::Cast { ty, expr, span } => {
                let resolved_ty = self.resolve_type(ty, *span)?;
                self.check_cast_expr(&resolved_ty, expr, *span)
            }
            Expr::SizeOfType { ty, span } => {
                let resolved_ty = self.resolve_type(ty, *span)?;
                self.check_sizeof_type_expr(&resolved_ty, *span)
            }
            Expr::SizeOfExpr { expr, span } => self.check_sizeof_expr_expr(expr, *span),
            Expr::StringLiteral { bytes, span } => {
                let ty = Type::Array {
                    element: Box::new(Type::Char),
                    len: bytes.len() + 1,
                };

                Ok(TypedExpr {
                    kind: TypedExprKind::StringLiteral {
                        bytes: bytes.clone(),
                        span: *span,
                    },
                    ty,
                })
            }
            Expr::Member {
                base,
                access,
                field,
                field_span,
                op_span,
            } => self.check_member_expr(base, *access, field, *field_span, *op_span),
            Expr::Conditional {
                condition,
                true_expr,
                false_expr,
                span,
            } => self.check_conditional_expr(condition, true_expr, false_expr, *span),
            Expr::BoolLiteral { value, span } => Ok(TypedExpr {
                kind: TypedExprKind::IntLiteral {
                    value: u64::from(*value),
                    span: *span,
                },
                ty: Type::Bool,
            }),
        }
    }

    fn check_expr(&mut self, expr: &Expr) -> Result<TypedExpr, SemanticError> {
        let typed = self.check_expr_raw(expr)?;
        Ok(Self::decay_expr(typed))
    }

    fn check_string_array_initializer(
        &self,
        element_ty: &Type,
        array_len: usize,
        bytes: &[u8],
        span: Span,
    ) -> Result<TypedInitializer, SemanticError> {
        if !matches!(
            element_ty,
            Type::Char | Type::SignedChar | Type::UnsignedChar
        ) {
            return Err(SemanticError {
                message: format!(
                    "cannot initialize array of type '{}' from string literal",
                    self.types.display(element_ty)
                ),
                span,
            });
        }

        let initialized_len = bytes.len() + 1;
        if initialized_len > array_len {
            return Err(SemanticError {
                message: format!(
                  "string literal initializer has {initialized_len} bytes including NUL, but array
                  has length {array_len}"
              ),
                span,
            });
        }

        let mut values = Vec::with_capacity(initialized_len);
        for byte in bytes.iter().copied().chain(std::iter::once(0)) {
            values.push(TypedExpr {
                kind: TypedExprKind::IntLiteral {
                    value: u64::from(byte),
                    span,
                },
                ty: Type::Int,
            });
        }
        Ok(TypedInitializer::List(values))
    }

    fn check_initializer(
        &mut self,
        target_ty: &Type,
        name_span: Span,
        initializer: &Initializer,
    ) -> Result<TypedInitializer, SemanticError> {
        match (target_ty, initializer) {
            (
                Type::Array { element, len },
                Initializer::Expr(Expr::StringLiteral { bytes, span }),
            ) => self.check_string_array_initializer(element, *len, bytes, *span),
            (
                Type::Array {
                    element: element_ty,
                    len: array_len,
                },
                Initializer::List(values),
            ) => {
                // Arrays must be initialized with a List
                let mut typed_values = vec![];

                if values.len() > *array_len {
                    return Err(SemanticError {
                        message: format!(
                            "array initializer list must have <= '{array_len}' elements, has '{}' elements",
                            values.len()
                        ),
                        span: name_span,
                    });
                }

                for value in values {
                    let typed_value = self.check_expr(value)?;
                    if !Self::is_assignable_expr(element_ty, &typed_value) {
                        return Err(SemanticError {
                            message: format!(
                                "cannot assign value of type '{}' to array of type '{}'",
                                self.types.display(&typed_value.ty),
                                self.types.display(element_ty)
                            ),
                            span: typed_value.diagnostic_span(),
                        });
                    }
                    typed_values.push(Self::implicit_cast(typed_value, element_ty));
                }

                Ok(TypedInitializer::List(typed_values))
            }
            (ty, Initializer::Expr(init_expr)) if ty.is_scalar() => {
                // Scalars must be initialized with an Expr
                let typed_init = self.check_expr(init_expr)?;
                if !Self::is_assignable_expr(target_ty, &typed_init) {
                    return Err(SemanticError {
                        message: format!(
                            "cannot assign value of type '{}' to variable of type '{}'",
                            self.types.display(&typed_init.ty),
                            self.types.display(target_ty)
                        ),
                        span: typed_init.diagnostic_span(),
                    });
                }

                Ok(TypedInitializer::Expr(Self::implicit_cast(
                    typed_init, target_ty,
                )))
            }
            (Type::Array { .. }, Initializer::Expr(_)) => Err(SemanticError {
                message: "array must be initialized with list".to_string(),
                span: name_span,
            }),
            (ty, Initializer::List(_)) if ty.is_scalar() => Err(SemanticError {
                message: format!(
                    "cannot initialize scalar type '{}' with list",
                    self.types.display(target_ty)
                ),
                span: name_span,
            }),
            (Type::IncompleteArray { .. }, _) => Err(SemanticError {
                message: "array size must be specified or inferred from an initializer".to_string(),
                span: name_span,
            }),
            (Type::Function(_) | Type::Void, _) => Err(SemanticError {
                message: format!(
                    "'{}' type is not an object type",
                    self.types.display(target_ty)
                ),
                span: name_span,
            }),
            (Type::Struct(_), _) => Err(SemanticError {
                message: "struct initializers are not supported".to_string(),
                span: name_span,
            }),
            _ => unreachable!("all cases caught above"),
        }
    }

    fn complete_decl_type_from_initializer(
        ty: &Type,
        init: Option<&Initializer>,
        span: Span,
    ) -> Result<Type, SemanticError> {
        match (ty, init) {
            (
                Type::IncompleteArray { element },
                Some(Initializer::Expr(Expr::StringLiteral { bytes, .. })),
            ) if matches!(
                element.as_ref(),
                Type::Char | Type::SignedChar | Type::UnsignedChar
            ) =>
            {
                Ok(Type::Array {
                    element: element.clone(),
                    len: bytes.len() + 1,
                })
            }
            (Type::IncompleteArray { element }, Some(Initializer::List(values)))
                if !values.is_empty() =>
            {
                Ok(Type::Array {
                    element: element.clone(),
                    len: values.len(),
                })
            }
            (Type::IncompleteArray { .. }, _) => Err(SemanticError {
                message: "array size must be specified or inferred from an initializer".to_string(),
                span,
            }),

            _ => Ok(ty.clone()),
        }
    }

    fn check_switch_statement(
        &mut self,
        cond: &Expr,
        body: &Statement,
        span: Span,
    ) -> Result<TypedStatement, SemanticError> {
        let typed_cond = self.check_expr(cond)?;
        if !typed_cond.ty.is_integer() {
            return Err(SemanticError {
                message: format!(
                    "switch condition must be integer type, found '{}'",
                    self.types.display(&typed_cond.ty)
                ),
                span: typed_cond.diagnostic_span(),
            });
        }
        let promoted_type = typed_cond
            .ty
            .promoted()
            .expect("cannot use unpromotable type");
        self.enter_switch(promoted_type);
        let res = self.check_statement(body);
        self.exit_switch();
        let typed_body = res?;
        Ok(TypedStatement::Switch {
            cond: typed_cond,
            body: Box::new(typed_body),
            span,
        })
    }

    fn check_case_statement(
        &mut self,
        value: &Expr,
        body: &Statement,
        span: Span,
    ) -> Result<TypedStatement, SemanticError> {
        if self.switch_stack.is_empty() {
            return Err(SemanticError {
                message: "cannot declare 'case' outside of 'switch' context".to_string(),
                span,
            });
        }

        let const_value = self.eval_integer_constant_expr(value)?;
        let promoted_value = match self.switch_condition_type() {
            #[allow(clippy::cast_possible_truncation)]
            Type::Int | Type::Long => i64::from(const_value as i32),
            #[allow(clippy::cast_possible_truncation)]
            #[allow(clippy::cast_sign_loss)]
            Type::UnsignedInt | Type::UnsignedLong => i64::from(const_value as u32),
            _ => unreachable!(),
        };
        if !self.add_case_to_switch(promoted_value) {
            return Err(SemanticError {
                message: format!("duplicate case value '{promoted_value}'"),
                span,
            });
        }

        let typed_body = self.check_statement(body)?;
        Ok(TypedStatement::Case {
            value: promoted_value,
            body: Box::new(typed_body),
            span,
        })
    }

    fn check_default_statement(
        &mut self,
        body: &Statement,
        span: Span,
    ) -> Result<TypedStatement, SemanticError> {
        if self.switch_stack.is_empty() {
            return Err(SemanticError {
                message: "cannot declare 'default' outside of 'switch' context".to_string(),
                span,
            });
        }
        if !self.add_default_to_switch() {
            return Err(SemanticError {
                message: "duplicate default label".to_string(),
                span,
            });
        }
        let typed_body = self.check_statement(body)?;
        Ok(TypedStatement::Default {
            body: Box::new(typed_body),
            span,
        })
    }

    fn check_local_decl_group(
        &mut self,
        group: &DeclarationGroup,
    ) -> Result<Vec<TypedLocalDecl>, SemanticError> {
        let base_ty = self.resolve_type(&group.base_ty, group.spec_span)?;
        let mut typed_declarations = vec![];
        for init_decl in &group.declarators {
            let (name, span) = init_decl
                .declarator
                .name()
                .expect("requires named declarator");
            let ty = self.apply_declarator(base_ty.clone(), &init_decl.declarator, span)?;
            if matches!(ty, Type::Function(_)) {
                return Err(SemanticError {
                    message: "function declarations are not supported inside blocks".to_string(),
                    span,
                });
            }
            let ty = Self::complete_decl_type_from_initializer(
                &ty,
                init_decl.initializer.as_ref(),
                span,
            )?;
            let symbol = self.declare_local(&ty, name, span)?;
            let typed_initializer = if let Some(initializer) = &init_decl.initializer {
                Some(self.check_initializer(&ty, span, initializer)?)
            } else {
                None
            };
            typed_declarations.push(TypedLocalDecl {
                id: symbol.id,
                ty,
                name: name.to_string(),
                name_span: span,
                init: typed_initializer,
            });
        }

        Ok(typed_declarations)
    }

    #[allow(clippy::too_many_lines)]
    fn check_statement(&mut self, statement: &Statement) -> Result<TypedStatement, SemanticError> {
        match statement {
            Statement::Return { expr, span } => {
                if let Some(expr) = expr {
                    let typed_expr = self.check_expr(expr)?;

                    let return_type = self
                        .current_function_return_type
                        .as_ref()
                        .expect("return statement checked outside function");
                    if return_type == &Type::Void {
                        return Err(SemanticError {
                            message: format!(
                                "function returning '{}' cannot have a return value",
                                self.types.display(return_type)
                            ),
                            span: expr.diagnostic_span(),
                        });
                    }
                    if !Self::is_assignable_expr(return_type, &typed_expr) {
                        return Err(SemanticError {
                            message: format!(
                                "cannot return value of type '{}' from function returning '{}'",
                                self.types.display(&typed_expr.ty),
                                self.types.display(return_type)
                            ),
                            span: expr.diagnostic_span(),
                        });
                    }
                    Ok(TypedStatement::Return(Some(Self::implicit_cast(
                        typed_expr,
                        return_type,
                    ))))
                } else {
                    let return_type = self
                        .current_function_return_type
                        .as_ref()
                        .expect("return statement checked outside function");
                    if return_type != &Type::Void {
                        return Err(SemanticError {
                            message: format!(
                                "function returning '{}' requires a return value",
                                self.types.display(return_type)
                            ),
                            span: *span,
                        });
                    }
                    Ok(TypedStatement::Return(None))
                }
            }
            Statement::Decl(group) => {
                let typed_declarations = self.check_local_decl_group(group)?;
                Ok(TypedStatement::Decl(typed_declarations))
            }
            Statement::Block(body) => self.check_block(body),
            Statement::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let typed_cond = self.check_expr(cond)?;
                let typed_then = self.check_statement(then_branch)?;
                let typed_else = if let Some(else_statement) = else_branch {
                    Some(self.check_statement(else_statement)?)
                } else {
                    None
                };

                Ok(TypedStatement::If {
                    cond: typed_cond,
                    then_branch: Box::new(typed_then),
                    else_branch: typed_else.map(Box::new),
                })
            }
            Statement::While { cond, body } => {
                self.enter_loop();
                let res = (|| -> Result<TypedStatement, SemanticError> {
                    let typed_cond = self.check_expr(cond)?;
                    let typed_body = self.check_statement(body)?;

                    Ok(TypedStatement::While {
                        cond: typed_cond,
                        body: Box::new(typed_body),
                    })
                })();
                self.exit_loop();
                res
            }
            Statement::DoWhile { body, cond } => {
                self.enter_loop();
                let res = (|| -> Result<TypedStatement, SemanticError> {
                    let typed_body = self.check_statement(body)?;
                    let typed_cond = self.check_expr(cond)?;

                    Ok(TypedStatement::DoWhile {
                        body: Box::new(typed_body),
                        cond: typed_cond,
                    })
                })();
                self.exit_loop();
                res
            }
            Statement::For {
                init,
                cond,
                post,
                body,
            } => {
                self.enter_loop();
                self.enter_scope();

                let res = (|| -> Result<TypedStatement, SemanticError> {
                    let typed_init = if let Some(init_statement) = init {
                        Some(self.check_statement(init_statement)?)
                    } else {
                        None
                    };
                    let typed_cond = if let Some(cond_expr) = cond {
                        Some(self.check_expr(cond_expr)?)
                    } else {
                        None
                    };
                    let typed_post = if let Some(post_expr) = post {
                        Some(self.check_expr(post_expr)?)
                    } else {
                        None
                    };
                    let typed_body = self.check_statement(body)?;

                    Ok(TypedStatement::For {
                        init: typed_init.map(Box::new),
                        cond: typed_cond,
                        post: typed_post,
                        body: Box::new(typed_body),
                    })
                })();
                self.exit_scope();
                self.exit_loop();
                res
            }
            Statement::Empty => Ok(TypedStatement::Empty),
            Statement::ExprStatement(expr) => {
                Ok(TypedStatement::ExprStatement(self.check_expr(expr)?))
            }
            Statement::Break { span } => {
                if !self.in_loop() && !self.in_switch() {
                    return Err(SemanticError {
                        message: "cannot use 'break' outside of a loop or switch".to_string(),
                        span: *span,
                    });
                }
                Ok(TypedStatement::Break { span: *span })
            }
            Statement::Continue { span } => {
                if !self.in_loop() {
                    return Err(SemanticError {
                        message: "cannot use 'continue' outside of a loop".to_string(),
                        span: *span,
                    });
                }
                Ok(TypedStatement::Continue { span: *span })
            }
            Statement::Switch { cond, body, span } => {
                self.check_switch_statement(cond, body, *span)
            }
            Statement::Case { value, body, span } => self.check_case_statement(value, body, *span),
            Statement::Default { body, span } => self.check_default_statement(body, *span),
            Statement::Typedef(typedefs) => {
                self.check_typedef_group(typedefs)?;
                Ok(TypedStatement::Empty)
            }
        }
    }

    fn check_block(&mut self, body: &[Statement]) -> Result<TypedStatement, SemanticError> {
        self.enter_scope();
        let res = (|| -> Result<TypedStatement, SemanticError> {
            let mut typed_body = vec![];
            for statement in body {
                typed_body.push(self.check_statement(statement)?);
            }

            Ok(TypedStatement::Block(typed_body))
        })();
        self.exit_scope();
        res
    }

    fn check_function_def(
        &mut self,
        function: &FunctionDef,
    ) -> Result<TypedFunction, SemanticError> {
        self.enter_scope();
        let (name, name_span) = function
            .declarator
            .name()
            .expect("must have named declarator");
        let function_symbol = self.resolve_function(name, name_span)?.clone();
        let old_return_type = self
            .current_function_return_type
            .replace(function_symbol.return_type.clone());

        let res = (|| -> Result<TypedFunction, SemanticError> {
            let mut typed_params = vec![];
            let params = function
                .declarator
                .function_params()
                .expect("expected function declarator");
            for (resolved_ty, param) in function_symbol.param_types.iter().zip(params) {
                let Some((name, name_span)) = param.declarator.name() else {
                    return Err(SemanticError {
                        message: "expected parameter name in function definition".to_string(),
                        span: param.spec_span,
                    });
                };
                let symbol = self.declare_local(resolved_ty, name, name_span)?;
                typed_params.push(TypedParam {
                    id: symbol.id,
                    ty: symbol.ty,
                    name: name.to_string(),
                    name_span,
                });
            }
            let mut typed_body = vec![];
            for statement in &function.body {
                typed_body.push(self.check_statement(statement)?);
            }

            Ok(TypedFunction {
                return_type: function_symbol.return_type.clone(),
                name: name.to_string(),
                name_span,
                params: typed_params,
                body: typed_body,
                linkage: function_symbol.linkage,
            })
        })();

        self.current_function_return_type = old_return_type;
        self.exit_scope();
        res
    }

    fn check_global_decl(
        &mut self,
        global: &InitDeclarator,
    ) -> Result<TypedGlobalDecl, SemanticError> {
        let (name, name_span) = global.declarator.name().expect("must be named declarator");
        let global_symbol = self.resolve_global_object(name, name_span)?;
        let typed_init = global
            .initializer
            .as_ref()
            .map(|init| self.check_initializer(&global_symbol.ty, name_span, init))
            .transpose()?;
        let global_init = match &typed_init {
            Some(TypedInitializer::Expr(expr)) => Some(GlobalInitializer::Scalar(
                TypedExpr::eval_global_initializer(expr)?,
            )),
            Some(TypedInitializer::List(exprs)) => {
                let values = exprs
                    .iter()
                    .map(TypedExpr::eval_global_initializer)
                    .collect::<Result<Vec<_>, _>>()?;
                Some(GlobalInitializer::List(values))
            }
            None => None,
        };
        Ok(TypedGlobalDecl {
            id: global_symbol.id,
            ty: global_symbol.ty,
            name: name.to_string(),
            name_span,
            init: global_init,
            linkage: global_symbol.linkage,
        })
    }

    fn check_main_function(&self, span: Span) -> Result<(), SemanticError> {
        match self.global_symbols.get("main") {
            Some(GlobalOrdinarySymbol::Function(_)) => Ok(()),
            _ => Err(SemanticError {
                message: "no 'main' function found".to_string(),
                span,
            }),
        }
    }

    fn resolve_linkage(
        &self,
        name: &str,
        storage_class: Option<StorageClass>,
        is_function: bool,
    ) -> Linkage {
        match (storage_class, is_function) {
            (Some(StorageClass::Static), _) => Linkage::Internal,
            (Some(StorageClass::Extern), _) | (None, true) => {
                let symbol = self.global_symbols.get(name);
                match symbol {
                    Some(GlobalOrdinarySymbol::Function(func)) => func.linkage,
                    Some(GlobalOrdinarySymbol::GlobalObject(obj)) => obj.linkage,
                    _ => Linkage::External,
                }
            }
            (None, false) => Linkage::External,
            (Some(StorageClass::Typedef), _) => unreachable!("handled previously"),
        }
    }

    fn declare_external_group(&mut self, group: &DeclarationGroup) -> Result<(), SemanticError> {
        if group.storage_class == Some(StorageClass::Typedef) {
            return self.check_typedef_group(group);
        }
        let base_ty = self.resolve_type(&group.base_ty, group.spec_span)?;

        for decl in &group.declarators {
            let (name, name_span) = decl.declarator.name().expect("must be named declarator");
            let ty = self.apply_declarator(base_ty.clone(), &decl.declarator, name_span)?;
            let linkage =
                self.resolve_linkage(name, group.storage_class, matches!(ty, Type::Function(_)));
            match ty {
                Type::Function(function_type) => {
                    if decl.initializer.is_some() {
                        return Err(SemanticError {
                            message: "function declaration cannot have an initializer".to_string(),
                            span: group.spec_span,
                        });
                    }

                    self.declare_function_signature(
                        name,
                        name_span,
                        *function_type,
                        linkage,
                        false,
                    )?;
                }
                ty => {
                    let completed_ty = Self::complete_decl_type_from_initializer(
                        &ty,
                        decl.initializer.as_ref(),
                        name_span,
                    )?;
                    self.declare_global(name, name_span, completed_ty, linkage)?;
                }
            }
        }

        Ok(())
    }

    fn declare_function_def(&mut self, function: &FunctionDef) -> Result<(), SemanticError> {
        let (name, name_span) = function
            .declarator
            .name()
            .expect("must be named declarator");
        let base_ty = self.resolve_type(&function.base_ty, function.spec_span)?;
        let ty = self.apply_declarator(base_ty, &function.declarator, name_span)?;

        let Type::Function(function_type) = ty else {
            unreachable!("parser guarantees a function declarator")
        };
        let linkage = self.resolve_linkage(name, function.storage_class, true);
        self.declare_function_signature(name, name_span, *function_type, linkage, true)
    }
}

/// Performs semantic analysis and returns a typed AST.
///
/// # Errors
///
/// Returns a [`SemanticError`] when the program violates the currently supported
/// semantic rules, such as using undeclared variables, redeclaring locals, or
/// applying operators to unsupported operand types.
///
/// # Panics
///
/// Panics if a manually constructed AST violates parser invariants, such as
/// an unnamed file-scope object or a function definition without a function
/// declarator.
pub fn check(program: &Program) -> Result<TypedProgram, SemanticError> {
    let mut checker = Checker::new();

    for decl in &program.declarations {
        match decl {
            ExternalDecl::Declaration(group) => checker.declare_external_group(group),
            ExternalDecl::FunctionDef(function) => checker.declare_function_def(function),
        }?;
    }

    checker.check_main_function(program.eof_span)?;

    let mut declarations = vec![];
    for decl in &program.declarations {
        match decl {
            ExternalDecl::FunctionDef(function) => {
                declarations.push(TypedExternalDecl::Function(
                    checker.check_function_def(function)?,
                ));
            }
            ExternalDecl::Declaration(group) => {
                if group.storage_class == Some(StorageClass::Typedef) {
                    continue;
                }
                for init_decl in &group.declarators {
                    let (name, _) = init_decl
                        .declarator
                        .name()
                        .expect("expect named declarator");
                    let symbol = checker.global_symbols.get(name);
                    if let Some(GlobalOrdinarySymbol::GlobalObject(_)) = symbol {
                        let typed_global_decl = checker.check_global_decl(init_decl)?;
                        declarations.push(TypedExternalDecl::Global(typed_global_decl));
                    }
                }
            }
        }
    }

    Ok(TypedProgram {
        declarations,
        eof_span: program.eof_span,
        types: checker.types,
    })
}
