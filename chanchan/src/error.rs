use core::{
    error::Error,
    fmt::{Debug, Display},
};

/// Errors for functions in a `chanchan_delegate`
#[derive(Debug)]
#[non_exhaustive]
pub enum ChanchanDelegateError<S, R> {
    /// An error when sending the message to the mpsc.
    /// The method havn't been executed.
    SendError(S),
    /// An error when receiving the return value from the oneshot.
    /// The method may have been executed.
    RecvError(R),
}

impl<S: Display, R: Display> Display for ChanchanDelegateError<S, R> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::SendError(send) => write!(
                f,
                "chanchan: failed to send the message to the handler; the handler may have stopped: {send}"
            ),
            Self::RecvError(recv) => write!(
                f,
                "chanchan: failed to receive a reply from the handler; the handler may have panicked or stopped without replying: {recv}"
            ),
        }
    }
}

impl<S: Error + 'static, R: Error + 'static> Error for ChanchanDelegateError<S, R> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::SendError(send) => Some(send),
            Self::RecvError(recv) => Some(recv),
        }
    }
}

/// Errors from `chanchan_process_message`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChanchanProcessError {
    /// The receiver has been dropped when sending the return value to the oneshot.
    /// The method is executed.
    ReplyDropped,
}

impl Display for ChanchanProcessError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "chanchan: the caller dropped the oneshot receiver")
    }
}

impl Error for ChanchanProcessError {}
