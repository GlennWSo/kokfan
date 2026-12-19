{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    esp-rs.url = "github:leighleighleigh/esp-rs-nix";
    esp-rs.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = {
    nixpkgs,
    esp-rs,
    ...
  }: let
    system = "x86_64-linux";
    pkgs = import nixpkgs {inherit system;};
  in {
    devShells.${system}.default = pkgs.mkShell {
      packages = [
        esp-rs.packages.${system}.esp-rs
        pkgs.espflash
        pkgs.esp-generate
        pkgs.rustfmt
        pkgs.rust-analyzer
      ];
    };
  };
}
