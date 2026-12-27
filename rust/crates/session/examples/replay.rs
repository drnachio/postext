//! Answer the requests of rust/migration/session-diff.mjs in Rust alone.
//! Input: the number of payloads, each with its length, then the requests.
//! A request has the length of its command, the number of its payload from
//! one, or zero, and the command. An empty command starts another session.
//! Output: the status, length and bytes of each reply. Numbers are u32 LE.
use postext_session::Host;
use std::io::{self, Read, Write};

fn word(input: &mut &[u8]) -> usize {
    let (head, rest) = input.split_first_chunk().unwrap();
    *input = rest;
    u32::from_le_bytes(*head) as usize
}
fn take<'a>(input: &mut &'a [u8], len: usize) -> &'a [u8] {
    input.split_off(..len).unwrap()
}

fn main() -> io::Result<()> {
    let mut all = vec![];
    io::stdin().lock().read_to_end(&mut all)?;
    let mut input = all.as_slice();
    let payloads: Vec<&[u8]> = (0..word(&mut input))
        .map(|_| {
            let len = word(&mut input);
            take(&mut input, len)
        })
        .collect();
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut host = Host::default();
    while !input.is_empty() {
        let (header, payload) = (word(&mut input), word(&mut input));
        if header == 0 {
            host = Host::default();
            continue;
        }
        let mut message = take(&mut input, header).to_vec();
        if payload > 0 {
            message.extend_from_slice(payloads[payload - 1]);
        }
        let reply = host.call(&message, header);
        out.write_all(&reply.status.to_le_bytes())?;
        out.write_all(&(reply.bytes.len() as u32).to_le_bytes())?;
        out.write_all(&reply.bytes)?;
    }
    out.flush()
}
