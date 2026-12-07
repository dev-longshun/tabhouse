//! A profile with no proxy reaches sites over this machine's own network
//! interface, past any system VPN or TUN (Clash Verge, Surge, ...) that
//! routes every other app.
//!
//! A TUN client captures traffic with routes such as `1/8` and `128.0/1`
//! through its utun device. A socket bound to the physical interface with
//! `IP_BOUND_IF` takes that interface's scoped default route instead, which is
//! how the TUN client itself avoids a loop. Names are resolved through the
//! same bound route (see `default_dns`), because the system resolver answers
//! with the TUN client's fake addresses.

use std::io;
use std::net::SocketAddr;
use std::sync::OnceLock;

use tokio::net::TcpStream;

static BOUND: OnceLock<Option<Interface>> = OnceLock::new();

#[derive(Debug, Clone)]
pub struct Interface {
  pub name: String,
  #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
  index: u32,
}

/// The resolver a bound route uses when the profile names none. AliDNS over
/// HTTPS: reachable in mainland China, answers with addresses near the exit.
pub const DEFAULT_DNS: &str = "223.5.5.5";

/// Binds this process's direct connections to the primary physical
/// interface. Called once by a worker whose profile has no upstream.
pub fn bind_direct_connections() -> Option<Interface> {
  BOUND.get_or_init(primary_interface).clone()
}

pub fn bound() -> Option<&'static Interface> {
  BOUND.get().and_then(Option::as_ref)
}

#[cfg(target_os = "macos")]
fn primary_interface() -> Option<Interface> {
  let output = std::process::Command::new("/usr/sbin/scutil")
    .stdin(std::process::Stdio::piped())
    .stdout(std::process::Stdio::piped())
    .spawn()
    .and_then(|mut child| {
      use std::io::Write;
      if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(b"show State:/Network/Global/IPv4\n")?;
      }
      child.wait_with_output()
    })
    .ok()?;
  let text = String::from_utf8_lossy(&output.stdout);
  let name = parse_primary_interface(&text)?;
  let c_name = std::ffi::CString::new(name.clone()).ok()?;
  let index = unsafe { libc::if_nametoindex(c_name.as_ptr()) };
  (index != 0).then_some(Interface { name, index })
}

#[cfg(not(target_os = "macos"))]
fn primary_interface() -> Option<Interface> {
  None
}

/// Asked at the same time; the first address wins. Reach differs by country:
/// HTTPS to 1.1.1.1 times out from mainland China, where the first one
/// answers, so no single endpoint can be relied on.
const ECHO_ENDPOINTS: [&str; 3] = [
  "https://ip.3322.net/",
  "https://checkip.amazonaws.com/",
  "https://1.1.1.1/cdn-cgi/trace",
];

/// `DEFAULT_DNS` over HTTPS at its IP literal, so a name is resolved over the
/// bound route instead of by the system resolver, which a TUN client answers
/// with fake addresses.
const DOH_RESOLVE: &str = "https://223.5.5.5/resolve";

/// Below the launch gate's 8s probe timeout, so a slow endpoint cannot make
/// the gate give up on an exit another endpoint already reported.
const ECHO_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// The address sites see from a profile with no proxy: this machine's exit
/// over its own interface, the route the profile's traffic takes. `None` when
/// there is no such interface; `Some(Err)` when there is one but no endpoint
/// reported the exit over it.
pub async fn public_ip() -> Option<Result<String, String>> {
  let interface = tokio::task::spawn_blocking(primary_interface)
    .await
    .ok()??;
  Some(probe_exit(&interface).await)
}

async fn probe_exit(interface: &Interface) -> Result<String, String> {
  use futures_util::stream::{FuturesUnordered, StreamExt};

  let mut attempts: FuturesUnordered<_> = ECHO_ENDPOINTS
    .iter()
    .map(|url| ask_echo(interface, url))
    .collect();
  let mut errors = Vec::new();
  while let Some(answer) = attempts.next().await {
    match answer {
      Ok(ip) => {
        log::debug!("Direct exit resolved interface={}", interface.name);
        return Ok(ip);
      }
      Err(e) => errors.push(e),
    }
  }
  Err(errors.join("; "))
}

async fn ask_echo(interface: &Interface, url: &str) -> Result<String, String> {
  let parsed = url::Url::parse(url).map_err(|e| format!("{url}: {e}"))?;
  let host = parsed.host_str().ok_or_else(|| format!("{url}: no host"))?;
  let mut builder = bound_client(interface);
  if host.parse::<std::net::IpAddr>().is_err() {
    let addr = resolve_v4(interface, host)
      .await
      .map_err(|e| format!("{url}: {e}"))?;
    let port = parsed.port_or_known_default().unwrap_or(443);
    builder = builder.resolve(host, SocketAddr::new(addr.into(), port));
  }
  let client = builder.build().map_err(|e| format!("{url}: {e}"))?;
  let text = client
    .get(url)
    .send()
    .await
    .and_then(reqwest::Response::error_for_status)
    .map_err(|e| format!("{url}: {e}"))?
    .text()
    .await
    .map_err(|e| format!("{url}: {e}"))?;
  parse_echo_ip(&text).ok_or_else(|| format!("{url}: no address in the answer"))
}

async fn resolve_v4(interface: &Interface, host: &str) -> Result<std::net::Ipv4Addr, String> {
  let client = bound_client(interface).build().map_err(|e| e.to_string())?;
  let url = url::Url::parse_with_params(DOH_RESOLVE, [("name", host), ("type", "A")])
    .map_err(|e| format!("resolve: {e}"))?;
  let answer: serde_json::Value = client
    .get(url)
    .send()
    .await
    .and_then(reqwest::Response::error_for_status)
    .map_err(|e| format!("resolve: {e}"))?
    .json()
    .await
    .map_err(|e| format!("resolve: {e}"))?;
  first_a_record(&answer).ok_or_else(|| "resolve: no A record".to_string())
}

/// A client on the physical interface that never uses the system proxy.
fn bound_client(interface: &Interface) -> reqwest::ClientBuilder {
  #[cfg(target_os = "macos")]
  let builder = reqwest::Client::builder().interface(&interface.name);
  #[cfg(not(target_os = "macos"))]
  let builder = {
    let _ = interface;
    reqwest::Client::builder()
  };
  builder.no_proxy().timeout(ECHO_TIMEOUT)
}

/// The first A record of a DNS JSON answer (`/resolve`), past any CNAME.
fn first_a_record(answer: &serde_json::Value) -> Option<std::net::Ipv4Addr> {
  answer
    .get("Answer")?
    .as_array()?
    .iter()
    .filter(|record| record.get("type").and_then(serde_json::Value::as_u64) == Some(1))
    .find_map(|record| record.get("data")?.as_str()?.parse().ok())
}

/// The address in an echo answer: a bare address, or a Cloudflare trace's
/// `ip=` line.
fn parse_echo_ip(answer: &str) -> Option<String> {
  answer
    .lines()
    .find_map(|line| line.strip_prefix("ip="))
    .unwrap_or(answer)
    .trim()
    .parse::<std::net::IpAddr>()
    .ok()
    .map(|ip| ip.to_string())
}

/// `PrimaryInterface : en0` from `scutil`, unless it names a tunnel.
fn parse_primary_interface(scutil: &str) -> Option<String> {
  let name = scutil.lines().find_map(|line| {
    let (key, value) = line.split_once(':')?;
    (key.trim() == "PrimaryInterface").then(|| value.trim().to_string())
  })?;
  let tunnel = ["utun", "tun", "tap", "ppp", "ipsec", "wg"]
    .iter()
    .any(|prefix| name.starts_with(prefix));
  (!name.is_empty() && !tunnel).then_some(name)
}

/// `TcpStream::connect`, through the bound interface when there is one.
/// Loopback stays unbound: a local proxy or helper is not on that interface.
pub async fn connect(addr: SocketAddr) -> io::Result<TcpStream> {
  #[cfg(target_os = "macos")]
  if let Some(interface) = bound().filter(|_| !addr.ip().is_loopback()) {
    let socket = if addr.is_ipv4() {
      tokio::net::TcpSocket::new_v4()?
    } else {
      tokio::net::TcpSocket::new_v6()?
    };
    bind_socket(&socket, addr.is_ipv4(), interface.index)?;
    return socket.connect(addr).await;
  }
  TcpStream::connect(addr).await
}

#[cfg(target_os = "macos")]
fn bind_socket(socket: &tokio::net::TcpSocket, ipv4: bool, index: u32) -> io::Result<()> {
  use std::os::fd::AsRawFd;
  let (level, option) = if ipv4 {
    (libc::IPPROTO_IP, libc::IP_BOUND_IF)
  } else {
    (libc::IPPROTO_IPV6, libc::IPV6_BOUND_IF)
  };
  let value = index as libc::c_int;
  let result = unsafe {
    libc::setsockopt(
      socket.as_raw_fd(),
      level,
      option,
      std::ptr::addr_of!(value).cast(),
      std::mem::size_of::<libc::c_int>() as libc::socklen_t,
    )
  };
  if result == 0 {
    Ok(())
  } else {
    Err(io::Error::last_os_error())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_primary_interface_is_read_and_tunnels_are_refused() {
    let shown = "<dictionary> {\n  PrimaryInterface : en0\n  PrimaryService : 1A2B\n  Router : 192.0.2.1\n}\n";
    assert_eq!(parse_primary_interface(shown).as_deref(), Some("en0"));
    let tunnel = "<dictionary> {\n  PrimaryInterface : utun4\n}\n";
    assert_eq!(parse_primary_interface(tunnel), None);
    assert_eq!(parse_primary_interface("No such key\n"), None);
  }

  #[test]
  fn the_exit_address_is_read_from_a_trace_or_a_bare_answer() {
    let trace = "fl=123\nh=1.1.1.1\nip=203.0.113.7\nts=1.2\nloc=CN\n";
    assert_eq!(parse_echo_ip(trace).as_deref(), Some("203.0.113.7"));
    assert_eq!(
      parse_echo_ip("198.51.100.4\n").as_deref(),
      Some("198.51.100.4")
    );
    assert_eq!(parse_echo_ip("ip=not-an-ip\n"), None);
    assert_eq!(parse_echo_ip("<html>blocked</html>"), None);
  }

  #[test]
  fn the_a_record_is_taken_past_a_cname() {
    let answer = serde_json::json!({
      "Status": 0,
      "Answer": [
        {"name": "ip.example.", "type": 5, "data": "edge.example."},
        {"name": "edge.example.", "type": 1, "data": "192.0.2.9"}
      ]
    });
    assert_eq!(first_a_record(&answer), Some("192.0.2.9".parse().unwrap()));
    let empty = serde_json::json!({"Status": 0, "Authority": []});
    assert_eq!(first_a_record(&empty), None);
  }

  #[tokio::test]
  async fn loopback_connects_without_a_bound_interface() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    assert!(connect(addr).await.is_ok());
  }
}
