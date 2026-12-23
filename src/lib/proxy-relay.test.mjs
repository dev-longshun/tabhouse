import assert from "node:assert/strict";
import test from "node:test";
import {
  filterRelayCandidates,
  isEligibleForDefaultRelay,
  isLoopbackProxyHost,
} from "./proxy-relay.ts";

function makeProxy(overrides = {}) {
  return {
    id: "p1",
    name: "Proxy 1",
    proxy_settings: {
      proxy_type: "socks5",
      host: "203.0.113.10",
      port: 1080,
    },
    ...overrides,
  };
}

test("filterRelayCandidates keeps only eligible single-hop regular proxies", () => {
  const proxies = [
    makeProxy({ id: "relay-socks5", name: "DMIT" }),
    makeProxy({
      id: "relay-http",
      name: "HTTP Relay",
      proxy_settings: {
        proxy_type: "HTTP",
        host: "127.0.0.1",
        port: 7890,
      },
    }),
    makeProxy({
      id: "cloud",
      name: "Cloud",
      is_cloud_managed: true,
    }),
    makeProxy({
      id: "derived",
      name: "Derived",
      is_cloud_derived: true,
    }),
    makeProxy({
      id: "chained",
      name: "Exit via DMIT",
      relay_proxy_id: "relay-socks5",
    }),
    makeProxy({
      id: "vless",
      name: "VLESS",
      proxy_settings: {
        proxy_type: "vless",
        host: "203.0.113.20",
        port: 443,
      },
    }),
    makeProxy({
      id: "ss",
      name: "Shadowsocks",
      proxy_settings: {
        proxy_type: "shadowsocks",
        host: "203.0.113.30",
        port: 8388,
      },
    }),
  ];

  assert.deepEqual(
    filterRelayCandidates(proxies).map((p) => p.id),
    ["relay-socks5", "relay-http"],
  );
  assert.deepEqual(
    filterRelayCandidates(proxies, "relay-socks5").map((p) => p.id),
    ["relay-http"],
  );
});

test("isLoopbackProxyHost detects IPv4/IPv6 loopback and localhost variants", () => {
  for (const host of [
    "127.0.0.1",
    "127.0.0.2",
    "localhost",
    "LOCALHOST",
    "localhost.",
    "sub.localhost",
    "::1",
    "[::1]",
    "0:0:0:0:0:0:0:1",
    " 127.0.0.1 ",
  ]) {
    assert.equal(isLoopbackProxyHost(host), true, `${host} must be loopback`);
  }

  for (const host of [
    "",
    "203.0.113.10",
    "198.51.100.20",
    "128.0.0.1",
    "proxy.example.com",
    "localhost.example.com",
    "2001:db8::1",
  ]) {
    assert.equal(
      isLoopbackProxyHost(host),
      false,
      `${host} must not be loopback`,
    );
  }
});

test("isEligibleForDefaultRelay allows public regular proxies and skips loopback and Xray", () => {
  assert.equal(isEligibleForDefaultRelay("socks5", "203.0.113.10"), true);
  assert.equal(isEligibleForDefaultRelay("http", "proxy.example.com"), true);
  assert.equal(isEligibleForDefaultRelay("ss", "198.51.100.20"), true);
  assert.equal(isEligibleForDefaultRelay("socks5", "127.0.0.1"), false);
  assert.equal(isEligibleForDefaultRelay("http", "localhost"), false);
  assert.equal(isEligibleForDefaultRelay("socks5", "::1"), false);
  assert.equal(isEligibleForDefaultRelay("vless", "203.0.113.10"), false);
  assert.equal(isEligibleForDefaultRelay("hy2", "203.0.113.10"), false);
});
