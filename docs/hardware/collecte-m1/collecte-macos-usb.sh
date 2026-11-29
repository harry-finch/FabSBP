#!/usr/bin/env bash
# Collecte passive 100 % lecture seule de l'enumeration USB sur macOS pour FabSBP M1.
# Niveau d'autorite materielle : LEVEL 0 — OFFLINE / PASSIVE ONLY.
# Ce script n'ouvre AUCUN port /dev/cu.* ni aucune interface USB et n'envoie aucun octet.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT_FILE="${SCRIPT_DIR}/resultat-macos-usb.txt"

{
  echo "FabSBP M1 — Enumeration USB passive sur macOS (lecture seule)"
  echo "Date : $(date '+%Y-%m-%d %H:%M:%S %z')"
  echo "========================================================================"
  echo "1. Version macOS & architecture"
  echo "========================================================================"
  sw_vers
  echo "Arch : $(uname -m)"
  echo ""
  echo "========================================================================"
  echo "2. Peripheriques serie /dev/cu.* et /dev/tty.* (listage seul, aucune ouverture)"
  echo "========================================================================"
  ls -la /dev/cu.* /dev/tty.usb* 2>&1 || true
  echo ""
  echo "========================================================================"
  echo "3. system_profiler SPUSBDataType"
  echo "========================================================================"
  system_profiler SPUSBDataType 2>&1 || true
  echo ""
  echo "========================================================================"
  echo "4. Extraits ioreg IOUSB (FTDI / ShopBot / USB Serial / VendorID 0x0403)"
  echo "========================================================================"
  ioreg -p IOUSB -l -w 0 2>&1 | grep -i -E "ShopBot|FTDI|0x403|0403|idVendor|idProduct|USB Product Name|USB Vendor Name|USB Serial Number|IODialinDevice|IOCalloutDevice" || true
} > "${OUT_FILE}"

echo "[OK] Enumeration passive enregistree dans : ${OUT_FILE}"
echo "Tu peux maintenant debrancher le cable USB du Mac et le rebrancher sur le PC Windows SB3."
