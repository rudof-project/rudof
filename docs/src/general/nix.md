# Nix

The rudof repository has a [`flake.nix`](https://github.com/rudof-project/rudof/blob/master/flake.nix). It provides a package, apps, a development shell, and NixOS and home-manager modules, so other Nix projects can use rudof directly. It supports `x86_64-linux`, `aarch64-linux` and `aarch64-darwin`.

## Prerequisites

You need [Nix](https://nixos.org/download) with the `flakes` and `nix-command` experimental features enabled.

## Try it without installing

You can run `rudof` directly from the flake without permanently installing anything:

```shell
nix run github:rudof-project/rudof#rudof -- <rudof-flags>
```

For example, to print the help message:

```shell
nix run github:rudof-project/rudof#rudof -- --help
```

## Install into your profile

To install `rudof` persistently into your user profile, run:

```shell
nix profile install github:rudof-project/rudof#rudof
```

After this, `rudof` will be available in your `$PATH` for the current user.

To later upgrade to a newer version, run:

```shell
nix profile upgrade '.*rudof.*'
```

## Available outputs

The flake exposes the following outputs:

| Output                 | Description                                                                            |
|------------------------|----------------------------------------------------------------------------------------|
| `packages.default`     | Same as `packages.rudof`                                                               |
| `packages.rudof`       | The main CLI binary                                                                    |
| `apps.default`         | Same as `apps.rudof`                                                                   |
| `apps.rudof`           | Runs the `rudof` binary                                                                |
| `apps.rudof-generate`  | Runs the `rudof-generate` utility bundled in the `rudof` package                       |
| `devShells.default`    | Development shell with the full Rust toolchain                                         |
| `devShells.rudof`      | Development shell with the flake `packages.rudof` available                            |
| `nixosModules.default` | NixOS module exposing `programs.rudof` ([See reference](../references/nix-options.md)) |
| `homeModules.default`  | home-manager module exposing `programs.rudof` ([See reference](../references/nix-options.md)) |

You can list all available outputs with:

```shell
nix flake show github:rudof-project/rudof
```

## Using the flake as an input in your project

Add `rudof` as a flake input:

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rudof.url = "github:rudof-project/rudof";
    rudof.inputs.nixpkgs.follows = "nixpkgs";
  };
}
```

Reference the package for your system directly, for example in a `devShell`, a NixOS configuration, or anywhere else `pkgs`-like values are built:

```nix
{ inputs, system, ... }:
{
  environment.systemPackages = [ inputs.rudof.packages.${system}.rudof ];
}
```

## NixOS module

Import `nixosModules.default` and enable `programs.rudof`:

```nix
{
  imports = [ rudof.nixosModules.default ];

  programs.rudof = {
    enable = true;
    # package = <override the default rudof package>;
    settings = {
      # any rudof setting, e.g.:
      # version = "0.0.0";
    };
    extraArgs = [ "--some-flag" ];
  };
}
```

## home-manager module

Same config, via `homeModules.default`:

```nix
{
  imports = [ rudof.homeModules.default ];

  programs.rudof = {
    enable = true;
    settings = {
      # ...
    };
  };
}
```
