//! Sorting as the original's machine does, whose comparisons are not always
//! an order.
pub(super) fn sort<T>(list: &mut [T], compare: impl Fn(&T, &T) -> f64) {
    // The run at the start, turned round when it goes down.
    let mut run = 1;
    if list.len() > 1 {
        run = 2;
        let down = compare(&list[1], &list[0]) < 0.;
        while run < list.len() && (compare(&list[run], &list[run - 1]) < 0.) == down {
            run += 1
        }
        if down {
            list[..run].reverse()
        }
    }
    for at in run..list.len() {
        let (mut left, mut right) = (0, at);
        while left < right {
            let middle = left + (right - left) / 2;
            if compare(&list[at], &list[middle]) < 0. { right = middle } else { left = middle + 1 }
        }
        list[left..=at].rotate_right(1)
    }
}
