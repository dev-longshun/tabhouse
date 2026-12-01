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

/// The address sites see from a profile with no proxy: this machine's exit
/// over its own interface, read from an IP-literal endpoint so no name has to
/// be resolved past the TUN client. `None` when there is no such interface or
/// the endpoint does not answer.
pub async fn public_ip() -> Option<String> {
  let interface = tokio::task::spawn_blocking(primary_interface)
    .await
    .ok()??;
  #[cfg(target_os = "macos")]
  let builder = reqwest::Client::builder().interface(&interface.name);
  #[cfg(not(target_os = "macos"))]
  let builder = reqwest::Client::builder();
  let client = builder
    .no_proxy()
    .timeout(std::time::Duration::from_secs(8))
    .build()
    .ok()?;
  let text = client
    .get("https://1.1.1.1/cdn-cgi/trace")
    .send()
    .await
    .ok()?
    .text()
    .await
    .ok()?;
  let ip = parse_trace_ip(&text)?;
  log::debug!("Direct exit resolved interface={}", interface.name);
  Some(ip)
}

fn parse_trace_ip(trace: &str) -> Option<String> {
  trace
    .lines()
    .find_map(|line| line.strip_prefix("ip="))
    .map(str::trim)
    .filter(|ip| ip.parse::<std::net::IpAddr>().is_ok())
    .map(str::to_string)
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
  fn the_exit_address_is_read_from_the_trace() {
    let trace = "fl=123\nh=1.1.1.1\nip=203.0.113.7\nts=1.2\nloc=CN\n";
    assert_eq!(parse_trace_ip(trace).as_deref(), Some("203.0.113.7"));
    assert_eq!(parse_trace_ip("ip=not-an-ip\n"), None);
  }

  #[tokio::test]
  async fn loopback_connects_without_a_bound_interface() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    assert!(connect(addr).await.is_ok());
  }
}
