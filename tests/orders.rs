use serde_json::{Value as V, json};
use socksfp::{config::Config, keys, now, store::*};
use std::sync::{Arc, Mutex};

fn demo(capacity: i64) -> Store {
    let s = Store::open(None, Config::default()).unwrap();
    s.write(&Actor::admin(),"POST",&["egresses"],json!({"name":"实验出口","interface":"test0","local_ip":"192.0.2.1","pool":"test","capacity":capacity}),None).unwrap();
    s
}
fn order(id: &str) -> V {
    json!({"user":{"external_id":"member","name":"周一"},"pool":"test","external_id":id,"quota_bytes":100,"expires_at":now()+86400})
}
#[test]
fn exclusive_race() {
    let s = Arc::new(Mutex::new(demo(1)));
    let threads: Vec<_> = (0..10)
        .map(|i| {
            let c = s.clone();
            std::thread::spawn(move || {
                c.lock()
                    .unwrap()
                    .write(
                        &Actor::admin(),
                        "POST",
                        &["subscriptions"],
                        order(&format!("O{i}")),
                        None,
                    )
                    .is_ok()
            })
        })
        .collect();
    assert_eq!(
        threads
            .into_iter()
            .map(|t| t.join().unwrap() as usize)
            .sum::<usize>(),
        1
    );
    let cat = s.lock().unwrap().catalog().unwrap();
    assert_eq!(cat["accounts"].as_array().unwrap().len(), 4);
}
#[test]
fn lifecycle() {
    let s = demo(2);
    let a = Actor::admin();
    let data = order("001");
    let o = s
        .write(&a, "POST", &["subscriptions"], data.clone(), Some("open"))
        .unwrap();
    let again = s
        .write(&a, "POST", &["subscriptions"], data, Some("open"))
        .unwrap();
    assert_eq!(o["accounts"], again["accounts"]);
    assert_eq!(again["replayed"], true);
    assert!(
        s.write(&a, "POST", &["subscriptions"], order("002"), Some("open"))
            .is_err()
    );
    let two = s
        .write(&a, "POST", &["subscriptions"], order("002"), None)
        .unwrap();
    assert_ne!(two["accounts"][0]["password"], o["accounts"][0]["password"]);
    let cmd = |action: &str, b: V, key: Option<&str>| {
        s.write(&a, "POST", &["subscriptions", "1", action], b, key)
    };
    cmd("suspend", json!({}), None).unwrap();
    for _ in 0..2 {
        cmd("renew", json!({"days":10}), Some("renew1")).unwrap();
        cmd("topup", json!({"bytes":42}), Some("topup1")).unwrap();
    }
    let cat = s.catalog().unwrap();
    assert_eq!(cat["users"].as_array().unwrap().len(), 1);
    let first = &cat["subscriptions"][1];
    assert_eq!(first["state"], "suspended");
    assert_eq!(first["limit_bytes"], 142);
    assert_eq!(
        number(first, "expires_at"),
        number(&o["subscription"], "expires_at") + 864000
    );
    assert_eq!(s.occupied(1).unwrap(), 2);
    cmd("release", json!({}), None).unwrap();
    assert!(s.credentials(1).is_err());
    assert_eq!(s.occupied(1).unwrap(), 1);
    assert!(
        !cat.to_string()
            .contains(string(&o["accounts"][0], "password"))
    );
    assert!(!format!("{:?}", s.events(None).unwrap()).contains("password"));
}
#[test]
fn import_is_atomic_and_keys_scoped() {
    let s = demo(1);
    assert!(
        s.write(
            &Actor::admin(),
            "POST",
            &["import"],
            json!({"orders":[order("1"),order("2")]}),
            None
        )
        .is_err()
    );
    assert!(s.catalog().unwrap()["users"].as_array().unwrap().is_empty());
    let key = s
        .write(
            &Actor::admin(),
            "POST",
            &["keys"],
            json!({"name":"read","scope":"read"}),
            None,
        )
        .unwrap();
    let token = string(&key["result"], "token");
    let actor = s.actor(token).unwrap();
    assert!(
        s.write(&actor, "POST", &["subscriptions"], order("1"), None)
            .is_err()
    );
    s.write(&Actor::admin(), "DELETE", &["keys", "1"], json!({}), None)
        .unwrap();
    assert!(s.actor(token).is_err());
    assert_ne!(keys::hash(token), keys::hash("demo"));
}

#[test]
fn preview_is_side_effect_free_and_preserves_usage() {
    let s = demo(2);
    let admin = Actor::admin();
    let mut req = order("original");
    req["carry_bytes"] = json!(45);
    req["legacy"] = json!({"username":"example","password":"test-only","profile":"apple"});
    let batch = json!({"orders":[req]});
    let before = s.events(None).unwrap();
    let result = s
        .write(&admin, "POST", &["import", "preview"], batch.clone(), None)
        .unwrap();
    assert_eq!(result["orders"][0]["egress_id"], 1);
    assert_eq!(s.events(None).unwrap(), before);
    assert!(!result.to_string().contains("test-only"));
    assert_eq!(s.occupied(1).unwrap(), 0);
    for _ in 0..2 {
        let result = s
            .write(
                &admin,
                "POST",
                &["import"],
                batch.clone(),
                Some("migration"),
            )
            .unwrap();
        assert_eq!(result["result"], json!([1]));
    }
    s.check_password("example", b"test-only").unwrap();
    let catalog = s.catalog().unwrap();
    assert_eq!(catalog["subscriptions"][0]["used_bytes"], 45);
    assert_eq!(catalog["egresses"][0]["used_bytes"], 0);
    assert_eq!(s.occupied(1).unwrap(), 1);
}
#[test]
fn stale_writes_never_override_a_correction() {
    let s = demo(2);
    let admin = Actor::admin();
    s.write(&admin, "POST", &["subscriptions"], order("original"), None)
        .unwrap();
    let update = |body| s.write(&admin, "PATCH", &["subscriptions", "1"], body, None);
    update(json!({"quota_bytes":300,"version":1})).unwrap();
    assert!(update(json!({"quota_bytes":400,"version":1})).is_err());
    assert_eq!(s.catalog().unwrap()["subscriptions"][0]["limit_bytes"], 300);
    assert!(
        s.write(
            &admin,
            "POST",
            &["subscriptions", "1", "renew"],
            json!({"days":5}),
            None
        )
        .is_err()
    );
    assert!(
        s.write(&admin, "DELETE", &["egresses", "1"], json!({}), None)
            .is_err()
    );
    assert!(
        s.write(&admin, "DELETE", &["users", "1"], json!({}), None)
            .is_err()
    );
}
#[test]
fn wrong_mode_does_not_consume_a_slot() {
    let s = demo(1);
    let mut o = order("bad");
    o["mode"] = json!("shared");
    assert!(
        s.write(&Actor::admin(), "POST", &["subscriptions"], o, None)
            .is_err()
    );
    assert_eq!(s.occupied(1).unwrap(), 0);
}
#[test]
fn month_and_leap_year_boundaries_are_utc() {
    use socksfp::traffic::period;
    let stamp = |s: &str| chrono::DateTime::parse_from_rfc3339(s).unwrap().timestamp();
    assert_eq!(
        period("monthly", stamp("2024-02-29T23:59:59Z")),
        stamp("2024-02-01T00:00:00Z")
    );
    assert_eq!(
        period("daily", stamp("2024-03-01T00:00:01Z")),
        stamp("2024-03-01T00:00:00Z")
    );
    assert_eq!(period("never", now()), 0);
}

#[tokio::test]
async fn shared_egress_caps_distinct_subscriptions_and_all_credentials() {
    let s = demo(2);
    let a = Actor::admin();
    s.write(
        &a,
        "PATCH",
        &["egresses", "1"],
        json!({"quota_bytes":125}),
        None,
    )
    .unwrap();
    let mut tasks = vec![];
    let mut sessions = vec![];
    for i in 0..2 {
        let o = s
            .write(&a, "POST", &["subscriptions"], order(&i.to_string()), None)
            .unwrap();
        for acc in o["accounts"].as_array().unwrap() {
            let (_, _, lease) = s
                .admit(
                    string(acc, "username"),
                    string(acc, "password").as_bytes(),
                    "127.0.0.1".parse().unwrap(),
                    false,
                )
                .unwrap();
            sessions.push(lease)
        }
    }
    for lease in sessions {
        tasks.push(tokio::spawn(async move {
            lease.take(0, 30, false).await.unwrap_or(0)
        }));
    }
    let mut transferred = 0;
    for t in tasks {
        transferred += t.await.unwrap();
    }
    assert_eq!(transferred, 125);
    s.flush().unwrap();
    let cat = s.catalog().unwrap();
    assert_eq!(cat["egresses"][0]["state"], "exhausted");
    assert_eq!(number(&cat["egresses"][0], "used_bytes"), 125);
    for sub in cat["subscriptions"].as_array().unwrap() {
        assert!(number(sub, "used_bytes") <= 100);
    }
    s.evaluate().unwrap();
    let events = s.events(None).unwrap();
    s.evaluate().unwrap();
    assert_eq!(events, s.events(None).unwrap(), "no duplicate transitions");
}

#[test]
fn released_subscription_does_not_reveal_rotated_passwords_on_retry() {
    let s = demo(1);
    let a = Actor::admin();
    let o = order("retry");
    let run = || {
        s.write(&a, "POST", &["subscriptions"], o.clone(), Some("order-key"))
            .unwrap()
    };
    let original = run();
    s.write(
        &a,
        "POST",
        &["subscriptions", "1", "rotate"],
        json!({}),
        None,
    )
    .unwrap();
    let retried = run();
    assert_ne!(
        original["accounts"][0]["password"],
        retried["accounts"][0]["password"]
    );
    s.write(
        &a,
        "POST",
        &["subscriptions", "1", "release"],
        json!({}),
        None,
    )
    .unwrap();
    assert!(run().get("accounts").is_none());
    let db_result: String =
        s.db.query_row(
            "SELECT result FROM idempotency WHERE key='order-key'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!db_result.contains("accounts"));
}
