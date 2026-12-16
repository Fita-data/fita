# Releasing fita

A release of fita is a version tag, `vX.Y.Z`, on `main`. The tag starts two workflows:

- `release.yml` (written by [dist](https://github.com/axodotdev/cargo-dist)) builds the archives for seven targets, the shell and PowerShell installers and the Homebrew formula, attests every artifact, and creates the GitHub release with the notes of `CHANGELOG.md`. `publish-homebrew.yml` then pushes the formula, with the shell completions added, to [Fita-data/homebrew-tap](https://github.com/Fita-data/homebrew-tap).
- `docker.yml` builds the image for `linux/amd64` and `linux/arm64`, scans it and pushes it to `ghcr.io/fita-data/fita` as `X.Y.Z`, `X.Y` and `latest`.

Neither publishes to crates.io: that is done by hand, before the tag, because the crates of [fita-packs](https://github.com/Fita-data/fita-packs) have to be there first.

## What the release needs once

- The repository `Fita-data/homebrew-tap`, public, with a `Formula/` folder.
- The secret `HOMEBREW_TAP_TOKEN` in `Fita-data/fita`: a fine-grained token with `contents: write` on the tap and nothing else.
- GitHub Packages enabled for the organization. After the first push, make the `fita` package public.
- A crates.io token for `cargo login`, owned by the maintainers.

## Before the tag

1. `main` is green in CI, including the `bench` job, and the nightly `bench-medium` and `perf` jobs of the last night passed.
2. The version is the same in `Cargo.toml` of this repository and of `fita-packs`, and the dependency `fita-pack = "X.Y"` asks for it.
3. `CHANGELOG.md` has a section for the version, with today's date, in both repositories. The release notes are taken from it.
4. `THIRD_PARTY.md` is current. After any change of dependencies, write it again and commit it:

   ```sh
   cargo about generate --manifest-path crates/fita/Cargo.toml -c about.toml about.hbs -o THIRD_PARTY.md
   ```

5. The completions in `completions/` are current. A test fails when they differ from what `fita completions` prints; its message gives the command to write each one again.
6. The release still plans and builds:

   ```sh
   dist plan
   dist build --artifacts=local --target x86_64-unknown-linux-gnu
   ```

## crates.io

The crates go up in dependency order: those of `fita-packs` first, then those of this repository. `cargo publish --workspace` works the order out and waits for each crate to be in the index before the next:

```sh
cargo search fita --limit 20        # the names are still ours or still free
cd ../fita-packs && cargo publish --workspace
cd ../fita && cargo publish --workspace
```

`fita-architecture` holds the architecture tests and is never published (`publish = false`). A crate on crates.io cannot be replaced: if one fails half way, fix it, raise the patch version and publish from there.

## The tag

```sh
git switch main && git pull
git tag -s vX.Y.Z -m "fita X.Y.Z"
git push origin vX.Y.Z
```

Tag `fita-packs` with the same version. The tag must point at the commit with the version and the changelog; `release.yml` refuses a tag whose version is not the one in `Cargo.toml`.

## After the tag

Check that the release can be installed by each way, and run the demo with what was installed:

```sh
brew install fita-data/tap/fita
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Fita-data/fita/releases/download/vX.Y.Z/fita-installer.sh | sh
docker run --rm ghcr.io/fita-data/fita:X.Y.Z --version
```

On Windows:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/Fita-data/fita/releases/download/vX.Y.Z/fita-installer.ps1 | iex"
```

`fita --version` prints the version with the short commit and date of the build. The provenance of an archive can be checked with `gh attestation verify fita-x86_64-unknown-linux-gnu.tar.gz --repo Fita-data/fita`.

If a build fails after the release was created, fix it on `main` and release the next patch version. Do not move a tag that was pushed.

## Changing the release workflow

`release.yml` is written by dist from `dist-workspace.toml`. The actions it uses are pinned by commit in `[dist.github-action-commits]` there, and one line is fixed by hand: dist 0.34 writes the call to `publish-homebrew.yml` as `uses: $/…`, which must be `uses: ./…`. Because of that line, `allow-dirty = ["ci"]` stops dist from checking or writing the file. To change the release, change `dist-workspace.toml`, comment out `allow-dirty` and run:

```sh
dist generate --mode ci
git diff .github/workflows/release.yml
```

Then fix the `uses: ./.github/workflows/publish-homebrew.yml` line, add the version comments after the pinned commits, and put `allow-dirty` back. When Dependabot updates an action in `release.yml`, update its commit in `dist-workspace.toml` too. `dist plan` warns that the Homebrew publish job is disabled: that is expected, because `publish-homebrew.yml` takes its place to add the completions to the formula.

Builds use the `dist` profile of `Cargo.toml`: thin LTO, one codegen unit, stripped, with unwinding kept so a panic in `fita review` still restores the terminal.

## The container image

```sh
docker build -t fita .
docker run --rm -v "$PWD:/project" --user "$(id -u):$(id -g)" fita run customers
```

To build it against a `fita-packs` checkout that is not published yet, add `--build-context fita-packs=../fita-packs` (it uses the local `.cargo/config.toml` described in [DEVELOPMENT.md](DEVELOPMENT.md)). The image is distroless and runs as a non-root user; `--user` lets it write `.fita/` in a mounted folder on Linux.
