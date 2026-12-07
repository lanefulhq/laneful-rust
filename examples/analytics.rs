use laneful_rs::{
    LanefulError, LanefulOrgClient, ListDomainSpamRatioRadarParams,
    ListGooglePostmasterSpamReportsParams, ListSndsReportsParams, Result,
};

fn env_var(name: &str) -> Result<String> {
    std::env::var(name)
        .map_err(|_| LanefulError::ConfigError(format!("{name} is required (set it in your env)")))
}

fn main() -> Result<()> {
    let endpoint = std::env::var("LANEFUL_ORG_BASE_URL")
        .unwrap_or_else(|_| laneful_rs::DEFAULT_ORG_BASE_URL.into());
    let api_key = env_var("LANEFUL_ORG_API_KEY")?;

    let org = LanefulOrgClient::with_base_url(endpoint, api_key)?;
    let radar = org.list_domain_spam_ratio_radar(Some(&ListDomainSpamRatioRadarParams {
        start_date: Some("2026-09-01".into()),
        end_date: Some("2026-09-08".into()),
        ..Default::default()
    }))?;
    for entry in radar.radar {
        println!(
            "{} {} @{}: {}%",
            entry.date, entry.domain, entry.esp, entry.spam_ratio
        );
    }

    let postmaster =
        org.list_google_postmaster_spam_reports(Some(&ListGooglePostmasterSpamReportsParams {
            domain: Some("example.com".into()),
            ..Default::default()
        }))?;
    for report in postmaster.spam_reports {
        println!("{} {}: {}%", report.date, report.domain, report.spam_ratio);
    }

    let snds = org.list_snds_reports(Some(&ListSndsReportsParams::default()))?;
    for report in snds.snds_reports {
        println!(
            "{} {}: filter={} complaint={}%",
            report.date, report.ip, report.filter_result, report.complaint_rate
        );
    }
    Ok(())
}
