[![laneful-rs](https://img.shields.io/crates/v/laneful-rs.svg)](https://crates.io/crates/laneful-rs)


# laneful-rs

Rust SDK for the Laneful email sending API.

## Install

Requires Rust 1.85 or later (edition 2024). Add to `Cargo.toml`:

```toml
laneful-rs = "0.4"
```

Async API:

```toml
laneful-rs = { version = "0.4", features = ["async"] }
```

TLS backend (optional; defaults to rustls; use native-tls to switch):

```toml
laneful-rs = { version = "0.4", features = ["native-tls"] }
```

## Two clients

Laneful has two APIs on different hosts, and each takes its own kind of API key, so the SDK has two clients:

| Client | Host | API key type | Use it for |
| --- | --- | --- | --- |
| `LanefulClient` | your account's sending host, e.g. `https://your-endpoint.send.laneful.net` | `send_only` or `full_access` | sending email |
| `LanefulOrgClient` | `https://api.laneful.net` | `api_only`, `read_only` or `full_access` | workspaces, lanes, tracks, domains, unsubscribe groups, webhooks, suppressions, API keys, usage and analytics |

Only a `full_access` key works with both. An organization API key scoped to one workspace can only call that
workspace's endpoints; the organization-wide ones (workspaces, lanes, tracks, usage and analytics) need a key for
the whole organization.

A `read_only` key can call only the methods that read (GET), and can't read a webhook's signing
secret; anything else is rejected with a 403.

```rust
let client = LanefulClient::new(sending_base_url, send_key)?;
let org = LanefulOrgClient::new(org_key)?; // https://api.laneful.net
```

`LanefulOrgClient::with_base_url(base_url, org_key)` points the organization client at another host, such as a
test server. Both clients have `_async` versions of every method with the `async` feature.

### Upgrading from 0.3

0.4 moves every organization method (domains, unsubscribe groups, analytics and the rest) from `LanefulClient` to
`LanefulOrgClient`. Sending is unchanged. Replace `LanefulClient::new("https://api.laneful.net", key)` with
`LanefulOrgClient::new(key)`. `LanefulError::ApiError` is now a struct variant with `status` and `message`.

## Quick usage

```rust
use laneful_rs::{Email, LanefulClient};

let client = LanefulClient::new("https://custom-endpoint.send.laneful.net", "my-api-key")?;

let email = Email::builder()
    .from("sender@example.com", Some("Sender"))
    .to("recipient@example.com", Some("Recipient"))
    .subject("Hello from Laneful!")
    .text_content("This is a test email.")
    .build()?;

let response = client.send_one(email)?;
println!("Sent: {:?}", response);
```

Async usage (requires the `async` feature):

```rust
use laneful_rs::{Email, LanefulClient};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = LanefulClient::new("https://custom-endpoint.send.laneful.net", "my-api-key")?;

    let email = Email::builder()
        .from("sender@example.com", Some("Sender"))
        .to("recipient@example.com", Some("Recipient"))
        .subject("Hello from Laneful (async)!")
        .text_content("This is a test email.")
        .build()?;

    let response = client.send_one_async(email).await?;
    println!("Sent: {:?}", response);
    Ok(())
}
```

### Mail settings

```rust
use laneful_rs::{Email, LanefulClient, MailSettings, Tracking};

let email = Email::builder()
    .from("sender@example.com", Some("Sender"))
    .to("recipient@example.com", Some("Recipient"))
    .subject("Sandbox email")
    .text_content("This email is sent with sandbox mode.")
    .from_header("sender@example.com", Some("Newsletter"))
    .tracking(Tracking {
        opens: Some(true),
        clicks: Some(true),
        unsubscribes: Some(false),
        unsubscribe_group_id: None,
        unsubscribe_group_name: Some("Newsletters".into()),
    })
    .build()?;

let response = client.send_one_with_mail_settings(
    email,
    Some(MailSettings {
        sandbox_mode: Some(true),
        return_message_ids: Some(true),
        ..Default::default()
    }),
)?;
println!("Status: {} {:?}", response.status, response.message_ids);
```

Set `skip_suppressions` to send even to addresses on the workspace's bounce and unsubscribe suppression lists, for senders that keep their own suppression list. Sandbox mode skips validation of the emails and the API key, and returning message IDs needs exactly one recipient per email. A send that fails with HTTP 408 may already have been partly accepted: retry it with the same idempotency key.


### Duplicate send protection

Set an idempotency key (1 to 36 bytes) and reuse it when you retry a send, for example after a timeout. The client does not retry on its own.

```rust
let response = client.send_one_with_mail_settings(
    email,
    Some(MailSettings {
        idempotency_key: Some(format!("order-{order_id}")),
        ..Default::default()
    }),
)?;
```

Laneful remembers a key per organization for one hour. A repeated request with the same key gets status `accepted` with no message IDs and sends nothing, even if the emails differ, so use a new key for every distinct send. Detection is best effort. A request that fails with HTTP 500 doesn't keep its key, so a retry with it is processed as a new request: before resending after a 500, check your webhook events (a `request` event means Laneful accepted the email). Sandbox mode requests are not deduplicated. A key outside 1 to 36 bytes returns `LanefulError::ValidationError` before any request is sent.

## Domain, unsubscribe groups, and analytics

These endpoints are on `LanefulOrgClient`, which calls the organization API host with an `api_only`, `read_only` or
`full_access` key:

```rust
let org = LanefulOrgClient::new("my-org-api-key")?;
```

### Unsubscribe groups

```rust
use laneful_rs::ListUnsubscribeGroupsParams;

let groups = org.list_unsubscribe_groups(42, Some(&ListUnsubscribeGroupsParams {
    limit: Some(50),
    ..Default::default()
}))?;
let created = org.create_unsubscribe_group(42, "Newsletters")?;
let updated = org.update_unsubscribe_group(42, created.unsubscribe_group_id, "Weekly Newsletters")?;
```

### Domains

```rust
use laneful_rs::{CreateDomainRequest, ListDomainsParams, UpdateDomainRequest};

let listing = org.list_domains(42, Some(&ListDomainsParams {
    limit: Some(50),
    ..Default::default()
}))?;
let domain = org.create_domain(42, &CreateDomainRequest {
    domain: "mydomain.com".into(),
    tracking: "tracking".into(),
    return_path: "return-path".into(),
    require_tls: None,
    email_track_id: None,
})?;
org.get_domain(42, "mydomain.com")?;
org.verify_domain(42, "mydomain.com")?;

// Set the email track; pass "" to clear it, or None to leave it unchanged
org.update_domain(
    42,
    "mydomain.com",
    &UpdateDomainRequest::set("e59f0a35-05bc-4516-b585-c06f69c3e67e"),
)?;

org.delete_domain(42, "mydomain.com")?;
```

### Deliverability analytics

```rust
use laneful_rs::{
    ListDomainSpamRatioRadarParams, ListGooglePostmasterSpamReportsParams, ListSndsReportsParams,
};

let radar = org.list_domain_spam_ratio_radar(Some(&ListDomainSpamRatioRadarParams {
    workspace_ids: vec![1, 2],
    domain: Some("example.com".into()),
    start_date: Some("2026-09-01".into()),
    end_date: Some("2026-09-08".into()),
    ..Default::default()
}))?;

let postmaster = org.list_google_postmaster_spam_reports(Some(
    &ListGooglePostmasterSpamReportsParams {
        domain: Some("example.com".into()),
        ..Default::default()
    },
))?;

let snds = org.list_snds_reports(Some(&ListSndsReportsParams {
    ip: Some("203.0.113.5".into()),
    ..Default::default()
}))?;
```

### Workspaces, lanes, tracks, webhooks, suppressions and API keys

`LanefulOrgClient` covers the whole Organization API. Lanes are sending paths (a dedicated IP or your own SMTP relay), tracks group lanes, and an API key sends through a track. Webhooks are limited to 5 per workspace; creating one returns its signing secret, and updating one replaces it whole, so a batch mode or transformation type you leave out resets to `false` and `laneful`. A new API key's secret is only returned when it is created. For a relay lane, TLS on means TLS from the start of the connection (implicit TLS, usually port 465); leave it off for STARTTLS (usually port 587).

```rust
use laneful_rs::{ApiKeyRequest, CreateLaneRequest, CreateTrackRequest, RelayLane, TimeSeriesParams, WebhookConfigRequest};

let ws = org.create_workspace("Marketing")?;

let lane_id = org.create_lane(&CreateLaneRequest::Relay {
    title: "Relay".into(),
    relay: RelayLane {
        hostname: "smtp.example.com".into(),
        username: "user".into(),
        port: 465,
        use_tls: true,
        password: Some("secret".into()),
    },
})?;
let track = org.create_track(&CreateTrackRequest::new("Transactional", vec![lane_id]))?;

let hook = org.create_webhook(ws.workspace_id, &WebhookConfigRequest {
    webhook_url: "https://example.com/hooks/laneful".into(),
    event_types: vec!["bounce".into(), "drop".into()],
    ..Default::default()
})?;
println!("{}", hook.signing_secret); // verify payloads with it

let key = org.create_api_key(ws.workspace_id, &ApiKeyRequest {
    name: Some("Backend".into()),
    track_id: Some(track.track_id),
    ..Default::default()
})?;
println!("{:?}", key.key); // only returned now

org.delete_bounces(ws.workspace_id, &["user@example.com".to_string()])?;

let stats = org.get_email_stats(Some(&TimeSeriesParams { granularity: Some("day".into()), ..Default::default() }))?;
let fleet = org.list_domain_fleet_radar(None)?;
let depth = org.get_queue_depth(None)?;
```

Every method has an `_async` variant with the `async` feature. `LanefulError::ApiError` now carries the HTTP `status` as well as the `message` (a breaking change from 0.3).

Email stats count events on the UTC day they happened, so a day can show more deliveries than sends. The domain fleet radar ranks every sending domain by deliverability health (worst first), and queue depth (enterprise only) shows mail waiting for delivery per track and mailbox provider. `verify_domain` now returns each required DNS record with its status (`verified`, `missing`, `invalid` or `multiple_records`); it fails with 429 when checks are rate limited and 503 when DNS lookups are unavailable, so retry those later.


## Examples

Set env vars:

```bash
export LANEFUL_ENDPOINT="https://custom-endpoint.send.laneful.net"
export LANEFUL_API_KEY="my-api-key"
```

Run the async example:

```bash
cargo run --example async --features async -- --from sender@example.com --to recipient@example.com
```

Run the sync example:

```bash
cargo run --example sync -- --from sender@example.com --to recipient@example.com
```

See `examples/` for mail settings, domains, unsubscribe groups, and analytics. `examples/webhook_server.rs` is a webhook receiver that verifies signatures:

```bash
LANEFUL_WEBHOOK_SECRET=your-webhook-secret cargo run --example webhook_server
```

## Notes

- Async methods are available when the `async` feature is enabled. A client used only through async methods is safe to create and drop inside a Tokio runtime; the blocking HTTP client is built on the first sync call.
- Requests time out after 30 seconds.
- `verify_webhook_signature` takes the raw request body and the `x-webhook-signature` header, as bare hex or `sha256=<hex>`.
- TLS backend is `rustls` by default; use `native-tls` to switch.
- Webhook event types include `request`, `delivery`, `open`, `click`, `drop`, `spam_complaint`, `unsubscribe`, and `bounce`.
