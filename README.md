# iMwassage

A self-hosted, read-only viewer for your own iMessage history. Your Mac sends a copy, your server shows it, and it looks like the real thing.

**Status: early prototype.** Only the interface exists today, with invented conversations. The Rust server comes next.

## Interface prototype

Open `prototype/index.html` in a browser. Nothing to install.

- Mac layout on wide screens, iPhone layout on narrow ones, light and dark
- Glass buttons and menus, with real refraction in Chromium browsers
- Animated backgrounds (sky, water, aurora, waves) drawn with WebGL
- Bubble and screen effects, replayed on demand
- Opening, conversation, photo and menu animations driven by springs
- English and French

## Planned

- Rust server that reads a copy of the Messages database
- Small script on the Mac that sends new messages, photos and contacts
- Deleted messages kept and marked as deleted
- Password sign-in, and any OpenID Connect provider such as Pocket ID

## Notes

No Apple font, sound, image or emoji file is included. Sounds and backgrounds are made from scratch, and Apple devices use the fonts and emoji they already have. This project is not affiliated with Apple.

## License

GPL-3.0
