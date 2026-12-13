# Security

## Reporting a Problem

Please report security problems privately, through GitHub's [private vulnerability reporting](https://github.com/Lenscubed/Pre-Pro_Suite/security/advisories/new), not in a public issue. Include what you found, how to reproduce it, and which version you used. You'll get a reply as soon as possible.

Only the latest release gets security fixes.

## How Pre-Pro Suite Protects a Production

- **No central service.** Productions run their own sync: the producer's computer, their own server, or a shared folder. Nothing goes through the people who make the app.
- **Invite links are the keys.** Each person's link carries a long random code (256 bits) that signs them in. Anyone who has someone's link can act as them, so send each link only to its owner. The producer can make a new link for anyone, which cuts the old one off at once.
- **Access is checked by the server.** What each person can change is enforced by the sync server, not just hidden in the app. A change someone isn't allowed to make is refused and undone.
- **Setup code.** Putting a new production on a server needs its setup code. After 10 wrong tries, the server stops checking for 10 minutes.
- **Encryption.** A production's own server (the Docker setup) uses HTTPS through Caddy. Tailscale links are encrypted by Tailscale. **Host from this computer** on plain Wi-Fi is not encrypted: use it on networks you trust, such as home, school, or a set, not public Wi-Fi.
- **Updates are signed.** The app installs an update only if it carries the project's signature.
- **The tagging model** is checked against a fixed checksum after download.

The source code being public doesn't weaken any of this: the protection comes from secret links and codes that each production makes for itself, not from hiding how the app works.
