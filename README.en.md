# socksfp · Per-account TCP fingerprints for SOCKS5

**One egress IP. One SOCKS5 port. Four TCP SYN profiles.**

Connect a Windows PC, an iPhone and an Android phone to a conventional Linux SOCKS5 server. The destination normally sees TCP handshakes created by the same Linux kernel. With socksfp, each device selects an outbound TCP profile through its SOCKS5 credentials. The server address and port stay the same.

[Download](https://github.com/aidever/socksfp/releases/latest) · [Compare fingerprints](https://aidever.github.io/socksfp/en/tcp-fingerprint/) · [Install](https://aidever.github.io/socksfp/en/install/) · [REST API](https://aidever.github.io/socksfp/en/api/) · [中文](README.md)

## What changes when I switch accounts?

A subscription generates four username/password pairs. Here is an example with the prefix `demo`. These are the [profile targets](core/src/template.rs).

| Device | Example SOCKS5 username | Initial TTL | Window scale | SYN window | TCP option order |
| --- | --- | ---: | ---: | ---: | --- |
| Windows | `demo-windows` | 128 | 8 | 65535 | MSS NOP WS NOP NOP SACK |
| iOS / macOS | `demo-apple` | 64 | 6 | 65535 | MSS NOP WS NOP NOP TS SACK EOL |
| Android | `demo-android` | 64 | 9 | 65535 | MSS SACK TS NOP WS |
| Linux | `demo-linux` | 64 | 7 | 64240 | MSS SACK TS NOP WS |

**Measured on a Linux test link.** With profiles off, all four connections had TTL / WS of `64 / 7`. With default `socket` mode, Windows produced `128 / 7`, iOS / macOS `64 / 6`, and Android and Linux both produced `64 / 7`. Actual scales depend on kernel behavior and receive buffer limits. The option order stayed the same.

**Rewriting the SYN window and option layout requires TC eBPF at the final egress.** The module compiled here, but the test environment did not permit live kernel verification. [Test conditions and results](https://aidever.github.io/socksfp/en/tcp-fingerprint/)

Profiles affect new outbound TCP connections only. They do not change the browser, HTTP User-Agent or TLS ClientHello, and cannot reproduce an entire OS network stack. UDP has no TCP SYN.

## Where does it fit?

- **Self-hosting.** Any client that supports SOCKS5 username/password authentication can select a profile. iPhones and Macs share one iOS / macOS profile.
- **Existing proxy stack.** If the entry service can select SOCKS5 credentials per device, keep your current client protocol and use socksfp for the final TCP connection.
- **Service providers.** One provisioning request creates a subscription with four credentials. Assign dedicated or shared source IPs and manage quotas independently.

Credentials for a third-party residential proxy do not give you control over the upstream server’s TCP handshake.

## Subscriptions and egress IPs

The four credentials share one subscription’s byte allowance, bandwidth and concurrency limits. A user can have multiple subscriptions. Sharing an IP across subscriptions does not share passwords or quotas.

![socksfp console showing traffic by Windows, iOS / macOS, Android and Linux profile](docs/assets/console.png)

The Rust binary includes a web console and SQLite, with a CLI, REST API and webhooks. Set egress capacity to one for exclusive allocation. Pausing or expiring a subscription keeps its slot reserved until release.

## Try the web console

Unpack the Linux x86_64 release on a machine with glibc 2.34 or later. Run `./socksfp demo`, then open [the local demo](http://127.0.0.1:9080). It uses an in-memory database and starts no proxy listener. For a source build, install Rust stable, a C toolchain, make, Node.js 22.12+ and npm, then run `make demo`.

## Run a node

1. Run `./socksfp check` and `./socksfp serve`. In another terminal, run `./socksfp token` from the same directory.
2. Sign in locally on port 9080. Select an existing interface and IP, create an egress, then assign a subscription to a user. The console currently uses Chinese labels.
3. The SOCKS5 listener defaults to 127.0.0.1:1080. Use trusted transport for username/password authentication. Keep the management API on loopback. For remote access use an SSH tunnel.
4. TCP CONNECT and optional UDP ASSOCIATE are supported. BIND and fragmented UDP requests are unsupported. UDP has no TCP SYN.
5. For the systemd service, configuration, backup and rollback see the [installation guide](https://aidever.github.io/socksfp/en/install/) and [configuration example](deploy/config.toml).

## Operator integration

The business API supports idempotent provisioning, renewal, top-ups, transfer and release. Use [OpenAPI](docs/openapi.json) and [integration notes](https://aidever.github.io/socksfp/en/api/). Account and usage data live in SQLite. Validate metering under your own workload before using it for settlement.

## License

Starting with v0.1.1, original project material uses [MIT + NO CLAUDE (MITNC-1.0)](LICENSE), a source-available license. Section 2 defines the Anthropic exclusion and the terms for independent users. The v0.1.0 release remains under its original MIT terms. See [NOTICE](NOTICE) for the MIT-licensed ssfp portions and the dual-licensed BPF source.
