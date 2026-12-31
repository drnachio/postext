//! SEA word segmentation (#2201): compact flat sorted-edge CSR trie built
//! directly from ICU's front-coded word lists (Thai, Lao, Khmer, Myanmar),
//! paired with an allocation-free dynamic-programming breaker that matches
//! `packages/postext/src/measure/wordLists/segment.ts` bit for bit.

mod marks;

use marks::boundary_at;
pub use marks::is_repeat;

const NO_NODE: u32 = u32::MAX;
const NO_EDGE: u32 = u32::MAX;
const INF: u32 = u32::MAX / 2;

/// Printable ASCII codes `0x21..=0x7e` excluding `'` (0x27) and `\` (0x5c),
/// matching `CODE_LUT` in `packages/postext/src/measure/wordLists/lists.ts`.
const CODE_LUT: [i8; 128] = {
    let mut lut = [-1i8; 128];
    let mut idx = 0i8;
    let mut c = 0x21usize;
    while c <= 0x7e {
        if c != 0x27 && c != 0x5c {
            lut[c] = idx;
            idx += 1;
        }
        c += 1;
    }
    lut
};

#[derive(Clone, Copy)]
struct Node {
    edge_start: u32,
    edge_len: u16,
    is_word: u8,
}

struct BuildNode {
    first_edge: u32,
    edge_count: u16,
    is_word: bool,
}

struct BuildEdge {
    ch: u16,
    target: u32,
    next: u32,
}

/// Reusable scratch buffers for `WordSegDict::segment`, avoiding per-call
/// heap allocations once grown to the longest run.
#[derive(Default)]
pub struct WorkBuf {
    valid: Vec<u8>,
    word_unk: Vec<u32>,
    word_brk: Vec<u32>,
    word_end: Vec<u32>,
    loose_unk: Vec<u32>,
    loose_brk: Vec<u32>,
    loose_end: Vec<u32>,
}

impl WorkBuf {
    pub const fn new() -> Self {
        Self {
            valid: Vec::new(),
            word_unk: Vec::new(),
            word_brk: Vec::new(),
            word_end: Vec::new(),
            loose_unk: Vec::new(),
            loose_brk: Vec::new(),
            loose_end: Vec::new(),
        }
    }
}

/// Compiled forward CSR trie for one SEA word list.
pub struct WordSegDict {
    nodes: Vec<Node>,
    edge_chars: Vec<u16>,
    edge_targets: Vec<u32>,
    longest: usize,
}

#[inline]
fn less(a: (u32, u32), b: (u32, u32)) -> bool {
    a.0 < b.0 || (a.0 == b.0 && a.1 < b.1)
}

#[inline]
fn after(ws: &WorkBuf, k: usize, n: usize, from_loose: bool) -> (u32, u32) {
    if k == n {
        return (0, 0);
    }
    let w = (ws.word_unk[k], ws.word_brk[k].saturating_add(1));
    let l = (ws.loose_unk[k], ws.loose_brk[k].saturating_add(u32::from(!from_loose)));
    if less(l, w) { l } else { w }
}

impl WordSegDict {
    /// Compiles a front-coded packed word list directly into a flat CSR trie
    /// in one linear pass over the ASCII stream, without materializing strings.
    pub fn from_packed(alphabet: &[u16], prefix: usize, words_raw: &[u8], longest: usize) -> Self {
        let est = (words_raw.len() / 2).max(16);
        let mut bnodes = Vec::with_capacity(est);
        let mut bedges: Vec<BuildEdge> = Vec::with_capacity(est);
        bnodes.push(BuildNode { first_edge: NO_EDGE, edge_count: 0, is_word: false });

        let mut path: Vec<u32> = Vec::with_capacity(longest.saturating_add(4));
        path.push(0);
        let mut cur_len = 0usize;
        let mut started = false;

        for &b in words_raw {
            let code = if b < 128 { CODE_LUT[b as usize] } else { -1 };
            if code < 0 {
                continue;
            }
            let code = code as usize;
            if code < prefix {
                if started {
                    bnodes[path[cur_len] as usize].is_word = true;
                }
                if code < cur_len {
                    cur_len = code;
                }
                started = true;
            } else {
                let alpha_idx = code - prefix;
                if alpha_idx >= alphabet.len() {
                    continue;
                }
                let ch = alphabet[alpha_idx];
                let cur = path[cur_len];
                let mut e = bnodes[cur as usize].first_edge;
                let mut found = NO_NODE;
                while e != NO_EDGE {
                    let edge = &bedges[e as usize];
                    if edge.ch == ch {
                        found = edge.target;
                        break;
                    }
                    e = edge.next;
                }
                let next = if found != NO_NODE {
                    found
                } else {
                    let target = bnodes.len() as u32;
                    bnodes.push(BuildNode { first_edge: NO_EDGE, edge_count: 0, is_word: false });
                    let edge_idx = bedges.len() as u32;
                    bedges.push(BuildEdge { ch, target, next: bnodes[cur as usize].first_edge });
                    bnodes[cur as usize].first_edge = edge_idx;
                    bnodes[cur as usize].edge_count += 1;
                    target
                };
                cur_len += 1;
                if cur_len < path.len() {
                    path[cur_len] = next;
                } else {
                    path.push(next);
                }
            }
        }
        if started {
            bnodes[path[cur_len] as usize].is_word = true;
        }

        // Flatten into CSR with edges sorted ascending by UTF-16 code unit.
        let total_edges = bedges.len();
        let mut nodes = Vec::with_capacity(bnodes.len());
        let mut edge_chars = vec![0u16; total_edges];
        let mut edge_targets = vec![0u32; total_edges];
        let mut cursor = 0u32;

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
            nodes.push(Node { edge_start: cursor, edge_len: bn.edge_count, is_word: u8::from(bn.is_word) });
            cursor += len as u32;
        }

        Self { nodes, edge_chars, edge_targets, longest }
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

    /// Computes relative UTF-16 break offsets inside `text` (`0 < off < text.len()`),
    /// matching `listBoundaries` in `packages/postext/src/measure/wordLists/segment.ts`.
    pub fn segment(&self, text: &[u16], ws: &mut WorkBuf, breaks: &mut Vec<u32>) -> usize {
        breaks.clear();
        let n = text.len();
        if n <= 1 {
            return 0;
        }

        let len1 = n + 1;
        ws.valid.resize(len1, 0);
        ws.word_unk.resize(len1, INF);
        ws.word_brk.resize(len1, INF);
        ws.word_end.resize(len1, 0);
        ws.loose_unk.resize(len1, INF);
        ws.loose_brk.resize(len1, INF);
        ws.loose_end.resize(len1, 0);

        for k in 0..=n {
            ws.valid[k] = u8::from(boundary_at(text, k));
        }
        ws.word_unk[n] = INF;
        ws.word_brk[n] = INF;
        ws.loose_unk[n] = INF;
        ws.loose_brk[n] = INF;

        for k in (0..n).rev() {
            if ws.valid[k] == 0 {
                ws.word_unk[k] = INF;
                ws.word_brk[k] = INF;
                ws.loose_unk[k] = INF;
                ws.loose_brk[k] = INF;
                continue;
            }

            // Walk the forward trie from `k` in ascending length order. Using
            // `<=` on cost tie-breaks toward the longest word, matching TS's
            // descending `len = max..=1` loop with strict `<`.
            let mut best_u = INF;
            let mut best_b = INF;
            let mut best_end = 0u32;
            let max_len = self.longest.min(n - k);
            let mut node_idx = 0u32;
            for len in 1..=max_len {
                node_idx = self.step(node_idx, text[k + len - 1]);
                if node_idx == NO_NODE {
                    break;
                }
                if self.nodes[node_idx as usize].is_word == 0 {
                    continue;
                }
                let mut end = k + len;
                if ws.valid[end] == 0 {
                    if !is_repeat(text[end]) {
                        continue;
                    }
                    end += 1;
                    while end < n && ws.valid[end] == 0 {
                        end += 1;
                    }
                }
                let (cu, cb) = after(ws, end, n, false);
                if cu < best_u || (cu == best_u && cb <= best_b) {
                    best_u = cu;
                    best_b = cb;
                    best_end = end as u32;
                }
            }
            ws.word_unk[k] = best_u;
            ws.word_brk[k] = best_b;
            ws.word_end[k] = best_end;

            // Loose letter(s) not covered by any word: advance to next valid boundary.
            let mut end = k + 1;
            while end < n && ws.valid[end] == 0 {
                end += 1;
            }
            let (au, ab) = after(ws, end, n, true);
            ws.loose_unk[k] = au + (end - k) as u32;
            ws.loose_brk[k] = ab;
            ws.loose_end[k] = end as u32;
        }

        let mut k = 0usize;
        let mut in_loose = less((ws.loose_unk[0], ws.loose_brk[0]), (ws.word_unk[0], ws.word_brk[0]));
        while k < n {
            let end = if in_loose { ws.loose_end[k] } else { ws.word_end[k] } as usize;
            if end >= n {
                break;
            }
            let l_cost = (ws.loose_unk[end], ws.loose_brk[end].saturating_add(u32::from(!in_loose)));
            let w_cost = (ws.word_unk[end], ws.word_brk[end].saturating_add(1));
            let next_loose = less(l_cost, w_cost);
            if !(in_loose && next_loose) {
                breaks.push(end as u32);
            }
            in_loose = next_loose;
            k = end;
        }

        breaks.len()
    }

    /// Number of trie nodes (for tests and diagnostics).
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_words(words: &[&str]) -> (Vec<u16>, usize, Vec<u8>, usize) {
        let mut alpha: Vec<u16> = Vec::new();
        let mut longest = 0usize;
        let mut sorted: Vec<Vec<u16>> = words
            .iter()
            .map(|w| {
                let u: Vec<u16> = w.encode_utf16().collect();
                longest = longest.max(u.len());
                for &c in &u {
                    if !alpha.contains(&c) {
                        alpha.push(c);
                    }
                }
                u
            })
            .collect();
        alpha.sort_unstable();
        sorted.sort();
        sorted.dedup();
        let prefix = longest + 1;
        let mut code_chars = Vec::new();
        for c in 0x21u8..=0x7eu8 {
            if c != 0x27 && c != 0x5c {
                code_chars.push(c);
            }
        }
        let mut raw = Vec::new();
        let mut prev: Vec<u16> = Vec::new();
        for w in sorted {
            let mut shared = 0;
            while shared < prev.len() && shared < w.len() && prev[shared] == w[shared] {
                shared += 1;
            }
            raw.push(code_chars[shared]);
            for &ch in &w[shared..] {
                let idx = alpha.binary_search(&ch).unwrap();
                raw.push(code_chars[prefix + idx]);
            }
            prev = w;
        }
        (alpha, prefix, raw, longest)
    }

    fn seg(dict: &WordSegDict, s: &str) -> Vec<u32> {
        let units: Vec<u16> = s.encode_utf16().collect();
        let mut ws = WorkBuf::default();
        let mut out = Vec::new();
        dict.segment(&units, &mut ws, &mut out);
        out
    }

    #[test]
    fn unpacks_front_coded_list() {
        let alpha: Vec<u16> = "abc".encode_utf16().collect();
        let dict = WordSegDict::from_packed(&alpha, 2, b"!#$\"%", 2);
        assert_eq!(seg(&dict, "abac"), vec![2]);
    }

    #[test]
    fn groups_loose_unknown_letters() {
        let (alpha, prefix, raw, longest) = pack_words(&["กา"]);
        let dict = WordSegDict::from_packed(&alpha, prefix, &raw, longest);
        assert_eq!(seg(&dict, "กาขขกา"), vec![2, 4]);
    }

    #[test]
    fn attaches_repetition_mark_to_preceding_word() {
        let (alpha, prefix, raw, longest) = pack_words(&["ทุก", "คน"]);
        let dict = WordSegDict::from_packed(&alpha, prefix, &raw, longest);
        // "ทุกๆคน" -> ["ทุกๆ", "คน"] => break at 4
        assert_eq!(seg(&dict, "ทุกๆคน"), vec![4]);
    }

    #[test]
    fn prefers_longest_first_word_on_tie() {
        // Both "abc"+"de" and "ab"+"cde" have 0 unknown, 1 break; longest-first picks "abc"+"de".
        let (alpha, prefix, raw, longest) = pack_words(&["ab", "abc", "cde", "de"]);
        let dict = WordSegDict::from_packed(&alpha, prefix, &raw, longest);
        assert_eq!(seg(&dict, "abcde"), vec![3]);
    }

    #[test]
    fn respects_leading_vowel_and_coeng() {
        let (alpha, prefix, raw, longest) = pack_words(&["เ", "กิด", "เกิด", "มา"]);
        let dict = WordSegDict::from_packed(&alpha, prefix, &raw, longest);
        // Leading vowel เ clings to the following consonant, so never breaks after เ.
        assert_eq!(seg(&dict, "เกิดมา"), vec![4]);
    }
}
