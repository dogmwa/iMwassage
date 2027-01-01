# Connect your Mac

The app needs macOS 14 or later, on Apple silicon or Intel. It lives in the menu bar and sends what changed every five minutes. It never writes anything in Messages.

![The app once connected](images/mac-app.png)

## 1. Install the app

1. Download `iMwassage.dmg` from the [latest release](https://github.com/dogmwa/iMwassage/releases/latest). Your own server also gives it, under Settings, "Connect a Mac".
2. Open it and drag iMwassage to Applications.
3. Open the app. It is not notarized by Apple, so macOS refuses the first time. Go to System Settings, Privacy & Security, scroll down and click "Open Anyway".

If you would rather not trust a ready-made app, [build it](#build-the-app).

## 2. Pair it

1. On the page, open Settings, then "Connect a Mac". A code appears. It works once, for 10 minutes.
2. In the app, type the address of your server and the code.

If the address stands behind another sign-in page, the app says so. Add the headers that page accepts: see [HTTPS](https.md#behind-another-sign-in).

## 3. Allow access

- **Full Disk Access** is required: macOS keeps your messages there.
- **Contacts** is optional: without it, you see numbers instead of names.

The first copy can take a while if you have many photos. You can close the window, the app goes on.

Turn on "Open at Login" in the window, so that it starts with the Mac.

## Photos that are missing

If you use Messages in iCloud, old photos may not be on your Mac. They are sent once the Mac has downloaded them. Opening the conversation in Messages and scrolling up is usually enough.

## Several Macs

Pair each of them with its own code, from the same account. A message is marked as deleted only when it is gone from all of them.

## Without a window

```sh
cd /Applications/iMwassage.app/Contents/MacOS
./iMwassage pair <address> <code> ["Name: value" …]
./iMwassage sync
```

## Build the app

The Command Line Tools are enough, without Xcode:

```sh
xcode-select --install
git clone https://github.com/dogmwa/iMwassage && cd iMwassage/mac
./build.sh
open build/iMwassage.dmg
```

An app built this way is signed for your Mac only, and macOS asks for Full Disk Access again after each build. To avoid it, sign with your own certificate: `SIGN="name of the certificate" ./build.sh`.

## Remove it

In the app, "Change…", then "Disconnect This Mac". Quit it and put it in the Trash. Messages already sent stay on the server.
