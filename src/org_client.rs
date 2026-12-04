//! Laneful organization API client.

use crate::client::{HttpCore, encode_path};
use crate::error::Result;
use crate::org::{
    CreateDomainRequest, Domain, ListDomainSpamRatioRadarParams, ListDomainSpamRatioRadarResponse,
    ListDomainsParams, ListDomainsResponse, ListGooglePostmasterSpamReportsParams,
    ListGooglePostmasterSpamReportsResponse, ListSndsReportsParams, ListSndsReportsResponse,
    ListUnsubscribeGroupsParams, ListUnsubscribeGroupsResponse, SuccessResponse, UnsubscribeGroup,
    UpdateDomainRequest, parse_domain, parse_list_domains, parse_unsubscribe_group,
};
use crate::org_api::*;
use reqwest::Method;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Host of the organization API.
pub const DEFAULT_ORG_BASE_URL: &str = "https://api.laneful.net";

/// Client for the Laneful organization API: workspaces, lanes, tracks, domains,
/// unsubscribe groups, webhooks, bounces and unsubscribes, API keys, usage and
/// deliverability analytics.
///
/// It needs an `api_only`, `read_only` or `full_access` API key. A key scoped to one workspace can
/// only call that workspace's endpoints.
///
/// # Example
///
/// ```no_run
/// use laneful_rs::LanefulOrgClient;
///
/// let org = LanefulOrgClient::new("my-org-api-key").unwrap();
/// let domains = org.list_domains(42, None).unwrap();
/// ```
#[derive(Debug, Clone)]
pub struct LanefulOrgClient {
    core: HttpCore,
}

impl LanefulOrgClient {
    /// Create an organization API client for `https://api.laneful.net`.
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        Self::with_base_url(DEFAULT_ORG_BASE_URL, api_key)
    }

    /// Create an organization API client for another host, such as a test server.
    pub fn with_base_url(base_url: impl Into<String>, api_key: impl Into<String>) -> Result<Self> {
        Ok(Self {
            core: HttpCore::new(base_url, api_key)?,
        })
    }

    fn request_sync<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
        query: &[(String, String)],
    ) -> Result<T> {
        self.core.request_sync(method, path, body, query)
    }

    fn run_sync<T>(&self, call: Call<T>) -> Result<T> {
        self.core.run_sync(call)
    }

    #[cfg(feature = "async")]
    async fn request_async<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
        query: &[(String, String)],
    ) -> Result<T> {
        self.core.request_async(method, path, body, query).await
    }

    #[cfg(feature = "async")]
    async fn run_async<T>(&self, call: Call<T>) -> Result<T> {
        self.core.run_async(call).await
    }

    /// List unsubscribe groups for a workspace.
    pub fn list_unsubscribe_groups(
        &self,
        workspace_id: u64,
        params: Option<&ListUnsubscribeGroupsParams>,
    ) -> Result<ListUnsubscribeGroupsResponse> {
        let query = params
            .map(ListUnsubscribeGroupsParams::to_query)
            .unwrap_or_default();
        self.request_sync(
            Method::GET,
            &format!("/workspaces/{workspace_id}/unsubscribe-groups"),
            None::<&()>,
            &query,
        )
    }

    /// Create an unsubscribe group in a workspace.
    pub fn create_unsubscribe_group(
        &self,
        workspace_id: u64,
        name: impl Into<String>,
    ) -> Result<UnsubscribeGroup> {
        let body = serde_json::json!({ "name": name.into() });
        let value: serde_json::Value = self.request_sync(
            Method::POST,
            &format!("/workspaces/{workspace_id}/unsubscribe-groups"),
            Some(&body),
            &[],
        )?;
        parse_unsubscribe_group(value)
    }

    /// Update an unsubscribe group.
    pub fn update_unsubscribe_group(
        &self,
        workspace_id: u64,
        unsubscribe_group_id: u64,
        name: impl Into<String>,
    ) -> Result<UnsubscribeGroup> {
        let body = serde_json::json!({ "name": name.into() });
        let value: serde_json::Value = self.request_sync(
            Method::PATCH,
            &format!("/workspaces/{workspace_id}/unsubscribe-groups/{unsubscribe_group_id}"),
            Some(&body),
            &[],
        )?;
        parse_unsubscribe_group(value)
    }

    /// List sending domains for a workspace.
    pub fn list_domains(
        &self,
        workspace_id: u64,
        params: Option<&ListDomainsParams>,
    ) -> Result<ListDomainsResponse> {
        let query = params.map(ListDomainsParams::to_query).unwrap_or_default();
        let value: serde_json::Value = self.request_sync(
            Method::GET,
            &format!("/workspaces/{workspace_id}/domains"),
            None::<&()>,
            &query,
        )?;
        parse_list_domains(value)
    }

    /// Get a single sending domain by name.
    pub fn get_domain(&self, workspace_id: u64, domain: &str) -> Result<Domain> {
        let value: serde_json::Value = self.request_sync(
            Method::GET,
            &format!("/workspaces/{workspace_id}/domains/{}", encode_path(domain)),
            None::<&()>,
            &[],
        )?;
        parse_domain(value)
    }

    /// Create a sending domain in a workspace.
    pub fn create_domain(
        &self,
        workspace_id: u64,
        request: &CreateDomainRequest,
    ) -> Result<Domain> {
        let value: serde_json::Value = self.request_sync(
            Method::POST,
            &format!("/workspaces/{workspace_id}/domains"),
            Some(request),
            &[],
        )?;
        parse_domain(value)
    }

    /// Update a domain's mutable settings (currently the email track).
    pub fn update_domain(
        &self,
        workspace_id: u64,
        domain: &str,
        request: &UpdateDomainRequest,
    ) -> Result<Domain> {
        let value: serde_json::Value = self.request_sync(
            Method::PATCH,
            &format!("/workspaces/{workspace_id}/domains/{}", encode_path(domain)),
            Some(request),
            &[],
        )?;
        parse_domain(value)
    }

    /// Check the domain's DNS records now and return the domain with the result. Each DNS
    /// record carries a `status` (verified, missing, invalid or multiple_records). Fails with
    /// status 400 when the domain is not in the workspace, 429 when checks are rate limited, and
    /// 503 when DNS lookups are unavailable (retry later).
    pub fn verify_domain(&self, workspace_id: u64, domain: &str) -> Result<Domain> {
        let value: serde_json::Value = self.request_sync(
            Method::POST,
            &format!(
                "/workspaces/{workspace_id}/domains/{}/verify",
                encode_path(domain)
            ),
            None::<&()>,
            &[],
        )?;
        parse_domain(value)
    }

    /// Delete a sending domain from a workspace.
    pub fn delete_domain(&self, workspace_id: u64, domain: &str) -> Result<SuccessResponse> {
        self.request_sync(
            Method::DELETE,
            &format!("/workspaces/{workspace_id}/domains/{}", encode_path(domain)),
            None::<&()>,
            &[],
        )
    }

    /// List domains whose spam complaint ratio reached a critical level.
    pub fn list_domain_spam_ratio_radar(
        &self,
        params: Option<&ListDomainSpamRatioRadarParams>,
    ) -> Result<ListDomainSpamRatioRadarResponse> {
        let query = params
            .map(ListDomainSpamRatioRadarParams::to_query)
            .unwrap_or_default();
        self.request_sync(
            Method::GET,
            "/analytics/radar/domain-spam-ratio",
            None::<&()>,
            &query,
        )
    }

    /// List daily Google Postmaster Tools spam-rate reports.
    pub fn list_google_postmaster_spam_reports(
        &self,
        params: Option<&ListGooglePostmasterSpamReportsParams>,
    ) -> Result<ListGooglePostmasterSpamReportsResponse> {
        let query = params
            .map(ListGooglePostmasterSpamReportsParams::to_query)
            .unwrap_or_default();
        self.request_sync(
            Method::GET,
            "/analytics/google-postmaster/spam-reports",
            None::<&()>,
            &query,
        )
    }

    /// List daily Microsoft SNDS reports for the organization's sending IPs.
    pub fn list_snds_reports(
        &self,
        params: Option<&ListSndsReportsParams>,
    ) -> Result<ListSndsReportsResponse> {
        let query = params
            .map(ListSndsReportsParams::to_query)
            .unwrap_or_default();
        self.request_sync(
            Method::GET,
            "/analytics/microsoft-snds/reports",
            None::<&()>,
            &query,
        )
    }

    /// List the organization's workspaces.
    pub fn list_workspaces(
        &self,
        params: Option<&ListWorkspacesParams>,
    ) -> Result<ListWorkspacesResponse> {
        self.run_sync(calls::list_workspaces(params))
    }

    /// Create a workspace.
    pub fn create_workspace(&self, name: impl Into<String>) -> Result<Workspace> {
        self.run_sync(calls::create_workspace(name.into()))
    }

    /// Rename a workspace.
    pub fn update_workspace(
        &self,
        workspace_id: u64,
        name: impl Into<String>,
    ) -> Result<SuccessResponse> {
        self.run_sync(calls::update_workspace(workspace_id, name.into()))
    }

    /// Delete a workspace.
    pub fn delete_workspace(&self, workspace_id: u64) -> Result<SuccessResponse> {
        self.run_sync(calls::delete_workspace(workspace_id))
    }

    /// List the organization's lanes.
    pub fn list_lanes(&self, params: Option<&ListLanesParams>) -> Result<ListLanesResponse> {
        self.run_sync(calls::list_lanes(params))
    }

    /// Create an IP or relay lane and return its ID.
    pub fn create_lane(&self, request: &CreateLaneRequest) -> Result<String> {
        self.run_sync(calls::create_lane(request))
    }

    /// Get a lane.
    pub fn get_lane(&self, lane_id: &str) -> Result<Lane> {
        self.run_sync(calls::get_lane(lane_id))
    }

    /// Delete a lane. Fails with a 400 while a track uses it.
    pub fn delete_lane(&self, lane_id: &str) -> Result<SuccessResponse> {
        self.run_sync(calls::delete_lane(lane_id))
    }

    /// List the organization's tracks.
    pub fn list_tracks(&self, params: Option<&PageParams>) -> Result<ListTracksResponse> {
        self.run_sync(calls::list_tracks(params))
    }

    /// Create a track.
    pub fn create_track(&self, request: &CreateTrackRequest) -> Result<Track> {
        self.run_sync(calls::create_track(request))
    }

    /// Get a track.
    pub fn get_track(&self, track_id: &str) -> Result<Track> {
        self.run_sync(calls::get_track(track_id))
    }

    /// Update a track's title, tags or lanes.
    pub fn update_track(&self, track_id: &str, request: &UpdateTrackRequest) -> Result<Track> {
        self.run_sync(calls::update_track(track_id, request))
    }

    /// Delete a track. Fails with a 400 while an API key or domain uses it.
    pub fn delete_track(&self, track_id: &str) -> Result<SuccessResponse> {
        self.run_sync(calls::delete_track(track_id))
    }

    /// List the lanes of a track.
    pub fn list_track_lanes(
        &self,
        track_id: &str,
        params: Option<&PageParams>,
    ) -> Result<ListLanesResponse> {
        self.run_sync(calls::list_track_lanes(track_id, params))
    }

    /// Get how many emails the organization sent, per day or month.
    pub fn get_email_usage(&self, params: Option<&TimeSeriesParams>) -> Result<EmailUsage> {
        self.run_sync(calls::get_email_usage(params))
    }

    /// Get email event counts (deliveries, bounces, opens, ...), per day or month.
    pub fn get_email_stats(&self, params: Option<&TimeSeriesParams>) -> Result<EmailStats> {
        self.run_sync(calls::get_email_stats(params))
    }

    /// List a workspace's webhooks.
    pub fn list_webhooks(&self, workspace_id: u64) -> Result<Vec<WebhookConfig>> {
        self.run_sync(calls::list_webhooks(workspace_id))
    }

    /// Create a webhook (at most 5 per workspace). The response carries its signing secret.
    pub fn create_webhook(
        &self,
        workspace_id: u64,
        request: &WebhookConfigRequest,
    ) -> Result<CreateWebhookResponse> {
        self.run_sync(calls::create_webhook(workspace_id, request))
    }

    /// Get a webhook.
    pub fn get_webhook(&self, workspace_id: u64, webhook_id: u64) -> Result<WebhookConfig> {
        self.run_sync(calls::get_webhook(workspace_id, webhook_id))
    }

    /// Replace a webhook's settings. A `None` batch_mode or transformation_type resets it to its default.
    pub fn update_webhook(
        &self,
        workspace_id: u64,
        webhook_id: u64,
        request: &WebhookConfigRequest,
    ) -> Result<WebhookConfig> {
        self.run_sync(calls::update_webhook(workspace_id, webhook_id, request))
    }

    /// Delete a webhook.
    pub fn delete_webhook(&self, workspace_id: u64, webhook_id: u64) -> Result<SuccessResponse> {
        self.run_sync(calls::delete_webhook(workspace_id, webhook_id))
    }

    /// Get the secret used to sign a webhook's payloads, for `verify_webhook_signature`.
    pub fn get_webhook_secret(&self, workspace_id: u64, webhook_id: u64) -> Result<String> {
        self.run_sync(calls::get_webhook_secret(workspace_id, webhook_id))
    }

    /// List a workspace's bounces and spam complaints.
    pub fn list_bounces(
        &self,
        workspace_id: u64,
        params: Option<&ListBouncesParams>,
    ) -> Result<ListBouncesResponse> {
        self.run_sync(calls::list_bounces(workspace_id, params))
    }

    /// Remove addresses from a workspace's bounce list so they can be sent to again.
    pub fn delete_bounces(&self, workspace_id: u64, emails: &[String]) -> Result<SuccessResponse> {
        self.run_sync(calls::delete_bounces(workspace_id, emails))
    }

    /// List a workspace's unsubscribed addresses.
    pub fn list_unsubscribes(
        &self,
        workspace_id: u64,
        params: Option<&ListUnsubscribesParams>,
    ) -> Result<ListUnsubscribesResponse> {
        self.run_sync(calls::list_unsubscribes(workspace_id, params))
    }

    /// Resubscribe addresses in a workspace.
    pub fn delete_unsubscribes(
        &self,
        workspace_id: u64,
        emails: &[String],
    ) -> Result<SuccessResponse> {
        self.run_sync(calls::delete_unsubscribes(workspace_id, emails))
    }

    /// List a workspace's API keys. Their secrets are not returned.
    pub fn list_api_keys(&self, workspace_id: u64) -> Result<Vec<ApiKey>> {
        self.run_sync(calls::list_api_keys(workspace_id))
    }

    /// Create an API key. The returned key's `key` is the secret, which is only returned here.
    pub fn create_api_key(&self, workspace_id: u64, request: &ApiKeyRequest) -> Result<ApiKey> {
        self.run_sync(calls::create_api_key(workspace_id, request))
    }

    /// Get an API key.
    pub fn get_api_key(&self, workspace_id: u64, api_key_id: &str) -> Result<ApiKey> {
        self.run_sync(calls::get_api_key(workspace_id, api_key_id))
    }

    /// Update an API key's name, track or allowed IPs.
    pub fn update_api_key(
        &self,
        workspace_id: u64,
        api_key_id: &str,
        request: &ApiKeyRequest,
    ) -> Result<ApiKey> {
        self.run_sync(calls::update_api_key(workspace_id, api_key_id, request))
    }

    /// Delete an API key.
    pub fn delete_api_key(&self, workspace_id: u64, api_key_id: &str) -> Result<SuccessResponse> {
        self.run_sync(calls::delete_api_key(workspace_id, api_key_id))
    }

    /// List the deliverability health of every sending domain, worst first.
    pub fn list_domain_fleet_radar(
        &self,
        params: Option<&ListDomainFleetRadarParams>,
    ) -> Result<ListDomainFleetRadarResponse> {
        self.run_sync(calls::list_domain_fleet_radar(params))
    }

    /// Get the mail queued for delivery per track and mailbox provider (enterprise only).
    pub fn get_queue_depth(&self, track_id: Option<&str>) -> Result<QueueDepth> {
        self.run_sync(calls::get_queue_depth(track_id))
    }

    /// List daily Google Postmaster Tools stats per domain.
    pub fn list_google_postmaster_domain_stats(
        &self,
        params: Option<&GooglePostmasterParams>,
    ) -> Result<ListGooglePostmasterDomainStatsResponse> {
        self.run_sync(calls::list_google_postmaster_domain_stats(params))
    }

    /// List Google's verdicts on the Gmail bulk-sender requirements per domain.
    pub fn list_google_postmaster_compliance_reports(
        &self,
        params: Option<&GooglePostmasterParams>,
    ) -> Result<ListGooglePostmasterComplianceReportsResponse> {
        self.run_sync(calls::list_google_postmaster_compliance_reports(params))
    }

    /// List unsubscribe groups for a workspace asynchronously.
    #[cfg(feature = "async")]
    pub async fn list_unsubscribe_groups_async(
        &self,
        workspace_id: u64,
        params: Option<&ListUnsubscribeGroupsParams>,
    ) -> Result<ListUnsubscribeGroupsResponse> {
        let query = params
            .map(ListUnsubscribeGroupsParams::to_query)
            .unwrap_or_default();
        self.request_async(
            Method::GET,
            &format!("/workspaces/{workspace_id}/unsubscribe-groups"),
            None::<&()>,
            &query,
        )
        .await
    }

    /// Create an unsubscribe group in a workspace asynchronously.
    #[cfg(feature = "async")]
    pub async fn create_unsubscribe_group_async(
        &self,
        workspace_id: u64,
        name: impl Into<String>,
    ) -> Result<UnsubscribeGroup> {
        let body = serde_json::json!({ "name": name.into() });
        let value: serde_json::Value = self
            .request_async(
                Method::POST,
                &format!("/workspaces/{workspace_id}/unsubscribe-groups"),
                Some(&body),
                &[],
            )
            .await?;
        parse_unsubscribe_group(value)
    }

    /// Update an unsubscribe group asynchronously.
    #[cfg(feature = "async")]
    pub async fn update_unsubscribe_group_async(
        &self,
        workspace_id: u64,
        unsubscribe_group_id: u64,
        name: impl Into<String>,
    ) -> Result<UnsubscribeGroup> {
        let body = serde_json::json!({ "name": name.into() });
        let value: serde_json::Value = self
            .request_async(
                Method::PATCH,
                &format!("/workspaces/{workspace_id}/unsubscribe-groups/{unsubscribe_group_id}"),
                Some(&body),
                &[],
            )
            .await?;
        parse_unsubscribe_group(value)
    }

    /// List sending domains for a workspace asynchronously.
    #[cfg(feature = "async")]
    pub async fn list_domains_async(
        &self,
        workspace_id: u64,
        params: Option<&ListDomainsParams>,
    ) -> Result<ListDomainsResponse> {
        let query = params.map(ListDomainsParams::to_query).unwrap_or_default();
        let value: serde_json::Value = self
            .request_async(
                Method::GET,
                &format!("/workspaces/{workspace_id}/domains"),
                None::<&()>,
                &query,
            )
            .await?;
        parse_list_domains(value)
    }

    /// Get a single sending domain by name asynchronously.
    #[cfg(feature = "async")]
    pub async fn get_domain_async(&self, workspace_id: u64, domain: &str) -> Result<Domain> {
        let value: serde_json::Value = self
            .request_async(
                Method::GET,
                &format!("/workspaces/{workspace_id}/domains/{}", encode_path(domain)),
                None::<&()>,
                &[],
            )
            .await?;
        parse_domain(value)
    }

    /// Create a sending domain in a workspace asynchronously.
    #[cfg(feature = "async")]
    pub async fn create_domain_async(
        &self,
        workspace_id: u64,
        request: &CreateDomainRequest,
    ) -> Result<Domain> {
        let value: serde_json::Value = self
            .request_async(
                Method::POST,
                &format!("/workspaces/{workspace_id}/domains"),
                Some(request),
                &[],
            )
            .await?;
        parse_domain(value)
    }

    /// Update a domain's email track asynchronously.
    #[cfg(feature = "async")]
    pub async fn update_domain_async(
        &self,
        workspace_id: u64,
        domain: &str,
        request: &UpdateDomainRequest,
    ) -> Result<Domain> {
        let value: serde_json::Value = self
            .request_async(
                Method::PATCH,
                &format!("/workspaces/{workspace_id}/domains/{}", encode_path(domain)),
                Some(request),
                &[],
            )
            .await?;
        parse_domain(value)
    }

    /// Trigger DNS verification for a domain asynchronously.
    #[cfg(feature = "async")]
    pub async fn verify_domain_async(&self, workspace_id: u64, domain: &str) -> Result<Domain> {
        let value: serde_json::Value = self
            .request_async(
                Method::POST,
                &format!(
                    "/workspaces/{workspace_id}/domains/{}/verify",
                    encode_path(domain)
                ),
                None::<&()>,
                &[],
            )
            .await?;
        parse_domain(value)
    }

    /// Delete a sending domain from a workspace asynchronously.
    #[cfg(feature = "async")]
    pub async fn delete_domain_async(
        &self,
        workspace_id: u64,
        domain: &str,
    ) -> Result<SuccessResponse> {
        self.request_async(
            Method::DELETE,
            &format!("/workspaces/{workspace_id}/domains/{}", encode_path(domain)),
            None::<&()>,
            &[],
        )
        .await
    }

    /// List domain spam-ratio radar entries asynchronously.
    #[cfg(feature = "async")]
    pub async fn list_domain_spam_ratio_radar_async(
        &self,
        params: Option<&ListDomainSpamRatioRadarParams>,
    ) -> Result<ListDomainSpamRatioRadarResponse> {
        let query = params
            .map(ListDomainSpamRatioRadarParams::to_query)
            .unwrap_or_default();
        self.request_async(
            Method::GET,
            "/analytics/radar/domain-spam-ratio",
            None::<&()>,
            &query,
        )
        .await
    }

    /// List Google Postmaster spam reports asynchronously.
    #[cfg(feature = "async")]
    pub async fn list_google_postmaster_spam_reports_async(
        &self,
        params: Option<&ListGooglePostmasterSpamReportsParams>,
    ) -> Result<ListGooglePostmasterSpamReportsResponse> {
        let query = params
            .map(ListGooglePostmasterSpamReportsParams::to_query)
            .unwrap_or_default();
        self.request_async(
            Method::GET,
            "/analytics/google-postmaster/spam-reports",
            None::<&()>,
            &query,
        )
        .await
    }

    /// List Microsoft SNDS reports asynchronously.
    #[cfg(feature = "async")]
    pub async fn list_snds_reports_async(
        &self,
        params: Option<&ListSndsReportsParams>,
    ) -> Result<ListSndsReportsResponse> {
        let query = params
            .map(ListSndsReportsParams::to_query)
            .unwrap_or_default();
        self.request_async(
            Method::GET,
            "/analytics/microsoft-snds/reports",
            None::<&()>,
            &query,
        )
        .await
    }

    /// List the organization's workspaces. (async)
    #[cfg(feature = "async")]
    pub async fn list_workspaces_async(
        &self,
        params: Option<&ListWorkspacesParams>,
    ) -> Result<ListWorkspacesResponse> {
        self.run_async(calls::list_workspaces(params)).await
    }

    /// Create a workspace. (async)
    #[cfg(feature = "async")]
    pub async fn create_workspace_async(&self, name: impl Into<String>) -> Result<Workspace> {
        self.run_async(calls::create_workspace(name.into())).await
    }

    /// Rename a workspace. (async)
    #[cfg(feature = "async")]
    pub async fn update_workspace_async(
        &self,
        workspace_id: u64,
        name: impl Into<String>,
    ) -> Result<SuccessResponse> {
        self.run_async(calls::update_workspace(workspace_id, name.into()))
            .await
    }

    /// Delete a workspace. (async)
    #[cfg(feature = "async")]
    pub async fn delete_workspace_async(&self, workspace_id: u64) -> Result<SuccessResponse> {
        self.run_async(calls::delete_workspace(workspace_id)).await
    }

    /// List the organization's lanes. (async)
    #[cfg(feature = "async")]
    pub async fn list_lanes_async(
        &self,
        params: Option<&ListLanesParams>,
    ) -> Result<ListLanesResponse> {
        self.run_async(calls::list_lanes(params)).await
    }

    /// Create an IP or relay lane and return its ID. (async)
    #[cfg(feature = "async")]
    pub async fn create_lane_async(&self, request: &CreateLaneRequest) -> Result<String> {
        self.run_async(calls::create_lane(request)).await
    }

    /// Get a lane. (async)
    #[cfg(feature = "async")]
    pub async fn get_lane_async(&self, lane_id: &str) -> Result<Lane> {
        self.run_async(calls::get_lane(lane_id)).await
    }

    /// Delete a lane. Fails with a 400 while a track uses it. (async)
    #[cfg(feature = "async")]
    pub async fn delete_lane_async(&self, lane_id: &str) -> Result<SuccessResponse> {
        self.run_async(calls::delete_lane(lane_id)).await
    }

    /// List the organization's tracks. (async)
    #[cfg(feature = "async")]
    pub async fn list_tracks_async(
        &self,
        params: Option<&PageParams>,
    ) -> Result<ListTracksResponse> {
        self.run_async(calls::list_tracks(params)).await
    }

    /// Create a track. (async)
    #[cfg(feature = "async")]
    pub async fn create_track_async(&self, request: &CreateTrackRequest) -> Result<Track> {
        self.run_async(calls::create_track(request)).await
    }

    /// Get a track. (async)
    #[cfg(feature = "async")]
    pub async fn get_track_async(&self, track_id: &str) -> Result<Track> {
        self.run_async(calls::get_track(track_id)).await
    }

    /// Update a track's title, tags or lanes. (async)
    #[cfg(feature = "async")]
    pub async fn update_track_async(
        &self,
        track_id: &str,
        request: &UpdateTrackRequest,
    ) -> Result<Track> {
        self.run_async(calls::update_track(track_id, request)).await
    }

    /// Delete a track. Fails with a 400 while an API key or domain uses it. (async)
    #[cfg(feature = "async")]
    pub async fn delete_track_async(&self, track_id: &str) -> Result<SuccessResponse> {
        self.run_async(calls::delete_track(track_id)).await
    }

    /// List the lanes of a track. (async)
    #[cfg(feature = "async")]
    pub async fn list_track_lanes_async(
        &self,
        track_id: &str,
        params: Option<&PageParams>,
    ) -> Result<ListLanesResponse> {
        self.run_async(calls::list_track_lanes(track_id, params))
            .await
    }

    /// Get how many emails the organization sent, per day or month. (async)
    #[cfg(feature = "async")]
    pub async fn get_email_usage_async(
        &self,
        params: Option<&TimeSeriesParams>,
    ) -> Result<EmailUsage> {
        self.run_async(calls::get_email_usage(params)).await
    }

    /// Get email event counts (deliveries, bounces, opens, ...), per day or month. (async)
    #[cfg(feature = "async")]
    pub async fn get_email_stats_async(
        &self,
        params: Option<&TimeSeriesParams>,
    ) -> Result<EmailStats> {
        self.run_async(calls::get_email_stats(params)).await
    }

    /// List a workspace's webhooks. (async)
    #[cfg(feature = "async")]
    pub async fn list_webhooks_async(&self, workspace_id: u64) -> Result<Vec<WebhookConfig>> {
        self.run_async(calls::list_webhooks(workspace_id)).await
    }

    /// Create a webhook (at most 5 per workspace). The response carries its signing secret. (async)
    #[cfg(feature = "async")]
    pub async fn create_webhook_async(
        &self,
        workspace_id: u64,
        request: &WebhookConfigRequest,
    ) -> Result<CreateWebhookResponse> {
        self.run_async(calls::create_webhook(workspace_id, request))
            .await
    }

    /// Get a webhook. (async)
    #[cfg(feature = "async")]
    pub async fn get_webhook_async(
        &self,
        workspace_id: u64,
        webhook_id: u64,
    ) -> Result<WebhookConfig> {
        self.run_async(calls::get_webhook(workspace_id, webhook_id))
            .await
    }

    /// Replace a webhook's settings. A `None` batch_mode or transformation_type resets it to its default. (async)
    #[cfg(feature = "async")]
    pub async fn update_webhook_async(
        &self,
        workspace_id: u64,
        webhook_id: u64,
        request: &WebhookConfigRequest,
    ) -> Result<WebhookConfig> {
        self.run_async(calls::update_webhook(workspace_id, webhook_id, request))
            .await
    }

    /// Delete a webhook. (async)
    #[cfg(feature = "async")]
    pub async fn delete_webhook_async(
        &self,
        workspace_id: u64,
        webhook_id: u64,
    ) -> Result<SuccessResponse> {
        self.run_async(calls::delete_webhook(workspace_id, webhook_id))
            .await
    }

    /// Get the secret used to sign a webhook's payloads, for `verify_webhook_signature`. (async)
    #[cfg(feature = "async")]
    pub async fn get_webhook_secret_async(
        &self,
        workspace_id: u64,
        webhook_id: u64,
    ) -> Result<String> {
        self.run_async(calls::get_webhook_secret(workspace_id, webhook_id))
            .await
    }

    /// List a workspace's bounces and spam complaints. (async)
    #[cfg(feature = "async")]
    pub async fn list_bounces_async(
        &self,
        workspace_id: u64,
        params: Option<&ListBouncesParams>,
    ) -> Result<ListBouncesResponse> {
        self.run_async(calls::list_bounces(workspace_id, params))
            .await
    }

    /// Remove addresses from a workspace's bounce list so they can be sent to again. (async)
    #[cfg(feature = "async")]
    pub async fn delete_bounces_async(
        &self,
        workspace_id: u64,
        emails: &[String],
    ) -> Result<SuccessResponse> {
        self.run_async(calls::delete_bounces(workspace_id, emails))
            .await
    }

    /// List a workspace's unsubscribed addresses. (async)
    #[cfg(feature = "async")]
    pub async fn list_unsubscribes_async(
        &self,
        workspace_id: u64,
        params: Option<&ListUnsubscribesParams>,
    ) -> Result<ListUnsubscribesResponse> {
        self.run_async(calls::list_unsubscribes(workspace_id, params))
            .await
    }

    /// Resubscribe addresses in a workspace. (async)
    #[cfg(feature = "async")]
    pub async fn delete_unsubscribes_async(
        &self,
        workspace_id: u64,
        emails: &[String],
    ) -> Result<SuccessResponse> {
        self.run_async(calls::delete_unsubscribes(workspace_id, emails))
            .await
    }

    /// List a workspace's API keys. Their secrets are not returned. (async)
    #[cfg(feature = "async")]
    pub async fn list_api_keys_async(&self, workspace_id: u64) -> Result<Vec<ApiKey>> {
        self.run_async(calls::list_api_keys(workspace_id)).await
    }

    /// Create an API key. The returned key's `key` is the secret, which is only returned here. (async)
    #[cfg(feature = "async")]
    pub async fn create_api_key_async(
        &self,
        workspace_id: u64,
        request: &ApiKeyRequest,
    ) -> Result<ApiKey> {
        self.run_async(calls::create_api_key(workspace_id, request))
            .await
    }

    /// Get an API key. (async)
    #[cfg(feature = "async")]
    pub async fn get_api_key_async(&self, workspace_id: u64, api_key_id: &str) -> Result<ApiKey> {
        self.run_async(calls::get_api_key(workspace_id, api_key_id))
            .await
    }

    /// Update an API key's name, track or allowed IPs. (async)
    #[cfg(feature = "async")]
    pub async fn update_api_key_async(
        &self,
        workspace_id: u64,
        api_key_id: &str,
        request: &ApiKeyRequest,
    ) -> Result<ApiKey> {
        self.run_async(calls::update_api_key(workspace_id, api_key_id, request))
            .await
    }

    /// Delete an API key. (async)
    #[cfg(feature = "async")]
    pub async fn delete_api_key_async(
        &self,
        workspace_id: u64,
        api_key_id: &str,
    ) -> Result<SuccessResponse> {
        self.run_async(calls::delete_api_key(workspace_id, api_key_id))
            .await
    }

    /// List the deliverability health of every sending domain, worst first. (async)
    #[cfg(feature = "async")]
    pub async fn list_domain_fleet_radar_async(
        &self,
        params: Option<&ListDomainFleetRadarParams>,
    ) -> Result<ListDomainFleetRadarResponse> {
        self.run_async(calls::list_domain_fleet_radar(params)).await
    }

    /// Get the mail queued for delivery per track and mailbox provider (enterprise only). (async)
    #[cfg(feature = "async")]
    pub async fn get_queue_depth_async(&self, track_id: Option<&str>) -> Result<QueueDepth> {
        self.run_async(calls::get_queue_depth(track_id)).await
    }

    /// List daily Google Postmaster Tools stats per domain. (async)
    #[cfg(feature = "async")]
    pub async fn list_google_postmaster_domain_stats_async(
        &self,
        params: Option<&GooglePostmasterParams>,
    ) -> Result<ListGooglePostmasterDomainStatsResponse> {
        self.run_async(calls::list_google_postmaster_domain_stats(params))
            .await
    }

    /// List Google's verdicts on the Gmail bulk-sender requirements per domain. (async)
    #[cfg(feature = "async")]
    pub async fn list_google_postmaster_compliance_reports_async(
        &self,
        params: Option<&GooglePostmasterParams>,
    ) -> Result<ListGooglePostmasterComplianceReportsResponse> {
        self.run_async(calls::list_google_postmaster_compliance_reports(params))
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::LanefulError;
    use mockito::Matcher;

    #[test]
    fn list_unsubscribe_groups_parses_response() {
        let mut server = mockito::Server::new();
        let mock = server
            .mock("GET", "/v1/workspaces/42/unsubscribe-groups")
            .with_status(200)
            .with_body(r#"{"unsubscribe_groups":[{"unsubscribe_group_id":9,"name":"Newsletters","created_at":1}]}"#)
            .create();

        let client = LanefulOrgClient::with_base_url(server.url(), "test-token").unwrap();
        let result = client.list_unsubscribe_groups(42, None).unwrap();
        mock.assert();
        assert_eq!(result.unsubscribe_groups[0].name, "Newsletters");
    }

    #[test]
    fn api_errors_read_error_and_message() {
        let cases = [
            (
                400,
                r#"{"message":"request body has an error"}"#,
                "request body has an error",
            ),
            (
                400,
                r#"{"error":"relay_auth_failed","message":"SMTP authentication failed"}"#,
                "relay_auth_failed: SMTP authentication failed",
            ),
            (
                404,
                r#"{"code":404,"error":"Workspace not found"}"#,
                "Workspace not found",
            ),
            (502, "Bad Gateway", "HTTP error: 502 Bad Gateway"),
        ];
        for (status, body, expected) in cases {
            let mut server = mockito::Server::new();
            let _mock = server
                .mock("DELETE", "/v1/workspaces/9")
                .with_status(status)
                .with_body(body)
                .create();
            let client = LanefulOrgClient::with_base_url(server.url(), "test-token").unwrap();
            match client.delete_workspace(9) {
                Err(LanefulError::ApiError {
                    status: got,
                    message,
                }) => {
                    assert_eq!(got, status as u16);
                    assert_eq!(message, expected);
                }
                other => panic!("unexpected result: {other:?}"),
            }
        }
    }

    #[test]
    fn list_domains_sends_filter_query() {
        let mut server = mockito::Server::new();
        let mock = server
            .mock("GET", "/v1/workspaces/42/domains")
            .match_query(Matcher::AllOf(vec![
                Matcher::UrlEncoded("limit".into(), "25".into()),
                Matcher::UrlEncoded("filter[domain]".into(), "example.com".into()),
            ]))
            .with_status(200)
            .with_body(r#"{"domains":[{"domain":"example.com","verified":true}],"pagination":{"next_cursor":"next"}}"#)
            .create();

        let client = LanefulOrgClient::with_base_url(server.url(), "test-token").unwrap();
        let result = client
            .list_domains(
                42,
                Some(&ListDomainsParams {
                    limit: Some(25),
                    filter_domain: Some("example.com".into()),
                    ..Default::default()
                }),
            )
            .unwrap();
        mock.assert();
        assert_eq!(result.domains[0].domain, "example.com");
        assert_eq!(result.next_cursor.as_deref(), Some("next"));
    }

    #[test]
    fn domain_mutations_hit_encoded_path() {
        let mut server = mockito::Server::new();
        let get = server
            .mock("GET", "/v1/workspaces/42/domains/example.com")
            .with_status(200)
            .with_body(r#"{"domain":{"domain":"example.com","verified":true}}"#)
            .create();
        let patch = server
            .mock("PATCH", "/v1/workspaces/42/domains/example.com")
            .match_body(r#"{"email_track_id":""}"#)
            .with_status(200)
            .with_body(r#"{"domain":"example.com","verified":true}"#)
            .create();
        let verify = server
            .mock("POST", "/v1/workspaces/42/domains/example.com/verify")
            .with_status(200)
            .with_body(r#"{"domain":"example.com","verified":true}"#)
            .create();
        let delete = server
            .mock("DELETE", "/v1/workspaces/42/domains/example.com")
            .with_status(200)
            .with_body(r#"{"message":"deleted"}"#)
            .create();

        let client = LanefulOrgClient::with_base_url(server.url(), "test-token").unwrap();
        let domain = client.get_domain(42, "example.com").unwrap();
        assert_eq!(domain.domain, "example.com");
        client
            .update_domain(42, "example.com", &UpdateDomainRequest::clear())
            .unwrap();
        client.verify_domain(42, "example.com").unwrap();
        let deleted = client.delete_domain(42, "example.com").unwrap();
        assert_eq!(deleted.message, "deleted");

        get.assert();
        patch.assert();
        verify.assert();
        delete.assert();
    }

    #[test]
    fn analytics_repeats_workspace_ids() {
        let mut server = mockito::Server::new();
        let mock = server
            .mock("GET", "/v1/analytics/radar/domain-spam-ratio")
            .match_query(Matcher::Regex("workspace_ids=1&workspace_ids=2".into()))
            .with_status(200)
            .with_body(r#"{"radar":[]}"#)
            .create();

        let client = LanefulOrgClient::with_base_url(server.url(), "test-token").unwrap();
        client
            .list_domain_spam_ratio_radar(Some(&ListDomainSpamRatioRadarParams {
                workspace_ids: vec![1, 2],
                ..Default::default()
            }))
            .unwrap();
        mock.assert();
    }

    #[test]
    fn defaults_to_the_organization_host() {
        assert_eq!(DEFAULT_ORG_BASE_URL, "https://api.laneful.net");
        assert!(LanefulOrgClient::new("token").is_ok());
        assert!(LanefulOrgClient::new("").is_err());
    }
}
