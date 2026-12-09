use crate::{Context, connect, pick_session};
use beacon_core::SessionState;
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

pub const EXIT_TIMEOUT: u8 = 2;
pub const EXIT_ENDED: u8 = 3;
pub const EXIT_FAILED: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitTarget {
    Done,
    NeedsYou,
    Ended,
}

impl WaitTarget {
    pub fn parse(text: &str) -> Option<WaitTarget> {
        match text {
            "done" => Some(WaitTarget::Done),
            "needs-you" => Some(WaitTarget::NeedsYou),
            "ended" => Some(WaitTarget::Ended),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            WaitTarget::Done => "done",
            WaitTarget::NeedsYou => "needs-you",
            WaitTarget::Ended => "ended",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Reached,
    Ended,
    Failed,
}

pub fn outcome(target: WaitTarget, state: SessionState) -> Option<Outcome> {
    match (target, state) {
        (WaitTarget::Ended, SessionState::Ended) => Some(Outcome::Reached),
        (_, SessionState::Ended) => Some(Outcome::Ended),
        (WaitTarget::Done, SessionState::Done | SessionState::Idle) => Some(Outcome::Reached),
        (WaitTarget::Done, SessionState::Error) => Some(Outcome::Failed),
        (WaitTarget::NeedsYou, SessionState::Stalled | SessionState::Error) => {
            Some(Outcome::Reached)
        }
        (WaitTarget::NeedsYou, state) if state.needs_input() => Some(Outcome::Reached),
        _ => None,
    }
}

pub fn run(
    home: &Path,
    prefix: &str,
    timeout: Option<u64>,
    target: WaitTarget,
) -> Result<ExitCode, String> {
    let updates = connect(home)?
        .subscribe()
        .context("cannot subscribe to the Beacon core")?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for update in updates {
            if sender.send(update).is_err() {
                return;
            }
        }
    });
    let deadline =
        timeout.and_then(|seconds| Instant::now().checked_add(Duration::from_secs(seconds)));
    let mut watched: Option<String> = None;
    loop {
        let received = match deadline {
            Some(deadline) => {
                receiver.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            }
            None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let reply = match received {
            Ok(reply) => reply.context("the Beacon subscription failed")?,
            Err(RecvTimeoutError::Timeout) => {
                eprintln!(
                    "beacon: session {} did not become {} within {} seconds",
                    watched.as_deref().unwrap_or(prefix),
                    target.label(),
                    timeout.unwrap_or_default()
                );
                return Ok(ExitCode::from(EXIT_TIMEOUT));
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err("the Beacon core closed the connection".to_string());
            }
        };
        let Some(snapshot) = reply.snapshot else {
            continue;
        };
        let session_id = match &watched {
            Some(session_id) => session_id.clone(),
            None => {
                let session_id = pick_session(&snapshot, prefix)?;
                watched = Some(session_id.clone());
                session_id
            }
        };
        let state = snapshot
            .sessions
            .iter()
            .find(|session| session.session_id == session_id)
            .map_or(SessionState::Ended, |session| session.state);
        match outcome(target, state) {
            Some(Outcome::Reached) => {
                println!("Session {session_id} is {}.", target.label());
                return Ok(ExitCode::SUCCESS);
            }
            Some(Outcome::Ended) => {
                eprintln!(
                    "beacon: session {session_id} ended before it became {}",
                    target.label()
                );
                return Ok(ExitCode::from(EXIT_ENDED));
            }
            Some(Outcome::Failed) => {
                eprintln!("beacon: session {session_id} stopped with an API error");
                return Ok(ExitCode::from(EXIT_FAILED));
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SessionState::*;

    const STATES: [SessionState; 11] = [
        Starting,
        Working,
        NeedsPermission,
        NeedsAnswer,
        NeedsPlanApproval,
        NeedsMcpInput,
        Done,
        Error,
        Idle,
        Stalled,
        Ended,
    ];

    fn reached(target: WaitTarget) -> Vec<SessionState> {
        STATES
            .into_iter()
            .filter(|state| outcome(target, *state) == Some(Outcome::Reached))
            .collect()
    }

    #[test]
    fn done_is_a_finished_turn() {
        assert_eq!(reached(WaitTarget::Done), [Done, Idle]);
        assert_eq!(outcome(WaitTarget::Done, Error), Some(Outcome::Failed));
        assert_eq!(outcome(WaitTarget::Done, Working), None);
        assert_eq!(outcome(WaitTarget::Done, Starting), None);
    }

    #[test]
    fn needs_you_is_a_request_a_stall_or_an_error() {
        assert_eq!(
            reached(WaitTarget::NeedsYou),
            [
                NeedsPermission,
                NeedsAnswer,
                NeedsPlanApproval,
                NeedsMcpInput,
                Error,
                Stalled
            ]
        );
        assert_eq!(outcome(WaitTarget::NeedsYou, Done), None);
        assert_eq!(outcome(WaitTarget::NeedsYou, Working), None);
    }

    #[test]
    fn an_ended_session_is_the_target_only_for_ended() {
        assert_eq!(reached(WaitTarget::Ended), [Ended]);
        for target in [WaitTarget::Done, WaitTarget::NeedsYou] {
            assert_eq!(outcome(target, Ended), Some(Outcome::Ended));
        }
    }

    #[test]
    fn targets_parse_by_their_help_names() {
        assert_eq!(WaitTarget::parse("done"), Some(WaitTarget::Done));
        assert_eq!(WaitTarget::parse("needs-you"), Some(WaitTarget::NeedsYou));
        assert_eq!(WaitTarget::parse("ended"), Some(WaitTarget::Ended));
        assert_eq!(WaitTarget::parse("needs_you"), None);
        assert_eq!(WaitTarget::parse(""), None);
    }
}
