#!/usr/bin/env bash
# Instala o SicsOpen só para o usuário atual, sem sudo: programa, ícone e
# atalho no menu. Desinstalar: ./scripts/instalar.sh --remover (mantém os dados).
set -euo pipefail
RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$HOME/.local/bin/sicsopen"
DADOS="${XDG_DATA_HOME:-$HOME/.local/share}"
ATALHO="$DADOS/applications/sicsopen.desktop"
ICONE="$DADOS/icons/hicolor/256x256/apps/sicsopen.png"

if [ "${1:-}" = "--remover" ]; then
  rm -f "$BIN" "$ATALHO" "$ICONE"
  echo "Removido. Os dados continuam em $DADOS/sicsopen"
  exit 0
fi

ORIGEM="$RAIZ/target/release/sicsopen"
[ -x "$ORIGEM" ] || { echo "Compile antes: cargo build --release -p sicsopen"; exit 1; }
install -Dm755 "$ORIGEM" "$BIN"
install -Dm644 "$RAIZ/src-tauri/icons/icon.png" "$ICONE"
mkdir -p "$(dirname "$ATALHO")"
sed "s|^Exec=.*|Exec=$BIN|" "$RAIZ/scripts/sicsopen.desktop" > "$ATALHO"
command -v update-desktop-database >/dev/null && update-desktop-database "$(dirname "$ATALHO")" 2>/dev/null || true
echo "Instalado. Procure por SicsOpen no menu."
