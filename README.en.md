# socksfp · Multi-IP SOCKS5 proxy server for Linux

[中文](README.md) · [Overview](https://aidever.github.io/socksfp/en/) · [Installation](https://aidever.github.io/socksfp/en/install/) · [REST API](https://aidever.github.io/socksfp/en/api/) · [Releases](https://github.com/aidever/socksfp/releases/latest)

**socksfp** is a self-hosted, authenticated SOCKS5 server written in Rust. Bind each subscription to a local source IP and network interface, set bandwidth and traffic limits, and manage accounts in an embedded web console or from your billing system.

![socksfp console showing traffic, egress capacity and expiring subscriptions with demo data](docs/assets/console.png)

## How subscriptions work

One user can have several subscriptions. Each subscription has one egress and four separate credentials for Windows, Apple, Android and Linux. The four accounts share the subscription’s byte allowance, bandwidth and concurrent connection limit. A shared egress has its own aggregate limits. Sharing an IP never shares credentials.

Set egress capacity to one for exclusive allocation. Pausing or expiring a subscription keeps the slot reserved. Releasing it disables the four accounts and frees the slot. An unavailable egress does not silently fall back to another IP.

## Try the web console

Unpack the Linux x86_64 release on a machine with glibc 2.34 or later. Run `./socksfp demo`, then open [the local demo](http://127.0.0.1:9080). It uses an in-memory database and starts no proxy listener. For a source build, install Rust stable, a C toolchain, make, Node.js 22.12+ and npm, then run `make demo`.

## Run a node

1. Run `./socksfp check` and `./socksfp serve`. In another terminal, run `./socksfp token` from the same directory.
2. Sign in locally on port 9080. Select an existing interface and IP, create an egress, then assign a subscription to a user. The console currently uses Chinese labels.
3. The SOCKS5 listener defaults to 127.0.0.1:1080. Use trusted transport for username/password authentication. Keep the management API on loopback. For remote access use an SSH tunnel.
4. TCP CONNECT and optional UDP ASSOCIATE are supported. BIND and fragmented UDP requests are unsupported. UDP has no TCP SYN.
5. For the systemd service, configuration, backup and rollback see the [installation guide](https://aidever.github.io/socksfp/en/install/) and [configuration example](deploy/config.toml).

## What do the TCP profiles change?

The default socket mode sets TTL or hop limit and TCP window constraints. TCP SYN option rewriting requires an eBPF build, appropriate kernel permissions and an explicitly configured interface. This affects connections originated on that node only. It cannot change a third-party upstream proxy’s TCP stack or reproduce an entire operating system. The kernel rewrite path still needs independent validation on a supported host.

## Operator integration

The business API supports idempotent provisioning, renewal, top-ups, transfer and release. Use [OpenAPI](docs/openapi.json) and [integration notes](https://aidever.github.io/socksfp/en/api/). Account and usage data live in SQLite. Validate metering under your own workload before using it for settlement.

## License

Starting with v0.1.1, original project material uses [MIT + NO CLAUDE (MITNC-1.0)](LICENSE), a source-available license. Section 2 defines the Anthropic exclusion and the terms for independent users. The v0.1.0 release remains under its original MIT terms. See [NOTICE](NOTICE) for the MIT-licensed ssfp portions and the dual-licensed BPF source.
