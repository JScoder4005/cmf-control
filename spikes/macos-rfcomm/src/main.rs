//! THROWAWAY SPIKE: prove Rust can open the CMF Buds Pro 2 RFCOMM channel on macOS
//! through IOBluetooth, send a battery request and see a reply.
//!
//! Mirrors `cmf_control/bt/session_macos.py` connect(). Everything runs on the main
//! thread: IOBluetooth only delivers delegate callbacks to the main run loop.
//!
//! Usage: cargo run -p macos-rfcomm [-- AA:BB:CC:DD:EE:FF]

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("macOS only");
}

#[cfg(target_os = "macos")]
fn main() {
    mac::run();
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;
    use std::ffi::{c_int, c_void};
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
    use objc2::{define_class, msg_send, AllocAnyThread};
    use objc2_foundation::{NSDate, NSRunLoop, NSString};
    use objc2_io_bluetooth::{
        IOBluetoothDevice, IOBluetoothRFCOMMChannel, IOBluetoothRFCOMMChannelDelegate,
        IOBluetoothSDPUUID,
    };

    const DEFAULT_MAC: &str = "2C:BE:EE:F0:00:3C";
    // aeac4a03-dff5-498f-843a-34487cf133eb
    const NOTHING_UUID: [u8; 16] = [
        0xae, 0xac, 0x4a, 0x03, 0xdf, 0xf5, 0x49, 0x8f, 0x84, 0x3a, 0x34, 0x48, 0x7c, 0xf1,
        0x33, 0xeb,
    ];
    const PHASE_TIMEOUT: Duration = Duration::from_secs(5);

    #[derive(Default)]
    struct State {
        sdp_status: Option<c_int>,
        open_status: Option<c_int>,
        closed: bool,
        rx: Vec<u8>,
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::new(State::default());
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "CmfSpikeDelegate"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl IOBluetoothRFCOMMChannelDelegate for Delegate {
            #[unsafe(method(rfcommChannelData:data:length:))]
            unsafe fn rfcomm_data(
                &self,
                _ch: Option<&IOBluetoothRFCOMMChannel>,
                ptr: *mut c_void,
                len: usize,
            ) {
                let bytes = std::slice::from_raw_parts(ptr as *const u8, len);
                println!("rx {} bytes: {}", len, hex(bytes));
                STATE.with(|s| s.borrow_mut().rx.extend_from_slice(bytes));
            }

            #[unsafe(method(rfcommChannelOpenComplete:status:))]
            unsafe fn rfcomm_open(&self, _ch: Option<&IOBluetoothRFCOMMChannel>, status: c_int) {
                STATE.with(|s| s.borrow_mut().open_status = Some(status));
            }

            #[unsafe(method(rfcommChannelClosed:))]
            unsafe fn rfcomm_closed(&self, _ch: Option<&IOBluetoothRFCOMMChannel>) {
                println!("channel closed");
                STATE.with(|s| s.borrow_mut().closed = true);
            }
        }

        // IOBluetoothDeviceAsyncCallbacks is an informal protocol.
        impl Delegate {
            #[unsafe(method(sdpQueryComplete:status:))]
            fn sdp_complete(&self, _device: Option<&IOBluetoothDevice>, status: c_int) {
                STATE.with(|s| s.borrow_mut().sdp_status = Some(status));
            }
        }
    );

    impl Delegate {
        fn new() -> Retained<Self> {
            let this = Self::alloc().set_ivars(());
            unsafe { msg_send![super(this), init] }
        }
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    fn pump(secs: f64) {
        let until = NSDate::dateWithTimeIntervalSinceNow(secs);
        NSRunLoop::currentRunLoop().runUntilDate(&until);
    }

    fn wait_for(what: &str, get: impl Fn(&State) -> Option<c_int>) -> c_int {
        let deadline = Instant::now() + PHASE_TIMEOUT;
        loop {
            if let Some(v) = STATE.with(|s| get(&s.borrow())) {
                return v;
            }
            if Instant::now() > deadline {
                panic!("timed out waiting for {what}");
            }
            pump(0.05);
        }
    }

    /// Hand-built battery request (cmf-core does not exist yet):
    /// SOF, ctrl=0x0160 (crc|multiframe|device 1), cmd=0xC007, len=0, fsn=0, crc16/ARC.
    fn battery_request() -> Vec<u8> {
        let mut b = vec![0x55, 0x60, 0x01, 0x07, 0xC0, 0x00, 0x00, 0x00];
        let mut crc: u16 = 0xFFFF;
        for &byte in &b {
            crc ^= byte as u16;
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xA001 } else { crc >> 1 };
            }
        }
        b.extend_from_slice(&crc.to_le_bytes());
        b
    }

    extern "C" {
        fn dup2(src: c_int, dst: c_int) -> c_int;
    }

    /// When launched as an .app there is no terminal; send stdout/stderr to a file.
    fn redirect_output() {
        use std::os::fd::IntoRawFd;
        if let Ok(path) = std::env::var("CMF_SPIKE_LOG") {
            let fd = std::fs::File::create(path).expect("log file").into_raw_fd();
            unsafe {
                dup2(fd, 1);
                dup2(fd, 2);
            }
        }
    }

    pub fn run() {
        redirect_output();
        let mac = std::env::args().nth(1).unwrap_or_else(|| DEFAULT_MAC.to_string());
        let delegate = Delegate::new();
        let delegate_obj: &AnyObject = &delegate;

        let device = unsafe { IOBluetoothDevice::deviceWithAddressString(Some(&NSString::from_str(&mac))) }
            .unwrap_or_else(|| panic!("device {mac} not found by IOBluetooth"));
        let connected = unsafe { device.isConnected() };
        println!("device {mac} connected={connected}");
        if !connected {
            panic!("buds not connected: connect them in System Settings first");
        }

        let rc = unsafe { device.performSDPQuery(Some(delegate_obj)) };
        println!("performSDPQuery rc={rc:#x}");
        let sdp = wait_for("SDP", |s| s.sdp_status);
        println!("sdp complete status={sdp:#x}");

        let uuid = unsafe {
            IOBluetoothSDPUUID::uuidWithBytes_length(NOTHING_UUID.as_ptr() as *const c_void, 16)
        }
        .expect("uuid");
        let record = unsafe { device.getServiceRecordForUUID(Some(&uuid)) }
            .expect("no SDP record for Nothing UUID");
        let mut channel_id: u8 = 0;
        let rc = unsafe { record.getRFCOMMChannelID(&mut channel_id) };
        assert_eq!(rc, 0, "getRFCOMMChannelID failed rc={rc:#x}");
        println!("rfcomm channel id={channel_id}");

        let mut channel: Option<Retained<IOBluetoothRFCOMMChannel>> = None;
        let rc = unsafe {
            device.openRFCOMMChannelAsync_withChannelID_delegate(
                Some(&mut channel),
                channel_id,
                Some(delegate_obj),
            )
        };
        assert_eq!(rc, 0, "openRFCOMMChannelAsync rc={rc:#x}");
        let open = wait_for("RFCOMM open", |s| s.open_status);
        assert_eq!(open, 0, "RFCOMM open failed status={open:#x}");
        let channel = channel.expect("channel handle");
        println!("channel open id={channel_id}");

        let mut req = battery_request();
        println!("tx {}", hex(&req));
        let rc = unsafe { channel.writeSync_length(req.as_mut_ptr() as *mut c_void, req.len() as u16) };
        assert_eq!(rc, 0, "writeSync rc={rc:#x}");

        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            pump(0.05);
        }

        let rx = STATE.with(|s| s.borrow().rx.clone());
        unsafe { channel.closeChannel() };
        pump(0.2);
        if rx.first() == Some(&0x55) {
            println!("PASS: reply frame received ({} bytes)", rx.len());
        } else {
            println!("FAIL: no reply frame (rx={})", hex(&rx));
            std::process::exit(1);
        }
    }
}
