//! Organization API models for workspaces, lanes, tracks, usage and stats, webhooks,
//! suppressions, API keys and deliverability analytics.

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::error::Result;
use crate::org::{QueryItems, UnsubscribeGroup};

fn empty_as_none<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<String>, D::Error> {
    let value = Option::<String>::deserialize(deserializer)?;
    Ok(value.filter(|cursor| !cursor.is_empty()))
}

#[derive(Default)]
struct Query(QueryItems);

impl Query {
    fn text(mut self, key: &str, value: Option<&str>) -> Self {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            self.0.push((key.to_string(), value.to_string()));
        }
        self
    }

    fn number(mut self, key: &str, value: Option<u64>) -> Self {
        if let Some(value) = value.filter(|value| *value > 0) {
            self.0.push((key.to_string(), value.to_string()));
        }
        self
    }

    fn flag(mut self, key: &str, value: Option<bool>) -> Self {
        if let Some(value) = value {
            self.0.push((key.to_string(), value.to_string()));
        }
        self
    }

    fn ids(mut self, key: &str, values: &[u64]) -> Self {
        self.0.extend(
            values
                .iter()
                .map(|value| (key.to_string(), value.to_string())),
        );
        self
    }
}

/// A DNS record a domain needs. Names and CNAME values are fully qualified and end with a dot;
/// TXT values are the literal record content. purpose is return_path, dkim1, dkim2, dmarc or tracking
/// (the only optional record). For dmarc the value is a suggested record: if the domain already has
/// one, keep it (only one may exist). status (verified, missing, invalid or multiple_records) and
/// reports_to_laneful (dmarc only) are returned only by verify_domain.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DnsRecord {
    #[serde(default)]
    pub purpose: String,
    #[serde(default, rename = "type")]
    pub r#type: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub verified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports_to_laneful: Option<bool>,
}

/// A workspace of the organization.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Workspace {
    #[serde(default)]
    pub workspace_id: u64,
    #[serde(default)]
    pub name: String,
}

/// Paginated list of workspaces.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListWorkspacesResponse {
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
    #[serde(
        default,
        deserialize_with = "empty_as_none",
        skip_serializing_if = "Option::is_none"
    )]
    pub next_cursor: Option<String>,
}

/// The IP of an IP lane, assigned by Laneful.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IpLane {
    #[serde(default)]
    pub ip: String,
}

/// SMTP relay of a relay lane. Set `password` when creating a relay lane; the API never returns it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RelayLane {
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub port: u64,
    #[serde(default)]
    pub use_tls: bool,
    /// Set when creating a relay lane; the API never returns it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

/// A sending path: a dedicated IP (ip_lane) or an SMTP relay (relay_lane).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Lane {
    #[serde(default)]
    pub lane_id: String,
    #[serde(default)]
    pub organization_id: u64,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_lane: Option<IpLane>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_lane: Option<RelayLane>,
}

/// Paginated list of lanes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListLanesResponse {
    #[serde(default)]
    pub lanes: Vec<Lane>,
    #[serde(
        default,
        deserialize_with = "empty_as_none",
        skip_serializing_if = "Option::is_none"
    )]
    pub next_cursor: Option<String>,
}

/// A group of lanes that email is sent through. hourly_limit is the most emails the track's IP
/// lanes may send per hour.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Track {
    #[serde(default)]
    pub track_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, rename = "type")]
    pub r#type: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub hourly_limit: u64,
    #[serde(default)]
    pub created_at: u64,
}

/// Paginated list of tracks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListTracksResponse {
    #[serde(default)]
    pub tracks: Vec<Track>,
    #[serde(
        default,
        deserialize_with = "empty_as_none",
        skip_serializing_if = "Option::is_none"
    )]
    pub next_cursor: Option<String>,
}

/// Emails sent in one day or month (clipped to the requested range).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EmailUsageEntry {
    #[serde(default)]
    pub start_date: String,
    #[serde(default)]
    pub end_date: String,
    #[serde(default)]
    pub sent: u64,
}

/// Total emails sent over an email usage range.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EmailUsageTotal {
    #[serde(default)]
    pub sent: u64,
}

/// Emails the organization sent over a range; usage has one entry per day or month, oldest first,
/// including empty ones.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EmailUsage {
    #[serde(default)]
    pub start_date: String,
    #[serde(default)]
    pub end_date: String,
    #[serde(default)]
    pub granularity: String,
    #[serde(default)]
    pub total: EmailUsageTotal,
    #[serde(default)]
    pub usage: Vec<EmailUsageEntry>,
}

/// Email event counts of one day or month, or of the whole range (start_date and end_date are null
/// on totals). Events are counted on the UTC day they happened, so delivered can exceed sent.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EmailStatsCounts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_date: Option<String>,
    #[serde(default)]
    pub sent: u64,
    #[serde(default)]
    pub delivered: u64,
    #[serde(default)]
    pub hard_bounces: u64,
    #[serde(default)]
    pub soft_bounces: u64,
    #[serde(default)]
    pub drops: u64,
    #[serde(default)]
    pub spam_complaints: u64,
    #[serde(default)]
    pub unsubscribes: u64,
    #[serde(default)]
    pub opens: u64,
    #[serde(default)]
    pub clicks: u64,
}

/// Email events over a range; stats has one entry per day or month, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EmailStats {
    #[serde(default)]
    pub start_date: String,
    #[serde(default)]
    pub end_date: String,
    #[serde(default)]
    pub granularity: String,
    #[serde(default)]
    pub total: EmailStatsCounts,
    #[serde(default)]
    pub stats: Vec<EmailStatsCounts>,
}

/// A webhook endpoint of a workspace, managed with the Organization API. transformation_type is
/// laneful, mailgun or sendgrid; an empty event_types subscribes to all events.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WebhookConfig {
    #[serde(default)]
    pub webhook_id: u64,
    #[serde(default)]
    pub workspace_id: u64,
    #[serde(default)]
    pub webhook_url: String,
    #[serde(default)]
    pub event_types: Vec<String>,
    #[serde(default)]
    pub batch_mode: bool,
    #[serde(default)]
    pub transformation_type: String,
    #[serde(default)]
    pub created_at: u64,
}

/// A new webhook and its signing secret, which only create_webhook and get_webhook_secret return.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CreateWebhookResponse {
    #[serde(default)]
    pub webhook: WebhookConfig,
    #[serde(default)]
    pub signing_secret: String,
}

/// A bounce or spam complaint recorded for an address. code is the SMTP code or "spam-complaint";
/// only hard bounces suppress sends; deliverability_issue is true when the sending side caused it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Bounce {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub extended_code: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub is_hard: bool,
    #[serde(default)]
    pub deliverability_issue: bool,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<u64>,
}

/// Paginated list of bounces.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListBouncesResponse {
    #[serde(default)]
    pub bounces: Vec<Bounce>,
    #[serde(
        default,
        deserialize_with = "empty_as_none",
        skip_serializing_if = "Option::is_none"
    )]
    pub next_cursor: Option<String>,
}

/// An unsubscribed address and the groups it unsubscribed from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Unsubscribe {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub unsubscribe_groups: Vec<UnsubscribeGroup>,
    #[serde(default)]
    pub created_at: u64,
}

/// Paginated list of unsubscribes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListUnsubscribesResponse {
    #[serde(default)]
    pub unsubscribes: Vec<Unsubscribe>,
    #[serde(
        default,
        deserialize_with = "empty_as_none",
        skip_serializing_if = "Option::is_none"
    )]
    pub next_cursor: Option<String>,
}

/// A workspace API key, used to send email for that workspace. Email sent with it goes through
/// track_id (a domain's email_track_id overrides it); empty allowed_ips allows any IP; key is the secret,
/// returned only by create_api_key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ApiKey {
    #[serde(default)]
    pub api_key_id: String,
    #[serde(default)]
    pub workspace_id: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub track_id: String,
    #[serde(default)]
    pub allowed_ips: Vec<String>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// Evidence behind a domain's health bands. source is outlook_snds, postmaster_spam, event_spam,
/// soft_bounce_warning, bounce_critical, hard_bounce, dmarc_auth or dmarc_policy; band is critical,
/// watch, healthy or nodata.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DomainFleetReason {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub band: String,
    #[serde(default)]
    pub day: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric: Option<String>,
}

/// Deliverability health of one sending domain over the radar's window. health is the worst band
/// reached; daily_bands has one band per day, oldest first; workspace_id is null when the domain isn't
/// in a workspace; low_volume means fewer than 100 messages a day.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DomainFleetEntry {
    #[serde(default)]
    pub domain: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<u64>,
    #[serde(default)]
    pub volume: u64,
    #[serde(default)]
    pub health: String,
    #[serde(default)]
    pub daily_bands: Vec<String>,
    #[serde(default)]
    pub reasons: Vec<DomainFleetReason>,
    #[serde(default)]
    pub low_volume: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_in_band_at: Option<String>,
    #[serde(default)]
    pub computed_at: String,
}

/// Paginated domain fleet radar, worst band first, then highest volume first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListDomainFleetRadarResponse {
    #[serde(default)]
    pub domains: Vec<DomainFleetEntry>,
    #[serde(
        default,
        deserialize_with = "empty_as_none",
        skip_serializing_if = "Option::is_none"
    )]
    pub next_cursor: Option<String>,
}

/// Mail of one track queued for delivery; isp is keyed by mailbox provider.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackQueueDepth {
    #[serde(default)]
    pub total: u64,
    #[serde(default)]
    pub isp: HashMap<String, u64>,
}

/// Mail currently queued for delivery, keyed by track ID. enabled is false when queue depth isn't
/// enabled (enterprise only); complete is false when the counts are a lower bound.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QueueDepth {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub complete: bool,
    #[serde(default)]
    pub tracks: HashMap<String, TrackQueueDepth>,
}

/// Daily Google Postmaster Tools stats for a domain. Rates are percentages (0.05 = 0.05%).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GooglePostmasterDomainStats {
    #[serde(default)]
    pub workspace_id: u64,
    #[serde(default)]
    pub domain: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub spam_rate: f64,
    #[serde(default)]
    pub delivery_error_rate: f64,
    #[serde(default)]
    pub reject_low_ip_reputation_rate: f64,
    #[serde(default)]
    pub reject_low_domain_reputation_rate: f64,
    #[serde(default)]
    pub reject_ip_in_rbls_rate: f64,
    #[serde(default)]
    pub reject_spammy_content_rate: f64,
    #[serde(default)]
    pub reject_bad_ptr_record_rate: f64,
    #[serde(default)]
    pub reject_bad_attachment_rate: f64,
    #[serde(default)]
    pub reject_stamp_policy_rate: f64,
    #[serde(default)]
    pub reject_other_rate: f64,
    #[serde(default)]
    pub temp_fail_anomalous_traffic_rate: f64,
    #[serde(default)]
    pub temp_fail_other_rate: f64,
    #[serde(default)]
    pub spf_success_rate: f64,
    #[serde(default)]
    pub dkim_success_rate: f64,
    #[serde(default)]
    pub dmarc_success_rate: f64,
    #[serde(default)]
    pub tls_outbound_rate: f64,
}

/// Paginated list of Google Postmaster domain stats.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListGooglePostmasterDomainStatsResponse {
    #[serde(default)]
    pub domain_stats: Vec<GooglePostmasterDomainStats>,
    #[serde(
        default,
        deserialize_with = "empty_as_none",
        skip_serializing_if = "Option::is_none"
    )]
    pub next_cursor: Option<String>,
}

/// Google's verdict on one Gmail bulk-sender requirement for a domain, as named by Google (e.g.
/// DMARC_POLICY, COMPLIANT); the overall verdict is the DELIVERABILITY_STATUS requirement.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GooglePostmasterComplianceReport {
    #[serde(default)]
    pub workspace_id: u64,
    #[serde(default)]
    pub domain: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub requirement: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub reason: String,
}

/// Paginated list of Google Postmaster compliance reports.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListGooglePostmasterComplianceReportsResponse {
    #[serde(default)]
    pub compliance_reports: Vec<GooglePostmasterComplianceReport>,
    #[serde(
        default,
        deserialize_with = "empty_as_none",
        skip_serializing_if = "Option::is_none"
    )]
    pub next_cursor: Option<String>,
}

/// Query parameters for listing workspaces. `name` filters by workspace name.
#[derive(Debug, Clone, Default)]
pub struct ListWorkspacesParams {
    pub cursor: Option<String>,
    pub limit: Option<u32>,
    pub name: Option<String>,
}

impl ListWorkspacesParams {
    /// Build query string items.
    pub fn to_query(&self) -> QueryItems {
        Query::default()
            .text("cursor", self.cursor.as_deref())
            .number("limit", self.limit.map(u64::from))
            .text("filter[name]", self.name.as_deref())
            .0
    }
}

/// Query parameters for listing lanes. `lane_type` is "ip" or "relay".
#[derive(Debug, Clone, Default)]
pub struct ListLanesParams {
    pub lane_type: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<u32>,
}

impl ListLanesParams {
    /// Build query string items.
    pub fn to_query(&self) -> QueryItems {
        Query::default()
            .text("type", self.lane_type.as_deref())
            .text("cursor", self.cursor.as_deref())
            .number("limit", self.limit.map(u64::from))
            .0
    }
}

/// Cursor pagination for endpoints that take only a cursor and a limit.
#[derive(Debug, Clone, Default)]
pub struct PageParams {
    pub cursor: Option<String>,
    pub limit: Option<u32>,
}

impl PageParams {
    /// Build query string items.
    pub fn to_query(&self) -> QueryItems {
        Query::default()
            .text("cursor", self.cursor.as_deref())
            .number("limit", self.limit.map(u64::from))
            .0
    }
}

/// Range for email usage and stats. Dates are UTC days (YYYY-MM-DD); `granularity` is "day" or
/// "month"; empty `workspace_ids` means the whole organization.
#[derive(Debug, Clone, Default)]
pub struct TimeSeriesParams {
    pub workspace_ids: Vec<u64>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub granularity: Option<String>,
}

impl TimeSeriesParams {
    /// Build query string items.
    pub fn to_query(&self) -> QueryItems {
        Query::default()
            .ids("workspace_ids", &self.workspace_ids)
            .text("start_date", self.start_date.as_deref())
            .text("end_date", self.end_date.as_deref())
            .text("granularity", self.granularity.as_deref())
            .0
    }
}

/// Query parameters for listing bounces. `email` filters by address.
#[derive(Debug, Clone, Default)]
pub struct ListBouncesParams {
    pub cursor: Option<String>,
    pub limit: Option<u32>,
    pub email: Option<String>,
}

impl ListBouncesParams {
    /// Build query string items.
    pub fn to_query(&self) -> QueryItems {
        Query::default()
            .text("cursor", self.cursor.as_deref())
            .number("limit", self.limit.map(u64::from))
            .text("email", self.email.as_deref())
            .0
    }
}

/// Query parameters for listing unsubscribes.
#[derive(Debug, Clone, Default)]
pub struct ListUnsubscribesParams {
    pub cursor: Option<String>,
    pub limit: Option<u32>,
    pub unsubscribe_group_id: Option<u64>,
}

impl ListUnsubscribesParams {
    /// Build query string items.
    pub fn to_query(&self) -> QueryItems {
        Query::default()
            .text("cursor", self.cursor.as_deref())
            .number("limit", self.limit.map(u64::from))
            .number("unsubscribe_group_id", self.unsubscribe_group_id)
            .0
    }
}

/// Query parameters for the domain fleet radar. `days` is the window, 1 to 7 (default 3).
#[derive(Debug, Clone, Default)]
pub struct ListDomainFleetRadarParams {
    pub days: Option<u32>,
    pub cursor: Option<String>,
    pub limit: Option<u32>,
}

impl ListDomainFleetRadarParams {
    /// Build query string items.
    pub fn to_query(&self) -> QueryItems {
        Query::default()
            .number("days", self.days.map(u64::from))
            .text("cursor", self.cursor.as_deref())
            .number("limit", self.limit.map(u64::from))
            .0
    }
}

/// Query parameters for Google Postmaster domain stats and compliance reports. Dates are UTC
/// days (YYYY-MM-DD). `latest_only` (compliance reports only) keeps each domain's latest report.
#[derive(Debug, Clone, Default)]
pub struct GooglePostmasterParams {
    pub workspace_ids: Vec<u64>,
    pub domain: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<u32>,
    pub latest_only: Option<bool>,
}

impl GooglePostmasterParams {
    /// Build query string items.
    pub fn to_query(&self) -> QueryItems {
        Query::default()
            .ids("workspace_ids", &self.workspace_ids)
            .text("domain", self.domain.as_deref())
            .text("start_date", self.start_date.as_deref())
            .text("end_date", self.end_date.as_deref())
            .text("cursor", self.cursor.as_deref())
            .number("limit", self.limit.map(u64::from))
            .flag("latest_only", self.latest_only)
            .0
    }
}

/// Request body to create a lane: an IP lane (Laneful assigns the IP) or an SMTP relay lane.
#[derive(Debug, Clone, PartialEq)]
pub enum CreateLaneRequest {
    /// A dedicated IP lane.
    Ip { title: String },
    /// An SMTP relay lane; `relay` must carry the relay's password.
    Relay { title: String, relay: RelayLane },
}

impl CreateLaneRequest {
    fn to_json(&self) -> Value {
        match self {
            Self::Ip { title } => json!({ "title": title, "ip_lane": {} }),
            Self::Relay { title, relay } => json!({ "title": title, "relay_lane": relay }),
        }
    }
}

/// Request body to create a track from existing lanes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CreateTrackRequest {
    pub title: String,
    pub lane_ids: Vec<String>,
    pub tags: Vec<String>,
    /// Track type; "email" is the only type.
    #[serde(rename = "type")]
    pub r#type: String,
}

impl CreateTrackRequest {
    /// A track of the given lanes.
    pub fn new(title: impl Into<String>, lane_ids: Vec<String>) -> Self {
        Self {
            title: title.into(),
            lane_ids,
            tags: Vec::new(),
            r#type: "email".to_string(),
        }
    }
}

/// Changes to a track; `None` fields are left unchanged. `tags` replaces all tags
/// (`Some(vec![])` removes them).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct UpdateTrackRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub add_lane_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remove_lane_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
}

/// Webhook payload format.
pub const TRANSFORMATION_LANEFUL: &str = "laneful";
/// Mailgun-compatible webhook payloads.
pub const TRANSFORMATION_MAILGUN: &str = "mailgun";
/// SendGrid-compatible webhook payloads.
pub const TRANSFORMATION_SENDGRID: &str = "sendgrid";

/// Request body to create or update a webhook. An empty `event_types` subscribes to all events;
/// `transformation_type` is laneful, mailgun or sendgrid. Updating replaces the whole webhook: a
/// `None` `batch_mode` or `transformation_type` resets it to false or laneful.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct WebhookConfigRequest {
    pub webhook_url: String,
    pub event_types: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch_mode: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transformation_type: Option<String>,
}

/// Request body to create or update an API key. Creating needs `name` and `track_id`; when
/// updating, `None` fields are left unchanged. `allowed_ips` lists IPv4 addresses or CIDR
/// ranges; `Some(vec![])` allows any IP.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ApiKeyRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_ips: Option<Vec<String>>,
}

/// One Organization API request: shared by the sync and async clients.
pub(crate) struct Call<T> {
    pub method: reqwest::Method,
    pub path: String,
    pub body: Option<Value>,
    pub query: QueryItems,
    pub parse: fn(Value) -> Result<T>,
}

fn plain<T: DeserializeOwned>(value: Value) -> Result<T> {
    Ok(serde_json::from_value(value)?)
}

fn field<T: DeserializeOwned>(mut value: Value, key: &str) -> Result<T> {
    match value.get_mut(key) {
        Some(inner) if !inner.is_null() => Ok(serde_json::from_value(inner.take())?),
        _ => Ok(serde_json::from_value(value)?),
    }
}

fn list<T: DeserializeOwned>(mut value: Value, key: &str) -> Result<Vec<T>> {
    match value.get_mut(key) {
        Some(inner) if inner.is_array() => Ok(serde_json::from_value(inner.take())?),
        _ => Ok(Vec::new()),
    }
}

fn text(value: Value, key: &str) -> Result<String> {
    Ok(value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string())
}

fn body(value: impl Serialize) -> Option<Value> {
    Some(serde_json::to_value(value).unwrap_or(Value::Null))
}

fn encode(value: &str) -> String {
    crate::client::encode_path(value)
}

macro_rules! call {
    ($method:ident, $path:expr, $body:expr, $query:expr, $parse:expr) => {
        Call {
            method: reqwest::Method::$method,
            path: $path,
            body: $body,
            query: $query,
            parse: $parse,
        }
    };
}

pub(crate) mod calls {
    use super::*;

    pub fn list_workspaces(p: Option<&ListWorkspacesParams>) -> Call<ListWorkspacesResponse> {
        call!(
            GET,
            "/workspaces".into(),
            None,
            p.map(ListWorkspacesParams::to_query).unwrap_or_default(),
            plain
        )
    }
    pub fn create_workspace(name: String) -> Call<Workspace> {
        call!(
            POST,
            "/workspaces".into(),
            Some(json!({ "name": name })),
            vec![],
            plain
        )
    }
    pub fn update_workspace(workspace_id: u64, name: String) -> Call<crate::org::SuccessResponse> {
        call!(
            PUT,
            "/workspaces".into(),
            Some(json!({ "workspace_id": workspace_id, "name": name })),
            vec![],
            plain
        )
    }
    pub fn delete_workspace(workspace_id: u64) -> Call<crate::org::SuccessResponse> {
        call!(
            DELETE,
            format!("/workspaces/{workspace_id}"),
            None,
            vec![],
            plain
        )
    }
    pub fn list_lanes(p: Option<&ListLanesParams>) -> Call<ListLanesResponse> {
        call!(
            GET,
            "/lanes".into(),
            None,
            p.map(ListLanesParams::to_query).unwrap_or_default(),
            plain
        )
    }
    pub fn create_lane(request: &CreateLaneRequest) -> Call<String> {
        call!(
            POST,
            "/lanes".into(),
            Some(request.to_json()),
            vec![],
            |v| text(v, "lane_id")
        )
    }
    pub fn get_lane(lane_id: &str) -> Call<Lane> {
        call!(
            GET,
            format!("/lanes/{}", encode(lane_id)),
            None,
            vec![],
            plain
        )
    }
    pub fn delete_lane(lane_id: &str) -> Call<crate::org::SuccessResponse> {
        call!(
            DELETE,
            format!("/lanes/{}", encode(lane_id)),
            None,
            vec![],
            plain
        )
    }
    pub fn list_tracks(p: Option<&PageParams>) -> Call<ListTracksResponse> {
        call!(
            GET,
            "/tracks".into(),
            None,
            p.map(PageParams::to_query).unwrap_or_default(),
            plain
        )
    }
    pub fn create_track(request: &CreateTrackRequest) -> Call<Track> {
        call!(POST, "/tracks".into(), body(request), vec![], |v| field(
            v, "track"
        ))
    }
    pub fn get_track(track_id: &str) -> Call<Track> {
        call!(
            GET,
            format!("/tracks/{}", encode(track_id)),
            None,
            vec![],
            |v| field(v, "track")
        )
    }
    pub fn update_track(track_id: &str, request: &UpdateTrackRequest) -> Call<Track> {
        call!(
            PATCH,
            format!("/tracks/{}", encode(track_id)),
            body(request),
            vec![],
            |v| field(v, "track")
        )
    }
    pub fn delete_track(track_id: &str) -> Call<crate::org::SuccessResponse> {
        call!(
            DELETE,
            format!("/tracks/{}", encode(track_id)),
            None,
            vec![],
            plain
        )
    }
    pub fn list_track_lanes(track_id: &str, p: Option<&PageParams>) -> Call<ListLanesResponse> {
        call!(
            GET,
            format!("/tracks/{}/lanes", encode(track_id)),
            None,
            p.map(PageParams::to_query).unwrap_or_default(),
            plain
        )
    }
    pub fn get_email_usage(p: Option<&TimeSeriesParams>) -> Call<EmailUsage> {
        call!(
            GET,
            "/usage/emails".into(),
            None,
            p.map(TimeSeriesParams::to_query).unwrap_or_default(),
            plain
        )
    }
    pub fn get_email_stats(p: Option<&TimeSeriesParams>) -> Call<EmailStats> {
        call!(
            GET,
            "/stats/emails".into(),
            None,
            p.map(TimeSeriesParams::to_query).unwrap_or_default(),
            plain
        )
    }
    pub fn list_webhooks(workspace_id: u64) -> Call<Vec<WebhookConfig>> {
        call!(
            GET,
            format!("/workspaces/{workspace_id}/webhooks"),
            None,
            vec![],
            |v| list(v, "webhooks")
        )
    }
    pub fn create_webhook(
        workspace_id: u64,
        request: &WebhookConfigRequest,
    ) -> Call<CreateWebhookResponse> {
        call!(
            POST,
            format!("/workspaces/{workspace_id}/webhooks"),
            body(request),
            vec![],
            plain
        )
    }
    pub fn get_webhook(workspace_id: u64, webhook_id: u64) -> Call<WebhookConfig> {
        call!(
            GET,
            format!("/workspaces/{workspace_id}/webhooks/{webhook_id}"),
            None,
            vec![],
            |v| field(v, "webhook")
        )
    }
    pub fn update_webhook(
        workspace_id: u64,
        webhook_id: u64,
        request: &WebhookConfigRequest,
    ) -> Call<WebhookConfig> {
        call!(
            PATCH,
            format!("/workspaces/{workspace_id}/webhooks/{webhook_id}"),
            body(request),
            vec![],
            |v| field(v, "webhook")
        )
    }
    pub fn delete_webhook(workspace_id: u64, webhook_id: u64) -> Call<crate::org::SuccessResponse> {
        call!(
            DELETE,
            format!("/workspaces/{workspace_id}/webhooks/{webhook_id}"),
            None,
            vec![],
            plain
        )
    }
    pub fn get_webhook_secret(workspace_id: u64, webhook_id: u64) -> Call<String> {
        call!(
            GET,
            format!("/workspaces/{workspace_id}/webhooks/{webhook_id}/secret"),
            None,
            vec![],
            |v| text(v, "signing_secret")
        )
    }
    pub fn list_bounces(
        workspace_id: u64,
        p: Option<&ListBouncesParams>,
    ) -> Call<ListBouncesResponse> {
        call!(
            GET,
            format!("/workspaces/{workspace_id}/bounces"),
            None,
            p.map(ListBouncesParams::to_query).unwrap_or_default(),
            plain
        )
    }
    pub fn delete_bounces(
        workspace_id: u64,
        emails: &[String],
    ) -> Call<crate::org::SuccessResponse> {
        call!(
            DELETE,
            format!("/workspaces/{workspace_id}/bounces"),
            Some(json!({ "emails": emails })),
            vec![],
            plain
        )
    }
    pub fn list_unsubscribes(
        workspace_id: u64,
        p: Option<&ListUnsubscribesParams>,
    ) -> Call<ListUnsubscribesResponse> {
        call!(
            GET,
            format!("/workspaces/{workspace_id}/unsubscribes"),
            None,
            p.map(ListUnsubscribesParams::to_query).unwrap_or_default(),
            plain
        )
    }
    pub fn delete_unsubscribes(
        workspace_id: u64,
        emails: &[String],
    ) -> Call<crate::org::SuccessResponse> {
        call!(
            DELETE,
            format!("/workspaces/{workspace_id}/unsubscribes"),
            Some(json!({ "emails": emails })),
            vec![],
            plain
        )
    }
    pub fn list_api_keys(workspace_id: u64) -> Call<Vec<ApiKey>> {
        call!(
            GET,
            format!("/workspaces/{workspace_id}/api_keys"),
            None,
            vec![],
            |v| list(v, "api_keys")
        )
    }
    pub fn create_api_key(workspace_id: u64, request: &ApiKeyRequest) -> Call<ApiKey> {
        call!(
            POST,
            format!("/workspaces/{workspace_id}/api_keys"),
            body(request),
            vec![],
            |v| field(v, "api_key")
        )
    }
    pub fn get_api_key(workspace_id: u64, api_key_id: &str) -> Call<ApiKey> {
        call!(
            GET,
            format!("/workspaces/{workspace_id}/api_keys/{}", encode(api_key_id)),
            None,
            vec![],
            |v| field(v, "api_key")
        )
    }
    pub fn update_api_key(
        workspace_id: u64,
        api_key_id: &str,
        request: &ApiKeyRequest,
    ) -> Call<ApiKey> {
        call!(
            PATCH,
            format!("/workspaces/{workspace_id}/api_keys/{}", encode(api_key_id)),
            body(request),
            vec![],
            |v| field(v, "api_key")
        )
    }
    pub fn delete_api_key(
        workspace_id: u64,
        api_key_id: &str,
    ) -> Call<crate::org::SuccessResponse> {
        call!(
            DELETE,
            format!("/workspaces/{workspace_id}/api_keys/{}", encode(api_key_id)),
            None,
            vec![],
            plain
        )
    }
    pub fn list_domain_fleet_radar(
        p: Option<&ListDomainFleetRadarParams>,
    ) -> Call<ListDomainFleetRadarResponse> {
        call!(
            GET,
            "/analytics/radar/domain-fleet".into(),
            None,
            p.map(ListDomainFleetRadarParams::to_query)
                .unwrap_or_default(),
            plain
        )
    }
    pub fn get_queue_depth(track_id: Option<&str>) -> Call<QueueDepth> {
        call!(
            GET,
            "/analytics/queue-depth".into(),
            None,
            Query::default().text("track_id", track_id).0,
            plain
        )
    }
    pub fn list_google_postmaster_domain_stats(
        p: Option<&GooglePostmasterParams>,
    ) -> Call<ListGooglePostmasterDomainStatsResponse> {
        call!(
            GET,
            "/analytics/google-postmaster/domain-stats".into(),
            None,
            p.map(GooglePostmasterParams::to_query).unwrap_or_default(),
            plain
        )
    }
    pub fn list_google_postmaster_compliance_reports(
        p: Option<&GooglePostmasterParams>,
    ) -> Call<ListGooglePostmasterComplianceReportsResponse> {
        call!(
            GET,
            "/analytics/google-postmaster/compliance-reports".into(),
            None,
            p.map(GooglePostmasterParams::to_query).unwrap_or_default(),
            plain
        )
    }
}
