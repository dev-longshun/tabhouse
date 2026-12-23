import type { StoredProxy } from "@/types";

export const NO_RELAY_VALUE = "__none__";

export const SUPPORTED_RELAY_TYPES = new Set([
  "socks5",
  "http",
  "https",
  "httpstls",
]);

const XRAY_PROXY_TYPES = new Set([
  "vless",
  "vmess",
  "trojan",
  "hysteria2",
  "hy2",
]);

function normalizeProxyType(proxyType: string): string {
  const lowered = proxyType.trim().toLowerCase();
  if (lowered === "shadowsocks") return "ss";
  if (lowered === "hy2") return "hysteria2";
  return lowered;
}

/**
 * Whether `proxy` can serve as a first-hop relay (Via Proxy):
 * regular SOCKS5/HTTP/HTTPS/HTTPSTLS protocol, not cloud-managed/derived,
 * not already chained through another relay, and not `excludeProxyId`.
 */
export function isSupportedRelayCandidate(
  proxy: StoredProxy,
  excludeProxyId?: string,
): boolean {
  if (excludeProxyId && proxy.id === excludeProxyId) return false;
  if (proxy.is_cloud_managed || proxy.is_cloud_derived) return false;
  if (proxy.relay_proxy_id) return false;
  return SUPPORTED_RELAY_TYPES.has(
    normalizeProxyType(proxy.proxy_settings.proxy_type),
  );
}

export function filterRelayCandidates(
  proxies: StoredProxy[],
  excludeProxyId?: string,
): StoredProxy[] {
  return proxies.filter((proxy) =>
    isSupportedRelayCandidate(proxy, excludeProxyId),
  );
}

const IPV4_RE = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/;

/**
 * Whether `host` points to a loopback address (`localhost`, `127.0.0.0/8`,
 * `::1`). Mirrors `proxy_manager::is_loopback_proxy_host` in Rust.
 */
export function isLoopbackProxyHost(host: string): boolean {
  const trimmed = host.trim();
  if (!trimmed) return false;
  const unbracketed =
    trimmed.startsWith("[") && trimmed.endsWith("]")
      ? trimmed.slice(1, -1)
      : trimmed;
  const lowered = unbracketed.replace(/\.+$/, "").toLowerCase();
  if (lowered === "localhost" || lowered.endsWith(".localhost")) {
    return true;
  }
  if (lowered === "::1" || lowered === "0:0:0:0:0:0:0:1") {
    return true;
  }
  const match = IPV4_RE.exec(unbracketed);
  if (!match) return false;
  const octets = match.slice(1).map((part) => Number(part));
  if (octets.some((octet) => octet > 255)) return false;
  return octets[0] === 127;
}

/**
 * Whether a newly created or imported proxy is eligible to inherit the app's
 * default first-hop relay.
 */
export function isEligibleForDefaultRelay(
  proxyType: string,
  host: string,
): boolean {
  return (
    !XRAY_PROXY_TYPES.has(normalizeProxyType(proxyType)) &&
    !isLoopbackProxyHost(host)
  );
}
