//! Laneful API client.

use crate::error::{LanefulError, Result};
use crate::models::{Email, MailSettings, SendEmailRequest, SendEmailResponse};
use crate::org_api::Call;
use reqwest::Method;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, USER_AGENT};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::sync::OnceLock;
use std::time::Duration;

const USER_AGENT_VALUE: &str = concat!("laneful-rust/", env!("CARGO_PKG_VERSION"));

/// Request timeout for both the blocking and the async HTTP client.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Maximum length of an idempotency key, in bytes, accepted by the send API.
const MAX_IDEMPOTENCY_KEY_BYTES: usize = 36;

/// Reads the message of an error body. Most errors are `{"error": "..."}`; request-validation
/// errors and unknown routes on the organization API are `{"message": "..."}`; a failed lane
/// creation has both, an error code and a message.
fn api_error_message(body: &serde_json::Value) -> Option<String> {
    let text = |key: &str| {
        body.get(key)
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty())
    };
    match (text("error"), text("message")) {
        (Some(error), Some(message)) if error != message => Some(format!("{error}: {message}")),
        (Some(error), _) => Some(error.to_string()),
        (None, message) => message.map(str::to_string),
    }
}

/// HTTP handling shared by [`LanefulClient`] and [`crate::LanefulOrgClient`].
#[derive(Debug, Clone)]
pub(crate) struct HttpCore {
    /// Base URL for API calls.
    base_url: String,
    /// API key for authentication.
    api_key: String,
    /// Default headers shared by both HTTP clients.
    headers: HeaderMap,
    /// Blocking HTTP client, built on first use. Building it inside an async runtime panics,
    /// so async-only callers must never construct it.
    blocking_client: OnceLock<reqwest::blocking::Client>,
    /// Async HTTP client (available when async feature is enabled).
    #[cfg(feature = "async")]
    async_client: reqwest::Client,
}

/// Client for sending email through the Laneful send API.
///
/// Create it with your account's sending host (`https://your-endpoint.send.laneful.net`)
/// and a `send_only` or `full_access` API key. Workspaces, domains, lanes and the other
/// organization resources are on [`crate::LanefulOrgClient`].
#[derive(Debug, Clone)]
pub struct LanefulClient {
    core: HttpCore,
}

/// Checks the idempotency key against the send API's 1 to 36 byte limit.
fn validate_mail_settings(mail_settings: Option<&MailSettings>) -> Result<()> {
    let invalid = mail_settings
        .and_then(|settings| settings.idempotency_key.as_deref())
        .is_some_and(|key| key.is_empty() || key.len() > MAX_IDEMPOTENCY_KEY_BYTES);
    if invalid {
        return Err(LanefulError::ValidationError(
            "idempotency_key must contain between 1 and 36 bytes".into(),
        ));
    }
    Ok(())
}

fn default_headers(api_key: &str) -> Result<HeaderMap> {
    let mut headers = HeaderMap::new();
    headers.insert(
        AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {api_key}"))
            .map_err(|err| LanefulError::ConfigError(err.to_string()))?,
    );
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    headers.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_VALUE));
    Ok(headers)
}

pub(crate) fn encode_path(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}
impl HttpCore {
    pub(crate) fn new(base_url: impl Into<String>, api_key: impl Into<String>) -> Result<Self> {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        let api_key = api_key.into();

        if base_url.is_empty() {
            return Err(LanefulError::ConfigError("base_url cannot be empty".into()));
        }

        if api_key.is_empty() {
            return Err(LanefulError::ConfigError("api_key cannot be empty".into()));
        }

        let headers = default_headers(&api_key)?;

        #[cfg(feature = "async")]
        let async_client = reqwest::Client::builder()
            .default_headers(headers.clone())
            .timeout(DEFAULT_TIMEOUT)
            .build()?;

        Ok(Self {
            base_url,
            api_key,
            headers,
            blocking_client: OnceLock::new(),
            #[cfg(feature = "async")]
            async_client,
        })
    }

    /// Returns the blocking HTTP client, building it on first use.
    fn blocking_client(&self) -> Result<&reqwest::blocking::Client> {
        if let Some(client) = self.blocking_client.get() {
            return Ok(client);
        }
        let client = reqwest::blocking::Client::builder()
            .default_headers(self.headers.clone())
            .timeout(DEFAULT_TIMEOUT)
            .build()?;
        Ok(self.blocking_client.get_or_init(|| client))
    }

    fn v1_url(&self, path: &str) -> String {
        format!("{}/v1/{}", self.base_url, path.trim_start_matches('/'))
    }

    pub(crate) fn request_sync<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
        query: &[(String, String)],
    ) -> Result<T> {
        let mut request = self
            .blocking_client()?
            .request(method, self.v1_url(path))
            .header("Authorization", format!("Bearer {}", self.api_key));

        if !query.is_empty() {
            request = request.query(query);
        }
        if let Some(body) = body {
            request = request.json(body);
        }

        Self::handle_response_sync(request.send()?)
    }

    fn handle_response_sync<T: DeserializeOwned>(
        response: reqwest::blocking::Response,
    ) -> Result<T> {
        let status = response.status();
        let text = response.text()?;
        Self::parse_response(status, text)
    }

    fn parse_response<T: DeserializeOwned>(status: reqwest::StatusCode, text: String) -> Result<T> {
        if status.is_success() {
            if text.trim().is_empty() {
                return serde_json::from_str("{}").map_err(Into::into);
            }
            return serde_json::from_str(&text).map_err(Into::into);
        }

        let body = serde_json::from_str::<serde_json::Value>(&text).ok();
        Err(LanefulError::ApiError {
            status: status.as_u16(),
            message: body
                .as_ref()
                .and_then(api_error_message)
                .unwrap_or_else(|| format!("HTTP error: {status}")),
        })
    }

    pub(crate) fn run_sync<T>(&self, call: Call<T>) -> Result<T> {
        let value: serde_json::Value =
            self.request_sync(call.method, &call.path, call.body.as_ref(), &call.query)?;
        (call.parse)(value)
    }

    #[cfg(feature = "async")]
    pub(crate) async fn run_async<T>(&self, call: Call<T>) -> Result<T> {
        let value: serde_json::Value = self
            .request_async(call.method, &call.path, call.body.as_ref(), &call.query)
            .await?;
        (call.parse)(value)
    }

    #[cfg(feature = "async")]
    pub(crate) async fn request_async<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
        query: &[(String, String)],
    ) -> Result<T> {
        let mut request = self
            .async_client
            .request(method, self.v1_url(path))
            .header("Authorization", format!("Bearer {}", self.api_key));

        if !query.is_empty() {
            request = request.query(query);
        }
        if let Some(body) = body {
            request = request.json(body);
        }

        let response = request.send().await?;
        let status = response.status();
        let text = response.text().await?;
        Self::parse_response(status, text)
    }
}

impl LanefulClient {
    /// Create a new Laneful client using a fully qualified base URL.
    ///
    /// The endpoint should be a full base URL like `https://custom-endpoint.send.laneful.net`.
    ///
    /// # Arguments
    ///
    /// * `endpoint` - Full base URL for your organization
    /// * `api_key` - Your API key from account settings
    ///
    /// # Example
    ///
    /// ```no_run
    /// use laneful_rs::LanefulClient;
    ///
    /// let client = LanefulClient::new("https://custom-endpoint.send.laneful.net", "my-api-key").unwrap();
    /// ```
    pub fn new(endpoint: impl Into<String>, api_key: impl Into<String>) -> Result<Self> {
        let endpoint = endpoint.into();

        if endpoint.is_empty() {
            return Err(LanefulError::ConfigError("endpoint cannot be empty".into()));
        }

        if !(endpoint.starts_with("https://") || endpoint.starts_with("http://")) {
            return Err(LanefulError::ConfigError(
                "endpoint must be a fully qualified URL (e.g., https://custom-endpoint.send.laneful.net)"
                    .into(),
            ));
        }

        Self::with_base_url(endpoint, api_key)
    }

    /// Create a new sending client with a custom base URL, without checking its scheme.
    ///
    /// # Arguments
    ///
    /// * `base_url` - The full base URL (e.g., "https://custom-endpoint.send.laneful.net")
    /// * `api_key` - Your API key from account settings
    ///
    /// # Example
    ///
    /// ```no_run
    /// use laneful_rs::LanefulClient;
    ///
    /// let client = LanefulClient::with_base_url(
    ///     "https://custom-endpoint.send.laneful.net",
    ///     "my-api-key"
    /// ).unwrap();
    /// ```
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

    /// Send multiple emails synchronously.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use laneful_rs::{LanefulClient, Email};
    ///
    /// let client = LanefulClient::new("https://custom-endpoint.send.laneful.net", "my-api-key").unwrap();
    /// let email = Email::builder()
    ///     .from("sender@example.com", None)
    ///     .to("recipient@example.com", None)
    ///     .subject("Hello")
    ///     .text_content("Hello, world!")
    ///     .build()
    ///     .unwrap();
    ///
    /// let response = client.send(vec![email]).unwrap();
    /// ```
    pub fn send(&self, emails: Vec<Email>) -> Result<SendEmailResponse> {
        self.send_with_mail_settings(emails, None)
    }

    /// Send multiple emails with optional mail settings.
    pub fn send_with_mail_settings(
        &self,
        emails: Vec<Email>,
        mail_settings: Option<MailSettings>,
    ) -> Result<SendEmailResponse> {
        validate_mail_settings(mail_settings.as_ref())?;
        let request = SendEmailRequest {
            emails,
            mail_settings,
        };
        self.request_sync(Method::POST, "/email/send", Some(&request), &[])
    }

    /// Send a single email synchronously.
    ///
    /// This is a convenience method that wraps [`send`](Self::send).
    pub fn send_one(&self, email: Email) -> Result<SendEmailResponse> {
        self.send(vec![email])
    }

    /// Send a single email with optional mail settings.
    pub fn send_one_with_mail_settings(
        &self,
        email: Email,
        mail_settings: Option<MailSettings>,
    ) -> Result<SendEmailResponse> {
        self.send_with_mail_settings(vec![email], mail_settings)
    }

    /// Send multiple emails asynchronously.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use laneful_rs::{LanefulClient, Email};
    ///
    /// # async fn example() {
    /// let client = LanefulClient::new("https://custom-endpoint.send.laneful.net", "my-api-key").unwrap();
    /// let email = Email::builder()
    ///     .from("sender@example.com", None)
    ///     .to("recipient@example.com", None)
    ///     .subject("Hello")
    ///     .text_content("Hello, world!")
    ///     .build()
    ///     .unwrap();
    ///
    /// let response = client.send_async(vec![email]).await.unwrap();
    /// # }
    /// ```
    #[cfg(feature = "async")]
    pub async fn send_async(&self, emails: Vec<Email>) -> Result<SendEmailResponse> {
        self.send_with_mail_settings_async(emails, None).await
    }

    /// Send multiple emails asynchronously with optional mail settings.
    #[cfg(feature = "async")]
    pub async fn send_with_mail_settings_async(
        &self,
        emails: Vec<Email>,
        mail_settings: Option<MailSettings>,
    ) -> Result<SendEmailResponse> {
        validate_mail_settings(mail_settings.as_ref())?;
        let request = SendEmailRequest {
            emails,
            mail_settings,
        };
        self.request_async(Method::POST, "/email/send", Some(&request), &[])
            .await
    }

    /// Send a single email asynchronously.
    ///
    /// This is a convenience method that wraps [`send_async`](Self::send_async).
    #[cfg(feature = "async")]
    pub async fn send_one_async(&self, email: Email) -> Result<SendEmailResponse> {
        self.send_async(vec![email]).await
    }

    /// Send a single email asynchronously with optional mail settings.
    #[cfg(feature = "async")]
    pub async fn send_one_with_mail_settings_async(
        &self,
        email: Email,
        mail_settings: Option<MailSettings>,
    ) -> Result<SendEmailResponse> {
        self.send_with_mail_settings_async(vec![email], mail_settings)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mockito::Matcher;

    fn sample_email() -> Email {
        Email::builder()
            .from("sender@test.com", Some("Sender"))
            .to("recipient@test.com", Some("Recipient"))
            .subject("Test")
            .text_content("Hello")
            .build()
            .unwrap()
    }

    #[test]
    fn send_includes_mail_settings_and_message_ids() {
        let mut server = mockito::Server::new();
        let mock = server
            .mock("POST", "/v1/email/send")
            .match_header("user-agent", USER_AGENT_VALUE)
            .match_body(Matcher::PartialJsonString(
                r#"{"mail_settings":{"sandbox_mode":true,"return_message_ids":true}}"#.into(),
            ))
            .with_status(200)
            .with_body(r#"{"status":"accepted","message_ids":["msg_123"]}"#)
            .create();

        let client = LanefulClient::new(server.url(), "test-token").unwrap();
        let response = client
            .send_one_with_mail_settings(
                sample_email(),
                Some(MailSettings {
                    sandbox_mode: Some(true),
                    return_message_ids: Some(true),
                    ..Default::default()
                }),
            )
            .unwrap();

        mock.assert();
        assert_eq!(response.status, "accepted");
        assert_eq!(
            response.message_ids.as_deref(),
            Some(&["msg_123".to_string()][..])
        );
        assert_eq!(response.first_message_id(), Some("msg_123"));
    }

    #[test]
    fn rejects_empty_config() {
        assert!(LanefulClient::new("", "token").is_err());
        assert!(LanefulClient::new("https://test.laneful.net", "").is_err());
    }

    #[test]
    fn send_includes_idempotency_key() {
        let mut server = mockito::Server::new();
        let mock = server
            .mock("POST", "/v1/email/send")
            .match_body(Matcher::PartialJsonString(
                r#"{"mail_settings":{"idempotency_key":"order-1234"}}"#.into(),
            ))
            .with_status(200)
            .with_body(r#"{"status":"accepted"}"#)
            .create();

        let client = LanefulClient::new(server.url(), "test-token").unwrap();
        let response = client
            .send_one_with_mail_settings(
                sample_email(),
                Some(MailSettings {
                    idempotency_key: Some("order-1234".into()),
                    ..Default::default()
                }),
            )
            .unwrap();

        mock.assert();
        assert_eq!(response.status, "accepted");
    }

    #[test]
    fn rejects_invalid_idempotency_key_before_sending() {
        let mut server = mockito::Server::new();
        let mock = server.mock("POST", "/v1/email/send").expect(0).create();
        let client = LanefulClient::new(server.url(), "test-token").unwrap();

        for key in [String::new(), "k".repeat(37), "é".repeat(19)] {
            let result = client.send_one_with_mail_settings(
                sample_email(),
                Some(MailSettings {
                    idempotency_key: Some(key),
                    ..Default::default()
                }),
            );
            assert!(matches!(result, Err(LanefulError::ValidationError(_))));
        }
        mock.assert();
    }

    #[cfg(feature = "async")]
    #[tokio::test]
    async fn async_client_can_be_created_used_and_dropped_inside_a_runtime() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("POST", "/v1/email/send")
            .with_status(200)
            .with_body(r#"{"status":"accepted"}"#)
            .create_async()
            .await;

        let client = LanefulClient::new(server.url(), "test-token").unwrap();
        let response = client.send_one_async(sample_email()).await.unwrap();
        drop(client);

        mock.assert_async().await;
        assert_eq!(response.status, "accepted");
    }
}
