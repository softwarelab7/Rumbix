#!/bin/bash
# Arma el .rpm y lo firma. Uso: empacar.sh VERSION CARPETA_DE_SALIDA
# La llave privada llega en la variable FIRMA (secreto RUMBIX_FIRMA de GitHub). Si no está,
# el paquete sale sin firma y solo se ensaya la firma con una llave desechable.
set -euo pipefail
V=$1; SALE=$2; RAIZ=$(cd "$(dirname "$0")/.." && pwd)
export GNUPGHOME; GNUPGHOME=$(mktemp -d); trap 'gpgconf --kill gpg-agent || true; rm -rf "$GNUPGHOME"' EXIT

armar() { rpmbuild -bb --define "raiz $RAIZ" --define "version_app $V" --define "_rpmdir $1" "${@:2}" "$RAIZ/empaque/rumbix.spec"; }
firmar() { # carpeta: arma con la llave que haya en GNUPGHOME, firma y comprueba
  local id bd; id=$(gpg --list-secret-keys --with-colons | awk -F: '/^fpr/{print $10; exit}')
  gpg --armor --export "$id" > "$GNUPGHOME/publica.asc"
  armar "$1" --define "llave $GNUPGHOME/publica.asc"
  rpmsign --define "_gpg_name $id" --addsign "$1"/x86_64/rumbix-"$V"-1.x86_64.rpm
  bd=$(mktemp -d); rpmkeys --dbpath "$bd" --import "$GNUPGHOME/publica.asc"
  rpmkeys --dbpath "$bd" --checksig -v "$1"/x86_64/rumbix-"$V"-1.x86_64.rpm | tee "$GNUPGHOME/revision"
  grep -qi 'signature.*OK' "$GNUPGHOME/revision"
  echo "Firmado con la llave $id"
}

if [ -n "${FIRMA:-}" ]; then
  printf '%s\n' "$FIRMA" | gpg --batch --quiet --import
  unset FIRMA
  firmar "$SALE"
else
  echo "Sin RUMBIX_FIRMA: el paquete sale sin firma. Ensayo con una llave desechable."
  gpg --batch --quiet --passphrase '' --quick-generate-key 'Ensayo <ensayo@rumbix.invalid>' rsa3072 sign 1d
  E=$(mktemp -d); firmar "$E"; rm -rf "$E"
  armar "$SALE"
fi
