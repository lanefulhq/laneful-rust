use laneful_rs::{LanefulError, LanefulOrgClient, ListUnsubscribeGroupsParams, Result};

fn env_var(name: &str) -> Result<String> {
    std::env::var(name)
        .map_err(|_| LanefulError::ConfigError(format!("{name} is required (set it in your env)")))
}

fn main() -> Result<()> {
    let endpoint = std::env::var("LANEFUL_ORG_BASE_URL")
        .unwrap_or_else(|_| laneful_rs::DEFAULT_ORG_BASE_URL.into());
    let api_key = env_var("LANEFUL_ORG_API_KEY")?;
    let workspace_id = env_var("LANEFUL_WORKSPACE_ID")?
        .parse::<u64>()
        .map_err(|_| LanefulError::ConfigError("LANEFUL_WORKSPACE_ID must be a number".into()))?;

    let org = LanefulOrgClient::with_base_url(endpoint, api_key)?;
    let created = org.create_unsubscribe_group(workspace_id, "Newsletters")?;
    println!(
        "Created group {}: {}",
        created.unsubscribe_group_id, created.name
    );

    let updated = org.update_unsubscribe_group(
        workspace_id,
        created.unsubscribe_group_id,
        "Weekly Newsletters",
    )?;
    println!("Updated name: {}", updated.name);

    let listing = org.list_unsubscribe_groups(
        workspace_id,
        Some(&ListUnsubscribeGroupsParams {
            limit: Some(50),
            ..Default::default()
        }),
    )?;
    for group in listing.unsubscribe_groups {
        println!("- {} {}", group.unsubscribe_group_id, group.name);
    }
    Ok(())
}
