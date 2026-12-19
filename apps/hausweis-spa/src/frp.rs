//! Effect plumbing: task ownership and the timer. Pure code never uses this.
use std::{
    any::Any,
    future::{Future, poll_fn},
    pin::pin,
    task::Poll,
};

use futures_signals::cancelable_future;

/// Owns a running async effect: dropping the `Task` cancels it. Models keep their
/// tasks in a field, so an effect lives exactly as long as the screen that started it.
pub struct Task {
    _cancel: Box<dyn Any>,
}

/// Starts an effect owned by the returned [`Task`].
pub fn spawn(future: impl Future<Output = ()> + 'static) -> Task {
    let (handle, future) = cancelable_future(future, || ());
    run(future);
    Task {
        _cancel: Box::new(handle),
    }
}

/// Starts an effect that must finish even if the screen is gone (e.g. a submitted
/// form); its outcome is then reported through application-level notices.
pub fn spawn_detached(future: impl Future<Output = ()> + 'static) {
    run(future);
}

#[cfg(target_arch = "wasm32")]
fn run(future: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(future);
}

/// Native builds (unit tests) have no event loop: effects must complete
/// immediately, which holds for the mock provider with zero latency.
#[cfg(not(target_arch = "wasm32"))]
fn run(future: impl Future<Output = ()> + 'static) {
    block_on(future);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn block_on<T>(future: impl Future<Output = T>) -> T {
    use std::task::{Context, Poll, Waker};

    let mut future = std::pin::pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("native tests require immediately ready futures"),
    }
}

/// The deadline passed before the future completed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elapsed;

/// Completes with the future's output, or with [`Elapsed`] once `ms` have passed.
/// On timeout the future is dropped, which cancels it. The future is polled first, so
/// one that is already ready always wins (also on native builds, where `sleep` is instant).
pub async fn timeout<T>(ms: u32, future: impl Future<Output = T>) -> Result<T, Elapsed> {
    let mut future = pin!(future);
    let mut deadline = pin!(sleep(ms));
    poll_fn(move |cx| match future.as_mut().poll(cx) {
        Poll::Ready(value) => Poll::Ready(Ok(value)),
        Poll::Pending => deadline.as_mut().poll(cx).map(|()| Err(Elapsed)),
    })
    .await
}

#[cfg(target_arch = "wasm32")]
pub async fn sleep(ms: u32) {
    if ms == 0 {
        return;
    }
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        let scheduled = web_sys::window().is_some_and(|window| {
            window
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms as i32)
                .is_ok()
        });
        if !scheduled {
            let _ = resolve.call0(&wasm_bindgen::JsValue::NULL);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn sleep(_ms: u32) {}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::future::{pending, ready};

    use super::*;

    #[test]
    fn a_ready_future_wins_over_the_deadline() {
        assert_eq!(block_on(timeout(10, ready(7))), Ok(7));
    }

    #[test]
    fn a_pending_future_is_cut_off_by_the_deadline() {
        assert_eq!(block_on(timeout(10, pending::<()>())), Err(Elapsed));
    }
}
