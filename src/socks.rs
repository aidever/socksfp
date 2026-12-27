//! RFC 1928 CONNECT and UDP ASSOCIATE, RFC 1929 authentication. No BIND,
//! no unauthenticated method and no fallback to a different source address.
use crate::{
    Node,
    config::{Config, addresses},
    store::string,
    traffic::Lease,
};
use anyhow::{Result, bail, ensure};
use fpcore::{Family, Template};
use serde_json::Value;
use socket2::{Domain, Protocol, Socket, Type};
use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream, UdpSocket},
    sync::Semaphore,
    time::timeout,
};

const SETUP: Duration = Duration::from_secs(12);

#[derive(Debug)]
struct Target {
    host: String,
    port: u16,
}
async fn part(r: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
    let n = r.read_u8().await?;
    ensure!(n > 0);
    let mut v = vec![0; usize::from(n)];
    r.read_exact(&mut v).await?;
    Ok(v)
}
async fn parse(r: &mut (impl AsyncRead + Unpin)) -> Result<Target> {
    let host = match r.read_u8().await? {
        1 => Ipv4Addr::from(r.read_u32().await?).to_string(),
        4 => Ipv6Addr::from(r.read_u128().await?).to_string(),
        3 => {
            let host = String::from_utf8(part(r).await?)?;
            ensure!(
                host.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
            );
            host
        }
        _ => bail!("unsupported address"),
    };
    Ok(Target {
        host,
        port: r.read_u16().await?,
    })
}
fn encode(addr: SocketAddr, out: &mut Vec<u8>) {
    match addr.ip() {
        IpAddr::V4(ip) => {
            out.push(1);
            out.extend(ip.octets())
        }
        IpAddr::V6(ip) => {
            out.push(4);
            out.extend(ip.octets())
        }
    }
    out.extend(addr.port().to_be_bytes());
}
async fn reply(s: &mut TcpStream, code: u8, addr: Option<SocketAddr>) -> Result<()> {
    let mut msg = vec![5, code, 0];
    encode(
        addr.unwrap_or_else(|| SocketAddr::from(([0; 4], 0))),
        &mut msg,
    );
    s.write_all(&msg).await?;
    Ok(())
}

fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_documentation()
                || a == 0
                || a >= 224
                || a == 100 && (64..128).contains(&b)
                || a == 198 && matches!(b, 18 | 19)
                || a == 192 && ((b == 0 && c == 0) || (b == 88 && c == 99)))
        }
        IpAddr::V6(v) => {
            let [a, b, ..] = v.segments();
            a & 0xe000 == 0x2000
                && !(a == 0x2001 && (b <= 0x1ff || b == 0xdb8))
                && a != 0x2002
                && a != 0x3fff
        }
    }
}
impl Target {
    async fn resolve(&self, source: IpAddr) -> Result<Vec<SocketAddr>> {
        ensure!(self.port != 0);
        let nics = addresses();
        let mut results = tokio::net::lookup_host((self.host.as_str(), self.port))
            .await?
            .filter(|a| {
                a.is_ipv4() == source.is_ipv4()
                    && public(a.ip())
                    && !nics.iter().any(|(_, ip)| a.ip() == *ip)
            })
            .take(8)
            .collect::<Vec<_>>();
        results.dedup();
        ensure!(!results.is_empty(), "destination not permitted");
        Ok(results)
    }
}
struct Session {
    target: Target,
    source: IpAddr,
    iface: String,
    template: Template,
    lease: Lease,
    udp: bool,
}
async fn handshake(s: &mut TcpStream, db: &Node) -> Result<Session> {
    ensure!(s.read_u8().await? == 5);
    let methods = part(s).await?;
    if !methods.contains(&2) {
        s.write_all(&[5, 255]).await?;
        bail!("auth required")
    }
    s.write_all(&[5, 2]).await?;
    ensure!(s.read_u8().await? == 1);
    let name = String::from_utf8(part(s).await?)?;
    let password = part(s).await?;
    let (n, p) = (name.clone(), password.clone());
    if db.run(move |d| d.check_password(&n, &p)).await.is_err() {
        s.write_all(&[1, 1]).await?;
        bail!("auth failed")
    }
    s.write_all(&[1, 0]).await?;
    let mut head = [0; 3];
    s.read_exact(&mut head).await?;
    let udp = match head {
        [5, 1, 0] => false,
        [5, 3, 0] => true,
        _ => {
            reply(s, 7, None).await?;
            bail!("unsupported command")
        }
    };
    let Ok(target) = parse(s).await else {
        reply(s, 8, None).await?;
        bail!("unsupported address")
    };
    let peer = s.peer_addr()?.ip().to_canonical();
    // Recheck the credential and policy at admission, after client-controlled reads.
    let Ok((info, exit, lease)) = db.run(move |d| d.admit(&name, &password, peer, udp)).await
    else {
        reply(s, 2, None).await?;
        bail!("denied")
    };
    Session::new(info, exit, lease, target, udp)
}
impl Session {
    fn new(info: Value, exit: Value, lease: Lease, target: Target, udp: bool) -> Result<Self> {
        let family = Family::from_name(string(&info, "profile"))
            .ok_or_else(|| anyhow::anyhow!("invalid profile"))?;
        Ok(Self {
            source: string(&exit, "local_ip").parse()?,
            iface: string(&exit, "interface").to_string(),
            template: Template::of(family),
            target,
            lease,
            udp,
        })
    }
    fn socket(&self, mode: &str) -> Result<Socket> {
        let addr = SocketAddr::new(self.source, 0);
        let (ty, proto) = if self.udp {
            (Type::DGRAM, Protocol::UDP)
        } else {
            (Type::STREAM, Protocol::TCP)
        };
        let s = Socket::new(Domain::for_address(addr), ty, Some(proto))?;
        s.bind_device(Some(self.iface.as_bytes()))?;
        s.bind(&addr.into())?;
        if !self.udp && mode != "off" {
            if let Some(ttl) = self.template.ttl {
                if addr.is_ipv4() {
                    s.set_ttl_v4(ttl)?
                } else {
                    s.set_unicast_hops_v6(ttl)?
                }
            }
            if let Some(clamp) = self.template.window_clamp() {
                // SAFETY: fd and the u32 TCP_WINDOW_CLAMP argument remain valid throughout this call.
                let r = unsafe {
                    libc::setsockopt(
                        std::os::fd::AsRawFd::as_raw_fd(&s),
                        libc::IPPROTO_TCP,
                        libc::TCP_WINDOW_CLAMP,
                        std::ptr::from_ref(&clamp).cast(),
                        std::mem::size_of_val(&clamp) as _,
                    )
                };
                if r != 0 {
                    return Err(std::io::Error::last_os_error().into());
                }
            }
            if mode == "ebpf" {
                s.set_mark(self.template.mark)?;
            }
        }
        s.set_nonblocking(true)?;
        Ok(s)
    }
    async fn tcp(&self, s: &mut TcpStream, cfg: &Config) -> Result<()> {
        let Ok(Ok(targets)) = timeout(SETUP, self.target.resolve(self.source)).await else {
            reply(s, 2, None).await?;
            return Ok(());
        };
        let dial = async {
            for addr in targets {
                let raw = self.socket(&cfg.profiles)?;
                let socket = tokio::net::TcpSocket::from_std_stream(raw.into());
                if let Ok(Ok(stream)) = timeout(Duration::from_secs(5), socket.connect(addr)).await
                {
                    return Ok::<_, anyhow::Error>(stream);
                }
            }
            bail!("dial")
        };
        let Ok(Ok(mut remote)) = timeout(SETUP, dial).await else {
            reply(s, 5, None).await?;
            return Ok(());
        };
        reply(s, 0, Some(remote.local_addr()?)).await?;
        let idle = Duration::from_secs(cfg.idle_seconds);
        let active = std::sync::atomic::AtomicI64::new(crate::now());
        let watcher = async {
            loop {
                let remaining = (active.load(std::sync::atomic::Ordering::Relaxed)
                    + idle.as_secs() as i64
                    - crate::now())
                .max(0);
                if remaining == 0 {
                    return;
                }
                tokio::time::sleep(Duration::from_secs(remaining as u64)).await;
            }
        };
        let (cr, cw) = s.split();
        let (rr, rw) = remote.split();
        let relay = async {
            tokio::try_join!(
                pump(cr, rw, &self.lease, 0, &active),
                pump(rr, cw, &self.lease, 1, &active)
            )
        };
        tokio::select! {r=relay=>{r?;},_=watcher=>{}}
        Ok(())
    }
    async fn udp(&self, s: &mut TcpStream, cfg: &Config) -> Result<()> {
        let peer = s.peer_addr()?.ip();
        let front = UdpSocket::bind((s.local_addr()?.ip(), 0)).await?;
        let out = UdpSocket::from_std(self.socket(&cfg.profiles)?.into())?;
        reply(s, 0, Some(front.local_addr()?)).await?;
        let mut client = (self.target.port != 0).then(|| SocketAddr::new(peer, self.target.port));
        let mut destinations = HashMap::new();
        let (mut buf, mut response, mut ctrl) = (vec![0; 65535], vec![0; 65535], [0; 1]);
        let idle = Duration::from_secs(cfg.idle_seconds);
        let mut activity = Instant::now();
        loop {
            let remaining = idle.saturating_sub(activity.elapsed());
            if remaining.is_zero() {
                break;
            }
            tokio::select! {
                _=s.read(&mut ctrl)=>break,
                _=tokio::time::sleep(remaining)=>break,
                result=front.recv_from(&mut buf)=>{
                    let (n,src)=result?;
                    if src.ip()!=peer || client.is_some_and(|x|x!=src) || n<7 || buf[..3]!=[0,0,0]{continue;}
                    let mut data=&buf[3..n];
                    let Ok(target)=parse(&mut data).await else {continue};
                    if data.is_empty(){continue;}
                    let Ok(Ok(addrs))=timeout(SETUP,target.resolve(self.source)).await else{continue};
                    let addr=addrs[0];
                    destinations.retain(|_,t:&mut Instant|t.elapsed()<idle);
                    if destinations.len()>=256 && !destinations.contains_key(&addr){continue;}
                    client=Some(src);
                    self.lease.take(0,data.len(),true).await?;
                    out.send_to(data,addr).await?;
                    activity=Instant::now();destinations.insert(addr,activity);
                }
                result=out.recv_from(&mut response)=>{
                    let (n,addr)=result?;
                    let Some(src)=client else{continue};
                    if n==0 || !destinations.get(&addr).is_some_and(|t|t.elapsed()<idle){continue;}
                    let mut data=vec![0,0,0];encode(addr,&mut data);
                    data.extend_from_slice(&response[..n]);
                    if data.len()>65507{continue;}
                    self.lease.take(1,n,true).await?;
                    front.send_to(&data,src).await?;
                    activity=Instant::now();
                }
            }
        }
        Ok(())
    }
}
async fn pump(
    mut input: impl AsyncRead + Unpin,
    mut out: impl AsyncWrite + Unpin,
    lease: &Lease,
    dir: usize,
    active: &std::sync::atomic::AtomicI64,
) -> Result<()> {
    let mut buf = vec![0u8; 32768];
    loop {
        let n = input.read(&mut buf).await?;
        if n == 0 {
            out.shutdown().await?;
            break;
        }
        let mut pos = 0;
        while pos < n {
            let count = lease.take(dir, n - pos, false).await?;
            out.write_all(&buf[pos..pos + count]).await?;
            active.store(crate::now(), std::sync::atomic::Ordering::Relaxed);
            pos += count;
        }
    }
    Ok(())
}
pub async fn accept(
    listener: TcpListener,
    node: Node,
    cfg: Arc<Config>,
    limit: Arc<Semaphore>,
) -> Result<()> {
    let mut connections = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            result=listener.accept()=>{
                let (mut stream,_peer)=match result{
                    Ok(c)=>c,
                    Err(e)=>{eprintln!("accept: {e}");tokio::time::sleep(Duration::from_millis(200)).await;continue}
                };
                let Ok(slot)=limit.clone().try_acquire_owned() else{continue};
                let db=node.clone();
                let cfg=cfg.clone();
                connections.spawn(async move{
                    let _slot=slot;
                    let Ok(Ok(session))=timeout(SETUP,handshake(&mut stream,&db)).await else{return};
                    let mut stop=session.lease.stop.clone();
                    if *stop.borrow(){return;}
                    let relay=async{
                        if session.udp{session.udp(&mut stream,&cfg).await}else{session.tcp(&mut stream,&cfg).await}
                    };
                    tokio::select!{biased;_=stop.changed()=>{},_=relay=>{}}
                });
            }
            Some(_)=connections.join_next(),if !connections.is_empty()=>{}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn special_addresses_blocked() {
        for addr in [
            "127.0.0.1",
            "::ffff:127.0.0.1",
            "::",
            "fc00::1",
            "169.254.169.254",
            "0.1.2.3",
            "224.1.1.1",
            "100.80.0.1",
            "10.0.0.1",
            "192.168.1.8",
            "64:ff9b::7f00:1",
        ] {
            assert!(!public(addr.parse().unwrap()), "{addr}");
        }
    }
    #[tokio::test]
    async fn round_trip() {
        for s in ["[2001:db8::10]:8080", "192.0.2.1:80"] {
            let a = s.parse::<SocketAddr>().unwrap();
            let mut buf = vec![];
            encode(a, &mut buf);
            let t = parse(&mut buf.as_slice()).await.unwrap();
            assert_eq!(t.host, a.ip().to_string());
            assert_eq!(t.port, a.port());
        }
    }
}
