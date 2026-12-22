# Installation

rudof is a single binary, `rudof`. You can install it from a release, a package manager, Cargo, Nix or Docker. To use rudof from code instead, see [Using rudof from code](../library/rust.md).

## Release binaries

Each [GitHub release](https://github.com/rudof-project/rudof/releases/latest) has binaries for Linux, Windows and macOS. In the commands below, replace `X.Y.Z` with the release version, for example `0.3.42`.

| Platform | File |
| --- | --- |
| Linux (x86_64) | `rudof_X.Y.Z_x86_64_linux_gnu` |
| Linux (aarch64) | `rudof_X.Y.Z_aarch64_linux_gnu` |
| Windows (x86_64) | `rudof_X.Y.Z_x86_64_windows_msvc.exe` |
| macOS (Intel) | `rudof_X.Y.Z_x86_64_apple` |
| macOS (Apple silicon) | `rudof_X.Y.Z_aarch64_apple` |

### Linux

Replace `<arch>` with `x86_64` or `aarch64`:

```sh
curl -L -o rudof https://github.com/rudof-project/rudof/releases/download/X.Y.Z/rudof_X.Y.Z_<arch>_linux_gnu
chmod +x rudof
```

Move the file to a folder on your `PATH`, for example `~/.local/bin`.

### Windows

In PowerShell or the command prompt (Windows 10 or later):

```sh
curl -L -o rudof.exe https://github.com/rudof-project/rudof/releases/download/X.Y.Z/rudof_X.Y.Z_x86_64_windows_msvc.exe
```

Move `rudof.exe` to a folder on your `PATH`.

### macOS

Replace `<arch>` with `aarch64` for Apple silicon, or `x86_64` for Intel:

```sh
curl -L -o rudof https://github.com/rudof-project/rudof/releases/download/X.Y.Z/rudof_X.Y.Z_<arch>_apple
chmod +x rudof
```

The binary is not signed. The first time you run it, macOS can block it. To allow it, open System Settings, Privacy & Security, and select Open Anyway.

## Package managers

### Debian and Ubuntu

rudof is in [Debian](https://packages.debian.org/source/sid/rudof). Each release also has a `.deb` package:

```sh
curl -L -o rudof.deb https://github.com/rudof-project/rudof/releases/download/X.Y.Z/rudof_X.Y.Z_amd64.deb
sudo dpkg -i rudof.deb
```

### Fedora, RHEL and other RPM distributions

```sh
curl -L -o rudof.rpm https://github.com/rudof-project/rudof/releases/download/X.Y.Z/rudof_X.Y.Z_x86_64.rpm
sudo rpm -i rudof.rpm
```

### Nix

```sh
nix run github:rudof-project/rudof#rudof -- --help
```

The [Nix page](./nix.md) describes the flake, the profile installation, and the NixOS and home-manager modules.

## Cargo

If you have a [Rust toolchain](https://rustup.rs/), install rudof from [crates.io](https://crates.io/crates/rudof_cli):

```sh
cargo install rudof_cli
```

This installs the `rudof` binary and the `rudof-completions` binary. Optional features add more backends, for example `cargo install rudof_cli --features qlever` for the [QLever backend](../guides/backends.md#the-qlever-backend).

## Docker

Each release publishes a Docker image to the GitHub Container Registry and Docker Hub. The image runs `rudof`, so the arguments of `docker run` go to `rudof`:

```sh
docker run --rm ghcr.io/rudof-project/rudof:latest --version
```

To give rudof access to local files, mount the current folder:

```sh
docker run --rm -v "$PWD":/data -w /data ghcr.io/rudof-project/rudof:latest \
  validate user.ttl --schema user.shex --shapemap user.sm
```

The same image is on Docker Hub as `angelip2303/rudof`.

## Build from source

You need a recent stable [Rust toolchain](https://rustup.rs/).

```sh
git clone https://github.com/rudof-project/rudof.git
cd rudof
cargo build --release
```

The binary is `target/release/rudof`.

If the native build fails on Windows, build inside WSL (Windows Subsystem for Linux).

To make your own Debian package, use `cargo-deb`:

```sh
cargo install cargo-deb
cargo deb
sudo dpkg -i target/debian/*.deb
```

## Make sure that rudof works

```sh
rudof --version
```

Then continue with the [quick start](./getting-started.md).
