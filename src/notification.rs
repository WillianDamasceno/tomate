use notify_rust::{Hint, Notification, NotificationHandle};
use std::sync::Mutex;

pub fn message(completed: &str, next: &str, auto_transition: bool) -> (String, String) {
    let summary = format!("{completed} complete");
    let body = if auto_transition {
        format!("{next} started.")
    } else {
        format!("{next} is next.")
    };
    (summary, body)
}

fn send(summary: &str, body: &str) -> Result<(), notify_rust::error::Error> {
    // GNOME removes an application's notifications when its D-Bus sender disconnects.
    // Reuse one handle so repeated alerts keep the same connection and replace stale text.
    static CURRENT: Mutex<Option<NotificationHandle>> = Mutex::new(None);
    let mut current = CURRENT.lock().unwrap_or_else(|err| err.into_inner());
    if let Some(handle) = current.as_mut() {
        handle.summary(summary).body(body);
        if handle.update().is_ok() {
            return Ok(());
        }
        // Reconnect if the desktop notification service restarted.
        *current = None;
    }

    let desktop_id = std::env::var("FLATPAK_ID").unwrap_or_else(|_| "tomate".into());
    *current = Some(
        Notification::new()
            .appname("Tomate")
            .icon(&desktop_id)
            .hint(Hint::DesktopEntry(desktop_id))
            .summary(summary)
            .body(body)
            .show()?,
    );
    Ok(())
}

pub fn spawn(summary: String, body: String) {
    // Keep blocking D-Bus calls off GPUI's executor threads.
    std::thread::spawn(move || {
        if let Err(error) = send(&summary, &body) {
            eprintln!("Could not send notification: {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_manual_and_auto_transition_messages() {
        assert_eq!(
            message("Focus", "Short break", false),
            ("Focus complete".into(), "Short break is next.".into())
        );
        assert_eq!(
            message("Short break", "Focus", true),
            ("Short break complete".into(), "Focus started.".into())
        );
    }
}
