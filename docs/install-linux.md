# Install without Docker

The server is a single file. It needs nothing else: no database, no web server, no library.

## 1. Get the program

**Ready-made**, for any Linux on Intel/AMD or ARM:

```sh
curl -LO https://github.com/dogmwa/iMwassage/releases/latest/download/imwassage-linux-$(uname -m).tar.gz
tar xzf imwassage-linux-$(uname -m).tar.gz
```

**Or from the source**, with [Rust](https://rustup.rs) and a C compiler (`build-essential` on Debian and Ubuntu):

```sh
git clone https://github.com/dogmwa/iMwassage && cd iMwassage
cargo build --release --manifest-path server/Cargo.toml
cp server/target/release/imwassage server/imwassage.service .
```

To have a quick look without installing anything, run `./imwassage` and open `http://localhost:8080`. It creates a `data` folder where you are.

## 2. Install it as a service

```sh
sudo install -m 755 imwassage /usr/local/bin/
sudo install -m 644 imwassage.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now imwassage
```

The service runs under its own user, can write only in `/var/lib/imwassage`, and starts with the machine.

## 3. Read the setup code

```sh
sudo journalctl -u imwassage -o cat | grep "setup code"
```

It works once, for 30 days. If you lose it before creating your account, restart the service: it prints a new one.

## 4. Create your account

Open `http://<address of the server>:8080`, type the code, and choose a name and a password. This first account is the administrator's.

## 5. Connect your Mac

Follow [Connect your Mac](mac-app.md).

Everything works at home at this point. To open the page from elsewhere, read [HTTPS](https.md) first.

## Settings

Two variables are enough. Everything else is set on the page.

| Variable | Meaning | In the service |
| --- | --- | --- |
| `IMWASSAGE_DATA` | Folder for messages, photos and accounts | `/var/lib/imwassage` |
| `IMWASSAGE_LISTEN` | Address and port | `0.0.0.0:8080` |

To change one, use `sudo systemctl edit imwassage`, for example:

```ini
[Service]
Environment=IMWASSAGE_LISTEN=127.0.0.1:9000
```

then `sudo systemctl restart imwassage`.

To update, back up or reset a password, see [Look after it](maintain.md).
