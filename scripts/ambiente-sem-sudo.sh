#!/usr/bin/env bash
# Prepara os cabeçalhos do WebKitGTK/GTK para compilar o app SEM sudo.
#
# Baixa os pacotes -dev do Debian/Ubuntu/Mint e os extrai numa pasta do usuário;
# nada é instalado no sistema. As bibliotecas de execução (libwebkit2gtk-4.1-0)
# continuam sendo as do sistema.
#
# Uso:  source scripts/ambiente-sem-sudo.sh && cargo build --release -p sicsopen
#
# Quem tem sudo não precisa disto:
#   sudo apt install libwebkit2gtk-4.1-dev build-essential

SICS_SYSROOT="${SICS_SYSROOT:-$HOME/.local/opt/sicsopen-sysroot}"

_sics_preparar() (
  set -euo pipefail
  local lib="$SICS_SYSROOT/usr/lib/x86_64-linux-gnu" tmp
  if [ ! -e "$lib/pkgconfig/webkit2gtk-4.1.pc" ]; then
    tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
    cd "$tmp"
    apt-get install --print-uris -y --no-install-recommends libwebkit2gtk-4.1-dev \
      | grep "^'" | cut -d"'" -f2 | grep -E 'dev' > uris
    xargs -a uris -P4 -n1 curl -sfO --retry 3
    mkdir -p "$SICS_SYSROOT"
    for d in *.deb; do dpkg -x "$d" "$SICS_SYSROOT"; done
  fi
  # Links .so que apontam para a biblioteca de execução: usar a do sistema.
  find "$lib" -maxdepth 1 -xtype l -name '*.so' | while read -r l; do
    alvo="$(basename "$(readlink "$l")")"
    base="$(echo "$alvo" | grep -oE '^.*\.so\.[0-9]+' || true)"
    for c in "/usr/lib/x86_64-linux-gnu/$alvo" "/usr/lib/x86_64-linux-gnu/$base"; do
      [ -n "$base" ] && [ -e "$c" ] && ln -sf "$c" "$l" && break
    done
  done
  # .pc que já existem no sistema também precisam ser vistos pelo sysroot.
  for d in /usr/lib/x86_64-linux-gnu/pkgconfig /usr/share/pkgconfig; do
    [ -d "$d" ] || continue
    for p in "$d"/*.pc; do
      [ -e "$SICS_SYSROOT$d/$(basename "$p")" ] || { mkdir -p "$SICS_SYSROOT$d"; cp "$p" "$SICS_SYSROOT$d/"; }
    done
  done
)
_sics_preparar || echo "ERRO: falha ao preparar $SICS_SYSROOT" >&2

export PKG_CONFIG_SYSROOT_DIR="$SICS_SYSROOT"
export PKG_CONFIG_LIBDIR="$SICS_SYSROOT/usr/lib/x86_64-linux-gnu/pkgconfig:$SICS_SYSROOT/usr/share/pkgconfig"
