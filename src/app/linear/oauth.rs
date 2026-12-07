//! Public-client OAuth with PKCE and a host-only loopback callback.
use super::{Client, Connection};
use anyhow::{Context, Result, ensure};
use axum::{
    Router,
    extract::{Query, State},
    http::StatusCode,
    response::Html,
    routing::get,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{net::TcpListener, sync::oneshot};

pub(crate) const REDIRECT_URI: &str = "http://localhost:43821/oauth/linear/callback";
const TOKEN_ENDPOINT: &str = "https://api.linear.app/oauth/token";

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Credentials {
    ApiKey {
        token: String,
    },
    OAuth {
        client_id: String,
        access_token: String,
        refresh_token: String,
        expires_at: u64,
    },
}
impl Credentials {
    pub fn from_stored(value: String) -> Result<Self> {
        let credentials = if value.starts_with('{') {
            serde_json::from_str(&value).context("Could not read saved Linear authorization")?
        } else {
            Self::ApiKey { token: value }
        };
        match &credentials {
            Self::ApiKey { token } => validate_token(token)?,
            Self::OAuth {
                client_id,
                access_token,
                refresh_token,
                ..
            } => {
                validate_client_id(client_id)?;
                validate_token(access_token)?;
                validate_token(refresh_token)?;
            }
        }
        Ok(credentials)
    }
    pub fn stored(&self) -> Result<String> {
        match self {
            Self::ApiKey { token } => Ok(token.clone()),
            _ => Ok(serde_json::to_string(self)?),
        }
    }
    pub fn method(&self) -> &'static str {
        match self {
            Self::ApiKey { .. } => "api_key",
            Self::OAuth { .. } => "oauth",
        }
    }
}
fn validate_token(value: &str) -> Result<()> {
    ensure!(
        !value.is_empty()
            && value.len() <= 8192
            && value.is_ascii()
            && !value.chars().any(|c| c.is_whitespace() || c.is_control()),
        "Invalid Linear authorization token"
    );
    Ok(())
}
pub(super) fn validate_client_id(value: &str) -> Result<()> {
    ensure!(
        !value.is_empty()
            && value.len() <= 256
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')),
        "Enter the Client ID of your registered Linear OAuth application"
    );
    Ok(())
}
pub(super) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub(super) fn tokens(value: &serde_json::Value, client_id: &str) -> Result<Credentials> {
    let access_token = value["access_token"]
        .as_str()
        .context("Linear did not return an access token")?
        .to_owned();
    let refresh_token = value["refresh_token"]
        .as_str()
        .context("Linear did not return a refresh token")?
        .to_owned();
    validate_token(&access_token)?;
    validate_token(&refresh_token)?;
    ensure!(
        value["token_type"]
            .as_str()
            .is_some_and(|kind| kind.eq_ignore_ascii_case("bearer")),
        "Unexpected Linear token type"
    );
    let expires_in = value["expires_in"]
        .as_u64()
        .filter(|seconds| *seconds > 0 && *seconds <= 31 * 86400)
        .context("Invalid Linear token lifetime")?;
    Ok(Credentials::OAuth {
        client_id: client_id.into(),
        access_token,
        refresh_token,
        expires_at: now().saturating_add(expires_in),
    })
}
pub(super) async fn token_request(
    http: &reqwest::Client,
    endpoint: &str,
    fields: &[(&str, &str)],
) -> Result<serde_json::Value> {
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields.iter().copied())
        .finish();
    let response = http
        .post(endpoint)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await
        .map_err(|_| {
            anyhow::anyhow!("Could not reach Linear authorization. Try signing in again.")
        })?;
    ensure!(
        response.status().is_success(),
        "Linear authorization was rejected or expired. Sign in again."
    );
    super::read_response(response).await
}

#[derive(Clone)]
struct Callback {
    state: String,
    reply: Arc<Mutex<Option<oneshot::Sender<Result<String, String>>>>>,
}
async fn callback(
    State(callback): State<Callback>,
    Query(query): Query<HashMap<String, String>>,
) -> (StatusCode, Html<&'static str>) {
    let state = query.get("state").map(String::as_str).unwrap_or_default();
    let equal = state.len() == callback.state.len()
        && state
            .bytes()
            .zip(callback.state.bytes())
            .fold(0u8, |different, (a, b)| different | (a ^ b))
            == 0;
    if !equal {
        return (
            StatusCode::BAD_REQUEST,
            Html("Invalid sign-in request. Return to Engi and try again."),
        );
    }
    let result = if query.contains_key("error") {
        Err("Linear sign-in was declined. You can try again.".into())
    } else if let Some(code) = query
        .get("code")
        .filter(|code| !code.is_empty() && code.len() <= 4096)
    {
        Ok(code.clone())
    } else {
        return (
            StatusCode::BAD_REQUEST,
            Html("Missing authorization code. Return to Engi and try again."),
        );
    };
    let Some(reply) = callback.reply.lock().unwrap().take() else {
        return (
            StatusCode::CONFLICT,
            Html("This sign-in request has already been received."),
        );
    };
    let _ = reply.send(result);
    (
        StatusCode::OK,
        Html(
            "<!doctype html><meta charset=utf-8><title>Engi AIR plane</title><p>Sign-in received. You can return to Engi AIR plane.</p>",
        ),
    )
}
async fn callback_headers(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        "Cache-Control",
        axum::http::HeaderValue::from_static("no-store"),
    );
    response.headers_mut().insert(
        "Referrer-Policy",
        axum::http::HeaderValue::from_static("no-referrer"),
    );
    response
}
struct Server(tokio::task::JoinHandle<()>);
impl Drop for Server {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(crate) struct Flow {
    listener: TcpListener,
    callback: Callback,
    code: oneshot::Receiver<Result<String, String>>,
    verifier: String,
    client_id: String,
    pub url: String,
    #[cfg(test)]
    token_endpoint: String,
    #[cfg(test)]
    api_endpoint: String,
}
impl Flow {
    pub async fn prepare(client_id: String) -> Result<Self> {
        validate_client_id(&client_id)?;
        let listener = TcpListener::bind("127.0.0.1:43821").await.context("Could not start Linear callback on localhost:43821. Close the other sign-in attempt and try again.")?;
        Ok(Self::with_listener(client_id, listener))
    }
    fn with_listener(client_id: String, listener: TcpListener) -> Self {
        let state = format!("{}{}", crate::app::ids::nonce(), crate::app::ids::nonce());
        let verifier = format!("{}{}", crate::app::ids::nonce(), crate::app::ids::nonce());
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let mut url = url::Url::parse("https://linear.app/oauth/authorize").unwrap();
        url.query_pairs_mut().extend_pairs([
            ("client_id", client_id.as_str()),
            ("redirect_uri", REDIRECT_URI),
            ("response_type", "code"),
            ("scope", "read"),
            ("actor", "user"),
            ("state", state.as_str()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("prompt", "consent"),
        ]);
        let (reply, code) = oneshot::channel();
        Self {
            listener,
            callback: Callback {
                state,
                reply: Arc::new(Mutex::new(Some(reply))),
            },
            code,
            verifier,
            client_id,
            url: url.into(),
            #[cfg(test)]
            token_endpoint: TOKEN_ENDPOINT.into(),
            #[cfg(test)]
            api_endpoint: super::ENDPOINT.into(),
        }
    }
    pub async fn finish(self) -> Result<(Option<Client>, Connection)> {
        let router = Router::new()
            .route("/oauth/linear/callback", get(callback))
            .with_state(self.callback)
            .layer(axum::middleware::from_fn(callback_headers));
        let _server = Server(tokio::spawn(async move {
            let _ = axum::serve(self.listener, router).await;
        }));
        let code = tokio::time::timeout(Duration::from_secs(300), self.code)
            .await
            .context("Linear sign-in timed out. Try again.")?
            .context("Linear callback stopped")?
            .map_err(anyhow::Error::msg)?;
        let http = super::http_client()?;
        #[cfg(not(test))]
        let endpoint = TOKEN_ENDPOINT;
        #[cfg(test)]
        let endpoint = self.token_endpoint.as_str();
        let value = token_request(
            &http,
            endpoint,
            &[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("client_id", &self.client_id),
                ("redirect_uri", REDIRECT_URI),
                ("code_verifier", &self.verifier),
            ],
        )
        .await?;
        let client = Client::from_credentials(tokens(&value, &self.client_id)?)?;
        #[cfg(test)]
        let client = {
            let mut client = client;
            client.endpoint = self.api_endpoint;
            client
        };
        client.verified().await
    }
}

pub(super) async fn client_id() -> Result<Option<String>> {
    #[cfg(test)]
    {
        return Ok(None);
    }
    #[cfg(not(test))]
    tokio::task::spawn_blocking(|| {
        let path = crate::app::core::state_home().join("linear-oauth-client.json");
        match std::fs::read(path) {
            Ok(bytes) => {
                ensure!(
                    bytes.len() <= 4096,
                    "Linear OAuth configuration is too large"
                );
                let value: String = serde_json::from_slice(&bytes)
                    .context("Could not read Linear OAuth Client ID")?;
                validate_client_id(&value)?;
                Ok(Some(value))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => anyhow::bail!("Could not read Linear OAuth configuration"),
        }
    })
    .await?
}
pub(super) async fn save_client_id(value: String) -> Result<()> {
    validate_client_id(&value)?;
    #[cfg(test)]
    {
        return Ok(());
    }
    #[cfg(not(test))]
    tokio::task::spawn_blocking(move || -> Result<()> {
        use std::io::Write;
        let directory = crate::app::core::state_home();
        std::fs::create_dir_all(&directory)?;
        let mut file = tempfile::NamedTempFile::new_in(&directory)?;
        serde_json::to_writer(file.as_file_mut(), &value)?;
        file.as_file_mut().flush()?;
        file.persist(directory.join("linear-oauth-client.json"))
            .map_err(|error| error.error)?;
        Ok(())
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn pkce_is_random_and_only_matching_callback_can_complete_once() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let flow = Flow::with_listener("client-id".into(), listener);
        let url = url::Url::parse(&flow.url).unwrap();
        let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(query["scope"], "read");
        assert_eq!(query["redirect_uri"], REDIRECT_URI);
        assert_eq!(query["code_challenge_method"], "S256");
        assert_eq!(
            query["code_challenge"],
            URL_SAFE_NO_PAD.encode(Sha256::digest(flow.verifier.as_bytes()))
        );
        assert!(!query.contains_key("client_secret"));
        assert!(!flow.url.contains(&flow.verifier));
        let handler = flow.callback.clone();
        let wrong = HashMap::from([
            ("state".into(), "wrong".into()),
            ("code".into(), "secret-code".into()),
        ]);
        assert_eq!(
            callback(State(handler.clone()), Query(wrong)).await.0,
            StatusCode::BAD_REQUEST
        );
        assert!(handler.reply.lock().unwrap().is_some());
        let valid = HashMap::from([
            ("state".into(), handler.state.clone()),
            ("code".into(), "secret-code".into()),
        ]);
        assert_eq!(
            callback(State(handler.clone()), Query(valid.clone()))
                .await
                .0,
            StatusCode::OK
        );
        assert_eq!(
            callback(State(handler), Query(valid)).await.0,
            StatusCode::CONFLICT
        );
        assert_eq!(flow.code.await.unwrap().unwrap(), "secret-code");
    }
    #[test]
    fn legacy_api_keys_and_oauth_pairs_can_be_restored_without_exposing_secrets() {
        let api = Credentials::from_stored("lin_api_fixture".into()).unwrap();
        assert_eq!(api.method(), "api_key");
        let value = serde_json::json!({"access_token":"access", "refresh_token":"refresh", "token_type":"Bearer", "expires_in":86400});
        let oauth = tokens(&value, "client-id").unwrap();
        assert_eq!(
            Credentials::from_stored(oauth.stored().unwrap())
                .unwrap()
                .method(),
            "oauth"
        );
        assert!(tokens(&serde_json::json!({"access_token":"access"}), "client-id").is_err());
    }
    #[tokio::test]
    async fn loopback_flow_exchanges_code_and_verifier_before_accepting_connection() {
        use axum::{Json, http::HeaderMap};
        let callback_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let callback_address = callback_listener.local_addr().unwrap();
        let mut flow = Flow::with_listener("client-id".into(), callback_listener);
        let state = flow.callback.state.clone();
        let verifier = flow.verifier.clone();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = Router::new()
            .route("/token", axum::routing::post(move |body:String| { let verifier=verifier.clone(); async move {
                let form: HashMap<_,_> = url::form_urlencoded::parse(body.as_bytes()).into_owned().collect();
                assert_eq!(form["code"], "fixture-code");
                assert_eq!(form["code_verifier"], verifier);
                assert_eq!(form["redirect_uri"], REDIRECT_URI);
                assert_eq!(form["grant_type"], "authorization_code");
                assert_eq!(form["client_id"], "client-id");
                assert!(!form.contains_key("client_secret"));
                Json(serde_json::json!({"access_token":"access", "refresh_token":"refresh", "token_type":"Bearer", "expires_in":86400}))
            }}))
            .route("/graphql", axum::routing::post(|headers:HeaderMap| async move {
                assert_eq!(headers["authorization"], "Bearer access");
                Json(serde_json::json!({"data":{"viewer":{"name":"Tester"}}}))
            }));
        let server = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        flow.token_endpoint = format!("http://{address}/token");
        flow.api_endpoint = format!("http://{address}/graphql");
        let login = tokio::spawn(flow.finish());
        let response = super::super::http_client()
            .unwrap()
            .get(format!(
                "http://{callback_address}/oauth/linear/callback?state={state}&code=fixture-code"
            ))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert_eq!(response.headers()["referrer-policy"], "no-referrer");
        let (client, status) = login.await.unwrap().unwrap();
        assert!(client.is_some());
        assert!(status.connected);
        assert_eq!(status.name.as_deref(), Some("Tester"));
        assert_eq!(status.method.as_deref(), Some("oauth"));
        server.abort();
    }
}
