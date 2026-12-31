//! Distance-one matches do not need a hash table or a sliding window.
//! Keep the same choice of stored, fixed and dynamic blocks as ordinary
//! DEFLATE, with at most one token per source byte.

use super::{
    BitWriter, MAX_BLOCK_TOKENS, MAX_MATCH, MIN_MATCH, Workspace, flush_block, length_code, tok_lit, tok_match,
};

pub(crate) fn append_runs(input: &[u8], _: u8, buffers: &mut Workspace, out: &mut Vec<u8>) {
    if input.is_empty() {
        out.extend_from_slice(&[0x03, 0x00]);
        return;
    }
    let mut writer = BitWriter::new(out);
    let tokens = &mut buffers.tokens;
    tokens.clear();
    tokens.reserve(MAX_BLOCK_TOKENS.min(input.len()));
    let mut blocks = input.chunks(MAX_BLOCK_TOKENS);
    while let Some(block) = blocks.next() {
        let mut literals = [0; 286];
        let mut distances = [0; 30];
        for run in block.chunk_by(|a, b| a == b) {
            // The first literal supplies the byte for the distance-one
            // copy. A match can then extend beyond its own source.
            let byte = run[0];
            tokens.push(tok_lit(byte));
            literals[usize::from(byte)] += 1;
            let mut left = run.len() - 1;
            while left >= MIN_MATCH {
                let n = left.min(MAX_MATCH);
                tokens.push(tok_match(n, 1));
                literals[length_code(n).0] += 1;
                distances[0] += 1;
                left -= n;
            }
            for _ in 0..left {
                tokens.push(tok_lit(byte));
                literals[usize::from(byte)] += 1;
            }
        }
        flush_block(&mut writer, block, tokens, &mut literals, &distances, blocks.len() == 0);
        tokens.clear();
    }
    writer.finish();
}

#[cfg(test)]
mod tests {
    use crate::{ZlibEncoder, unzlib, zlib};

    #[test]
    fn run_lengths_cross_match_and_block_boundaries() {
        let mut enc = ZlibEncoder::default();
        for n in [0, 1, 2, 3, 4, 257, 258, 259, 260, 261, 262, 32767, 32768, 32769, 65536, 65537] {
            let input = vec![47; n];
            let encoded = enc.compress_runs(&input);
            assert_eq!(unzlib(encoded, n).unwrap(), input);
            if n > 1024 {
                assert!(encoded.len() < n / 10);
            }
            // Reusing the ordinary encoder must never see a previous block.
            assert_eq!(enc.compress(&input, 6), zlib(&input, 6));
        }
    }

    #[test]
    fn a_run_stream_is_independent_of_previous_inputs() {
        let mut enc = ZlibEncoder::default();
        let data: Vec<_> = (0..100_000u32).map(|i| (i.wrapping_mul(2654435761) >> 19) as u8).collect();
        let mut sample = data.clone();
        sample[30000..45555].fill(0);
        for input in [&sample, &data, &sample] {
            enc.compress(&data, 3);
            let bytes = enc.compress_runs(input);
            assert_eq!(bytes, ZlibEncoder::default().compress_runs(input));
            assert_eq!(unzlib(bytes, input.len()).unwrap(), *input);
            assert!(unzlib(bytes, input.len() - 1).is_err());
        }
    }
}
