//! Keep signed-in but inactive accounts listening so they still raise notifications.
//!
//! Every saved account other than the active one gets a passive `zpw_ws` socket
//! (`socket::spawn_passive`). Incoming chat frames are written to that account's own
//! history database and reported to the UI as a [`BackgroundActivity`].

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use crate::account_manager::{self, AccountProfile};
use crate::chat::Thread;
use crate::session::Session;

/// How often the supervisor compares running listeners with the saved accounts.
const RECONCILE_SECS: u64 = 3;
/// Wait before a listener that could not start is retried by the supervisor.
const START_RETRY_SECS: u64 = 30;
/// Wait after the server refused a background account's session over the socket.
const REJECTED_RETRY_SECS: u64 = 300;
/// Messages older than this before the listener started are backlog, not news.
const FRESH_SLACK_MS: i64 = 60_000;
/// Upper bound of remembered message ids per listener.
const NOTIFIED_CAP: usize = 4_096;
/// Longest wait for resolving display names of threads first seen in the background.
const NAME_RESOLVE_SECS: u64 = 10;
/// How long a history write waits for another writer of the same database.
const DB_BUSY_SECS: u64 = 5;

/// One conversation of an inactive account that received new messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundBanner {
    pub thread_id: String,
    pub title: String,
    pub body: String,
}

/// New incoming messages received by an account that is not shown in the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundActivity {
    pub uin: String,
    pub account_name: String,
    /// One entry per conversation, newest message of that conversation.
    pub banners: Vec<BackgroundBanner>,
    /// Total number of new incoming messages across `banners`.
    pub incoming: usize,
}

/// Receives activity from listener tasks; must not block.
pub type ActivitySink = Arc<dyn Fn(BackgroundActivity) + Send + Sync>;

// Wakes the supervisor as soon as the worker changes the connected account, so the
/// account that became active does not keep a second socket until the next tick.
static RECONCILE: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// Ask the supervisor to re-evaluate its listeners now instead of at the next tick.
pub fn request_reconcile() {
    RECONCILE.notify_one();
}

/// Accounts that need a listener: every saved account except the connected one.
///
/// `ui_uin` is the account the UI belongs to and `connected_uin` the account the
/// worker session is signed in as. They differ while the login screen is open to add
/// an account: the worker session is signed out, so the UI's account listens too.
/// Nothing listens after an explicit logout (`ui_uin` empty).
fn accounts_to_listen(
    ui_uin: &str,
    connected_uin: &str,
    saved: Vec<AccountProfile>,
) -> Vec<AccountProfile> {
    if ui_uin.is_empty() {
        return Vec::new();
    }
    saved
        .into_iter()
        .filter(|a| a.uin != connected_uin && account_manager::is_safe_uin(&a.uin))
        .collect()
}

struct Listener {
    /// Snapshot modification time the listener was started from.
    snapshot_ts: i64,
    task: tokio::task::JoinHandle<()>,
}

/// Run listeners for inactive accounts until the worker runtime shuts down.
///
/// Owned by the worker: it polls on a fixed cadence, starts a listener for each saved
/// account that is not active, and aborts listeners whose account became active, was
/// removed, or signed in again (newer snapshot).
pub async fn supervise(session: Arc<tokio::sync::Mutex<Session>>, sink: ActivitySink) {
    let mut listeners: HashMap<String, Listener> = HashMap::new();
    let mut tick = tokio::time::interval(Duration::from_secs(RECONCILE_SECS));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            _ = RECONCILE.notified() => {}
        }
        let wipe_epoch = account_manager::credential_wipe_epoch();
        let connected = session
            .lock()
            .await
            .login
            .as_ref()
            .map(|l| l.uin.clone())
            .unwrap_or_default();
        let ui_uin = account_manager::active_uin();
        let wanted = tokio::task::spawn_blocking(move || {
            if account_manager::is_safe_uin(&connected)
                && account_manager::credential_wipe_epoch() == wipe_epoch
            {
                let _ = account_manager::sync_background_account_snapshot(&connected, wipe_epoch);
            }
            if account_manager::credential_wipe_epoch() != wipe_epoch {
                return Vec::new();
            }
            let saved = account_manager::list_saved_accounts(&connected);
            accounts_to_listen(&ui_uin, &connected, saved)
        })
        .await
        .unwrap_or_default();

        listeners.retain(|uin, listener| {
            let keep = !listener.task.is_finished()
                && wanted
                    .iter()
                    .any(|a| &a.uin == uin && a.last_active_ts == listener.snapshot_ts);
            if !keep {
                listener.task.abort();
            }
            keep
        });
        for account in wanted {
            if listeners.contains_key(&account.uin) {
                continue;
            }
            let uin = account.uin.clone();
            let snapshot_ts = account.last_active_ts;
            let task = tokio::spawn(listen(account, sink.clone()));
            listeners.insert(uin, Listener { snapshot_ts, task });
        }
    }
}

/// Thread shells (no messages) used to name and classify incoming frames.
fn thread_shells(threads: Vec<Thread>) -> Vec<Thread> {
    threads
        .into_iter()
        .map(|mut t| {
            t.messages.clear();
            t
        })
        .collect()
}

fn load_account(uin: &str) -> anyhow::Result<(Session, Vec<Thread>)> {
    let mut session = Session::new(false, false, false)?;
    let path = account_manager::session_snapshot_path(uin);
    session.load_from_file(&path.to_string_lossy())?;
    // A missing or unreadable thread snapshot only costs placeholder names.
    let threads = std::fs::read_to_string(account_manager::threads_snapshot_path(uin))
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<Thread>>(&text).ok())
        .unwrap_or_default();
    let mut shells = thread_shells(threads);
    if let Some(cloud_id) = session
        .login
        .as_ref()
        .map(|l| l.send2me_id.trim())
        .filter(|id| !id.is_empty() && *id != "0")
    {
        if !shells.iter().any(|t| t.id == cloud_id) {
            shells.push(Thread {
                id: cloud_id.to_owned(),
                name: "Cloud của tôi".to_owned(),
                ..Default::default()
            });
        }
    }
    Ok((session, shells))
}

async fn listen(account: AccountProfile, sink: ActivitySink) {
    let uin = account.uin.clone();
    let loaded = {
        let uin = uin.clone();
        tokio::task::spawn_blocking(move || load_account(&uin)).await
    };
    let (session, mut known) = match loaded {
        Ok(Ok(pair)) => pair,
        _ => {
            // Finishing immediately would make the supervisor retry every tick.
            tokio::time::sleep(Duration::from_secs(START_RETRY_SECS)).await;
            return;
        }
    };
    if !should_listen(&session) {
        tokio::time::sleep(Duration::from_secs(START_RETRY_SECS)).await;
        return;
    }

    let started_ms = crate::clock::normalize_ts_ms(crate::login::unix_now());
    let mut notified: HashSet<String> = HashSet::new();
    let (mut events, link_status) = crate::socket::spawn_passive_with_status(session.clone());
    while let Some(event) = events.recv().await {
        if !event.is_chat_ish() {
            continue;
        }
        let mut touched = known.clone();
        crate::chat::merge_previews_for_account(&mut touched, &event.payload, Some(&uin));
        touched.retain(|t| !t.messages.is_empty());
        if touched.is_empty() {
            continue;
        }

        let has_new_thread = touched
            .iter()
            .any(|t| !known.iter().any(|k| k.id == t.id));
        if has_new_thread {
            // Best effort: on timeout the placeholder name ("Người dùng <id>") is kept.
            let _ = tokio::time::timeout(
                Duration::from_secs(NAME_RESOLVE_SECS),
                crate::chat::resolve_thread_names(&session, &mut touched),
            )
            .await;
            for thread in &touched {
                if !known.iter().any(|k| k.id == thread.id) {
                    let mut shell = thread.clone();
                    shell.messages.clear();
                    known.push(shell);
                }
            }
        }

        let realtime = matches!(
            event.cmd,
            crate::socket::CMD_PUSH_MSG_1_1 | crate::socket::CMD_PUSH_MSG_GROUP
        );
        let activity = collect_activity(&account, &touched, realtime, started_ms, &mut notified);

        let db_path = crate::store::db_path_for_account(&uin);
        let snapshot = account_manager::session_snapshot_path(&uin);
        let persist_uin = uin.clone();
        // History writes fail open: a lost cache row must not stop notifications.
        let _ = tokio::task::spawn_blocking(move || {
            if !snapshot.exists() {
                return;
            }
            crate::chat::with_account_storage_lock(|| {
                if let Ok(mut store) = crate::store::MessageStore::open(&db_path) {
                    let _ = store.conn.busy_timeout(Duration::from_secs(DB_BUSY_SECS));
                    if store.ensure_storage_owner(&persist_uin).is_ok() {
                        let _ = crate::store::persist_received_messages(&mut store, &touched);
                    }
                }
            });
        })
        .await;

        if let Some(activity) = activity {
            sink(activity);
        }
    }
    if matches!(*link_status.borrow(), crate::socket::LinkStatus::AuthRejected { .. }) {
        tokio::time::sleep(Duration::from_secs(REJECTED_RETRY_SECS)).await;
    }
}

/// A saved account gets a background socket only with a cookie and no expiry marker: a
/// session the server already refused must not be retried until the user signs in again.
pub fn should_listen(session: &Session) -> bool {
    let has_cookie = session.zpw_sek.as_deref().is_some_and(|s| !s.is_empty());
    session.login.is_some() && has_cookie && !session.is_expired_marked()
}

/// Sanitized health state exposed by managed headless `--api-only` mode on `/api/v1/status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManagedState {
    Starting,
    Connected,
    NeedsQr,
    WrongUin,
    Error,
}

impl ManagedState {
    /// Wire representation shared with Bridge.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "STARTING",
            Self::Connected => "CONNECTED",
            Self::NeedsQr => "NEEDS_QR",
            Self::WrongUin => "WRONG_UIN",
            Self::Error => "ERROR",
        }
    }
}

/// Shared state holder for a single managed headless account.
#[derive(Debug, Clone)]
pub struct ManagedStatusContext {
    expected_uin: String,
    state: Arc<std::sync::RwLock<ManagedState>>,
    groups: Arc<std::sync::RwLock<HashMap<String, GroupSummary>>>,
}

#[derive(Clone, Debug)]
struct GroupSummary {
    name: Option<String>,
    avatar: Option<String>,
    total: Option<u64>,
}

impl ManagedStatusContext {
    /// Create a managed status holder pinned to `expected_uin`.
    pub fn new(expected_uin: String, initial: ManagedState) -> Self {
        Self {
            expected_uin,
            state: Arc::new(std::sync::RwLock::new(initial)),
            groups: Default::default(),
        }
    }

    /// Expected Zalo UIN bound to this managed process.
    pub fn expected_uin(&self) -> &str {
        &self.expected_uin
    }

    pub fn enrich_group(&self, uin: &str, thread: &mut Thread) {
        // Legacy GUI snapshots sometimes counted loaded members, not totalMember.
        thread.presentation.member_count = None;
        if !thread.is_group
            || !account_manager::is_safe_uin(uin)
            || uin != self.expected_uin
            || self.state() != ManagedState::Connected
        {
            return;
        }
        let groups = self
            .groups
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(g) = groups.get(&crate::chat::canonical_group_id(&thread.id)) {
            if let Some(name) = &g.name {
                thread.name.clone_from(name);
            }
            if g.avatar.is_some() {
                thread.avatar.clone_from(&g.avatar);
            }
            if let Some(total) = g.total.filter(|n| *n > 0 && *n <= i32::MAX as u64) {
                thread.presentation.member_count = Some(total);
            }
        }
    }

    /// Apply fetched group profile summaries for `uin` when this managed context is connected.
    pub fn apply_group_profiles(
        &self,
        uin: &str,
        group_ids: &[String],
        info: &serde_json::Map<String, serde_json::Value>,
        removed: &HashSet<String>,
    ) {
        if !account_manager::is_safe_uin(uin)
            || uin != self.expected_uin
            || self.state() != ManagedState::Connected
        {
            return;
        }
        let mut cache = self
            .groups
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for raw_id in group_ids {
            let id = crate::chat::canonical_group_id(raw_id);
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if removed.contains(raw_id.as_str()) || removed.contains(id.as_str()) {
                cache.remove(&id);
                continue;
            }
            let Some(row) = info.get(raw_id.as_str()).or_else(|| info.get(id.as_str())) else {
                continue;
            };
            let mut thread = Thread::default();
            thread.apply_group_count(row);
            let avatar = crate::chat::pick_str(row, &["fullAvt", "avt", "avatar"])
                .and_then(|raw| crate::citilap_bridge::group_avatar_for_push(true, Some(raw.as_str())))
                .filter(|u| !u.ends_with("/default"));
            cache.insert(
                id,
                GroupSummary {
                    name: crate::chat::pick_str(row, &["name", "groupName", "displayName"])
                        .filter(|s| !s.trim().is_empty()),
                    avatar,
                    total: thread.presentation.member_count,
                },
            );
        }
    }

    // Keep only group presentation data. Never persist the roster or write over a GUI snapshot.
    async fn refresh_groups(&self, session: &Session) {
        if !account_manager::is_safe_uin(self.expected_uin())
            || session.login.as_ref().map(|l| l.uin.as_str()) != Some(self.expected_uin())
            || !should_listen(session)
            || self.state() != ManagedState::Connected
        {
            return;
        }
        let mut seen = HashSet::new();
        let groups: Vec<_> = crate::chat::load_threads_cache_for(self.expected_uin())
            .into_iter()
            .filter(|t| t.is_group)
            .map(|t| crate::chat::canonical_group_id(&t.id))
            .filter(|id| {
                !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) && seen.insert(id.clone())
            })
            .collect();
        for chunk in groups.chunks(50) {
            if self.state() != ManagedState::Connected {
                return;
            }
            let Ok(Ok((info, removed))) = tokio::time::timeout(
                Duration::from_secs(NAME_RESOLVE_SECS),
                crate::chat::fetch_group_profiles(session, chunk),
            )
            .await
            else {
                return;
            };
            self.apply_group_profiles(self.expected_uin(), chunk, &info, &removed);
        }
    }

    /// Current sanitized managed state.
    pub fn state(&self) -> ManagedState {
        *self
            .state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Update the sanitized managed state.
    pub fn set_state(&self, next: ManagedState) {
        let mut guard = self
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = next;
        drop(guard);
        if next != ManagedState::Connected {
            self.groups
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clear();
        }
    }
}

/// Verify stored session, expected UIN, and optional existing DB owner before listener activation.
pub fn validate_managed_session(
    session: &Session,
    expected_uin: &str,
    db_path: &str,
) -> ManagedState {
    use rusqlite::OptionalExtension;

    if !account_manager::is_safe_uin(expected_uin) {
        return ManagedState::WrongUin;
    }
    let Some(login) = session.login.as_ref() else {
        return ManagedState::NeedsQr;
    };
    if login.uin != expected_uin {
        return ManagedState::WrongUin;
    }
    if !should_listen(session) {
        return ManagedState::NeedsQr;
    }
    if !db_path.is_empty() && std::path::Path::new(db_path).exists() {
        let mut mismatch = false;
        let check = crate::store::MessageStore::open_no_migrate_checked(db_path, |conn| {
            let has_owner_table: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'profile_owner')",
                [],
                |row| row.get(0),
            )?;
            if has_owner_table {
                let owner: Option<String> = conn
                    .query_row(
                        "SELECT account_id FROM profile_owner WHERE id = 1",
                        [],
                        |row| row.get(0),
                    )
                    .optional()?;
                if owner.as_deref().is_some_and(|id| id != expected_uin) {
                    mismatch = true;
                    anyhow::bail!("Hồ sơ dữ liệu thuộc tài khoản khác");
                }
            }
            let has_storage_meta: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'storage_meta')",
                [],
                |row| row.get(0),
            )?;
            if has_storage_meta {
                let owner: Option<String> = conn
                    .query_row(
                        "SELECT value FROM storage_meta WHERE key = 'owner_uin'",
                        [],
                        |row| row.get(0),
                    )
                    .optional()?;
                if owner.as_deref().is_some_and(|id| id != expected_uin) {
                    mismatch = true;
                    anyhow::bail!("Cơ sở dữ liệu thuộc tài khoản khác");
                }
            }
            Ok(())
        });
        if mismatch {
            return ManagedState::WrongUin;
        }
        if check.is_err() {
            return ManagedState::Error;
        }
    }
    ManagedState::Starting
}

fn check_managed_session_identity(session: &Session, expected_uin: &str) -> Option<ManagedState> {
    if !account_manager::is_safe_uin(expected_uin) {
        return Some(ManagedState::WrongUin);
    }
    let Some(login) = session.login.as_ref() else {
        return Some(ManagedState::NeedsQr);
    };
    if login.uin != expected_uin {
        return Some(ManagedState::WrongUin);
    }
    if !should_listen(session) {
        return Some(ManagedState::NeedsQr);
    }
    None
}

fn apply_managed_link_status(
    session: &Session,
    expected_uin: &str,
    link: &crate::socket::LinkStatus,
    ctx: &ManagedStatusContext,
) -> bool {
    if let Some(invalid) = check_managed_session_identity(session, expected_uin) {
        ctx.set_state(invalid);
        return false;
    }
    match link {
        crate::socket::LinkStatus::Online => {
            ctx.set_state(ManagedState::Connected);
            true
        }
        crate::socket::LinkStatus::Connecting
        | crate::socket::LinkStatus::Reconnecting { .. } => {
            ctx.set_state(ManagedState::Starting);
            true
        }
        crate::socket::LinkStatus::AuthRejected { .. } => {
            ctx.set_state(ManagedState::NeedsQr);
            false
        }
    }
}

/// Drive managed headless inbound persistence from a passive socket stream for exactly one UIN.
///
/// Writes directly to `db_path` (same account DB used by REST), deduplicates replays via SQLite,
/// and never sends notifications, auto-replies, or outbound frames.
pub async fn drive_managed_inbound(
    session: Arc<tokio::sync::Mutex<Session>>,
    expected_uin: String,
    db_path: String,
    ctx: ManagedStatusContext,
    mut events: tokio::sync::mpsc::UnboundedReceiver<crate::socket::WsEvent>,
    mut link_status: tokio::sync::watch::Receiver<crate::socket::LinkStatus>,
) {
    let initial_ok = {
        let guard = session.lock().await;
        let current = link_status.borrow().clone();
        apply_managed_link_status(&guard, &expected_uin, &current, &ctx)
    };
    if !initial_ok {
        return;
    }

    let mut known = thread_shells(crate::chat::load_threads_cache_for(&expected_uin));
    {
        let guard = session.lock().await;
        if let Some(cloud_id) = guard
            .login
            .as_ref()
            .map(|l| l.send2me_id.trim())
            .filter(|id| !id.is_empty() && *id != "0")
        {
            if !known.iter().any(|t| t.id == cloud_id) {
                known.push(Thread {
                    id: cloud_id.to_owned(),
                    name: "Cloud của tôi".to_owned(),
                    ..Default::default()
                });
            }
        }
    }

    loop {
        tokio::select! {
            changed = link_status.changed() => {
                if changed.is_err() {
                    let final_link = link_status.borrow().clone();
                    if matches!(final_link, crate::socket::LinkStatus::AuthRejected { .. }) {
                        ctx.set_state(ManagedState::NeedsQr);
                    } else if !matches!(ctx.state(), ManagedState::WrongUin | ManagedState::NeedsQr) {
                        ctx.set_state(ManagedState::Error);
                    }
                    break;
                }
                let current = link_status.borrow().clone();
                let keep = {
                    let guard = session.lock().await;
                    apply_managed_link_status(&guard, &expected_uin, &current, &ctx)
                };
                if !keep {
                    break;
                }
            }
            maybe_event = events.recv() => {
                let Some(event) = maybe_event else {
                    let final_link = link_status.borrow().clone();
                    if matches!(final_link, crate::socket::LinkStatus::AuthRejected { .. }) {
                        ctx.set_state(ManagedState::NeedsQr);
                    } else if !matches!(ctx.state(), ManagedState::WrongUin | ManagedState::NeedsQr) {
                        ctx.set_state(ManagedState::Error);
                    }
                    break;
                };
                if !event.is_chat_ish() {
                    continue;
                }
                let invalid = {
                    let guard = session.lock().await;
                    check_managed_session_identity(&guard, &expected_uin)
                };
                if let Some(bad_state) = invalid {
                    ctx.set_state(bad_state);
                    break;
                }
                let mut touched = known.clone();
                crate::chat::merge_previews_for_account(&mut touched, &event.payload, Some(&expected_uin));
                touched.retain(|t| !t.messages.is_empty());
                if touched.is_empty() {
                    continue;
                }
                for thread in &touched {
                    if !known.iter().any(|k| k.id == thread.id) {
                        let mut shell = thread.clone();
                        shell.messages.clear();
                        known.push(shell);
                    }
                }
                let persist_db = db_path.clone();
                let persist_uin = expected_uin.clone();
                let write_res = tokio::task::spawn_blocking(move || -> std::result::Result<(), ManagedState> {
                    crate::chat::with_account_storage_lock(|| {
                        let mut store = crate::store::MessageStore::open(&persist_db)
                            .map_err(|_| ManagedState::Error)?;
                        let _ = store.conn.busy_timeout(Duration::from_secs(DB_BUSY_SECS));
                        if store.ensure_storage_owner(&persist_uin).is_err() {
                            return Err(ManagedState::WrongUin);
                        }
                        crate::store::persist_received_messages(&mut store, &touched)
                            .map_err(|_| ManagedState::Error)?;
                        Ok(())
                    })
                })
                .await;
                match write_res {
                    Ok(Ok(())) => {}
                    Ok(Err(ManagedState::WrongUin)) => {
                        ctx.set_state(ManagedState::WrongUin);
                        break;
                    }
                    Ok(Err(other)) => {
                        ctx.set_state(other);
                    }
                    Err(_) => {
                        ctx.set_state(ManagedState::Error);
                    }
                }
            }
        }
    }
}

/// Start one passive inbound listener for a validated managed headless account.
pub async fn run_managed_inbound(
    session: Arc<tokio::sync::Mutex<Session>>,
    expected_uin: String,
    db_path: String,
    ctx: ManagedStatusContext,
) {
    let snapshot = session.lock().await.clone();
    let check_uin = expected_uin.clone();
    let check_db = db_path.clone();
    let verdict = tokio::task::spawn_blocking(move || {
        validate_managed_session(&snapshot, &check_uin, &check_db)
    })
    .await
    .unwrap_or(ManagedState::Error);
    if verdict != ManagedState::Starting {
        ctx.set_state(verdict);
        return;
    }
    ctx.set_state(ManagedState::Starting);
    let sess_for_socket = session.lock().await.clone();
    let (events, link_status) = crate::socket::spawn_passive_with_status(sess_for_socket);
    let metadata_ctx = ctx.clone();
    let metadata_session = session.lock().await.clone();
    let refresh = async {
        while metadata_ctx.state() == ManagedState::Starting {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        metadata_ctx.refresh_groups(&metadata_session).await;
    };
    let inbound = drive_managed_inbound(session, expected_uin, db_path, ctx, events, link_status);
    tokio::pin!(inbound);
    tokio::select! {
        _ = &mut inbound => {},
        _ = refresh => inbound.await,
    }
}

fn is_fresh(ts: i64, started_ms: i64) -> bool {
    ts <= 0 || crate::clock::normalize_ts_ms(ts) >= started_ms - FRESH_SLACK_MS
}

/// Build the notification payload for the threads touched by one socket frame.
///
/// Only real-time push frames notify: queue pulls right after connecting replay
/// messages that arrived while the account was offline. Outgoing, muted, stale and
/// already-reported messages are skipped.
fn collect_activity(
    account: &AccountProfile,
    touched: &[Thread],
    realtime: bool,
    started_ms: i64,
    notified: &mut HashSet<String>,
) -> Option<BackgroundActivity> {
    if !realtime {
        return None;
    }
    if notified.len() > NOTIFIED_CAP {
        notified.clear();
    }
    let mut banners = Vec::new();
    let mut incoming = 0usize;
    for thread in touched {
        if thread.presentation.muted || thread.unread.is_muted() {
            continue;
        }
        let mut latest = None;
        for message in &thread.messages {
            if message.is_outgoing || !is_fresh(message.ts, started_ms) {
                continue;
            }
            let key = if message.id.is_empty() {
                format!("{}_{}", thread.id, message.ts)
            } else {
                message.id.clone()
            };
            if notified.insert(key) {
                incoming += 1;
                latest = Some(message);
            }
        }
        let Some(latest) = latest else { continue };
        let title = if thread.is_group && !latest.sender.is_empty() {
            format!("{} · {}", latest.sender, thread.name)
        } else {
            thread.name.clone()
        };
        let body = crate::os_notify::compact_text(&latest.text, 96);
        banners.push(BackgroundBanner {
            thread_id: thread.id.clone(),
            title,
            body: if body.is_empty() {
                "[ Đính kèm / Nhãn dán ]".to_string()
            } else {
                body
            },
        });
    }
    if banners.is_empty() {
        return None;
    }
    Some(BackgroundActivity {
        uin: account.uin.clone(),
        account_name: account.display_name.clone(),
        banners,
        incoming,
    })
}
