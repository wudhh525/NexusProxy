//! HY2 certificate inspection. No HTTP request, HY2 login or changes to a running core.
use crate::platform::R;
use quinn::{AsyncUdpSocket, Endpoint, UdpPoller, udp::{RecvMeta, Transmit}};
use rustls::{
    client::{danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier}, WebPkiServerVerifier},
    pki_types::{CertificateDer, ServerName, UnixTime},
    DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{io::{self, IoSliceMut}, net::{IpAddr, SocketAddr}, pin::Pin, sync::{Arc, OnceLock}, task::{Context, Poll, ready}, time::Duration};
use tokio::{net::UdpSocket, time::timeout};

// Keep the probe's TLS backend identical to Quinn's rustls-ring feature.
// Only read the certificate; the connection carries no HY2 authentication or application data.
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

#[derive(Debug)]
struct Observer {
    verifier: Arc<WebPkiServerVerifier>,
    leaf: OnceLock<String>,
}
impl ServerCertVerifier for Observer {
    fn verify_server_cert(&self, leaf: &CertificateDer<'_>, chain: &[CertificateDer<'_>],
        name: &ServerName<'_>, ocsp: &[u8], now: UnixTime) -> Result<ServerCertVerified, Error> {
        // A rejected certificate is still useful for manual comparison. Never override the verdict.
        let _ = self.leaf.set(format!("{:x}", Sha256::digest(leaf.as_ref())));
        self.verifier.verify_server_cert(leaf, chain, name, ocsp, now)
    }
    fn verify_tls12_signature(&self, msg: &[u8], cert: &CertificateDer<'_>, sig: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.verifier.verify_tls12_signature(msg,cert,sig)
    }
    fn verify_tls13_signature(&self, msg: &[u8], cert: &CertificateDer<'_>, sig: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.verifier.verify_tls13_signature(msg,cert,sig)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.verifier.supported_verify_schemes()
    }
}

// One non-multiplexed socket for a single certificate handshake.
struct Salamander(Arc<UdpSocket>, Vec<u8>);
impl std::fmt::Debug for Salamander {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result { f.write_str("Salamander") }
}
fn mask(key:&[u8], salt:&[u8], body:&mut [u8]) {
    let stream=blake2::Blake2b::<blake2::digest::consts::U32>::new()
        .chain_update(key).chain_update(salt).finalize();
    for (byte,m) in body.iter_mut().zip(stream.iter().cycle()){ *byte^=*m; }
}
#[derive(Debug)]
struct Writable(Arc<UdpSocket>);
impl UdpPoller for Writable {
    fn poll_writable(self: Pin<&mut Self>, cx:&mut Context<'_>)->Poll<io::Result<()>> {
        self.0.poll_send_ready(cx)
    }
}
impl AsyncUdpSocket for Salamander {
    fn local_addr(&self)->io::Result<SocketAddr>{ self.0.local_addr() }
    fn create_io_poller(self:Arc<Self>)->Pin<Box<dyn UdpPoller>>{ Box::pin(Writable(self.0.clone())) }
    fn try_send(&self, tx:&Transmit<'_>)->io::Result<()>{
        use ring::rand::{SecureRandom,SystemRandom};
        let mut packet=vec![0;8+tx.contents.len()];
        let (salt,body)=packet.split_at_mut(8);
        SystemRandom::new().fill(salt).map_err(|_|io::Error::other("随机源不可用"))?;
        body.copy_from_slice(tx.contents);
        mask(&self.1,salt,body);
        self.0.try_send_to(&packet,tx.destination).map(|_|())
    }
    fn poll_recv(&self,cx:&mut Context<'_>,bufs:&mut [IoSliceMut<'_>],meta:&mut [RecvMeta])->Poll<io::Result<usize>>{
        let mut packet=[0u8;2048];
        loop {
            let mut buf=tokio::io::ReadBuf::new(&mut packet);
            let addr=ready!(self.0.poll_recv_from(cx,&mut buf))?;
            if buf.filled().len()<=8 || buf.filled().len()>bufs[0].len()+8 {continue}
            let (salt,body)=buf.filled_mut().split_at_mut(8);
            mask(&self.1,salt,body);
            bufs[0][..body.len()].copy_from_slice(body);
            meta[0]=RecvMeta{addr,len:body.len(),stride:body.len(),..Default::default()};
            return Poll::Ready(Ok(1))
        }
    }
}
async fn endpoint(bind: SocketAddr, key:&str,server:Option<quinn::ServerConfig>)->io::Result<Endpoint>{
    if key.is_empty(){
        return Endpoint::new(Default::default(),server,std::net::UdpSocket::bind(bind)?,Arc::new(quinn::TokioRuntime))
    }
    let socket=Salamander(Arc::new(UdpSocket::bind(bind).await?),key.as_bytes().to_vec());
    let mut config=quinn::EndpointConfig::default();
    config.max_udp_payload_size(1450).map_err(|_|io::Error::other("UDP size"))?;
    Endpoint::new_with_abstract_socket(config,server,Arc::new(socket),Arc::new(quinn::TokioRuntime))
}
async fn inspect(addr:SocketAddr,name:&str,alpn:&[Vec<u8>],obfs:&str,verifier:Arc<WebPkiServerVerifier>)->R<Value>{
    let observed=Arc::new(Observer{verifier,leaf:OnceLock::new()});
    let mut tls=rustls::ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13]).map_err(|_|"无法初始化 TLS 1.3")?
        .dangerous().with_custom_certificate_verifier(observed.clone()).with_no_client_auth();
    tls.alpn_protocols=alpn.to_vec();
    let q=quinn::crypto::rustls::QuicClientConfig::try_from(tls).map_err(|_|"QUIC 初始化失败")?;
    let bind=if addr.is_ipv6(){SocketAddr::from(([0u16;8],0))}else{SocketAddr::from(([0u8;4],0))};
    let ep=endpoint(bind,obfs,None).await.map_err(|_|"无法创建 UDP 套接字，请检查 IP 协议支持")?;
    let conn=ep.connect_with(quinn::ClientConfig::new(Arc::new(q)),addr,name).map_err(|_|"域名或 SNI 无效")?;
    let verified=match conn.await {
        Ok(c)=>{ c.close(0u32.into(),b"");true },
        Err(_) if observed.leaf.get().is_some()=>false,
        Err(_)=>return Err("未收到证书，请检查 HY2 的 UDP 端口、SNI、ALPN 和混淆设置".into())
    };
    let hash=observed.leaf.get().ok_or("未收到服务端证书")?;
    Ok(json!({"pin":hash,"verified":verified,"address":addr.to_string(),"name":name}))
}

fn probe_ports(spec:&str,port:u16)->R<Vec<u16>>{
    if spec.is_empty() && port>0{return Ok(vec![port])}
    if spec.len()>256{return Err("跳端口过长".into())}
    let parse=|v:&str| v.parse::<u16>().ok().filter(|p|*p>0).ok_or("跳端口无效");
    let mut ports=Vec::new();
    for range in spec.split(','){
        let (first,last)=range.split_once('-').unwrap_or((range,range));
        let (a,b)=(parse(first)?,parse(last)?);
        if a>b{return Err("跳端口范围无效".into())}
        for p in [a,b]{
            if ports.len()<2&&!ports.contains(&p){ports.push(p)}
        }
    }
    Ok(ports)
}
async fn fetch(d:Value)->R<Value>{
    let get=|k:&str|d[k].as_str().unwrap_or("").trim();
    let host=get("host");
    let name=if get("sni").is_empty(){host}else{get("sni")};
    ServerName::try_from(name).map_err(|_|"SNI 或服务器名称无效")?;
    ServerName::try_from(host).map_err(|_|"服务器地址格式无效")?;
    let ports=probe_ports(get("ports"),d["port"].as_u64().and_then(|n|u16::try_from(n).ok()).unwrap_or(0))?;
    let obfs=match get("obfs"){
        ""=>"","salamander"=>d["obfsPassword"].as_str().filter(|x|!x.is_empty()).ok_or("缺少混淆密码")?,
        _=>return Err("当前混淆类型不支持自动读取指纹，请向节点提供方核对".into()),
    };
    let mut alpn:Vec<_>=d["alpn"].as_array().into_iter().flatten().filter_map(Value::as_str)
        .filter(|s|!s.is_empty()&&s.len()<=255).take(8).map(|s|s.as_bytes().to_vec()).collect();
    if alpn.is_empty(){alpn.push(b"h3".to_vec())}
    let family=get("family");
    let raw=host.parse::<IpAddr>().is_ok();
    let mut ips=Vec::new();
    for addr in tokio::net::lookup_host((host,ports[0])).await.map_err(|_|"服务器域名解析失败")?{
        let ip=addr.ip();
        if ip.is_multicast()||ip.is_unspecified()||ips.contains(&ip){continue}
        if ip.is_ipv6()&&d["ipv6"]==false{continue}
        if !raw&&((family=="ipv4"&&ip.is_ipv6())||(family=="ipv6"&&ip.is_ipv4())){continue}
        ips.push(ip);
    }
    if ips.is_empty(){return Err("没有可用地址，请检查 IPv6 开关和域名解析选项".into())}
    if family.ends_with("-prefer"){ips.sort_by_key(|ip|ip.is_ipv6()!=(family=="ipv6-prefer"))}
    if let Some(i)=ips.iter().position(|ip|ip.is_ipv6()!=ips[0].is_ipv6()){ips.swap(i,1)}
    ips.truncate(2);
    let roots=tokio::task::spawn_blocking(||{
        let mut roots=RootCertStore::empty();
        roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
        roots
    }).await.map_err(|_|"读取系统证书失败")?;
    let verifier=WebPkiServerVerifier::builder_with_provider(Arc::new(roots),provider())
        .build().map_err(|_|"系统受信任根证书不可用")?;
    let mut error="QUIC 超时，请检查节点 UDP 端口、混淆与网络连通性".to_owned();
    let ms=if ips.len()*ports.len()>1{3000}else{6500};
    for port in ports {
        for &ip in &ips{
            match timeout(Duration::from_millis(ms),inspect(SocketAddr::new(ip,port),name,&alpn,obfs,verifier.clone())).await{
                Ok(Ok(v))=>return Ok(v),
                Ok(Err(e))=>error=e,
                Err(_)=>{}
            }
        }
    }
    Err(error)
}
pub async fn read(d:Value)->R<Value>{
    timeout(Duration::from_secs(15),fetch(d)).await.map_err(|_|"获取证书超时，请检查网络和 UDP 端口")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hopping_bounds() {
        assert_eq!(probe_ports("", 443).unwrap(), vec![443]);
        assert_eq!(probe_ports("123,5000-6000", 443).unwrap(), vec![123,5000]);
        assert_eq!(probe_ports("5000-6000", 443).unwrap(), vec![5000,6000]);
        for spec in ["0","9-1","8080,65536","a","1-2-3"] {assert!(probe_ports(spec,443).is_err())}
    }

    #[tokio::test]
    async fn loopback_certificate() {
        let pair=rcgen::generate_simple_self_signed(vec!["hy2.test".into()]).unwrap();
        let cert=pair.cert.der().clone();
        let key=rustls::pki_types::PrivatePkcs8KeyDer::from(pair.signing_key.serialize_der());
        let mut tls=rustls::ServerConfig::builder_with_provider(provider())
            .with_protocol_versions(&[&rustls::version::TLS13]).unwrap()
            .with_no_client_auth().with_single_cert(vec![cert.clone()],key.into()).unwrap();
        tls.alpn_protocols=vec![b"h3".to_vec()];
        let server=quinn::ServerConfig::with_crypto(Arc::new(quinn::crypto::rustls::QuicServerConfig::try_from(tls).unwrap()));
        let mut roots=RootCertStore::empty();
        roots.add(cert.clone()).unwrap();
        let trusted=WebPkiServerVerifier::builder_with_provider(Arc::new(roots),provider()).build().unwrap();
        let hash=format!("{:x}",Sha256::digest(cert.as_ref()));
        for (bind,obfs,name,verified) in [
            ("127.0.0.1:0","","hy2.test",true),
            ("[::1]:0","","hy2.test",true),
            ("127.0.0.1:0","local-test-salt","hy2.test",true),
            ("127.0.0.1:0","","wrong.test",false),
        ] {
            let ep=endpoint(bind.parse().unwrap(),obfs,Some(server.clone())).await.unwrap();
            let addr=ep.local_addr().unwrap();
            let serve=tokio::spawn(async move{
                if let Some(incoming)=ep.accept().await{
                    if let Ok(conn)=incoming.await{conn.closed().await;}
                }
            });
            let data=timeout(Duration::from_secs(4),inspect(addr,name,&[b"h3".to_vec()],obfs,trusted.clone())).await.unwrap().unwrap();
            assert_eq!(data["pin"],hash);
            assert_eq!(data["verified"],verified);
            assert_eq!(data["address"],addr.to_string());
            serve.abort();
        }

        // End-to-end: reject an untrusted issuer but expose its observed leaf for manual checking.
        let ep=endpoint("127.0.0.1:0".parse().unwrap(),"",Some(server)).await.unwrap();
        let addr=ep.local_addr().unwrap();
        let serve=tokio::spawn(async move {
            if let Some(incoming)=ep.accept().await { let _=incoming.await; }
        });
        let data=read(json!({"host":"127.0.0.1","sni":"hy2.test","port":1,"ports":addr.port().to_string(),"ipv6":false})).await.unwrap();
        assert_eq!(data["verified"],false);
        assert_eq!(data["pin"],hash);
        assert_eq!(data["address"],addr.to_string());
        serve.abort();
        assert!(read(json!({"host":"::1","port":443,"ipv6":false})).await.is_err());
        assert!(read(json!({"host":"127.0.0.1","port":443,"obfs":"unknown"})).await.is_err());
    }
}
