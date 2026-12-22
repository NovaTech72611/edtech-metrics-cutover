mod metrics_client;

use metrics_client::{InfraiClient, InfraiError};
use serde_json::json;

#[derive(Debug, PartialEq)]
struct CohortDecision { late_learners: u64, report: &'static str }

fn decide_report(deadlines: &[u64], now_day: u64) -> CohortDecision {
    let late_learners = deadlines.iter().filter(|deadline| **deadline < now_day).count() as u64;
    CohortDecision { late_learners, report: if late_learners > 0 { "intervene" } else { "on_track" } }
}

async fn run() -> Result<(), InfraiError> {
    let client = InfraiClient::from_env()?;
    let cohort = decide_report(&[10, 12, 15, 18], 14);
    client.report_metric("edtech.learners.late", cohort.late_learners as f64, "gauge", json!({"course": "rust-101", "report": cohort.report})).await?;
    client.report_metric("edtech.course.delivery", 1.0, "counter", json!({"course": "rust-101", "state": cohort.report})).await?;
    let usage = client.usage_timeseries().await?;
    println!("report={} late_learners={} usage={}", cohort.report, cohort.late_learners, usage);

    let temporary = client.create_temp_key().await?;
    let temp_id = temporary.get("key_id").and_then(|v| v.as_str()).ok_or_else(|| InfraiError::Decode("temporary key response has no key_id".into()))?;
    println!("temporary key created; store the plaintext key now because it is shown once");
    let rotation = client.rotate_temp_key(temp_id).await;
    let rotated_id = rotation.as_ref().ok()
        .and_then(|response| response.get("key_id"))
        .and_then(|value| value.as_str())
        .unwrap_or(temp_id);
    let revocation = client.revoke_temp_key(rotated_id).await;
    rotation?;
    revocation?;
    Ok(())
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await { eprintln!("request rejected: {:?}", error); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_deadline_changes_educator_report() {
        assert_eq!(decide_report(&[10, 12, 15], 14), CohortDecision { late_learners: 2, report: "intervene" });
        assert_eq!(decide_report(&[15, 16], 14), CohortDecision { late_learners: 0, report: "on_track" });
    }
}
