//! Allocation observers are confined to benchmark executables. Observers
//! must never allocate or panic, including on an unsuccessful request.
use std::alloc::{GlobalAlloc, Layout, System};

pub trait Meter {
    fn allocated(old: usize, new: usize);
}
pub struct Measured<M>(pub M);

// SAFETY: All methods preserve the caller's pointer, allocation layout
// and zeroing requirements. Only successful size changes are recorded.
// Implementations use atomics only and never inspect the block contents.
unsafe impl<M: Meter> GlobalAlloc for Measured<M> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: Pass the validated layout through unchanged.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            M::allocated(0, layout.size())
        }
        ptr
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: Preserve both the layout and the zero-fill contract.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            M::allocated(0, layout.size())
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: Every pointer originates from System with this layout.
        unsafe { System.dealloc(ptr, layout) }
        M::allocated(layout.size(), 0);
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: Keep the original allocator and all request parameters.
        let result = unsafe { System.realloc(ptr, layout, size) };
        if !result.is_null() {
            M::allocated(layout.size(), size)
        }
        result
    }
}
