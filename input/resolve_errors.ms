var good_global u64 = 5;
var bad_global u64 = undefined_global;
var bad_global_type strng;

fn undefined_names() {
    var a u64 = undefined_var;
    a = a + undefined_left * 2;
    a = -undefined_operand;
    undefined_target = 10;
    undefined_function();
    return undefined_return;
}

fn undefined_types() {
    var a strng = 10;
    var b *strng;
    var c [3]strng;
    var d [2]*strng;
    return good_global;
}

fn scopes() {
    for var i u64 = 0; i < 10; i = i + 1 {
        var inside_loop u64 = i;
    }
    if undefined_cond > 1 {
        var inside_if u64 = 1;
    }
    var self_reference u64 = self_reference;
    return inside_loop + inside_if + i;
}

fn no_errors_here() {
    var x u64 = good_global;
    var shadow u64 = 1;
    if x > 1 {
        var shadow u64 = 2;
        x = shadow;
    }
    undefined_names();
    return x;
}
