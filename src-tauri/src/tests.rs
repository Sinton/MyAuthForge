use super::*;
use crate::auth::*;
use crate::auth_registry::*;
use crate::codex::*;
use crate::codex_classifier::*;
use crate::conversion::*;
use crate::conversion_plan::*;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{TimeZone, Utc};
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

fn fake_jwt(claims: Value) -> String {
    let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"none","typ":"JWT"}"#);
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap());
    format!("{header}.{payload}.")
}

fn token_json(email: &str, account_id: &str) -> Value {
    let access_token = fake_jwt(json!({
        "exp": 32_503_680_000_i64,
        AUTH_CLAIM_KEY: {
            "chatgpt_account_id": account_id,
            "chatgpt_plan_type": "team"
        }
    }));
    let id_token = fake_jwt(json!({
        "exp": 32_503_680_000_i64,
        "email": email
    }));
    json!({
        "type": "codex",
        "email": email,
        "expired": "2999-07-14 09:19:56 +0800",
        "id_token": id_token,
        "account_id": account_id,
        "access_token": access_token,
        "last_refresh": "2999-07-01T00:00:00Z"
    })
}

fn token_json_without_plan(email: &str, account_id: &str) -> Value {
    let access_token = fake_jwt(json!({
        "exp": 32_503_680_000_i64,
        AUTH_CLAIM_KEY: {
            "chatgpt_account_id": account_id
        }
    }));
    let id_token = fake_jwt(json!({
        "exp": 32_503_680_000_i64,
        "email": email
    }));
    json!({
        "type": "codex",
        "email": email,
        "expired": "2999-07-14 09:19:56 +0800",
        "id_token": id_token,
        "account_id": account_id,
        "access_token": access_token,
        "last_refresh": "2999-07-01T00:00:00Z"
    })
}

mod auth;
mod conversion;
mod filesystem;
mod inspection;
mod tasks;

fn start_mock_http_server(responses: Vec<String>) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for response in responses {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut buffer = [0_u8; 8192];
            let _ = std::io::Read::read(&mut stream, &mut buffer);
            let _ = std::io::Write::write_all(&mut stream, response.as_bytes());
        }
    });
    format!("http://{address}")
}

fn http_json_response(status_code: u16, body: &str) -> String {
    let status_text = match status_code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        _ => "OK",
    };
    format!(
            "HTTP/1.1 {status_code} {status_text}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
}
