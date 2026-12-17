//! Abstraction over all the channels we use: mpsc's sender, and oneshot's both side.
//!
//! We provide implementation for `std` and `tokio`'s mpsc & oneshot channels, and `calloop`'s mpsc.
//! If you want other implementation you can use newtype.
//!
//! They are self-documented enough, and they are mainly for internal use.

pub trait AsyncSafe {}

/// A mpsc sender that can send synchronously.
///
/// # Blocking and panics
///
/// This method may block if the channel is bounded and full.
/// If called within an asynchronous execution context and the implementation
/// is not [`AsyncSafe`], it may panic instead.
pub trait MpscSender<V>: Clone {
    type Error;

    /// Send a message.
    ///
    /// # Blocking and panics
    ///
    /// This method may block if the channel is bounded and full.
    /// If called within an asynchronous execution context and the implementation
    /// is not [`AsyncSafe`], it may panic instead.
    /// So always use `async_callee` in asynchronous context.
    fn send_sync(&self, value: V) -> Result<(), Self::Error>;
}

pub trait AsyncMpscSender<V>: MpscSender<V> {
    type ErrorAsync;
    fn send_async(&self, value: V) -> impl Future<Output = Result<(), Self::ErrorAsync>>;
}

impl <T: MpscSender<V> + AsyncSafe, V> AsyncMpscSender<V> for T {
    type ErrorAsync = T::Error;
    async fn send_async(&self, value: V) -> Result<(), Self::ErrorAsync> {
        self.send_sync(value)
    }
}

/// An oneshot sender that can send synchronously.
///
/// # Blocking and panics
///
/// This method may block if the channel is bounded and full.
/// If called within an asynchronous execution context and the implementation
/// is not [`AsyncSafe`], it may panic instead.
pub trait OneshotSender<V>: Sized {
    type Error;
    type Receiver: OneshotReceiver<V>;
    fn create() -> (Self, Self::Receiver);

    /// Send a value.
    ///
    /// # Blocking and panics
    ///
    /// This method may block if the channel is bounded and full.
    /// If called within an asynchronous execution context and the implementation
    /// is not [`AsyncSafe`], it may panic instead.
    fn send_sync(self, value: V) -> Result<(), Self::Error>;
}

pub trait AsyncOneshotSender<V>: OneshotSender<V, Receiver = Self::ReceiverAsync> {
    type ErrorAsync;
    type ReceiverAsync: AsyncOneshotReceiver<V>;
    fn send_async(self, value: V) -> impl Future<Output = Result<(), Self::ErrorAsync>>;
}

impl <T: OneshotSender<V> + AsyncSafe, V> AsyncOneshotSender<V> for T
where
    T::Receiver: AsyncOneshotReceiver<V>,
{
    type ErrorAsync = T::Error;
    type ReceiverAsync = Self::Receiver;
    async fn send_async(self, value: V) -> Result<(), Self::ErrorAsync> {
        self.send_sync(value)
    }
}

/// An oneshot receiver that can receive synchronously.
///
/// # Blocking and panics
///
/// This method may block until a value is available, possibly indefinitely if
/// the sender is dropped without sending.
/// If called within an asynchronous execution context and the implementation
/// is not [`AsyncSafe`], it may panic instead.
pub trait OneshotReceiver<V> {
    type Error;

    /// Receive a value.
    ///
    /// # Blocking and panics
    ///
    /// This method may block until a value is available, possibly indefinitely if
    /// the sender is dropped without sending.
    /// If called within an asynchronous execution context and the implementation
    /// is not [`AsyncSafe`], it may panic instead.
    /// So always use `async_callee` in asynchronous context.
    fn recv_sync(self) -> Result<V, Self::Error>;
}

pub trait AsyncOneshotReceiver<V>: OneshotReceiver<V> {
    type ErrorAsync;
    fn recv_async(self) -> impl Future<Output = Result<V, Self::ErrorAsync>>;
}

impl <T: OneshotReceiver<V> + AsyncSafe, V> AsyncOneshotReceiver<V> for T {
    type ErrorAsync = T::Error;
    async fn recv_async(self) -> Result<V, Self::ErrorAsync> {
        self.recv_sync()
    }
}

#[cfg(feature = "std")]
pub mod std {
    use std::sync::mpsc;

    use crate::channels::{AsyncSafe, MpscSender};

    impl <V> MpscSender<V> for mpsc::Sender<V> {
        type Error = mpsc::SendError<V>;

        fn send_sync(&self, value: V) -> Result<(), Self::Error> {
            self.send(value)
        }
    }

    // std's mpsc sender will never block the caller. (See [`std::sync`] for precise guarantees on blocking.)
    impl <V> AsyncSafe for mpsc::Sender<V> {}

    impl <V> MpscSender<V> for mpsc::SyncSender<V> {
        type Error = mpsc::SendError<V>;

        /// Send a message
        ///
        /// # Blocking
        /// Blocks if the channel is full.
        fn send_sync(&self, value: V) -> Result<(), Self::Error> {
            self.send(value)
        }
    }
}

#[cfg(feature = "oneshot")]
mod oneshot {
    use crate::channels::{AsyncOneshotReceiver, AsyncSafe, OneshotReceiver, OneshotSender};

    impl <V: Clone> OneshotSender<V> for oneshot::Sender<V> {
        type Error = oneshot::SendError<V>;
        type Receiver = oneshot::Receiver<V>;

        fn send_sync(self, value: V) -> Result<(), Self::Error> {
            self.send(value)
        }

        fn create() -> (Self, Self::Receiver) {
            oneshot::channel()
        }
    }

    impl <V> AsyncSafe for oneshot::Sender<V> {}

    impl <V: Clone> OneshotReceiver<V> for oneshot::Receiver<V> {
        type Error = oneshot::RecvError;

        /// Receive a message
        ///
        /// # Blocking
        /// Blocks indefinitely if the sender is dropped without sending a value.
        fn recv_sync(self) -> Result<V, Self::Error> {
            self.recv()
        }
    }

    impl <V: Clone> AsyncOneshotReceiver<V> for oneshot::Receiver<V> {
        type ErrorAsync = oneshot::RecvError;

        async fn recv_async(self) -> Result<V, Self::ErrorAsync> {
            self.await
        }
    }
}

#[cfg(feature = "tokio")]
mod tokio {
    use tokio::sync::{mpsc, oneshot};

    use crate::channels::{
        AsyncMpscSender, AsyncOneshotReceiver, AsyncSafe, MpscSender, OneshotReceiver,
        OneshotSender,
    };

    impl <V> MpscSender<V> for mpsc::Sender<V> {
        type Error = mpsc::error::SendError<V>;

        /// Send a message, blocking the current thread if the channel is full.
        ///
        /// # Panics
        /// Panics within an asynchronous execution context
        fn send_sync(&self, value: V) -> Result<(), Self::Error> {
            self.blocking_send(value)
        }
    }

    impl <V> AsyncMpscSender<V> for mpsc::Sender<V> {
        type ErrorAsync = mpsc::error::SendError<V>;
        async fn send_async(&self, value: V) -> Result<(), Self::Error> {
            self.send(value).await
        }
    }

    impl <V> MpscSender<V> for mpsc::UnboundedSender<V> {
        type Error = mpsc::error::SendError<V>;
        fn send_sync(&self, value: V) -> Result<(), Self::Error> {
            self.send(value)
        }
    }

    impl <V> AsyncSafe for mpsc::UnboundedSender<V> {}

    impl <V> OneshotSender<V> for oneshot::Sender<V> {
        type Error = V;
        type Receiver = oneshot::Receiver<V>;

        fn send_sync(self, value: V) -> Result<(), Self::Error> {
            self.send(value)
        }

        fn create() -> (Self, Self::Receiver) {
            oneshot::channel()
        }
    }

    impl <V> AsyncSafe for oneshot::Sender<V> {}

    impl <V> OneshotReceiver<V> for oneshot::Receiver<V> {
        type Error = oneshot::error::RecvError;

        /// Receive a value, blocking the current thread until it is available.
        ///
        /// # Panics
        /// Panics within an asynchronous execution context
        fn recv_sync(self) -> Result<V, Self::Error> {
            self.blocking_recv()
        }
    }

    impl <V> AsyncOneshotReceiver<V> for oneshot::Receiver<V> {
        type ErrorAsync = oneshot::error::RecvError;

        async fn recv_async(self) -> Result<V, Self::ErrorAsync> {
            self.await
        }
    }
}

#[cfg(feature = "calloop")]
mod calloop {
    use std::sync::mpsc;

    use calloop::channel;

    use crate::channels::{AsyncSafe, MpscSender};

    impl <V> MpscSender<V> for channel::Sender<V> {
        type Error = mpsc::SendError<V>;
        fn send_sync(&self, value: V) -> Result<(), Self::Error> {
            self.send(value)
        }
    }

    impl <V> AsyncSafe for channel::Sender<V> {}

    impl <V> MpscSender<V> for channel::SyncSender<V> {
        type Error = mpsc::SendError<V>;

        /// Send a message
        ///
        /// # Blocking
        /// May block if the channel is bounded and full.
        fn send_sync(&self, value: V) -> Result<(), Self::Error> {
            self.send(value)
        }
    }
}
