#![cfg(all(feature = "std", feature = "oneshot"))]

use std::sync::mpsc;
use std::thread;

use chanchan::chanchan;
use chanchan::error::{ChanchanDelegateError, ChanchanProcessError};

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
}

#[test]
fn delegate_reports_send_error_when_handler_is_gone() {
    let (tx, rx) = mpsc::channel::<CounterMessage>();
    let delegate = CounterDelegate::new(tx);
    drop(rx);

    match delegate.add(1) {
        Err(ChanchanDelegateError::SendError(_)) => {}
        _ => panic!("expected a send error"),
    }
}

#[test]
fn delegate_reports_recv_error_when_the_message_is_dropped() {
    let (tx, rx) = mpsc::channel::<CounterMessage>();
    let delegate = CounterDelegate::new(tx);

    let worker = thread::spawn(move || delegate.add(1));
    let message = rx.recv().unwrap();
    drop(message);

    match worker.join().unwrap() {
        Err(ChanchanDelegateError::RecvError(_)) => {}
        _ => panic!("expected a recv error"),
    }
}

#[test]
fn process_message_reports_when_the_caller_dropped_the_reply_receiver() {
    let mut counter = Counter::default();
    let (reply_tx, reply_rx) = chanchan::oneshot::channel::<usize>();
    let (tx, rx) = mpsc::channel::<CounterMessage>();

    tx.send(CounterMessage::Add(reply_tx, 5)).unwrap();
    let message = rx.recv().unwrap();
    drop(reply_rx);

    let error = counter.chanchan_process_message(message).unwrap_err();
    assert_eq!(error, ChanchanProcessError::ReplyDropped);
    assert_eq!(
        counter.num, 5,
        "the method still runs before the reply is sent"
    );
}
