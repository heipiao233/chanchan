extern crate std;
use std::thread;
use calloop::{EventLoop, LoopSignal, channel::Event};
use chanchan::chanchan;


#[derive(Clone)]
struct Counter {
    pub data: usize,
    pub loop_signal: LoopSignal
}

#[chanchan]
#[chanchan_delegate(mpsc = calloop::channel::Sender)]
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
    let mut event_loop = EventLoop::try_new().unwrap();
    let mut counter = Counter {
        data: 0,
        loop_signal: event_loop.get_signal()
    };
    let handle = event_loop.handle();
    let (tx, rx) = calloop::channel::channel();
    handle.insert_source(rx, |event, _, counter: &mut Counter| {
        match event {
            Event::Msg(msg) => counter.chanchan_process_message(msg),
            Event::Closed => {
                counter.loop_signal.stop();
            }
        }
    }).unwrap();
    thread::spawn(|| {
        let counter_delegate = CounterDelegate::new(tx);
        counter_delegate.inc().unwrap();
        counter_delegate.inc().unwrap();
        println!("{} = 2", counter_delegate.get().unwrap());
    });
    event_loop.run(None, &mut counter, |_| {}).unwrap();
}
