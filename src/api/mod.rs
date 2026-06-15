//! WireMock admin API client: a thin `reqwest` wrapper.

pub mod models;
pub mod worker;

use crate::config::Config;
use crate::error::AppError;
use models::*;
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::Value;

/// A connectivity/health probe result for the online indicator.
#[derive(Debug, Clone)]
pub struct Health {
    pub online: bool,
    pub detail: String,
}

/// Async client for `{base_url}/__admin/...`.
#[derive(Clone)]
pub struct ApiClient {
    http: Client,
    base: String,
    token: Option<String>,
    basic: Option<(String, String)>,
    limit: usize,
}

impl ApiClient {
    /// Build a client from resolved config. Fails only if the TLS/HTTP stack
    /// itself can't be constructed.
    pub fn new(config: &Config) -> anyhow::Result<Self> {
        let http = Client::builder()
            .timeout(config.timeout)
            .gzip(true)
            .danger_accept_invalid_certs(config.insecure)
            .build()?;

        let basic = config.basic.as_ref().and_then(|s| {
            s.split_once(':')
                .map(|(u, p)| (u.to_string(), p.to_string()))
        });

        Ok(Self {
            http,
            base: format!("{}/__admin", config.url),
            token: config.token.clone(),
            basic,
            limit: config.limit,
        })
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let url = format!("{}{}", self.base, path);
        let mut rb = self.http.request(method, url);
        if let Some(token) = &self.token {
            rb = rb.bearer_auth(token);
        }
        if let Some((user, pass)) = &self.basic {
            rb = rb.basic_auth(user, Some(pass));
        }
        rb
    }

    /// Send a request and map non-2xx responses to `AppError::Http`.
    async fn send(&self, rb: RequestBuilder) -> Result<Response, AppError> {
        let resp = rb.send().await.map_err(AppError::from)?;
        let status = resp.status();
        if status.is_success() {
            Ok(resp)
        } else {
            // Best-effort: include a snippet of the body for context.
            let body = resp.text().await.unwrap_or_default();
            Err(AppError::Http {
                status: status.as_u16(),
                message: body,
            })
        }
    }

    /// Send and decode a JSON response into `T`.
    async fn send_json<T: DeserializeOwned>(&self, rb: RequestBuilder) -> Result<T, AppError> {
        let resp = self.send(rb).await?;
        let text = resp.text().await.map_err(AppError::from)?;
        serde_json::from_str(&text).map_err(|e| AppError::Decode(e.to_string()))
    }

    /// Send, ignoring the response body (for DELETE/POST actions).
    async fn send_ok(&self, rb: RequestBuilder) -> Result<(), AppError> {
        self.send(rb).await.map(|_| ())
    }

    // --- Mappings -----------------------------------------------------------

    pub async fn list_mappings(&self) -> Result<MappingsResponse, AppError> {
        let path = format!("/mappings?limit={}", self.limit);
        self.send_json(self.request(Method::GET, &path)).await
    }

    pub async fn delete_mapping(&self, id: &str) -> Result<(), AppError> {
        self.send_ok(self.request(Method::DELETE, &format!("/mappings/{id}")))
            .await
    }

    pub async fn delete_all_mappings(&self) -> Result<(), AppError> {
        self.send_ok(self.request(Method::DELETE, "/mappings"))
            .await
    }

    pub async fn reset_mappings(&self) -> Result<(), AppError> {
        self.send_ok(self.request(Method::POST, "/mappings/reset"))
            .await
    }

    // --- Request journal ----------------------------------------------------

    pub async fn list_requests(&self) -> Result<RequestsResponse, AppError> {
        let path = format!("/requests?limit={}", self.limit);
        self.send_json(self.request(Method::GET, &path)).await
    }

    pub async fn delete_request(&self, id: &str) -> Result<(), AppError> {
        self.send_ok(self.request(Method::DELETE, &format!("/requests/{id}")))
            .await
    }

    pub async fn clear_journal(&self) -> Result<(), AppError> {
        self.send_ok(self.request(Method::DELETE, "/requests"))
            .await
    }

    /// Find the closest stubs to a specific logged request.
    pub async fn near_misses_for(&self, request: &Value) -> Result<NearMissesResponse, AppError> {
        let rb = self
            .request(Method::POST, "/near-misses/request")
            .json(request);
        self.send_json(rb).await
    }

    // --- Scenarios ----------------------------------------------------------

    pub async fn list_scenarios(&self) -> Result<ScenariosResponse, AppError> {
        self.send_json(self.request(Method::GET, "/scenarios"))
            .await
    }

    pub async fn reset_scenarios(&self) -> Result<(), AppError> {
        self.send_ok(self.request(Method::POST, "/scenarios/reset"))
            .await
    }

    // --- System -------------------------------------------------------------

    /// Reset mappings **and** journal.
    pub async fn global_reset(&self) -> Result<(), AppError> {
        self.send_ok(self.request(Method::POST, "/reset")).await
    }

    /// Connectivity probe: try `/health`, fall back to `/mappings?limit=1`.
    pub async fn health(&self) -> Health {
        // /health may not exist on older WireMock; treat 404 as "use fallback".
        match self.send(self.request(Method::GET, "/health")).await {
            Ok(_) => {
                return Health {
                    online: true,
                    detail: "healthy".to_string(),
                }
            }
            Err(AppError::Http { status, .. }) if status != StatusCode::NOT_FOUND.as_u16() => {
                // Server answered but unhealthy — still "online" for our purposes.
                return Health {
                    online: true,
                    detail: format!("HTTP {status}"),
                };
            }
            Err(AppError::Transport(m)) => {
                return Health {
                    online: false,
                    detail: m,
                }
            }
            _ => {}
        }

        // Fallback connectivity check.
        match self
            .send(self.request(Method::GET, "/mappings?limit=1"))
            .await
        {
            Ok(_) => Health {
                online: true,
                detail: "reachable".to_string(),
            },
            Err(AppError::Transport(m)) => Health {
                online: false,
                detail: m,
            },
            Err(e) => Health {
                online: true,
                detail: e.short(),
            },
        }
    }
}
