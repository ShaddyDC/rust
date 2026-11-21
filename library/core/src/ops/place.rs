#![expect(missing_docs, reason = "WIP")]

use crate::marker::PhantomData;
use crate::ptr::{NonNull, Pointee};

#[unstable(feature = "field_projections", issue = "145383")]
pub trait PlaceProxy {
    #[unstable(feature = "field_projections", issue = "145383")]
    type Target: ?Sized;
}

#[unstable(feature = "field_projections", issue = "145383")]
pub trait PlaceHandle: Sized {
    #[unstable(feature = "field_projections", issue = "145383")]
    type Target: ?Sized;
}

/// Read from a place.
///
/// # Safety
///
/// Implementors must ensure that [`read_place`](Self::read_place) reads a valid value of
/// `Self::Target` from the represented place whenever the method's caller preconditions hold.
#[unstable(feature = "field_projections", issue = "145383")]
pub unsafe trait ReadPlace: PlaceHandle {
    /// Read from the place.
    ///
    /// # Safety
    ///
    /// - `self` must refer to a readable, properly aligned, and initialized value of
    ///   `Self::Target` with valid read provenance.
    /// - There must be no conflicting concurrent writes to the place during the read.
    /// - If `Self::Target` is not [`Copy`], the caller must ensure ownership is not duplicated
    ///   (e.g., that the source place is not later read or dropped without being reinitialized).
    #[unstable(feature = "field_projections", issue = "145383")]
    unsafe fn read_place(self) -> Self::Target;
}

/// Write to a place without reading or dropping its previous contents.
///
/// # Safety
///
/// Implementors must ensure that [`write_place`](Self::write_place) writes `value` into the
/// represented place without reading or dropping any prior value whenever the method's caller
/// preconditions hold.
#[unstable(feature = "field_projections", issue = "145383")]
pub unsafe trait WritePlace: PlaceHandle {
    /// Write to the place without dropping the previous value.
    ///
    /// Like [`core::ptr::write`](crate::ptr::write), this overwrites the place directly without
    /// running [`Drop`] on any existing value. Callers writing to an already-initialized place
    /// containing a value with drop glue must drop it separately to avoid leaks.
    ///
    /// # Safety
    ///
    /// - `self` must refer to a writable, properly aligned place for `Self::Target` with valid
    ///   mutable provenance (for example, not an immutable local variable or read-only `static`).
    /// - There must be no conflicting concurrent accesses to the place during the write.
    #[unstable(feature = "field_projections", issue = "145383")]
    unsafe fn write_place(self, value: Self::Target);
}

/// Borrow a place as `Output`.
///
/// # Safety
///
/// Implementors must ensure that [`borrow_place`](Self::borrow_place) produces a valid `Output`
/// pointing to the represented place whenever the method's caller preconditions hold.
#[unstable(feature = "field_projections", issue = "145383")]
pub unsafe trait BorrowPlace<Output>: PlaceHandle {
    /// Borrow the place as `Output`.
    ///
    /// # Safety
    ///
    /// - `self` must satisfy all validity, alignment, provenance, non-nullness, aliasing, and
    ///   lifetime invariants required to construct and use `Output` (for example, shared or
    ///   exclusive aliasing rules for `&T` / `&mut T` across the returned lifetime, mutable
    ///   provenance for `&mut T`, and non-nullness for [`NonNull<T>`]).
    #[unstable(feature = "field_projections", issue = "145383")]
    unsafe fn borrow_place(self) -> Output;
}

#[unstable(feature = "field_projections", issue = "145383")]
#[lang = "deref_place"]
pub unsafe trait DerefPlace: PlaceHandle
where
    Self::Target: PlaceProxy,
{
    #[unstable(feature = "field_projections", issue = "145383")]
    #[lang = "deref_place_pointee_handle"]
    type PointeeHandle: PlaceHandle<Target = <Self::Target as PlaceProxy>::Target>;

    #[unstable(feature = "field_projections", issue = "145383")]
    #[lang = "deref_place_deref_place"]
    unsafe fn deref_place(self) -> Self::PointeeHandle;
}

#[unstable(feature = "field_projections", issue = "145383")]
#[lang = "project_place"]
pub unsafe trait ProjectPlace<S>: PlaceHandle
where
    S: Subplace<Source = Self::Target>,
{
    #[unstable(feature = "field_projections", issue = "145383")]
    #[lang = "project_place_projected"]
    type Projected: PlaceHandle<Target = S::Target>;

    #[unstable(feature = "field_projections", issue = "145383")]
    #[lang = "project_place_project_place"]
    unsafe fn project_place(self, subplace: S) -> Self::Projected;
}

#[unstable(feature = "field_projections", issue = "145383")]
pub unsafe trait Subplace: Sized {
    #[unstable(feature = "field_projections", issue = "145383")]
    type Source: ?Sized;
    #[unstable(feature = "field_projections", issue = "145383")]
    type Target: ?Sized;

    #[unstable(feature = "field_projections", issue = "145383")]
    fn offset(
        self,
        metadata: <Self::Source as Pointee>::Metadata,
    ) -> (usize, <Self::Target as Pointee>::Metadata);
}

use crate::field::Field;

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<F: Field> Subplace for F {
    type Source = F::Base;
    type Target = F::Type;

    fn offset(
        self,
        _metadata: <Self::Source as Pointee>::Metadata,
    ) -> (usize, <Self::Target as Pointee>::Metadata) {
        (F::OFFSET, ())
    }
}

/// Primitive handle referring to a local variable or memory location.
///
/// # Design Tradeoff & Intermediate Status
///
/// `LocalHandle` is an intermediate concrete handle introduced to enable developing,
/// testing, and validating place projections (`ProjectPlace`) and subplaces (`Subplace`)
/// prior to full compiler-native place support.
///
/// In the full Field Projections design:
/// - Place capabilities and lifetimes are statically partitioned into dedicated handle
///   types (e.g. `MutHandle<'a, T>` and `RefHandle<'a, T>`).
/// - Access permissions are checked by the borrow checker through terminal operation
///   traits (`BorrowPlace`, `WritePlace`, `ReadPlace`).
///
/// In this intermediate milestone:
/// - `LocalHandle<T>` acts as a unified concrete handle storing a `*mut T`.
/// - Shared versus exclusive access permissions are not separated into distinct types;
///   callers must uphold `unsafe` preconditions when obtaining or mutating through raw
///   pointers via [`as_mut_ptr`](Self::as_mut_ptr).
#[lang = "local_handle"]
#[unstable(feature = "field_projections", issue = "145383")]
pub struct LocalHandle<T: ?Sized> {
    ptr: *mut T,
}

/// Creates a raw place handle to a place expression.
#[unstable(feature = "field_projections", issue = "145383")]
#[allow_internal_unstable(internal_syntax)]
#[rustc_macro_transparency = "semiopaque"]
pub macro raw_handle($place:expr) {
    k#raw_handle($place)
}

/// Reads a value from a place expression.
///
/// Desugars `read_place!(place)` to `ReadPlace::read_place(raw_handle!(place))`.
/// Requires `unsafe`; see [`ReadPlace::read_place`] for safety preconditions.
///
/// The inner syntax matches the planned surface syntax so callers can migrate mechanically
/// by stripping the `read_place!(...)` wrapper once built-in place syntax lands.
#[unstable(feature = "field_projections", issue = "145383")]
#[rustc_macro_transparency = "semiopaque"]
#[diagnostic::opaque]
pub macro read_place($place:expr) {
    $crate::ops::place::ReadPlace::read_place($crate::ops::place::raw_handle!($place))
}

/// Writes a value to a place expression without dropping its previous contents.
///
/// Syntax: `write_place!(place = value)`.
///
/// Desugars to `WritePlace::write_place(raw_handle!(place), value)`. Semantics deliberately
/// differ from built-in assignment (`place = value`) in two ways: the place handle is evaluated
/// before `value`, and the previous value at `place` is not dropped. Requires `unsafe`; see
/// [`WritePlace::write_place`] for safety preconditions.
///
/// The `place = value` syntax (requiring a built-in macro because `=` is not in the follow set
/// of `:expr`) intentionally mirrors the planned surface syntax so callers can migrate
/// mechanically by stripping the `write_place!(...)` wrapper (e.g. via `sed`) without having to
/// locate a comma separator after an arbitrarily complex place expression.
#[unstable(feature = "field_projections", issue = "145383")]
#[rustc_builtin_macro]
#[rustc_macro_transparency = "semiopaque"]
pub macro write_place($($tt:tt)*) {
    /* compiler built-in */
}

/// Borrows a place expression as the specified (or inferred) reference or pointer type.
///
/// Syntax:
/// - `borrow_place!(@place)` — desugars to `BorrowPlace::<_>::borrow_place(raw_handle!(place))`.
/// - `borrow_place!(@<Type> place)` — desugars to
///   `BorrowPlace::<Type>::borrow_place(raw_handle!(place))`.
///
/// Requires `unsafe`; see [`BorrowPlace::borrow_place`] for safety preconditions.
///
/// The inner `@...` syntax matches the planned surface syntax so callers can migrate
/// mechanically by stripping the `borrow_place!(...)` wrapper once built-in place syntax lands.
#[unstable(feature = "field_projections", issue = "145383")]
#[rustc_macro_transparency = "semiopaque"]
#[diagnostic::opaque]
pub macro borrow_place {
    (@<$ty:ty> $place:expr) => {
        $crate::ops::place::BorrowPlace::<$ty>::borrow_place(
            $crate::ops::place::raw_handle!($place),
        )
    },
    // Split a leading `<<` (`TokenKind::Shl`) so qualified paths like `@<<T as Tr>::Assoc> x`
    // match the `@<$ty:ty>` arm above.
    (@<< $($rest:tt)+) => {
        $crate::ops::place::borrow_place!(@< < $($rest)+)
    },
    (@$place:expr) => {
        $crate::ops::place::BorrowPlace::<_>::borrow_place(
            $crate::ops::place::raw_handle!($place),
        )
    },
}

/// Calls a method on a place expression.
///
/// Currently implemented as an identity macro (`method_call_place!(expr)` expands to `expr`) as
/// a placeholder for future place-based method resolution.
///
/// The inner syntax matches the planned surface syntax so callers can migrate mechanically
/// by stripping the `method_call_place!(...)` wrapper once built-in place syntax lands.
#[unstable(feature = "field_projections", issue = "145383")]
#[rustc_macro_transparency = "semiopaque"]
#[diagnostic::opaque]
pub macro method_call_place($expr:expr) {
    $expr
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> Clone for LocalHandle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> Copy for LocalHandle<T> {}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> crate::fmt::Debug for LocalHandle<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
        f.debug_struct("LocalHandle").field("ptr", &self.ptr).finish()
    }
}

impl<T: ?Sized> LocalHandle<T> {
    /// Obtains a const raw pointer to the place.
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const fn as_ptr(&self) -> *const T {
        self.ptr
    }

    /// Obtains a mutable raw pointer to the place.
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const fn as_mut_ptr(&self) -> *mut T {
        self.ptr
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> PlaceHandle for LocalHandle<T> {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<T> ReadPlace for LocalHandle<T> {
    #[inline]
    unsafe fn read_place(self) -> Self::Target {
        // SAFETY: The caller guarantees `self.ptr` is valid for reads, properly aligned,
        // initialized, and that non-`Copy` ownership is not duplicated.
        unsafe { self.ptr.read() }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<T> WritePlace for LocalHandle<T> {
    #[inline]
    unsafe fn write_place(self, value: Self::Target) {
        // SAFETY: The caller guarantees `self.ptr` has writable provenance (not derived from
        // an immutable local or read-only `static`), is valid for writes, and is properly aligned.
        unsafe { self.ptr.write(value) }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T: ?Sized> BorrowPlace<&'a T> for LocalHandle<T> {
    #[inline]
    unsafe fn borrow_place(self) -> &'a T {
        // SAFETY: `LocalHandle` does not track lifetimes; the caller guarantees `self.ptr` is
        // non-null, aligned, valid for shared reads, initialized, and not mutably aliased for `'a`.
        unsafe { &*self.ptr.cast_const() }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T: ?Sized> BorrowPlace<&'a mut T> for LocalHandle<T> {
    #[inline]
    unsafe fn borrow_place(self) -> &'a mut T {
        // SAFETY: `LocalHandle` does not track lifetimes or mutability; the caller guarantees
        // `self.ptr` has writable provenance, is non-null, aligned, initialized, and unaliased
        // for `'a`.
        unsafe { &mut *self.ptr }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<T: ?Sized> BorrowPlace<*const T> for LocalHandle<T> {
    #[inline]
    unsafe fn borrow_place(self) -> *const T {
        self.ptr
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<T: ?Sized> BorrowPlace<*mut T> for LocalHandle<T> {
    #[inline]
    unsafe fn borrow_place(self) -> *mut T {
        self.ptr
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<T: ?Sized> BorrowPlace<NonNull<T>> for LocalHandle<T> {
    #[inline]
    unsafe fn borrow_place(self) -> NonNull<T> {
        // SAFETY: `LocalHandle` may hold a null pointer (e.g., via dereferencing a raw pointer);
        // the caller guarantees `self.ptr` is non-null.
        unsafe { NonNull::new_unchecked(self.ptr) }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<S> ProjectPlace<S> for LocalHandle<S::Source>
where
    S: Subplace,
    S::Source: Sized,
    S::Target: Sized,
{
    type Projected = LocalHandle<S::Target>;

    unsafe fn project_place(self, subplace: S) -> Self::Projected {
        let (offset, _) = subplace.offset(());
        // SAFETY: `subplace` guarantees that `offset` produces a valid byte offset
        // within the allocation of `self`.
        let new_ptr = unsafe { (self.ptr as *mut u8).add(offset) as *mut S::Target };
        LocalHandle { ptr: new_ptr }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> PlaceProxy for &T {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> PlaceProxy for &mut T {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> PlaceProxy for *const T {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> PlaceProxy for *mut T {
    type Target = T;
}

/// Handle referring to a place behind a shared reference.
#[unstable(feature = "field_projections", issue = "145383")]
pub struct RefHandle<'a, T: ?Sized> {
    ptr: NonNull<T>,
    _lt: PhantomData<&'a T>,
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> Clone for RefHandle<'a, T> {
    fn clone(&self) -> Self {
        *self
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> Copy for RefHandle<'a, T> {}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> crate::fmt::Debug for RefHandle<'a, T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
        f.debug_struct("RefHandle").field("ptr", &self.ptr).finish()
    }
}

impl<'a, T: ?Sized> RefHandle<'a, T> {
    /// Obtains a const raw pointer to the place.
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const fn as_ptr(&self) -> *const T {
        self.ptr.as_ptr()
    }

    /// Obtains a shared reference to the place.
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const unsafe fn as_ref(&self) -> &'a T {
        // SAFETY: Guaranteed by the caller to be a valid dereferenceable shared reference.
        unsafe { self.ptr.as_ref() }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> PlaceHandle for RefHandle<'a, T> {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T: Copy> ReadPlace for RefHandle<'a, T> {
    #[inline]
    unsafe fn read_place(self) -> Self::Target {
        // SAFETY: `T: Copy` prevents duplicating ownership; the caller guarantees `self.ptr` is
        // valid for reads, properly aligned, and initialized with no conflicting writes.
        unsafe { self.ptr.read() }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, 'b, T: ?Sized> BorrowPlace<&'b T> for RefHandle<'a, T>
where
    'a: 'b,
{
    #[inline]
    unsafe fn borrow_place(self) -> &'b T {
        // SAFETY: `'a: 'b` bounds the reference lifetime; the caller guarantees `self.ptr` is
        // aligned, valid for shared reads, initialized, and not mutably aliased for `'b`.
        unsafe { self.ptr.as_ref() }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T: ?Sized> BorrowPlace<*const T> for RefHandle<'a, T> {
    #[inline]
    unsafe fn borrow_place(self) -> *const T {
        self.ptr.as_ptr()
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, S> ProjectPlace<S> for RefHandle<'a, S::Source>
where
    S: Subplace,
    S::Source: Sized,
    S::Target: Sized + 'a,
{
    type Projected = RefHandle<'a, S::Target>;

    unsafe fn project_place(self, subplace: S) -> Self::Projected {
        let (offset, _) = subplace.offset(());
        // SAFETY: `subplace` guarantees that `offset` produces a valid byte offset
        // within the allocation of `self`, and references are non-null.
        unsafe {
            let new_ptr = (self.ptr.as_ptr() as *mut u8).add(offset) as *mut S::Target;
            RefHandle { ptr: NonNull::new_unchecked(new_ptr), _lt: PhantomData }
        }
    }
}

/// Handle referring to a place behind an exclusive reference.
#[unstable(feature = "field_projections", issue = "145383")]
pub struct MutHandle<'a, T: ?Sized> {
    ptr: NonNull<T>,
    _lt: PhantomData<&'a mut T>,
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> Clone for MutHandle<'a, T> {
    fn clone(&self) -> Self {
        *self
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> Copy for MutHandle<'a, T> {}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> crate::fmt::Debug for MutHandle<'a, T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
        f.debug_struct("MutHandle").field("ptr", &self.ptr).finish()
    }
}

impl<'a, T: ?Sized> MutHandle<'a, T> {
    /// Obtains a const raw pointer to the place.
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const fn as_ptr(&self) -> *const T {
        self.ptr.as_ptr()
    }

    /// Obtains a mutable raw pointer to the place.
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const fn as_mut_ptr(&self) -> *mut T {
        self.ptr.as_ptr()
    }

    /// Obtains a shared reference to the place.
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const unsafe fn as_ref(&self) -> &'a T {
        // SAFETY: Guaranteed by the caller to be a valid dereferenceable reference.
        unsafe { self.ptr.as_ref() }
    }

    /// Obtains an exclusive reference to the place.
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const unsafe fn as_mut(&mut self) -> &'a mut T {
        // SAFETY: Guaranteed by the caller to be a valid dereferenceable mutable reference.
        unsafe { self.ptr.as_mut() }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> PlaceHandle for MutHandle<'a, T> {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T> ReadPlace for MutHandle<'a, T> {
    #[inline]
    unsafe fn read_place(self) -> Self::Target {
        // SAFETY: The caller guarantees `self.ptr` is valid for reads, properly aligned,
        // initialized, and that non-`Copy` ownership is not duplicated.
        unsafe { self.ptr.read() }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T> WritePlace for MutHandle<'a, T> {
    #[inline]
    unsafe fn write_place(self, value: Self::Target) {
        // SAFETY: The caller guarantees `self.ptr` is valid for exclusive writes and properly
        // aligned, and handles dropping any prior value if required.
        unsafe { self.ptr.write(value) }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, 'b, T: ?Sized> BorrowPlace<&'b T> for MutHandle<'a, T>
where
    'a: 'b,
{
    #[inline]
    unsafe fn borrow_place(self) -> &'b T {
        // SAFETY: `'a: 'b` bounds the reference lifetime; the caller guarantees `self.ptr` is
        // aligned, valid for shared reads, initialized, and not mutably aliased for `'b`.
        unsafe { self.ptr.as_ref() }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, 'b, T: ?Sized> BorrowPlace<&'b mut T> for MutHandle<'a, T>
where
    'a: 'b,
{
    #[inline]
    unsafe fn borrow_place(mut self) -> &'b mut T {
        // SAFETY: `'a: 'b` bounds the reference lifetime; because `MutHandle` is `Copy`, the caller
        // must guarantee exclusive, unaliased access to `self.ptr` for `'b`, along with alignment
        // and initialization.
        unsafe { self.ptr.as_mut() }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T: ?Sized> BorrowPlace<*const T> for MutHandle<'a, T> {
    #[inline]
    unsafe fn borrow_place(self) -> *const T {
        self.ptr.as_ptr()
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T: ?Sized> BorrowPlace<*mut T> for MutHandle<'a, T> {
    #[inline]
    unsafe fn borrow_place(self) -> *mut T {
        self.ptr.as_ptr()
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T: ?Sized> BorrowPlace<NonNull<T>> for MutHandle<'a, T> {
    #[inline]
    unsafe fn borrow_place(self) -> NonNull<T> {
        self.ptr
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, S> ProjectPlace<S> for MutHandle<'a, S::Source>
where
    S: Subplace,
    S::Source: Sized,
    S::Target: Sized + 'a,
{
    type Projected = MutHandle<'a, S::Target>;

    unsafe fn project_place(self, subplace: S) -> Self::Projected {
        let (offset, _) = subplace.offset(());
        // SAFETY: `subplace` guarantees that `offset` produces a valid byte offset
        // within the allocation of `self`, and references are non-null.
        unsafe {
            let new_ptr = (self.ptr.as_ptr() as *mut u8).add(offset) as *mut S::Target;
            MutHandle { ptr: NonNull::new_unchecked(new_ptr), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T: ?Sized> DerefPlace for LocalHandle<&'a mut T> {
    type PointeeHandle = MutHandle<'a, T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a mutable pointer.
        unsafe {
            let ptr_val = *(self.ptr as *const *mut T);
            MutHandle { ptr: NonNull::new_unchecked(ptr_val), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T: ?Sized> DerefPlace for LocalHandle<&'a T> {
    type PointeeHandle = RefHandle<'a, T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a pointer.
        unsafe {
            let ptr_val = *(self.ptr as *const *const T);
            RefHandle { ptr: NonNull::new_unchecked(ptr_val as *mut T), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, 'b, T: ?Sized> DerefPlace for RefHandle<'b, &'a T> {
    type PointeeHandle = RefHandle<'a, T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a reference pointer.
        unsafe {
            let ptr_val = *(self.ptr.as_ptr() as *const *const T);
            RefHandle { ptr: NonNull::new_unchecked(ptr_val as *mut T), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, 'b, T: ?Sized> DerefPlace for MutHandle<'b, &'a mut T> {
    type PointeeHandle = MutHandle<'a, T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a mutable pointer.
        unsafe {
            let ptr_val = *(self.ptr.as_ptr() as *const *mut T);
            MutHandle { ptr: NonNull::new_unchecked(ptr_val), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, 'b, T: ?Sized> DerefPlace for MutHandle<'b, &'a T> {
    type PointeeHandle = RefHandle<'a, T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a reference pointer.
        unsafe {
            let ptr_val = *(self.ptr.as_ptr() as *const *const T);
            RefHandle { ptr: NonNull::new_unchecked(ptr_val as *mut T), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<T: ?Sized> DerefPlace for LocalHandle<*mut T> {
    type PointeeHandle = LocalHandle<T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a pointer.
        let ptr_val = unsafe { *(self.ptr as *const *mut T) };
        LocalHandle { ptr: ptr_val }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<T: ?Sized> DerefPlace for LocalHandle<*const T> {
    type PointeeHandle = LocalHandle<T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a pointer.
        let ptr_val = unsafe { *(self.ptr as *const *const T) };
        LocalHandle { ptr: ptr_val as *mut T }
    }
}
