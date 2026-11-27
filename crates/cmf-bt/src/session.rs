//! Request/response over a `Link`, independent of the OS backend.
//!
//! A reader thread turns `LinkEvent`s into frames. A frame answering the request
//! in flight goes to that request; everything else (battery/ANC notifications,
//! late replies) goes to `subscribe()`rs. One request is in flight at a time.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use cmf_core::constants::RECV_TIMEOUT_MS;
use cmf_core::{FrameReader, Message};

use crate::error::BtError;
use crate::link::{Link, LinkEvent};

pub struct Session {
    inner: Arc<Inner>,
}

struct Inner {
    link: Box<dyn Link>,
    connected: AtomicBool,
    /// Held across a whole round trip; holds the next fsn.
    request_lock: Mutex<u8>,
    /// (request command, reply sender) for the request in flight.
    pending: Mutex<Option<(u16, Sender<Message>)>>,
    subscribers: Mutex<Vec<Sender<Message>>>,
}

impl Session {
    pub fn new(link: Box<dyn Link>, events: Receiver<LinkEvent>) -> Session {
        let inner = Arc::new(Inner {
            link,
            connected: AtomicBool::new(true),
            request_lock: Mutex::new(0),
            pending: Mutex::new(None),
            subscribers: Mutex::new(Vec::new()),
        });
        let reader = inner.clone();
        thread::Builder::new()
            .name("cmf-bt-reader".into())
            .spawn(move || reader.read_loop(events))
            .expect("spawn reader thread");
        Session { inner }
    }

    pub fn send(&self, req: Message) -> Result<Message, BtError> {
        self.send_timeout(req, Duration::from_millis(RECV_TIMEOUT_MS))
    }

    pub fn send_timeout(&self, req: Message, timeout: Duration) -> Result<Message, BtError> {
        let mut fsn = self.inner.request_lock.lock().unwrap();
        if !self.is_connected() {
            return Err(BtError::NotConnected);
        }
        let (tx, rx) = mpsc::channel();
        *self.inner.pending.lock().unwrap() = Some((req.command, tx));
        let result = self
            .inner
            .write_frame(req, &mut fsn)
            .and_then(|_| match rx.recv_timeout(timeout) {
                Ok(msg) => Ok(msg),
                Err(RecvTimeoutError::Timeout) => Err(BtError::Timeout("response")),
                Err(RecvTimeoutError::Disconnected) => Err(BtError::Closed),
            });
        *self.inner.pending.lock().unwrap() = None;
        result
    }

    pub fn send_nowait(&self, req: Message) -> Result<(), BtError> {
        let mut fsn = self.inner.request_lock.lock().unwrap();
        if !self.is_connected() {
            return Err(BtError::NotConnected);
        }
        self.inner.write_frame(req, &mut fsn)
    }

    /// Frames that don't answer the request in flight: notifications and strays.
    pub fn subscribe(&self) -> Receiver<Message> {
        let (tx, rx) = mpsc::channel();
        self.inner.subscribers.lock().unwrap().push(tx);
        rx
    }

    pub fn is_connected(&self) -> bool {
        self.inner.connected.load(Ordering::SeqCst)
    }

    pub fn close(&self) {
        if self.inner.connected.swap(false, Ordering::SeqCst) {
            self.inner.link.close();
        }
        self.inner.pending.lock().unwrap().take();
    }
}

impl Inner {
    fn write_frame(&self, mut req: Message, fsn: &mut u8) -> Result<(), BtError> {
        req.fsn = *fsn;
        *fsn = fsn.wrapping_add(1);
        self.link.write(&req.encode()?)
    }

    fn read_loop(&self, events: Receiver<LinkEvent>) {
        let mut reader = FrameReader::new();
        while let Ok(LinkEvent::Data(bytes)) = events.recv() {
            for msg in reader.push(&bytes) {
                self.route(msg);
            }
        }
        // Closed, or every sender dropped: wake the waiting request with Closed.
        self.connected.store(false, Ordering::SeqCst);
        self.pending.lock().unwrap().take();
    }

    fn route(&self, msg: Message) {
        let mut pending = self.pending.lock().unwrap();
        if let Some((cmd, _)) = pending.as_ref() {
            if msg.matches_request(*cmd) {
                let (_, tx) = pending.take().unwrap();
                let _ = tx.send(msg);
                return;
            }
        }
        drop(pending);
        self.subscribers
            .lock()
            .unwrap()
            .retain(|tx| tx.send(msg.clone()).is_ok());
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cmf_core::constants::*;
    use std::time::Instant;

    type Responder = Box<dyn Fn(&Message) -> Vec<Vec<u8>> + Send + Sync>;
    type Writes = Arc<Mutex<Vec<Vec<u8>>>>;

    /// Records writes; the responder decides which raw chunks to feed back.
    struct FakeLink {
        tx: Mutex<Option<Sender<LinkEvent>>>,
        writes: Writes,
        respond: Responder,
    }

    impl Link for FakeLink {
        fn write(&self, bytes: &[u8]) -> Result<(), BtError> {
            self.writes.lock().unwrap().push(bytes.to_vec());
            let req = Message::decode(bytes).unwrap();
            if let Some(tx) = self.tx.lock().unwrap().as_ref() {
                for chunk in (self.respond)(&req) {
                    let _ = tx.send(LinkEvent::Data(chunk));
                }
            }
            Ok(())
        }

        fn close(&self) {
            if let Some(tx) = self.tx.lock().unwrap().take() {
                let _ = tx.send(LinkEvent::Closed);
            }
        }
    }

    fn session(respond: Responder) -> (Session, Writes, Sender<LinkEvent>) {
        let (tx, rx) = mpsc::channel();
        let writes = Arc::new(Mutex::new(Vec::new()));
        let link = FakeLink { tx: Mutex::new(Some(tx.clone())), writes: writes.clone(), respond };
        (Session::new(Box::new(link), rx), writes, tx)
    }

    fn reply(cmd: u16, payload: &[u8]) -> Vec<u8> {
        Message::new(cmd & 0x7FFF, payload.to_vec()).encode().unwrap()
    }

    fn echo_battery() -> Responder {
        Box::new(|req| vec![reply(req.command, &[2, 2, 100, 3, 90])])
    }

    #[test]
    fn send_returns_matching_response() {
        let (s, _, _) = session(echo_battery());
        let resp = s.send(Message::new(CMD_BATTERY, vec![])).unwrap();
        assert_eq!(resp.command, 0x4007);
        assert_eq!(resp.payload, vec![2, 2, 100, 3, 90]);
    }

    #[test]
    fn fsn_increments_per_send() {
        let (s, writes, _) = session(echo_battery());
        for _ in 0..3 {
            s.send(Message::new(CMD_BATTERY, vec![])).unwrap();
        }
        let fsns: Vec<u8> = writes.lock().unwrap().iter().map(|w| w[7]).collect();
        assert_eq!(fsns, vec![0, 1, 2]);
    }

    #[test]
    fn send_times_out() {
        let (s, _, _) = session(Box::new(|_| vec![]));
        let r = s.send_timeout(Message::new(CMD_BATTERY, vec![]), Duration::from_millis(50));
        assert!(matches!(r, Err(BtError::Timeout(_))));
    }

    #[test]
    fn notification_during_request_is_routed() {
        let (s, _, _) = session(Box::new(|req| {
            vec![reply(CMD_BATTERY_NOTIFY, &[1, 2, 50]), reply(req.command, &[1, 5, 0])]
        }));
        let notes = s.subscribe();
        let resp = s.send(Message::new(CMD_GET_ANC, vec![])).unwrap();
        assert_eq!(resp.payload, vec![1, 5, 0]);
        let note = notes.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(note.command, CMD_BATTERY_NOTIFY & 0x7FFF);
    }

    #[test]
    fn unmatched_frame_goes_to_subscribers() {
        let (s, _, tx) = session(Box::new(|_| vec![]));
        let notes = s.subscribe();
        tx.send(LinkEvent::Data(reply(CMD_NOISE_NOTIFY, &[1, 7, 0]))).unwrap();
        assert_eq!(notes.recv_timeout(Duration::from_secs(1)).unwrap().payload, vec![1, 7, 0]);
    }

    #[test]
    fn split_response_matched() {
        let (s, _, _) = session(Box::new(|req| {
            let mut f = vec![0xFF];
            f.extend(reply(req.command, &[6]));
            let (a, b) = f.split_at(4);
            vec![a.to_vec(), b.to_vec()]
        }));
        assert_eq!(s.send(Message::new(CMD_GET_EQ, vec![])).unwrap().payload, vec![6]);
    }

    #[test]
    fn close_mid_request_errors_fast() {
        let (s, _, tx) = session(Box::new(|_| vec![]));
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            tx.send(LinkEvent::Closed).unwrap();
        });
        let t = Instant::now();
        let r = s.send(Message::new(CMD_BATTERY, vec![]));
        assert!(matches!(r, Err(BtError::Closed)), "{r:?}");
        assert!(t.elapsed() < Duration::from_millis(500));
        assert!(!s.is_connected());
    }

    #[test]
    fn send_after_close_is_not_connected() {
        let (s, _, _) = session(echo_battery());
        s.close();
        assert!(!s.is_connected());
        assert!(matches!(s.send(Message::new(CMD_BATTERY, vec![])), Err(BtError::NotConnected)));
        assert!(matches!(s.send_nowait(Message::new(CMD_BATTERY, vec![])), Err(BtError::NotConnected)));
    }

    #[test]
    fn send_nowait_writes_encoded_frame() {
        let (s, writes, _) = session(Box::new(|_| vec![]));
        s.send_nowait(Message::new(CMD_SET_ANC, vec![1, 1, 0])).unwrap();
        let w = writes.lock().unwrap();
        let m = Message::decode(&w[0]).unwrap();
        assert_eq!((m.command, m.payload.clone()), (CMD_SET_ANC, vec![1, 1, 0]));
    }
}
