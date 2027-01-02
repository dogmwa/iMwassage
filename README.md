<h1 align="center">iMwassage</h1>

<p align="center">Your iMessage history, on your own server, in any browser.<br>It looks like the real thing, and your messages stay with you.</p>

<p align="center">
  <a href="https://github.com/dogmwa/iMwassage/actions/workflows/ci.yml"><img src="https://github.com/dogmwa/iMwassage/actions/workflows/ci.yml/badge.svg" alt="Checks"></a>
  <a href="https://github.com/dogmwa/iMwassage/releases/latest"><img src="https://img.shields.io/github/v/release/dogmwa/iMwassage" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="GPL-3.0"></a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/dark.webp">
  <img src="docs/images/light.webp" alt="A conversation in the Mac layout, and the same page on an iPhone. All names and messages are invented.">
</picture>

<p align="center"><a href="docs/install-docker.md">Docker</a> · <a href="docs/install-linux.md">Without Docker</a> · <a href="docs/mac-app.md">Mac app</a> · <a href="docs/fr.md">Guide en français</a></p>

A small app on your Mac sends a copy of your messages to your server. The server keeps them and shows them on a page. It is read only: nothing can be sent from it, and your Mac is never changed.

## What it does

- Mac layout on wide screens, iPhone layout on narrow ones, light and dark, English and French
- Tapbacks, replies, edit history, groups, links, photos, videos, voice messages, polls, drawings and locations
- Message effects, replayed on demand, and animated backgrounds
- Names and photos from your address book
- New messages within seconds, and notifications on your devices
- On the Home Screen of a phone, like an app
- Search by words, person, date, photos or links, and a jump to any day
- Export of a conversation as PDF, and encrypted backup of everything
- Messages deleted on the Mac stay on the server, marked as deleted
- Several accounts on one server, and several Macs for each account
- Sign-in with a password, or with any OpenID Connect provider
- A Mac app that keeps itself up to date
- A mail when a Mac has gone silent, if you set a mail server

It is young. It works every day for its author, but expect rough edges.

## Quick start

**1. The server**, on a machine with Docker:

```sh
curl -O https://raw.githubusercontent.com/dogmwa/iMwassage/main/compose.yaml
docker compose up -d
docker compose logs imwassage    # shows the setup code
```

Open `http://<your server>:8080`, enter the code and create your account.

**2. The Mac.** Download the app from the [latest release](https://github.com/dogmwa/iMwassage/releases/latest). On the page, open Settings, then "Connect a Mac", and type the code in the app.

The full guides explain each step:

| | |
| --- | --- |
| [Install with Docker](docs/install-docker.md) | The shortest way |
| [Install without Docker](docs/install-linux.md) | One file and a systemd service, or from the source |
| [Connect your Mac](docs/mac-app.md) | The app, its permissions, several Macs |
| [HTTPS and access from outside](docs/https.md) | Caddy, nginx, Traefik, tunnels, another sign-in in front |
| [On your phone](docs/phone.md) | Home Screen and notifications |
| [Look after it](docs/maintain.md) | Update, backup, passwords, invitations, problems |
| [Guide en français](docs/fr.md) | Tout, de l'installation à la sauvegarde |

To look around first, without installing anything, download this repository and open `web/index.html`. The conversations there are invented.

## Your privacy

- Nothing is sent anywhere but to your server. No statistics, no outside request, no account with anyone. One exception, if you turn notifications on: they travel through Apple, Google or Mozilla, encrypted so that only your device can read them.
- Messages are stored **unencrypted** on the server, as they are on the Mac. Protect the disk and the backups.
- Accounts are separate, but whoever runs the server can read the files.
- Use [HTTPS](docs/https.md) as soon as the page leaves your home.

Found a security problem? See [SECURITY.md](SECURITY.md).

## How it works

The app copies the Messages database with SQLite's own backup function, cuts the copy in blocks and sends only those that changed. The server reads it with [imessage-database](https://github.com/ReagentX/imessage-exporter) and merges it into its archive, which only grows. It then asks for the photos it lacks. The app refuses any path outside the Messages folder, and adds versions that every browser can read.

If a large part of your messages disappears at once, for example on a new Mac, nothing is marked as deleted.

| Folder | What is inside |
| --- | --- |
| `server` | The server, in Rust. The page is built into it |
| `web` | The page, in plain JavaScript, without dependency or build step |
| `mac` | The Mac app, in Swift |

## Planned

- Sounds of its own

Ideas and fixes are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md).

The effects and bubbles also exist as a library for developers: [Liquid Bubbles](https://github.com/dogmwa/liquid-bubbles).

## Notes

No Apple font, sound, image or emoji file is included. Inter is under the SIL Open Font License. Backgrounds, effects and icons are drawn from scratch, and Apple devices use the fonts and emoji they already have. This project is not affiliated with Apple. iMessage, Mac and iPhone are trademarks of Apple Inc.

[GPL-3.0](LICENSE)
