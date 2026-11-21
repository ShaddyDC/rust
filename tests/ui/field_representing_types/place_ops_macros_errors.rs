#![no_std]
#![crate_type = "lib"]
#![expect(incomplete_features)]
#![feature(field_projections)]

use core::ops::place::{borrow_place, method_call_place, read_place, write_place};
use core::ptr::NonNull;

pub struct NonCopy(i32);

pub struct Point {
    pub x: i32,
    pub nc: NonCopy,
}

fn dummy_ptr<T: ?Sized>() -> *mut i32 {
    core::ptr::null_mut()
}

// Verify macros resolve cleanly under `#![no_std]`.
pub unsafe fn no_std_ok(p: &mut Point) -> i32 {
    unsafe {
        write_place!(p.x = 42);
        let r: &i32 = borrow_place!(@p.x);
        *borrow_place!(@<&mut i32> p.x) = *r + 1;
        method_call_place!(read_place!(p.x).abs())
    }
}

pub fn infer_borrow(pt: &Point) {
    unsafe {
        let _ = borrow_place!(@pt.x);
        //~^ ERROR: type annotations needed
    }
}

pub fn trait_and_place_errors(shared: &Point, slice: &[i32]) {
    unsafe {
        write_place!(shared.x = 30);
        //~^ ERROR: the trait bound `RefHandle<'_, i32>: WritePlace` is not satisfied
        let _ = borrow_place!(@<&mut i32> shared.x);
        //~^ ERROR: the trait bound `RefHandle<'_, i32>: BorrowPlace<&mut i32>` is not satisfied
        let _ = borrow_place!(@<*mut i32> shared.x);
        //~^ ERROR: the trait bound `RefHandle<'_, i32>: BorrowPlace<*mut i32>` is not satisfied
        let _ = borrow_place!(@<NonNull<i32>> shared.x);
        //~^ ERROR: the trait bound `RefHandle<'_, i32>: BorrowPlace<NonNull<i32>>` is not satisfied
        let _ = read_place!(shared.nc);
        //~^ ERROR: the trait bound `NonCopy: Copy` is not satisfied
        let _ = read_place!(*slice);
        //~^ ERROR: the trait bound `[i32]: Copy` is not satisfied
        //~| ERROR: the size for values of type `[i32]` cannot be known at compilation time

        // Temporaries are rejected as non-places.
        let _: i32 = read_place!(42);
        //~^ ERROR: cannot take address of a temporary
        write_place!(42 = 1);
        //~^ ERROR: cannot take address of a temporary
        let _ = borrow_place!(@<&i32> 42);
        //~^ ERROR: cannot take address of a temporary

        // Exercises `=` inside `<...>` in the LHS. `*f()` is a valid place expression, but
        // `raw_handle!` lowering currently only supports path roots.
        // FIXME(#145383): update once `raw_handle!` supports temporary/call roots.
        write_place!(*dummy_ptr::<dyn Iterator<Item = i32>>() = 1);
        //~^ ERROR: cannot take address of a temporary

        // Grammar ambiguity: `@<Point>::BAR` matches the `@<$ty:ty> $place:expr` arm as type
        // `Point` and place `::BAR` rather than a qualified path expression `<Point>::BAR`.
        let _: &i32 = borrow_place!(@<Point>::BAR);
        //~^ ERROR: cannot find value `BAR` in the crate root
        //~| ERROR: mismatched types
    }
}

pub fn requires_unsafe(mut val: i32, mut pt: Point) {
    let _ = read_place!(val);
    //~^ ERROR: call to unsafe function `read_place`
    write_place!(val = 20);
    //~^ ERROR: call to unsafe function `write_place`
    let _ = borrow_place!(@<&i32> val);
    //~^ ERROR: call to unsafe function `borrow_place`
    let _ = read_place!(pt.x);
    //~^ ERROR: call to unsafe function `read_place`
    //~| ERROR: call to unsafe function `project_place`
}

// Note: `mut p` avoids `thir/cx/place.rs`'s `PtrToPtr` cast for immutable bindings (#145383),
// which currently erases `'a` on `&raw const p as *mut _`.
pub fn extend_ref<'a>(mut p: &'a Point) -> &'static i32 {
    unsafe { borrow_place!(@<&'static i32> p.x) }
    //~^ ERROR: borrowed data escapes outside of function
}

pub fn extend_mut<'a>(mut p: &'a mut Point) -> &'static mut i32 {
    unsafe { borrow_place!(@<&'static mut i32> p.x) }
    //~^ ERROR: borrowed data escapes outside of function
}

// Known bug (#145383): immutable-binding variants currently compile without E0521 because
// `thir/cx/place.rs` emits `*const _ as *mut _` (`CastKind::PtrToPtr`), erasing `'a`.
// FIXME(#145383): expect E0521 here once that cast is removed.
pub fn extend_ref_immut<'a>(p: &'a Point) -> &'static i32 {
    unsafe { borrow_place!(@<&'static i32> p.x) }
}

pub fn extend_mut_immut<'a>(p: &'a mut Point) -> &'static mut i32 {
    unsafe { borrow_place!(@<&'static mut i32> p.x) }
}
