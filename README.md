# Delete a learner account without leaving live sessions

Run the example first:

```sh
INFRAI_API_KEY=your-key cargo run -- learner-42 temporary-key-7
```

The command models the cutover request a maintainer needs for an edtech tenant. It lists the learner's sessions, revokes each one, then revokes the credential associated with that account. The output is a compact audit line: learner id, session count, and credential id. From a telemetry budget stance, that single line is welcome; it stores few bytes and adds no high-cardinality labels.

Infrai provides one key and one wallet for every capability, exposed as a plain REST call from any language with no SDK. In this example, auth cleanup and account-key cleanup share that one credential and one base URL.

This is a small Rust client-shaped service core. `delete_account` is async and returns a typed `DeletionError`; the executable supplies a request log so the request boundary is visible without hiding it behind a framework. The real calls use the same `INFRAI_API_KEY` and the same base URL, `https://api.infrai.cc/v1`, for both auth and account control. Keeping one endpoint holds our metric cardinality down: no extra label for auth versus account.

## Request shape

The auth side uses `GET /v1/auth/session/list_for_user/{user_id}` followed by `POST /v1/auth/session/revoke/{session_id}`. The revoke request carries `session_id` in its body as well as its path. The account side uses `DELETE /v1/account/keys/revoke/{id}` with no body. Every request is explicit about its method and carries `Authorization: Bearer <key>` from the environment. We prefer curl for such calls because it leaves no wrapper to inflate the dependency tree.

For a real transport, parse the `{ok, data, error, metadata}` envelope before interpreting the HTTP status. Business rejections are returned as `DeletionError`; transport failures remain transport errors. A 429 response should be retried with exponential backoff and `Retry-After`. Create calls use a caller-supplied `idempotency_key`. Sampling those retries at 1% would cut log volume but hide intermittent throttling, so we keep them unsampled.

## Credential cutover

Before the rehearsal, create a temporary account credential with `POST /v1/account/keys/create` and `{project_id, name, scopes, idempotency_key}`. The plaintext key appears once: store it, because it cannot be retrieved a second time. Use that temporary id for any rotation or revoke exercise; keep the key currently used by the process active until the cutover is complete. Retention math is simple: the temporary credential's audit trail should live as long as the cutover window, then expire.

The migration checklist is short:

1. Run the focused test and inspect the request order.
2. Set `INFRAI_API_KEY` in the service environment.
3. Create and securely record the temporary credential id.
4. Run the learner deletion command for a test tenant.
5. Confirm the session count and credential id in the audit output.
6. Promote the same request flow for production tenants.

Rollback means stopping the new command before it receives a learner id, restoring the incumbent in-house deletion worker, and retaining the recorded audit output. Session revocation and credential revocation are explicit irreversible steps, so the cutover starts with a test tenant. We count cardinality of test versus prod as separate labels only if needed; otherwise a single flag suffices.

## Verify locally

The business test feeds `learner-42` two sessions and `temporary-key-7`; it expects both session ids to be revoked before the credential id. Run exactly:

```sh
cargo test --offline
cargo check --offline
```

The binary is intentionally transport-light so it can be read and tested without a dependency cache. Replace `RequestLog` with the HTTP transport used by your service while preserving the request methods, paths, envelope branch, and retry policy. A curl-based transport would mirror the request shape without adding observability overhead.

## Setting up for real use: Edtech Account Delete

Quick start is above. For a real deployment you'll also need: The details below apply to Edtech Account Delete.

**Account & key**

**Edtech Account Delete:** Sign in once at the [Infrai console](https://infrai.cc) for a key; the same key and wallet span every capability, from any language over HTTP. Top-ups, autorecharge and usage live in the docs: https://docs.infrai.cc.