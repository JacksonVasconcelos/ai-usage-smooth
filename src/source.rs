//! Where a report comes from.

use std::time::Duration;

use serde_json::Value;

use crate::config::{Config, Source, Web};

const LOCAL_TIMEOUT: Duration = Duration::from_secs(180);
const WEB_TIMEOUT: Duration = Duration::from_secs(30);

pub fn collect(cfg: &Config) -> crate::Result<Value> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime.block_on(async {
        match cfg.source {
            Source::Local => {
                // It has its own cache and waits after HTTP 429, both shared with the tray and the TUI.
                let text = tokio::time::timeout(LOCAL_TIMEOUT, ai_usagebar::report::collect_json())
                    .await
                    .map_err(|_| "the providers took too long".to_string())??;
                serde_json::from_str(&text).map_err(|e| e.to_string())
            }
            Source::Web => web(&cfg.web).await,
        }
    })
}

async fn web(cfg: &Web) -> crate::Result<Value> {
    let token = cfg.token()?;
    let url = format!("{}/api/usage", cfg.url.trim_end_matches('/'));
    let client = reqwest::Client::builder()
        .timeout(WEB_TIMEOUT)
        // The token goes to the address in the settings and nowhere else.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let r = client
        .get(&url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("cannot reach {url}: {}", e.without_url()))?;
    if r.status() == 401 {
        return Err(format!("{url} does not accept the token"));
    }
    if !r.status().is_success() {
        return Err(format!("{url} answered {}", r.status()));
    }
    let text = r.text().await.map_err(|e| e.without_url().to_string())?;
    unwrap(serde_json::from_str(&text).map_err(|e| format!("{url}: {e}"))?)
}

/// ai-usage-web wraps the report with facts about the server.
fn unwrap(mut v: Value) -> crate::Result<Value> {
    match v.get_mut("report").map(Value::take) {
        Some(r) if r.is_object() => Ok(r),
        _ => Err(match v.get("server_error").and_then(Value::as_str) {
            Some(e) => format!("the server has no report: {e}"),
            None => "the server has no report yet".into(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{Read, Write};

    #[test]
    fn takes_the_report_out() {
        let v = unwrap(json!({"report": {"entries": []}, "server_error": null})).unwrap();
        assert!(v["entries"].is_array());
        let e = unwrap(json!({"report": null, "server_error": "boom"})).unwrap_err();
        assert!(e.contains("boom"));
        assert!(unwrap(json!([])).is_err());
    }

    /// Answers once, and returns what it was asked.
    fn serve(answer: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", l.local_addr().unwrap());
        let asked = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0; 2048];
            let n = s.read(&mut buf).unwrap();
            s.write_all(answer.as_bytes()).unwrap();
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });
        (url, asked)
    }
    fn ask(url: String) -> crate::Result<Value> {
        let file = std::env::temp_dir().join(format!("aius-token-{}", url.replace([':', '/'], "")));
        std::fs::write(&file, "secret-token").unwrap();
        let web = Web {
            url,
            token_file: Some(file.clone()),
        };
        let r = collect(&Config {
            source: Source::Web,
            web,
            ..Default::default()
        });
        std::fs::remove_file(file).unwrap();
        r
    }

    #[test]
    fn sends_the_token_and_follows_nobody() {
        let ok = "HTTP/1.1 200 OK\r\nContent-Length: 25\r\nConnection: close\r\n\r\n{\"report\":{\"entries\":[]}}";
        let (url, asked) = serve(ok);
        assert!(ask(url).is_ok());
        let asked = asked.join().unwrap().to_lowercase();
        assert!(asked.starts_with("get /api/usage ") && asked.contains("bearer secret-token"));

        let away = "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let (url, _) = serve(away);
        assert!(ask(url).unwrap_err().contains("302"));

        let no = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let (url, _) = serve(no);
        let e = ask(url).unwrap_err();
        assert!(e.contains("token") && !e.contains("secret-token"));
    }
}
