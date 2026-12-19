//! Contiguous 32-bit-addressed linear memory arena (`LinearHeap`) for
//! zero-copy N-API <-> JS `ArrayBuffer` interop (#2409).
//!
//! Every staging and output buffer used by the existing WASM-compatible
//! TypeScript bridges lives at a stable, 8-byte-aligned `u32` byte offset
//! inside one contiguous `ArrayBuffer` (just like `WebAssembly.Memory`).
//! When the arena grows, the entire `[0..old_len]` prefix is copied into a
//! larger `ArrayBuffer`, preserving all live offsets identically to
//! `WebAssembly.Memory.grow()`.

use std::ptr;

/// Initial arena size (16 MiB virtual; OS commits pages lazily on touch).
pub const INITIAL_HEAP_BYTES: usize = 16 * 1024 * 1024;
/// Guard header at offset 0..64 so valid offsets are always non-zero.
const GUARD_BYTES: u32 = 64;

/// Backing storage abstraction: owned `Vec<u8>` in Rust unit tests, or a
/// JS-owned `ArrayBuffer` managed via N-API when running inside Node/Bun.
pub trait BackingStore {
    fn as_mut_ptr(&mut self) -> *mut u8;
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn grow(&mut self, min_bytes: usize) -> bool;
}

/// Pure-Rust `Vec<u8>` backing store for `cargo test`.
pub struct VecBacking {
    buf: Vec<u8>,
}

impl VecBacking {
    pub fn new(initial: usize) -> Self {
        Self { buf: vec![0u8; initial.max(GUARD_BYTES as usize)] }
    }
}

impl BackingStore for VecBacking {
    #[inline]
    fn as_mut_ptr(&mut self) -> *mut u8 {
        self.buf.as_mut_ptr()
    }

    #[inline]
    fn len(&self) -> usize {
        self.buf.len()
    }

    fn grow(&mut self, min_bytes: usize) -> bool {
        let next = min_bytes.next_power_of_two().max(self.buf.len().saturating_mul(2));
        if next > (u32::MAX as usize - 64) {
            return false;
        }
        self.buf.resize(next, 0);
        true
    }
}

#[derive(Clone, Copy, Debug)]
struct FreeBlock {
    offset: u32,
    size: u32,
}

/// A reusable 8-byte-aligned buffer residing inside [`LinearHeap`].
#[derive(Clone, Copy, Debug, Default)]
pub struct LinearSlot {
    pub offset: u32,
    pub cap: u32,
    pub len: u32,
}

impl LinearSlot {
    pub const fn empty() -> Self {
        Self { offset: 0, cap: 0, len: 0 }
    }

    /// Ensures the slot can hold at least `byte_len` bytes, returning its
    /// stable `u32` byte offset inside `heap`. Zero-cost when already large enough.
    #[inline]
    pub fn ensure(&mut self, heap: &mut LinearHeap, byte_len: usize) -> u32 {
        let need = align8_usize(byte_len.max(8));
        if self.offset != 0 && (self.cap as usize) >= need {
            self.len = byte_len as u32;
            return self.offset;
        }
        let alloc_size = need.max(64).next_power_of_two() as u32;
        let new_off = heap.alloc(alloc_size);
        if self.offset != 0 {
            let old_off = self.offset;
            let old_cap = self.cap;
            heap.free(old_off, old_cap);
        }
        self.offset = new_off;
        self.cap = alloc_size;
        self.len = byte_len as u32;
        new_off
    }

    /// Ensures the slot can hold `byte_len` bytes while preserving the first
    /// `keep_bytes` existing bytes if reallocated.
    pub fn ensure_preserve(&mut self, heap: &mut LinearHeap, byte_len: usize, keep_bytes: usize) -> u32 {
        let need = align8_usize(byte_len.max(8));
        if self.offset != 0 && (self.cap as usize) >= need {
            self.len = byte_len as u32;
            return self.offset;
        }
        let alloc_size = need.max(64).next_power_of_two() as u32;
        let new_off = heap.alloc(alloc_size);
        if self.offset != 0 {
            let copy_len = keep_bytes.min(self.cap as usize).min(alloc_size as usize);
            if copy_len > 0 {
                let base = heap.base_ptr();
                // SAFETY: `self.offset` and `new_off` are disjoint live blocks within `heap`.
                unsafe {
                    ptr::copy_nonoverlapping(base.add(self.offset as usize), base.add(new_off as usize), copy_len);
                }
            }
            let old_off = self.offset;
            let old_cap = self.cap;
            heap.free(old_off, old_cap);
        }
        self.offset = new_off;
        self.cap = alloc_size;
        self.len = byte_len as u32;
        new_off
    }

    /// Copies a slice of `Copy` elements into this slot and returns its byte offset.
    pub fn write_slice<T: Copy>(&mut self, heap: &mut LinearHeap, src: &[T]) -> u32 {
        let byte_len = std::mem::size_of_val(src);
        let off = self.ensure(heap, byte_len);
        if byte_len > 0 {
            let dst = unsafe { heap.base_ptr().add(off as usize) };
            // SAFETY: `dst` is 8-byte aligned and has at least `byte_len` bytes.
            unsafe {
                ptr::copy_nonoverlapping(src.as_ptr() as *const u8, dst, byte_len);
            }
        }
        off
    }

    /// Releases the slot's backing region back to `heap`'s free list.
    pub fn release(&mut self, heap: &mut LinearHeap) {
        if self.offset != 0 {
            heap.free(self.offset, self.cap);
            self.offset = 0;
            self.cap = 0;
            self.len = 0;
        }
    }

    #[inline]
    pub fn elem_len<T>(&self) -> usize {
        (self.len as usize) / std::mem::size_of::<T>()
    }

    #[inline]
    pub fn as_slice<'a, T>(&self, heap: &'a LinearHeap) -> &'a [T] {
        let count = self.elem_len::<T>();
        if count == 0 || self.offset == 0 {
            return &[];
        }
        // SAFETY: `self.offset` is 8-byte aligned and `self.len <= self.cap` fits in `heap`.
        unsafe { std::slice::from_raw_parts(heap.base_ptr_const().add(self.offset as usize) as *const T, count) }
    }

    #[inline]
    pub fn as_mut_slice<'a, T>(&self, heap: &'a mut LinearHeap) -> &'a mut [T] {
        let count = self.elem_len::<T>();
        if count == 0 || self.offset == 0 {
            return &mut [];
        }
        // SAFETY: `self.offset` is 8-byte aligned and `self.len <= self.cap` fits in `heap`.
        unsafe { std::slice::from_raw_parts_mut(heap.base_ptr().add(self.offset as usize) as *mut T, count) }
    }
}

/// Coalescing free-list allocator over a contiguous `ArrayBuffer` (or `Vec<u8>`).
pub struct LinearHeap {
    store: Box<dyn BackingStore>,
    bump: u32,
    free_list: Vec<FreeBlock>,
}

impl LinearHeap {
    pub fn new(store: Box<dyn BackingStore>) -> Self {
        Self { store, bump: GUARD_BYTES, free_list: Vec::new() }
    }

    pub fn new_vec(initial: usize) -> Self {
        Self::new(Box::new(VecBacking::new(initial)))
    }

    #[inline]
    pub fn base_ptr(&mut self) -> *mut u8 {
        self.store.as_mut_ptr()
    }

    #[inline]
    pub fn base_ptr_const(&self) -> *const u8 {
        // SAFETY: reading the base pointer does not mutate backing contents.
        let p = &*self.store as *const dyn BackingStore as *mut dyn BackingStore;
        unsafe { (*p).as_mut_ptr() as *const u8 }
    }

    #[inline]
    pub fn total_bytes(&self) -> usize {
        self.store.len()
    }

    /// Allocates a permanent fixed-size 8-byte-aligned region that never moves.
    pub fn alloc_fixed(&mut self, byte_len: usize) -> u32 {
        let size = align8_usize(byte_len.max(8)) as u32;
        self.alloc(size)
    }

    /// Allocates an 8-byte-aligned block of `size` bytes.
    pub fn alloc(&mut self, size: u32) -> u32 {
        self.try_alloc(size).expect("postext-native: failed to allocate linear heap buffer")
    }

    /// Fallible path for length-delimited requests crossing the session ABI.
    pub(crate) fn try_alloc(&mut self, size: u32) -> Option<u32> {
        if size > u32::MAX - 7 {
            return None;
        }
        let size = align8_u32(size.max(8));
        // Best-fit search in free list (typically tiny, < 32 entries).
        let mut best_idx: Option<usize> = None;
        let mut best_size = u32::MAX;
        for (i, blk) in self.free_list.iter().enumerate() {
            if blk.size >= size && blk.size < best_size {
                best_size = blk.size;
                best_idx = Some(i);
                if blk.size == size {
                    break;
                }
            }
        }
        if let Some(idx) = best_idx {
            let blk = self.free_list[idx];
            if blk.size == size {
                self.free_list.remove(idx);
            } else {
                self.free_list[idx] = FreeBlock { offset: blk.offset + size, size: blk.size - size };
            }
            return Some(blk.offset);
        }
        let start = self.bump;
        let end = start.checked_add(size)?;
        if end as usize > self.store.len() && !self.store.grow(end as usize) {
            return None;
        }
        self.bump = end;
        Some(start)
    }

    /// Returns a block to the free list and coalesces adjacent free ranges.
    pub fn free(&mut self, offset: u32, size: u32) {
        if offset == 0 || size == 0 {
            return;
        }
        let size = align8_u32(size);
        let pos = self.free_list.partition_point(|b| b.offset < offset);
        self.free_list.insert(pos, FreeBlock { offset, size });
        // Coalesce with next.
        if pos + 1 < self.free_list.len() {
            let cur_end = self.free_list[pos].offset + self.free_list[pos].size;
            if cur_end == self.free_list[pos + 1].offset {
                self.free_list[pos].size += self.free_list[pos + 1].size;
                self.free_list.remove(pos + 1);
            }
        }
        // Coalesce with previous.
        if pos > 0 {
            let prev_end = self.free_list[pos - 1].offset + self.free_list[pos - 1].size;
            if prev_end == self.free_list[pos].offset {
                self.free_list[pos - 1].size += self.free_list[pos].size;
                self.free_list.remove(pos);
            }
        }
        // Reclaim trailing free block into bump pointer.
        if let Some(last) = self.free_list.last()
            && last.offset + last.size == self.bump
        {
            self.bump = last.offset;
            self.free_list.pop();
        }
    }

    /// Reads an immutable byte slice at `[offset..offset + len]`.
    #[inline]
    pub fn slice_u8(&self, offset: u32, len: usize) -> &[u8] {
        let start = offset as usize;
        let end = start.saturating_add(len).min(self.store.len());
        if start >= end {
            return &[];
        }
        // SAFETY: `[start..end]` is within `self.store.len()`.
        unsafe { std::slice::from_raw_parts(self.base_ptr_const().add(start), end - start) }
    }

    /// Reads a fixed-size `[T; N]` at `offset`.
    #[inline]
    pub fn read_array<T: Copy, const N: usize>(&self, offset: u32) -> [T; N] {
        let mut out = [unsafe { std::mem::zeroed::<T>() }; N];
        let byte_len = std::mem::size_of::<[T; N]>();
        let start = offset as usize;
        assert!(start + byte_len <= self.store.len());
        // SAFETY: `start..start+byte_len` is in bounds and `T: Copy`.
        unsafe {
            ptr::copy_nonoverlapping(self.base_ptr_const().add(start), out.as_mut_ptr() as *mut u8, byte_len);
        }
        out
    }

    /// Writes a slice of `T` into a fixed offset.
    #[inline]
    pub fn write_at<T: Copy>(&mut self, offset: u32, src: &[T]) {
        let byte_len = std::mem::size_of_val(src);
        let start = offset as usize;
        assert!(start + byte_len <= self.store.len());
        if byte_len > 0 {
            // SAFETY: `start..start+byte_len` is in bounds and `T: Copy`.
            unsafe {
                ptr::copy_nonoverlapping(src.as_ptr() as *const u8, self.base_ptr().add(start), byte_len);
            }
        }
    }
}

#[inline]
fn align8_usize(v: usize) -> usize {
    (v + 7) & !7
}

#[inline]
fn align8_u32(v: u32) -> u32 {
    (v + 7) & !7
}
