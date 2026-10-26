use std::fmt;

pub const BASE_URL: &str = "https://api.infrai.cc/v1";
pub const CANONICAL_IMPORT: &str = "infrai.auth.session.list_for_user";
pub const SESSION_LIST_PATH: &str = "/v1/auth/session/list_for_user/{user_id}";
pub const SESSION_REVOKE_PATH: &str = "/v1/auth/session/revoke/{session_id}";
pub const KEY_CREATE_PATH: &str = "/v1/account/keys/create";
pub const KEY_REVOKE_PATH: &str = "/v1/account/keys/revoke/{id}";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeletionError {
    MissingUserId,
    MissingKeyId,
    Api(String),
}

impl fmt::Display for DeletionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingUserId => write!(f, "user_id is required"),
            Self::MissingKeyId => write!(f, "key_id is required"),
            Self::Api(message) => write!(f, "Infrai rejected the request: {message}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletionPlan {
    pub user_id: String,
    pub session_ids: Vec<String>,
    pub credential_id: String,
}

pub trait AccountApi {
    fn list_sessions(&self, user_id: &str) -> Result<Vec<Session>, DeletionError>;
    fn revoke_session(&self, session_id: &str) -> Result<(), DeletionError>;
    fn revoke_credential(&self, key_id: &str) -> Result<(), DeletionError>;
}

pub async fn delete_account<A: AccountApi>(
    api: &A,
    user_id: &str,
    key_id: &str,
) -> Result<DeletionPlan, DeletionError> {
    if user_id.is_empty() {
        return Err(DeletionError::MissingUserId);
    }
    if key_id.is_empty() {
        return Err(DeletionError::MissingKeyId);
    }

    let sessions = api.list_sessions(user_id)?;
    let session_ids = sessions.into_iter().map(|session| session.id).collect::<Vec<_>>();
    for session_id in &session_ids {
        api.revoke_session(session_id)?;
    }
    api.revoke_credential(key_id)?;
    Ok(DeletionPlan {
        user_id: user_id.to_owned(),
        session_ids,
        credential_id: key_id.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct RecordingApi {
        revoked_sessions: RefCell<Vec<String>>,
        revoked_key: RefCell<Option<String>>,
    }

    impl AccountApi for RecordingApi {
        fn list_sessions(&self, _: &str) -> Result<Vec<Session>, DeletionError> {
            Ok(vec![Session { id: "s-1".into() }, Session { id: "s-2".into() }])
        }
        fn revoke_session(&self, id: &str) -> Result<(), DeletionError> {
            self.revoked_sessions.borrow_mut().push(id.into());
            Ok(())
        }
        fn revoke_credential(&self, id: &str) -> Result<(), DeletionError> {
            *self.revoked_key.borrow_mut() = Some(id.into());
            Ok(())
        }
    }

    fn run<F: std::future::Future>(future: F) -> F::Output {
        use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
        fn noop(_: *const ()) {}
        fn clone(_: *const ()) -> RawWaker { RawWaker::new(std::ptr::null(), &VTABLE) }
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
        let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
        let mut context = Context::from_waker(&waker);
        let mut future = std::pin::pin!(future);
        loop {
            if let Poll::Ready(value) = future.as_mut().poll(&mut context) { return value; }
        }
    }

    #[test]
    fn deletion_revokes_every_session_before_the_account_key() {
        let api = RecordingApi { revoked_sessions: RefCell::new(Vec::new()), revoked_key: RefCell::new(None) };
        let plan = run(delete_account(&api, "learner-42", "temporary-key-7")).unwrap();
        assert_eq!(plan.session_ids, vec!["s-1", "s-2"]);
        assert_eq!(*api.revoked_sessions.borrow(), vec!["s-1", "s-2"]);
        assert_eq!(*api.revoked_key.borrow(), Some("temporary-key-7".into()));
    }
}
