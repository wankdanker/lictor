//! NATS connection options for a CLYOPS command line (feature `clyops`).
//!
//! Lictor and programs that embed it register the same flags, environment
//! variables and TLS/credentials handling with one call, differing only in
//! the variable prefix: `register(&mut cli, "LICTOR")` gives `--nats-url` /
//! `LICTOR_NATS_URL`, `register(&mut cli, "GPUQ")` gives `--nats-url` /
//! `GPUQ_NATS_URL`.

use crate::NatsOptions;
use clyops::{Cli, Values};

/// The default `--nats-url`.
pub const DEFAULT_NATS_URL: &str = "nats://127.0.0.1:4222";

fn var(prefix: &str, name: &str) -> String {
    format!("{prefix}_NATS_{name}")
}

/// Register the NATS connection options on `cli`, in the group "NATS".
#[rustfmt::skip]
pub fn register(cli: &mut Cli, prefix: &str) {
    let v = |n: &str| var(prefix, n);
    cli.opt(&v("URL"), "nats-url", "", DEFAULT_NATS_URL, "NATS server URL(s), comma-separated").group("NATS");
    cli.opt(&v("CREDS"), "nats-creds", "", "optional", "NATS credentials (.creds) file").rule("file:readable").group("NATS");
    cli.opt(&v("NKEY"), "nats-nkey", "", "optional", "File holding an NKey seed").rule("file:readable").group("NATS");
    cli.opt(&v("USER"), "nats-user", "", "optional", "NATS user name").group("NATS");
    cli.opt(&v("PASSWORD"), "nats-password", "", "optional", "NATS password").rule("secret").group("NATS");
    cli.opt(&v("TOKEN"), "nats-token", "", "optional", "NATS token").rule("secret").group("NATS");
    cli.opt(&v("TLS_CA"), "nats-tls-ca", "", "optional", "CA certificate (PEM) for the NATS server").rule("file:readable").group("NATS");
    cli.opt(&v("TLS_CERT"), "nats-tls-cert", "", "optional", "Client certificate (PEM) for mutual TLS").rule("file:readable").group("NATS");
    cli.opt(&v("TLS_KEY"), "nats-tls-key", "", "optional", "Client key (PEM) for mutual TLS").rule("file:readable").group("NATS");
    cli.opt(&v("TLS_REQUIRED"), "nats-tls-required", "", "flag", "Require TLS to NATS").group("NATS");
    cli.requires("nats-tls-cert", &["nats-tls-key"]);
    cli.requires("nats-tls-key", &["nats-tls-cert"]);
}

/// Build [`NatsOptions`] from options registered by [`register`] with the same `prefix`.
///
/// `name` is the client name shown in NATS monitoring. Connection timeout and
/// retry behaviour are left at their defaults for the caller to set.
pub fn options(v: &Values, prefix: &str, name: Option<String>) -> NatsOptions {
    let get = |n: &str| {
        let s = v.str(&var(prefix, n));
        (!s.is_empty()).then(|| s.to_string())
    };
    NatsOptions {
        servers: v
            .str(&var(prefix, "URL"))
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        name,
        credentials_file: get("CREDS").map(Into::into),
        nkey_file: get("NKEY").map(Into::into),
        user: get("USER"),
        password: get("PASSWORD"),
        token: get("TOKEN"),
        tls_ca: get("TLS_CA").map(Into::into),
        tls_cert: get("TLS_CERT").map(Into::into),
        tls_key: get("TLS_KEY").map(Into::into),
        require_tls: v.bool(&var(prefix, "TLS_REQUIRED")),
        connect_timeout: None,
        retry_on_initial_connect: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Values {
        let mut cli = Cli::new();
        cli.name("t");
        cli.env(Vec::<(String, String)>::new());
        register(&mut cli, "TESTX");
        assert!(matches!(cli.parse(args), clyops::Parsed::Ok));
        cli.values().clone()
    }

    #[test]
    fn defaults_to_local_server() {
        let o = options(&parse(&[]), "TESTX", None);
        assert_eq!(o.servers, vec![DEFAULT_NATS_URL.to_string()]);
        assert!(o.user.is_none() && o.password.is_none() && o.token.is_none());
        assert!(!o.require_tls);
    }

    #[test]
    fn flags_map_to_options() {
        let v = parse(&[
            "--nats-url",
            "nats://a:4222, nats://b:4222",
            "--nats-user",
            "u",
            "--nats-password",
            "p",
            "--nats-tls-required",
        ]);
        let o = options(&v, "TESTX", Some("me".into()));
        assert_eq!(o.servers, vec!["nats://a:4222".to_string(), "nats://b:4222".to_string()]);
        assert_eq!(o.user.as_deref(), Some("u"));
        assert_eq!(o.password.as_deref(), Some("p"));
        assert_eq!(o.name.as_deref(), Some("me"));
        assert!(o.require_tls);
    }
}
