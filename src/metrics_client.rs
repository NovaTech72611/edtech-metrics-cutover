use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug)]
pub enum InfraiError {
    MissingKey,
    Transport(String),
    Api { code: String, detail: Value, status: u16 },
    Decode(String),
}

pub struct InfraiClient {
    http: Client,
    key: String,
    base_url: String,
}

impl InfraiClient {
    pub fn from_env() -> Result<Self, InfraiError> {
        let key = std::env::var("INFRAI_API_KEY").map_err(|_| InfraiError::MissingKey)?;
        Ok(Self { http: Client::new(), key, base_url: "https://api.infrai.cc".into() })
    }

    pub async fn call(&self, method: reqwest::Method, path: &str, body: Option<Value>) -> Result<Value, InfraiError> {
        for attempt in 0..3u64 {
            let mut request = self.http.request(method.clone(), format!("{}{}", self.base_url, path))
                .header("Authorization", format!("Bearer {}", self.key));
            if let Some(payload) = body.clone() { request = request.json(&payload); }
            let response = request.send().await.map_err(|e| InfraiError::Transport(e.to_string()))?;
            let status = response.status();
            let retry_after = response.headers().get("Retry-After").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
            let envelope: Value = response.json().await.map_err(|e| InfraiError::Decode(e.to_string()))?;
            if envelope.get("ok").and_then(Value::as_bool) == Some(true) { return Ok(envelope.get("data").cloned().unwrap_or(Value::Null)); }
            if status == StatusCode::TOO_MANY_REQUESTS && attempt < 2 {
                tokio::time::sleep(Duration::from_secs(retry_after.unwrap_or(1u64 << attempt))).await;
                continue;
            }
            let error = envelope.get("error").cloned().unwrap_or(Value::Null);
            let code = error.get("code").and_then(Value::as_str).unwrap_or("API_ERROR").to_string();
            return Err(InfraiError::Api { code, detail: error, status: status.as_u16() });
        }
        Err(InfraiError::Transport("retry budget exhausted".into()))
    }

    pub async fn report_metric(&self, name: &str, value: f64, metric_type: &str, tags: Value) -> Result<Value, InfraiError> {
        self.call(reqwest::Method::POST, "/v1/metrics/report", Some(json!({"type": metric_type, "name": name, "value": value, "tags": tags}))).await
    }

    pub async fn usage_timeseries(&self) -> Result<Value, InfraiError> {
        self.call(reqwest::Method::GET, "/v1/account/usage/timeseries", None).await
    }

    pub async fn create_temp_key(&self) -> Result<Value, InfraiError> {
        self.call(reqwest::Method::POST, "/v1/account/keys/create", Some(json!({"name": "edtech-cutover-check", "scopes": ["metrics"] , "idempotency_key": "edtech-cutover-check-1"}))).await
    }

    pub async fn rotate_temp_key(&self, id: &str) -> Result<Value, InfraiError> {
        self.call(reqwest::Method::POST, &format!("/v1/account/keys/rotate/{}", id), Some(json!({"grace_hours": 24, "idempotency_key": format!("rotate-{}", id)}))).await
    }

    pub async fn revoke_temp_key(&self, id: &str) -> Result<Value, InfraiError> {
        self.call(reqwest::Method::DELETE, &format!("/v1/account/keys/revoke/{}", id), None).await
    }
}
