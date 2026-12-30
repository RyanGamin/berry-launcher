//! Remote API clients. Modrinth and CurseForge.

pub mod curseforge;
pub mod modrinth;

pub(crate) fn check_rate_limit(response: &reqwest::Response) -> crate::error::Result<()> {
    if response.status() != reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Ok(());
    }
    let delay = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            value.parse::<u64>().ok().or_else(|| {
                httpdate::parse_http_date(value)
                    .ok()?
                    .duration_since(std::time::SystemTime::now())
                    .ok()
                    .map(|delay| delay.as_secs() + 1)
            })
        })
        .or_else(|| {
            response
                .headers()
                .get("x-ratelimit-reset")?
                .to_str()
                .ok()?
                .parse()
                .ok()
        });
    let instruction = delay.map_or_else(
        || "Wait before retrying.".into(),
        |seconds| format!("Wait at least {seconds} seconds before retrying."),
    );
    Err(crate::error::AetherError::msg(format!(
        "The provider is rate limiting requests. {instruction}"
    )))
}
