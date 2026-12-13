# AGENTS.md — lemonfiber-plugins/grafana

> **Start at the roadmap and board on [lemonfiber.app](https://lemonfiber.app),
> rendered from the report of where every unreleased version stands. Then the
> rules** every repository shares:
> [working in the repositories](https://github.com/lemonfiber/spec/blob/main/50-governance/working-in-the-repositories.md)
> and [the rules for agents](https://github.com/lemonfiber/spec/blob/main/50-governance/ai-contributors.md).
> This file holds only what is true of this repository.

## What this repo is

Grafana as a first-party lemonfiber plugin, offered as the metrics renderer behind
`metrics.render`: `plugin.toml`, its recordings and its proofs. Its CI is spec's
`first-party-plugin` workflow.

## The rules you cannot break

- **The plugin id is the service's id** (`ARCH-R266`).
- **Grafana runs `lemonfiber-grafana`'s image** (`OPS-R93`), which sends nothing off the
  machine (`K1-R1`): its usage report, update checks, news feed, avatars, feedback links,
  external snapshots, plugin preinstall, sign-up and anonymous access are off in it. Its
  pin moves by that repository's rolling pull request.
- **The administrator's password is minted** (`admin-password`). The manifest never
  names one, and no recording holds one.
- **Every image is pinned by digest.** The tag is the readable name for it and is never
  resolved.
