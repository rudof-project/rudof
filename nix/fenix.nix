{ inputs, ... }: {
  flake-file.inputs = {
    fenix = {
      url = "github:nix-community/fenix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  perSystem = { system, inputs', self', ... }: {
    _module.args.pkgs = import inputs.nixpkgs {
      inherit system;
      overlays = [ inputs.fenix.overlays.default ];
    };

    packages.toolchain = inputs'.fenix.packages.stable.withComponents [
      "cargo"
      "rustc"
      "rustfmt"
      "clippy"
      "rust-src"
    ];

    packages.wasmToolchain = inputs'.fenix.packages.combine [
      self'.packages.toolchain
      inputs'.fenix.packages.targets.wasm32-unknown-unknown.stable.rust-std
    ];
  };
}
