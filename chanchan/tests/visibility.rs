#![cfg(all(feature = "std", feature = "oneshot"))]

use std::sync::mpsc;
use std::thread;

mod object {
    use chanchan::chanchan;

    pub struct Counter {
        pub num: usize,
    }

    #[chanchan]
    impl Counter {
        #[chanchan_msg]
        pub fn add(&mut self, value: usize) -> usize {
            self.num += value;
            self.num
        }
    }
}

#[test]
fn generated_items_are_usable_from_another_module() {
    let mut counter = object::Counter { num: 0 };
    let (tx, rx) = mpsc::channel::<object::CounterMessage>();
    let delegate = object::CounterDelegate::new(tx);

    let worker = thread::spawn(move || delegate.add(4));
    for message in rx {
        counter.chanchan_process_message(message).unwrap();
    }

    assert_eq!(worker.join().unwrap().unwrap(), 4);
    assert_eq!(counter.num, 4);
}
