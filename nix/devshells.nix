{
  perSystem = { self', pkgs, craneLib, utils, ... }:
    let
      craneLibWasm = craneLib.overrideToolchain self'.packages.wasmToolchain;
      commonPkgs = with pkgs; [
        cargo-edit
        openssl
        pre-commit
      ];
    in {
    devShells.default = craneLib.devShell {
      packages = commonPkgs ++ [ self'.packages.toolchain ];
      shellHook = ''
        ${utils.env}
        echo "rudof development shell loaded"
      '';
    };

    devShells.wasm = craneLibWasm.devShell {
      packages = commonPkgs ++ (with pkgs; [
        nodejs
        # Must match the `wasm-bindgen` crate version in Cargo.lock exactly.
        wasm-bindgen-cli_0_2_128
      ]);
      shellHook = ''
        ${utils.env}
        export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner
        echo "rudof wasm shell loaded"
      '';
    };

    devShells.rudof = pkgs.mkShell {
      packages = [ self'.packages.rudof ];
      shellHook = ''
        echo "rudof runtime shell loaded";
      '';
    };
  };
}
