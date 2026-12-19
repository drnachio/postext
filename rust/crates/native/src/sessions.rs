//! Use the same offset-based ABI in the addon's JavaScript-owned heap.
//! One transient slot per handle. The document and snapshot never enter it.
use crate::{
    NativeEngine,
    heap::{LinearHeap, LinearSlot},
};
use postext_session::{Host, INVALID, MAX_INPUT, VERSION, next_id};
use std::collections::BTreeMap;

pub(crate) type Channels = BTreeMap<u32, Channel>;

#[derive(Default)]
pub(crate) struct Channel {
    host: Host,
    slot: LinearSlot,
    prepared: bool,
    returned: bool,
}

impl Channel {
    fn reserve(&mut self, heap: &mut LinearHeap, len: u32) -> bool {
        if self.slot.offset == 0 || len > self.slot.cap {
            self.slot.release(heap);
            let Some(cap) = len.max(64).checked_next_power_of_two() else { return false };
            let Some(offset) = heap.try_alloc(cap) else { return false };
            self.slot = LinearSlot { offset, cap, len };
        }
        self.slot.len = len;
        true
    }
}
impl NativeEngine {
    pub fn px_version(&self) -> u32 {
        VERSION
    }
    pub fn px_new(&mut self) -> u32 {
        let id = next_id();
        if id != 0 {
            self.sessions.insert(id, Channel::default());
        }
        id
    }
    pub fn px_close(&mut self, id: u32) -> u32 {
        let Some(mut channel) = self.sessions.remove(&id) else { return 0 };
        channel.slot.release(&mut self.heap);
        1
    }
    pub fn px_prepare(&mut self, id: u32, len: u32) -> u32 {
        let Some(port) = self.sessions.get_mut(&id) else { return 0 };
        port.returned = false;
        port.prepared = false;
        if !(1..=MAX_INPUT).contains(&(len as usize)) || !port.reserve(&mut self.heap, len) {
            return 0;
        }
        port.prepared = true;
        port.slot.offset
    }
    pub fn px_call(&mut self, id: u32, header: u32) -> u32 {
        let Some(port) = self.sessions.get_mut(&id) else { return INVALID };
        port.returned = false;
        if !std::mem::take(&mut port.prepared) {
            return INVALID;
        }
        let data = self.heap.slice_u8(port.slot.offset, port.slot.len as usize);
        let reply = port.host.call(data, header as usize);
        if port.slot.cap > 1024 * 1024 && reply.bytes.len() < 1024 * 1024 {
            port.slot.release(&mut self.heap)
        }
        if !port.reserve(&mut self.heap, reply.bytes.len() as u32) {
            return INVALID;
        }
        self.heap.write_at(port.slot.offset, &reply.bytes);
        port.returned = true;
        reply.status
    }
    pub fn px_len(&self, id: u32) -> u32 {
        self.sessions.get(&id).filter(|p| p.returned).map_or(0, |p| p.slot.len)
    }
    pub fn px_data(&self, id: u32) -> u32 {
        self.sessions.get(&id).filter(|p| p.returned).map_or(0, |p| p.slot.offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replies_and_staging_do_not_alias_other_sessions() {
        let mut engine = NativeEngine::new_vec();
        let a = engine.px_new();
        let b = engine.px_new();
        let header = br#"{"op":"capabilities"}"#;
        let slot = engine.px_prepare(a, header.len() as u32);
        engine.heap.write_at(slot, header);
        assert_ne!(engine.px_prepare(b, 3), slot);
        assert_eq!(engine.px_call(a, header.len() as u32), 0);
        let reply = engine.heap.slice_u8(engine.px_data(a), engine.px_len(a) as usize);
        assert!(std::str::from_utf8(reply).unwrap().contains("\"version\":1"));
        assert_eq!(engine.px_call(a, 0), INVALID);
        assert_eq!(engine.px_prepare(b, u32::MAX), 0);
        assert_eq!(engine.px_call(b, 1), INVALID);
        assert_eq!(engine.px_close(a), 1);
        assert_eq!(engine.px_close(a), 0);
        assert_eq!(engine.px_prepare(a, 20), 0);
        assert_eq!(engine.px_close(b), 1);
    }
}
