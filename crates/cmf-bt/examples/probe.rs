//! Hardware check: list paired CMF buds, connect, read battery and RSSI.
//!
//! macOS: run via `examples/run-probe.sh` (needs an .app for the Bluetooth
//! permission). The main thread pumps the run loop like a GUI app would while a
//! worker thread uses the blocking API.
//!
//! Usage: probe [AA:BB:CC:DD:EE:FF]

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use cmf_core::features::battery;
use cmf_core::constants::CLASSIC_MAC;

fn main() {
    redirect_output();
    match cmf_bt::scan() {
        Ok(devs) if devs.is_empty() => println!("scan: no paired CMF devices"),
        Ok(devs) => devs.iter().for_each(|d| println!("scan: {} {}", d.address, d.name)),
        Err(e) => println!("scan error: {e}"),
    }
    let address = std::env::args().nth(1).unwrap_or_else(|| CLASSIC_MAC.to_string());

    let (done_tx, done_rx) = mpsc::channel();
    thread::spawn(move || {
        done_tx.send(probe(&address)).ok();
    });
    let result = loop {
        if let Ok(r) = done_rx.try_recv() {
            break r;
        }
        pump();
    };
    match result {
        Ok(()) => println!("PASS"),
        Err(e) => {
            println!("FAIL: {e}");
            std::process::exit(1);
        }
    }
}

fn probe(address: &str) -> Result<(), cmf_bt::BtError> {
    let t = std::time::Instant::now();
    let session = cmf_bt::connect(address)?;
    println!("connected in {:?}", t.elapsed());
    let resp = session.send(battery::battery_request())?;
    let status = battery::parse_battery(&resp.payload)?;
    println!("battery: {status:?}");
    let rssi = cmf_bt::rssi(address);
    println!("rssi: {rssi:?} {}", cmf_bt::rssi_to_bars(rssi));
    session.close();
    thread::sleep(Duration::from_millis(200));
    Ok(())
}

#[cfg(target_os = "macos")]
fn pump() {
    cmf_bt::pump(0.05);
}

#[cfg(not(target_os = "macos"))]
fn pump() {
    thread::sleep(Duration::from_millis(50));
}

/// When launched as an .app there is no terminal; send output to $CMF_PROBE_LOG.
fn redirect_output() {
    #[cfg(unix)]
    if let Ok(path) = std::env::var("CMF_PROBE_LOG") {
        use std::os::fd::IntoRawFd;
        extern "C" {
            fn dup2(src: i32, dst: i32) -> i32;
        }
        let fd = std::fs::File::create(path).expect("log file").into_raw_fd();
        unsafe {
            dup2(fd, 1);
            dup2(fd, 2);
        }
    }
}
