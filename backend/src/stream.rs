use axum::response::sse::Event;
use futures_util::Stream;
use std::convert::Infallible;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Duration;
use tokio::sync::{broadcast, watch};
use tokio::time::Instant;

use crate::bible::BibleCatalog;
use crate::db::Db;
use crate::models::StreamVersePayload;

pub const DEFAULT_VERSE_DURATION_MS: u64 = 1000;

#[derive(Clone)]
struct CurrentSlot {
    seq: u64,
    payload: StreamVersePayload,
    started_at: Instant,
}

#[derive(Clone)]
struct BroadcastMessage {
    seq: u64,
    payload: StreamVersePayload,
}

struct OnlineUserGuard {
    counter: Arc<AtomicUsize>,
}

impl OnlineUserGuard {
    fn new(counter: Arc<AtomicUsize>) -> Self {
        counter.fetch_add(1, Ordering::SeqCst);
        Self { counter }
    }
}

impl Drop for OnlineUserGuard {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::SeqCst);
    }
}

#[derive(Clone)]
pub struct VerseStreamHub {
    current: Arc<RwLock<CurrentSlot>>,
    tx: broadcast::Sender<BroadcastMessage>,
    online_users: Arc<AtomicUsize>,
    _shutdown: Arc<ShutdownHandle>,
}

struct ShutdownHandle {
    tx: watch::Sender<bool>,
}

impl Drop for ShutdownHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(true);
    }
}

impl VerseStreamHub {
    pub fn start(db: Db, bible: Arc<BibleCatalog>, default_duration_ms: u64) -> Self {
        let default_duration_ms = default_duration_ms.max(1);
        let initial_payload = build_slot_payload(&db, &bible, 0, default_duration_ms);
        let current = Arc::new(RwLock::new(CurrentSlot {
            seq: 1,
            payload: initial_payload.clone(),
            started_at: Instant::now(),
        }));
        let (tx, _) = broadcast::channel(64);
        let online_users = Arc::new(AtomicUsize::new(0));
        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

        let bg_current = Arc::clone(&current);
        let bg_tx = tx.clone();
        tokio::spawn(async move {
            let mut verse_idx = 0usize;
            let mut seq = 1u64;
            let mut wait_ms = initial_payload.duration_ms.max(1);

            loop {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(wait_ms)) => {}
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break;
                        }
                        continue;
                    }
                }

                verse_idx = bible.next_index(verse_idx);
                seq += 1;
                let payload = build_slot_payload(&db, &bible, verse_idx, default_duration_ms);
                wait_ms = payload.duration_ms.max(1);

                if let Ok(mut guard) = bg_current.write() {
                    *guard = CurrentSlot {
                        seq,
                        payload: payload.clone(),
                        started_at: Instant::now(),
                    };
                }
                let _ = bg_tx.send(BroadcastMessage { seq, payload });
            }
        });

        Self {
            current,
            tx,
            online_users,
            _shutdown: Arc::new(ShutdownHandle { tx: shutdown_tx }),
        }
    }

    pub fn online_users(&self) -> u64 {
        self.online_users.load(Ordering::SeqCst) as u64
    }

    pub fn subscribe_payloads(
        &self,
        db: Db,
        user_id: Option<String>,
    ) -> impl Stream<Item = StreamVersePayload> + Send + 'static + use<> {
        let guard = OnlineUserGuard::new(Arc::clone(&self.online_users));
        let rx = self.tx.subscribe();
        let (initial_seq, initial_payload) = {
            let slot = self.current.read().expect("stream slot lock");
            let mut payload = slot.payload.clone();
            let elapsed = slot
                .started_at
                .elapsed()
                .as_millis()
                .min(u128::from(payload.duration_ms)) as u64;
            payload.elapsed_ms = elapsed;
            (slot.seq, payload)
        };

        struct State {
            _guard: OnlineUserGuard,
            rx: broadcast::Receiver<BroadcastMessage>,
            last_seq: u64,
            pending_initial: Option<StreamVersePayload>,
            db: Db,
            user_id: Option<String>,
        }

        let state = State {
            _guard: guard,
            rx,
            last_seq: initial_seq,
            pending_initial: Some(initial_payload),
            db,
            user_id,
        };

        futures_util::stream::unfold(state, |mut st| async move {
            if let Some(payload) = st.pending_initial.take() {
                if let Some(uid) = &st.user_id {
                    let _ =
                        st.db
                            .increment_listen(uid, &payload.book, payload.chapter, payload.verse);
                }
                return Some((payload, st));
            }

            loop {
                match st.rx.recv().await {
                    Ok(msg) => {
                        if msg.seq <= st.last_seq {
                            continue;
                        }
                        st.last_seq = msg.seq;
                        if let Some(uid) = &st.user_id {
                            let _ = st.db.increment_listen(
                                uid,
                                &msg.payload.book,
                                msg.payload.chapter,
                                msg.payload.verse,
                            );
                        }
                        return Some((msg.payload, st));
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => return None,
                }
            }
        })
    }

    pub fn subscribe_sse(
        &self,
        db: Db,
        user_id: Option<String>,
    ) -> impl Stream<Item = Result<Event, Infallible>> + Send + 'static + use<> {
        use futures_util::StreamExt;
        self.subscribe_payloads(db, user_id).map(|payload| {
            let json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
            Ok(Event::default().data(json))
        })
    }
}

fn build_slot_payload(
    db: &Db,
    bible: &BibleCatalog,
    index: usize,
    default_duration_ms: u64,
) -> StreamVersePayload {
    let verse = bible
        .at_index(index)
        .expect("bible catalog must contain at least one verse");
    let recording = db
        .random_accepted_stream_recording(&verse.book, verse.chapter, verse.verse)
        .ok()
        .flatten();
    let duration_ms = recording
        .as_ref()
        .map_or(default_duration_ms, |r| r.duration_ms.max(1));

    StreamVersePayload {
        book: verse.book.clone(),
        chapter: verse.chapter,
        verse: verse.verse,
        text: verse.text.clone(),
        elapsed_ms: 0,
        duration_ms,
        recording,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bible::VerseEntry;
    use crate::models::Role;
    use futures_util::StreamExt;

    fn tiny_bible() -> Arc<BibleCatalog> {
        Arc::new(BibleCatalog::from_entries(vec![
            VerseEntry {
                book: "Genesis".into(),
                chapter: 1,
                verse: 1,
                text: "First".into(),
            },
            VerseEntry {
                book: "Genesis".into(),
                chapter: 1,
                verse: 2,
                text: "Second".into(),
            },
            VerseEntry {
                book: "Revelation".into(),
                chapter: 22,
                verse: 21,
                text: "Last".into(),
            },
        ]))
    }

    #[tokio::test]
    async fn streams_sequentially_wraps_around_and_tracks_online_and_listens() {
        let db = Db::open_in_memory().unwrap();
        let bible = tiny_bible();
        let user = db.create_user("listener", "h", Role::User).unwrap();
        let hub = VerseStreamHub::start(db.clone(), bible, 30);

        assert_eq!(hub.online_users(), 0);
        let mut s1 = Box::pin(hub.subscribe_payloads(db.clone(), Some(user.id.clone())));
        let mut s2 = Box::pin(hub.subscribe_payloads(db.clone(), None));
        assert_eq!(hub.online_users(), 2);

        let mut received1 = Vec::new();
        let mut received2 = Vec::new();
        for _ in 0..4 {
            let (p1, p2) = tokio::join!(s1.next(), s2.next());
            received1.push(p1.unwrap());
            received2.push(p2.unwrap());
        }

        // First 4 events traverse 0 -> 1 -> 2 -> 0 (wrap-around)
        let refs: Vec<(&str, u32, u32)> = received1
            .iter()
            .map(|p| (p.book.as_str(), p.chapter, p.verse))
            .collect();
        assert_eq!(
            refs,
            vec![
                ("Genesis", 1, 1),
                ("Genesis", 1, 2),
                ("Revelation", 22, 21),
                ("Genesis", 1, 1),
            ]
        );
        // Broadcast payloads (after initial join) are identical across clients
        assert_eq!(received1[1..], received2[1..]);
        assert!(
            received1
                .iter()
                .all(|p| p.recording.is_none() && p.duration_ms == 30)
        );

        drop(s1);
        assert_eq!(hub.online_users(), 1);
        drop(s2);
        assert_eq!(hub.online_users(), 0);

        let stats = db.profile_stats(&user.id).unwrap();
        assert_eq!(stats.total_listens, 4);
        assert_eq!(stats.unique_listens, 3);
        let (_, g1_listens) = db.profile_verse_stats(&user.id, "Genesis", 1, 1).unwrap();
        assert_eq!(g1_listens, 2);
    }

    #[tokio::test]
    async fn two_state_timing_uses_accepted_recording_duration() {
        let db = Db::open_in_memory().unwrap();
        let bible = tiny_bible();
        let reader = db.create_user("reader", "h", Role::User).unwrap();
        db.create_recording("rec-accepted", &reader.id, "Genesis", 1, 1, 140)
            .unwrap();
        db.accept_recording("rec-accepted").unwrap();
        // Pending recording on Genesis 1:2 must not be streamed
        db.create_recording("rec-pending", &reader.id, "Genesis", 1, 2, 500)
            .unwrap();

        let hub = VerseStreamHub::start(db.clone(), bible, 30);
        tokio::time::sleep(Duration::from_millis(40)).await;

        let mut s = Box::pin(hub.subscribe_payloads(db.clone(), None));
        let first = s.next().await.unwrap();
        assert_eq!(first.book, "Genesis");
        assert_eq!(first.verse, 1);
        assert_eq!(first.duration_ms, 140);
        assert!(first.elapsed_ms >= 20 && first.elapsed_ms <= 140);
        let rec = first.recording.unwrap();
        assert_eq!(rec.id, "rec-accepted");
        assert_eq!(rec.reader.id, reader.id);

        let t0 = Instant::now();
        let second = s.next().await.unwrap();
        let waited = t0.elapsed();
        assert_eq!(second.verse, 2);
        assert!(second.recording.is_none());
        assert_eq!(second.duration_ms, 30);
        assert!(waited >= Duration::from_millis(40));
    }
}
