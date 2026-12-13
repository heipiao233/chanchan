//! A crate for simplifying cross-thread calls.
//! 
//! Traditionally you need to write all the matches, messages, sends and recvs in MPSC and oneshot to simulate function calling.
//! But with this crate, all of that are replaced by a proc macro, [chanchan](chanchan_macro::chanchan).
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
/// Generate the messages, delegates and the message process function.
/// 
/// This is the main macro of this crate.
/// 
/// # Usage
/// 
/// ## chanchan
/// Use it on a `impl` block with no trait implemetation.
/// 
/// ### Example
/// ```no_run
/// use chanchan::chanchan;
/// 
/// struct Counter {
///     num: usize
/// }
/// 
/// #[chanchan]
/// impl Counter {
///     #[chanchan_msg]
///     fn bump(&mut self, sub: bool) -> usize {
///         if sub {
///             self.num -= 1;
///         } else {
///             self.num += 1;
///         }
///         return self.num;
///     }
/// }
/// ```
/// 
/// ### Arguments
/// - `oneshot`: A type that implements the four traits for `oneshot` in [chanchan::channels]. Default is `Arc<OnceLock>`.
///              The type must accept exactly one generic type param in the form of `Type<V>`. If it can't, please use a type alias.
///              For example, see [chanchan::channels::std::StdOneshot]
/// 
/// ### Examples
/// ```text
/// #[chanchan] // This won't work without the feature `std`.
/// #[chanchan(oneshot=some_crate::oneshot::Sender)] // Implement the four traits for `oneshot` in [chanchan::channels] for this.
/// ```
/// 
/// ### Generates
/// - public function `chanchan_process_message` in the impl block
/// - enum `SomethingMessage`, each varient stands for each `chanchan_msg`.
/// 
/// # chanchan_delegate
/// Must be added under `#[chanchan]`
/// 
/// ### Arguments
/// - Name of the delegate. Default is `SomethingDelegate`.
/// - `async_channel`: Use async channels for communication. A must if the delegate functions are called under async context.
/// - `mpsc`: A type that implements the four traits for `oneshot` in [chanchan::channels]. Default is [std::sync::mpsc::Sender].
/// 
/// ### Examples
/// ```text
/// #[chanchan_delegate] // The default one. No `#[chanchan_delegate]` also means a default one. Won't work without the feature `std`.
/// #[chanchan_delegate(MyCoolNameForDelegate)]
/// #[chanchan_delegate(MyCoolNameForAsyncDelegate, async_channel = true)] // Won't work cuz the default MPSC and oneshot implementation is not async.
/// #[chanchan_delegate(MyCoolNameForAsyncDelegate, mpsc = some_crate::mpsc::Sender)] // Implement the two traits for `mpsc` in [chanchan::channels] for this.
/// #[chanchan_delegate(MyCoolNameForAsyncDelegate, mpsc = some_async_crate::mpsc::Sender, async_channel = true)]
/// ```
/// 
/// ### Generates
/// - struct `SomethingDelegate` (default name)
/// - Functions in `SomethingDelegate` are delegate functions, they will send a `SomethingMessage` to the MPSC channel,
///   and pull the return value (even if it is ())
/// 
/// ## chanchan_msg
/// Add `#[chanchan_msg]` on some functions. No arguments.
/// 
/// The function must have self receiver for the first param.
/// 
/// # Errors
/// If you provide MPSC/oneshot implementation that doesn't the traits in [chanchan::channels] there will be compile error.
pub use chanchan_macro::chanchan;
