# iMwassage

A self-hosted, read-only viewer for your own iMessage history. Your Mac sends a copy, your server shows it, and it looks like the real thing.

**Status: early prototype.** Only the interface exists today, with invented conversations. The Rust server comes next.

## Interface prototype

Open `prototype/index.html` in a browser. Nothing to install.

- Mac layout on wide screens, iPhone layout on narrow ones, light and dark
- Conversation list with search and filters, aurora background
- English and French

The rule: nothing goes in unless it is measured on the real app or written in Apple's Human Interface Guidelines. Reactions, replies, edits, photos, audio, groups and message effects will come once each has been checked against the original.

## Planned

- Rust server that reads a copy of the Messages database
- Small script on the Mac that sends new messages, photos and contacts
- Deleted messages kept and marked as deleted
- Password sign-in, and any OpenID Connect provider such as Pocket ID

## Notes

No Apple font, sound, image or emoji file is included. The background is drawn from scratch, and Apple devices use the fonts and emoji they already have. This project is not affiliated with Apple.

## License

GPL-3.0
