use axum::response::sse::Event;
use futures_util::Stream;
use std::convert::Infallible;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tokio::time::Instant;

use crate::bible::BibleCatalog;
use crate::db::Db;
use crate::models::{StreamTimingConfig, StreamTimingMode, StreamVersePayload};

pub const DEFAULT_VERSE_DURATION_MS: u64 = 1000;

#[derive(Clone, Copy)]
enum TimingSource {
    FixedMs(u64),
    Config(StreamTimingConfig),
}

impl TimingSource {
    fn mode(self) -> StreamTimingMode {
        match self {
            Self::FixedMs(_) => StreamTimingMode::FixedSeconds,
            Self::Config(cfg) => cfg.mode,
        }
    }

    fn unrecorded_duration_ms(self, text: &str) -> u64 {
        match self {
            Self::FixedMs(ms) => ms.max(1),
            Self::Config(cfg) => cfg.duration_ms_for_text(text),
        }
    }
}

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
    tx: watch::Sender<u64>,
}

impl OnlineUserGuard {
    fn new(counter: Arc<AtomicUsize>, tx: watch::Sender<u64>) -> Self {
        let count = counter.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = tx.send(count as u64);
        Self { counter, tx }
    }
}

impl Drop for OnlineUserGuard {
    fn drop(&mut self) {
        let count = self.counter.fetch_sub(1, Ordering::SeqCst).saturating_sub(1);
        let _ = self.tx.send(count as u64);
    }
}

struct ListenItem {
    user_id: Option<String>,
    book: String,
    chapter: u32,
    verse: u32,
    ack: oneshot::Sender<()>,
}

#[derive(Clone)]
pub struct VerseStreamHub {
    current: Arc<RwLock<CurrentSlot>>,
    tx: broadcast::Sender<BroadcastMessage>,
    listen_tx: mpsc::UnboundedSender<ListenItem>,
    range_tx: watch::Sender<Option<(usize, usize)>>,
    timing_tx: watch::Sender<TimingSource>,
    timing_config: Arc<RwLock<StreamTimingConfig>>,
    online_users: Arc<AtomicUsize>,
    online_tx: watch::Sender<u64>,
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
        Self::start_with_range(db, bible, default_duration_ms, None)
    }

    pub fn start_with_range(
        db: Db,
        bible: Arc<BibleCatalog>,
        default_duration_ms: u64,
        range: Option<(usize, usize)>,
    ) -> Self {
        Self::start_inner(
            db,
            bible,
            range,
            TimingSource::FixedMs(default_duration_ms.max(1)),
            StreamTimingConfig::default(),
        )
    }

    pub fn start_with_config(
        db: Db,
        bible: Arc<BibleCatalog>,
        range: Option<(usize, usize)>,
        timing: StreamTimingConfig,
    ) -> Self {
        Self::start_inner(db, bible, range, TimingSource::Config(timing), timing)
    }

    fn start_inner(
        db: Db,
        bible: Arc<BibleCatalog>,
        range: Option<(usize, usize)>,
        initial_timing_source: TimingSource,
        initial_timing_config: StreamTimingConfig,
    ) -> Self {
        let loop_range = range.filter(|(s, e)| s < e);
        let initial_idx = loop_range.map_or(0, |(s, _)| s);
        let initial_payload = build_slot_payload(&db, &bible, initial_idx, initial_timing_source);
        let current = Arc::new(RwLock::new(CurrentSlot {
            seq: 1,
            payload: initial_payload.clone(),
            started_at: Instant::now(),
        }));
        let (tx, _) = broadcast::channel(64);
        let (listen_tx, mut listen_rx) = mpsc::unbounded_channel::<ListenItem>();
        let (range_tx, mut range_rx) = watch::channel(loop_range);
        let (timing_tx, timing_rx) = watch::channel(initial_timing_source);
        let timing_config = Arc::new(RwLock::new(initial_timing_config));
        let online_users = Arc::new(AtomicUsize::new(0));
        let (online_tx, _) = watch::channel(0u64);
        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

        let listen_db = db.clone();
        tokio::spawn(async move {
            while let Some(first) = listen_rx.recv().await {
                let mut batch = vec![first];
                while batch.len() < 256 {
                    match listen_rx.try_recv() {
                        Ok(item) => batch.push(item),
                        Err(_) => break,
                    }
                }
                let records: Vec<(Option<String>, String, u32, u32)> = batch
                    .iter()
                    .map(|i| (i.user_id.clone(), i.book.clone(), i.chapter, i.verse))
                    .collect();
                let db_ref = listen_db.clone();
                match tokio::task::spawn_blocking(move || db_ref.increment_listens_batch(&records))
                    .await
                {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => tracing::warn!(error = ?e, "listen batch write failed"),
                    Err(e) => tracing::error!(error = %e, "listen batch task join error"),
                }
                for item in batch {
                    let _ = item.ack.send(());
                }
            }
        });

        let bg_current = Arc::clone(&current);
        let bg_tx = tx.clone();
        tokio::spawn(async move {
            let mut active_range = loop_range;
            let mut verse_idx = initial_idx;
            let mut seq = 1u64;
            let mut wait_ms = initial_payload.duration_ms.max(1);

            loop {
                let mut range_changed = false;
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(wait_ms)) => {}
                    res = range_rx.changed() => {
                        if res.is_err() {
                            break;
                        }
                        active_range = *range_rx.borrow_and_update();
                        range_changed = true;
                    }
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break;
                        }
                        continue;
                    }
                }

                verse_idx = if range_changed {
                    active_range.map_or(0, |(start, _)| start)
                } else {
                    match active_range {
                        Some((start, end)) => {
                            if verse_idx + 1 >= end || verse_idx < start {
                                start
                            } else {
                                verse_idx + 1
                            }
                        }
                        None => bible.next_index(verse_idx),
                    }
                };
                seq += 1;
                let db_ref = db.clone();
                let bible_ref = Arc::clone(&bible);
                let active_timing = *timing_rx.borrow();
                let payload = match tokio::task::spawn_blocking(move || {
                    build_slot_payload(&db_ref, &bible_ref, verse_idx, active_timing)
                })
                .await
                {
                    Ok(p) => p,
                    Err(e) => {
                        tracing::error!(error = %e, "stream slot builder join error");
                        continue;
                    }
                };
                wait_ms = payload.duration_ms.max(1);

                {
                    let mut guard = bg_current.write().unwrap_or_else(|e| e.into_inner());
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
            listen_tx,
            range_tx,
            timing_tx,
            timing_config,
            online_users,
            online_tx,
            _shutdown: Arc::new(ShutdownHandle { tx: shutdown_tx }),
        }
    }

    pub fn current_range(&self) -> Option<(usize, usize)> {
        *self.range_tx.borrow()
    }

    pub fn set_range(&self, range: Option<(usize, usize)>) {
        let normalized = range.filter(|(s, e)| s < e);
        if *self.range_tx.borrow() != normalized {
            let _ = self.range_tx.send(normalized);
        }
    }

    pub fn current_timing(&self) -> StreamTimingConfig {
        *self.timing_config.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_timing(&self, config: StreamTimingConfig) {
        {
            let mut guard = self.timing_config.write().unwrap_or_else(|e| e.into_inner());
            *guard = config;
        }
        let _ = self.timing_tx.send(TimingSource::Config(config));
    }

    pub fn online_users(&self) -> u64 {
        self.online_users.load(Ordering::SeqCst) as u64
    }

    pub fn subscribe_payloads(
        &self,
        user_id: Option<String>,
    ) -> impl Stream<Item = StreamVersePayload> + Send + 'static + use<> {
        let guard = OnlineUserGuard::new(Arc::clone(&self.online_users), self.online_tx.clone());
        let rx = self.tx.subscribe();
        let online_counter = Arc::clone(&self.online_users);
        let (initial_seq, initial_payload) = {
            let slot = self.current.read().unwrap_or_else(|e| e.into_inner());
            let mut payload = slot.payload.clone();
            let elapsed = slot
                .started_at
                .elapsed()
                .as_millis()
                .min(u128::from(payload.duration_ms)) as u64;
            payload.elapsed_ms = elapsed;
            payload.online_users = online_counter.load(Ordering::SeqCst) as u64;
            (slot.seq, payload)
        };

        struct State {
            _guard: OnlineUserGuard,
            rx: broadcast::Receiver<BroadcastMessage>,
            listen_tx: mpsc::UnboundedSender<ListenItem>,
            online_counter: Arc<AtomicUsize>,
            last_seq: u64,
            pending_initial: Option<StreamVersePayload>,
            user_id: Option<String>,
        }

        let state = State {
            _guard: guard,
            rx,
            listen_tx: self.listen_tx.clone(),
            online_counter,
            last_seq: initial_seq,
            pending_initial: Some(initial_payload),
            user_id,
        };

        futures_util::stream::unfold(state, |mut st| async move {
            if let Some(payload) = st.pending_initial.take() {
                record_listen(
                    &st.listen_tx,
                    st.user_id.as_deref(),
                    &payload.book,
                    payload.chapter,
                    payload.verse,
                )
                .await;
                return Some((payload, st));
            }

            loop {
                match st.rx.recv().await {
                    Ok(mut msg) => {
                        if msg.seq <= st.last_seq {
                            continue;
                        }
                        st.last_seq = msg.seq;
                        msg.payload.online_users = st.online_counter.load(Ordering::SeqCst) as u64;
                        record_listen(
                            &st.listen_tx,
                            st.user_id.as_deref(),
                            &msg.payload.book,
                            msg.payload.chapter,
                            msg.payload.verse,
                        )
                        .await;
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
        user_id: Option<String>,
    ) -> impl Stream<Item = Result<Event, Infallible>> + Send + 'static + use<> {
        let guard = OnlineUserGuard::new(Arc::clone(&self.online_users), self.online_tx.clone());
        let rx = self.tx.subscribe();
        let online_rx = self.online_tx.subscribe();
        let online_counter = Arc::clone(&self.online_users);
        let (initial_seq, initial_payload) = {
            let slot = self.current.read().unwrap_or_else(|e| e.into_inner());
            let mut payload = slot.payload.clone();
            let elapsed = slot
                .started_at
                .elapsed()
                .as_millis()
                .min(u128::from(payload.duration_ms)) as u64;
            payload.elapsed_ms = elapsed;
            payload.online_users = online_counter.load(Ordering::SeqCst) as u64;
            (slot.seq, payload)
        };

        struct SseState {
            _guard: OnlineUserGuard,
            rx: broadcast::Receiver<BroadcastMessage>,
            online_rx: watch::Receiver<u64>,
            online_counter: Arc<AtomicUsize>,
            listen_tx: mpsc::UnboundedSender<ListenItem>,
            last_seq: u64,
            last_online: u64,
            pending_initial: Option<StreamVersePayload>,
            user_id: Option<String>,
        }

        let initial_online = initial_payload.online_users;
        let state = SseState {
            _guard: guard,
            rx,
            online_rx,
            online_counter,
            listen_tx: self.listen_tx.clone(),
            last_seq: initial_seq,
            last_online: initial_online,
            pending_initial: Some(initial_payload),
            user_id,
        };

        futures_util::stream::unfold(state, |mut st| async move {
            if let Some(payload) = st.pending_initial.take() {
                record_listen(
                    &st.listen_tx,
                    st.user_id.as_deref(),
                    &payload.book,
                    payload.chapter,
                    payload.verse,
                )
                .await;
                let json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
                return Some((Ok(Event::default().data(json)), st));
            }

            loop {
                tokio::select! {
                    recv_res = st.rx.recv() => {
                        match recv_res {
                            Ok(mut msg) => {
                                if msg.seq <= st.last_seq {
                                    continue;
                                }
                                st.last_seq = msg.seq;
                                let count = st.online_counter.load(Ordering::SeqCst) as u64;
                                msg.payload.online_users = count;
                                st.last_online = count;
                                record_listen(
                                    &st.listen_tx,
                                    st.user_id.as_deref(),
                                    &msg.payload.book,
                                    msg.payload.chapter,
                                    msg.payload.verse,
                                )
                                .await;
                                let json = serde_json::to_string(&msg.payload)
                                    .unwrap_or_else(|_| "{}".to_string());
                                return Some((Ok(Event::default().data(json)), st));
                            }
                            Err(broadcast::error::RecvError::Lagged(_)) => continue,
                            Err(broadcast::error::RecvError::Closed) => return None,
                        }
                    }
                    changed_res = st.online_rx.changed() => {
                        if changed_res.is_err() {
                            return None;
                        }
                        let count = *st.online_rx.borrow_and_update();
                        if count == st.last_online {
                            continue;
                        }
                        st.last_online = count;
                        let json = serde_json::json!({ "online_users": count }).to_string();
                        return Some((Ok(Event::default().event("online").data(json)), st));
                    }
                }
            }
        })
    }
}

async fn record_listen(
    listen_tx: &mpsc::UnboundedSender<ListenItem>,
    user_id: Option<&str>,
    book: &str,
    chapter: u32,
    verse: u32,
) {
    let (ack_tx, ack_rx) = oneshot::channel();
    if listen_tx
        .send(ListenItem {
            user_id: user_id.map(str::to_string),
            book: book.to_string(),
            chapter,
            verse,
            ack: ack_tx,
        })
        .is_ok()
    {
        let _ = ack_rx.await;
    }
}

fn build_slot_payload(
    db: &Db,
    bible: &BibleCatalog,
    index: usize,
    timing: TimingSource,
) -> StreamVersePayload {
    let verse = bible
        .at_index(index)
        .expect("bible catalog must contain at least one verse");
    let recording_count = db
        .count_accepted_recordings_for_verse(&verse.book, verse.chapter, verse.verse)
        .unwrap_or(0);
    let recording = db
        .random_accepted_stream_recording(&verse.book, verse.chapter, verse.verse)
        .ok()
        .flatten();
    let duration_ms = recording.as_ref().map_or_else(
        || timing.unrecorded_duration_ms(&verse.text),
        |r| r.duration_ms.max(1),
    );

    StreamVersePayload {
        book: verse.book.clone(),
        chapter: verse.chapter,
        verse: verse.verse,
        text: verse.text.clone(),
        elapsed_ms: 0,
        duration_ms,
        timing_mode: timing.mode(),
        recording_count,
        online_users: 0,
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
        let mut s1 = Box::pin(hub.subscribe_payloads(Some(user.id.clone())));
        let mut s2 = Box::pin(hub.subscribe_payloads(None));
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

        let mut s = Box::pin(hub.subscribe_payloads(None));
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

    #[tokio::test]
    async fn start_with_range_loops_only_selected_chapter() {
        let db = Db::open_in_memory().unwrap();
        let bible = Arc::new(BibleCatalog::from_entries(vec![
            VerseEntry {
                book: "Genesis".into(),
                chapter: 1,
                verse: 1,
                text: "G1:1".into(),
            },
            VerseEntry {
                book: "John".into(),
                chapter: 1,
                verse: 1,
                text: "J1:1".into(),
            },
            VerseEntry {
                book: "John".into(),
                chapter: 1,
                verse: 2,
                text: "J1:2".into(),
            },
            VerseEntry {
                book: "John".into(),
                chapter: 2,
                verse: 1,
                text: "J2:1".into(),
            },
        ]));
        let range = bible.chapter_index_range("john", 1).unwrap();
        let hub = VerseStreamHub::start_with_range(db, bible, 20, Some(range));
        let mut s = Box::pin(hub.subscribe_payloads(None));

        let v1 = s.next().await.unwrap();
        let v2 = s.next().await.unwrap();
        let v3 = s.next().await.unwrap();

        assert_eq!((v1.book.as_str(), v1.chapter, v1.verse), ("John", 1, 1));
        assert_eq!((v2.book.as_str(), v2.chapter, v2.verse), ("John", 1, 2));
        assert_eq!((v3.book.as_str(), v3.chapter, v3.verse), ("John", 1, 1));
    }

    #[tokio::test]
    async fn set_range_switches_stream_immediately_and_restores_full() {
        let db = Db::open_in_memory().unwrap();
        let bible = Arc::new(BibleCatalog::from_entries(vec![
            VerseEntry {
                book: "Genesis".into(),
                chapter: 1,
                verse: 1,
                text: "G1:1".into(),
            },
            VerseEntry {
                book: "John".into(),
                chapter: 1,
                verse: 1,
                text: "J1:1".into(),
            },
            VerseEntry {
                book: "John".into(),
                chapter: 1,
                verse: 2,
                text: "J1:2".into(),
            },
            VerseEntry {
                book: "John".into(),
                chapter: 2,
                verse: 1,
                text: "J2:1".into(),
            },
        ]));
        let hub = VerseStreamHub::start(db, bible.clone(), 5_000);
        let mut s = Box::pin(hub.subscribe_payloads(None));

        let first = s.next().await.unwrap();
        assert_eq!((first.book.as_str(), first.chapter, first.verse), ("Genesis", 1, 1));
        assert_eq!(hub.current_range(), None);

        // Switch immediately to John 1:1..1:2 (indices 1..3) without waiting 5s
        hub.set_range(Some((1, 3)));
        assert_eq!(hub.current_range(), Some((1, 3)));
        let switched = s.next().await.unwrap();
        assert_eq!((switched.book.as_str(), switched.chapter, switched.verse), ("John", 1, 1));

        // Switch back to Full Bible
        hub.set_range(None);
        assert_eq!(hub.current_range(), None);
        let restored = s.next().await.unwrap();
        assert_eq!((restored.book.as_str(), restored.chapter, restored.verse), ("Genesis", 1, 1));
    }
}
