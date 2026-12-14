extern crate std;
use core::{marker::PhantomData, ops::{AddAssign, SubAssign}};
use std::thread;
use chanchan::chanchan;
use pollster::FutureExt;


#[derive(Clone, Default)]
struct Counter<D: AddAssign + SubAssign + Clone + Default, S> {
    pub data: D,
    s: PhantomData<S>
}

#[chanchan(oneshot_sender = tokio::sync::oneshot::Sender)]
#[chanchan_delegate(CounterDelegateAsync, async_callee = true, mpsc = tokio::sync::mpsc::Sender)]
#[chanchan_delegate(CounterDelegateSync, mpsc = tokio::sync::mpsc::Sender)]
impl <D: AddAssign + SubAssign + Clone + Default, S> Counter<D, S> {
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

#[tokio::main]
async fn main() {
    let mut counter = Counter::<usize, String>::default();
    let (tx, mut rx) = tokio::sync::mpsc::channel(100);
    let counter_delegate_async = CounterDelegateAsync {
        channel: tx.clone(),
    };
    let counter_delegate_sync = CounterDelegateSync {
        channel: tx,
    };
    let send = tokio::spawn(async move {
        counter_delegate_async.add(799).await.unwrap();
        counter_delegate_async.add2(325, 328).await.unwrap();
        counter_delegate_async.dup().await.unwrap();
    });
    let send_s = thread::spawn(move || {
        send.block_on().unwrap();
        counter_delegate_sync.dup().unwrap();
    });
    while let Some(message) = rx.recv().await {
        counter.chanchan_process_message(message).await;
    }
    send_s.join().unwrap();
    println!("{} = {}", ((799+325+328)*2)*2, counter.data);
}
