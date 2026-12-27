//! Live accounting is shared across all four credentials and all subscriptions
//! on an egress. The DB worker is the only consumer of pending increments.
use crate::{now, store::invalid};
use anyhow::Result;
use chrono::{Datelike, Utc};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::watch;

pub type Shared = Arc<Mutex<Live>>;
pub fn period(cycle: &str, t: i64) -> i64 {
    let day = t.div_euclid(86400) * 86400;
    match cycle {
        "daily" => day,
        "monthly" => {
            day - i64::from(
                chrono::DateTime::<Utc>::from_timestamp(day, 0)
                    .unwrap()
                    .day0(),
            ) * 86400
        }
        _ => 0,
    }
}
#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub enum Key {
    Subscription(i64),
    Egress(i64),
}
#[derive(Clone)]
pub struct Limit {
    key: Key,
    cycle: String,
    start: i64,
    quota: i64,
    initial: i64,
    rates: [i64; 2],
    max: i64,
}
impl Limit {
    pub fn from(key: Key, v: &Value) -> Self {
        let value = |k: &str| v[k].as_i64().unwrap_or(0);
        Self {
            key,
            cycle: v["cycle"].as_str().unwrap().into(),
            start: value("period"),
            quota: value("limit_bytes"),
            initial: value("used_bytes"),
            rates: [value("up_mbps") * 125000, value("down_mbps") * 125000],
            max: value("max_connections"),
        }
    }
}

#[derive(Default)]
struct Meter {
    count: i64,
    start: i64,
    used: i64,
    next: [Option<Instant>; 2],
}
#[derive(Default)]
pub struct Live {
    next_id: u64,
    sessions: HashMap<u64, Session>,
    meters: HashMap<Key, Meter>,
    pending: HashMap<(i64, i64, i64, i64), [i64; 2]>,
    pub failed: bool,
}

struct Session {
    info: Value,
    limits: [Limit; 2],
    bytes: [i64; 2],
    stop: watch::Sender<bool>,
}
pub struct Lease {
    pub id: u64,
    live: Shared,
    pub stop: watch::Receiver<bool>,
}
impl Drop for Lease {
    fn drop(&mut self) {
        self.live.lock().unwrap().remove(self.id);
    }
}

impl Live {
    fn remove(&mut self, id: u64) {
        if let Some(s) = self.sessions.remove(&id) {
            s.stop.send_replace(true);
            for l in s.limits {
                let m = self.meters.get_mut(&l.key).unwrap();
                m.count -= 1;
                // New admission flushes before reading SQL usage. Retain the
                // pacing deadline briefly even when a client reconnects.
            }
        }
    }
    pub fn list(&self) -> Value {
        let mut v: Vec<_> = self
            .sessions
            .iter()
            .map(|(id, s)| {
                let mut info = s.info.clone();
                info["id"] = json!(id);
                info["up"] = json!(s.bytes[0]);
                info["down"] = json!(s.bytes[1]);
                info
            })
            .collect();
        v.sort_by_key(|v| v["id"].as_u64());
        json!(v)
    }
    pub fn stop(&mut self, field: &str, id: i64) {
        let ids = self
            .sessions
            .iter()
            .filter(|(_, s)| s.info[field] == id)
            .map(|(&id, _)| id)
            .collect::<Vec<_>>();
        for id in ids {
            self.remove(id);
        }
    }
    pub fn disconnect(&mut self, id: u64) -> Result<()> {
        if !self.sessions.contains_key(&id) {
            return invalid("连接已结束");
        }
        self.remove(id);
        Ok(())
    }
    pub fn register(live: &Shared, info: Value, limits: [Limit; 2]) -> Result<Lease> {
        let mut g = live.lock().unwrap();
        if g.failed {
            return invalid("计量存储不可用");
        }
        for l in &limits {
            let m = g.meters.entry(l.key).or_default();
            if m.start != l.start {
                m.used = l.initial;
                m.start = l.start;
            } else {
                m.used = m.used.max(l.initial);
            }
            if l.max > 0 && m.count >= l.max {
                return invalid("达到并发上限");
            }
            if l.quota > 0 && m.used >= l.quota {
                return invalid("流量耗尽");
            }
        }
        for l in &limits {
            g.meters.get_mut(&l.key).unwrap().count += 1;
        }
        g.next_id += 1;
        let id = g.next_id;
        let (tx, stop) = watch::channel(false);
        g.sessions.insert(
            id,
            Session {
                info,
                limits,
                bytes: [0; 2],
                stop: tx,
            },
        );
        Ok(Lease {
            id,
            live: live.clone(),
            stop,
        })
    }
    // All decisions and debits are made under one lock. Count accepted payload
    // bytes once, before socket write. A failed peer write is still billable.
    fn reserve(
        &mut self,
        id: u64,
        d: usize,
        len: usize,
        datagram: bool,
    ) -> Option<(usize, Duration)> {
        let t = now();
        let s = self.sessions.get(&id)?;
        if self.failed
            || s.info["expires_at"]
                .as_i64()
                .is_some_and(|x| x != 0 && x <= t)
        {
            return None;
        }
        let clock = Instant::now();
        let mut deadline = clock;
        let mut n = len as i64;
        for l in &s.limits {
            let m = self.meters.get_mut(&l.key)?;
            // Period changes close the lease so the next one sees new credits.
            if period(&l.cycle, t) != l.start {
                return None;
            }
            if l.quota > 0 {
                n = n.min(l.quota - m.used);
            }
            if l.rates[d] > 0 {
                if !datagram {
                    n = n.min((l.rates[d] / 20).max(1));
                }
                if let Some(next) = m.next[d] {
                    deadline = deadline.max(next);
                }
            }
        }
        if n <= 0 || (datagram && n != len as i64) {
            return None;
        }
        if deadline > clock {
            return Some((0, deadline - clock));
        }
        for l in &s.limits {
            let m = self.meters.get_mut(&l.key)?;
            m.used += n;
            if l.rates[d] > 0 {
                m.next[d] = Some(clock + Duration::from_secs_f64(n as f64 / l.rates[d] as f64));
            }
        }
        let s = self.sessions.get_mut(&id)?;
        s.bytes[d] += n;
        let key = (
            t / 3600 * 3600,
            s.info["account_id"].as_i64()?,
            s.info["subscription_id"].as_i64()?,
            s.info["egress_id"].as_i64()?,
        );
        self.pending.entry(key).or_default()[d] += n;
        Some((n as usize, Duration::ZERO))
    }
    pub fn flush(&mut self, db: &Connection) -> Result<()> {
        let t = now();
        let closed = self
            .sessions
            .iter()
            .filter_map(|(&id, s)| {
                let end = s.info["expires_at"].as_i64().unwrap_or(0);
                ((end > 0 && end <= t) || s.limits.iter().any(|l| l.start != period(&l.cycle, t)))
                    .then_some(id)
            })
            .collect::<Vec<_>>();
        for id in closed {
            self.remove(id);
        }
        self.meters
            .retain(|_, m| m.count > 0 || m.next.iter().flatten().any(|n| *n > Instant::now()));
        if self.pending.is_empty() {
            return Ok(());
        }
        self.failed = true;
        let tx = db.unchecked_transaction()?;
        {
            let mut stmt=tx.prepare_cached("INSERT INTO traffic VALUES(?,?,?,?,?,?) ON CONFLICT(hour,account_id,egress_id) DO UPDATE SET up=up+excluded.up,down=down+excluded.down")?;
            for (&(hour, a, s, e), &[u, d]) in &self.pending {
                stmt.execute(params![hour, a, s, e, u, d])?;
            }
        }
        tx.commit()?;
        self.pending.clear();
        self.failed = false;
        Ok(())
    }
}

impl Lease {
    pub async fn take(&self, d: usize, len: usize, udp: bool) -> std::io::Result<usize> {
        loop {
            let (n, wait) = self
                .live
                .lock()
                .unwrap()
                .reserve(self.id, d, len, udp)
                .ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "连接或额度已失效")
                })?;
            if n > 0 {
                return Ok(n);
            }
            tokio::time::sleep(wait).await;
        }
    }
}
