//! Duration labels are decimal digits followed by m, or the single unknown duration.
//! Sort by successive bits so even long common prefixes cost linear work.

pub(super) fn join(mut labels: Vec<String>) -> String {
    sort(&mut labels, 0);
    labels.dedup();
    labels.join(",")
}

// Each partition examines one bit of each remaining byte. Only recurse on the
// shorter half, bounding stack depth by the number of bits in a slice length.
fn sort(mut labels: &mut [String], mut bit: usize) {
    while labels.len() > 1 {
        let byte = bit / 8;
        // The trailing m prevents a label from being a prefix of another.
        if byte == labels[0].len() {
            return;
        }
        let mask = 0x80 >> (bit % 8);
        let mut split = 0;
        for index in 0..labels.len() {
            if labels[index].as_bytes()[byte] & mask == 0 {
                labels.swap(split, index);
                split += 1;
            }
        }
        bit += 1;
        let (left, right) = labels.split_at_mut(split);
        let (short, long) = if left.len() < right.len() {
            (left, right)
        } else {
            (right, left)
        };
        sort(short, bit);
        labels = long;
    }
}
