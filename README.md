# iMwassage

A self-hosted, read-only viewer for your own iMessage history. Your Mac sends a copy, your server shows it, and it looks like the real thing.

**Status: young but working.** The server, the web page and the Mac app all run. Expect rough edges.

- Mac layout on wide screens, iPhone layout on narrow ones, light and dark, English and French
- Reactions, replies, edit history, photos, videos, voice messages, links and groups
- Message effects, replayed on demand, and animated backgrounds
- Names and photos from your address book
- Several accounts on one server, and several Macs for each account
- A conversation saved as PDF, with its photos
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

On first start it prints a setup code. Open the page, enter the code and create your account, which is the administrator's. `imwassage.service` is a ready-made systemd unit. Forgotten password: run `imwassage reset <name>` with the same `IMWASSAGE_DATA`; it prints a code for a new one. Version 0.1 data moves to an account called `admin` by itself.

### Accounts

Settings, then Accounts, gives invitation links. There is no open registration. Each account has its own folder and its own database in `users/`, and no page shows one person's messages to another. Still, whoever runs the server can read the files: tell your guests.

With two Macs on one account, a message is marked as deleted only when it is gone from both.

### Mail

Optional. Settings, then Mail Server: any SMTP server works. It sends invitations, links for lost passwords, and a word when a Mac is connected, or has sent nothing for three days. The settings are kept only if a test letter leaves.

Use HTTPS as soon as the page leaves your home network. If another sign-in stands in front of it, such as Pangolin, Cloudflare Access or Authelia, give the Mac app the headers it asks for (Add a Header). Or let `/api/hello`, `/api/pair` and `/api/sync/*` through: they have their own key.

## Connect your Mac

macOS 14 or later, Apple silicon or Intel.

```sh
cd mac && ./build.sh    # makes build/iMwassage.dmg, without Xcode
```

1. Open the disk image and drag the app to Applications. It is not notarized: the first time, macOS asks you to allow it in System Settings, Privacy & Security.
2. On the page, open Settings, then "Connect a Mac". Enter the address and the code in the app.
3. Allow Full Disk Access, which Messages needs, and Contacts.

The app then lives in the menu bar and sends what changed every five minutes. It also works without a window: `iMwassage pair <address> <code> ["Name: value" …]`, then `iMwassage sync`.

To update, put the new disk image in the data folder of the server, as `iMwassage.dmg`. The page then offers it under "Connect a Mac", and apps older than the server say that a new version is there. They only ask your server, never another site. Use the same certificate each time (`SIGN`, see `build.sh`), or macOS forgets the permissions.

## Save a conversation

Open the contact panel, then "Export as PDF". Choose the dates, and save from the print window of the browser. Up to 5,000 messages at a time.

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
