//! State the fakes change from synchronous code with no lock of `std`'s (ADR 0002): a `tokio::sync::watch` channel
//! with no receiver, changed in place with `send_modify` and read with `borrow`. Only `tokio`'s `sync` feature is
//! used: no runtime starts.

use std::fmt;

use tokio::sync::watch;

/// State behind a `watch` channel with no receiver. `T` is `Send + Sync`.
pub struct Cell<T>(watch::Sender<T>);

impl<T> Cell<T> {
    /// Runs `f` on the state, in place. Never nest a call on the same cell inside `f`.
    pub fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let mut out = None;
        self.0.send_modify(|state| out = Some(f(state)));
        // `send_modify` runs its closure exactly once.
        out.unwrap_or_else(|| unreachable!("send_modify runs its closure"))
    }

    /// Runs `f` on the state, read only.
    pub fn read<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.0.borrow())
    }
}

impl<T: Default> Default for Cell<T> {
    fn default() -> Self {
        Self(watch::Sender::new(T::default()))
    }
}

impl<T> fmt::Debug for Cell<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cell").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::Cell;

    #[test]
    fn changes_in_place_and_reads_back() {
        let cell: Cell<Vec<u8>> = Cell::default();
        let len = cell.with(|v| {
            v.push(1);
            v.push(2);
            v.len()
        });
        assert_eq!(len, 2);
        assert_eq!(cell.read(Clone::clone), vec![1, 2]);
    }
}
