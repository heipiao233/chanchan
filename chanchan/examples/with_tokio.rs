extern crate std;
use chanchan::chanchan;
use core::{
    marker::PhantomData,
    ops::{AddAssign, SubAssign},
};
use std::time::Duration;
use tokio::{sync::mpsc, time::sleep};

#[derive(Clone, Default)]
struct Counter<D: AddAssign + SubAssign + Clone + Default, S> {
    pub data: D,
    s: PhantomData<S>,
}

#[chanchan(oneshot_sender = tokio::sync::oneshot::Sender)]
#[chanchan_delegate(async_callee = true, mpsc = tokio::sync::mpsc::Sender)]
impl<D: AddAssign + SubAssign + Clone + Default, S> Counter<D, S> {
    #[chanchan_msg]
    fn add(&mut self, val: D) {
        self.data += val;
    }

    #[chanchan_msg]
    fn add2(&mut self, a: D, b: D) {
        self.data += a;
        self.data += b;
    }

    #[chanchan_msg]
    async fn sleep_dup(&mut self) {
        sleep(Duration::from_millis(300)).await;
        self.data += self.data.clone();
    }
}

#[tokio::main]
async fn main() {
    let mut counter = Counter::<usize, String>::default();
    let (tx, mut rx) = mpsc::channel(100);
    let send = tokio::spawn(async {
        let counter_delegate = CounterDelegate::new(tx);
        counter_delegate.add(799).await.unwrap();
        counter_delegate.add2(325, 328).await.unwrap();
        counter_delegate.sleep_dup().await.unwrap();
    });
    while let Some(message) = rx.recv().await {
        counter.chanchan_process_message(message).await;
    }
    send.await.unwrap();
    println!("{} = {}", (799 + 325 + 328) * 2, counter.data);
}
