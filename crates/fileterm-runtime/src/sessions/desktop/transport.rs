use std::{
    io,
    pin::Pin,
    task::{Context, Poll},
};

use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
};

use crate::sessions::ssh::DesktopForward;

pub(super) enum DesktopStream {
    Tcp(TcpStream, Option<super::latency::Sampler>),
    Ssh(Box<DesktopForward>),
}

impl AsyncRead for DesktopStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match &mut *self {
            Self::Tcp(stream, sample) => {
                let result = Pin::new(&mut *stream).poll_read(cx, buffer);
                if result.is_ready() {
                    if let Some(sample) = sample {
                        sample.observe(stream);
                    }
                }
                result
            }
            Self::Ssh(forward) => Pin::new(&mut forward.stream).poll_read(cx, buffer),
        }
    }
}

impl AsyncWrite for DesktopStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        match &mut *self {
            Self::Tcp(stream, _) => Pin::new(stream).poll_write(cx, buffer),
            Self::Ssh(forward) => Pin::new(&mut forward.stream).poll_write(cx, buffer),
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut *self {
            Self::Tcp(stream, _) => Pin::new(stream).poll_flush(cx),
            Self::Ssh(forward) => Pin::new(&mut forward.stream).poll_flush(cx),
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut *self {
            Self::Tcp(stream, _) => Pin::new(stream).poll_shutdown(cx),
            Self::Ssh(forward) => Pin::new(&mut forward.stream).poll_shutdown(cx),
        }
    }
}
