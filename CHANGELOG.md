# Changelog

All notable changes to PumboTabasco, one section per release. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Before a release the section below gets the version and the date.

## [Unreleased]

First release: the player list.

### Added

- Header and footer of the player list, each line a text with colors, fonts, clicks and hovers.
- Names in the list with the rank prefix and suffix from PumboPerms (`{prefix}{name}`), bare nicks without it.
- The order of the list by the weight of the rank, then by nick.
- Ping bars that follow the real ping.
- Names that come back within a second after a world change or a respawn.
- Values straight from PumboPerms and from PumpkinPIE, each at its own interval; texts wait for their values instead of showing raw placeholders.
- `disabled-worlds` for worlds that keep the list of the server.
- `/pt reload`, `/pt parse`, `/pt dump`, `/pt resync` and `/pt version`.
