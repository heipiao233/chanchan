#![cfg(all(feature = "std", feature = "oneshot"))]

use std::sync::mpsc;
use std::thread;

use chanchan::chanchan;

#[derive(Default)]
struct Counter {
    num: usize,
}

#[chanchan]
impl Counter {
    #[chanchan_msg]
    fn add(&mut self, value: usize) -> usize {
        self.num += value;
        self.num
    }

    #[chanchan_msg]
    fn get(&self) -> usize {
        self.num
    }
}

#[test]
fn sync_calls_update_the_object_in_order() {
    let mut counter = Counter::default();
    let (tx, rx) = mpsc::channel();
    let delegate = CounterDelegate::new(tx);

    let worker = thread::spawn(move || {
        assert_eq!(delegate.add(2).unwrap(), 2);
        assert_eq!(delegate.add(3).unwrap(), 5);
        delegate.get().unwrap()
    });

    for message in rx {
        counter.chanchan_process_message(message).unwrap();
    }

    assert_eq!(worker.join().unwrap(), 5);
    assert_eq!(counter.num, 5);
}
