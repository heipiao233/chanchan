//! A crate for simplifying cross-thread calls.
//! 
//! Traditionally you need to write all the matches, messages, sends and recvs in MPSC and oneshot to simulate function calling.
//! But with this crate, all of that are replaced by a proc macro, [chanchan](chanchan_derive::chanchan).
//! 
//! It supports to generate the Message enum, the `process_message` function, and delegates (as many as you want).
//! Just put `#[chanchan]` on a `impl` block, then put `#[chanchan_msg]` on functions you want to expose.
//! It will generate `SomethingMessage`, `SomethingDelegate`, and `Something::chanchan_process_message`.
//! 
//! You can also add one or more #[chanchan_delegate(SomeOtherDelegateName, ...)] under `#[chanchan]`, but this will replace the default one.
//! 
//! We don't provide the loop for reading from the message channel, so you can process the errors as you want,
//! and so you can use it with some environments like `calloop`, where you don't use a loop to process that.
//! 
//! # Warning
//! Always use `async_channel` for `chanchan_delegate` in asynchronous contexts,
//! because generated synchronous delegate functions will use something like `blocking_send`/`blocking_recv`,
//! which may cause panic or stucking the runtime.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate self as chanchan;

pub mod channels;
pub use chanchan_derive::chanchan;
