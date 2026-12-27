//! Explicit, throwaway demo. Uses documentation addresses, no TCP or UDP listener.
use crate::{
    keys, now,
    store::{Actor, Store, id},
};
use anyhow::Result;
use rusqlite::params;
use serde_json::json;
pub fn seed(s: &Store) -> Result<()> {
    anyhow::ensure!(s.demo);
    let admin = Actor::admin();
    let names = [
        "东京",
        "新加坡",
        "洛杉矶",
        "法兰克福",
        "香港",
        "大阪",
        "伦敦",
        "台北",
    ];
    let users = [
        "林知远",
        "许诺",
        "周航",
        "宋雨晨",
        "陈曦",
        "苏宁",
        "魏之恒",
        "黄子轩",
        "陆遥",
        "高原",
        "方晓",
        "江文宇",
        "郭子欣",
        "白松",
        "秦昭",
        "沈墨",
        "周晴",
        "李安",
    ];
    let t = now();
    for (i, city) in names.iter().enumerate() {
        s.write(&admin,"POST",&["egresses"],json!({"name":format!("{city} {:02}",i%2+1),"pool":if i==2{"北美"}else if [3,6].contains(&i){"欧洲"}else{"亚太"},
            "interface":format!("eth{}",i/4),"local_ip":format!("192.0.2.{}",i+10),
            "public_ip":format!("203.0.113.{}",i+10),"capacity":if i==6{1}else{12},"down_mbps":500,"quota_bytes":2_000_000_000_000i64}),None)?;
    }
    for (i, u) in users.iter().enumerate() {
        s.write(
            &admin,
            "POST",
            &["users"],
            json!({"name":u,"external_id":format!("C-{}",1101+i)}),
            None,
        )?;
    }
    for i in 0..32_i64 {
        let e = if i == 31 { 7 } else { i % 6 + 1 };
        let u = i % 18 + 1;
        let label = format!("S-{}", 2081 + i);
        let days = match i {
            31 => 1,
            30 => 2,
            29 => 3,
            28 => -1,
            _ => 10 + i * 2,
        };
        let sub = s.write(
            &admin,
            "POST",
            &["subscriptions"],
            json!({"name":label,"user_id":u,"egress_id":e,
          "external_id":format!("ORD-{}",86510+i),"quota_bytes":(100+50*(i%4))*1_000_000_000,
          "down_mbps":50*(1+i%4),"max_connections":200,"allow_udp":true,"expires_at":t+days*86400}),
            None,
        )?;
        let a = id(&sub["accounts"][0]);
        let tx = s.db.unchecked_transaction()?;
        let mut seed = keys::hash(i.to_string())[0] as u64;
        for h in 0..720_i64 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let wave = (h as f64 * 0.67 + 1.2).sin() * 0.22
                + (h as f64 * 0.31 + 2.3).sin() * 0.22
                + (h as f64 * 1.48 + 0.31).cos() * 0.13;
            let factor = if i == 27 {
                3.4
            } else {
                0.4 + (i % 8) as f64 / 9.
            };
            let down = ((0.76 + wave + (seed % 100) as f64 / 400.) * factor * 98_000_000.) as i64;
            let up = (down as f64 * (0.31 + 0.14 * (h as f64 * 1.26).sin())) as i64;
            let profile = match (seed >> 20) % 10 {
                0..=3 => 0,
                4..=6 => 1,
                7..=8 => 2,
                _ => 3,
            };
            tx.execute(
                "INSERT INTO traffic VALUES(?,?,?,?,?,?)",
                params![(t / 3600 - h) * 3600, a + profile, id(&sub), e, up, down],
            )?;
        }
        tx.commit()?;
    }
    s.write(
        &admin,
        "POST",
        &["subscriptions", "26", "suspend"],
        json!({}),
        None,
    )?;
    s.db.execute("UPDATE events SET at=?-(60-id)*247", [t])?;
    Ok(())
}
