//! Waits for something that Windows does on the side, but not for ever: the answer comes from another program.
use std::sync::mpsc::channel;
use std::time::Duration;
use windows::Win32::Foundation::E_ABORT;
use windows::core::{Result, RuntimeType};
use windows_future::{AsyncOperationCompletedHandler, IAsyncOperation};

const LONGEST: Duration = Duration::from_secs(2);

pub fn wait<T: RuntimeType + 'static>(op: Result<IAsyncOperation<T>>) -> Result<T> {
    let op = op?;
    let (tx, rx) = channel();
    op.SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| {
        let _ = tx.send(());
        Ok(())
    }))?;
    if rx.recv_timeout(LONGEST).is_err() {
        let _ = op.Cancel();
        return Err(E_ABORT.into());
    }
    op.GetResults()
}
