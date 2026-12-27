use crate::{
    config::{Config, Profiles, addresses},
    keys::{self, Vault},
    now,
    traffic::{self, Key, Limit, Live},
};
use anyhow::Result;
use rusqlite::{
    Connection, OptionalExtension, params,
    types::{Value as Sql, ValueRef},
};
use serde_json::{Value as V, json};
use std::{fmt, net::IpAddr, path::Path};

#[derive(Debug)]
pub struct Problem(pub u16, pub String);
impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.1)
    }
}
impl std::error::Error for Problem {}
pub fn invalid<T>(msg: &str) -> Result<T> {
    Err(Problem(422, msg.into()).into())
}
fn conflict<T>(msg: &str) -> Result<T> {
    Err(Problem(409, msg.into()).into())
}
pub fn missing() -> anyhow::Error {
    Problem(404, "找不到记录".into()).into()
}

pub struct Store {
    pub db: Connection,
    pub cfg: Config,
    pub live: traffic::Shared,
    pub demo: bool,
    pub vault: Vault,
    pub profiles: Profiles,
    pub admin: Vec<u8>,
    pub webhook_key: String,
}
#[derive(Clone, Debug)]
pub struct Actor {
    pub name: String,
    pub scope: String,
}
impl Actor {
    pub fn admin() -> Self {
        Self {
            name: "admin".into(),
            scope: "admin".into(),
        }
    }
    pub fn is_admin(&self) -> bool {
        self.scope == "admin"
    }
    pub fn can_write(&self) -> bool {
        self.scope != "read"
    }
}
pub fn rows(db: &Connection, sql: &str, args: impl rusqlite::Params) -> Result<Vec<V>> {
    let mut st = db.prepare_cached(sql)?;
    let mut cursor = st.query(args)?;
    let mut result = Vec::new();
    while let Some(r) = cursor.next()? {
        let mut o = json!({});
        for (i, k) in r.as_ref().column_names().iter().enumerate() {
            o[*k] = match r.get_ref(i)? {
                ValueRef::Integer(v) if matches!(*k, "enabled" | "allow_udp") => json!(v != 0),
                ValueRef::Integer(v) => json!(v),
                ValueRef::Real(v) => json!(v),
                ValueRef::Text(v) if matches!(*k, "metadata" | "data") => {
                    serde_json::from_slice(v)?
                }
                ValueRef::Text(v) => json!(std::str::from_utf8(v)?),
                ValueRef::Null => V::Null,
                ValueRef::Blob(_) => continue, // secrets never serialized
            };
        }
        result.push(o);
    }
    Ok(result)
}
pub fn number(v: &V, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}
pub fn id(v: &V) -> i64 {
    number(v, "id")
}
pub fn string<'a>(v: &'a V, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
pub fn item(db: &Connection, table: &str, i: i64) -> Result<V> {
    // table and column identifiers originate in static server routes, never input.
    rows(db, &format!("SELECT * FROM {table} WHERE id=?"), [i])?
        .pop()
        .ok_or_else(missing)
}
const LIMITS: &[&str] = &[
    "quota_bytes",
    "cycle",
    "up_mbps",
    "down_mbps",
    "max_connections",
];
const COMMON: &[&str] = &["name", "note", "enabled", "external_id", "metadata"];
const EXIT: &[&str] = &["interface", "local_ip", "public_ip", "pool", "capacity"];
const SUB: &[&str] = &["allow_udp", "allow_from", "expires_at"];
pub const PROFILES: [&str; 4] = ["windows", "apple", "android", "linux"];

fn validate(k: &str, v: &V) -> Result<Sql> {
    let text = v.as_str().unwrap_or_default();
    let n = v.as_i64().unwrap_or(-1);
    let bad = || Problem(422, format!("无效字段 {k}"));
    Ok(match k {
        "metadata" if v.is_object() && v.to_string().len() <= 4096 => Sql::Text(v.to_string()),
        "enabled" | "allow_udp" => Sql::Integer(v.as_bool().ok_or_else(bad)? as i64),
        "capacity" if (1..=1000000).contains(&n) => Sql::Integer(n),
        "expires_at" if (0..=253402300799).contains(&n) => Sql::Integer(n),
        "quota_bytes" if (0..=9_000_000_000_000_000).contains(&n) => Sql::Integer(n),
        "max_connections" | "up_mbps" | "down_mbps" if (0..=1_000_000).contains(&n) => {
            Sql::Integer(n)
        }
        "cycle" if matches!(text, "daily" | "monthly" | "never") => Sql::Text(text.into()),
        "external_id" | "public_ip" if v.is_null() || v == "" => Sql::Null,
        "public_ip" | "local_ip" => {
            Sql::Text(text.parse::<IpAddr>().map_err(|_| bad())?.to_string())
        }
        "allow_from" if v.is_string() && text.len() <= 2048 => {
            for net in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                net.parse::<ipnet::IpNet>().map_err(|_| bad())?;
            }
            Sql::Text(text.into())
        }
        "name" | "interface" | "external_id"
            if !text.trim().is_empty()
                && text.len() <= 160
                && !text.chars().any(char::is_control) =>
        {
            Sql::Text(text.trim().into())
        }
        "note" | "pool" if v.is_string() && text.len() <= 1024 => Sql::Text(text.trim().into()),
        _ => return Err(bad().into()),
    })
}

impl Store {
    pub fn open(root: Option<&Path>, cfg: Config) -> Result<Self> {
        cfg.validate()?;
        let (db, key, admin, webhook_key) = if let Some(path) = root {
            let dbpath = path.join("socksfp.db");
            let init = !dbpath.try_exists()?;
            let k = keys::key_file(&path.join("vault.key"), init)?;
            let a = keys::key_file(&path.join("admin.token"), init)?;
            let w = keys::key_file(&path.join("webhook.key"), init)?;
            (Connection::open(dbpath)?, k, a, w)
        } else {
            (
                Connection::open_in_memory()?,
                keys::token::<32>(),
                "demo".into(),
                keys::token::<32>(),
            )
        };
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA busy_timeout=3000;",
        )?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version == 0 {
            let tx = db.unchecked_transaction()?;
            tx.execute_batch(include_str!("../migrations/001.sql"))?;
            tx.commit()?;
        } else {
            anyhow::ensure!(version == 1, "数据版本不兼容");
        }
        let profiles = Profiles::start(&cfg)?;
        let vault = Vault::new(&key)?;
        if let Some((name, secret)) = db
            .query_row("SELECT username,secret FROM accounts LIMIT 1", [], |r| {
                Ok((r.get::<_, String>(0)?, r.get(1)?))
            })
            .optional()?
        {
            vault.open(&name, secret)?;
        }
        Ok(Self {
            db,
            cfg,
            live: Default::default(),
            demo: root.is_none(),
            vault,
            profiles,
            admin: keys::hash(admin),
            webhook_key,
        })
    }
    pub fn flush(&self) -> Result<()> {
        self.live.lock().unwrap().flush(&self.db)
    }
    pub fn actor(&self, bearer: &str) -> Result<Actor> {
        use subtle::ConstantTimeEq;
        let token = keys::hash(bearer);
        if bool::from(token.ct_eq(&self.admin)) {
            return Ok(Actor::admin());
        }
        self.db
            .query_row(
                "SELECT id,scope FROM api_keys WHERE digest=?",
                [token],
                |r| {
                    Ok(Actor {
                        name: format!("key:{}", r.get::<_, i64>(0)?),
                        scope: r.get(1)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| Problem(401, "请使用有效的管理令牌".into()).into())
    }
    pub fn event(&self, actor: &str, kind: &str, i: i64, data: V) -> Result<()> {
        self.db.execute(
            "INSERT INTO events(at,actor,kind,resource_id,data,delivery) VALUES(?,?,?,?,?,?)",
            params![
                now(),
                actor,
                kind,
                i,
                data.to_string(),
                if self.cfg.webhook.is_some() {
                    "pending"
                } else {
                    "local"
                }
            ],
        )?;
        Ok(())
    }
    pub fn save(
        &self,
        table: &str,
        i: Option<i64>,
        obj: &V,
        links: Option<(i64, i64)>,
    ) -> Result<i64> {
        let map = obj
            .as_object()
            .ok_or_else(|| Problem(422, "需要 JSON 对象".into()))?;
        let mut fields = vec![];
        let mut values = vec![];
        for (k, v) in map {
            if k == "version" {
                continue;
            }
            let key = k.as_str();
            if !(COMMON.contains(&key)
                || table != "users" && LIMITS.contains(&key)
                || table == "egresses" && EXIT.contains(&key)
                || table == "subscriptions" && SUB.contains(&key))
            {
                return invalid(&format!("不支持字段 {key}"));
            }
            fields.push(key);
            values.push(validate(key, v)?);
        }
        if fields.is_empty() {
            return invalid("缺少要保存的字段");
        }
        if table == "egresses" {
            let old = if let Some(id) = i {
                item(&self.db, table, id)?
            } else {
                V::Null
            };
            let merged = |k: &str| {
                if map.contains_key(k) {
                    string(obj, k)
                } else {
                    string(&old, k)
                }
            };
            if i.is_none() || map.contains_key("interface") || map.contains_key("local_ip") {
                let ip = merged("local_ip");
                let interface = merged("interface");
                if interface.is_empty()
                    || (!self.demo
                        && !addresses().iter().any(|(nic, addr)| {
                            nic == interface && Ok(*addr) == ip.parse::<IpAddr>()
                        }))
                {
                    return invalid("请选择本机网络接口上已有的源地址");
                }
                if self.cfg.profiles == "ebpf" && !self.cfg.interfaces.contains_key(interface) {
                    return invalid("该接口尚未配置 eBPF");
                }
            }
        }
        let t = now();
        fields.push("updated_at");
        values.push(t.into());
        if let Some(i) = i {
            let old = item(&self.db, table, i)?;
            if old["released_at"].is_i64() {
                return conflict("已释放的订阅不能修改");
            }
            if obj.get("version").is_some() && obj["version"] != old["version"] {
                return conflict("记录已变更，请刷新后重试");
            }
            if table == "egresses"
                && ["interface", "local_ip", "public_ip"]
                    .iter()
                    .any(|k| obj.get(*k).is_some_and(|v| v != &old[*k]))
                && self.occupied(i)? > 0
            {
                return conflict("已有订阅，请先迁移，再修改出口地址");
            }
            let setters = fields
                .iter()
                .map(|k| format!("{k}=?"))
                .collect::<Vec<_>>()
                .join(",");
            values.push(i.into());
            self.db.execute(
                &format!("UPDATE {table} SET {setters},version=version+1 WHERE id=?"),
                rusqlite::params_from_iter(values),
            )?;
            Ok(i)
        } else {
            if !map.contains_key("name") {
                return invalid("请输入名称");
            }
            if let Some((u, e)) = links {
                fields.extend(["user_id", "egress_id"]);
                values.extend([Sql::Integer(u), Sql::Integer(e)]);
            }
            fields.push("created_at");
            values.push(t.into());
            let placeholders = vec!["?"; fields.len()].join(",");
            self.db.execute(
                &format!(
                    "INSERT INTO {table}({}) VALUES({placeholders})",
                    fields.join(",")
                ),
                rusqlite::params_from_iter(values),
            )?;
            Ok(self.db.last_insert_rowid())
        }
    }
    pub fn occupied(&self, e: i64) -> Result<i64> {
        Ok(self.db.query_row(
            "SELECT count(*) FROM subscriptions WHERE egress_id=? AND released_at IS NULL",
            [e],
            |r| r.get(0),
        )?)
    }
    pub fn usage(&self, table: &str, v: &mut V) -> Result<()> {
        let i = id(v);
        let start = traffic::period(string(v, "cycle"), now());
        let field = if table == "subscriptions" {
            "subscription_id"
        } else {
            "egress_id"
        };
        let (up,down):(i64,i64)=self.db.query_row(
            &format!("SELECT coalesce(sum(up),0),coalesce(sum(down),0) FROM traffic WHERE {field}=? AND hour>=?"),
            [i,start],|r|Ok((r.get(0)?,r.get(1)?)))?;
        let credit = if table == "subscriptions" {
            self.db
                .query_row(
                    "SELECT bytes FROM credits WHERE subscription_id=? AND period=?",
                    [i, start],
                    |r| r.get::<_, i64>(0),
                )
                .optional()?
                .unwrap_or(0)
        } else {
            0
        };
        let quota = number(v, "quota_bytes");
        v["period"] = json!(start);
        v["up"] = json!(up);
        v["down"] = json!(down);
        let carried = if table == "subscriptions" && number(v, "created_at") >= start {
            number(v, "carry_bytes")
        } else {
            0
        };
        v["carried_bytes"] = json!(carried);
        v["used_bytes"] = json!(up + down + carried);
        v["credit_bytes"] = json!(credit);
        v["limit_bytes"] = json!(if quota == 0 { 0 } else { quota + credit });
        Ok(())
    }
    pub fn available(&self, v: &V, nics: &[(String, IpAddr)]) -> bool {
        if self.cfg.profiles == "ebpf" && !self.cfg.interfaces.contains_key(string(v, "interface"))
        {
            return false;
        }
        self.demo
            || nics.iter().any(|(nic, ip)| {
                nic == string(v, "interface") && ip.to_string() == string(v, "local_ip")
            })
    }
    pub fn exit(&self, mut v: V, nics: &[(String, IpAddr)]) -> Result<V> {
        self.usage("egresses", &mut v)?;
        let occupied = self.occupied(id(&v))?;
        v["occupied"] = json!(occupied);
        v["state"] = json!(if v["enabled"] == false {
            "disabled"
        } else if !self.available(&v, nics) {
            "offline"
        } else if exhausted(&v) {
            "exhausted"
        } else if occupied >= number(&v, "capacity") {
            "full"
        } else {
            "available"
        });
        Ok(v)
    }
    pub fn subscription(&self, mut v: V, egress: &V, user: &V) -> Result<V> {
        self.usage("subscriptions", &mut v)?;
        let until = number(&v, "expires_at");
        v["state"] = json!(if !v["released_at"].is_null() {
            "released"
        } else if v["enabled"] == false {
            "suspended"
        } else if user["enabled"] == false {
            "user_disabled"
        } else if until > 0 && until <= now() {
            "expired"
        } else if exhausted(&v) {
            "exhausted"
        } else if !matches!(string(egress, "state"), "available" | "full") {
            "egress_unavailable"
        } else {
            "active"
        });
        v["user"] = user["name"].clone();
        v["egress"] = egress["name"].clone();
        Ok(v)
    }
    pub fn credentials(&self, i: i64) -> Result<Vec<V>> {
        let sub = item(&self.db, "subscriptions", i)?;
        if !sub["released_at"].is_null() {
            return conflict("订阅已释放");
        }
        let mut accs = rows(
            &self.db,
            "SELECT * FROM accounts WHERE subscription_id=? ORDER BY id",
            [i],
        )?;
        for a in &mut accs {
            let secret =
                self.db
                    .query_row("SELECT secret FROM accounts WHERE id=?", [id(a)], |r| {
                        r.get(0)
                    })?;
            a["password"] = json!(self.vault.open(string(a, "username"), secret)?);
        }
        Ok(accs)
    }
    pub fn choose(&self, b: &V) -> Result<i64> {
        let nics = addresses();
        if b.get("pool").is_some() == b.get("egress_id").is_some() {
            return invalid("出口 ID 和资源池需指定其中一项");
        }
        if b.get("mode").is_some() && !matches!(string(b, "mode"), "shared" | "exclusive") {
            return invalid("分配模式无效");
        }
        if let Some(e) = b["egress_id"].as_i64() {
            let row = self.exit(item(&self.db, "egresses", e)?, &nics)?;
            if row["state"] != "available" {
                return conflict("出口不可分配，已满、停用、离线或额度不足");
            }
            if !matches!(
                (string(b, "mode"), number(&row, "capacity")),
                ("exclusive", 1) | ("shared", 2..) | ("", _)
            ) {
                return conflict("指定出口不符合独享或共享要求");
            }
            return Ok(e);
        }
        let pool = string(b, "pool");
        if pool.is_empty() {
            return invalid("请选择出口或指定资源池");
        }
        let mode = string(b, "mode");
        let mut possible = vec![];
        for e in rows(
            &self.db,
            "SELECT * FROM egresses WHERE pool=? AND enabled=1",
            [pool],
        )? {
            let exit = self.exit(e, &nics)?;
            if exit["state"] != "available" {
                continue;
            }
            let capacity = number(&exit, "capacity");
            if !matches!(
                (mode, capacity),
                ("exclusive", 1) | ("shared", 2..) | ("", _)
            ) {
                continue;
            }
            possible.push((number(&exit, "occupied"), id(&exit)));
        }
        possible.sort();
        match possible.first() {
            Some((_, id)) => Ok(*id),
            None => conflict("资源池无符合条件的可用出口"),
        }
    }
    pub fn provision(&self, mut b: V) -> Result<i64> {
        if !b.is_object() {
            return invalid("需要订阅参数");
        }
        if b.get("user").is_some() == b.get("user_id").is_some() {
            return invalid("用户 ID 和用户对象需指定其中一项");
        }
        let u = if let Some(uid) = b["user_id"].as_i64() {
            uid
        } else {
            let ext = string(&b["user"], "external_id");
            let cached = self
                .db
                .query_row("SELECT id FROM users WHERE external_id=?", [ext], |r| {
                    r.get::<_, i64>(0)
                })
                .optional()?;
            match cached {
                Some(uid) => uid,
                None => self.save("users", None, &b["user"], None)?,
            }
        };
        let user = item(&self.db, "users", u)?;
        if user["enabled"] != true {
            return conflict("用户已停用");
        }
        let e = self.choose(&b)?;
        if b.get("name").is_none() {
            b["name"] = json!(format!(
                "{} · {}",
                string(&user, "name"),
                string(&item(&self.db, "egresses", e)?, "name")
            ));
        }
        let obj = b.as_object_mut().unwrap();
        let legacy = obj.remove("legacy");
        let carry = obj
            .remove("carry_bytes")
            .unwrap_or(json!(0))
            .as_i64()
            .filter(|n| (0..=9_000_000_000_000_000).contains(n))
            .ok_or_else(|| Problem(422, "迁入用量必须是非负整数字节".into()))?;
        for k in ["user_id", "user", "egress_id", "pool", "mode"] {
            obj.remove(k);
        }
        let i = self.save("subscriptions", None, &b, Some((u, e)))?;
        if carry > 0 {
            self.db.execute(
                "UPDATE subscriptions SET carry_bytes=? WHERE id=?",
                [carry, i],
            )?;
        }
        let prefix = keys::token::<9>().to_lowercase();
        if let Some(old) = &legacy
            && (!PROFILES.contains(&string(old, "profile"))
                || ["username", "password"].iter().any(|k| {
                    !(1..=255).contains(&string(old, k).len())
                        || string(old, k).chars().any(char::is_control)
                }))
        {
            return invalid("请检查待导入的模板、用户名和密码");
        }
        for profile in PROFILES {
            let (name, password) =
                if let Some(old) = legacy.as_ref().filter(|x| x["profile"] == profile) {
                    (
                        string(old, "username").to_owned(),
                        string(old, "password").to_owned(),
                    )
                } else {
                    (format!("{prefix}-{profile}"), keys::token::<18>())
                };
            self.db.execute(
                "INSERT INTO accounts(subscription_id,profile,username,secret) VALUES(?,?,?,?)",
                params![i, profile, name, self.vault.seal(&name, &password)?],
            )?;
        }
        Ok(i)
    }
    pub fn admit(
        &self,
        name: &str,
        pw: &[u8],
        peer: IpAddr,
        udp: bool,
    ) -> Result<(V, V, traffic::Lease)> {
        use subtle::ConstantTimeEq;
        let (aid, sid, profile, secret): (i64, i64, String, Vec<u8>) = self.db.query_row(
            "SELECT id,subscription_id,profile,secret FROM accounts WHERE username=? AND enabled=1",
            [name],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        let expected = self.vault.open(name, secret)?;
        if !bool::from(keys::hash(pw).ct_eq(&keys::hash(expected))) {
            return invalid("认证失败");
        }
        self.flush()?;
        let raw = item(&self.db, "subscriptions", sid)?;
        let user = item(&self.db, "users", number(&raw, "user_id"))?;
        let exit = self.exit(
            item(&self.db, "egresses", number(&raw, "egress_id"))?,
            &addresses(),
        )?;
        let sub = self.subscription(raw, &exit, &user)?;
        if sub["state"] != "active" || (udp && sub["allow_udp"] != true) {
            return invalid("订阅不可用");
        }
        let allow = string(&sub, "allow_from").trim();
        if !allow.is_empty()
            && !allow
                .split(',')
                .filter_map(|x| x.trim().parse::<ipnet::IpNet>().ok())
                .any(|n| n.contains(&peer))
        {
            return invalid("来源不在允许范围内");
        }
        let info = json!({"account_id":aid,"profile":profile,"username":name,"subscription_id":sid,"user_id":id(&user),
            "egress_id":id(&exit),"expires_at":sub["expires_at"],"since":now(),"peer":peer,"protocol":if udp{"UDP"}else{"TCP"}});
        let lease = Live::register(
            &self.live,
            info.clone(),
            [
                Limit::from(Key::Subscription(sid), &sub),
                Limit::from(Key::Egress(id(&exit)), &exit),
            ],
        )?;
        Ok((info, exit, lease))
    }
    pub fn check_password(&self, name: &str, pw: &[u8]) -> Result<()> {
        use subtle::ConstantTimeEq;
        let secret = self.db.query_row(
            "SELECT secret FROM accounts WHERE username=? AND enabled=1",
            [name],
            |r| r.get(0),
        )?;
        if !bool::from(keys::hash(pw).ct_eq(&keys::hash(self.vault.open(name, secret)?))) {
            return invalid("认证失败");
        }
        Ok(())
    }
}
pub fn exhausted(v: &V) -> bool {
    number(v, "limit_bytes") > 0 && number(v, "used_bytes") >= number(v, "limit_bytes")
}
