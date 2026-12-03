//! macOS backend: IOBluetooth RFCOMM via objc2. Flow verified by
//! `spikes/macos-rfcomm` (see FINDINGS.md). The host process needs
//! `NSBluetoothAlwaysUsageDescription` in its Info.plist or TCC kills it.

mod delegate;
mod main_thread;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use cmf_core::constants::CONNECT_TIMEOUT_MS;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::NSString;
use objc2_io_bluetooth::{IOBluetoothDevice, IOBluetoothRFCOMMChannel, IOBluetoothSDPUUID};

use crate::device::{is_cmf_device, BtDevice};
use crate::error::BtError;
use crate::link::Link;
use crate::session::Session;
use delegate::{Delegate, Setup};
pub use main_thread::pump;
use main_thread::{run_on_main, wait};

/// aeac4a03-dff5-498f-843a-34487cf133eb (`cmf_core::constants::NOTHING_UUID`)
const NOTHING_UUID_BYTES: [u8; 16] = [
    0xae, 0xac, 0x4a, 0x03, 0xdf, 0xf5, 0x49, 0x8f, 0x84, 0x3a, 0x34, 0x48, 0x7c, 0xf1, 0x33, 0xeb,
];
/// rawRSSI value meaning "not available".
const RSSI_UNAVAILABLE: i8 = 127;
/// rawRSSI returns 0 for connected CMF buds (seen on real hardware, 2026-11-28);
/// 0 dBm is not a real reading, so it is treated as unavailable too.
const RSSI_BOGUS: i8 = 0;

struct Conn {
    device: Retained<IOBluetoothDevice>,
    delegate: Retained<Delegate>,
    channel: Option<Retained<IOBluetoothRFCOMMChannel>>,
}

thread_local! {
    // Only ever touched on the main thread (inside run_on_main closures).
    static CONNS: RefCell<HashMap<u64, Conn>> = RefCell::new(HashMap::new());
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn with_conn<R>(id: u64, f: impl FnOnce(&mut Conn) -> R) -> Option<R> {
    CONNS.with(|c| c.borrow_mut().get_mut(&id).map(f))
}

fn drop_conn(id: u64) {
    CONNS.with(|c| c.borrow_mut().remove(&id));
}

fn lookup(address: &str) -> Option<Retained<IOBluetoothDevice>> {
    unsafe { IOBluetoothDevice::deviceWithAddressString(Some(&NSString::from_str(address))) }
}

/// The first IOBluetooth call initialises `IOBluetoothCoreBluetoothCoordinator`,
/// which blocks on a semaphore signalled via the main queue. Done on the main
/// thread (e.g. in an app's setup) that deadlocks, so it is done once from the
/// calling thread when that isn't main. Seen in the Tauri app, 2026-11-30.
fn warm_up() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if !main_thread::on_main_thread() {
        ONCE.call_once(|| {
            let _ = unsafe { IOBluetoothDevice::pairedDevices() };
        });
    }
}

pub fn connect(address: &str) -> Result<Session, BtError> {
    warm_up();
    let timeout = Duration::from_millis(CONNECT_TIMEOUT_MS);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let (setup_tx, setup_rx) = mpsc::channel();
    let (link_tx, link_rx) = mpsc::channel();
    let address = address.to_uppercase();

    run_on_main(|| -> Result<(), BtError> {
        let device = lookup(&address).ok_or_else(|| BtError::DeviceNotFound(address.clone()))?;
        if !unsafe { device.isConnected() } {
            return Err(BtError::Os(format!(
                "{address} is not connected (connect the buds in System Settings first)"
            )));
        }
        let delegate = Delegate::new(setup_tx, link_tx);
        let target: &AnyObject = &delegate;
        let rc = unsafe { device.performSDPQuery(Some(target)) };
        if rc != 0 {
            return Err(BtError::Os(format!("performSDPQuery failed: {rc:#x}")));
        }
        CONNS.with(|c| c.borrow_mut().insert(id, Conn { device, delegate, channel: None }));
        Ok(())
    })?;

    let result = (|| {
        match wait(&setup_rx, timeout, "SDP query")? {
            Setup::SdpComplete(0) => {}
            other => return Err(BtError::Os(format!("SDP query failed: {other:?}"))),
        }
        run_on_main(|| open_channel(id))?;
        match wait(&setup_rx, timeout, "RFCOMM open")? {
            Setup::ChannelOpen(0) => Ok(()),
            other => Err(BtError::Os(format!("RFCOMM open failed: {other:?}"))),
        }
    })();
    if let Err(e) = result {
        run_on_main(|| close_conn(id));
        return Err(e);
    }
    Ok(Session::new(Box::new(MacLink { id }), link_rx))
}

/// Main thread: find the RFCOMM channel id from SDP and start opening it.
fn open_channel(id: u64) -> Result<(), BtError> {
    with_conn(id, |conn| {
        let uuid = unsafe {
            IOBluetoothSDPUUID::uuidWithBytes_length(NOTHING_UUID_BYTES.as_ptr() as *const c_void, 16)
        }
        .ok_or_else(|| BtError::Os("bad service UUID".into()))?;
        let record = unsafe { conn.device.getServiceRecordForUUID(Some(&uuid)) }
            .ok_or_else(|| BtError::Os("buds do not advertise the CMF RFCOMM service".into()))?;
        let mut channel_id = 0u8;
        let rc = unsafe { record.getRFCOMMChannelID(&mut channel_id) };
        if rc != 0 {
            return Err(BtError::Os(format!("no RFCOMM channel id: {rc:#x}")));
        }
        let target: &AnyObject = &conn.delegate;
        let mut channel = None;
        let rc = unsafe {
            conn.device
                .openRFCOMMChannelAsync_withChannelID_delegate(Some(&mut channel), channel_id, Some(target))
        };
        if rc != 0 {
            return Err(BtError::Os(format!("openRFCOMMChannelAsync failed: {rc:#x}")));
        }
        conn.channel = channel;
        Ok(())
    })
    .unwrap_or(Err(BtError::NotConnected))
}

/// Main thread: close the channel (fires rfcommChannelClosed) and forget it.
fn close_conn(id: u64) {
    with_conn(id, |conn| {
        if let Some(ch) = conn.channel.take() {
            unsafe { ch.closeChannel() };
        }
    });
    drop_conn(id);
}

struct MacLink {
    id: u64,
}

impl Link for MacLink {
    fn write(&self, bytes: &[u8]) -> Result<(), BtError> {
        let mut buf = bytes.to_vec();
        let id = self.id;
        run_on_main(move || {
            with_conn(id, |conn| {
                let ch = conn.channel.as_ref().ok_or(BtError::NotConnected)?;
                let rc = unsafe { ch.writeSync_length(buf.as_mut_ptr() as *mut c_void, buf.len() as u16) };
                if rc == 0 {
                    Ok(())
                } else {
                    Err(BtError::Os(format!("RFCOMM write failed: {rc:#x}")))
                }
            })
            .unwrap_or(Err(BtError::NotConnected))
        })
    }

    fn close(&self) {
        let id = self.id;
        run_on_main(move || close_conn(id));
    }
}

/// All paired devices, CMF or not. A plain query with no callbacks, so it runs
/// on the calling thread (never blocks the main thread). Call it off the main
/// thread in GUI apps: see `warm_up`.
pub fn paired_devices() -> Result<Vec<BtDevice>, BtError> {
    warm_up();
    let Some(list) = (unsafe { IOBluetoothDevice::pairedDevices() }) else {
        return Ok(Vec::new());
    };
    Ok(list
        .iter()
        .filter_map(|obj| {
            let dev = obj.downcast_ref::<IOBluetoothDevice>()?;
            let address = unsafe { dev.addressString() }?.to_string().replace('-', ":").to_uppercase();
            let name = unsafe { dev.name() }.to_string();
            Some(BtDevice { address, name })
        })
        .collect())
}

pub fn scan() -> Result<Vec<BtDevice>, BtError> {
    Ok(paired_devices()?.into_iter().filter(|d| is_cmf_device(&d.name, &d.address)).collect())
}

/// RSSI of a connected device in dBm, `None` if unavailable.
pub fn rssi(address: &str) -> Option<i16> {
    warm_up();
    let dev = lookup(address)?;
    if !unsafe { dev.isConnected() } {
        return None;
    }
    let v = unsafe { dev.rawRSSI() };
    (v != RSSI_UNAVAILABLE && v != RSSI_BOGUS).then_some(v as i16)
}
