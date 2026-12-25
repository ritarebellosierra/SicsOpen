#!/usr/bin/env bash
# Gera target/sicsopen_<versão>_amd64.deb a partir do binário já compilado.
set -euo pipefail
RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
V="$(sed -n 's/^version = "\(.*\)"/\1/p' "$RAIZ/Cargo.toml" | head -1)"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
chmod 755 "$T"
install -Dm755 "$RAIZ/target/release/sicsopen" "$T/usr/bin/sicsopen"
install -Dm644 "$RAIZ/janela/icone.png" "$T/usr/share/icons/hicolor/256x256/apps/sicsopen.png"
install -Dm644 "$RAIZ/scripts/sicsopen.desktop" "$T/usr/share/applications/sicsopen.desktop"
install -Dm644 "$RAIZ/LICENSE" "$T/usr/share/doc/sicsopen/copyright"
mkdir -p "$T/DEBIAN"
cat > "$T/DEBIAN/control" <<C
Package: sicsopen
Version: $V
Architecture: amd64
Maintainer: Contribuidores do SicsOpen <noreply@github.com>
Installed-Size: $(du -sk "$T/usr" | cut -f1)
Depends: libc6, libgcc-s1, libx11-6, libxft2, libfontconfig1, libxinerama1, libxcursor1, libxrender1, libxfixes3, fonts-noto-core | fonts-dejavu-core | fonts-ubuntu
Recommends: xdg-utils, xreader | evince | atril | okular
Section: office
Priority: optional
Homepage: https://github.com/ritarebellosierra/SicsOpen
Description: Gestão de corretora de seguros
 Reimplementação aberta do SICS/SicsWin: clientes, apólices, comissões,
 sinistros, agenda e relatórios, com importação dos bancos antigos.
C
dpkg-deb --root-owner-group --build "$T" "$RAIZ/target/sicsopen_${V}_amd64.deb"
