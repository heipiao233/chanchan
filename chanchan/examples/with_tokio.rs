extern crate std;
use core::{marker::PhantomData, ops::{AddAssign, SubAssign}};
use tokio::sync::mpsc;
use chanchan::{channels, chanchan};


#[derive(Clone, Default)]
struct Counter<D: AddAssign + SubAssign + Clone + Default, S> {
    pub data: D,
    s: PhantomData<S>
}

#[chanchan(oneshot = tokio::sync::oneshot::Sender)]
#[chanchan_delegate(async_channel = true, mpsc = tokio::sync::mpsc::Sender)]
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
    let (tx, mut rx) = mpsc::channel(100);
    let counter_delegate = CounterDelegate {
        channel: tx,
    };
    let send = tokio::spawn(async move {
        counter_delegate.add(799).await.unwrap();
        counter_delegate.add2(325, 328).await.unwrap();
        counter_delegate.dup().await.unwrap();
    });
    while let Some(message) = rx.recv().await {
        counter.chanchan_process_message(message).await;
    }
    send.await.unwrap();
    println!("{} = {}", (799+325+328)*2, counter.data);
}
