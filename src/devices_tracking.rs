use std::{ops::Deref, os::fd::AsRawFd};

use mio::{event::Source, unix::SourceFd};

/// Wrapper for udev::MonitorSocket supporting mio::event::Source
pub struct UDevMonitorSocket {
    socket: udev::MonitorSocket
}

impl From<udev::MonitorSocket> for UDevMonitorSocket {
    fn from(value: udev::MonitorSocket) -> Self {
        UDevMonitorSocket { socket: value }
    }
}

impl Deref for UDevMonitorSocket {
    type Target = udev::MonitorSocket;

    fn deref(&self) -> &Self::Target {
        &self.socket
    }
}

impl Source for UDevMonitorSocket {
    fn register(
        &mut self,
        registry: &mio::Registry,
        token: mio::Token,
        interests: mio::Interest,
    ) -> std::io::Result<()> {
        SourceFd(&self.as_raw_fd()).register(registry, token, interests)
    }

    fn reregister(
        &mut self,
        registry: &mio::Registry,
        token: mio::Token,
        interests: mio::Interest,
    ) -> std::io::Result<()> {
        SourceFd(&self.as_raw_fd()).reregister(registry, token, interests)
    }

    fn deregister(&mut self, registry: &mio::Registry) -> std::io::Result<()> {
        SourceFd(&self.as_raw_fd()).deregister(registry)
    }
}