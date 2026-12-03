//! Monitor-owned GitHub connection. Tokens stay in the system keychain and
//! memory; frontends receive only connection status. CLI is explicit import only.
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
const KEY: &str = "github-api-token";
#[derive(Clone, Default, PartialEq, Serialize)]
pub(crate) struct Status {
    pub connected: bool,
    pub login: Option<String>,
    pub error: Option<String>,
}
pub(crate) struct Client {
    pub api: octocrab::Octocrab,
    pub retry_at: AtomicU64,
    pub unauthorized: AtomicBool,
}
impl Client {
    pub(crate) fn new(api: octocrab::Octocrab) -> Self {
        Self {
            api,
            retry_at: AtomicU64::new(0),
            unauthorized: AtomicBool::new(false),
        }
    }
}
#[derive(Default)]
struct Connection {
    client: Option<Arc<Client>>,
    status: Status,
}
struct Inner {
    connection: RwLock<Connection>,
    settings: Mutex<()>,
    runtime: tokio::runtime::Handle,
}
#[derive(Clone)]
pub(crate) struct GitHub {
    inner: Arc<Inner>,
}
impl GitHub {
    pub(crate) fn new(runtime: tokio::runtime::Handle) -> Self {
        Self {
            inner: Arc::new(Inner {
                runtime,
                connection: RwLock::new(Connection::default()),
                settings: Mutex::new(()),
            }),
        }
    }
    pub(crate) fn runtime(&self) -> tokio::runtime::Handle {
        self.inner.runtime.clone()
    }
    pub(crate) fn status(&self) -> Status {
        let connection = self.inner.connection.read().unwrap();
        let mut status = connection.status.clone();
        if connection
            .client
            .as_ref()
            .is_some_and(|client| client.unauthorized.load(Ordering::Relaxed))
        {
            status.error = Some("GitHub token expired or was revoked. Reconnect GitHub.".into());
        }
        status
    }
    pub(crate) fn client(&self) -> Option<Arc<Client>> {
        self.inner.connection.read().unwrap().client.clone()
    }
    fn build(&self, token: String) -> Result<Arc<Client>> {
        ensure!(
            !token.is_empty()
                && token.len() <= 4096
                && !token.chars().any(|c| c.is_whitespace() || c.is_control()),
            "Invalid GitHub token"
        );
        let _runtime = self.inner.runtime.enter();
        let api = octocrab::Octocrab::builder()
            .personal_token(token)
            .set_connect_timeout(Some(Duration::from_secs(5)))
            .set_read_timeout(Some(Duration::from_secs(12)))
            .set_write_timeout(Some(Duration::from_secs(12)))
            .build()
            .map_err(|_| anyhow::anyhow!("Could not initialize GitHub connection"))?;
        Ok(Arc::new(Client::new(api)))
    }
    pub(crate) fn load(&self) {
        let _settings = self.inner.settings.lock().unwrap();
        let result = crate::platform::credentials::load_named(KEY)
            .and_then(|token| token.map(|token| self.build(token)).transpose());
        let connection = match result {
            Ok(client) => Connection {
                status: Status {
                    connected: client.is_some(),
                    ..Default::default()
                },
                client,
            },
            Err(_) => Connection {
                status: Status {
                    error: Some("Could not read GitHub token from the system keychain".into()),
                    ..Default::default()
                },
                ..Default::default()
            },
        };
        *self.inner.connection.write().unwrap() = connection;
    }
    pub(crate) fn apply(&self, operation: &str, token: Option<String>) -> Result<Status> {
        let _settings = self.inner.settings.lock().unwrap();
        if operation == "disconnect" {
            crate::platform::credentials::delete_named(KEY)?;
            *self.inner.connection.write().unwrap() = Connection::default();
            return Ok(self.status());
        }
        let token = match operation {
            "connect" => token.unwrap_or_default().trim().to_owned(),
            "import" => import_gh()?,
            _ => anyhow::bail!("Unknown GitHub action"),
        };
        let client = self.build(token.clone())?;
        let login = self.inner.runtime.block_on(async {
            let value = super::pull_requests::github::request(
                &client,
                "graphql",
                Some(&serde_json::json!({"query":"query { viewer { login } }"})),
                Instant::now() + Duration::from_secs(15),
            )
            .await?;
            value["data"]["viewer"]["login"]
                .as_str()
                .map(str::to_owned)
                .context("GitHub token could not be verified")
        })?;
        crate::platform::credentials::save_named(KEY, &token)?;
        let status = Status {
            connected: true,
            login: Some(login),
            error: None,
        };
        *self.inner.connection.write().unwrap() = Connection {
            client: Some(client),
            status: status.clone(),
        };
        Ok(status)
    }
}
fn import_gh() -> Result<String> {
    let mut command = std::process::Command::new(gh_executable());
    command
        .args(["auth", "token", "--hostname", "github.com"])
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(std::process::Stdio::null());
    let (code, token, _) =
        super::process::output_with_timeout(&mut command, Duration::from_secs(15))
            .map_err(|_| anyhow::anyhow!("Could not import GitHub CLI credentials"))?;
    ensure!(
        code == Some(0),
        "GitHub CLI is not signed in; paste a token instead"
    );
    Ok(token.trim().to_owned())
}
fn gh_executable() -> std::path::PathBuf {
    std::env::var_os("PATH")
        .map(|path| {
            std::env::split_paths(&path)
                .map(|p| p.join("gh"))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
        .into_iter()
        .chain(["/opt/homebrew/bin/gh", "/usr/local/bin/gh", "/usr/bin/gh"].map(Into::into))
        .find(|path| path.is_file())
        .unwrap_or_else(|| "gh".into())
}
