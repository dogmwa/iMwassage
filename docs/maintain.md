# Look after it

Commands come in two versions: Docker, run from the folder of `compose.yaml`, and the systemd service.

## Update

```sh
docker compose pull && docker compose up -d
```

Without Docker, download the new program as in [the installation](install-linux.md), then:

```sh
sudo install -m 755 imwassage /usr/local/bin/ && sudo systemctl restart imwassage
```

The data moves to the new version by itself. Make a backup first: there is no way back to an older version.

The Mac app says when a newer version goes with your server. It asks only your server, never another site. The download comes from GitHub, or from your server if you put the disk image in the data folder, as `iMwassage.dmg`.

## Back up

Everything is in the data folder. Stop the server while you copy it, so that the databases are complete.

```sh
docker compose stop
docker run --rm -v imwassage_data:/data:ro -v "$PWD":/to alpine tar czf /to/imwassage-backup.tar.gz -C /data .
docker compose start
```

```sh
sudo systemctl stop imwassage
sudo tar czf imwassage-backup.tar.gz -C /var/lib/imwassage/ .
sudo systemctl start imwassage
```

The backup holds all your messages, readable by anyone who opens it. Keep it in a safe place.

To restore, stop the server, unpack the archive in an empty data folder, and start again.

## Forgotten password

With a mail server set, use "Forgot password?" on the page. Otherwise:

```sh
docker compose exec imwassage imwassage reset <name>
```

```sh
sudo systemctl stop imwassage
sudo IMWASSAGE_DATA=/var/lib/imwassage imwassage reset <name>
sudo systemctl start imwassage
```

It prints the end of an address, such as `/#ticket=ABCD-2345`, good for one hour. Open your page with it and choose a new password.

## Invite someone

Settings, Accounts, "Invite Someone". Each person has a separate folder and database, and no page shows one person's messages to another. But whoever runs the server can read the files: tell your guests.

## Mail

Settings, Mail Server. Optional, and any SMTP server works. It sends invitations, links for lost passwords, and a word when a Mac is connected or has sent nothing for three days. Settings are kept only if a test letter leaves.

## When something is wrong

| What you see | What to do |
| --- | --- |
| The page asks for a setup code you do not have | Restart the server and read its log |
| "Too many attempts" | Wait one minute |
| The app says "Paused" | Its window tells why |
| "A sign-in page stands in front of the server" | Add headers, see [HTTPS](https.md#behind-another-sign-in) |
| "Access to your messages is not allowed" | System Settings, Privacy & Security, Full Disk Access: turn iMwassage off and on again |
| Numbers instead of names | Allow Contacts in the same place, then "Send Now" |
| `permission denied` in the log, with Docker and a folder | `sudo chown -R 65532:65532 data` |

Logs: `docker compose logs -f` or `sudo journalctl -u imwassage -f`. They hold counts, never the text of a message.

Still stuck? [Open an issue](https://github.com/dogmwa/iMwassage/issues), without any real message, name or number.

## Uninstall

This deletes the messages kept on the server. Those on your Mac are not touched.

```sh
docker compose down --volumes
```

```sh
sudo systemctl disable --now imwassage
sudo rm /usr/local/bin/imwassage /etc/systemd/system/imwassage.service
sudo rm -r /var/lib/private/imwassage /var/lib/imwassage
```
