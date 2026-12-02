//! Bounded, noninteractive gh reads and explicitly confirmed PR readiness changes.
use anyhow::{Context, Result};
use serde_json::Value;
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
const LIMIT: usize = 2 * 1024 * 1024;
pub(crate) struct Api {
    deadline: Instant,
    #[cfg(test)]
    graphql_test: Option<Box<dyn Fn(&str) -> Result<Value> + Send + Sync>>,
}
impl Api {
    pub fn new(deadline: Instant) -> Self {
        Self {
            deadline,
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
        anyhow::ensure!(
            self.deadline > Instant::now(),
            "Pull request refresh timed out"
        );
        let mut command = Command::new(executable());
        command.args([
            "api",
            "--hostname",
            "github.com",
            "--method",
            if payload.is_some() { "POST" } else { "GET" },
            "--header",
            "Accept: application/vnd.github+json",
            endpoint,
        ]);
        if payload.is_some() {
            command.args(["--input", "-"]);
        }
        let mut child = command
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_PAGER", "cat")
            .stdin(if payload.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("GitHub CLI unavailable. Install gh and sign in with gh auth login.")?;
        if let Some(payload) = payload {
            let mut input = child
                .stdin
                .take()
                .context("GitHub request input unavailable")?;
            input.write_all(&serde_json::to_vec(payload)?)?;
        }
        let mut pipe = child.stdout.take().unwrap();
        let reader = thread::spawn(move || {
            let mut bytes = Vec::new();
            pipe.by_ref()
                .take((LIMIT + 1) as u64)
                .read_to_end(&mut bytes)
                .map(|_| bytes)
        });
        let deadline = self.deadline.min(Instant::now() + Duration::from_secs(12));
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        let bytes = reader
            .join()
            .map_err(|_| anyhow::anyhow!("Pull request reader stopped"))??;
        anyhow::ensure!(
            bytes.len() <= LIMIT,
            "GitHub response exceeds the refresh limit"
        );
        anyhow::ensure!(status.is_some(), "Pull request refresh timed out");
        anyhow::ensure!(
            status.unwrap().success(),
            "GitHub request failed. Check gh authentication, repository access and network."
        );
        Ok(serde_json::from_slice(&bytes)?)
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

// GUI launches may not inherit Homebrew's PATH. Reuse installed gh without
// invoking a login shell or storing a second copy of its credentials.
fn executable() -> std::path::PathBuf {
    let paths = std::env::var_os("PATH")
        .map(|path| {
            std::env::split_paths(&path)
                .map(|dir| dir.join("gh"))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    paths
        .into_iter()
        .chain(
            ["/opt/homebrew/bin/gh", "/usr/local/bin/gh", "/usr/bin/gh"]
                .map(std::path::PathBuf::from),
        )
        .find(|path| path.is_file())
        .unwrap_or_else(|| "gh".into())
}

/// Called only after the user confirms a cached pull request in the monitor.
pub(crate) fn mark_ready(url: &str) -> Result<()> {
    let parsed = url::Url::parse(url)?;
    let parts: Vec<_> = parsed.path().trim_matches('/').split('/').collect();
    anyhow::ensure!(
        parsed.scheme() == "https"
            && parsed.host_str() == Some("github.com")
            && parts.len() == 4
            && parts[2] == "pull"
            && parts[3].parse::<u64>().is_ok_and(|number| number > 0),
        "Invalid pull request URL"
    );
    let mut command = Command::new(executable());
    command
        .args(["pr", "ready", url])
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_PAGER", "cat")
        .stdin(Stdio::null());
    let (code, _, error) =
        crate::app::process::output_with_timeout(&mut command, Duration::from_secs(30))?;
    anyhow::ensure!(
        code == Some(0),
        "Could not mark pull request ready: {}",
        error.trim()
    );
    Ok(())
}
