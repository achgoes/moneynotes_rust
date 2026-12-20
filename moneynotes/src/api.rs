use gloo_net::http::{Method, RequestBuilder};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

const TOKEN_KEY: &str = "mn_token";

#[derive(Deserialize)]
struct ErrorResponse {
    error: String,
}

pub fn get_token() -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok()??;
    storage.get_item(TOKEN_KEY).ok().flatten().filter(|t| !t.is_empty())
}

pub fn set_token(token: &str) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok()).flatten() {
        let _ = storage.set_item(TOKEN_KEY, token);
    }
}

pub fn clear_token() {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok()).flatten() {
        let _ = storage.remove_item(TOKEN_KEY);
    }
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

async fn send_request<T: DeserializeOwned>(
    method: Method,
    url: &str,
    body_json: Option<String>,
) -> Result<T, String> {
    let mut builder = RequestBuilder::new(url).method(method);
    if let Some(tok) = get_token() {
        builder = builder.header("Authorization", &format!("Bearer {tok}"));
    }

    let req = if let Some(json_str) = body_json {
        builder
            .header("Content-Type", "application/json")
            .body(json_str)
            .map_err(|e| format!("Gagal membuat request: {e}"))?
    } else {
        builder.build().map_err(|e| format!("Gagal membuat request: {e}"))?
    };

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Koneksi ke server gagal: {e}"))?;

    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();

    if !(200..300).contains(&status) {
        if let Ok(err_obj) = serde_json::from_str::<ErrorResponse>(&text) {
            return Err(err_obj.error);
        }
        return Err(format!("Server mengembalikan error ({status})"));
    }

    serde_json::from_str::<T>(&text).map_err(|e| format!("Gagal membaca respons JSON: {e}"))
}

pub async fn api_get<T: DeserializeOwned>(url: &str) -> Result<T, String> {
    send_request(Method::GET, url, None).await
}

pub async fn api_post<B: Serialize, T: DeserializeOwned>(url: &str, body: &B) -> Result<T, String> {
    let json = serde_json::to_string(body).map_err(|e| format!("Serialisasi gagal: {e}"))?;
    send_request(Method::POST, url, Some(json)).await
}

pub async fn api_put<B: Serialize, T: DeserializeOwned>(url: &str, body: &B) -> Result<T, String> {
    let json = serde_json::to_string(body).map_err(|e| format!("Serialisasi gagal: {e}"))?;
    send_request(Method::PUT, url, Some(json)).await
}

pub async fn api_delete<T: DeserializeOwned>(url: &str) -> Result<T, String> {
    send_request(Method::DELETE, url, None).await
}
