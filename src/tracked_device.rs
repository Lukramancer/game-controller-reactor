use std::{io, ops::{Deref, DerefMut}, os::fd::AsRawFd, path::Path, rc::Rc};

use evdev::{Device, EventType, InputEvent};
use mio::{Token, event::Source, unix::SourceFd};
use rustix::fs::{Mode, OFlags, open};

use crate::{action::Action, rule::Rule};

pub struct TrackedDevice {
    event_device: evdev::Device,
    rules: Vec<(Rc<dyn Rule>, Rc<dyn Action>)>
}

impl TrackedDevice {
    pub fn try_new<'a>(
        path: &Path,
        rules: impl Iterator<Item = &'a(Rc<dyn Rule>, Rc<dyn Action>)>
    ) -> io::Result<Self> {
        let event_device_fd = open(
            path,
            OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::RDONLY,
            Mode::empty()
        )?;
        
        let event_device = Device::from_fd(event_device_fd)?;

        let rules = rules
            .filter(|(rule, _action)| rule.applies_to_device(&event_device))
            .map(|(rule, action)| (rule.clone(), action.clone()))
            .collect();

        Ok(Self { event_device, rules })
    }

    pub fn has_no_rules(&self) -> bool {
        self.rules.is_empty()
    }

    fn is_key_press_event(evdev_event: &InputEvent) -> bool {
        evdev_event.event_type() == EventType::KEY && evdev_event.value() == 1
    }

    /// Consume all events to update cached state and check if any key event happened
    pub fn consume_events(&mut self) -> io::Result<bool> {
        Ok(self.event_device.fetch_events()?
            .into_iter()
            .fold(false, |acc, device_event| acc | Self::is_key_press_event(&device_event)))
    }
    
    pub fn check_rules(&self) -> impl Iterator<Item = &(Rc<dyn Rule>, Rc<dyn Action>)> {
        self.rules.iter()
            .filter(|(rule, _action)| rule.check_device_state(self.cached_state()))
    }
}

impl Deref for TrackedDevice {
    type Target = evdev::Device;

    fn deref(&self) -> &Self::Target {
        &self.event_device
    }
}

impl DerefMut for TrackedDevice {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.event_device
    }
}

impl Source for TrackedDevice {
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