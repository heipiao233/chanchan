# chanchan

**English** | [简体中文](https://github.com/heipiao233/chanchan/blob/main/README_zh.md)

[![crates.io](https://img.shields.io/crates/v/chanchan.svg)](https://crates.io/crates/chanchan)
[![docs.rs](https://docs.rs/chanchan/badge.svg)](https://docs.rs/chanchan)
[![CI](https://github.com/heipiao233/chanchan/actions/workflows/ci.yaml/badge.svg?branch=main)](https://github.com/heipiao233/chanchan/actions/workflows/ci.yaml)
[![MSRV](https://img.shields.io/crates/msrv/chanchan)](#)
[![License](https://img.shields.io/crates/l/chanchan.svg)](https://github.com/heipiao233/chanchan/blob/main/LICENSE-MIT)

> **No more hell of messages for inter-thread method invocation. And lighter than actor frameworks.**

`chanchan` lets you call methods on an object from other threads as if they were ordinary method calls. You don't need to hand-write a message enum, `match` branches, channel sends, and `oneshot` replies for every operation—just annotate an inherent `impl` block with an attribute and call the generated delegate.

It is **not** an actor framework, but it can be used to implement the actor model. `chanchan` provides no runtime and does not run a message loop. The choice of channel, ownership of the object, and how to read messages from the `mpsc` channel are up to you. This gives you more freedom, for example to use it alongside an event loop such as `calloop`.

## Features

- `#[chanchan_msg]` turns a method into a request/response message.
- Generates a message enum, one or more delegate structs, and a message-handling method.
- Supports both synchronous and asynchronous message methods.
- Trait-based channel abstraction.
- Usable in `no_std` when the default `std` feature is disabled and your own channel implementation is provided.
- Provides no runtime; the loop that receives messages can live in your own thread, event loop, or async runtime.

## Installation

```
cargo add chanchan
```

## Quick Start

```rust
use std::sync::mpsc;
use std::thread;

use chanchan::chanchan;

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

fn main() {
    let mut counter = Counter { num: 0 };
    let (tx, rx) = mpsc::channel();
    let delegate = CounterDelegate::new(tx);

    let worker = thread::spawn(move || {
        delegate.add(2).unwrap();
        delegate.add(3).unwrap();
    });

    for message in rx {
        let _ = counter.chanchan_process_message(message);
    }
    worker.join().unwrap();

    assert_eq!(counter.num, 5);
    println!("{}", counter.num);
}
```

Output:

```text
5
```

The macro generates `CounterMessage`, `CounterDelegate`, and `Counter::chanchan_process_message`.

## How It Works

```text
Caller thread                                   Thread holding the object
─────────                                       ────────────
delegate.add(2)  ── CounterMessage::Add ──▶ mpsc ──▶ rx loop
   ▲                                                     │
   │                                        counter.chanchan_process_message(message)
   │                                                     │
   └──────────── oneshot return value ◀─────────────────┘
                                                     self.add(2)
```

1. The delegate creates a `oneshot` channel for the return value and sends a message over the `mpsc` channel, containing the oneshot sender and the call arguments.
2. The thread holding the object receives the message and calls `chanchan_process_message`.
3. The generated `match` calls the real method on `self` and sends the return value back over the `oneshot` channel.
4. The delegate receives the result and returns `Result<ReturnType, ChanchanDelegateError>`. The thread holding the object processes one message at a time.

## Examples

The `chanchan` crate includes these runnable examples:

| Example | What it demonstrates | Command |
| --- | --- | --- |
| `simple` | Using `std::sync::mpsc` and the default delegate. | `cargo run -p chanchan --example simple` |
| `with_generic` | Same as `simple`, but showing generic support. | `cargo run -p chanchan --example with_generic` |
| `with_tokio` | Using Tokio mpsc/oneshot channels and an async delegate (`async_callee = true`). | `cargo run -p chanchan --example with_tokio --features tokio` |
| `multi_delegate` | Two delegates sharing the same channel with different async modes. | `cargo run -p chanchan --example multi_delegate --features tokio` |
| `with_calloop` | Using calloop mpsc channels and processing messages with an EventLoop. | `cargo run -p chanchan --example with_calloop --features calloop` |

## Development

```bash
git clone git@github.com:heipiao233/chanchan.git
cd chanchan
cargo test --all-features
```

## Limitations and Notes

- Only inherent `impl` blocks are supported; generating delegates for trait implementations is not supported.
- The first parameter of every `#[chanchan_msg]` method must be the receiver.
- Delegate calls block (or wait) until the message is processed. Channel send errors are returned as `Err`.
- Receiving messages is done manually by the user.
- Using chanchan on two `impl`s of one type is prohibited, but we couldn't detect that.
