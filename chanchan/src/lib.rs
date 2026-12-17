//! A crate for simplifying cross-thread calls.
//!
//! Traditionally you need to write all the matches, messages, sends and recvs in mpsc and oneshot to simulate function calling.
//! But with this crate, all of that are replaced by a proc macro, [chanchan].
//!
//! It supports to generate the Message enum, the `process_message` function, and delegates (as many as you want).
//! Just put `#[chanchan]` on a `impl` block, then put `#[chanchan_msg]` on functions you want to expose.
//! It will generate `SomethingMessage`, `SomethingDelegate`, and `Something::chanchan_process_message`.
//!
//! You can also add one or more #[chanchan_delegate(SomeOtherDelegateName, ...)] under `#[chanchan]`, but this will replace the default one.
//!
//! This is different from a actor framework. We don't provide the runtime, and we allow you to use your own channels. But you can use it for actor model.
//!
//! We don't even provide the loop for reading from the message channel, so you can process the errors as you want,
//! and so you can use it with some environments like `calloop`, where you don't use a loop to process messages.
//!
//! # Warning
//! Always use `async_callee` for `chanchan_delegate` in asynchronous contexts,
//! because generated synchronous delegate functions will use something like `blocking_send`/`blocking_recv`,
//! which may cause panic or stucking the runtime.

#![cfg_attr(not(feature = "std"), no_std)]

pub mod channels;
pub mod error;
/// Generate the messages, delegates and the message process function.
///
/// This is the main macro of this crate.
///
/// # Usage
///
/// ## chanchan
/// Use it on a `impl` block with no trait implementation.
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
/// - `oneshot_sender`: A type that implements the traits for `oneshot` in [crate::channels]. Default is [oneshot::Sender], if the `oneshot` feature enabled.
///   The type must accept exactly one generic type param in the form of `Type<V>`. If it can't, please use a type alias.
/// - `async_oneshot_sender`: Use async for sending the return value. If your oneshot implementation blocks for sending, this is a must. If not so, disable this is recommended.
/// - `message_visibility`: The visibility of the message enum. Default is `pub`.
///
/// ### Examples
/// ```text
/// #[chanchan] // This won't work without the feature `oneshot`.
/// #[chanchan(oneshot_sender=some_crate::oneshot::Sender)] // Implement the four traits for `oneshot` in [crate::channels] for this.
/// #[chanchan(message_visibility=pub(crate))]
/// ```
///
/// ### Generates
/// - public function `chanchan_process_message` in the impl block
/// - enum `SomethingMessage`, each variant stands for each `chanchan_msg`. Visibility can be defined by `message_visibility`
///
/// # chanchan_delegate
/// Must be added under `#[chanchan]`
///
/// ### Arguments
/// - Name of the delegate. Default is `SomethingDelegate`.
/// - `async_callee`: The delegate functions will be called under async context. Enabling this means use async mpsc sender for messages.
/// - `mpsc`: A type that implements the traits for `mpsc` in [crate::channels]. Default is [std::sync::mpsc::Sender].
/// - `visibility`: The visibility of this delegate struct.
///
/// ### Examples
/// ```text
/// #[chanchan_delegate] // The default one. No `#[chanchan_delegate]` also means a default one. Won't work without the feature `std`.
/// #[chanchan_delegate(MyCoolNameForDelegate)]
/// #[chanchan_delegate(MyCoolNameForDelegate, visibility = pub(crate))] // Declare the visibility of the delegate, default `pub`.
/// #[chanchan_delegate(MyCoolNameForAsyncDelegate, async_callee = true)]
/// #[chanchan_delegate(MyCoolNameForAsyncDelegate, mpsc = some_crate::mpsc::Sender)] // Implement the two traits for `mpsc` in [crate::channels] for this.
/// #[chanchan_delegate(MyCoolNameForAsyncDelegate, mpsc = some_async_crate::mpsc::Sender, async_callee = true)]
/// #[chanchan_delegate(MyCoolNameForAsyncDelegate, mpsc = some_async_crate::mpsc::Sender)] // Also ok, but may use blocking send/recv.
/// ```
///
/// ### Generates
/// If your `impl` is for the type `Something`:
/// - struct `SomethingDelegate` (default name), with specified visibility.
/// - Functions in `SomethingDelegate` are delegate functions, they will send a `SomethingMessage` to the mpsc,
///   and pull the return value (even if it is ())
/// - A `new` function in `SomethingDelegate`, accepting the mpsc sender.
///
/// ## chanchan_msg
/// Add `#[chanchan_msg]` on some functions. No arguments.
///
/// The function must have self receiver for the first param.
///
/// The generated delegate function will be `pub`.
///
/// # Errors
/// If you provide mpsc/oneshot implementation that doesn't the needed traits in [crate::channels] there will be compile error.
pub use chanchan_macro::chanchan;

#[cfg(feature = "oneshot")]
pub use oneshot;
