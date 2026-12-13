# Working together: hosting guide

Pre-Pro Suite has no official online service and no accounts. Your production's paperwork lives on your own computers, and you choose how they connect. Everything here is free.

There are three ways to connect. Pick the first one that fits.

| Way | Good for | What you need |
| --- | --- | --- |
| **Host from this computer** | Crews working together in one place (a shoot, a class, an office) | One laptop with the app open |
| **Your production's own server** | Crews in different places, working at different times | A computer that's always on: a home server, an old PC, or a small rented server |
| **Shared folder** | **One person on several computers** (a laptop and a desktop), not a crew | A Dropbox, Google Drive, OneDrive, Nextcloud or Syncthing folder on each computer |

Crew in other places can also use **Host from this computer** through [Tailscale](#crew-in-other-places-tailscale), a free private network.

### What each way can do

| | Host here (Wi-Fi) | Host here + Tailscale | Own server (https) | Shared folder |
| --- | --- | --- | --- | --- |
| Invite links, roles, and access limits | Yes | Yes | Yes | No: everyone can change everything |
| Live changes, cursors, and "who's here" | Yes | Yes | Yes | No: changes arrive in about a minute |
| Chat and pins | Yes | Yes | Yes | Slow (as fast as the folder syncs) |
| Ask to join from the same Wi-Fi | Yes | No: join with the link | No: join with the link | No |
| Phone view of the call sheet | Phones on the Wi-Fi | Phones with Tailscale installed | Any phone | No |
| Phone keeps the call sheet with no signal | Only while the tab stays open | Only while the tab stays open | Yes | No |
| Email alerts and emailed invites | Yes | Yes | Yes | No |
| Works when the producer's laptop is off | No | No | Yes | Yes |

Whichever you pick, everyone keeps a full copy on their own computer and can keep working with no connection. Changes merge automatically when computers reconnect, so nobody ends up with a "conflicted copy".

## A few words used here

- **Sync server**: a small program that passes changes between everyone's computers and keeps a backup copy. It's included in the app, and also comes as a separate program for an always-on computer.
- **Invite link**: a personal link for each crew member. On a phone, it opens that day's call sheet. In the app, it joins the production. Anyone who has someone's link can sign in as them, so send each link only to its owner.
- **Setup code**: a password the sync server makes when it first starts. You need it once, to put a production on the server.
- **Producer**: the person who invites people. Each person is invited by their crew role, which decides what they can change.

## 1. Host from this computer

1. Open your production and click **Work together**.
2. Choose **Host from this computer**, type your name, and click **Start hosting**.
3. If your computer asks whether to allow incoming connections, say yes. Allow it on private networks only; you don't need public ones.
4. Under **Your crew**, add each person and tick what they can change. Leave every box unticked for view only. Click **Copy link** and send each person their own link.

People on the same Wi-Fi can now open their link. Host on a private Wi-Fi, like at home, school, or on set: this way isn't encrypted, so on public Wi-Fi use Tailscale instead. **Keep the app open** while others work. When you close it, everyone keeps working on their own copy, and their changes come together the next time you host.

### Crew in other places (Tailscale)

Links from **Host from this computer** only work on your Wi-Fi. For crew elsewhere, use [Tailscale](https://tailscale.com), a free private network that links your computers as if they were on the same Wi-Fi. The app uses it like any other network, so everything you'd do on the Wi-Fi works the same.

1. Install Tailscale on the hosting computer and sign in.
2. In the Tailscale app, invite each crew member to your Tailscale network (Tailscale calls it a "tailnet"). They install Tailscale, sign in, and accept.
3. Host as usual. **Work together** now shows a **Tailscale** address under the Wi-Fi one.
4. On the crew list, open a person and copy their **Tailscale link** (it starts with `http://100.`). Send that one to people who aren't on your Wi-Fi.

What's different from the Wi-Fi:

- **Ask to join** and the "On the same Wi-Fi" list don't reach people through Tailscale. They join with their link.
- **Phones** need the Tailscale app, signed in to your network, to open the call sheet link.
- **No signal on set:** phones only keep a copy of the page for offline use on `https://` addresses, and a Tailscale link is plain `http://`. The call sheet stays readable while its tab is open; a reload needs a connection. For phones that must work offline, use your own server with a web address (below).
- **The hosting computer must be on**, with the app open, for anyone to sync. Everyone keeps working on their own copy meanwhile.

## 2. Your production's own server (Docker)

Use this when people work at different times and nobody wants to keep a laptop on. You need a computer that's always on and can run [Docker](https://docs.docker.com/get-started/get-docker/). A home server, a NAS that runs Docker, or a small rented Linux server all work.

### On a home or office network

1. Copy this repository's `server` folder and the rest of the repository to that computer, or clone it with git.
2. Find the computer's address on your network, for example `192.168.1.20`.
3. In the `server` folder, make a file named `.env` containing:

   ```
   PREPRO_ADDRESS=http://192.168.1.20:7878
   ```

4. Start it:

   ```
   docker compose -f compose.local.yml up -d
   docker compose -f compose.local.yml logs prepro
   ```

   The second command shows the **setup code**.
5. In the app, open your production, click **Work together**, choose **Use your production's own server**, and enter `http://192.168.1.20:7878`, the setup code and your name. You become the producer and can invite your crew from there.

To reach this server from outside the building, use Tailscale as described above.

### On a rented server with its own web address

This setup gives you a secure `https://` address that works from anywhere, including phones on set.

1. Rent a small Linux server from any hosting company and install Docker on it. The smallest size is enough.
2. Choose a web address, such as `sync.myfilm.com`, and point it at the server's IP address in your domain settings (this is called an "A record").
3. Copy the repository to the server. In the `server` folder, make a file named `.env` containing:

   ```
   PREPRO_DOMAIN=sync.myfilm.com
   ```

4. Start it:

   ```
   docker compose up -d
   docker compose logs prepro
   ```

   Caddy, the web server included in the setup, gets a free security certificate automatically. The logs show the **setup code**.
5. In the app, choose **Use your production's own server** and enter `https://sync.myfilm.com`, the setup code and your name.

### Without Docker

The server is one program, `prepro-server`. Build it with `cargo build --release -p prepro-sync --bin prepro-server`, then run it. These settings are read from the environment:

| Setting | Meaning | Default |
| --- | --- | --- |
| `PREPRO_DATA` | Folder where productions are kept | `./prepro-data` |
| `PREPRO_PORT` | Port to listen on | `7878` |
| `PREPRO_PUBLIC_URL` | Address people use, for invite links | `http://<this computer's network address>:<port>` |
| `PREPRO_NAME` | Name the app shows for this server | `Sync server` |
| `PREPRO_SETUP_CODE` | Setup code | Made on first start and saved in `<data>/setup-code` |

### Backups

The server keeps a full copy of every production in its data folder (the `prepro-data` Docker volume). Each production is an ordinary Pre-Pro Suite project folder under `projects/`, so a backup is just a copy of that folder. Every crew member's computer also holds a full copy.

## 3. Shared folder (one person, several computers)

This keeps **your own** computers in step, such as a laptop on set and a desktop at home. It isn't made for a crew: there are no invite links, roles, or access limits (anyone with the folder can change everything), no phone view or call sheet sending, no email alerts, and no live cursors. Chat works, but only as fast as the folder syncs. For a crew, use **Host from this computer** (with Tailscale for people elsewhere) or your own server.

1. Make sure the shared folder (Dropbox, Google Drive, OneDrive, Nextcloud, Syncthing or a network drive) is on every computer.
2. Keep your production itself somewhere else, not inside the shared folder.
3. Click **Work together**, choose **Shared folder**, and pick the shared folder. A folder for your production appears inside it.
4. On your other computers, choose **Open a shared folder** on the start screen and pick the same shared folder.

Changes arrive when the folder service copies them, usually within a minute. Each computer only ever writes its own files inside the shared folder, so the folder service never creates conflicted copies. In this mode everyone can change everything, and there's no phone view.

On Linux, Google Drive has no official app. A tool such as [rclone](https://rclone.org) can keep a Google Drive folder on your computer.

## Who can change what

You invite each person by their crew role (Director, 2nd assistant director, Gaffer, and so on), and the role decides what they can change. For example, the 2nd assistant director can change the schedule and call sheets, the director of photography can change the shot list and other breakdown lists, and a gaffer can view everything. Roles that aren't on the list start as view only.

If one person needs more or less than their role gives, click **Adjust access** next to them and tick what they can change:

- **Script**: the screenplay text.
- **Breakdown and lists**: breakdown elements, cast, crew, locations, shot lists and equipment.
- **Schedule and call sheets**: the stripboard and every call sheet.
- **Producer**: everything, plus inviting people and changing access.

With nothing ticked, the person can view everything but change nothing. The server checks every change, so the limits hold even if someone runs a modified app. If a link gets shared by mistake, click **New link** next to that person. The old link stops working at once.

## The phone view

Every invite link opens a read-only page on a phone: the day's call sheet, the person's own call time, scenes, locations with the nearest hospital, cast and crew. It refreshes on its own. When the signal drops, it shows the last copy it loaded. With an `https://` address, phones can also keep the page itself for offline use.
