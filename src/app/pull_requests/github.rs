//! Bounded direct GitHub API reads and explicitly confirmed readiness changes.
use anyhow::{Context, Result};
use http_body_util::BodyExt;
use serde_json::Value;
use std::time::{Duration, Instant};
const LIMIT: usize = 2 * 1024 * 1024;
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub(crate) struct Api {
    deadline: Instant,
    client: Option<std::sync::Arc<crate::app::github_auth::Client>>,
    runtime: Option<tokio::runtime::Handle>,
    #[cfg(test)]
    graphql_test: Option<Box<dyn Fn(&str) -> Result<Value> + Send + Sync>>,
}
impl Api {
    pub fn new(github: Option<&crate::app::github_auth::GitHub>, deadline: Instant) -> Self {
        Self {
            deadline,
            client: github.and_then(|github| github.client()),
            runtime: github.map(|github| github.runtime()),
            #[cfg(test)]
            graphql_test: None,
        }
    }
    #[cfg(test)]
    pub(super) fn mock_graphql(
        handler: impl Fn(&str) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        Self {
            deadline: Instant::now() + Duration::from_secs(30),
            client: None,
            runtime: None,
            graphql_test: Some(Box::new(handler)),
        }
    }
    pub fn graphql(&self, query: &str) -> Result<Value> {
        let request = || self.request("graphql", Some(&serde_json::json!({"query": query})));
        #[cfg(test)]
        let response = match &self.graphql_test {
            Some(handler) => handler(query)?,
            None => request()?,
        };
        #[cfg(not(test))]
        let response = request()?;
        anyhow::ensure!(
            response["errors"]
                .as_array()
                .is_none_or(|errors| errors.is_empty()),
            "GitHub GraphQL returned errors; cached data is retained"
        );
        response
            .get("data")
            .filter(|data| !data.is_null())
            .cloned()
            .context("GitHub GraphQL response has no data")
    }
    fn get(&self, endpoint: &str) -> Result<Value> {
        self.request(endpoint, None)
    }
    fn request(&self, endpoint: &str, payload: Option<&Value>) -> Result<Value> {
        let client = self
            .client
            .as_ref()
            .context("Connect GitHub in Settings → Integrations")?;
        self.runtime
            .as_ref()
            .context("GitHub runtime unavailable")?
            .block_on(request(client, endpoint, payload, self.deadline))
    }
    pub fn array(&mut self, endpoint: &str, paginate: bool) -> Result<Vec<Value>> {
        let mut items = Vec::new();
        for page in 1..=10 {
            let path = if paginate {
                format!("{endpoint}&page={page}")
            } else {
                endpoint.to_owned()
            };
            let value = self.get(&path)?;
            let array = value.as_array().context("Unexpected GitHub response")?;
            items.extend(array.iter().cloned());
            if !paginate || array.len() < 100 {
                return Ok(items);
            }
        }
        anyhow::bail!(
            "Pull request history exceeds 1,000 records; status is unavailable rather than partial."
        )
    }
}

/// Bounded REST/GraphQL transport shared by verification and background reads.
/// No automatic retries: the monitor owns retry admission and cached snapshots.
pub(crate) async fn request(
    client: &crate::app::github_auth::Client,
    endpoint: &str,
    payload: Option<&Value>,
    deadline: Instant,
) -> Result<Value> {
    anyhow::ensure!(
        !endpoint.starts_with('/') && !endpoint.contains("://") && !endpoint.contains('#'),
        "Invalid GitHub endpoint"
    );
    anyhow::ensure!(
        now() >= client.retry_at.load(std::sync::atomic::Ordering::Relaxed),
        "GitHub rate limit reached; cached data is retained"
    );
    let uri = format!("https://api.github.com/{endpoint}");
    send(client, &uri, payload, deadline).await
}
async fn send(
    client: &crate::app::github_auth::Client,
    uri: &str,
    payload: Option<&Value>,
    deadline: Instant,
) -> Result<Value> {
    let timeout = deadline
        .saturating_duration_since(Instant::now())
        .min(Duration::from_secs(12));
    anyhow::ensure!(!timeout.is_zero(), "GitHub refresh timed out");
    tokio::time::timeout(timeout, async {
        let response = if let Some(payload) = payload {
            client.api._post(uri, Some(payload)).await
        } else {
            client.api._get(uri).await
        }
        .map_err(|_| anyhow::anyhow!("GitHub request failed; check the network"))?;
        let code = response.status().as_u16();
        let headers = response.headers();
        let exhausted = headers
            .get("x-ratelimit-remaining")
            .is_some_and(|h| h == "0");
        let retry = headers
            .get("retry-after")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let rate_limited = code == 429 || (code == 403 && (exhausted || retry.is_some()));
        if exhausted || rate_limited {
            let reset = headers
                .get("x-ratelimit-reset")
                .and_then(|h| h.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok());
            let retry_at = reset
                .unwrap_or(0)
                .max(now().saturating_add(retry.unwrap_or(60)));
            client
                .retry_at
                .fetch_max(retry_at, std::sync::atomic::Ordering::Relaxed);
        }
        if code == 401 {
            client
                .unauthorized
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
        anyhow::ensure!(
            !rate_limited,
            "GitHub rate limit reached; cached data is retained"
        );
        anyhow::ensure!(
            code != 401,
            "GitHub token expired or was revoked. Reconnect in Settings → Integrations"
        );
        anyhow::ensure!(
            (200..300).contains(&code),
            "GitHub request failed (HTTP {code}); check token permissions and repository access"
        );
        let mut bytes = Vec::new();
        let mut body = response.into_body();
        while let Some(frame) = body.frame().await {
            let frame = frame.map_err(|_| anyhow::anyhow!("GitHub response was interrupted"))?;
            if let Some(data) = frame.data_ref() {
                anyhow::ensure!(
                    bytes.len() + data.len() <= LIMIT,
                    "GitHub response exceeds the refresh limit"
                );
                bytes.extend_from_slice(data);
            }
        }
        Ok(serde_json::from_slice(&bytes).context("Invalid GitHub response")?)
    })
    .await
    .context("GitHub refresh timed out")?
}

/// Called only after the user confirms a cached pull request in the monitor.
pub(crate) fn mark_ready(
    github: Option<&crate::app::github_auth::GitHub>,
    url: &str,
) -> Result<()> {
    let parsed = url::Url::parse(url)?;
    let parts: Vec<_> = parsed.path().trim_matches('/').split('/').collect();
    anyhow::ensure!(
        parsed.scheme() == "https"
            && parsed.host_str() == Some("github.com")
            && parts.len() == 4
            && parts[2] == "pull"
            && parts[3].parse::<u64>().is_ok_and(|n| n > 0),
        "Invalid pull request URL"
    );
    let api = Api::new(github, Instant::now() + Duration::from_secs(30));
    // Resolve the node ID with the same validated repository query path.
    let query = format!(
        "query {{ repository(owner:{},name:{}) {{ pullRequest(number:{}) {{ id }} }} }}",
        serde_json::to_string(parts[0])?,
        serde_json::to_string(parts[1])?,
        parts[3]
    );
    let data = api.graphql(&query)?;
    let id = data["repository"]["pullRequest"]["id"]
        .as_str()
        .context("Pull request unavailable")?;
    let query = format!(
        "mutation {{ markPullRequestReadyForReview(input:{{pullRequestId:{}}}) {{ pullRequest {{ isDraft }} }} }}",
        serde_json::to_string(id)?
    );
    let data = api.graphql(&query)?;
    anyhow::ensure!(
        data["markPullRequestReadyForReview"]["pullRequest"]["isDraft"] == false,
        "Could not mark pull request ready"
    );
    Ok(())
}

#[cfg(test)]
mod transport_tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    fn serve(
        code: &str,
        headers: &str,
        body: Vec<u8>,
    ) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/graphql", listener.local_addr().unwrap());
        let code = code.to_owned();
        let headers = headers.to_owned();
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut input = Vec::new();
            let mut buffer = [0; 4096];
            while let Ok(count) = stream.read(&mut buffer) {
                if count == 0 {
                    break;
                }
                input.extend_from_slice(&buffer[..count]);
                if let Some(end) = input.windows(4).position(|w| w == b"\r\n\r\n") {
                    let length = String::from_utf8_lossy(&input[..end])
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|s| s.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if input.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            let _ = write!(
                stream,
                "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
            String::from_utf8(input).unwrap()
        });
        (address, worker)
    }
    fn fetch(code: &str, headers: &str, body: Vec<u8>) -> (Result<Value>, String) {
        let (url, worker) = serve(code, headers, body);
        let result = tokio::runtime::Runtime::new().unwrap().block_on(async {
            let client = octocrab::Octocrab::builder()
                .personal_token("test-credential".to_owned())
                .build()
                .unwrap();
            let client = crate::app::github_auth::Client::new(client);
            send(
                &client,
                &url,
                Some(&serde_json::json!({"query":"query { viewer { login } }"})),
                Instant::now() + Duration::from_secs(3),
            )
            .await
        });
        (result, worker.join().unwrap())
    }
    #[test]
    fn direct_http_preserves_graphql_payload_and_does_not_send_credentials_to_other_hosts() {
        let (result, request) = fetch(
            "200 OK",
            "",
            br#"{"data":{"viewer":{"login":"tester"}}}"#.to_vec(),
        );
        assert_eq!(result.unwrap()["data"]["viewer"]["login"], "tester");
        assert!(request.starts_with("POST /graphql HTTP/1.1"));
        assert!(!request.to_ascii_lowercase().contains("authorization:"));
        assert!(request.contains("query { viewer { login } }"));
    }
    #[test]
    fn unauthorized_redirects_and_oversized_responses_are_rejected_without_credentials_in_errors() {
        for (code, headers, body, expected) in [
            ("401 Unauthorized", "", b"{}".to_vec(), "Reconnect"),
            (
                "302 Found",
                "Location: https://example.invalid/\r\n",
                b"{}".to_vec(),
                "HTTP 302",
            ),
            ("200 OK", "", vec![b' '; LIMIT + 1], "exceeds"),
            (
                "200 OK",
                "",
                b"invalid-json".to_vec(),
                "Invalid GitHub response",
            ),
        ] {
            let error = fetch(code, headers, body).0.unwrap_err().to_string();
            assert!(error.contains(expected), "{error}");
            assert!(!error.contains("test-credential"));
        }
    }
    #[test]
    fn server_rate_limit_stops_followup_requests_without_sleeping_workers() {
        let (url, worker) = serve(
            "429 Too Many Requests",
            "Retry-After: 120\r\n",
            b"{}".to_vec(),
        );
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let client = crate::app::github_auth::Client::new(
                octocrab::Octocrab::builder().build().unwrap(),
            );
            assert!(
                send(&client, &url, None, Instant::now() + Duration::from_secs(2))
                    .await
                    .unwrap_err()
                    .to_string()
                    .contains("rate limit")
            );
            assert!(client.retry_at.load(std::sync::atomic::Ordering::Relaxed) >= now() + 119);
            assert!(
                request(
                    &client,
                    "graphql",
                    None,
                    Instant::now() + Duration::from_secs(2)
                )
                .await
                .unwrap_err()
                .to_string()
                .contains("rate limit")
            );
        });
        worker.join().unwrap();
    }
    #[test]
    fn total_deadline_includes_slow_headers() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let (_stream, _) = listener.accept().unwrap();
            std::thread::sleep(Duration::from_millis(150));
        });
        let result = tokio::runtime::Runtime::new().unwrap().block_on(async {
            let client = octocrab::Octocrab::builder().build().unwrap();
            let client = crate::app::github_auth::Client::new(client);
            send(
                &client,
                &url,
                None,
                Instant::now() + Duration::from_millis(30),
            )
            .await
        });
        assert!(result.unwrap_err().to_string().contains("timed out"));
        worker.join().unwrap();
    }
}
