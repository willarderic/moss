fn main() {
	var x u64 = 20;
	var y u64 = 10;
	var z u64;
	if x > y {
		z = x - y;
	} else if x < y {
		z = y - x;
	} else {
		z = 0;
	}
	return z;
}
