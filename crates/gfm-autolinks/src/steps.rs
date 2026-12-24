//! The bytes that the matchers read, counted in tests.
//!
//! A count, not a time, so that it cannot fail on a busy machine.

use std::cell::Cell;

thread_local! {
    static STEPS: Cell<usize> = const { Cell::new(0) };
}

/// Count `bytes` read by a matcher.
pub(crate) fn count(bytes: usize) {
    STEPS.with(|n| n.set(n.get() + bytes));
}

/// The bytes read while `f` runs.
pub(crate) fn of(f: impl FnOnce()) -> usize {
    STEPS.with(|n| n.set(0));
    f();
    STEPS.with(Cell::get)
}
