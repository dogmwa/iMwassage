# HTTPS and access from outside

Your messages are private. Do not open port 8080 to the internet: put the server behind HTTPS first. Any reverse proxy works.

The proxy must pass `X-Forwarded-Proto`, so that the sign-in cookie travels over HTTPS only, and must accept large uploads, for videos.

## Caddy

The shortest way. Caddy gets the certificate by itself.

```caddyfile
messages.example.com {
	reverse_proxy 127.0.0.1:8080
}
```

## nginx

```nginx
server {
    listen 443 ssl;
    server_name messages.example.com;
    ssl_certificate     /etc/letsencrypt/live/messages.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/messages.example.com/privkey.pem;

    client_max_body_size 0;
    proxy_request_buffering off;

    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

## Traefik

Labels to add to the service in `compose.yaml`, to adapt to the names of your entry point and certificate resolver:

```yaml
    labels:
      - traefik.enable=true
      - traefik.http.routers.imwassage.rule=Host(`messages.example.com`)
      - traefik.http.routers.imwassage.entrypoints=websecure
      - traefik.http.routers.imwassage.tls.certresolver=letsencrypt
      - traefik.http.services.imwassage.loadbalancer.server.port=8080
```

## Tunnels

Pangolin, Cloudflare Tunnel and Tailscale work too, and no port has to be opened. Cloudflare refuses uploads over 100 MB on its free plan, so longer videos stay on the Mac. Connect the Mac through the local address if that matters to you.

## Behind another sign-in

You can add a second door in front, such as Pangolin, Cloudflare Access, Authelia or Authentik. The Mac app cannot fill in a sign-in page, so choose one of these:

1. **Give the app a key.** Create a token in that service and add its headers in the app, with "Add a Header…". For example `P-Access-Token-Id` and `P-Access-Token` for Pangolin, or `CF-Access-Client-Id` and `CF-Access-Client-Secret` for Cloudflare Access.
2. **Let these addresses through:** `/api/hello`, `/api/pair` and `/api/sync/*`. They show no message, and have their own key. Add `/icon*` if the icon is missing on the Home Screen of a phone.

Invitation links must reach the page too: guests need an account in both places.
