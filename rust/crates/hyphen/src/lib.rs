//! TeX/Liang hyphenation (#2190): a compact flat sorted-edge CSR trie over
//! UTF-16 code units with a deduplicated nonzero digit-priority pool.
//!
//! Patterns are passed either as a front-coded UTF-8 stream (leading `0x00`,
//! each record prefixed by a 1-byte shared UTF-16 prefix length `0x00..=0x1f`,
//! #2361) or as newline-separated TeX pattern strings (with `_` marking word
//! boundaries and ASCII digits `0`–`9` marking Liang priorities). Duplicate
//! letter sequences follow last-wins semantics (matching `hypher`). Lookups
//! run directly over UTF-16 code units padded with `_`, returning UTF-16
//! break offsets into the unpadded word.

const NO_NODE: u32 = u32::MAX;
const NO_EDGE: u32 = u32::MAX;
const ASCII_ROOT_LEN: usize = 128;

#[derive(Clone, Copy)]
struct Node {
    edge_start: u32,
    val_start: u32,
    edge_len: u16,
    val_len: u16,
}

struct BuildNode {
    first_edge: u32,
    edge_count: u16,
    val_start: u32,
    val_len: u16,
}

struct BuildEdge {
    ch: u16,
    target: u32,
    next: u32,
}

/// Deduplicating interner for packed `(pos << 4) | val` priority slices,
/// using a small FNV-1a open-addressed table so WASM stays free of `HashMap`.
struct ValuePool {
    data: Vec<u16>,
    /// Table entries store `(offset, len)` with `len == 0` meaning empty slot.
    table: Vec<(u32, u16)>,
    used: usize,
}

impl ValuePool {
    fn new() -> Self {
        Self { data: Vec::new(), table: vec![(0, 0); 256], used: 0 }
    }

    fn hash(slice: &[u16]) -> u32 {
        let mut h: u32 = 0x811c_9dc5;
        for &v in slice {
            h ^= u32::from(v);
            h = h.wrapping_mul(0x0100_0193);
        }
        h
    }

    fn grow(&mut self) {
        let new_cap = self.table.len() * 2;
        let mask = new_cap - 1;
        let mut next = vec![(0, 0); new_cap];
        for &(off, len) in &self.table {
            if len == 0 {
                continue;
            }
            let slice = &self.data[off as usize..off as usize + len as usize];
            let mut slot = (Self::hash(slice) as usize) & mask;
            while next[slot].1 != 0 {
                slot = (slot + 1) & mask;
            }
            next[slot] = (off, len);
        }
        self.table = next;
    }

    fn intern(&mut self, slice: &[u16]) -> (u32, u16) {
        if slice.is_empty() {
            return (0, 0);
        }
        if (self.used + 1) * 10 >= self.table.len() * 7 {
            self.grow();
        }
        let mask = self.table.len() - 1;
        let mut slot = (Self::hash(slice) as usize) & mask;
        loop {
            let (off, len) = self.table[slot];
            if len == 0 {
                let start = self.data.len() as u32;
                let n = slice.len() as u16;
                self.data.extend_from_slice(slice);
                self.table[slot] = (start, n);
                self.used += 1;
                return (start, n);
            }
            if len as usize == slice.len() && &self.data[off as usize..off as usize + len as usize] == slice {
                return (off, len);
            }
            slot = (slot + 1) & mask;
        }
    }
}

/// Compiled TeX/Liang hyphenation dictionary.
pub struct HyphenDict {
    nodes: Vec<Node>,
    edge_chars: Vec<u16>,
    edge_targets: Vec<u32>,
    /// Packed nonzero pattern priorities: `(pos << 4) | val`.
    values: Vec<u16>,
    /// O(1) first-step table for ASCII code units at the root node.
    root_ascii: [u32; ASCII_ROOT_LEN],
    exceptions: std::collections::BTreeMap<Vec<u16>, Vec<u16>>,
}

fn split_pattern_units(units: &[u16], letters: &mut Vec<u16>, vals: &mut Vec<u16>) {
    letters.clear();
    vals.clear();
    for &cu in units {
        if (b'0' as u16..=b'9' as u16).contains(&cu) {
            let d = cu - (b'0' as u16);
            if d > 0 {
                let pos = letters.len() as u16;
                vals.push((pos << 4) | d);
            }
        } else {
            letters.push(cu);
        }
    }
}

fn insert_pattern(
    bnodes: &mut Vec<BuildNode>,
    bedges: &mut Vec<BuildEdge>,
    root_ascii: &mut [u32; ASCII_ROOT_LEN],
    pool: &mut ValuePool,
    letters: &[u16],
    vals: &[u16],
) {
    if letters.is_empty() {
        return;
    }
    let mut cur: u32 = 0;
    for &cu in letters {
        let next = if cur == 0 && (cu as usize) < ASCII_ROOT_LEN {
            let existing = root_ascii[cu as usize];
            if existing != NO_NODE {
                existing
            } else {
                let target = bnodes.len() as u32;
                bnodes.push(BuildNode { first_edge: NO_EDGE, edge_count: 0, val_start: 0, val_len: 0 });
                let edge_idx = bedges.len() as u32;
                bedges.push(BuildEdge { ch: cu, target, next: bnodes[0].first_edge });
                bnodes[0].first_edge = edge_idx;
                bnodes[0].edge_count += 1;
                root_ascii[cu as usize] = target;
                target
            }
        } else {
            let mut e = bnodes[cur as usize].first_edge;
            let mut found = NO_NODE;
            while e != NO_EDGE {
                let edge = &bedges[e as usize];
                if edge.ch == cu {
                    found = edge.target;
                    break;
                }
                e = edge.next;
            }
            if found != NO_NODE {
                found
            } else {
                let target = bnodes.len() as u32;
                bnodes.push(BuildNode { first_edge: NO_EDGE, edge_count: 0, val_start: 0, val_len: 0 });
                let edge_idx = bedges.len() as u32;
                bedges.push(BuildEdge { ch: cu, target, next: bnodes[cur as usize].first_edge });
                bnodes[cur as usize].first_edge = edge_idx;
                bnodes[cur as usize].edge_count += 1;
                target
            }
        };
        cur = next;
    }

    // Last-wins semantics (matches `hypher` when duplicate letter
    // sequences appear, e.g. generated syllable overrides).
    let (val_start, val_len) = pool.intern(vals);
    bnodes[cur as usize].val_start = val_start;
    bnodes[cur as usize].val_len = val_len;
}

impl HyphenDict {
    /// Compiles TeX patterns (`_` for word boundaries, ASCII digits `0`–`9`
    /// for Liang priorities) into a compact flat CSR trie.
    ///
    /// Accepts either a front-coded UTF-8 stream (leading `0x00`, each record
    /// prefixed by a 1-byte shared UTF-16 prefix length `0x00..=0x1f`, #2361)
    /// or plain newline-separated UTF-8 patterns.
    pub fn from_patterns(text: &str) -> Self {
        let front_coded = text.as_bytes().first() == Some(&0);
        let cap = if front_coded { text.len() / 2 + 16 } else { text.len() / 3 + 16 };
        let mut bnodes = Vec::with_capacity(cap);
        let mut bedges = Vec::with_capacity(cap);
        bnodes.push(BuildNode { first_edge: NO_EDGE, edge_count: 0, val_start: 0, val_len: 0 });
        let mut pool = ValuePool::new();
        let mut root_ascii = [NO_NODE; ASCII_ROOT_LEN];

        let mut letters: Vec<u16> = Vec::with_capacity(32);
        let mut vals: Vec<u16> = Vec::with_capacity(16);
        let mut utf16_buf = [0u16; 2];

        if front_coded {
            let mut cur_pat: Vec<u16> = Vec::with_capacity(32);
            let mut has_record = false;
            for ch in text.chars() {
                if (ch as u32) < 0x20 {
                    if has_record {
                        split_pattern_units(&cur_pat, &mut letters, &mut vals);
                        insert_pattern(&mut bnodes, &mut bedges, &mut root_ascii, &mut pool, &letters, &vals);
                    }
                    let keep = (ch as usize).min(cur_pat.len());
                    cur_pat.truncate(keep);
                    has_record = true;
                } else {
                    cur_pat.extend_from_slice(ch.encode_utf16(&mut utf16_buf));
                }
            }
            if has_record {
                split_pattern_units(&cur_pat, &mut letters, &mut vals);
                insert_pattern(&mut bnodes, &mut bedges, &mut root_ascii, &mut pool, &letters, &vals);
            }
        } else {
            for raw_line in text.split('\n') {
                let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
                if line.is_empty() {
                    continue;
                }
                letters.clear();
                vals.clear();
                for ch in line.chars() {
                    if ch.is_ascii_digit() {
                        let d = (ch as u8) - b'0';
                        if d > 0 {
                            let pos = letters.len() as u16;
                            vals.push((pos << 4) | u16::from(d));
                        }
                    } else {
                        let encoded = ch.encode_utf16(&mut utf16_buf);
                        letters.extend_from_slice(encoded);
                    }
                }
                insert_pattern(&mut bnodes, &mut bedges, &mut root_ascii, &mut pool, &letters, &vals);
            }
        }

        // Flatten into CSR with edges sorted ascending by UTF-16 code unit.
        let total_edges = bedges.len();
        let mut nodes = Vec::with_capacity(bnodes.len());
        let mut edge_chars = vec![0u16; total_edges];
        let mut edge_targets = vec![0u32; total_edges];
        let mut cursor: u32 = 0;

        for bn in &bnodes {
            let start = cursor as usize;
            let len = bn.edge_count as usize;
            let mut e = bn.first_edge;
            let mut k = 0;
            while e != NO_EDGE {
                let edge = &bedges[e as usize];
                edge_chars[start + k] = edge.ch;
                edge_targets[start + k] = edge.target;
                k += 1;
                e = edge.next;
            }
            // Insertion sort on each node's edges (avg degree < 1.5; max ~60).
            for i in 1..len {
                let ch = edge_chars[start + i];
                let tgt = edge_targets[start + i];
                let mut j = i;
                while j > 0 && edge_chars[start + j - 1] > ch {
                    edge_chars[start + j] = edge_chars[start + j - 1];
                    edge_targets[start + j] = edge_targets[start + j - 1];
                    j -= 1;
                }
                edge_chars[start + j] = ch;
                edge_targets[start + j] = tgt;
            }
            nodes.push(Node {
                edge_start: cursor,
                val_start: bn.val_start,
                edge_len: bn.edge_count,
                val_len: bn.val_len,
            });
            cursor += len as u32;
        }

        Self { nodes, edge_chars, edge_targets, values: pool.data, root_ascii, exceptions: Default::default() }
    }

    #[inline]
    fn step(&self, node_idx: u32, ch: u16) -> u32 {
        let node = &self.nodes[node_idx as usize];
        let len = node.edge_len as usize;
        if len == 0 {
            return NO_NODE;
        }
        let start = node.edge_start as usize;
        let slice = &self.edge_chars[start..start + len];
        if len <= 8 {
            for (k, &c) in slice.iter().enumerate() {
                if c == ch {
                    return self.edge_targets[start + k];
                }
                if c > ch {
                    return NO_NODE;
                }
            }
            NO_NODE
        } else {
            let mut lo = 0;
            let mut hi = len;
            while lo < hi {
                let mid = (lo + hi) >> 1;
                let c = slice[mid];
                if c < ch {
                    lo = mid + 1;
                } else if c > ch {
                    hi = mid;
                } else {
                    return self.edge_targets[start + mid];
                }
            }
            NO_NODE
        }
    }

    /// Override a word with an ordered set of UTF-16 boundaries. An empty set
    /// keeps the word whole. Exceptions also override dictionary minima.
    pub fn set_exception(&mut self, lower: &str, breaks: &[u16]) -> bool {
        let units: Vec<_> = lower.encode_utf16().collect();
        if units.is_empty()
            || units.len() > u16::MAX as usize
            || breaks.windows(2).any(|p| p[0] >= p[1])
            || breaks
                .iter()
                .any(|&i| i == 0 || i as usize >= units.len() || (0xdc00..=0xdfff).contains(&units[i as usize]))
        {
            return false;
        }
        self.exceptions.insert(units, breaks.to_vec());
        true
    }

    /// Computes UTF-16 break offsets for `padded` (`['_', lower..., '_']`),
    /// writing them into `breaks` and returning the break count.
    ///
    /// Matches `hypher`'s exact boundary rules:
    /// `i > left_min && i < word_len - right_min && (points[i] & 1) != 0`
    /// where `i` is the 1-based index in `padded` (`i - 1` in the unpadded word).
    pub fn hyphenate_padded(
        &self,
        padded: &[u16],
        left_min: usize,
        right_min: usize,
        points: &mut Vec<u8>,
        breaks: &mut Vec<u16>,
    ) -> usize {
        breaks.clear();
        let word_len = padded.len();
        if word_len <= 2 || word_len - 2 > u16::MAX as usize {
            return 0;
        }
        if !self.exceptions.is_empty()
            && let Some(answer) = self.exceptions.get(&padded[1..word_len - 1])
        {
            breaks.extend_from_slice(answer);
            return answer.len();
        }
        let start_i = left_min.saturating_add(1).max(1);
        let end_i = word_len.saturating_sub(right_min).min(word_len - 1);
        if start_i >= end_i {
            return 0;
        }

        points.clear();
        points.resize(word_len + 1, 0);

        for i in 0..word_len {
            let c0 = padded[i];
            let mut node_idx =
                if (c0 as usize) < ASCII_ROOT_LEN { self.root_ascii[c0 as usize] } else { self.step(0, c0) };
            if node_idx == NO_NODE {
                continue;
            }
            let mut j = i;
            loop {
                let node = &self.nodes[node_idx as usize];
                if node.val_len != 0 {
                    let vstart = node.val_start as usize;
                    let vend = vstart + node.val_len as usize;
                    for &packed in &self.values[vstart..vend] {
                        let pos = (packed >> 4) as usize;
                        let val = (packed & 0x0f) as u8;
                        let idx = i + pos;
                        if val > points[idx] {
                            points[idx] = val;
                        }
                    }
                }
                j += 1;
                if j >= word_len {
                    break;
                }
                node_idx = self.step(node_idx, padded[j]);
                if node_idx == NO_NODE {
                    break;
                }
            }
        }

        for (i, &p) in points.iter().enumerate().take(end_i).skip(start_i) {
            if (p & 1) != 0 {
                breaks.push((i - 1) as u16);
            }
        }
        breaks.len()
    }

    /// Number of trie nodes (for diagnostics and tests).
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Number of deduplicated nonzero priority entries.
    pub fn value_count(&self) -> usize {
        self.values.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hyphenate_word(dict: &HyphenDict, word: &str, left_min: usize, right_min: usize) -> Vec<String> {
        let lower = word.to_lowercase();
        let mut padded = Vec::with_capacity(lower.len() + 2);
        padded.push(b'_' as u16);
        padded.extend(lower.encode_utf16());
        padded.push(b'_' as u16);
        let mut points = Vec::new();
        let mut breaks = Vec::new();
        dict.hyphenate_padded(&padded, left_min, right_min, &mut points, &mut breaks);
        let units: Vec<u16> = word.encode_utf16().collect();
        let mut out = Vec::new();
        let mut prev = 0usize;
        for &b in &breaks {
            let b = b as usize;
            out.push(String::from_utf16_lossy(&units[prev..b]));
            prev = b;
        }
        out.push(String::from_utf16_lossy(&units[prev..]));
        out
    }

    #[test]
    fn basic_liang_patterns() {
        let dict = HyphenDict::from_patterns("_hy3ph\nhy1p\nhe2n\n3na\n1ti\n2on_\n");
        assert_eq!(hyphenate_word(&dict, "hyphenation", 2, 2), vec!["hy", "phe", "na", "tion"]);
        assert_eq!(hyphenate_word(&dict, "Hyphenation", 2, 2), vec!["Hy", "phe", "na", "tion"]);
        // Higher left/right min suppresses outer breaks.
        assert_eq!(hyphenate_word(&dict, "hyphenation", 3, 5), vec!["hyphe", "nation"]);
    }

    #[test]
    fn last_wins_on_duplicate_letter_sequences() {
        // Mirrors cyrillicSyllables: а4а overrides а1а.
        let dict = HyphenDict::from_patterns("а1а\nа4а\n1бьа\nбь8а\n");
        let mut padded: Vec<u16> = vec![b'_' as u16];
        padded.extend("таалим".encode_utf16());
        padded.push(b'_' as u16);
        let mut points = Vec::new();
        let mut breaks = Vec::new();
        dict.hyphenate_padded(&padded, 2, 2, &mut points, &mut breaks);
        assert!(breaks.is_empty());
    }

    #[test]
    fn zero_digit_pattern_overwrites_previous() {
        let dict = HyphenDict::from_patterns("ab1cd\nabcd\n");
        assert_eq!(hyphenate_word(&dict, "abcd", 2, 2), vec!["abcd"]);
    }

    #[test]
    fn non_ascii_and_value_dedup() {
        let dict = HyphenDict::from_patterns("1ба\n1ва\n1га\n1да\n1жа\n1за\n1ка\n1ла\n1ма\n1на\n");
        // All 10 patterns share the same priority slice `[(0, 1)]`.
        assert_eq!(dict.value_count(), 1);
        assert_eq!(hyphenate_word(&dict, "балаган", 2, 2), vec!["ба", "ла", "ган"]);
    }

    #[test]
    fn boundary_and_empty_words() {
        let dict = HyphenDict::from_patterns("a1b\nb1c\n");
        assert_eq!(hyphenate_word(&dict, "", 2, 2), vec![""]);
        assert_eq!(hyphenate_word(&dict, "abc", 2, 2), vec!["abc"]);
        assert_eq!(hyphenate_word(&dict, "abcb", 2, 2), vec!["ab", "cb"]);
    }

    fn front_code(patterns: &[&str]) -> String {
        let mut sorted: Vec<Vec<u16>> = patterns.iter().map(|s| s.encode_utf16().collect()).collect();
        sorted.sort();
        let mut out = String::new();
        let mut prev: &[u16] = &[];
        for pat in &sorted {
            let mut k = 0usize;
            let lim = prev.len().min(pat.len()).min(31);
            while k < lim && prev[k] == pat[k] {
                k += 1;
            }
            if k > 0 && k < pat.len() && (pat[k] & 0xfc00) == 0xdc00 {
                k -= 1;
            }
            out.push(char::from_u32(k as u32).unwrap());
            out.push_str(&String::from_utf16(&pat[k..]).unwrap());
            prev = pat;
        }
        out
    }

    #[test]
    fn front_coded_matches_newline_separated_identically() {
        let patterns = [
            "_hy3ph",
            "hy1p",
            "he2n",
            "3na",
            "1ti",
            "2on_",
            "1ба",
            "1ва",
            "1га",
            "1да",
            "1жа",
            "1за",
            "1ка",
            "1ла",
            "1ма",
            "1на",
            "1a2bcdefghijklmnopqrstuvwxyz1234567890",
            "1a2bcdefghijklmnopqrstuvwxyz1234567891",
        ];
        let plain = HyphenDict::from_patterns(&patterns.join("\n"));
        let fc = HyphenDict::from_patterns(&front_code(&patterns));
        assert_eq!(fc.node_count(), plain.node_count());
        assert_eq!(fc.value_count(), plain.value_count());
        assert_eq!(hyphenate_word(&fc, "hyphenation", 2, 2), hyphenate_word(&plain, "hyphenation", 2, 2));
        assert_eq!(hyphenate_word(&fc, "балаган", 2, 2), hyphenate_word(&plain, "балаган", 2, 2));
    }

    #[test]
    fn front_coded_handles_empty_and_clamped_prefix_lengths() {
        // Single empty record and clamped k > prev.len() never panic.
        let empty = HyphenDict::from_patterns("\x00");
        assert_eq!(empty.node_count(), 1);
        let clamped = HyphenDict::from_patterns("\x00a1b\x1fc");
        assert_eq!(hyphenate_word(&clamped, "abcb", 1, 1), vec!["a", "bcb"]);
    }
}
