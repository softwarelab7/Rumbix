#!/bin/bash
# Crea la llave con la que se firman los paquetes de Rumbix. Se corre UNA vez, en tu computador.
set -euo pipefail
umask 077
DEST="$HOME/rumbix-llave-privada.asc"
if [ -e "$DEST" ]; then echo "Ya existe $DEST. No la reemplazo."; exit 1; fi
export GNUPGHOME; GNUPGHOME=$(mktemp -d); trap 'gpgconf --kill gpg-agent || true; rm -rf "$GNUPGHOME"' EXIT
gpg --batch --quiet --passphrase '' --quick-generate-key 'Rumbix (paquetes) <noreply@rumbix.invalid>' rsa4096 sign never
gpg --batch --quiet --armor --export-secret-keys > "$DEST"
echo
echo "Lista. Tu llave quedó en: $DEST"
echo "Huella: $(gpg --list-keys --with-colons | awk -F: '/^fpr/{print $10; exit}')"
if command -v wl-copy > /dev/null && wl-copy < "$DEST" 2> /dev/null; then echo "También quedó copiada: solo pégala en GitHub."; fi
echo "No se la mandes a nadie, ni por chat."
