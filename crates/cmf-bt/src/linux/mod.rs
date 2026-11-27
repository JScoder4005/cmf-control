//! Linux backend: BlueZ over D-Bus (zbus), mirroring `cmf_control/bt/session.py`.
//!
//! Flow: serve a Profile1 object → ProfileManager1.RegisterProfile(uuid) →
//! Device1.ConnectProfile(uuid) → BlueZ hands the RFCOMM fd to NewConnection.

mod profile;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::sync::mpsc::{self, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use cmf_core::constants::{CONNECT_TIMEOUT_MS, NOTHING_UUID};
use socket2::Socket;
use zbus::blocking::fdo::ObjectManagerProxy;
use zbus::blocking::Connection;
use zbus::fdo::ManagedObjects;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

use crate::device::{is_cmf_device, BtDevice};
use crate::error::BtError;
use crate::link::{Link, LinkEvent};
use crate::session::Session;
use profile::Profile;

const BLUEZ: &str = "org.bluez";
const DEVICE_IFACE: &str = "org.bluez.Device1";
const PROFILE_MANAGER_IFACE: &str = "org.bluez.ProfileManager1";
const REGISTER_ATTEMPTS: u32 = 3;
const STALE_PROFILE_WAIT: Duration = Duration::from_secs(3);

impl From<zbus::Error> for BtError {
    fn from(e: zbus::Error) -> Self {
        BtError::Os(e.to_string())
    }
}

impl From<zbus::zvariant::Error> for BtError {
    fn from(e: zbus::zvariant::Error) -> Self {
        BtError::Os(e.to_string())
    }
}

impl From<zbus::fdo::Error> for BtError {
    fn from(e: zbus::fdo::Error) -> Self {
        BtError::Os(e.to_string())
    }
}

fn profile_path() -> String {
    format!("/org/cmfcontrol/profile_{}", std::process::id())
}

fn managed_objects(conn: &Connection) -> Result<ManagedObjects, BtError> {
    let om = ObjectManagerProxy::builder(conn).destination(BLUEZ)?.path("/")?.build()?;
    Ok(om.get_managed_objects()?)
}

fn prop<'a>(props: &'a HashMap<String, OwnedValue>, key: &str) -> Option<&'a Value<'static>> {
    props.get(key).map(|v| &**v)
}

fn prop_str(props: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    match prop(props, key)? {
        Value::Str(s) => Some(s.to_string()),
        _ => None,
    }
}

type Props = HashMap<String, OwnedValue>;

/// (object path, Device1 properties) of every BlueZ device.
fn devices(conn: &Connection) -> Result<Vec<(OwnedObjectPath, Props)>, BtError> {
    Ok(managed_objects(conn)?
        .into_iter()
        .filter_map(|(path, mut ifaces)| {
            let props = ifaces.iter_mut().find(|(name, _)| name.as_str() == DEVICE_IFACE)?;
            Some((path, std::mem::take(props.1)))
        })
        .collect())
}

fn device_path(conn: &Connection, address: &str) -> Result<OwnedObjectPath, BtError> {
    devices(conn)?
        .into_iter()
        .find(|(_, props)| prop_str(props, "Address").is_some_and(|a| a.eq_ignore_ascii_case(address)))
        .map(|(path, _)| path)
        .ok_or_else(|| BtError::DeviceNotFound(format!("{address} (pair it first)")))
}

fn register_profile(conn: &Connection, path: &str) -> Result<(), BtError> {
    let opts: HashMap<&str, Value> = HashMap::from([
        ("Name", Value::from("CMF Control")),
        ("Role", Value::from("client")),
        ("AutoConnect", Value::from(false)),
    ]);
    let path = ObjectPath::try_from(path)?;
    for attempt in 1..=REGISTER_ATTEMPTS {
        let _ = unregister_profile(conn, &path);
        match conn.call_method(Some(BLUEZ), "/org/bluez", Some(PROFILE_MANAGER_IFACE), "RegisterProfile", &(&path, NOTHING_UUID, &opts)) {
            Ok(_) => return Ok(()),
            Err(e) => {
                let msg = e.to_string();
                // Stale registration from a previous process: wait for BlueZ to drop it.
                let stale = msg.contains("AlreadyExists") || msg.contains("NotPermitted");
                if !stale || attempt == REGISTER_ATTEMPTS {
                    return Err(e.into());
                }
                thread::sleep(STALE_PROFILE_WAIT);
            }
        }
    }
    unreachable!()
}

fn unregister_profile(conn: &Connection, path: &ObjectPath) -> Result<(), BtError> {
    conn.call_method(Some(BLUEZ), "/org/bluez", Some(PROFILE_MANAGER_IFACE), "UnregisterProfile", &(path,))?;
    Ok(())
}

pub fn connect(address: &str) -> Result<Session, BtError> {
    let conn = Connection::system()?;
    let path = profile_path();
    let (fd_tx, fd_rx) = mpsc::channel();
    conn.object_server().at(path.as_str(), Profile { fds: Mutex::new(fd_tx) })?;

    let teardown = |conn: &Connection| {
        if let Ok(p) = ObjectPath::try_from(path.as_str()) {
            let _ = unregister_profile(conn, &p);
        }
        let _ = conn.object_server().remove::<Profile, _>(path.as_str());
    };

    let result = (|| {
        register_profile(&conn, &path)?;
        let device = device_path(&conn, address)?;
        // ConnectProfile only returns after the profile handshake (or a long D-Bus
        // timeout); NewConnection carries what we need, so don't wait for the reply.
        let c = conn.clone();
        thread::spawn(move || {
            let _ = c.call_method(Some(BLUEZ), device.as_str(), Some(DEVICE_IFACE), "ConnectProfile", &(NOTHING_UUID,));
        });
        fd_rx
            .recv_timeout(Duration::from_millis(CONNECT_TIMEOUT_MS))
            .map_err(|_| BtError::Timeout("BlueZ NewConnection (are the buds connected?)"))
    })();

    let fd = match result {
        Ok(fd) => fd,
        Err(e) => {
            teardown(&conn);
            return Err(e);
        }
    };
    let (link, events) = LinuxLink::start(fd, conn, path)?;
    Ok(Session::new(Box::new(link), events))
}

struct LinuxLink {
    socket: Socket,
    conn: Connection,
    profile_path: String,
}

impl LinuxLink {
    fn start(fd: OwnedFd, conn: Connection, profile_path: String) -> Result<(Self, mpsc::Receiver<LinkEvent>), BtError> {
        let socket = Socket::from(fd);
        let reader = socket.try_clone().map_err(|e| BtError::Os(e.to_string()))?;
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("cmf-bt-rfcomm".into())
            .spawn(move || read_loop(reader, tx))
            .map_err(|e| BtError::Os(e.to_string()))?;
        Ok((LinuxLink { socket, conn, profile_path }, rx))
    }
}

fn read_loop(mut socket: Socket, tx: Sender<LinkEvent>) {
    let mut buf = [0u8; 512];
    loop {
        match socket.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if tx.send(LinkEvent::Data(buf[..n].to_vec())).is_err() {
                    return;
                }
            }
        }
    }
    let _ = tx.send(LinkEvent::Closed);
}

impl Link for LinuxLink {
    fn write(&self, bytes: &[u8]) -> Result<(), BtError> {
        (&self.socket).write_all(bytes).map_err(|e| BtError::Os(format!("RFCOMM write failed: {e}")))
    }

    fn close(&self) {
        let _ = self.socket.shutdown(std::net::Shutdown::Both);
        if let Ok(p) = ObjectPath::try_from(self.profile_path.as_str()) {
            let _ = unregister_profile(&self.conn, &p);
        }
        let _ = self.conn.object_server().remove::<Profile, _>(self.profile_path.as_str());
    }
}

/// All paired devices, CMF or not.
pub fn paired_devices() -> Result<Vec<BtDevice>, BtError> {
    let conn = Connection::system()?;
    Ok(devices(&conn)?
        .into_iter()
        .filter(|(_, p)| matches!(prop(p, "Paired"), Some(Value::Bool(true))))
        .filter_map(|(_, p)| {
            let address = prop_str(&p, "Address")?;
            let name = prop_str(&p, "Alias").or_else(|| prop_str(&p, "Name")).unwrap_or_default();
            Some(BtDevice { address, name })
        })
        .collect())
}

pub fn scan() -> Result<Vec<BtDevice>, BtError> {
    Ok(paired_devices()?.into_iter().filter(|d| is_cmf_device(&d.name, &d.address)).collect())
}

/// `Device1.RSSI` in dBm; BlueZ only reports it while it has a fresh reading.
pub fn rssi(address: &str) -> Option<i16> {
    let conn = Connection::system().ok()?;
    let (_, props) = devices(&conn)
        .ok()?
        .into_iter()
        .find(|(_, p)| prop_str(p, "Address").is_some_and(|a| a.eq_ignore_ascii_case(address)))?;
    match prop(&props, "RSSI")? {
        Value::I16(v) => Some(*v),
        _ => None,
    }
}

/// No run loop to pump on Linux; kept so callers can share code with macOS.
pub fn pump(secs: f64) {
    thread::sleep(Duration::from_secs_f64(secs));
}
