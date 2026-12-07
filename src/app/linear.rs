//! Linear API access. Credentials are never projected into monitor snapshots.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, time::Duration};

pub(crate) mod oauth;

pub(crate) const CREDENTIAL: &str = "linear-api-token";
const ENDPOINT: &str = "https://api.linear.app/graphql";

#[derive(Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Connection {
    pub connected: bool,
    pub name: Option<String>,
    pub error: Option<String>,
    pub authorizing: bool,
    pub client_id: Option<String>,
    pub method: Option<String>,
    pub revision: u64,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Comment {
    pub id: String,
    pub body: String,
    pub created_at: String,
    pub user: Option<Person>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Person {
    pub name: String,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct WorkflowState {
    pub name: String,
    pub color: String,
}
#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Issue {
    pub id: String,
    pub identifier: String,
    pub title: String,
    pub url: String,
    pub description: String,
    pub state: WorkflowState,
    pub priority: String,
    pub assignee: Option<Person>,
    pub project: Option<Person>,
    pub comments: Vec<Comment>,
    pub more_comments: bool,
}

pub(super) fn http_client() -> Result<reqwest::Client> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("engi-airplane")
        .build()
        .context("Could not initialize Linear connection")
}
struct Authorization {
    credentials: oauth::Credentials,
    needs_save: bool,
    disconnected: bool,
}
#[derive(Clone)]
pub(crate) struct Client {
    http: reqwest::Client,
    auth: std::sync::Arc<tokio::sync::Mutex<Authorization>>,
    #[cfg(test)]
    endpoint: String,
    #[cfg(test)]
    token_endpoint: String,
}
impl Client {
    fn new(token: String) -> Result<Self> {
        let credentials = oauth::Credentials::from_stored(token)?;
        Self::from_credentials(credentials)
    }
    fn from_credentials(credentials: oauth::Credentials) -> Result<Self> {
        Ok(Self {
            http: http_client()?,
            auth: std::sync::Arc::new(tokio::sync::Mutex::new(Authorization {
                credentials,
                needs_save: false,
                disconnected: false,
            })),
            #[cfg(test)]
            endpoint: ENDPOINT.into(),
            #[cfg(test)]
            token_endpoint: "https://api.linear.app/oauth/token".into(),
        })
    }
    pub async fn method(&self) -> String {
        self.auth.lock().await.credentials.method().into()
    }
    pub async fn oauth_client_id(&self) -> Option<String> {
        match &self.auth.lock().await.credentials {
            oauth::Credentials::OAuth { client_id, .. } => Some(client_id.clone()),
            _ => None,
        }
    }
    async fn authorization(&self, failed_token: Option<&str>) -> Result<String> {
        let mut auth = self.auth.lock().await;
        ensure!(
            !auth.disconnected,
            "Linear has been disconnected. Sign in again."
        );
        let force = failed_token.is_some_and(|failed| match &auth.credentials {
            oauth::Credentials::OAuth { access_token, .. } => {
                failed == format!("Bearer {access_token}")
            }
            _ => false,
        });
        if let oauth::Credentials::OAuth {
            client_id,
            refresh_token,
            expires_at,
            ..
        } = &auth.credentials
        {
            if force || *expires_at <= oauth::now().saturating_add(60) {
                #[cfg(not(test))]
                let endpoint = "https://api.linear.app/oauth/token";
                #[cfg(test)]
                let endpoint = self.token_endpoint.as_str();
                let value = oauth::token_request(
                    &self.http,
                    endpoint,
                    &[
                        ("grant_type", "refresh_token"),
                        ("client_id", client_id.as_str()),
                        ("refresh_token", refresh_token.as_str()),
                    ],
                )
                .await?;
                auth.credentials = oauth::tokens(&value, client_id)?;
                auth.needs_save = true;
            }
        }
        if auth.needs_save {
            save_stored(auth.credentials.stored()?)
                .await
                .context("Could not save renewed Linear credentials. Try again.")?;
            auth.needs_save = false;
        }
        Ok(match &auth.credentials {
            oauth::Credentials::ApiKey { token } => token.clone(),
            oauth::Credentials::OAuth { access_token, .. } => format!("Bearer {access_token}"),
        })
    }
    pub async fn save(&self) -> Result<()> {
        let auth = self.auth.lock().await;
        ensure!(!auth.disconnected, "Linear has been disconnected");
        save_stored(auth.credentials.stored()?).await
    }
    async fn verified(self) -> Result<(Option<Self>, Connection)> {
        let viewer = self.query("query { viewer { name } }", json!({})).await?;
        let name = viewer["viewer"]["name"]
            .as_str()
            .context("Could not verify Linear authorization")?
            .to_owned();
        let method = self.method().await;
        let client_id = self.oauth_client_id().await;
        Ok((
            Some(self),
            Connection {
                connected: true,
                name: Some(name),
                method: Some(method),
                client_id,
                ..Default::default()
            },
        ))
    }
    async fn query(&self, query: &str, variables: Value) -> Result<Value> {
        #[cfg(not(test))]
        let endpoint = ENDPOINT;
        #[cfg(test)]
        let endpoint = self.endpoint.as_str();
        let mut failed_token = None;
        for attempt in 0..2 {
            let authorization = self.authorization(failed_token.as_deref()).await?;
            let response = self
                .http
                .post(endpoint)
                .header("Authorization", &authorization)
                .json(&json!({"query":query,"variables":variables}))
                .send()
                .await
                .map_err(|_| anyhow::anyhow!("Could not reach Linear. Try refreshing."))?;
            if response.status().as_u16() == 401
                && attempt == 0
                && self.oauth_client_id().await.is_some()
            {
                failed_token = Some(authorization);
                continue;
            }
            match response.status().as_u16() {
                200 => {}
                401 | 403 => anyhow::bail!(
                    "Linear access was denied. Reconnect Linear and check your permissions."
                ),
                429 => anyhow::bail!("Linear rate limit reached. Try again later."),
                _ => anyhow::bail!("Linear is unavailable. Try refreshing."),
            }
            let value = read_response(response).await?;
            if let Some(errors) = value["errors"]
                .as_array()
                .filter(|errors| !errors.is_empty())
            {
                let unauthorized = errors.iter().any(|error| {
                    matches!(
                        error["extensions"]["code"].as_str(),
                        Some("UNAUTHENTICATED" | "AUTHENTICATION_ERROR")
                    )
                });
                if attempt == 0 && unauthorized && self.oauth_client_id().await.is_some() {
                    failed_token = Some(authorization);
                    continue;
                }
                anyhow::bail!(
                    "Linear could not read this task. Check its identifier and your access."
                );
            }
            return Ok(value["data"].clone());
        }
        anyhow::bail!("Linear authorization expired. Sign in again.")
    }
    pub async fn issue(&self, identifier: &str) -> Result<Issue> {
        let data = self
            .query(
                r#"query EngiIssue($id: String!) {
            issue(id: $id) {
                id identifier title url description priorityLabel
                state { name color } assignee { name } project { name }
                comments(last: 50) {
                    nodes { id body createdAt user { name } }
                    pageInfo { hasPreviousPage }
                }
            }
        }"#,
                json!({"id":identifier}),
            )
            .await?;
        let issue = &data["issue"];
        let get = |key| issue[key].as_str().unwrap_or_default().to_owned();
        ensure!(
            !get("id").is_empty(),
            "Linear task was not found or is not accessible"
        );
        Ok(Issue {
            id: get("id"),
            identifier: get("identifier"),
            title: get("title"),
            url: get("url"),
            description: get("description"),
            priority: get("priorityLabel"),
            state: serde_json::from_value(issue["state"].clone())
                .context("Invalid Linear task status")?,
            assignee: serde_json::from_value(issue["assignee"].clone())
                .context("Invalid Linear assignee")?,
            project: serde_json::from_value(issue["project"].clone())
                .context("Invalid Linear project")?,
            comments: serde_json::from_value(issue["comments"]["nodes"].clone())
                .context("Invalid Linear comments")?,
            more_comments: issue["comments"]["pageInfo"]["hasPreviousPage"]
                .as_bool()
                .unwrap_or(false),
        })
    }
}

#[cfg(not(test))]
pub(crate) async fn load() -> Result<Option<Client>> {
    let token =
        tokio::task::spawn_blocking(|| crate::platform::credentials::load_named(CREDENTIAL))
            .await?
            .map_err(|_| {
                anyhow::anyhow!("Could not read Linear credentials from the system keychain")
            })?;
    token.map(Client::new).transpose()
}
pub(crate) async fn connect(token: String) -> Result<(Option<Client>, Connection)> {
    Client::new(token.trim().into())?.verified().await
}
async fn save_stored(value: String) -> Result<()> {
    #[cfg(test)]
    {
        let _ = value;
        return Ok(());
    }
    #[cfg(not(test))]
    tokio::task::spawn_blocking(move || {
        crate::platform::credentials::save_named(CREDENTIAL, &value)
    })
    .await?
    .map_err(|_| anyhow::anyhow!("Could not save Linear credentials in the system keychain"))
}
pub(super) async fn read_response(mut response: reqwest::Response) -> Result<Value> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| anyhow::anyhow!("Could not read Linear response"))?
    {
        ensure!(
            bytes.len() + chunk.len() <= 2 * 1024 * 1024,
            "Linear response is too large"
        );
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).context("Invalid Linear response")
}
pub(crate) async fn replace_authorization(previous: Option<&Client>, next: &Client) -> Result<()> {
    // Drain any older refresh before replacing its Keychain entry.
    let mut previous = if let Some(client) = previous {
        Some(client.auth.lock().await)
    } else {
        None
    };
    next.save().await?;
    if let Some(auth) = previous.as_mut() {
        auth.disconnected = true;
    }
    Ok(())
}
pub(crate) async fn disconnect(client: Option<Client>) -> Result<(Option<Client>, Connection)> {
    if let Some(client) = client {
        let mut auth = client.auth.lock().await;
        auth.disconnected = true;
        if let oauth::Credentials::OAuth { access_token, .. } = &auth.credentials {
            let body = url::form_urlencoded::Serializer::new(String::new())
                .append_pair("token", access_token)
                .finish();
            let _ = client
                .http
                .post("https://api.linear.app/oauth/revoke")
                .timeout(Duration::from_secs(5))
                .header("Content-Type", "application/x-www-form-urlencoded")
                .body(body)
                .send()
                .await;
        }
    }
    #[cfg(not(test))]
    tokio::task::spawn_blocking(|| crate::platform::credentials::delete_named(CREDENTIAL))
        .await?
        .map_err(|_| {
            anyhow::anyhow!("Could not remove Linear credentials from the system keychain")
        })?;
    Ok((None, Connection::default()))
}
pub(crate) async fn oauth_client_id() -> Result<Option<String>> {
    oauth::client_id().await
}
pub(crate) async fn oauth_prepare(client_id: String) -> Result<oauth::Flow> {
    let flow = oauth::Flow::prepare(client_id.clone()).await?;
    oauth::save_client_id(client_id).await?;
    Ok(flow)
}

/// Extract explicit task identifiers, including Linear URLs and git branch slugs.
pub(crate) fn identifiers(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    for start in 0..bytes.len() {
        if !bytes[start].is_ascii_alphabetic()
            || (start > 0 && bytes[start - 1].is_ascii_alphanumeric())
        {
            continue;
        }
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_alphanumeric() {
            end += 1;
        }
        if end - start > 20 || bytes.get(end) != Some(&b'-') {
            continue;
        }
        let digits = end + 1;
        end = digits;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if end == digits
            || end - digits > 10
            || bytes.get(end).is_some_and(u8::is_ascii_alphanumeric)
        {
            continue;
        }
        let value = text[start..end].to_ascii_uppercase();
        if !found.contains(&value) {
            found.push(value);
        }
        if found.len() == 16 {
            break;
        }
    }
    found
}
pub(crate) fn identifier(input: &str) -> Result<String> {
    let input = input.trim();
    ensure!(input.len() <= 2048, "Enter a task identifier or Linear URL");
    let values = identifiers(input);
    ensure!(
        values.len() == 1,
        "Enter one task identifier, for example ENG-123"
    );
    if input.starts_with("https://linear.app/") {
        let url = url::Url::parse(input).context("Invalid Linear URL")?;
        ensure!(
            url.path()
                .split('/')
                .any(|part| part.eq_ignore_ascii_case(&values[0])),
            "Paste a Linear issue URL"
        );
    } else {
        ensure!(
            input.eq_ignore_ascii_case(&values[0]),
            "Enter a task identifier or Linear URL"
        );
    }
    Ok(values[0].clone())
}

pub(crate) type Bindings = BTreeMap<String, String>;
pub(crate) async fn load_bindings() -> Result<Bindings> {
    #[cfg(test)]
    {
        return Ok(Bindings::new());
    }
    #[cfg(not(test))]
    tokio::task::spawn_blocking(|| -> Result<Bindings> {
        use std::io::Read;
        let path = super::core::state_home().join("linear-bindings.json");
        if !path.exists() {
            return Ok(Bindings::new());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= 1024 * 1024,
            "Linear bindings file is too large"
        );
        let entries: Bindings = serde_json::from_slice(&bytes)?;
        ensure!(
            entries.len() <= 1024
                && entries.iter().all(|(key, value)| key.len() <= 8192
                    && identifier(value).is_ok_and(|normalized| normalized == *value)),
            "Invalid Linear task bindings"
        );
        Ok(entries)
    })
    .await?
}
pub(crate) async fn save_bindings(bindings: Bindings) -> Result<()> {
    #[cfg(test)]
    {
        let _ = bindings;
        return Ok(());
    }
    #[cfg(not(test))]
    tokio::task::spawn_blocking(move || -> Result<()> {
        use std::{io::Write, os::unix::fs::PermissionsExt};
        let directory = super::core::state_home();
        std::fs::create_dir_all(&directory)?;
        let mut file = tempfile::NamedTempFile::new_in(&directory)?;
        file.as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o600))?;
        serde_json::to_writer(file.as_file_mut(), &bindings)?;
        file.as_file_mut().flush()?;
        file.as_file().sync_all()?;
        file.persist(directory.join("linear-bindings.json"))
            .map_err(|error| error.error)?;
        Ok(())
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognizes_keys_urls_and_branches_without_treating_bare_pr_numbers_as_tasks() {
        assert_eq!(
            identifiers("feature/eng-123-fix and ENG-123, OPS2-45"),
            vec!["ENG-123", "OPS2-45"]
        );
        assert!(identifiers("PR #3110, avm-snapshot-partitioning 3110").is_empty());
        assert_eq!(
            identifier("https://linear.app/demo/issue/ENG-123/fix").unwrap(),
            "ENG-123"
        );
        assert!(identifier("https://evil.example/ENG-123").is_err());
        assert!(identifier("ENG-123 OPS-456").is_err());
        assert!(identifier("ENG-123abc").is_err());
    }
    #[tokio::test]
    async fn reads_task_and_comments_with_one_graphql_request() {
        use axum::{Json, Router, http::HeaderMap, routing::post};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = Router::new().route("/", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
            assert_eq!(headers["authorization"], "lin_api_fixture");
            assert_eq!(body["variables"]["id"], "ENG-123");
            assert!(body["query"].as_str().unwrap().contains("comments(last: 50)"));
            Json(json!({"data":{"issue":{
                "id":"uuid", "identifier":"ENG-123", "title":"A task", "url":"https://linear.app/demo/issue/ENG-123",
                "description":"**Details**", "priorityLabel":"High", "state":{"name":"In Progress","color":"#123456"},
                "assignee":{"name":"Tester"}, "project":null,
                "comments":{"nodes":[{"id":"comment","body":"A reply","createdAt":"2026-12-07T10:00:00Z","user":{"name":"Author"}}],"pageInfo":{"hasPreviousPage":true}}
            }}}))
        }));
        let server = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        let mut client = Client::new("lin_api_fixture".into()).unwrap();
        client.endpoint = format!("http://{address}/");
        let task = client.issue("ENG-123").await.unwrap();
        assert_eq!(task.comments.len(), 1);
        assert_eq!(task.state.name, "In Progress");
        assert!(task.more_comments);
        assert!(
            !serde_json::to_string(&task)
                .unwrap()
                .contains("lin_api_fixture")
        );
        server.abort();
    }
    #[tokio::test]
    async fn provider_errors_do_not_leak_request_or_token_details() {
        use axum::{Json, Router, routing::post};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = Router::new().route(
            "/",
            post(|| async {
                Json(json!({"errors":[{"message":"Authorization lin_api_fixture is invalid"}]}))
            }),
        );
        let server = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        let mut client = Client::new("lin_api_fixture".into()).unwrap();
        client.endpoint = format!("http://{address}/");
        let error = client.issue("ENG-123").await.err().unwrap().to_string();
        assert!(!error.contains("lin_api_fixture"));
        server.abort();
    }
    #[tokio::test]
    async fn concurrent_oauth_queries_rotate_one_token_pair_and_reuse_it() {
        use axum::{Json, Router, http::HeaderMap, routing::post};
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };
        let refreshes = Arc::new(AtomicUsize::new(0));
        let requests = refreshes.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = Router::new()
            .route("/token", post(move |body: String| { let requests=requests.clone(); async move {
                let form: std::collections::HashMap<_,_> = url::form_urlencoded::parse(body.as_bytes()).into_owned().collect();
                assert_eq!(form["grant_type"], "refresh_token");
                assert_eq!(form["refresh_token"], "old-refresh");
                assert_eq!(form["client_id"], "client-id");
                assert!(!form.contains_key("client_secret"));
                requests.fetch_add(1,Ordering::SeqCst);
                Json(json!({"access_token":"new-access", "refresh_token":"new-refresh", "token_type":"Bearer", "expires_in":86400}))
            }}))
            .route("/graphql", post(|headers: HeaderMap| async move {
                assert_eq!(headers["authorization"], "Bearer new-access");
                Json(json!({"data":{"viewer":{"name":"Tester"}}}))
            }));
        let server = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        let mut client = Client::from_credentials(oauth::Credentials::OAuth {
            client_id: "client-id".into(),
            access_token: "old-access".into(),
            refresh_token: "old-refresh".into(),
            expires_at: 0,
        })
        .unwrap();
        client.endpoint = format!("http://{address}/graphql");
        client.token_endpoint = format!("http://{address}/token");
        let (one, two) = tokio::join!(
            client.query("query { viewer { name } }", json!({})),
            client.query("query { viewer { name } }", json!({}))
        );
        assert_eq!(one.unwrap()["viewer"]["name"], "Tester");
        assert_eq!(two.unwrap()["viewer"]["name"], "Tester");
        assert_eq!(refreshes.load(Ordering::SeqCst), 1);
        assert!(
            matches!(&client.auth.lock().await.credentials, oauth::Credentials::OAuth { refresh_token,.. } if refresh_token == "new-refresh")
        );
        // A delayed 401 for the old access token must not rotate the new pair again.
        assert_eq!(
            client
                .authorization(Some("Bearer old-access"))
                .await
                .unwrap(),
            "Bearer new-access"
        );
        assert_eq!(refreshes.load(Ordering::SeqCst), 1);
        server.abort();
    }
}
