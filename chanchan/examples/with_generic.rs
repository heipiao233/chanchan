use chanchan::chanchan;
use core::{
    marker::PhantomData,
    ops::{AddAssign, SubAssign},
};
use pollster::FutureExt;
use std::{sync::mpsc, thread};

#[derive(Clone, Default)]
struct Counter<D: AddAssign + SubAssign + Clone + Default, S> {
    pub data: D,
    s: PhantomData<S>,
}

#[chanchan]
impl<D: AddAssign + SubAssign + Clone + Default, S> Counter<D, S> {
    #[chanchan_msg]
    async fn add(&mut self, val: D) {
        self.data += val;
    }

    #[chanchan_msg]
    fn add2(&mut self, a: D, b: D) {
        self.data += a;
        self.data += b;
    }

    #[chanchan_msg]
    fn dup(&mut self) {
        self.data += self.data.clone();
    }
}

fn main() {
    let mut counter = Counter::<usize, String>::default();
    let (tx, rx) = mpsc::channel();
    let send = thread::spawn(|| {
        let counter_delegate = CounterDelegate::new(tx);
        counter_delegate.add(799).unwrap();
        counter_delegate.add2(325, 328).unwrap();
        counter_delegate.dup().unwrap();
    });
    for message in rx {
        counter
            .chanchan_process_message(message)
            .block_on()
            .unwrap();
    }
    send.join().unwrap();
    println!("{} = {}", (799 + 325 + 328) * 2, counter.data);
}
