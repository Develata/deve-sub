//! REST API client for `/api/v1/*` endpoints.
//!
//! Thin wrapper around `web_sys::fetch` with typed (de)serialization.
//! Cookie-based auth is sent automatically by the browser (`credentials:
//! same-origin`).

#![cfg(target_family = "wasm")]

use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortSignal, Headers, RequestInit, Response};

const API_BASE: &str = "/api/v1";

#[derive(Debug, Clone)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
}

fn fetch_err(msg: &str) -> ApiError {
    ApiError {
        status: 0,
        message: msg.to_string(),
    }
}

pub async fn get<T: DeserializeOwned>(path: &str) -> Result<T, ApiError> {
    get_with_deadline(path, &request_deadline()).await
}

pub(crate) fn request_deadline() -> AbortSignal {
    AbortSignal::timeout_with_u32(30_000)
}

/// Read one response using a deadline shared by the caller's requests.
pub(crate) async fn get_with_deadline<T: DeserializeOwned>(
    path: &str,
    deadline: &AbortSignal,
) -> Result<T, ApiError> {
    let url = format!("{API_BASE}{path}");
    get_url(&url, deadline).await
}

/// Public, server-owned branding is exposed with liveness before login.
pub async fn health() -> Result<deve_sub_contract::HealthLiveResponse, ApiError> {
    get_url("/health/live", &request_deadline()).await
}

async fn get_url<T: DeserializeOwned>(url: &str, deadline: &AbortSignal) -> Result<T, ApiError> {
    let init = RequestInit::new();
    init.set_method("GET");
    init.set_credentials(web_sys::RequestCredentials::SameOrigin);
    let response = js_fetch_with_deadline(url, &init, deadline).await?;
    let status = response.status();
    if !response.ok() {
        return Err(parse_error(status, &response).await);
    }
    let json = response_json(&response).await?;
    serde_json::from_value::<T>(json).map_err(|e| ApiError {
        status,
        message: e.to_string(),
    })
}

pub async fn send<T: DeserializeOwned, B: Serialize>(
    method: &str,
    path: &str,
    body: Option<&B>,
) -> Result<T, ApiError> {
    let url = format!("{API_BASE}{path}");
    let init = RequestInit::new();
    init.set_method(method);
    init.set_credentials(web_sys::RequestCredentials::SameOrigin);

    if let Some(b) = body {
        let json = serde_json::to_string(b).map_err(|e| ApiError {
            status: 0,
            message: e.to_string(),
        })?;
        init.set_body(&wasm_bindgen::JsValue::from_str(&json));
        let headers = Headers::new().map_err(|_| fetch_err("failed to create headers"))?;
        headers
            .set("Content-Type", "application/json")
            .map_err(|_| fetch_err("failed to set content-type"))?;
        init.set_headers(&headers);
    }

    let response = js_fetch(&url, &init).await?;
    let status = response.status();
    if !response.ok() {
        return Err(parse_error(status, &response).await);
    }

    if status == 204 {
        return serde_json::from_str("null").map_err(|e| ApiError {
            status,
            message: e.to_string(),
        });
    }

    let json = response_json(&response).await?;
    serde_json::from_value::<T>(json).map_err(|e| ApiError {
        status,
        message: e.to_string(),
    })
}

pub async fn delete(path: &str) -> Result<(), ApiError> {
    let url = format!("{API_BASE}{path}");
    let init = RequestInit::new();
    init.set_method("DELETE");
    init.set_credentials(web_sys::RequestCredentials::SameOrigin);
    let response = js_fetch(&url, &init).await?;
    if !response.ok() {
        return Err(parse_error(response.status(), &response).await);
    }
    Ok(())
}

pub mod auth {
    use super::*;
    pub use deve_sub_contract::{
        AuthStatusResponse, CurrentUserResponse, LoginRequest, LoginResponse,
        LoginTwoFactorRequest, SetupAdminRequest, SetupAdminResponse,
    };

    pub async fn setup(username: &str, password: &str) -> Result<SetupAdminResponse, ApiError> {
        send(
            "POST",
            "/auth/setup",
            Some(&SetupAdminRequest {
                username: username.to_string(),
                password: password.to_string(),
            }),
        )
        .await
    }

    pub async fn login(username: &str, password: &str) -> Result<LoginResponse, ApiError> {
        send(
            "POST",
            "/auth/login",
            Some(&LoginRequest {
                username: username.to_string(),
                password: password.to_string(),
            }),
        )
        .await
    }

    pub async fn logout() -> Result<(), ApiError> {
        let init = RequestInit::new();
        init.set_method("POST");
        init.set_credentials(web_sys::RequestCredentials::SameOrigin);
        let response = js_fetch(&format!("{API_BASE}/auth/logout"), &init).await?;
        if !response.ok() {
            return Err(parse_error(response.status(), &response).await);
        }
        // The server confirms logout by status and returns an empty JSON object.
        Ok(())
    }

    pub async fn me() -> Result<CurrentUserResponse, ApiError> {
        get("/auth/me").await
    }

    pub async fn status() -> Result<AuthStatusResponse, ApiError> {
        get("/auth/status").await
    }

    pub async fn login_2fa(challenge_token: &str, code: &str) -> Result<LoginResponse, ApiError> {
        send(
            "POST",
            "/auth/login/2fa",
            Some(&LoginTwoFactorRequest {
                challenge_token: challenge_token.to_string(),
                code: code.to_string(),
            }),
        )
        .await
    }
}

async fn js_fetch(url: &str, init: &RequestInit) -> Result<Response, ApiError> {
    js_fetch_with_deadline(url, init, &request_deadline()).await
}

async fn js_fetch_with_deadline(
    url: &str,
    init: &RequestInit,
    deadline: &AbortSignal,
) -> Result<Response, ApiError> {
    let window = web_sys::window().ok_or(fetch_err("no global window"))?;
    // The same signal remains attached while the response body is consumed.
    init.set_signal(Some(deadline));
    let request = web_sys::Request::new_with_str_and_init(url, init)
        .map_err(|_| fetch_err("failed to construct request"))?;
    let promise = window.fetch_with_request(&request);
    let result = JsFuture::from(promise).await.map_err(|e| ApiError {
        status: 0,
        message: format!("{e:?}"),
    })?;
    result
        .dyn_into::<Response>()
        .map_err(|_| fetch_err("invalid response type"))
}

async fn response_json(response: &Response) -> Result<Value, ApiError> {
    let promise = response.text().map_err(|_| ApiError {
        status: response.status(),
        message: "failed to read response body".to_string(),
    })?;
    let result = JsFuture::from(promise).await.map_err(|e| ApiError {
        status: response.status(),
        message: format!("{e:?}"),
    })?;
    let text = js_sys::JsString::from(result)
        .as_string()
        .unwrap_or_default();
    if text.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|e| ApiError {
        status: response.status(),
        message: e.to_string(),
    })
}

async fn parse_error(status: u16, response: &Response) -> ApiError {
    let message = match response_json(response).await {
        Ok(value) => value
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("request failed")
            .to_owned(),
        Err(_) => format!("HTTP {status}"),
    };
    ApiError { status, message }
}
