# Security

This project holds private messages, so please report problems in private: on GitHub, open the **Security** tab, then **Report a vulnerability**. Do not open a public issue for it.

Say what you did, what happened and which version you use. Never attach real messages.

Fixes go into the latest version only.

## What is protected

- Passwords are hashed with Argon2, and keys of browsers and Macs are stored as digests.
- Each account has its own folder and database. Invitations, pairing codes and password links work once and expire.
- Wrong passwords and codes are limited.
- Notifications are encrypted for one browser (RFC 8291), and stop when that browser is signed out.
- Backups made from the page are closed with a password ([age](https://age-encryption.org) format). The password is never stored.
- The browser keeps the page for a faster start, never the messages.
- Files received in messages are never run by the page: unknown types are downloads only.
- The Mac app installs an update only if it is signed with the same certificate as the running version.
- The Mac app sends only files from the Messages folder, and does not follow redirects.

## What is not

- Messages are not encrypted on the disk of the server.
- Whoever runs the server can read every account.
- Without HTTPS, anyone on the same network could read the traffic.
