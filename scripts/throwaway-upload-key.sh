#!/usr/bin/env bash
# A throwaway Android upload key for release checks in CI and locally (docs/cli-android-release.md): a PKCS12 keystore
# with the key `upload`, both passwords PARALLAX_KEYSTORE_PASSWORD (the variable cargo parallax reads, given to keytool
# through its environment, never its arguments), and the [android.release] table naming it appended to an app's
# parallax.toml. Never for a real app: the key is thrown away with the run.
#
# Usage: PARALLAX_KEYSTORE_PASSWORD=<password> scripts/throwaway-upload-key.sh <keystore> <parallax.toml>
set -euo pipefail
if [[ $# != 2 ]]; then
  echo "usage: PARALLAX_KEYSTORE_PASSWORD=<password> scripts/throwaway-upload-key.sh <keystore> <parallax.toml>" >&2
  exit 2
fi
: "${PARALLAX_KEYSTORE_PASSWORD:?set PARALLAX_KEYSTORE_PASSWORD to a password for the throwaway key}"
keytool -genkey -keystore "$1" -storetype PKCS12 -keyalg RSA -keysize 2048 -validity 10000 -alias upload \
  -dname "CN=Parallax CI" -storepass:env PARALLAX_KEYSTORE_PASSWORD -keypass:env PARALLAX_KEYSTORE_PASSWORD
printf '\n[android.release]\nkeystore = "%s"\nkey_alias = "upload"\n' "$1" >>"$2"
