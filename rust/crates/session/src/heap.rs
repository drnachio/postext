//! The heap of the WebAssembly module, over the allocator of the standard
//! library. That one asks the host for each new piece as it is needed, and
//! the host takes far longer to grow a memory than to give the piece: a long
//! book spent most of its time there. This one grows it by a part of its
//! size. It also keeps the small blocks that are freed in lists by size,
//! as a composition takes and frees millions of them.
#![allow(unsafe_code)]
use std::alloc::{GlobalAlloc, Layout, System};
use std::arch::wasm32::memory_size;
use std::cell::UnsafeCell;
use std::ptr::null_mut;

const PAGE: usize = 64 * 1024;
/// The room asked for at once, and the part of the memory it is.
const LEAST: usize = 8 << 20;
const MOST: usize = 256 << 20;
const PART: usize = 2;

/// The sizes of the small blocks are the multiples of a step.
const STEP: usize = 16;
const SMALL: usize = 512;
/// Small blocks are cut from pieces of this size.
const SLAB: usize = 32 * 1024;

struct Lists {
    /// The first free block of each size. Each one holds the address of the next.
    free: [*mut u8; SMALL / STEP + 1],
    /// What is left of the last piece.
    at: *mut u8,
    left: usize,
    /// Pages of the memory when it was last grown.
    pages: usize,
}

struct Heap(UnsafeCell<Lists>);

// SAFETY: the module is built without threads.
unsafe impl Sync for Heap {}

#[global_allocator]
static HEAP: Heap =
    Heap(UnsafeCell::new(Lists { free: [null_mut(); SMALL / STEP + 1], at: null_mut(), left: 0, pages: 0 }));

/// The list of the blocks of a layout, if it is small.
fn list(layout: Layout) -> Option<usize> {
    (layout.size() <= SMALL && layout.align() <= STEP).then(|| layout.size().div_ceil(STEP))
}

impl Lists {
    /// After the memory grew, take more of it and give it back: the
    /// allocator keeps what is freed for the next pieces.
    fn reserve(&mut self) {
        let pages = memory_size(0);
        if pages == self.pages {
            return;
        }
        let more = (pages * PAGE / PART).clamp(LEAST, MOST);
        if let Ok(room) = Layout::from_size_align(more, 16) {
            // SAFETY: the layout has a size, and the block is given back
            // with it. A memory that cannot grow gives nothing.
            unsafe {
                let block = System.alloc(room);
                if !block.is_null() {
                    System.dealloc(block, room);
                }
            }
        }
        self.pages = memory_size(0);
    }

    /// A small block that no list has.
    #[cold]
    fn cut(&mut self, size: usize) -> *mut u8 {
        if self.left < size {
            // SAFETY: the layout has a size, and its alignment is a power of two.
            let slab = unsafe { System.alloc(Layout::from_size_align_unchecked(SLAB, STEP)) };
            self.reserve();
            if slab.is_null() {
                return slab;
            }
            (self.at, self.left) = (slab, SLAB);
        }
        let block = self.at;
        self.left -= size;
        // SAFETY: the piece has this room left.
        self.at = unsafe { block.add(size) };
        block
    }
}

// SAFETY: a small block belongs to one list, the one of its layout, which is
// also that of the call that frees it. The others come from the allocator of
// the standard library, and go back to it with the layout of the caller. No
// call runs inside another one.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let lists = unsafe { &mut *self.0.get() };
        let Some(n) = list(layout) else {
            let block = unsafe { System.alloc(layout) };
            lists.reserve();
            return block;
        };
        let block = lists.free[n];
        if block.is_null() {
            return lists.cut(n * STEP);
        }
        lists.free[n] = unsafe { block.cast::<*mut u8>().read() };
        block
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if list(layout).is_some() {
            let block = unsafe { self.alloc(layout) };
            if !block.is_null() {
                unsafe { block.write_bytes(0, layout.size()) };
            }
            return block;
        }
        let block = unsafe { System.alloc_zeroed(layout) };
        unsafe { &mut *self.0.get() }.reserve();
        block
    }
    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller asks for a valid size of the same alignment.
        let new = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        match (list(layout), list(new)) {
            (None, None) => {
                let block = unsafe { System.realloc(block, layout, size) };
                unsafe { &mut *self.0.get() }.reserve();
                block
            }
            (old, now) if old == now => block,
            _ => {
                let to = unsafe { self.alloc(new) };
                if !to.is_null() {
                    unsafe { to.copy_from_nonoverlapping(block, layout.size().min(size)) };
                    unsafe { self.dealloc(block, layout) };
                }
                to
            }
        }
    }
    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        let Some(n) = list(layout) else { return unsafe { System.dealloc(block, layout) } };
        let lists = unsafe { &mut *self.0.get() };
        unsafe { block.cast::<*mut u8>().write(lists.free[n]) };
        lists.free[n] = block;
    }
}
