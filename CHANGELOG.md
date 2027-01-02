# Changelog

## 0.6.0 (2027-01-02)

- Polls: the choices, who voted for what, votes taken back and choices added later
- Digital Touch: drawings and taps, which play again when pressed
- Locations asked for or shared. The map stays grey, so that no map service learns where anyone is: a press opens Apple Maps
- Voice messages at the size of macOS, with a pause button, the time that goes by and four speeds

## 0.5.0 (2027-01-01)

- New messages appear by themselves, one or two seconds after they reach the Mac
- iMwassage can sit on the Home Screen of a phone, full screen, with its icon
- Notifications, encrypted from your server to your device
- Search by words in any order, without accents or capitals, by person and by date, or only photos and links. A result opens the conversation at that message
- Go to a date in a conversation
- Encrypted backup from the page, and `imwassage restore`

## 0.4.0 (2027-01-01)

- Sign-in with any OpenID Connect provider, such as Pocket ID, Authentik or Authelia
- The Mac app installs its updates by itself, from your server, after checking their signature
- Closing the settings no longer leaves their arrows on the screen
- The server carries the Mac app. `iMwassage.dmg` in the data folder is no longer used and can be deleted

Coming from 0.3 or older, install the Mac app by hand once more.

## 0.3.0 (2027-01-01)

First public release.

- Docker image and ready-made programs for Linux, on Intel/AMD and ARM
- Export of a conversation as PDF, with its photos
- A mail when a Mac has sent nothing for three days
- The Mac app says when a newer version goes with the server
- The code given by `imwassage reset` works on the page
- The demo conversations follow the language of the browser

## 0.2.0 (2027-01-01)

- Accounts and invitations, several Macs for each account
- Mail server, for invitations and lost passwords
- Custom headers in the Mac app, to pass another sign-in
- The address can be changed without pairing again

## 0.1.0 (2027-01-01)

- Server, page and Mac app
