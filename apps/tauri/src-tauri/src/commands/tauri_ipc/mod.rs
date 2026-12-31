mod ai;
mod core;
mod desktop;
mod desktop_media;
mod profiles_and_local;
mod workspace;

pub use ai::*;
pub use core::*;
pub use desktop::*;
pub use desktop_media::*;
pub use profiles_and_local::*;
pub use workspace::*;

fn stream_channel<T: serde::Serialize + Send + Sync + 'static>(
    channel: tauri::ipc::Channel<T>,
) -> crate::runtime::StreamChannel<T> {
    crate::runtime::StreamChannel::from_callback(channel.id(), move |payload| {
        channel.send(payload).map_err(|error| error.to_string())
    })
}
