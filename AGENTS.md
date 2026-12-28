# AGENTS.md — lemonfiber-plugins/grafana

> **Start at the roadmap and board on [lemonfiber.app](https://lemonfiber.app),
> rendered from the report of where every unreleased version stands. Then the
> rules** every repository shares:
> [working in the repositories](https://github.com/lemonfiber/spec/blob/main/50-governance/working-in-the-repositories.md)
> and [the rules for agents](https://github.com/lemonfiber/spec/blob/main/50-governance/ai-contributors.md).
> This file holds only what is true of this repository.

## What this repo is

Grafana as a first-party lemonfiber plugin, the metrics renderer behind `metrics.render`:
`plugin.toml` and the adapter that speaks the `metrics.render@1` contract in front of
Grafana. The adapter is the Rust crate at the root, built on `lemonfiber-adapter-kit` from
the core at the commit `Cargo.toml` pins, into the image the `Dockerfile` builds.
`release.yml` publishes that image from every commit on `main` and from the train's tag.

## The rules you cannot break

- **The plugin id is the service's id** (`ARCH-R266`).
- **Grafana runs `lemonfiber-grafana`'s image** (`OPS-R93`), which sends nothing off the
  machine (`K1-R1`): its usage report, update checks, news feed, avatars, feedback links,
  external snapshots, plugin preinstall, sign-up and anonymous access are off in it. Its
  pin moves by that repository's rolling pull request.
- **Grafana is held inside the stack** (`network.internal`), and reaches the core only
  where the operator approves `core@grafana` (`ARCH-R990`). The manifest cannot ask for it.
- **The administrator's password and the secret key are minted** (`admin-password`,
  `secret-key`). The manifest never names one, and no recording holds one.
- **The adapter's files are `provisioning/datasources/lemonfiber.yaml` and each
  `provisioning/dashboards/*.json`.** Each is written whole and owner-only, and a
  dashboard's that is no longer generated is taken away. The starting files under
  `config/grafana/` (`ARCH-R271`) make the two directories and name the folder.
- **The renderer's key is in `lemonfiber.yaml` and nowhere else.** Grafana drops a
  datasource's credentials when it reads a file that leaves them out, at its next start
  among others, so the file keeps the key.
- **The datasource trusts one certificate**, the one whose digest lemonfiber hands over,
  checked under the name that certificate is made out to. `tlsSkipVerify` is never set.
- **No `$` reaches the datasource's file unescaped.** Grafana expands variables in it, so
  every `$` is written `$$`.
- **Grafana takes a change up without restarting**, through its administration API, and
  `provision` answers once Grafana holds the dashboards.
- **Recordings are taken, never written by hand**, with `lemonfiber plugin record`: each
  proof's under `recordings/`, each case of the contract's under `conformance/`. The
  `recordings` job takes every one again with the adapter built from the tree.
- **No `unwrap`, `expect`, `panic` or indexing** outside tests. The lints in `Cargo.toml`
  are the core's.
- **The core's crates move with the train.** The `rev` in `Cargo.toml` is the core commit
  `targets.toml` names, the same for every `lemonfiber-*` crate.
- **Every image is pinned by digest.** The tag is the readable name for it and is never
  resolved.
