#!/usr/bin/env bash
# Prepara o que falta para compilar a janela (FLTK) SEM sudo: cmake e os
# cabeçalhos do X11, Xft e Fontconfig.
#
# Baixa os pacotes do próprio Debian/Ubuntu/Mint (o apt confere a assinatura) e
# os extrai numa pasta do usuário; nada é instalado no sistema. As bibliotecas
# de execução continuam sendo as do sistema.
#
# Uso:  source scripts/ambiente-sem-sudo.sh && cargo build --release -p sicsopen
#
# Quem tem sudo não precisa disto:
#   sudo apt install build-essential cmake libx11-dev libxext-dev libxft-dev \
#     libxinerama-dev libxcursor-dev libxrender-dev libxfixes-dev libfontconfig-dev

SICS_SYSROOT="${SICS_SYSROOT:-$HOME/.local/opt/sicsopen-sysroot}"

_sics_preparar() (
  set -euo pipefail
  local lib="$SICS_SYSROOT/usr/lib/x86_64-linux-gnu" tmp
  if [ ! -x "$SICS_SYSROOT/usr/bin/cmake" ] || [ ! -e "$SICS_SYSROOT/usr/include/X11/Xft/Xft.h" ]; then
    tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
    cd "$tmp"
    apt-get install --print-uris -y --no-install-recommends cmake libx11-dev libxext-dev libxft-dev \
      libxinerama-dev libxcursor-dev libxrender-dev libxfixes-dev libfontconfig-dev \
      | grep "^'" | awk '{print $2}' | cut -d_ -f1 > pacotes
    xargs -a pacotes apt-get download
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
  done || true
)
_sics_preparar || echo "ERRO: falha ao preparar $SICS_SYSROOT" >&2

export PATH="$SICS_SYSROOT/usr/bin:$PATH"
# Só o cmake precisa das bibliotecas extraídas para rodar.
export LD_LIBRARY_PATH="$SICS_SYSROOT/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export CMAKE_PREFIX_PATH="$SICS_SYSROOT/usr"
export CMAKE_INCLUDE_PATH="$SICS_SYSROOT/usr/include:$SICS_SYSROOT/usr/include/freetype2"
export CMAKE_LIBRARY_PATH="$SICS_SYSROOT/usr/lib/x86_64-linux-gnu"
export CFLAGS="-isystem $SICS_SYSROOT/usr/include -isystem $SICS_SYSROOT/usr/include/freetype2"
export CXXFLAGS="$CFLAGS"
export RUSTFLAGS="-L native=$SICS_SYSROOT/usr/lib/x86_64-linux-gnu"
