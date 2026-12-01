fn main() {
	var sum u64 = 0;
	for var i u64 = 0; i < 10; i = i + 1 {
		sum = sum + i;
	}
	return sum;
}
