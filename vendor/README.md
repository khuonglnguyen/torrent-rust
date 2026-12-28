# Vendored crates

## librqbit-tracker-comms 9.1.0

Copied from crates.io ([source](https://github.com/ikatson/rqbit/tree/main/crates/tracker_comms), Apache-2.0). The only change is in `UdpTrackerClient::new`: when an IPv6 socket can't be opened, it uses IPv4. Without it, the app can't start on systems with IPv6 turned off.

When upgrading `librqbit`, check whether upstream does this itself. If so, delete this directory and the `[patch.crates-io]` section in the root `Cargo.toml`; otherwise copy the new version and apply the change again.
