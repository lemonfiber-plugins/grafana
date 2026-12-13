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
- **Grafana sends nothing off the machine** (`K1-R1`). Its usage report, update checks,
  news feed, avatars, feedback links, external snapshots and plugin preinstall stay off
  in the manifest's environment, and sign-up and anonymous access with them.
  `lemonfiber-grafana`'s image sets the same; a Grafana bump keeps every one off.
- **The administrator's password is minted** (`admin-password`). The manifest never
  names one, and no recording holds one.
- **Every image is pinned by digest.** The tag is the readable name for it and is never
  resolved.
