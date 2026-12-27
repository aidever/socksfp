use crate::{
    Node, now,
    store::{Problem, Store, number},
};
use anyhow::Result;
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{any, get},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ring::hmac;
use serde_json::{Value as V, json};
use std::{collections::HashMap, time::Duration};
type Params = HashMap<String, String>;

pub fn router(db: Node, web: bool, demo: bool) -> Router {
    let mut app = Router::new()
        .route("/api/v1/{*path}", any(handle))
        .route("/metrics", get(metrics))
        .route(
            "/mode.json",
            get(move || async move { Json(json!({"demo":demo})) }),
        )
        .route(
            "/openapi.json",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "application/json")],
                    include_str!("../docs/openapi.json"),
                )
            }),
        );
    #[cfg(not(console))]
    if web {
        app = app.route(
            "/",
            get(|| async {
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Build the embedded UI first: make web && cargo build",
                )
            }),
        );
    }
    #[cfg(console)]
    if web {
        app = app
            .route(
                "/",
                get(|| async { axum::response::Html(include_str!("../web/dist/index.html")) }),
            )
            .route(
                "/console.js",
                get(|| async {
                    (
                        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                        include_bytes!("../web/dist/console.js").as_slice(),
                    )
                }),
            )
            .route(
                "/console.css",
                get(|| async {
                    (
                        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                        include_str!("../web/dist/console.css"),
                    )
                }),
            );
    }
    app.with_state(db).layer(DefaultBodyLimit::max(512*1024))
        .layer(axum::middleware::map_response(|mut resp:Response|async move{
            let h=resp.headers_mut();
            h.insert(header::CACHE_CONTROL,"no-store".parse().unwrap());
            h.insert(header::CONTENT_SECURITY_POLICY,"default-src 'self'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; img-src 'self' data:; style-src 'self' 'unsafe-inline'".parse().unwrap());
            h.insert(header::X_CONTENT_TYPE_OPTIONS,"nosniff".parse().unwrap());
            h.insert(header::REFERRER_POLICY,"no-referrer".parse().unwrap());
            resp
        }))
}
fn bearer(h: &HeaderMap) -> String {
    h.get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok()?.strip_prefix("Bearer "))
        .unwrap_or_default()
        .into()
}
async fn handle(
    State(node): State<Node>,
    Path(path): Path<String>,
    Query(q): Query<Params>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let token = bearer(&headers);
    let out = node
        .run(move |db| {
            let actor = db.actor(&token)?;
            let parts = path.split('/').collect::<Vec<_>>();
            if method == Method::GET {
                return db.query(&actor, &parts, &q);
            }
            let data = if body.is_empty() {
                json!({})
            } else {
                serde_json::from_slice(&body).map_err(|_| Problem(400, "无效的 JSON".into()))?
            };
            let key = headers
                .get("idempotency-key")
                .map(|v| v.to_str().map_err(|_| Problem(400, "无效幂等键".into())))
                .transpose()?;
            db.write(&actor, method.as_str(), &parts, data, key)
        })
        .await;
    match out {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(e),
    }
}
fn error(e: anyhow::Error) -> Response {
    let (code, msg) = if let Some(p) = e.downcast_ref::<Problem>() {
        (p.0, p.1.clone())
    } else if let Some(rusqlite::Error::SqliteFailure(e, _)) = e.downcast_ref::<rusqlite::Error>()
        && e.code == rusqlite::ErrorCode::ConstraintViolation
    {
        (409, "资源冲突，请检查重复标识、现有订阅或出口容量".into())
    } else {
        eprintln!("management: {e}");
        (500, "节点处理失败，请检查服务日志".into())
    };
    (
        StatusCode::from_u16(code).unwrap(),
        Json(json!({"error":msg})),
    )
        .into_response()
}
async fn metrics(State(node): State<Node>, h: HeaderMap) -> Response {
    let token = bearer(&h);
    let r = node
        .run(move |s| {
            s.actor(&token)?;
            s.flush()?;
            let mut text = String::new();
            for t in ["users", "subscriptions", "egresses", "accounts"] {
                let count: i64 =
                    s.db.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))?;
                text.push_str(&format!("socksfp_{t} {count}\n"));
            }
            let n = s.live.lock().unwrap().list().as_array().unwrap().len();
            text.push_str(&format!("socksfp_connections {n}\n"));
            for d in ["up", "down"] {
                let b: i64 = s.db.query_row(
                    &format!("SELECT coalesce(sum({d}),0) FROM traffic"),
                    [],
                    |r| r.get(0),
                )?;
                text.push_str(&format!("socksfp_{d}_bytes_total {b}\n"));
            }
            Ok(text)
        })
        .await;
    match r {
        Ok(v) => v.into_response(),
        Err(e) => error(e),
    }
}

fn outbox(s: &Store) -> Result<Vec<V>> {
    crate::store::rows(
        &s.db,
        "SELECT id,at,actor,kind,resource_id,data,attempts FROM events WHERE delivery='pending' AND next_attempt<=? ORDER BY id LIMIT 20",
        [now()],
    )
}
pub async fn webhooks(node: Node, url: String, secret: String) -> Result<()> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(6))
        .build()?;
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret.trim().as_bytes());
    loop {
        let batch = node.run(outbox).await?;
        if batch.is_empty() {
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        }
        for mut event in batch {
            let id = number(&event, "id");
            let attempt = number(&event, "attempts") + 1;
            event.as_object_mut().unwrap().remove("attempts");
            let ts = now();
            let body = event.to_string();
            let signature =
                B64.encode(hmac::sign(&key, format!("{ts}.{body}").as_bytes()).as_ref());
            let ok = client
                .post(&url)
                .header("content-type", "application/json")
                .header("x-socksfp-timestamp", ts.to_string())
                .header("x-socksfp-signature", signature)
                .body(body)
                .send()
                .await
                .is_ok_and(|res| res.status().is_success());
            node.run(move |s| {
                let status = if ok {
                    "delivered"
                } else if attempt >= 10 {
                    "failed"
                } else {
                    "pending"
                };
                s.db.execute(
                    "UPDATE events SET delivery=?,attempts=?,next_attempt=? WHERE id=?",
                    rusqlite::params![status, attempt, now() + (1 << attempt.min(10)), id],
                )?;
                Ok(())
            })
            .await?;
        }
    }
}
