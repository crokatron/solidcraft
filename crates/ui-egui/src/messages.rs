//! Messages (#2763): every status message of this run, kept so it can be read and copied after
//! the status chip has faded. Help › Messages… and a click on the chip open the window; the
//! control channel reads them as `ui.messages`.

use std::collections::VecDeque;

use egui::{RichText, vec2};
use serde_json::{Value, json};

use crate::SolveApp;
use solidcraft_theme::Tokens;
use solidcraft_ui_text::{format, tr};

/// Ordinary or dismissed history entries kept (oldest go first). Active file notices are protected.
pub const KEEP: usize = 200;
/// The longest message kept, in characters (a longer one is cut, saying so).
const MAX_CHARS: usize = 4000;

/// One status message.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub text: String,
    pub error: bool,
    /// When it last came (ms since the Unix epoch).
    pub at: f64,
    /// How many times in a row it came.
    pub count: u32,
    /// Explicit file-operation location; never inferred from arbitrary diagnostic text.
    pub folder: Option<String>,
    pub dismissed: bool,
}

#[derive(Default)]
pub struct Messages {
    /// Oldest first.
    list: VecDeque<Message>,
    /// The window is open.
    pub open: bool,
}

impl Messages {
    /// Keep a message: the same one again in a row counts up instead.
    pub fn push(&mut self, text: &str, error: bool, at: f64) {
        self.insert(text, error, at, None);
    }

    fn insert(&mut self, text: &str, error: bool, at: f64, folder: Option<String>) {
        // The explicit file-operation path is supplied before trimming; ordinary
        // diagnostic text never acquires a folder or joins a file event.
        if error {
            log::warn!("{text}");
        } else {
            log::info!("{text}");
        }
        let text =
            if text.chars().count() > MAX_CHARS { format!("{}…", text.chars().take(MAX_CHARS).collect::<String>()) } else { text.to_string() };
        if folder.is_some()
            && let Some(index) = self.list.iter().position(|m| !m.dismissed && m.folder == folder && m.text == text && m.error == error)
            && let Some(mut message) = self.list.remove(index)
        {
            message.count = message.count.saturating_add(1);
            message.at = at;
            // A repeated export is the newest event, even if statuses or other
            // exports occurred between the two. Keep just one active notice.
            self.list.push_back(message);
            self.trim_history();
            return;
        }
        if let Some(last) = self.list.back_mut()
            && last.text == text
            && last.error == error
            && last.folder == folder
        {
            last.count = last.count.saturating_add(1);
            last.at = at;
            if folder.is_some() {
                last.dismissed = false;
            }
        } else {
            self.list.push_back(Message { text, error, at, count: 1, folder, dismissed: false });
        }
        self.trim_history();
    }

    fn trim_history(&mut self) {
        // Active file notices stay until explicit dismissal. Only ordinary and
        // dismissed entries consume the bounded history budget.
        let mut excess = self.list.iter().filter(|m| m.folder.is_none() || m.dismissed).count().saturating_sub(KEEP);
        if excess > 0 {
            self.list.retain(|m| {
                if excess > 0 && (m.folder.is_none() || m.dismissed) {
                    excess -= 1;
                    false
                } else {
                    true
                }
            });
        }
    }

    /// Oldest first.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Message> + ExactSizeIterator {
        self.list.iter()
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn file(&mut self, text: &str, path: &str, at: f64) {
        let folder = std::path::Path::new(path).parent().map(|p| p.to_string_lossy().into_owned()).filter(|p| !p.is_empty());
        self.insert(text, false, at, folder);
    }

    pub fn pending(&self) -> Option<&Message> {
        self.list.iter().rev().find(|m| m.folder.is_some() && !m.dismissed)
    }

    pub fn dismiss(&mut self, at: f64) {
        for message in &mut self.list {
            if message.at == at {
                message.dismissed = true;
            }
        }
        self.trim_history();
    }

    pub fn dismiss_all(&mut self) {
        for message in &mut self.list {
            message.dismissed = true;
        }
        self.trim_history();
    }

    /// The messages as text, oldest first, one per line: how long ago, `error:` for errors, the
    /// text and the repeat count.
    pub fn as_text(&self, now: f64) -> String {
        self.list.iter().map(|m| format!("{}\t{}", ago(now, m.at), line(m))).collect::<Vec<_>>().join("\n")
    }
}

/// A message as one line: `error:` for errors, and `(×n)` when it came more than once.
fn line(m: &Message) -> String {
    let repeats = if m.count > 1 { format!(" (×{})", m.count) } else { String::new() };
    format!("{}{}{repeats}", if m.error { "error: " } else { "" }, m.text)
}

/// How long ago `at` was, at `now` (both ms): seconds, minutes or hours.
pub(crate) fn ago(now: f64, at: f64) -> String {
    let s = ((now - at) / 1000.0).max(0.0).floor();
    let (id, n) = if s < 60.0 {
        ("messages.ago_s", s)
    } else if s < 3600.0 {
        ("messages.ago_min", (s / 60.0).floor())
    } else {
        ("messages.ago_h", (s / 3600.0).floor())
    };
    format(id, &[("n", &format!("{n:.0}"))])
}

/// `ui.messages`: `clear?: true` empties the list, `open?: bool` shows or hides the window; the
/// reply lists them, oldest first (`text`, `error`, `at` in ms since the epoch, `count`).
pub fn control(app: &mut SolveApp, p: &Value) -> Value {
    if p.get("clear").and_then(Value::as_bool) == Some(true) {
        app.messages.clear();
    }
    if let Some(open) = p.get("open").and_then(Value::as_bool) {
        app.messages.open = open;
    }
    let list: Vec<Value> = app
        .messages
        .iter()
        .map(|m| json!({"text": m.text, "error": m.error, "at": m.at, "count": m.count, "folder":m.folder,"dismissed":m.dismissed}))
        .collect();
    json!({ "messages": list, "open": app.messages.open })
}

/// The Messages window.
pub fn show(app: &mut SolveApp, ctx: &egui::Context) {
    if !app.messages.open {
        return;
    }
    let t = Tokens::get();
    let now = crate::now_ms();
    let (closed, _) = crate::ui_kit::Window::new(egui::Id::unique("sc_messages"), "list", tr!("notifications.title"))
        .fields()
        .actions("", "", None)
        .show(ctx, true, |ui| {
            ui.horizontal(|ui| {
                let copy = crate::ui_kit::button(ui, tr!("messages.copy_all"), crate::ui_kit::Button::Enabled(app.messages.iter().len() > 0));
                crate::scenario::publish_handle("messages:copy", copy.rect.center());
                if copy.clicked() {
                    ctx.copy_text(app.messages.as_text(now));
                }
                let clear = crate::ui_kit::button(ui, tr!("messages.clear"), crate::ui_kit::Button::Enabled(app.messages.iter().len() > 0));
                crate::scenario::publish_handle("messages:clear", clear.rect.center());
                if clear.clicked() {
                    app.messages.clear();
                }
                let dismiss = crate::ui_kit::button(ui, tr("notifications.dismiss_all"), crate::ui_kit::Button::Normal);
                crate::scenario::publish_handle("notifications:dismiss-all", dismiss.rect.center());
                if dismiss.clicked() {
                    app.messages.dismiss_all();
                    app.status = None;
                }
            });
            ui.separator();
            if app.messages.iter().len() == 0 {
                ui.label(RichText::new(tr!("messages.none")).color(t.text_dim));
                return;
            }
            egui::ScrollArea::vertical().max_height(solidcraft_theme::Tokens::get().form_card_width).auto_shrink([false, true]).show(ui, |ui| {
                let rows: Vec<_> = app.messages.iter().rev().cloned().collect();
                for (index, m) in rows.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.add_sized(vec2(70.0, 14.0), egui::Label::new(RichText::new(ago(now, m.at)).small().color(t.text_dim)));
                        let text = RichText::new(line(m)).color(if m.error { t.error } else { t.text });
                        ui.add(egui::Label::new(text).wrap().selectable(true));
                    });
                    if let Some(folder) = &m.folder {
                        ui.horizontal(|ui| {
                            let copy = crate::ui_kit::button(ui, tr("notifications.copy_folder"), crate::ui_kit::Button::Normal);
                            crate::scenario::publish_handle(&format!("notifications:copy-folder:{index}"), copy.rect.center());
                            if copy.clicked() {
                                ctx.copy_text(folder.clone());
                            }
                            if !m.dismissed && crate::ui_kit::button(ui, tr("notifications.dismiss"), crate::ui_kit::Button::Normal).clicked() {
                                app.messages.dismiss(m.at);
                            }
                        });
                    }
                }
            });
        });
    if closed {
        app.messages.open = false;
    }
    // The ages tick on while it is open.
    ctx.request_repaint_after(std::time::Duration::from_secs(1));
}

#[cfg(test)]
mod tests {
    use super::{KEEP, Messages};

    #[test]
    fn repeats_count_up_and_the_oldest_go_past_the_limit() {
        crate::i18n::install();
        let mut m = Messages::default();
        m.push("Box done", false, 1000.0);
        m.push("Box done", false, 2000.0);
        m.push("`face` is required", true, 3000.0);
        let got: Vec<(&str, bool, u32)> = m.iter().map(|x| (x.text.as_str(), x.error, x.count)).collect();
        assert_eq!(got, [("Box done", false, 2), ("`face` is required", true, 1)]);
        assert_eq!(m.as_text(63_000.0), "1 min ago\tBox done (×2)\n1 min ago\terror: `face` is required");
        for i in 0..KEEP + 5 {
            m.push(&format!("message {i}"), false, 0.0);
        }
        assert_eq!(m.iter().len(), KEEP);
        assert_eq!(m.iter().next().map(|x| x.text.as_str()), Some("message 5"), "the oldest went first");
    }

    #[test]
    fn a_very_long_message_is_cut() {
        let mut m = Messages::default();
        m.push(&"x".repeat(10_000), true, 0.0);
        assert_eq!(m.iter().next().map(|x| x.text.chars().count()), Some(4001));
        m.push(&"x".repeat(10_000), true, 1.0);
        assert_eq!(m.iter().len(), 1, "repeated long ordinary text still coalesces after display normalization");
        assert_eq!(m.iter().next().unwrap().count, 2);
    }

    #[test]
    fn file_notifications_survive_later_status_and_dismiss_independently() {
        let mut m = Messages::default();
        m.file("Exported first", "C:/Projects/My Door/first.step", 1.0);
        m.push("Selection changed", false, 2.0);
        assert_eq!(m.pending().and_then(|m| m.folder.as_deref()), Some("C:/Projects/My Door"));
        m.file("Exported second", "C:/Projects/My Door/second.x_t", 3.0);
        m.dismiss(3.0);
        assert_eq!(m.pending().map(|m| m.text.as_str()), Some("Exported first"));
        m.dismiss_all();
        assert!(m.pending().is_none());
        assert_eq!(m.iter().len(), 3, "dismissal must retain notification history");
    }

    #[test]
    fn undismissed_file_notices_survive_history_eviction_and_new_exports() {
        let mut m = Messages::default();
        m.file("Exported first", "C:/Projects/First/first.step", 1.0);
        for i in 0..KEEP + 25 {
            m.push(&format!("status {i}"), false, 10.0 + i as f64);
        }
        assert_eq!(m.iter().filter(|m| m.folder.is_none() || m.dismissed).count(), KEEP);
        assert_eq!(m.pending().map(|m| m.text.as_str()), Some("Exported first"));
        assert_eq!(m.pending().and_then(|m| m.folder.as_deref()), Some("C:/Projects/First"));
        m.file("Exported second", "C:/Projects/Second/second.x_t", 1000.0);
        assert_eq!(m.iter().len(), KEEP + 2);
        assert_eq!(m.pending().map(|m| m.text.as_str()), Some("Exported second"));
        m.dismiss(1000.0);
        assert_eq!(m.pending().map(|m| m.text.as_str()), Some("Exported first"));
        assert_eq!(m.iter().filter(|m| m.folder.is_none() || m.dismissed).count(), KEEP);
        m.dismiss(1.0);
        assert!(m.pending().is_none());
        assert_eq!(m.iter().len(), KEEP, "dismissed exports rejoin the bounded history");
        m.clear();
        assert_eq!(m.iter().len(), 0);
    }

    #[test]
    fn repeated_active_exports_coalesce_across_statuses_and_other_file_events() {
        let mut m = Messages::default();
        m.file("Exported model", "C:/Projects/Model/part.step", 1.0);
        m.push("Exported model", false, 2.0);
        assert_eq!(m.iter().len(), 2, "ordinary text cannot absorb an explicit file event");
        assert!(m.iter().next_back().unwrap().folder.is_none());
        assert_eq!(m.pending().unwrap().count, 1);
        m.file("Exported other", "C:/Projects/Other/other.x_t", 3.0);
        m.file("Exported model", "C:/Projects/Model/part.step", 4.0);
        assert_eq!(m.iter().len(), 3, "interleaved repeats retain one active notice for that file event");
        assert_eq!(m.iter().next_back().map(|m| m.text.as_str()), Some("Exported model"));
        assert_eq!((m.pending().unwrap().at, m.pending().unwrap().count), (4.0, 2));
        assert_eq!(m.pending().and_then(|m| m.folder.as_deref()), Some("C:/Projects/Model"));
        m.push("Exported model", false, 5.0);
        assert_eq!(m.iter().len(), 4);
        assert_eq!((m.pending().unwrap().at, m.pending().unwrap().count), (4.0, 2));
        m.file("Exported model", "C:/Projects/Model/part.step", 6.0);
        assert_eq!(m.iter().len(), 4);
        assert_eq!((m.pending().unwrap().at, m.pending().unwrap().count), (6.0, 3));
        m.dismiss(6.0);
        assert_eq!(m.pending().map(|m| m.text.as_str()), Some("Exported other"));
        m.dismiss_all();
        assert!(m.pending().is_none());
        assert_eq!(m.iter().len(), 4, "dismissing a short history keeps its entries");
    }

    #[test]
    fn more_than_keep_distinct_active_exports_require_explicit_dismissal() {
        let mut m = Messages::default();
        for i in 0..KEEP + 10 {
            m.file(&format!("Exported part {i}"), &format!("C:/Projects/Part{i}/part.step"), i as f64);
        }
        assert_eq!(m.iter().len(), KEEP + 10);
        assert_eq!(m.iter().next().map(|m| m.text.as_str()), Some("Exported part 0"));
        for i in 0..KEEP + 5 {
            m.push(&format!("later status {i}"), false, 1000.0 + i as f64);
        }
        assert_eq!(m.iter().filter(|m| m.folder.is_some() && !m.dismissed).count(), KEEP + 10);
        assert_eq!(m.iter().filter(|m| m.folder.is_none() || m.dismissed).count(), KEEP);
        // A new explicit event must receive its folder before history trimming.
        m.file("Exported newest", "C:/Projects/Newest/last.step", 2000.0);
        assert_eq!(m.pending().and_then(|m| m.folder.as_deref()), Some("C:/Projects/Newest"));
        assert_eq!(m.iter().filter(|m| m.folder.is_some() && !m.dismissed).count(), KEEP + 11);
        m.dismiss_all();
        assert!(m.pending().is_none());
        assert_eq!(m.iter().len(), KEEP);
        m.clear();
        assert_eq!(m.iter().len(), 0);
    }

    #[test]
    fn file_notification_stays_after_timeout_and_opens_center() {
        let mut h = crate::scenario::Harness::new();
        h.app.home.open = false;
        h.app.messages.file("Exported test", "C:/Projects/My Door/test.step", crate::now_ms() - 60_000.0);
        h.frames(3);
        assert!(h.app.messages.pending().is_some(), "file notification remains pending after its timeout");
        h.step(&serde_json::json!({"click":{"handle":"status:chip"}})).unwrap();
        assert!(h.app.messages.open);
        assert!(crate::scenario::handle_at("notifications:copy-folder:0").is_some());
        h.step(&serde_json::json!({"click":{"handle":"notifications:dismiss-all"}})).unwrap();
        assert!(h.app.messages.pending().is_none());
        assert_eq!(h.app.messages.iter().len(), 1);
    }

    /// Status messages land in the list, a click on the chip and Help › Messages… open the window,
    /// and `ui.messages` reads, opens and clears it.
    #[test]
    fn status_messages_are_kept_and_the_window_opens() {
        use serde_json::json;
        let mut h = crate::scenario::Harness::new();
        h.app.home.open = false;
        h.app.set_status("STEP export needs a solid body", true);
        h.app.set_status("Box done", false);
        h.frames(2);
        let chip = crate::scenario::handle_at("status:chip").expect("the chip is drawn");
        h.call("ui.click", json!({"x": chip.x, "y": chip.y}));
        h.frames(2);
        assert!(h.app.messages.open, "a click on the chip opens the messages");
        assert!(crate::scenario::handle_at("messages:copy").is_some());
        let out = h.call("ui.messages", json!({}));
        let texts: Vec<&str> = out["result"]["messages"].as_array().into_iter().flatten().filter_map(|m| m["text"].as_str()).collect();
        assert_eq!(texts, ["STEP export needs a solid body", "Box done"], "{out}");
        assert_eq!(out["result"]["messages"][0]["error"], true);
        let out = h.call("ui.messages", json!({"clear": true, "open": false}));
        assert_eq!((out["result"]["messages"].as_array().map(Vec::len), out["result"]["open"].as_bool()), (Some(0), Some(false)));
        crate::help::run(&mut h.app, &h.ctx.clone(), "messages");
        assert!(h.app.messages.open, "Help › Messages… opens it too");
    }
}
