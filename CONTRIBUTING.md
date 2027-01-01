# Contributing

Thank you for your help. Bugs, ideas and translations are all welcome.

## Before you write code

For anything larger than a fix, open an issue first, so that we agree on the idea. Three rules guide the project:

1. **Read only.** Nothing may write in Messages or send a message.
2. **Faithful, or absent.** What imitates Messages must be measured on the real app. If it is not surely right, leave it out.
3. **No real data.** Never put a real message, name, number or photo in an issue, a test or a screenshot. Use invented names, `example.com` addresses and numbers such as 06 39 98 xx xx, which are never given to anyone.

No Apple font, sound, picture or emoji file can be added either.

## Run it

```sh
cd server && cargo run      # http://localhost:8080, data in server/data
```

The page is built into the server, so start it again after a change in `web`. For the look alone, open `web/index.html`: it works without a server, with invented conversations.

The Mac app is built with `mac/build.sh`, without Xcode. Its views use `ObservableObject`, because SwiftUI macros such as `@State` need Xcode.

## Check it

```sh
cd server
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cd .. && npx prettier --check web
```

Many names in `web` are in French, the language of the author. Keep the ones that exist; new ones can be in English. Comments are in English.

## Add a language

Copy the `en` entry of `web/langues.js` and translate it, then add the language to the list in `reglages()`, in `web/app.js`, and to `textes()` just after. Letters are in `server/src/mail.rs`, and the texts of the Mac app in calls to `say()`.

## License

Contributions are under the [GPL-3.0](LICENSE), like the rest.
