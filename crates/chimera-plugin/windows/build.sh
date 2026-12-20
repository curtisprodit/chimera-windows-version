#!/usr/bin/env bash
# Build CHIMERA.clap and CHIMERA.vst3 for Windows (x64), in Git Bash, into target/bundled. Both hold
# the same DLL: it exports clap_entry, and clap-wrapper adds the VST3 entry point. Unsigned.
#
#   crates/chimera-plugin/windows/build.sh [--install] [--package]
#   --install  copy into Common Files\CLAP and Common Files\VST3 (needs an administrator, as CI is)
#   --package  both, with the licences and a how-to, as a CHIMERA folder in
#              out/release/CHIMERA-windows.zip (../release.ts adds the manifest)
set -euo pipefail
cd "$(dirname "$0")/../../.."

# The page the editor shows is embedded by build.rs, so it has to exist first.
bun install --frozen-lockfile
bun run build
cargo build -p chimera-plugin --profile plugin

out=target/bundled
rm -rf "$out"
mkdir -p "$out/CHIMERA.vst3/Contents/x86_64-win" "$out/CHIMERA.vst3/Contents/Resources"
bun tools/third-party-notices.ts > "$out/THIRD-PARTY-LICENSES.txt"
cp LICENSE "$out/"
cp target/plugin/chimera_plugin.dll "$out/CHIMERA.clap"
cp target/plugin/chimera_plugin.dll "$out/CHIMERA.vst3/Contents/x86_64-win/CHIMERA.vst3"
cp LICENSE "$out/THIRD-PARTY-LICENSES.txt" "$out/CHIMERA.vst3/Contents/Resources/"

for arg in "$@"; do
  case "$arg" in
    --install)
      common=$(cygpath -u "${COMMONPROGRAMFILES:-C:\\Program Files\\Common Files}")
      mkdir -p "$common/CLAP" "$common/VST3"
      rm -rf "$common/VST3/CHIMERA.vst3"
      cp "$out/CHIMERA.clap" "$common/CLAP/"
      cp -R "$out/CHIMERA.vst3" "$common/VST3/"
      echo "installed into $common"
      ;;
    --package)
      version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
      pkg=$(mktemp -d)
      mkdir "$pkg/CHIMERA"
      cp -R "$out/CHIMERA.clap" "$out/CHIMERA.vst3" "$out/LICENSE" "$out/THIRD-PARTY-LICENSES.txt" "$pkg/CHIMERA/"
      # with CRLF line ends, so every Notepad shows its lines
      sed 's/$/\r/' > "$pkg/CHIMERA/How to install.txt" <<EOF
CHIMERA $version, a voice instrument: CLAP and VST3 for Windows 10 and 11 (x64).

If Windows marked the download as from the internet, first right-click CHIMERA-windows.zip, choose
Properties, tick Unblock and press OK. Then extract it.

Copy each plugin into its folder (in File Explorer, paste the path into the address bar):

  CHIMERA.clap  C:\\Program Files\\Common Files\\CLAP
  CHIMERA.vst3  C:\\Program Files\\Common Files\\VST3

Windows asks for an administrator's permission to copy there. Then rescan plugins in your DAW and
put CHIMERA on an instrument track. Its editor uses Microsoft Edge WebView2, which comes with
Windows 10 and 11.

More: https://chimera.audio/plugin/
EOF
      mkdir -p out/release
      zip=$(cygpath -w "$PWD/out/release/CHIMERA-windows.zip")
      rm -f out/release/CHIMERA-windows.zip
      (cd "$pkg" && 7z a -tzip -bso0 "$zip" CHIMERA)
      rm -rf "$pkg"
      ;;
  esac
done
