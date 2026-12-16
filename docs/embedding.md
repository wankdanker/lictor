# Embedding Lictor in another program

Lictor's crates are libraries. A program that already talks to NATS can run an agent (register
its own services and checks) or an observer (read the catalog) in-process, over its **own** NATS
connection, instead of running a separate `lictor agent`.

| Crate | Use it for |
|---|---|
| `lictor-core` | `Agent`, `Observer`, `AgentConfig`, `RegistryConfig`, and the `Registry` trait |
| `lictor-store-nats` | `NatsStore`; with the `clyops` feature, the shared NATS command-line options |
| `lictor-types` | `ServiceRegistration`, `CheckDefinition`, `CheckKind`, `DiscoveryQuery` |

## One NATS connection

`NatsStore::from_client` wraps a client you already have, and `NatsStore::client` hands it back.
Clone the client: the agent and the rest of your program share one connection, one set of
credentials and one entry in NATS monitoring.

```rust
use lictor_core::{Agent, AgentConfig, Registry};
use lictor_store_nats::NatsStore;
use lictor_types::{CheckDefinition, CheckKind, ServiceRegistration};
use std::sync::Arc;

let client = async_nats::connect("nats://127.0.0.1:4222").await?;
let store = Arc::new(NatsStore::from_client(client.clone()));

let mut cfg = AgentConfig::new(node_id);          // persistent per host; see below
cfg.agent_version = format!("myapp {}", env!("CARGO_PKG_VERSION"));
let agent = Agent::start(store, cfg).await?;

let mut svc = ServiceRegistration::new("myapp-worker", 8000);
svc.metadata.insert("slots".into(), "48".into());
svc.checks.push(CheckDefinition::new(CheckKind::Http {
    url: "http://127.0.0.1:8000/health".into(),
    method: "GET".into(),
    headers: Default::default(),
    tls_skip_verify: false,
}));
agent.register(svc).await?;

// `client` is still yours: JetStream, request/reply, anything else.
```

On shutdown call `agent.shutdown(true)` to leave (remove the node's membership at once) rather
than waiting for its lease to expire.

`Observer::start(store, RegistryConfig::default())` gives a read-only catalog (`discover`,
`watch`, `list_services`, `list_nodes`) without registering a node: what a gateway or dashboard
needs.

## Node ids and fencing

An agent's node id should survive restarts (the `lictor` binary keeps it in
`<data-dir>/node-id`). A new id at each start works, but leaves the previous run's registrations
behind until `stale_retention` removes them. Two processes with the same node id fence each other:
the older one stops with `is_fenced()`. See [architecture.md](architecture.md#generations-and-fencing).

## Command-line options

With the `clyops` feature, `lictor_store_nats::cli` registers the same NATS flags `lictor` uses on
your CLYOPS command line, under your own variable prefix:

```rust
lictor_store_nats::cli::register(&mut cli, "MYAPP");    // --nats-url / MYAPP_NATS_URL, --nats-creds, ...
// after parsing:
let options = lictor_store_nats::cli::options(cli.values(), "MYAPP", Some("myapp".into()));
let store = NatsStore::connect(&options).await?;
```

The options are `--nats-url` (comma-separated), `--nats-creds`, `--nats-nkey`, `--nats-user`,
`--nats-password`, `--nats-token`, `--nats-tls-ca`, `--nats-tls-cert`, `--nats-tls-key` and
`--nats-tls-required`, each also read from `<PREFIX>_NATS_<NAME>`.

## Service metadata conventions

Metadata is a flat string map, copied to every discovery result. Keep values short, prefix keys
that only your program reads (`myapp.slots`), and put anything that changes often in a TTL check's
output or your own messages rather than re-registering: a registration is written once and not
meant to be rewritten every few seconds.
