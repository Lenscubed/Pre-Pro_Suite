// Picks the right file for this computer from the latest GitHub release.
(function () {
  const REPO = "Lenscubed/Pre-Pro_Suite";
  const ua = navigator.userAgent;
  const arm = /aarch64|arm64|armv8/i.test(ua);
  // An invite link can name the system the person picked (?os=mac).
  const asked = new URLSearchParams(location.search).get("os");
  const system = ["windows", "mac", "linux", "chromebook"].includes(asked) ? asked
    : /CrOS/.test(ua) ? "chromebook"
    : /Windows/.test(ua) ? "windows"
    : /Macintosh|Mac OS X/.test(ua) ? "mac"
    : /Linux/.test(ua) && !/Android/.test(ua) ? "linux"
    : null;

  // What each file is, from Tauri's file names.
  const kinds = [
    { test: /-setup\.exe$/i, label: "Windows", system: "windows" },
    { test: /\.dmg$/i, label: "Mac (Apple Silicon and Intel)", system: "mac" },
    { test: /_(amd64|x86_64)\.AppImage$/i, label: "Linux AppImage (Intel/AMD)", system: "linux" },
    { test: /_(aarch64|arm64)\.AppImage$/i, label: "Linux AppImage (ARM)", system: "linux", arm: true },
    { test: /_amd64\.deb$/i, label: "Chromebook and Debian/Ubuntu .deb (Intel/AMD)", system: "chromebook" },
    { test: /_arm64\.deb$/i, label: "Chromebook and Debian/Ubuntu .deb (ARM)", system: "chromebook", arm: true },
    { test: /x86_64\.rpm$/i, label: "Fedora/openSUSE .rpm (Intel/AMD)" },
    { test: /aarch64\.rpm$/i, label: "Fedora/openSUSE .rpm (ARM)", arm: true },
  ];
  const names = { windows: "Windows", mac: "Mac", linux: "Linux", chromebook: "Chromebook" };

  if (system) {
    const help = document.getElementById("help-" + system);
    if (help) help.open = true;
  }

  fetch("https://api.github.com/repos/" + REPO + "/releases/latest")
    .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
    .then((release) => {
      const files = release.assets
        .map((a) => ({ a, kind: kinds.find((k) => k.test.test(a.name)) }))
        .filter((f) => f.kind);
      document.getElementById("version").textContent =
        "Version " + release.tag_name.replace(/^v/, "") + ", released " + new Date(release.published_at).toLocaleDateString() + ".";
      const list = document.getElementById("files");
      for (const f of files) {
        const li = document.createElement("li");
        const link = document.createElement("a");
        link.href = f.a.browser_download_url;
        link.textContent = f.kind.label;
        const size = document.createElement("span");
        size.className = "muted";
        size.textContent = " " + Math.round(f.a.size / 1e6) + " MB";
        li.append(link, size);
        list.append(li);
      }
      const mine = files.find((f) => f.kind.system === system && !!f.kind.arm === arm)
        || files.find((f) => f.kind.system === system);
      if (mine) {
        const button = document.getElementById("download");
        button.href = mine.a.browser_download_url;
        button.textContent = "Download for " + names[system];
        document.getElementById("for").textContent =
          "Version " + release.tag_name.replace(/^v/, "") + ". Free for every production, including paid ones. It updates itself.";
      }
    })
    .catch(() => {
      document.getElementById("version").textContent = "Couldn't load the file list. Use the link below.";
    });
})();
