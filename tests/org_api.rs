use laneful_rs::*;
use mockito::{Matcher, Server, ServerGuard};

fn client(server: &ServerGuard) -> LanefulOrgClient {
    LanefulOrgClient::with_base_url(server.url(), "token").unwrap()
}

fn json(value: serde_json::Value) -> String {
    value.to_string()
}

#[test]
fn workspaces() {
    let mut server = Server::new();
    let list = server
        .mock("GET", "/v1/workspaces")
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("cursor".into(), "c".into()),
            Matcher::UrlEncoded("limit".into(), "10".into()),
            Matcher::UrlEncoded("filter[name]".into(), "Main".into()),
        ]))
        .with_body(json(serde_json::json!({"workspaces": [{"workspace_id": 3, "name": "Main"}], "next_cursor": ""})))
        .create();
    let update = server
        .mock("PUT", "/v1/workspaces")
        .match_body(Matcher::Json(
            serde_json::json!({"workspace_id": 3, "name": "R"}),
        ))
        .with_body(r#"{"message":"ok"}"#)
        .create();
    let client = client(&server);
    let result = client
        .list_workspaces(Some(&ListWorkspacesParams {
            cursor: Some("c".into()),
            limit: Some(10),
            name: Some("Main".into()),
        }))
        .unwrap();
    assert_eq!(result.workspaces[0].workspace_id, 3);
    assert_eq!(result.next_cursor, None);
    assert_eq!(client.update_workspace(3, "R").unwrap().message, "ok");
    list.assert();
    update.assert();
}

#[test]
fn lanes_and_tracks() {
    let mut server = Server::new();
    let ip = server
        .mock("POST", "/v1/lanes")
        .match_body(Matcher::Json(
            serde_json::json!({"title": "IP", "ip_lane": {}}),
        ))
        .with_body(r#"{"lane_id":"l1"}"#)
        .create();
    let relay = server
        .mock("POST", "/v1/lanes")
        .match_body(Matcher::Json(serde_json::json!({"title": "R", "relay_lane": {
            "hostname": "smtp.example.com", "username": "u", "port": 587, "use_tls": true, "password": "p"}})))
        .with_body(r#"{"lane_id":"l2"}"#)
        .create();
    let track = server
        .mock("PATCH", "/v1/tracks/t1")
        .match_body(Matcher::Json(
            serde_json::json!({"add_lane_ids": ["l2"], "tags": []}),
        ))
        .with_body(r#"{"track":{"track_id":"t1","type":"email","hourly_limit":500}}"#)
        .create();
    let lane = server
        .mock("GET", "/v1/lanes/l1")
        .with_body(r#"{"lane_id":"l1","ip_lane":{"ip":"192.0.2.1"}}"#)
        .create();
    let client = client(&server);
    assert_eq!(
        client
            .create_lane(&CreateLaneRequest::Ip { title: "IP".into() })
            .unwrap(),
        "l1"
    );
    let relay_lane = RelayLane {
        hostname: "smtp.example.com".into(),
        username: "u".into(),
        port: 587,
        use_tls: true,
        password: Some("p".into()),
    };
    assert_eq!(
        client
            .create_lane(&CreateLaneRequest::Relay {
                title: "R".into(),
                relay: relay_lane
            })
            .unwrap(),
        "l2"
    );
    let updated = client
        .update_track(
            "t1",
            &UpdateTrackRequest {
                add_lane_ids: Some(vec!["l2".into()]),
                tags: Some(vec![]),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(updated.hourly_limit, 500);
    assert_eq!(updated.r#type, "email");
    let got = client.get_lane("l1").unwrap();
    assert_eq!(got.ip_lane.unwrap().ip, "192.0.2.1");
    assert!(got.relay_lane.is_none());
    ip.assert();
    relay.assert();
    track.assert();
    lane.assert();
}

#[test]
fn usage_and_stats() {
    let mut server = Server::new();
    let usage = server
        .mock("GET", "/v1/usage/emails?workspace_ids=1&workspace_ids=2&granularity=month")
        .with_body(r#"{"granularity":"month","total":{"sent":42},"usage":[{"start_date":"2026-11-01","sent":42}]}"#)
        .create();
    let stats = server
        .mock("GET", "/v1/stats/emails")
        .with_body(r#"{"total":{"sent":5,"delivered":4},"stats":[{"clicks":1}]}"#)
        .create();
    let client = client(&server);
    let result = client
        .get_email_usage(Some(&TimeSeriesParams {
            workspace_ids: vec![1, 2],
            granularity: Some("month".into()),
            ..Default::default()
        }))
        .unwrap();
    assert_eq!(result.total.sent, 42);
    assert_eq!(result.usage[0].sent, 42);
    let result = client.get_email_stats(None).unwrap();
    assert_eq!(result.total.delivered, 4);
    assert_eq!(result.total.start_date, None);
    assert_eq!(result.stats[0].clicks, 1);
    usage.assert();
    stats.assert();
}

#[test]
fn webhooks_suppressions_and_keys() {
    let mut server = Server::new();
    let hook = serde_json::json!({"webhook_id": 9, "webhook_url": "https://example.com/h", "event_types": ["bounce"],
        "batch_mode": true, "transformation_type": "sendgrid"});
    let create = server
        .mock("POST", "/v1/workspaces/1/webhooks")
        .match_body(Matcher::Json(
            serde_json::json!({"webhook_url": "https://example.com/h", "event_types": ["bounce"],
            "batch_mode": true, "transformation_type": "sendgrid"}),
        ))
        .with_body(json(
            serde_json::json!({"webhook": hook, "signing_secret": "s"}),
        ))
        .create();
    let list = server
        .mock("GET", "/v1/workspaces/1/webhooks")
        .with_body(json(serde_json::json!({"webhooks": [hook]})))
        .create();
    let secret = server
        .mock("GET", "/v1/workspaces/1/webhooks/9/secret")
        .with_body(r#"{"signing_secret":"abc"}"#)
        .create();
    let bounces = server
        .mock("DELETE", "/v1/workspaces/1/bounces")
        .match_body(Matcher::Json(
            serde_json::json!({"emails": ["a@example.com"]}),
        ))
        .with_body(r#"{"message":"ok"}"#)
        .create();
    let unsubs = server
        .mock("GET", "/v1/workspaces/1/unsubscribes?unsubscribe_group_id=7")
        .with_body(r#"{"unsubscribes":[{"email":"b@example.com","unsubscribe_groups":[{"unsubscribe_group_id":7,"name":"N"}]}],"next_cursor":"x"}"#)
        .create();
    let key = server
        .mock("POST", "/v1/workspaces/1/api_keys")
        .match_body(Matcher::Json(
            serde_json::json!({"name": "Main", "track_id": "t1", "allowed_ips": []}),
        ))
        .with_status(201)
        .with_body(r#"{"api_key":{"api_key_id":"k1","key":"secret"}}"#)
        .create();
    let client = client(&server);
    let created = client
        .create_webhook(
            1,
            &WebhookConfigRequest {
                webhook_url: "https://example.com/h".into(),
                event_types: vec!["bounce".into()],
                batch_mode: Some(true),
                transformation_type: Some(TRANSFORMATION_SENDGRID.into()),
            },
        )
        .unwrap();
    assert_eq!(created.signing_secret, "s");
    assert_eq!(created.webhook.webhook_id, 9);
    assert!(client.list_webhooks(1).unwrap()[0].batch_mode);
    assert_eq!(client.get_webhook_secret(1, 9).unwrap(), "abc");
    client
        .delete_bounces(1, &["a@example.com".to_string()])
        .unwrap();
    let result = client
        .list_unsubscribes(
            1,
            Some(&ListUnsubscribesParams {
                unsubscribe_group_id: Some(7),
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(
        result.unsubscribes[0].unsubscribe_groups[0].unsubscribe_group_id,
        7
    );
    assert_eq!(result.next_cursor.as_deref(), Some("x"));
    let api_key = client
        .create_api_key(
            1,
            &ApiKeyRequest {
                name: Some("Main".into()),
                track_id: Some("t1".into()),
                allowed_ips: Some(vec![]),
            },
        )
        .unwrap();
    assert_eq!(api_key.key.as_deref(), Some("secret"));
    for mock in [create, list, secret, bounces, unsubs, key] {
        mock.assert();
    }
}

#[test]
fn analytics() {
    let mut server = Server::new();
    let fleet = server
        .mock("GET", "/v1/analytics/radar/domain-fleet?days=7")
        .with_body(r#"{"domains":[{"domain":"example.com","workspace_id":null,"health":"watch","reasons":[{"source":"event_spam","band":"watch"}]}]}"#)
        .create();
    let depth = server
        .mock("GET", "/v1/analytics/queue-depth?track_id=t1")
        .with_body(
            r#"{"enabled":true,"complete":false,"tracks":{"t1":{"total":12,"isp":{"gmail":10}}}}"#,
        )
        .create();
    let reports = server
        .mock(
            "GET",
            "/v1/analytics/google-postmaster/compliance-reports?latest_only=true",
        )
        .with_body(r#"{"compliance_reports":[{"status":"COMPLIANT"}]}"#)
        .create();
    let client = client(&server);
    let entry = &client
        .list_domain_fleet_radar(Some(&ListDomainFleetRadarParams {
            days: Some(7),
            ..Default::default()
        }))
        .unwrap()
        .domains[0];
    assert_eq!(entry.workspace_id, None);
    assert_eq!(entry.reasons[0].metric, None);
    assert_eq!(
        client.get_queue_depth(Some("t1")).unwrap().tracks["t1"].isp["gmail"],
        10
    );
    let result = client
        .list_google_postmaster_compliance_reports(Some(&GooglePostmasterParams {
            latest_only: Some(true),
            ..Default::default()
        }))
        .unwrap();
    assert_eq!(result.compliance_reports[0].status, "COMPLIANT");
    fleet.assert();
    depth.assert();
    reports.assert();
}

#[test]
fn verify_domain_dns_records_and_errors() {
    let mut server = Server::new();
    let ok = server
        .mock("POST", "/v1/workspaces/1/domains/example.com/verify")
        .with_body(r#"{"domain":"example.com","dns_records":[{"purpose":"dmarc","type":"TXT","status":"missing","reports_to_laneful":false}]}"#)
        .create();
    let client = client(&server);
    let domain = client.verify_domain(1, "example.com").unwrap();
    assert_eq!(domain.dns_records[0].status.as_deref(), Some("missing"));
    assert_eq!(domain.dns_records[0].reports_to_laneful, Some(false));
    ok.assert();

    let mut server = Server::new();
    server
        .mock("POST", "/v1/workspaces/1/domains/example.com/verify")
        .with_status(503)
        .with_body(r#"{"error":"DNS lookups unavailable"}"#)
        .create();
    let err = self::client(&server)
        .verify_domain(1, "example.com")
        .unwrap_err();
    match err {
        LanefulError::ApiError { status, message } => {
            assert_eq!(status, 503);
            assert_eq!(message, "DNS lookups unavailable");
        }
        other => panic!("unexpected error {other:?}"),
    }
}

#[test]
fn skip_suppressions_and_drop_reasons() {
    let settings = MailSettings {
        skip_suppressions: Some(true),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_value(settings).unwrap(),
        serde_json::json!({"skip_suppressions": true})
    );
    assert_eq!(DROP_REASON_SUPPRESSED, "suppressed");
}

#[cfg(feature = "async")]
#[tokio::test]
async fn async_methods_share_the_call() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("GET", "/v1/workspaces/1/api_keys")
        .with_body(r#"{"api_keys":[{"api_key_id":"k1"}]}"#)
        .create_async()
        .await;
    let client = LanefulOrgClient::with_base_url(server.url(), "token").unwrap();
    let keys = client.list_api_keys_async(1).await.unwrap();
    assert_eq!(keys[0].api_key_id, "k1");
    assert!(keys[0].key.is_none());
    mock.assert_async().await;
}
