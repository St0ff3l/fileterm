use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
};

use serde::Serialize;

static NEXT_CHANNEL_ID: AtomicU32 = AtomicU32::new(1_000_000);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalOutputDelivery {
    pub tab_id: String,
    pub chunk: String,
    pub delivery_id: u64,
    pub skipped_bytes_before: usize,
}

pub struct StreamChannel<T: Serialize + Send + 'static> {
    id: u32,
    callback: Arc<dyn Fn(T) -> Result<(), String> + Send + Sync>,
}

impl<T: Serialize + Send + 'static> Clone for StreamChannel<T> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            callback: Arc::clone(&self.callback),
        }
    }
}

impl<T: Serialize + Send + 'static> StreamChannel<T> {
    pub fn from_callback<F>(id: u32, callback: F) -> Self
    where
        F: Fn(T) -> Result<(), String> + Send + Sync + 'static,
    {
        Self {
            id,
            callback: Arc::new(callback),
        }
    }

    pub fn allocate_id() -> u32 {
        NEXT_CHANNEL_ID.fetch_add(1, Ordering::Relaxed)
    }

    pub fn from_new_callback<F>(callback: F) -> Self
    where
        F: Fn(T) -> Result<(), String> + Send + Sync + 'static,
    {
        Self::from_callback(Self::allocate_id(), callback)
    }

    #[cfg(test)]
    pub fn from_test_callback<F>(callback: F) -> Self
    where
        F: Fn(T) -> Result<(), String> + Send + Sync + 'static,
    {
        Self::from_new_callback(callback)
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn send(&self, payload: T) -> Result<(), String> {
        (self.callback)(payload)
    }
}
