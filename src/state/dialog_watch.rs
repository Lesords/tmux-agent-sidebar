//! Waiting acceleration: Claude Code paints a permission dialog instantly
//! but emits its Notification hook — our waiting signal — ~6s later
//! (measured 2026-10-03). While the sidebar is open, its 1s refresh can
//! look at running panes' screen bottom and flip them to Waiting as soon
//! as the dialog is actually visible. The hook's later write lands on the
//! same value (idempotent), so this only moves the transition earlier for
//! every @pane_status reader (sidebar rows, picker, agent-server).

use crate::tmux;

/// A pending dialog is the bottom-most UI: the confirm footer ("Esc to
/// cancel" … "y to continue · n to cancel") must be the LAST non-empty
/// line, with numbered options above it. Footer text mid-screen is a
/// quoted transcript echo, not a live dialog.
pub(crate) fn screen_shows_dialog(bottom: &str) -> bool {
    let last = bottom.lines().filter(|l| !l.trim().is_empty()).last();
    let Some(last) = last else { return false };
    let footer_last = last.contains("Esc to cancel") || last.contains("Enter to confirm")
        || (last.contains("y to continue") && last.contains("n to cancel"));
    if !footer_last {
        return false;
    }
    let numbered = bottom.lines().any(|l| {
        let t = l.trim_start_matches([' ', '❯', '>']);
        let mut cs = t.chars();
        matches!(cs.next(), Some('1'..='9'))
            && matches!(cs.next(), Some('.' | ')'))
            && cs.next().map_or(false, |c| c == ' ')
    });
    numbered || last.contains("y to continue")
}

/// Bottom ~10 rendered lines of the pane — the only place a LIVE dialog
/// sits; answered ones scroll up out of this window.
pub(crate) fn pane_shows_dialog(pane_id: &str) -> bool {
    match tmux::run_tmux_capture(&["capture-pane", "-p", "-S", "-10", "-t", pane_id]) {
        Ok(out) => screen_shows_dialog(&out),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::screen_shows_dialog;

    #[test]
    fn tool_permission_dialog_is_detected() {
        let bottom = "
 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, allow reading from /etc from this project
   3. Yes, and switch to auto mode · auto mode handles these prompts for you
   4. No
 Esc to cancel · Tab to amend
";
        assert!(screen_shows_dialog(bottom));
    }

    #[test]
    fn notice_dialog_is_detected() {
        let bottom = "
 ❯ 1. Yes
   2. Not now
   3. Don't show again
 Enter to confirm · Esc to cancel
";
        assert!(screen_shows_dialog(bottom));
    }

    #[test]
    fn yn_banner_is_detected() {
        let bottom = "
 However, this session isn't eligible.
 y to continue · n to cancel
";
        assert!(screen_shows_dialog(bottom));
    }

    #[test]
    fn working_widget_is_not_a_dialog() {
        let bottom = "
· Dilly-dallying… (2m 9s · ↓ 7.4k tokens)
────────────────────────────────
❯
────────────────────────────────
  proj git:(main*) | [glm-5.3[1m]] █░░░░░ 10% | 1 CLAUDE.md
  ⏵⏵ auto mode on (shift+tab to cycle) · ← 3 agents
";
        assert!(!screen_shows_dialog(bottom));
    }

    #[test]
    fn hint_without_numbered_options_is_ignored() {
        let bottom = "
 some transcript line mentioning Esc to cancel in prose
 another plain line
";
        assert!(!screen_shows_dialog(bottom));
    }

    #[test]
    fn quoted_dialog_text_mid_screen_is_not_live() {
        let bottom = "
 ❯ 1. Yes
   2. No
 Esc to cancel · Tab to amend
─ continuation of the transcript below the quote ─
❯
";
        assert!(!screen_shows_dialog(bottom));
    }

    #[test]
    fn queued_message_above_footer_is_still_live() {
        let bottom = "
❯ 可以，那就改成按行序来分配键位
 Do you want to proceed?
 ❯ 1. Yes
   2. No
 Esc to cancel · Tab to amend
";
        assert!(screen_shows_dialog(bottom));
    }
}
