//! In-memory notification feed modelled on OneClient: an inbox of entries with
//! read/unread state and actions, plus short-lived toasts that pause on hover.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long a toast stays on screen before it slides away.
pub const TOAST_TTL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Info,
    Success,
    Warning,
    Error,
}

/// What a notification button does when pressed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActionKind {
    ShowUpdate,
    OpenConsole,
    OpenSettingsAccounts,
}

#[derive(Clone, Debug)]
pub struct Action {
    pub label: String,
    pub kind: ActionKind,
}

impl Action {
    pub fn new(label: impl Into<String>, kind: ActionKind) -> Self {
        Self { label: label.into(), kind }
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: u64,
    pub level: Level,
    pub title: String,
    pub body: String,
    pub read: bool,
    /// Unix time in milliseconds, for the relative timestamp in the list.
    pub created_ms: u64,
    pub actions: Vec<Action>,
    /// Toast-only entries never appear in the notification center.
    pub toast_only: bool,
    /// Set while the toast is on screen; `None` once it expired or was never shown.
    pub toast_until: Option<Instant>,
    /// Optional dedupe key: pushing again with the same key keeps one entry.
    key: String,
}

impl Entry {
    pub fn has_toast(&self) -> bool {
        self.toast_until.is_some()
    }
}

/// Fraction of the toast timer still left, 0..=1.
pub fn toast_left(entry: &Entry, now: Instant) -> f32 {
    let Some(until) = entry.toast_until else { return 0.0 };
    let left = until.saturating_duration_since(now).as_secs_f32();
    (left / TOAST_TTL.as_secs_f32()).clamp(0.0, 1.0)
}

#[derive(Default)]
pub struct Notifications {
    /// Newest first.
    entries: Vec<Entry>,
    next_id: u64,
    center_open: bool,
    /// While a toast is hovered every toast's timer pauses.
    paused: bool,
    last_tick: Option<Instant>,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Notifications {
    /// Records an event in the inbox and shows a toast for it.
    pub fn push(&mut self, level: Level, title: impl Into<String>, body: impl Into<String>) -> u64 {
        self.insert(level, title.into(), body.into(), Vec::new(), "", false, true)
    }

    /// Like [`push`](Self::push) but with buttons and an optional dedupe key.
    #[allow(clippy::too_many_arguments)]
    pub fn push_action(&mut self, key: &str, level: Level, title: impl Into<String>, body: impl Into<String>, actions: Vec<Action>) -> u64 {
        self.insert(level, title.into(), body.into(), actions, key, false, true)
    }

    /// Records an event in the inbox only, without a toast.
    pub fn push_silent(&mut self, level: Level, title: impl Into<String>, body: impl Into<String>) -> u64 {
        self.insert(level, title.into(), body.into(), Vec::new(), "", false, false)
    }

    /// A quick message that only appears as a toast and is never kept in the inbox.
    pub fn toast(&mut self, level: Level, title: impl Into<String>, body: impl Into<String>) -> u64 {
        self.insert(level, title.into(), body.into(), Vec::new(), "", true, true)
    }

    fn insert(
        &mut self,
        level: Level,
        title: String,
        body: String,
        actions: Vec<Action>,
        key: &str,
        toast_only: bool,
        with_toast: bool,
    ) -> u64 {
        if !key.is_empty() {
            if let Some(existing) = self.entries.iter().find(|e| e.key == key) {
                return existing.id;
            }
        }
        let id = self.next_id + 1;
        self.next_id = id;
        let now = Instant::now();
        self.entries.insert(
            0,
            Entry {
                id,
                level,
                title,
                body,
                read: false,
                created_ms: now_ms(),
                actions,
                toast_only,
                toast_until: with_toast.then_some(now + TOAST_TTL),
                key: key.to_owned(),
            },
        );
        id
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Advances the toast timers, pausing them while hovered, and drops expired toasts.
    pub fn tick(&mut self, now: Instant) {
        if self.paused {
            if let Some(last) = self.last_tick {
                let delta = now.saturating_duration_since(last);
                for entry in &mut self.entries {
                    if let Some(until) = entry.toast_until.as_mut() {
                        *until += delta;
                    }
                }
            }
        }
        self.last_tick = Some(now);
        self.entries.retain_mut(|entry| {
            if entry.toast_until.is_some_and(|until| until <= now) {
                if entry.toast_only {
                    return false;
                }
                entry.toast_until = None;
            }
            true
        });
    }

    /// Entries shown in the notification center, newest first.
    pub fn inbox(&self) -> Vec<Entry> {
        self.entries.iter().filter(|e| !e.toast_only).cloned().collect()
    }

    /// Toasts currently on screen. While the center is open only ephemeral ones stay,
    /// because the list already shows the rest.
    pub fn toasts(&self) -> Vec<Entry> {
        self.entries
            .iter()
            .filter(|e| e.has_toast() && (!self.center_open || e.toast_only))
            .cloned()
            .collect()
    }

    pub fn unread_count(&self) -> usize {
        self.entries.iter().filter(|e| !e.toast_only && !e.read).count()
    }

    pub fn center_open(&self) -> bool {
        self.center_open
    }

    pub fn toggle_center(&mut self) {
        self.center_open = !self.center_open;
    }

    pub fn open_center(&mut self) {
        self.center_open = true;
    }

    pub fn close_center(&mut self) {
        self.center_open = false;
    }

    pub fn mark_read(&mut self, id: u64) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.read = true;
        }
    }

    pub fn dismiss(&mut self, id: u64) {
        self.entries.retain(|e| e.id != id);
    }

    /// Dismisses everything in the inbox; ephemeral toasts time out on their own.
    pub fn clear_all(&mut self) {
        self.entries.retain(|e| e.toast_only);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbox_and_toasts_follow_oneclient_rules() {
        let mut n = Notifications::default();
        n.push(Level::Info, "Hello", "World");
        n.toast(Level::Success, "Quick", "Only a toast");
        assert_eq!(n.inbox().len(), 1);
        assert_eq!(n.unread_count(), 1);
        assert_eq!(n.toasts().len(), 2);

        // Opening the center hides inbox toasts but keeps ephemeral ones.
        n.toggle_center();
        assert_eq!(n.toasts().len(), 1);
        n.close_center();

        let id = n.inbox()[0].id;
        n.mark_read(id);
        assert_eq!(n.unread_count(), 0);

        // After the TTL only inbox entries survive, without a toast.
        n.tick(Instant::now() + TOAST_TTL + Duration::from_millis(50));
        assert_eq!(n.toasts().len(), 0);
        assert_eq!(n.inbox().len(), 1);
        assert!(n.inbox()[0].read);

        n.push_silent(Level::Warning, "Quiet", "No toast");
        assert_eq!(n.toasts().len(), 0);
        n.dismiss(id);
        assert_eq!(n.inbox().len(), 1);
        n.clear_all();
        assert!(n.inbox().is_empty());
    }

    #[test]
    fn dedupes_by_key_and_pauses_toasts_on_hover() {
        let mut n = Notifications::default();
        let a = n.push_action("update-1.2", Level::Info, "Update available", "v1.2", vec![Action::new("Show update", ActionKind::ShowUpdate)]);
        let b = n.push_action("update-1.2", Level::Info, "Update available", "v1.2", Vec::new());
        assert_eq!(a, b);
        assert_eq!(n.inbox().len(), 1);

        n.set_paused(true);
        let start = Instant::now();
        n.tick(start);
        n.tick(start + Duration::from_secs(3));
        // Pausing shifts the deadline by the paused time, so the toast is still up.
        n.set_paused(false);
        n.tick(start + Duration::from_secs(6));
        assert_eq!(n.toasts().len(), 1);
        assert!(toast_left(&n.toasts()[0], start + Duration::from_secs(6)) > 0.0);
    }
}
