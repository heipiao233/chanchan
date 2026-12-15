extern crate std;
use std::{sync::mpsc, thread};
use chanchan::chanchan;


#[derive(Clone, Default)]
struct Counter {
    pub data: usize
}

#[chanchan]
impl Counter {
    #[chanchan_msg]
    fn inc(&mut self) {
        self.data += 1;
    }
    
    #[chanchan_msg]
    fn get(&self) -> usize {
        self.data
    }
}

fn main() {
    let mut counter = Counter::default();
    let (tx, rx) = mpsc::channel();
    let send = thread::spawn(|| {
        let counter_delegate = CounterDelegate::new(tx);
        counter_delegate.inc().unwrap();
        counter_delegate.inc().unwrap();
        println!("{} = 2", counter_delegate.get().unwrap());
    });
    for message in rx {
        counter.chanchan_process_message(message);
    }
    send.join().unwrap();
}
