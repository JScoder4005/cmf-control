//! Delegate receiving SDP and RFCOMM callbacks on the main thread and forwarding
//! them over channels.

use std::ffi::{c_int, c_void};
use std::sync::mpsc::Sender;

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, AllocAnyThread, DefinedClass};
use objc2_io_bluetooth::{IOBluetoothDevice, IOBluetoothRFCOMMChannel, IOBluetoothRFCOMMChannelDelegate};

use crate::link::LinkEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setup {
    SdpComplete(c_int),
    ChannelOpen(c_int),
}

pub struct Ivars {
    setup: Sender<Setup>,
    link: Sender<LinkEvent>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "CmfBtDelegate"]
    #[ivars = Ivars]
    pub struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl IOBluetoothRFCOMMChannelDelegate for Delegate {
        #[unsafe(method(rfcommChannelData:data:length:))]
        unsafe fn rfcomm_data(&self, _ch: Option<&IOBluetoothRFCOMMChannel>, ptr: *mut c_void, len: usize) {
            let bytes = std::slice::from_raw_parts(ptr as *const u8, len).to_vec();
            let _ = self.ivars().link.send(LinkEvent::Data(bytes));
        }

        #[unsafe(method(rfcommChannelOpenComplete:status:))]
        unsafe fn rfcomm_open(&self, _ch: Option<&IOBluetoothRFCOMMChannel>, status: c_int) {
            let _ = self.ivars().setup.send(Setup::ChannelOpen(status));
        }

        #[unsafe(method(rfcommChannelClosed:))]
        unsafe fn rfcomm_closed(&self, _ch: Option<&IOBluetoothRFCOMMChannel>) {
            let _ = self.ivars().link.send(LinkEvent::Closed);
        }
    }

    // IOBluetoothDeviceAsyncCallbacks is an informal protocol.
    impl Delegate {
        #[unsafe(method(sdpQueryComplete:status:))]
        fn sdp_complete(&self, _device: Option<&IOBluetoothDevice>, status: c_int) {
            let _ = self.ivars().setup.send(Setup::SdpComplete(status));
        }
    }
);

impl Delegate {
    pub fn new(setup: Sender<Setup>, link: Sender<LinkEvent>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Ivars { setup, link });
        unsafe { msg_send![super(this), init] }
    }
}
