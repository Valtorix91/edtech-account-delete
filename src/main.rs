mod account_deletion;

use account_deletion::{delete_account, AccountApi, DeletionError, Session, BASE_URL, KEY_CREATE_PATH, KEY_REVOKE_PATH, SESSION_LIST_PATH, SESSION_REVOKE_PATH};
use reqwest::blocking::Client;
use serde::Deserialize;
use std::env;

struct InfraiApi {
    client: Client,
    key: String,
}

fn api_url(path: &str) -> String {
    format!("{}{}", BASE_URL, path.strip_prefix("/v1").unwrap_or(path))
}

#[derive(Deserialize)]
struct Envelope<T> {
    ok: bool,
    data: Option<T>,
    error: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct SessionData {
    items: Vec<SessionResponse>,
}

#[derive(Deserialize)]
struct SessionResponse {
    id: String,
}

impl InfraiApi {
    fn request<T: for<'de> Deserialize<'de>>(&self, response: reqwest::blocking::Response) -> Result<T, DeletionError> {
        let status = response.status();
        let envelope: Envelope<T> = response.json().map_err(|error| DeletionError::Api(error.to_string()))?;
        if !status.is_success() || !envelope.ok {
            return Err(DeletionError::Api(envelope.error.map_or_else(|| status.to_string(), |error| error.to_string())));
        }
        envelope.data.ok_or_else(|| DeletionError::Api("response did not include data".into()))
    }

    fn url(path: &str) -> String {
        format!("{}{}", BASE_URL, path.strip_prefix("/v1").unwrap_or(path))
    }

    fn auth(&self, request: reqwest::blocking::RequestBuilder) -> reqwest::blocking::RequestBuilder {
        request.bearer_auth(&self.key)
    }
}

impl AccountApi for InfraiApi {
    fn list_sessions(&self, user_id: &str) -> Result<Vec<Session>, DeletionError> {
        let path = SESSION_LIST_PATH.replace("{user_id}", &url_encode(user_id));
        let data: SessionData = self.request(self.auth(self.client.get(Self::url(&path))).send().map_err(|error| DeletionError::Api(error.to_string()))?)?;
        Ok(data.items.into_iter().map(|session| Session { id: session.id }).collect())
    }

    fn revoke_session(&self, session_id: &str) -> Result<(), DeletionError> {
        let path = SESSION_REVOKE_PATH.replace("{session_id}", &url_encode(session_id));
        let _: serde_json::Value = self.request(self.auth(self.client.post(Self::url(&path))).json(&serde_json::json!({"session_id": session_id})).send().map_err(|error| DeletionError::Api(error.to_string()))?)?;
        Ok(())
    }

    fn revoke_credential(&self, key_id: &str) -> Result<(), DeletionError> {
        let path = KEY_REVOKE_PATH.replace("{id}", &url_encode(key_id));
        let _: serde_json::Value = self.request(self.auth(self.client.delete(Self::url(&path))).send().map_err(|error| DeletionError::Api(error.to_string()))?)?;
        Ok(())
    }
}

fn url_encode(value: &str) -> String {
    value.bytes().flat_map(|byte| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) { vec![byte as char] } else { format!("%{byte:02X}").chars().collect() }
    }).collect()
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {}
    fn clone(_: *const ()) -> RawWaker { RawWaker::new(std::ptr::null(), &VTABLE) }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop { if let Poll::Ready(value) = future.as_mut().poll(&mut context) { return value; } }
}

fn main() {
    let key = env::var("INFRAI_API_KEY").expect("set INFRAI_API_KEY");
    let user_id = env::args().nth(1).unwrap_or_else(|| "learner-42".into());
    let key_id = env::args().nth(2).unwrap_or_else(|| "temporary-key-7".into());
    println!("Using one key and base URL for auth.session.list_for_user, auth.session.revoke, and account.keys.revoke.");
    println!("Create a temporary credential with POST {} before this rehearsal; store the plaintext key because it is shown once.", api_url(KEY_CREATE_PATH));
    let api = InfraiApi { client: Client::new(), key };
    match block_on(delete_account(&api, &user_id, &key_id)) {
        Ok(plan) => println!("Deleted account {}: revoked {} sessions and credential {}.", plan.user_id, plan.session_ids.len(), plan.credential_id),
        Err(error) => eprintln!("Deletion rejected: {error}"),
    }
}
