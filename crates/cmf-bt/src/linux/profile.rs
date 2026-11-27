//! BlueZ `org.bluez.Profile1` object. BlueZ calls `NewConnection` with the
//! RFCOMM socket fd once `Device1.ConnectProfile` brings the channel up.

use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::sync::mpsc::Sender;
use std::sync::Mutex;

use zbus::zvariant::{self, OwnedObjectPath, OwnedValue};

pub struct Profile {
    pub fds: Mutex<Sender<OwnedFd>>,
}

#[zbus::interface(name = "org.bluez.Profile1")]
impl Profile {
    fn new_connection(
        &self,
        _device: OwnedObjectPath,
        fd: zvariant::OwnedFd,
        _properties: HashMap<String, OwnedValue>,
    ) {
        let _ = self.fds.lock().unwrap().send(fd.into());
    }

    fn request_disconnection(&self, _device: OwnedObjectPath) {}

    fn release(&self) {}
}
