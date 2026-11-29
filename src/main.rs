mod tracked_device;
mod devices_tracking;
mod rule;
mod action;

use std::{collections::{HashMap, LinkedList}, error::Error, io::ErrorKind, path::PathBuf, rc::Rc};
use evdev::{EventType, InputEvent, KeyCode, enumerate as enumerate_devices};
use mio::{Events, Interest, Poll, Token};
use rustix::{fs::{major, minor}, io::Errno};
use udev::{Event as UDevEvent, EventType as UDevEventType, MonitorBuilder};

use crate::{
    action::Action,
    devices_tracking::UDevMonitorSocket,
    tracked_device::TrackedDevice,
    rule::Rule
};

const EVENTS_CAPACITY: usize = 128;


fn is_event_devnum(devnum: u64) -> bool {
    major(devnum) == 13 && minor(devnum) >= 64
}

fn is_evdev_event(udev_event: &UDevEvent) -> bool {
    udev_event
        .devnum()
        .map(is_event_devnum)
        .unwrap_or(false)
}

fn is_key_press_event(evdev_event: &InputEvent) -> bool {
    evdev_event.event_type() == EventType::KEY && evdev_event.value() == 1
}


struct TokenFactory {
    next_token_number: usize,
}

impl Default for TokenFactory {
    fn default() -> Self {
        Self { next_token_number: 0 }
    }
}

impl TokenFactory {
    pub fn get_new_token(&mut self) -> Token {
        let result = Token(self.next_token_number);
        self.next_token_number += 1;
        result
    }
}


struct TestRule {
    keys: Vec<KeyCode>
}

impl TestRule {
    pub fn new() -> Self {
        Self {
            keys: vec![KeyCode::new(310), KeyCode::new(311)]
        }
    }
}

impl Rule for TestRule {
    fn applies_to_device(&self, device: &evdev::Device) -> bool {
        true
    }

    fn is_all_chord_keys_are_pressed(&self, pressed_keys: &evdev::AttributeSetRef<KeyCode>) -> bool {
        self.keys.iter().all(|key_code| pressed_keys.contains(*key_code))
    }

    fn is_no_other_buttons_pressed(&self, pressed_keys: &evdev::AttributeSetRef<KeyCode>) -> bool {
        pressed_keys.iter().all(|key_code| self.keys.contains(&key_code))
    }
    
    fn check_device_state(&self, device_state: &evdev::DeviceState) -> bool {
        let Some(keys_state) = device_state.key_vals() else {
            return false;
        };

        self.is_all_chord_keys_are_pressed(keys_state) && self.is_no_other_buttons_pressed(keys_state)
    }
}


struct TestAction {}

impl Action for TestAction {
    fn perform(&self, device: &evdev::Device) {
        println!("Event occured at {:?}", device.physical_path());
    }
}


fn main() -> Result<(), Box<dyn Error>> {
    let mut rules: LinkedList<(Rc<dyn rule::Rule>, Rc<dyn action::Action>)> = LinkedList::default();
    rules.push_back((Rc::new(TestRule::new()), Rc::new(TestAction {})));
    
    let mut poll = Poll::new()?;
    let mut events = Events::with_capacity(EVENTS_CAPACITY);

    let mut token_factory = TokenFactory::default();

    
    let mut udev_socket: UDevMonitorSocket = MonitorBuilder::new()?
        .match_subsystem("input")?
        .listen()?
        .into();

    let udev_token = token_factory.get_new_token();
    
    poll.registry()
        .register(&mut udev_socket, udev_token, Interest::READABLE)?;

    
    let mut tracked_devices: HashMap<Token, TrackedDevice> = HashMap::default();
    let mut devices_tokens: HashMap<PathBuf, Token> = HashMap::default();
    
    for (device_path, _device) in enumerate_devices() {
        let mut device = TrackedDevice::try_new(device_path.as_ref(), rules.iter())?;

        if device.has_no_rules() { continue; }
        
        println!("[evdev] added new device at {:?}", device_path);
        
        let token = token_factory.get_new_token();

        poll
            .registry()
            .register(&mut device, token, Interest::READABLE)?;
        
        tracked_devices.insert(token, device);
        devices_tokens.insert(device_path, token);
    }
    
    loop {
        poll.poll(&mut events, None)?;
        
        for event in events.iter() {
            let event_token = event.token();
            
            if event_token == udev_token {
                for udev_event in udev_socket.iter().filter(is_evdev_event) {
                    match udev_event.event_type() {
                        UDevEventType::Add => {
                            let Some(event_device_dev_path) = udev_event.devnode() else { continue };

                            let mut device = match TrackedDevice::try_new(event_device_dev_path, rules.iter()) {
                                Ok(device) => device,
                                Err(error) if error.kind() == ErrorKind::PermissionDenied => continue, // skip inaccessable devices
                                Err(error) => return Err(Box::from(error)),
                            };
                                                
                            if device.has_no_rules() { continue; }
                            
                            let token = token_factory.get_new_token();

                            poll
                                .registry()
                                .register(&mut device, token, Interest::READABLE)?;
                            
                            tracked_devices.insert(token, device);
                            devices_tokens.insert(event_device_dev_path.to_path_buf(), token);

                            println!("[udev] added new device at {:?}", udev_event.devnode());
                        },
                        UDevEventType::Remove => {
                            let Some(event_device_dev_path) = udev_event.devnode() else { continue };
                            
                            let Some(event_device_token) = devices_tokens.remove(event_device_dev_path) else { continue };
                            tracked_devices.remove(&event_device_token);
                            
                            println!("[udev] removed a device at {:?}", udev_event.devnode());
                        },
                        _ => {}
                    }
                }
            }
            else if let Some(tracked_device) = tracked_devices.get_mut(&event_token) {
                let has_button_press = match tracked_device.fetch_events() {
                    Ok(device_events) => {
                        // Consume all events to update cached state and check if any key event happened
                        device_events
                            .into_iter()
                            .fold(false, |acc, device_event| acc | is_key_press_event(&device_event))
                    },
                    Err(error) if Errno::from_io_error(&error) == Some(Errno::NODEV) => { continue }, // Let udev process the disconnection
                    Err(error) if error.kind() == ErrorKind::WouldBlock => continue,
                    Err(error) => return Err(Box::from(error))
                };

                if !has_button_press { continue; }

                tracked_device.check_rules()
                    .for_each(|(_rule, action)| action.perform(tracked_device));
            }
        }
    }
}
