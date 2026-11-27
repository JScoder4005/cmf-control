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

use cmf_core::constants::CLASSIC_MAC;
use cmf_core::crc16;
use cmf_core::features::{anc, bass, battery, custom_eq, eq, firmware, gestures, toggles};
use cmf_core::Message;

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
    let ask = |name: &str, req: Message| -> Result<Message, cmf_bt::BtError> {
        let resp = session.send(req)?;
        let payload_crc = resp.rx_crc == Some(crc16(&resp.payload));
        println!("{name}: cmd={:#06x} payload={} crc_over_payload={payload_crc}", resp.command, hex(&resp.payload));
        Ok(resp)
    };
    println!("  -> {:?}", battery::parse_battery(&ask("battery", battery::battery_request())?.payload)?);
    println!("  -> {:#04x}", anc::parse_anc(&ask("anc", anc::anc_request())?.payload)?);
    println!("  -> {:?}", eq::parse_eq(&ask("eq", eq::eq_request())?.payload).map(eq::preset_name));
    println!("  -> {:?}", custom_eq::parse_custom_eq(&ask("custom_eq", custom_eq::custom_eq_request())?.payload));
    println!("  -> {:?}", bass::parse_bass(&ask("bass", bass::bass_request())?.payload));
    println!("  -> {:?}", toggles::parse_game_mode(&ask("game_mode", toggles::game_mode_request())?.payload));
    println!("  -> {:?}", toggles::parse_in_ear(&ask("in_ear", toggles::in_ear_request())?.payload));
    println!("  -> {:?}", toggles::parse_spatial(&ask("spatial", toggles::spatial_request())?.payload));
    println!("  -> {:?}", gestures::parse_gestures(&ask("gestures", gestures::gestures_request())?.payload));
    println!("  -> {:?}", firmware::parse_firmware(&ask("firmware", firmware::firmware_request())?.payload));
    let rssi = cmf_bt::rssi(address);
    println!("rssi: {rssi:?} {}", cmf_bt::rssi_to_bars(rssi));
    session.close();
    thread::sleep(Duration::from_millis(200));
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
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
