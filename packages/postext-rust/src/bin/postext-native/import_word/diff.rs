//! Same bounded line comparison and tie break as the public command.
//! Keep one byte per operation and reuse lines from the two input texts.
use std::fmt::Write as _;

const CONTEXT: usize = 3;
const MAX_CELLS: usize = 4_000_000;

fn middle(a: &[&str], b: &[&str], ops: &mut Vec<u8>) {
    let (n, m) = (a.len(), b.len());
    if n == 0 || m == 0 || n.saturating_mul(m) > MAX_CELLS {
        ops.extend(std::iter::repeat_n(b'-', n));
        ops.extend(std::iter::repeat_n(b'+', m));
        return;
    }
    let stride = m + 1;
    let mut lcs = vec![0u32; (n + 1) * stride];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let at = i * stride + j;
            lcs[at] = if a[i] == b[j] { lcs[at + stride + 1] + 1 } else { lcs[at + stride].max(lcs[at + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        let at = i * stride + j;
        if i < n && j < m && a[i] == b[j] {
            ops.push(b' ');
            i += 1;
            j += 1;
        } else if i < n && (j == m || lcs[at + stride] >= lcs[at + 1]) {
            ops.push(b'-');
            i += 1;
        } else {
            ops.push(b'+');
            j += 1;
        }
    }
}

pub(super) fn append(out: &mut String, path: &str, before: &str, after: &str) {
    if before == after {
        return;
    }
    let a: Vec<_> = before.split_inclusive('\n').collect();
    let b: Vec<_> = after.split_inclusive('\n').collect();
    let start = a.iter().zip(&b).take_while(|(l, r)| l == r).count();
    let suffix = a[start..].iter().rev().zip(b[start..].iter().rev()).take_while(|(l, r)| l == r).count();
    let mut ops = vec![b' '; start.min(CONTEXT)];
    middle(&a[start..a.len() - suffix], &b[start..b.len() - suffix], &mut ops);
    ops.extend(std::iter::repeat_n(b' ', suffix.min(CONTEXT)));
    writeln!(out, "--- a/{path}\n+++ b/{path}").unwrap();
    let mut old = start.saturating_sub(CONTEXT);
    let mut new = old;
    let mut pos = 0;
    while let Some(next) = ops[pos..].iter().position(|&op| op != b' ') {
        let first = pos + next.saturating_sub(CONTEXT);
        old += first - pos;
        new += first - pos;
        let mut last = pos + next;
        for (i, &op) in ops.iter().enumerate().skip(last + 1) {
            if op != b' ' {
                last = i;
            } else if i - last > 2 * CONTEXT {
                break;
            }
        }
        pos = (last + CONTEXT + 1).min(ops.len());
        let hunk = &ops[first..pos];
        let n = hunk.iter().filter(|&&op| op != b'+').count();
        let m = hunk.iter().filter(|&&op| op != b'-').count();
        writeln!(out, "@@ -{},{n} +{},{m} @@", old + usize::from(n != 0), new + usize::from(m != 0)).unwrap();
        for &op in hunk {
            let line = if op == b'+' { b[new] } else { a[old] };
            out.push(char::from(op));
            out.push_str(line);
            if !line.ends_with('\n') {
                out.push_str("\n\\ No newline at end of file\n");
            }
            old += usize::from(op != b'+');
            new += usize::from(op != b'-');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn diff(a: &str, b: &str) -> String {
        let mut out = String::new();
        append(&mut out, "c.md", a, b);
        out
    }
    #[test]
    fn line_endings_and_insertions() {
        assert_eq!(diff("", ""), "");
        assert_eq!(diff("", "a"), "--- a/c.md\n+++ b/c.md\n@@ -0,0 +1,1 @@\n+a\n\\ No newline at end of file\n");
        assert_eq!(diff("a\n", ""), "--- a/c.md\n+++ b/c.md\n@@ -1,1 +0,0 @@\n-a\n");
        assert!(diff("a\r\nb", "a\r\nb\n").ends_with(" a\r\n-b\n\\ No newline at end of file\n+b\n"));
    }
    #[test]
    fn separate_hunks_and_shifted_lines() {
        for n in 0..10 {
            let gap = "x\n".repeat(n);
            let d = diff(&format!("a\n{gap}b\n"), &format!("c\nd\n{gap}z\n"));
            assert_eq!(d.matches("@@ -").count(), if n <= 6 { 1 } else { 2 });
            if n > 6 {
                assert!(d.contains(&format!("@@ -{},4 +{},4 @@", n - 1, n)));
            }
        }
    }
    #[test]
    fn bounded_middle_preserves_shared_context() {
        let d = diff(&format!("a\n{}b\n", "x\n".repeat(2001)), &format!("a\n{}b\n", "y\n".repeat(2001)));
        assert!(d.contains("@@ -1,2003 +1,2003 @@\n a\n-x\n"));
        assert!(d.ends_with("+y\n b\n"));
    }
}
