//! What a visitor can ask of a Windows computer beyond mouse and keyboard: signing out the
//! person who is signed in, or going to the sign-in screen while their programs stay open.
//!
//! The visit breaks off for a moment, because this program goes with the session. It comes back
//! at the sign-in screen, and the visitor's app connects again by itself.

#[cfg(windows)]
use hbb_common::{bail, log, ResultType};

/// The other way round: the helped computer says with this word who is signed in there now.
pub const PERSON: &str = "person ";

/// Drawing: the visitor sends marks with this word, the helped computer answers yes or no.
pub const DRAW: &str = "draw ";

/// One press brings all windows to the visitor's screen, see `soni_windows`. The visitor sends the
/// number of the screen or "back", the answer begins with the same word.
pub const WINDOWS: &str = "windows ";

#[cfg(windows)]
pub fn follow(order: &str) -> ResultType<()> {
    use windows::Win32::System::RemoteDesktop::{WTSDisconnectSession, WTSLogoffSession};

    let Some(session) = crate::platform::get_current_process_session_id() else {
        bail!("The session is not known.");
    };
    // At the sign-in screen there is nobody to sign out.
    if crate::platform::is_root() {
        crate::soni_printer::user_of(session)?;
    }
    log::info!("Asked by the visitor: {order}");
    unsafe {
        match order {
            "sign-out" => WTSLogoffSession(None, session, false)?,
            "switch-user" => WTSDisconnectSession(None, session, false)?,
            _ => bail!("This order is not known here."),
        }
    }
    Ok(())
}
