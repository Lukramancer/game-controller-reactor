use evdev::{AttributeSetRef, Device, DeviceState, KeyCode};

pub trait Rule {
    fn applies_to_device(&self, device: &Device) -> bool;

    fn is_all_chord_keys_are_pressed(&self, pressed_keys: &AttributeSetRef<KeyCode>) -> bool;

    fn is_no_other_buttons_pressed(&self, pressed_keys: &AttributeSetRef<KeyCode>) -> bool;
    
    fn check_device_state(&self, device_state: &DeviceState) -> bool;
}