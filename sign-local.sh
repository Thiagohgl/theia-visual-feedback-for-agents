#!/bin/bash
set -euo pipefail
umask 077
key="$2"
dir=$(dirname "$key")
mkdir -p "$dir"

if [[ ! -e "$key" ]]; then
    work=$(mktemp -d "$dir/.new.XXXXXX")
    trap 'rm -rf "$work"' EXIT
    cat > "$work/config" <<'CONFIG'
[req]
distinguished_name = name
prompt = no
x509_extensions = signing
[name]
CN = Theia Local Development
[signing]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
CONFIG
    /usr/bin/openssl req -config "$work/config" -new -x509 -newkey rsa:3072 \
        -sha256 -nodes -days 7300 -keyout "$work/key" -out "$work/cert"
    /usr/bin/openssl pkcs12 -export -inkey "$work/key" -in "$work/cert" \
        -passout pass:Theia -out "$work/identity.p12"
    ln "$work/identity.p12" "$key"
fi
xcrun clang -framework Foundation -framework Security LocalSigner.m -o "$1/local-signer"
"$1/local-signer" "$key" "$1/Theia.app"
codesign -d -r- "$1/Theia.app" 2>&1 | grep -q '^designated => .*certificate leaf = H'
