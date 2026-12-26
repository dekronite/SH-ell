{
  description = "SH-ell - Modular Wayland desktop shell with Quickshell, wallpaper-switcher, sh-ell-settings, and skyline";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      forAll = f: nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ]
        (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAll (pkgs: import ./nixos/packages.nix { inherit pkgs; });

      nixosModules = {
        default = import ./nixos/module.nix self;
        sh-ell = import ./nixos/module.nix self;
      };

      homeManagerModules = {
        default = import ./nixos/home-manager.nix self;
        sh-ell = import ./nixos/home-manager.nix self;
      };

      devShells = forAll (pkgs:
        let
          shellPkgs = import ./nixos/packages.nix { inherit pkgs; };
        in
        {
          default = pkgs.mkShell {
            inputsFrom = [
              shellPkgs.wallpaper-switcher
              shellPkgs.sh-ell-settings
              shellPkgs.skyline
            ];
            packages = [ pkgs.cargo pkgs.rustc pkgs.clippy pkgs.rustfmt pkgs.quickshell ];
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [
              pkgs.libGL
              pkgs.wayland
              pkgs.libxkbcommon
              pkgs.libx11
              pkgs.libxcursor
              pkgs.libxrandr
              pkgs.libxi
            ];
          };
        });
    };
}
