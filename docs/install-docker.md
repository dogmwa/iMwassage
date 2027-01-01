# Install with Docker

You need a machine that stays on, with [Docker](https://docs.docker.com/engine/install/) and its Compose plugin. A small server, a NAS or an old computer is enough. Intel/AMD and ARM both work.

## 1. Start the server

```sh
mkdir imwassage && cd imwassage
curl -O https://raw.githubusercontent.com/dogmwa/iMwassage/main/compose.yaml
docker compose up -d
```

## 2. Read the setup code

```sh
docker compose logs imwassage
```

It looks like `setup code: ABCD-2345`. It works once, for 30 days. If you lose it before creating your account, restart the container: it prints a new one.

## 3. Create your account

Open `http://<address of the server>:8080`, type the code, and choose a name and a password. This first account is the administrator's.

## 4. Connect your Mac

Follow [Connect your Mac](mac-app.md).

Everything works at home at this point. To open the page from elsewhere, read [HTTPS](https.md) first.

## Good to know

**Where are the messages?** In the Docker volume `imwassage_data`. To use a folder instead, replace `data:/data` with `./data:/data` in `compose.yaml`, and give the folder to the user of the image:

```sh
mkdir data && sudo chown 65532:65532 data && sudo chmod 700 data
```

**Another port?** Change the first number of `8080:8080`.

**Without Compose:**

```sh
docker run -d --name imwassage --restart unless-stopped -p 8080:8080 -v imwassage_data:/data ghcr.io/dogmwa/imwassage:latest
```

**Build the image yourself:**

```sh
git clone https://github.com/dogmwa/iMwassage && cd iMwassage
docker build -t ghcr.io/dogmwa/imwassage:latest .
docker compose up -d
```

To update, back up or reset a password, see [Look after it](maintain.md).
