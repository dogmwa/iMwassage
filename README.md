# iMwassage

A self-hosted, read-only viewer for your own iMessage history. Your Mac sends a copy, your server shows it, and it looks like the real thing.

**Status: young but working.** The server, the web page and the Mac app all run. Expect rough edges.

- Mac layout on wide screens, iPhone layout on narrow ones, light and dark, English and French
- Reactions, replies, edit history, photos, videos, voice messages, links and groups
- Message effects, replayed on demand, and animated backgrounds
- Names and photos from your address book
- Messages deleted on the Mac stay on the server, marked as deleted
- Read only: nothing can be sent from it, and your Mac is never changed

To look at it with invented conversations, open `web/index.html` in a browser.

## Install the server

You need Rust. The result is one file, page included.

```sh
cd server
cargo build --release
IMWASSAGE_DATA=/var/lib/imwassage IMWASSAGE_LISTEN=0.0.0.0:8080 ./target/release/imwassage
```

On first start it prints a setup code. Open the page, enter the code and choose a password. `imwassage.service` is a ready-made systemd unit. Forgotten password: run `imwassage reset` with the same `IMWASSAGE_DATA`, then restart.

Use HTTPS as soon as the page leaves your home network. If you put another sign-in in front of it, let `/api/hello`, `/api/pair` and `/api/sync/*` through: the Mac app uses them, with its own key.

## Connect your Mac

macOS 14 or later, Apple silicon or Intel.

```sh
cd mac && ./build.sh    # makes build/iMwassage.dmg, without Xcode
```

1. Open the disk image and drag the app to Applications. It is not notarized: the first time, macOS asks you to allow it in System Settings, Privacy & Security.
2. On the page, open Settings, then "Connect a Mac". Enter the address and the code in the app.
3. Allow Full Disk Access, which Messages needs, and Contacts.

The app then lives in the menu bar and sends what changed every five minutes. It also works without a window: `iMwassage pair <address> <code>`, then `iMwassage sync`.

## How it works

The app makes a copy of the Messages database with SQLite's own backup function, cuts it in blocks and sends only those that changed. The server reads the copy with [imessage-database](https://github.com/ReagentX/imessage-exporter) and merges it into its archive, which only grows. The server then asks for the photos it lacks. The app refuses any path outside the Messages folder, and adds versions that browsers can read. Photos still in iCloud are sent once the Mac has downloaded them.

If a large part of your messages disappears at once, for example on a new Mac, nothing is marked as deleted.

Messages are stored unencrypted on the server, as they are on the Mac. Protect the disk and the backups.

## Planned

- Sign-in with any OpenID Connect provider
- Sounds of its own

## Notes

No Apple font, sound, image or emoji file is included. Inter is under the SIL Open Font License. Backgrounds, effects and icons are drawn from scratch, and Apple devices use the fonts and emoji they already have. This project is not affiliated with Apple.

## License

GPL-3.0
