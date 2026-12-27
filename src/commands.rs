use crate::{catalog::parse_id, keys, now, store::*, traffic::period};
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use serde_json::{Value as V, json};

fn positive(b: &V, field: &str, max: i64) -> Result<i64> {
    let n = number(b, field);
    if !(1..=max).contains(&n) {
        return invalid(&format!("{field} 必须是 1 至 {max} 的整数"));
    }
    Ok(n)
}
pub fn denied<T>() -> Result<T> {
    Err(Problem(403, "该令牌没有此操作权限".into()).into())
}

impl Store {
    pub fn write(
        &self,
        actor: &Actor,
        method: &str,
        path: &[&str],
        b: V,
        key: Option<&str>,
    ) -> Result<V> {
        if !actor.can_write() {
            return denied();
        }
        if !actor.is_admin()
            && !matches!(
                path.first(),
                Some(&"users" | &"subscriptions" | &"accounts")
            )
        {
            return denied();
        }
        if !b.is_object() {
            return invalid("请求体必须是 JSON 对象");
        }
        if matches!(path, ["subscriptions", _, "renew" | "topup"]) && key.is_none() {
            return invalid("请提供 Idempotency-Key");
        }
        self.flush()?;
        let tx = self.db.unchecked_transaction()?;
        if method == "POST" && path == ["import", "preview"] {
            let (_, _, _, ids) = self.change(actor, "POST", &["import"], &b)?;
            let mut preview = vec![];
            for i in ids.as_array().unwrap() {
                let raw = item(&tx, "subscriptions", i.as_i64().unwrap())?;
                let user = item(&tx, "users", number(&raw, "user_id"))?;
                let exit = item(&tx, "egresses", number(&raw, "egress_id"))?;
                preview.push(json!({"name":raw["name"],"user":user["name"],"egress":exit["name"],"egress_id":id(&exit),"carry_bytes":raw["carry_bytes"]}));
            }
            tx.rollback()?;
            return Ok(json!({"orders":preview}));
        }
        let digest = keys::hash(json!([method, path, b]).to_string());
        if let Some(k) = key {
            if k.is_empty() || k.len() > 160 {
                return invalid("幂等键长度应为 1–160 字节");
            }
            let prev: Option<(Vec<u8>, String)> = tx
                .query_row(
                    "SELECT digest,result FROM idempotency WHERE key=?",
                    [k],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((hash, result)) = prev {
                if hash != digest {
                    return Err(Problem(409, "该幂等键已用于不同的请求".into()).into());
                }
                let mut result: V = serde_json::from_str(&result)?;
                result["replayed"] = json!(true);
                return self.enrich(path, result);
            }
        }
        let (kind, i, affected, extra) = self.change(actor, method, path, &b)?;
        self.event(&actor.name,&kind,i,json!({"external_id":b["external_id"],"fields":b.as_object().unwrap().keys().collect::<Vec<_>>()}))?;
        let mut outcome = json!({"id":i,"event":kind,"replayed":false});
        if path == ["import"] {
            outcome["result"] = extra.clone();
        }
        if let Some(k) = key {
            tx.execute(
                "INSERT INTO idempotency VALUES(?,?,?,?)",
                params![k, digest, outcome.to_string(), now()],
            )?;
        }
        if !extra.is_null() {
            outcome["result"] = extra;
        }
        let result = self.enrich(path, outcome)?;
        tx.commit()?;
        if let Some(field) = affected {
            self.live.lock().unwrap().stop(field, i);
        }
        Ok(result)
    }
    fn enrich(&self, path: &[&str], mut outcome: V) -> Result<V> {
        // Re-fetch current credentials rather than persisting passwords in a
        // replay cache. A released subscription never returns credentials.
        if path == ["subscriptions"] {
            let i = id(&outcome);
            let s = item(&self.db, "subscriptions", i)?;
            if s["released_at"].is_null() {
                outcome["accounts"] = json!(self.credentials(i)?);
            }
            outcome["subscription"] = s;
            outcome["listen"] = json!(self.cfg.listen);
            outcome["advertised"] = json!(self.cfg.advertised);
        }
        Ok(outcome)
    }
    fn change(
        &self,
        actor: &Actor,
        method: &str,
        path: &[&str],
        b: &V,
    ) -> Result<(String, i64, Option<&'static str>, V)> {
        let db = &self.db;
        let t = now();
        let mut extra = V::Null;
        let mut stop = None;
        let (kind, i) = match (method, path) {
            ("POST", ["users"]) => ("user.created", self.save("users", None, b, None)?),
            ("POST", ["egresses"]) => ("egress.created", self.save("egresses", None, b, None)?),
            ("POST", ["subscriptions"]) => ("subscription.created", self.provision(b.clone())?),
            ("POST", ["import"]) => {
                let orders = b["orders"]
                    .as_array()
                    .ok_or_else(|| Problem(422, "请提供 orders 数组".into()))?;
                if !(1..=200).contains(&orders.len()) {
                    return invalid("每批导入 1–200 个订单");
                }
                let mut ids = vec![];
                for (index, o) in orders.iter().enumerate() {
                    let i = self.provision(o.clone()).map_err(|e| {
                        Problem(
                            422,
                            format!(
                                "第 {} 行无法分配：{}",
                                index + 1,
                                e.downcast_ref::<Problem>()
                                    .map(|p| p.1.as_str())
                                    .unwrap_or("请检查重复字段或容量")
                            ),
                        )
                    })?;
                    self.event(
                        &actor.name,
                        "subscription.created",
                        i,
                        json!({"external_id":o["external_id"]}),
                    )?;
                    ids.push(i);
                }
                extra = json!(ids);
                ("import.completed", 0)
            }
            ("PATCH", [table @ ("egresses" | "users" | "subscriptions"), key]) => {
                let i = parse_id(key)?;
                let (kind, field) = match *table {
                    "users" => ("user.updated", "user_id"),
                    "egresses" => ("egress.updated", "egress_id"),
                    _ => ("subscription.updated", "subscription_id"),
                };
                self.save(table, Some(i), b, None)?;
                if b.as_object().unwrap().keys().any(|k| {
                    !matches!(
                        k.as_str(),
                        "version"
                            | "name"
                            | "note"
                            | "external_id"
                            | "pool"
                            | "metadata"
                            | "capacity"
                    )
                }) {
                    stop = Some(field);
                }
                (kind, i)
            }
            ("DELETE", [table @ ("users" | "egresses"), key]) => {
                let i = parse_id(key)?;
                if db.execute(&format!("DELETE FROM {table} WHERE id=?"), [i])? == 0 {
                    return Err(missing());
                }
                (
                    if *table == "users" {
                        "user.deleted"
                    } else {
                        "egress.deleted"
                    },
                    i,
                )
            }
            ("POST", ["subscriptions", key, action]) => {
                let i = parse_id(key)?;
                let sub = item(db, "subscriptions", i)?;
                if !sub["released_at"].is_null() {
                    return invalid("订阅已经释放");
                }
                if b.get("version").is_some() && b["version"] != sub["version"] {
                    return Err(Problem(409, "订阅已更新，请刷新后重试".into()).into());
                }
                let name = match *action {
                    "renew" => {
                        let days = positive(b, "days", 36500)?;
                        let old = number(&sub, "expires_at");
                        if old == 0 {
                            return invalid("永久订阅无需续期");
                        }
                        let until = t.max(old) + days * 86400;
                        if until > 253402300799 {
                            return invalid("到期时间超出范围");
                        }
                        db.execute(
                            "UPDATE subscriptions SET expires_at=? WHERE id=?",
                            [until, i],
                        )?;
                        "subscription.renewed"
                    }
                    "topup" => {
                        if number(&sub, "quota_bytes") == 0 {
                            return invalid("不限额订阅无需加量");
                        }
                        let n = positive(b, "bytes", 1_000_000_000_000_000)?;
                        let p = period(string(&sub, "cycle"), t);
                        db.execute("INSERT INTO credits VALUES(?,?,?) ON CONFLICT(subscription_id,period) DO UPDATE SET bytes=bytes+excluded.bytes",params![i,p,n])?;
                        if db.query_row(
                            "SELECT bytes FROM credits WHERE subscription_id=? AND period=?",
                            [i, p],
                            |r| r.get::<_, i64>(0),
                        )? > 9_000_000_000_000_000 - number(&sub, "quota_bytes")
                        {
                            return invalid("超出可用额度范围");
                        }
                        "subscription.topped_up"
                    }
                    "resume" | "suspend" => {
                        db.execute(
                            "UPDATE subscriptions SET enabled=? WHERE id=?",
                            params![*action == "resume", i],
                        )?;
                        if *action == "resume" {
                            "subscription.resumed"
                        } else {
                            "subscription.suspended"
                        }
                    }
                    "release" => {
                        db.execute(
                            "UPDATE subscriptions SET released_at=?,enabled=0 WHERE id=?",
                            [t, i],
                        )?;
                        db.execute("UPDATE accounts SET enabled=0,version=version+1 WHERE subscription_id=?",[i])?;
                        "subscription.released"
                    }
                    "transfer" => {
                        let e = self.choose(b)?;
                        db.execute("UPDATE subscriptions SET egress_id=? WHERE id=?", [e, i])?;
                        "subscription.transferred"
                    }
                    "rotate" => {
                        for a in rows(
                            db,
                            "SELECT id,username FROM accounts WHERE subscription_id=?",
                            [i],
                        )? {
                            self.rotate(id(&a), string(&a, "username"))?;
                        }
                        "subscription.rotated"
                    }
                    _ => return Err(missing()),
                };
                db.execute(
                    "UPDATE subscriptions SET updated_at=?,version=version+1 WHERE id=?",
                    [t, i],
                )?;
                stop = Some("subscription_id");
                (name, i)
            }
            ("POST", ["accounts", key, action]) => {
                let i = parse_id(key)?;
                let a = item(db, "accounts", i)?;
                if !item(db, "subscriptions", number(&a, "subscription_id"))?["released_at"]
                    .is_null()
                {
                    return invalid("订阅已经释放");
                }
                let name = match *action {
                    "rotate" => {
                        self.rotate(i, string(&a, "username"))?;
                        "account.rotated"
                    }
                    "enable" | "disable" => {
                        db.execute(
                            "UPDATE accounts SET enabled=?,version=version+1 WHERE id=?",
                            params![*action == "enable", i],
                        )?;
                        if *action == "enable" {
                            "account.enabled"
                        } else {
                            "account.disabled"
                        }
                    }
                    _ => return Err(missing()),
                };
                stop = Some("account_id");
                (name, i)
            }
            ("DELETE", ["connections", key]) => {
                let i = parse_id(key)?;
                self.live.lock().unwrap().disconnect(i as u64)?;
                ("connection.closed", i)
            }
            ("POST", ["keys"]) => {
                let token = keys::token::<32>();
                let name = string(b, "name").trim();
                let scope = string(b, "scope");
                if name.is_empty() || name.len() > 120 || !matches!(scope, "read" | "operator") {
                    return invalid("请检查名称和密钥权限");
                }
                db.execute(
                    "INSERT INTO api_keys(name,scope,digest,created_at) VALUES(?,?,?,?)",
                    params![name, scope, keys::hash(&token), t],
                )?;
                extra = json!({"token":token});
                ("key.created", db.last_insert_rowid())
            }
            ("DELETE", ["keys", key]) => {
                let i = parse_id(key)?;
                if db.execute("DELETE FROM api_keys WHERE id=?", [i])? == 0 {
                    return Err(missing());
                }
                ("key.revoked", i)
            }
            ("POST", ["events", key, "retry"]) => {
                if self.cfg.webhook.is_none() {
                    return invalid("未配置 Webhook");
                }
                let i = parse_id(key)?;
                if db.execute(
                    "UPDATE events SET delivery='pending',attempts=0,next_attempt=0 WHERE id=?",
                    [i],
                )? == 0
                {
                    return Err(missing());
                }
                ("event.retried", i)
            }
            _ => return Err(missing()),
        };
        Ok((kind.to_string(), i, stop, extra))
    }
    fn rotate(&self, i: i64, name: &str) -> Result<()> {
        self.db.execute(
            "UPDATE accounts SET secret=?,version=version+1 WHERE id=?",
            params![self.vault.seal(name, &keys::token::<18>())?, i],
        )?;
        Ok(())
    }
}
