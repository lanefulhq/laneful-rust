//! Webhook signature verification and event types.

use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

/// Email send request accepted.
pub const WEBHOOK_EVENT_REQUEST: &str = "request";
/// Email successfully delivered.
pub const WEBHOOK_EVENT_DELIVERY: &str = "delivery";
/// Email opened.
pub const WEBHOOK_EVENT_OPEN: &str = "open";
/// Link clicked.
pub const WEBHOOK_EVENT_CLICK: &str = "click";
/// Email dropped.
pub const WEBHOOK_EVENT_DROP: &str = "drop";
/// Spam complaint.
pub const WEBHOOK_EVENT_SPAM_COMPLAINT: &str = "spam_complaint";
/// Recipient unsubscribed.
pub const WEBHOOK_EVENT_UNSUBSCRIBE: &str = "unsubscribe";
/// Email bounced.
pub const WEBHOOK_EVENT_BOUNCE: &str = "bounce";

/// Drop reason: the address is on a suppression list.
pub const DROP_REASON_SUPPRESSED: &str = "suppressed";
/// Drop reason: the X-Laneful-API header was invalid.
pub const DROP_REASON_INVALID_X_LANEFUL_API_HEADER: &str = "invalid X-Laneful-API header";
/// Drop reason: the email would loop back through SMTP.
pub const DROP_REASON_SMTP_LOOP: &str = "SMTP loop";
/// Drop reason: unknown. Other reasons may be added later, so handle unknown values.
pub const DROP_REASON_UNKNOWN: &str = "unknown";

/// Known webhook event types, including `request`.
pub const WEBHOOK_EVENT_TYPES: &[&str] = &[
    WEBHOOK_EVENT_REQUEST,
    WEBHOOK_EVENT_DELIVERY,
    WEBHOOK_EVENT_OPEN,
    WEBHOOK_EVENT_CLICK,
    WEBHOOK_EVENT_DROP,
    WEBHOOK_EVENT_SPAM_COMPLAINT,
    WEBHOOK_EVENT_UNSUBSCRIBE,
    WEBHOOK_EVENT_BOUNCE,
];

/// Returns true if `event` is a documented Laneful webhook event type.
pub fn is_valid_webhook_event(event: &str) -> bool {
    WEBHOOK_EVENT_TYPES.contains(&event)
}

/// Verifies the signature of a webhook payload.
///
/// # Arguments
///
/// * `secret` - The webhook secret key
/// * `payload` - The raw webhook payload body as bytes
/// * `signature` - The `x-webhook-signature` header value, as bare hex or `sha256=<hex>`
///
/// # Returns
///
/// `true` if the signature is valid, `false` otherwise, including when `secret` or
/// `signature` is empty.
///
/// # Example
///
/// ```
/// use laneful_rs::verify_webhook_signature;
///
/// let secret = "my-webhook-secret";
/// let payload = br#"{"event":"delivery"}"#;
/// let signature = "expected-signature-hex";
///
/// if verify_webhook_signature(secret, payload, signature) {
///     println!("Webhook signature is valid!");
/// }
/// ```
pub fn verify_webhook_signature(secret: &str, payload: &[u8], signature: &str) -> bool {
    if secret.is_empty() || signature.is_empty() {
        return false;
    }
    // Accept the header as bare hex or "sha256=<hex>".
    let signature = signature.strip_prefix("sha256=").unwrap_or(signature);
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC can take key of any size");
    mac.update(payload);
    let expected = hex::encode(mac.finalize().into_bytes());

    // Constant-time comparison to prevent timing attacks
    expected.as_bytes().ct_eq(signature.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_event_is_valid() {
        assert!(is_valid_webhook_event("request"));
        assert!(WEBHOOK_EVENT_TYPES.contains(&WEBHOOK_EVENT_REQUEST));
        assert!(!is_valid_webhook_event("not-a-real-event"));
    }

    #[test]
    fn verifies_bare_hex_and_sha256_prefixed_signatures() {
        let secret = "test-secret";
        let payload = br#"{ "event": "delivery", "message_id": "H-1-abc" }"#;
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(payload);
        let valid = hex::encode(mac.finalize().into_bytes());

        assert!(verify_webhook_signature(secret, payload, &valid));
        assert!(verify_webhook_signature(
            secret,
            payload,
            &format!("sha256={valid}")
        ));
        assert!(!verify_webhook_signature(
            secret,
            payload,
            "sha256=deadbeef"
        ));
        assert!(!verify_webhook_signature(secret, b"other", &valid));
        assert!(!verify_webhook_signature(secret, payload, ""));
    }

    #[test]
    fn rejects_signatures_when_the_secret_is_empty() {
        let payload = br#"{ "event": "delivery", "message_id": "H-1-abc" }"#;
        // Anyone can compute the HMAC with an empty key, so it must not verify.
        let mut mac = HmacSha256::new_from_slice(b"").unwrap();
        mac.update(payload);
        let forged = hex::encode(mac.finalize().into_bytes());

        assert!(!verify_webhook_signature("", payload, &forged));
    }
}
