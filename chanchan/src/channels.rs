//! Abstraction over all the channels we use: MPSC's sender, and oneshot's both side.
//! 
//! We provide implementation for [std::sync::mpsc] if the feature `std` is on,
//! [oneshot] if feature `oneshot_crate` and [::tokio::sync::mpsc] [::tokio::sync::oneshot] if `tokio`.
//! 
//! They are self-documented enough, and they are mainly for internal use.

/// A MPSC sender that can send synchronously (blocking).
/// 
/// # Panics
/// May panic within an asynchronous execution context, depending on implementation.
pub trait MpscSender<V> {
    type Error;
    
    /// Send a message
    /// 
    /// # Panics
    /// So always use `async_channel` in asynchronous context.
    /// May panic within an asynchronous execution context, depending on implementation.
    fn send_sync(&self, value: V) -> Result<(), Self::Error>;
}

/// A MPSC sender that can send asynchronously.
pub trait AsyncMpscSender<V>: MpscSender<V> {
    type ErrorAsync;
    fn send_async(&self, value: V) -> impl Future<Output = Result<(), Self::ErrorAsync>>;
}

#[cfg(feature = "std")]
impl <V> MpscSender<V> for std::sync::mpsc::Sender<V> {
    type Error = std::sync::mpsc::SendError<V>;

    fn send_sync(&self, value: V) -> Result<(), Self::Error> {
        self.send(value)
    }
}

pub trait OneshotSender<V>: Sized {
    type Error;
    type Receiver: OneshotReceiver<V>;
    fn create() -> (Self, Self::Receiver);
    fn send_sync(self, value: V) -> Result<(), Self::Error>;
}

pub trait AsyncOneshotSender<V>: OneshotSender<V, Receiver = Self::ReceiverAsync> {
    type ErrorAsync;
    type ReceiverAsync: AsyncOneshotReceiver<V>;
    fn send_async(self, value: V) -> impl Future<Output = Result<(), Self::ErrorAsync>>;
}

pub trait OneshotReceiver<V> {
    type Error;

    /// Receive a message
    /// 
    /// # Panics
    /// May panic within an asynchronous execution context, depending on implementation.
    /// So always use `async_channel` in asynchronous context.
    fn recv_sync(self) -> Result<V, Self::Error>;
}

pub trait AsyncOneshotReceiver<V>: OneshotReceiver<V> {
    type ErrorAsync;
    fn recv_async(self) -> impl Future<Output = Result<V, Self::ErrorAsync>>;
}

#[cfg(feature = "oneshot_crate")]
mod oneshot_crate {
    use crate::channels::{AsyncOneshotReceiver, AsyncOneshotSender, OneshotReceiver, OneshotSender};

    impl <V> OneshotSender<V> for oneshot::Sender<V> {
        type Error = oneshot::SendError<V>;
        type Receiver = oneshot::Receiver<V>;
        fn send_sync(self, value: V) -> Result<(), Self::Error> {
            self.send(value)
        }
    
        fn create() -> (Self, Self::Receiver) {
            oneshot::channel()
        }
    }
    
    impl <V> AsyncOneshotSender<V> for oneshot::Sender<V> {
        type ErrorAsync = oneshot::SendError<V>;
        type ReceiverAsync = oneshot::Receiver<V>;
        async fn send_async(self, value: V) -> Result<(), Self::ErrorAsync> {
            self.send(value)
        }
    }
    
    impl <V> OneshotReceiver<V> for oneshot::Receiver<V> {
        type Error = oneshot::RecvError;
        fn recv_sync(self) -> Result<V, Self::Error> {
            self.recv()
        }
    }
    
    impl <V> AsyncOneshotReceiver<V> for oneshot::Receiver<V> {
        type ErrorAsync =  oneshot::RecvError;
        async fn recv_async(self) -> Result<V, Self::ErrorAsync> {
            self.await
        }
    }
}

#[cfg(feature = "tokio")]
mod tokio {
    use tokio::sync::{mpsc, oneshot};
    
    use crate::channels::{MpscSender, AsyncMpscSender, OneshotSender, OneshotReceiver, AsyncOneshotSender, AsyncOneshotReceiver};
    
    impl <V> MpscSender<V> for mpsc::Sender<V> {
        type Error = mpsc::error::SendError<V>;

        /// Send a message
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
    
    impl <V> AsyncOneshotSender<V> for oneshot::Sender<V> {
        type ErrorAsync = V;
        type ReceiverAsync = oneshot::Receiver<V>;
        async fn send_async(self, value: V) -> Result<(), Self::ErrorAsync> {
            self.send(value)
        }
    }
    
    impl <V> OneshotReceiver<V> for oneshot::Receiver<V> {
        type Error = oneshot::error::RecvError;
        
        /// Send a message
        /// 
        /// # Panics
        /// Panics within an asynchronous execution context
        fn recv_sync(self) -> Result<V, Self::Error> {
            self.blocking_recv()
        }
    }
    
    impl <V> AsyncOneshotReceiver<V> for oneshot::Receiver<V> {
        type ErrorAsync =  oneshot::error::RecvError;
        async fn recv_async(self) -> Result<V, Self::ErrorAsync> {
            self.await
        }
    }
}
