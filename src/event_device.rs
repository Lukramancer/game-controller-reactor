use std::{io, ops::{Deref, DerefMut}, os::fd::AsRawFd, path::Path};

use evdev::Device;
use mio::{Token, event::Source, unix::SourceFd};
use rustix::fs::{Mode, OFlags, open};

/// Wrapper for evdev::Device supporting mio::event::Source
pub struct EventDevice {
    event_device: evdev::Device
}

impl EventDevice {
    pub fn try_new(path: &Path) -> io::Result<Self> {
        let event_device_fd = open(
            path,
            OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::RDONLY,
            Mode::empty()
        )?;
        
        let event_device = Device::from_fd(event_device_fd)?;

        Ok(EventDevice { event_device })
    }
}

impl Deref for EventDevice {
    type Target = evdev::Device;

    fn deref(&self) -> &Self::Target {
        &self.event_device
    }
}

impl DerefMut for EventDevice {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.event_device
    }
}

impl Source for EventDevice {
    fn register(
        &mut self,
        registry: &mio::Registry,
        token: Token,
        interests: mio::Interest,
    ) -> std::io::Result<()> {
        SourceFd(&self.as_raw_fd()).register(registry, token, interests)
    }

    fn reregister(
        &mut self,
        registry: &mio::Registry,
        token: Token,
        interests: mio::Interest,
    ) -> std::io::Result<()> {
        SourceFd(&self.as_raw_fd()).reregister(registry, token, interests)
    }

    fn deregister(&mut self, registry: &mio::Registry) -> std::io::Result<()> {
        SourceFd(&self.as_raw_fd()).deregister(registry)
    }
}