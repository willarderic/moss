var 5 u64 = 10;
var missing_type = 10;

fn 123() {
}

fn no_parens {
}

fn bad_declarations() {
    let x = 10;
    var = 10;
    var a [u64 = 10;
    var b [3 u64;
    var c * = 10;
    var d u64 10;
    var e u64 = ;
    var valid_after_errors u64 = 1;
}

x = 10;

fn bad_expressions() {
    var a u64 = 1;
    a = 1 + ;
    a = * ;
    a = 1 2;
    bad_declarations(;
    return ;
}

fn bad_control_flow() {
    if > 5 { }
    for var i u64 = 0; i < 10 { }
    return 1;
}
