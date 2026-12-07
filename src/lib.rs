//! # Laneful Email SDK
//!
//! A Rust SDK for sending emails via the [Laneful](https://laneful.com) HTTP API.
//!
//! ## Features
//!
//! - **Sync API**: Always available (default)
//! - **Async API**: Enable with the `async` feature
//! - **TLS backends**: `rustls` (default) or `native-tls`
//!
//! ## Quick Start
//!
//! ```no_run
//! use laneful_rs::{LanefulClient, Email};
//!
//! let client = LanefulClient::new("https://custom-endpoint.send.laneful.net", "my-api-key").unwrap();
//!
//! let email = Email::builder()
//!     .from("sender@example.com", Some("Sender Name"))
//!     .to("recipient@example.com", Some("Recipient"))
//!     .subject("Hello from Laneful!")
//!     .text_content("This is a test email.")
//!     .build()
//!     .unwrap();
//!
//! client.send_one(email).unwrap();
//! ```
//!
//! ## Organization API
//!
//! Workspaces, lanes, tracks, domains, webhooks, API keys and analytics are on
//! [`LanefulOrgClient`], which calls `https://api.laneful.net` with an `api_only`,
//! `read_only` or `full_access` API key. [`LanefulClient`] sends email with a `send_only` or
//! `full_access` key on your sending host.
//!
//! ```no_run
//! use laneful_rs::LanefulOrgClient;
//!
//! let org = LanefulOrgClient::new("my-org-api-key").unwrap();
//! let workspaces = org.list_workspaces(None).unwrap();
//! ```
//!
//! ## Async Usage
//!
//! Enable the `async` feature in your `Cargo.toml`:
//!
//! ```toml
//! laneful-rs = { version = "0.4", features = ["async"] }
//! ```
//!
//! Then use the async methods:
//!
//! ```ignore
//! let response = client.send_one_async(email).await?;
//! ```

mod builder;
mod client;
mod error;
mod models;
mod org;
mod org_api;
mod org_client;
mod webhook;

pub use builder::EmailBuilder;
pub use client::LanefulClient;
pub use error::{LanefulError, Result};
pub use models::{
    ApiErrorResponse, Attachment, Email, EmailAddress, MailSettings, SendEmailRequest,
    SendEmailResponse, Tracking,
};
pub use org::{
    CreateDomainRequest, Domain, DomainSpamRatioRadar, GooglePostmasterSpamReport,
    ListDomainSpamRatioRadarParams, ListDomainSpamRatioRadarResponse, ListDomainsParams,
    ListDomainsResponse, ListGooglePostmasterSpamReportsParams,
    ListGooglePostmasterSpamReportsResponse, ListSndsReportsParams, ListSndsReportsResponse,
    ListUnsubscribeGroupsParams, ListUnsubscribeGroupsResponse, QueryItems, SNDS_FILTER_GREEN,
    SNDS_FILTER_RED, SNDS_FILTER_UNKNOWN, SNDS_FILTER_YELLOW, SndsReport, SuccessResponse,
    UnsubscribeGroup, UpdateDomainRequest,
};
pub use org_api::{
    ApiKey, ApiKeyRequest, Bounce, CreateLaneRequest, CreateTrackRequest, CreateWebhookResponse,
    DnsRecord, DomainFleetEntry, DomainFleetReason, EmailStats, EmailStatsCounts, EmailUsage,
    EmailUsageEntry, EmailUsageTotal, GooglePostmasterComplianceReport,
    GooglePostmasterDomainStats, GooglePostmasterParams, IpLane, Lane, ListBouncesParams,
    ListBouncesResponse, ListDomainFleetRadarParams, ListDomainFleetRadarResponse,
    ListGooglePostmasterComplianceReportsResponse, ListGooglePostmasterDomainStatsResponse,
    ListLanesParams, ListLanesResponse, ListTracksResponse, ListUnsubscribesParams,
    ListUnsubscribesResponse, ListWorkspacesParams, ListWorkspacesResponse, PageParams, QueueDepth,
    RelayLane, TRANSFORMATION_LANEFUL, TRANSFORMATION_MAILGUN, TRANSFORMATION_SENDGRID,
    TimeSeriesParams, Track, TrackQueueDepth, Unsubscribe, UpdateTrackRequest, WebhookConfig,
    WebhookConfigRequest, Workspace,
};
pub use org_client::{DEFAULT_ORG_BASE_URL, LanefulOrgClient};
pub use webhook::{
    DROP_REASON_INVALID_X_LANEFUL_API_HEADER, DROP_REASON_SMTP_LOOP, DROP_REASON_SUPPRESSED,
    DROP_REASON_UNKNOWN, WEBHOOK_EVENT_BOUNCE, WEBHOOK_EVENT_CLICK, WEBHOOK_EVENT_DELIVERY,
    WEBHOOK_EVENT_DROP, WEBHOOK_EVENT_OPEN, WEBHOOK_EVENT_REQUEST, WEBHOOK_EVENT_SPAM_COMPLAINT,
    WEBHOOK_EVENT_TYPES, WEBHOOK_EVENT_UNSUBSCRIBE, is_valid_webhook_event,
    verify_webhook_signature,
};
