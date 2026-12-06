# Flatpak

Builds Pre-Pro Suite as a Flatpak from the `.deb` files of a published
release. Inside Flatpak the app's own updater is turned off: Flathub (or
`flatpak update`) does the updating.

## Try it on your computer (Fedora)

Flatpak comes with Fedora. In a terminal, from the repository folder:

```sh
flatpak remote-add --if-not-exists --user flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user -y flathub org.flatpak.Builder
cd packaging/flatpak
flatpak run org.flatpak.Builder --force-clean --user --install-deps-from=flathub --install build-dir io.github.lenscubed.PreProSuite.yml
flatpak run io.github.lenscubed.PreProSuite
```

To check it's ready for Flathub:

```sh
flatpak run --command=flatpak-builder-lint org.flatpak.Builder manifest io.github.lenscubed.PreProSuite.yml
flatpak run --command=flatpak-builder-lint org.flatpak.Builder repo repo
```

(The second check needs `--repo=repo` added to the build command above.)

## After each release

```sh
pnpm flatpak-bump 0.2.0
```

That points the manifest at the new release's `.deb` files and adds the
release to the store listing. Commit, then copy both files into the app's
Flathub repository.

## Sending it to Flathub (first time only)

1. Fork https://github.com/flathub/flathub and clone it with `--branch=new-pr`.
2. Make a branch named `io.github.lenscubed.PreProSuite` and add the `.yml`
   and `.metainfo.xml` files from this folder.
3. Open a pull request against `new-pr`. Flathub's reviewers may ask for
   changes; after approval they invite you to the app's own repository.

The app id starts with `io.github.lenscubed` because Flathub checks that the
publisher controls it: here, the Lenscubed GitHub account.
