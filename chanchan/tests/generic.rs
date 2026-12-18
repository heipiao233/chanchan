#![cfg(all(feature = "std", feature = "oneshot"))]

use std::sync::mpsc;
use std::thread;

use chanchan::chanchan;

struct NotClone(usize);

struct Cell<T> {
    value: Option<T>,
}

#[chanchan]
impl<T> Cell<T> {
    #[chanchan_msg]
    fn take(&mut self) -> T {
        self.value.take().expect("value already taken")
    }
}

#[test]
fn generic_impl_works_with_non_clone_types() {
    let mut cell = Cell {
        value: Some(NotClone(7)),
    };
    let (tx, rx) = mpsc::channel();
    let delegate = CellDelegate::<NotClone>::new(tx);
    let cloned_delegate = delegate.clone();

    let worker = thread::spawn(move || delegate.take());
    let message = rx.recv().unwrap();
    cell.chanchan_process_message(message).unwrap();

    let value = worker.join().unwrap().unwrap();
    assert_eq!(value.0, 7);
    drop(cloned_delegate);
}
