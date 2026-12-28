# Grafana for lemonfiber

**Draws what your stack's services measure of themselves, on dashboards you can add your
own to.** lemonfiber draws these dashboards in its web interface too. Install this plugin
when you want to look closer, or to build a dashboard of your own.

## How lemonfiber carries it

lemonfiber collects and keeps the numbers itself. This plugin runs Grafana to draw them,
and an adapter that speaks lemonfiber's `metrics.render` contract in front of it: a Rust
crate built on the core's adapter kit, into the image `ghcr.io/lemonfiber-plugins/grafana`.

- **The dashboards lemonfiber makes are in the folder `lemonfiber`** and cannot be changed
  in Grafana. lemonfiber writes them again when your stack changes. Save a dashboard of
  your own beside them; lemonfiber leaves it alone, and names it as one it did not make.
- **Run `lemonfiber hosting install metrics` once.** That keeps lemonfiber collecting the
  numbers and answering Grafana, with no window open. Without it Grafana has nothing to
  draw.
- **You sign in as `admin`** with the password lemonfiber makes at install. Nobody sees
  anything without signing in. Change that password in Grafana and lemonfiber can no
  longer keep its dashboards up to date.
- **Installing it asks you to approve `core@grafana`.** Grafana is held inside the stack:
  it cannot reach the internet or your home network. The numbers are kept by lemonfiber,
  outside the stack, so Grafana needs your approval to ask for them. It asks with a key
  that opens nothing else, over an encrypted connection to the one certificate lemonfiber
  presents.
- **That key is in one file**, `provisioning/datasources/lemonfiber.yaml` in Grafana's own
  directory, which only the account your stack runs as can read. Grafana forgets the key
  when the file leaves it out.
- **Nothing is sent off the machine.** The image is
  [`lemonfiber-grafana`](https://github.com/lemonfiber/lemonfiber-grafana)'s, which turns
  off Grafana's usage report, update checks, news feed, avatars and plugin downloads.

## What is here

| Path | What it is |
| --- | --- |
| `plugin.toml` | The plugin's manifest |
| `Cargo.toml`, `src/` | The adapter, built on `lemonfiber-adapter-kit` |
| `Dockerfile` | The adapter's image |
| `config/grafana/` | The files Grafana's directory starts with |
| `recordings/` | What the pinned Grafana answered each proof |
| `conformance/` | One recording per case of `metrics.render@1`, answered by the adapter in front of the pinned Grafana |
| `targets.toml` | The lemonfiber its checks run against, and the core the adapter is built on |
| `proofs.json` | What those checks said, committed |
| `status.toml` | The requirements this repository holds |

## Checks

The plugin verdict is one job of spec's
[`first-party-plugin`](https://github.com/lemonfiber/spec/blob/main/.github/workflows/first-party-plugin.yml)
workflow: the manifest as the lemonfiber `targets.toml` names reads it, every proof
against its recording, and every pinned digest. `rust.yml` holds the adapter to its
format, lints, tests, every line covered and its dependency policy. This repository
holds no Python of its own. `just ci` runs the gates that need nothing but this tree.

## Licence

The adapter and the data in this repository are under the licence in `LICENSE`.
Grafana itself is under AGPL-3.0-only and is not distributed here: this
repository names an image, it does not contain one.
