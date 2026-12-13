# Grafana for lemonfiber

**Draws the household's metrics as dashboards an operator arranges.**
Grafana is the metrics renderer behind `metrics.render`. The bundle offers it and does not
ship it. Without it: the dashboards the web surface draws, and no others.

## How lemonfiber carries it

This repository holds Grafana's manifest. Grafana's own image reports usage to Grafana
Labs, checks grafana.com for its own and its plugins' updates, fetches a news feed and
avatars, and installs plugins from grafana.com when it starts. The manifest turns each of
those off in Grafana's environment, with sign-up and anonymous access, so nothing it does
reaches off the machine. Grafana's administrator signs in with a password lemonfiber mints,
never with the one every Grafana ships.

The image is Grafana's own, pinned by digest.
[`lemonfiber-grafana`](https://github.com/lemonfiber/lemonfiber-grafana) builds Grafana with
the same settings set in the image. `grafana.health` holds the image to answering its
health with its database and the release pinned, and `grafana.guarded` to showing its
organisation to nobody presenting nothing.

## What is here

| Path | What it is |
| --- | --- |
| `plugin.toml` | The plugin's manifest |
| `recordings/grafana/` | The responses its proofs are proved against |
| `targets.toml` | The lemonfiber its checks run against |
| `proofs.json` | What those checks said, committed |
| `status.toml` | The requirements this repository holds |

## Checks

The plugin verdict is one job of spec's
[`first-party-plugin`](https://github.com/lemonfiber/spec/blob/main/.github/workflows/first-party-plugin.yml)
workflow: the manifest as the lemonfiber `targets.toml` names reads it, every
proof against its recording, and every pinned digest. This repository holds no
code of its own. `just ci` runs the gates that need nothing but this tree.

## Licence

The data in this repository is under the licence in `LICENSE`.
Grafana itself is under AGPL-3.0-only and is not distributed here: this
repository names an image, it does not contain one.
