fn is_numeric_type(type_name: &str) -> bool {
    let builtin_type = match BuiltInTypes::from_str(type_name) {
        Ok(t) => t,
        Err(_) => return false,
    };
    match builtin_type {
        BuiltInTypes::U8
        | BuiltInTypes::I8
        | BuiltInTypes::Char
        | BuiltInTypes::U16
        | BuiltInTypes::I16
        | BuiltInTypes::U32
        | BuiltInTypes::I32
        | BuiltInTypes::U64
        | BuiltInTypes::I64 => true,
        _ => false,
    }
}

fn is_bool_type(type_name: &str) -> bool {
    let builtin_type = match BuiltInTypes::from_str(type_name) {
        Ok(t) => t,
        Err(_) => return false,
    };
    match builtin_type {
        BuiltInTypes::Bool => true,
        _ => false,
    }
}
