#![cfg(feature = "tokio")]

use chanchan::chanchan;
use tokio::sync::mpsc;

struct Counter {
    num: usize,
}

#[chanchan(oneshot_sender = tokio::sync::oneshot::Sender)]
#[chanchan_delegate(CounterDelegate, async_callee = true, mpsc = tokio::sync::mpsc::Sender)]
impl Counter {
    #[chanchan_msg]
    async fn add(&mut self, value: usize) -> usize {
        tokio::task::yield_now().await;
        self.num += value;
        self.num
    }

    #[chanchan_msg]
    fn get(&self) -> usize {
        self.num
    }
}

#[tokio::test]
async fn async_calls_work_with_tokio_channels() {
    let mut counter = Counter { num: 0 };
    let (tx, mut rx) = mpsc::channel(8);
    let delegate = CounterDelegate::new(tx);

    let worker = tokio::spawn(async move {
        let added = delegate.add(2).await.unwrap();
        let current = delegate.get().await.unwrap();
        (added, current)
    });

    while let Some(message) = rx.recv().await {
        counter.chanchan_process_message(message).await.unwrap();
    }

    assert_eq!(worker.await.unwrap(), (2, 2));
    assert_eq!(counter.num, 2);
}
