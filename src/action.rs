use evdev::Device;

pub trait Action {
    fn perform(&self, device: &Device);
}