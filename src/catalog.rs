use crate::{config::addresses, now, store::*, traffic::period};
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use serde_json::{Value as V, json};
use std::collections::HashMap;

impl Store {
    pub fn catalog(&self) -> Result<V> {
        let nics = addresses();
        let users = rows(&self.db, "SELECT * FROM users ORDER BY id DESC", [])?;
        let mut exits = vec![];
        for v in rows(&self.db, "SELECT * FROM egresses ORDER BY id DESC", [])? {
            exits.push(self.exit(v, &nics)?);
        }
        let user_map = users.iter().map(|u| (id(u), u)).collect::<HashMap<_, _>>();
        let exit_map = exits.iter().map(|e| (id(e), e)).collect::<HashMap<_, _>>();
        let mut subs = vec![];
        for v in rows(&self.db, "SELECT * FROM subscriptions ORDER BY id DESC", [])? {
            let user = user_map[&number(&v, "user_id")];
            let exit = exit_map[&number(&v, "egress_id")];
            subs.push(self.subscription(v, exit, user)?);
        }
        let accounts = rows(
            &self.db,
            "SELECT a.id,a.subscription_id,a.profile,a.username,a.enabled,a.version,coalesce(sum(t.up),0) up,coalesce(sum(t.down),0) down FROM accounts a LEFT JOIN traffic t ON a.id=t.account_id GROUP BY a.id ORDER BY a.id",
            [],
        )?;
        Ok(json!({"users":users,"egresses":exits,"subscriptions":subs,"accounts":accounts}))
    }
    pub fn history(&self, hours: i64) -> Result<Vec<V>> {
        rows(
            &self.db,
            "SELECT hour,sum(up) AS up,sum(down) AS down FROM traffic WHERE hour>=? GROUP BY hour ORDER BY hour",
            [(now() / 3600 - hours.clamp(1, 24 * 366) + 1) * 3600],
        )
    }
    pub fn events(&self, after: Option<i64>) -> Result<Vec<V>> {
        match after {
            Some(n) => rows(
                &self.db,
                "SELECT * FROM events WHERE id>? ORDER BY id LIMIT 200",
                [n],
            ),
            None => rows(
                &self.db,
                "SELECT * FROM events ORDER BY id DESC LIMIT 100",
                [],
            ),
        }
    }
    pub fn health(&self) -> V {
        let live = self.live.lock().unwrap();
        let rmem = std::fs::read_to_string("/proc/sys/net/ipv4/tcp_rmem")
            .ok()
            .and_then(|s| s.split_whitespace().nth(2)?.parse::<u64>().ok());
        json!({"version":env!("CARGO_PKG_VERSION"),"time":now(),"demo":self.demo,
            "meter_ok":!live.failed,"profiles":self.cfg.profiles,"hooks":self.profiles.stats(),"tcp_rmem":rmem,
            "listen":self.cfg.listen,"advertised":self.cfg.advertised,"max_sessions":self.cfg.max_sessions,
            "webhook":self.cfg.webhook.is_some(),"addresses":if self.demo{vec![]}else{addresses()}})
    }
    pub fn query(&self, actor: &Actor, path: &[&str], q: &HashMap<String, String>) -> Result<V> {
        // Health remains readable even if the last accounting write failed.
        if path == ["system", "health"] {
            return Ok(self.health());
        }
        self.flush()?;
        match path {
            ["keys"] if !actor.is_admin() => crate::commands::denied(),
            ["subscriptions", _, "credentials"] if !actor.can_write() => crate::commands::denied(),
            ["connections"] => Ok(self.live.lock().unwrap().list()),
            ["events"] => Ok(json!(
                self.events(q.get("after").and_then(|s| s.parse().ok()))?
            )),
            ["traffic"] => Ok(json!(
                self.history(q.get("hours").and_then(|s| s.parse().ok()).unwrap_or(720))?
            )),
            ["keys"] if actor.is_admin() => Ok(json!(rows(
                &self.db,
                "SELECT id,name,scope,created_at FROM api_keys ORDER BY id DESC",
                []
            )?)),
            ["subscriptions", s, "credentials"] if actor.can_write() => {
                let i = parse_id(s)?;
                let accs = self.credentials(i)?;
                self.event(&actor.name, "credentials.viewed", i, json!({}))?;
                Ok(
                    json!({"accounts":accs,"listen":self.cfg.listen,"advertised":self.cfg.advertised}),
                )
            }
            ["snapshot"] => {
                let mut v = self.catalog()?;
                v["health"] = self.health();
                v["connections"] = self.live.lock().unwrap().list();
                v["traffic"] = json!(self.history(720)?);
                v["events"] = json!(self.events(None)?);
                v["scope"] = json!(actor.scope);
                if actor.is_admin() {
                    v["keys"] = self.query(actor, &["keys"], q)?;
                }
                Ok(v)
            }
            ["system", "capacity"] | ["egresses", "available"] => {
                let mut v = self.catalog()?;
                let free: Vec<_> = v["egresses"]
                    .as_array_mut()
                    .unwrap()
                    .drain(..)
                    .filter(|x| x["state"] == "available")
                    .collect();
                if path[0] == "system" {
                    return Ok(
                        json!({"free_slots":free.iter().map(|e|number(e,"capacity")-number(e,"occupied")).sum::<i64>(),"available":free.len()}),
                    );
                }
                Ok(json!(free))
            }
            [
                table @ ("subscriptions" | "egresses" | "users" | "accounts"),
                rest @ ..,
            ] => {
                let cat = self.catalog()?;
                let list = cat[*table].as_array().unwrap();
                match rest {
                    [] => Ok(json!(
                        list.iter()
                            .filter(|o| q.get("external_id").is_none_or(|e| o["external_id"] == *e))
                            .collect::<Vec<_>>()
                    )),
                    [i] | [i, "usage"] => {
                        let key = parse_id(i)?;
                        list.iter()
                            .find(|o| id(o) == key)
                            .cloned()
                            .ok_or_else(missing)
                    }
                    _ => Err(missing()),
                }
            }
            _ => Err(missing()),
        }
    }
    pub fn evaluate(&self) -> Result<()> {
        self.flush()?;
        let tx = self.db.unchecked_transaction()?;
        let nics = addresses();
        for e in rows(&tx, "SELECT * FROM egresses", [])? {
            let v = self.exit(e, &nics)?;
            let state = if v["state"] == "disabled" {
                "disabled"
            } else if v["state"] == "offline" {
                "offline"
            } else if exhausted(&v) {
                "exhausted"
            } else {
                "online"
            };
            if state != "online" {
                self.live.lock().unwrap().stop("egress_id", id(&v));
            }
            self.transition("egress", id(&v), state, number(&v, "period"))?;
        }
        for mut s in rows(
            &tx,
            "SELECT * FROM subscriptions WHERE released_at IS NULL",
            [],
        )? {
            self.usage("subscriptions", &mut s)?;
            if exhausted(&s) {
                self.live.lock().unwrap().stop("subscription_id", id(&s));
            }
            let t = number(&s, "expires_at");
            let expiry = if t == 0 {
                "permanent"
            } else if t <= now() {
                "expired"
            } else if t - now() <= 3 * 86400 {
                "expiring"
            } else {
                "active"
            };
            let usage = if exhausted(&s) {
                "exhausted"
            } else if number(&s, "limit_bytes") > 0
                && number(&s, "used_bytes") as f64 >= number(&s, "limit_bytes") as f64 * 0.9
            {
                "warning"
            } else {
                "normal"
            };
            self.transition("subscription", id(&s), expiry, 0)?;
            self.transition("quota", id(&s), usage, period(string(&s, "cycle"), now()))?;
        }
        tx.commit()?;
        Ok(())
    }
    fn transition(&self, kind: &str, i: i64, state: &str, period: i64) -> Result<()> {
        let key = format!("{kind}/{i}");
        let last: Option<(String, i64)> = self
            .db
            .query_row(
                "SELECT state,period FROM transitions WHERE resource=?",
                [&key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((prev, p)) = &last {
            if prev == state && *p == period {
                return Ok(());
            }
            if kind == "quota" && *p != period {
                self.event("node", "quota.reset", i, json!({"period":period}))?;
            }
        }
        self.db.execute(
            "INSERT OR REPLACE INTO transitions VALUES(?,?,?)",
            params![key, state, period],
        )?;
        if matches!(
            state,
            "offline" | "expiring" | "expired" | "warning" | "exhausted"
        ) || (state == "online" && last.is_some())
        {
            self.event(
                "node",
                &format!("{kind}.{state}"),
                i,
                json!({"period":period}),
            )?;
        }
        Ok(())
    }
}
pub fn parse_id(v: &str) -> Result<i64> {
    v.parse::<i64>().ok().filter(|&i| i > 0).ok_or_else(missing)
}
