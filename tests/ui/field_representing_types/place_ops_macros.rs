//@ run-pass
#![expect(incomplete_features)]
#![feature(field_projections)]

use std::cell::Cell;
use std::fmt::Debug;
use std::ops::place::{borrow_place, method_call_place, read_place, write_place};
use std::ptr::NonNull;

struct Point {
    x: i32,
    y: i32,
}

trait Outer {
    type Inner;
}
trait PtrAlias {
    type Ptr;
}
struct Alias;
impl Outer for Alias {
    type Inner = Alias;
}
impl PtrAlias for Alias {
    type Ptr = *const i32;
}

static STATIC_POINT: Point = Point { x: 7, y: 8 };
static mut STATIC_MUT_VAL: i32 = 10;

macro_rules! fwd_write {
    ($p:expr, $v:expr) => {
        write_place!($p = $v)
    };
}
macro_rules! fwd_assign {
    ($e:expr) => {
        write_place!($e)
    };
}
macro_rules! fwd_borrow {
    ($t:ty, $p:expr) => {
        borrow_place!(@<$t> $p)
    };
}

#[deny(unused_parens, unused_braces)]
fn test_hygiene_and_lints() {
    #[allow(dead_code, non_camel_case_types)]
    mod core {}
    #[allow(dead_code, non_camel_case_types)]
    mod std {}
    #[allow(dead_code)]
    struct ReadPlace;
    #[allow(dead_code)]
    struct WritePlace;
    #[allow(dead_code)]
    struct BorrowPlace;
    #[allow(unused_macros)]
    macro_rules! raw_handle {
        ($($tt:tt)*) => {
            compile_error!("shadowed raw_handle should not be called")
        };
    }

    let mut x = 1;
    unsafe {
        write_place!(x = 2);
        assert_eq!(read_place!(x), 2);
        let r: &i32 = borrow_place!(@x);
        assert_eq!(*r, 2);
        // Exercise the recursive `@<<` arm hygienically under shadowed `core`.
        let p = borrow_place!(@<<Alias as PtrAlias>::Ptr> x);
        assert_eq!(*p, 2);
        assert_eq!(method_call_place!(x.abs()), 2);
    }
}

fn main() {
    test_hygiene_and_lints();

    let mut pt = Point { x: 10, y: 20 };
    let mut tup = (100, 200);
    let mut raw_target = 60;
    let raw_ptr: *mut i32 = &raw mut raw_target;

    unsafe {
        // Basic read/write across locals, fields, tuples, statics, refs, raw ptrs, and macros.
        assert_eq!(read_place!(pt.x), 10);
        assert_eq!(read_place!(tup.1), 200);
        assert_eq!(read_place!(STATIC_POINT.x), 7);
        assert_eq!(read_place!(*raw_ptr), 60);

        write_place!(pt.y = 30);
        write_place!(STATIC_MUT_VAL = 25);
        write_place!(*raw_ptr = 66);
        fwd_write!(tup.0, 123);
        fwd_assign!(pt.x = 15);
        assert_eq!(
            (pt.x, pt.y, tup.0, read_place!(STATIC_MUT_VAL), raw_target),
            (15, 30, 123, 25, 66),
        );

        // Evaluation order in `write_place!`: place handle is evaluated before value.
        let (mut a, mut b) = (1, 2);
        let mut cursor: *mut i32 = &raw mut a;
        write_place!(*cursor = {
            cursor = &raw mut b;
            99
        });
        assert_eq!((a, b, cursor), (99, 2, &raw mut b));

        // `BorrowPlace` targets for `LocalHandle`, inferred/partial types, and nested `<<`/`>>`.
        let r_inf: &i32 = borrow_place!(@pt.x);
        let r_und: &i32 = borrow_place!(@<_> pt.y);
        let r_fwd = fwd_borrow!(&i32, pt.x);
        let r_const = borrow_place!(@<*const i32> pt.y);
        assert_eq!((*r_inf, *r_und, *r_fwd, *r_const), (15, 30, 15, 30));

        *borrow_place!(@<&mut i32> pt.x) = 111;
        *borrow_place!(@<*mut i32> pt.y) = 222;
        let mut nn = borrow_place!(@<NonNull<i32>> pt.x);
        let nnn = borrow_place!(@<NonNull<NonNull<i32>>> nn);
        let q1 = borrow_place!(@<<Alias as PtrAlias>::Ptr> pt.y);
        let q2 = borrow_place!(@<<<Alias as Outer>::Inner as PtrAlias>::Ptr> pt.x);
        assert_eq!((*nn.as_ref(), *nnn.as_ref().as_ref(), *q1, *q2), (111, 111, 222, 111));

        // `RefHandle` and `MutHandle` read/write/borrow impls.
        let shared = &pt;
        assert_eq!(read_place!(shared.x), 111);
        assert_eq!(*borrow_place!(@<&_> shared.x), 111);
        assert_eq!(*borrow_place!(@<*const i32> (*shared).y), 222);

        let pt_mut = &mut pt;
        write_place!(pt_mut.x = 333);
        assert_eq!(read_place!(pt_mut.x), 333);
        *borrow_place!(@<&mut _> pt_mut.y) = 444;
        assert_eq!(*borrow_place!(@<&i32> pt_mut.y), 444);
        assert_eq!(*borrow_place!(@<*const i32> pt_mut.y), 444);
        assert_eq!(*borrow_place!(@<*mut i32> pt_mut.y), 444);
        assert_eq!(*borrow_place!(@<NonNull<i32>> (*pt_mut).y).as_ref(), 444);

        // Non-dropping `write_place!` overwrite and unwind-safe `!Copy` read/write.
        struct DropCount<'a>(&'a Cell<usize>);
        impl Drop for DropCount<'_> {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }
        let drops = Cell::new(0);
        {
            let mut slot = DropCount(&drops);
            write_place!(slot = DropCount(&drops));
            assert_eq!(drops.get(), 0);
        }
        assert_eq!(drops.get(), 1);

        let (next_local, next_mut) = (String::from("world"), String::from("done"));
        let mut s = String::from("hello");
        let moved_local = read_place!(s);
        write_place!(s = next_local);
        let s_ref = &mut s;
        let moved_mut = read_place!(*s_ref);
        write_place!(*s_ref = next_mut);
        assert_eq!(
            (moved_local.as_str(), moved_mut.as_str(), s.as_str()),
            ("hello", "world", "done"),
        );

        // Unsized targets (`[T]` and `dyn Debug`).
        let mut arr = [4, 5, 6];
        let mut_slice: &mut [i32] = &mut arr;
        borrow_place!(@<&mut [i32]> *mut_slice)[1] = 50;
        let slice: &[i32] = &arr;
        assert_eq!(borrow_place!(@<&[i32]> *slice), &[4, 50, 6]);
        let dbg_ref: &(dyn Debug + Sync) = &pt.x;
        assert_eq!(format!("{:?}", borrow_place!(@<&(dyn Debug + Sync)> *dbg_ref)), "333");

        // `method_call_place!` (currently identity placeholder for place-based method resolution).
        method_call_place!(s.push_str("!"));
        assert_eq!(method_call_place!(s.as_str().len()), 5);
        assert_eq!(method_call_place!(pt.x.checked_add(7)), Some(340));
    }
}
