# Android release signing

Release builds must use one production keystore. The release workflow refuses to publish
an APK when the keystore is missing, and checks the resulting certificate before upload.

Create the keystore once, keep a backup outside the repository, and never commit it:

```sh
keytool -genkeypair -v \
  -keystore kokogram-release.p12 \
  -storetype PKCS12 \
  -alias kokogram \
  -keyalg RSA -keysize 4096 -validity 10000
```

Add these GitHub Actions secrets for `74mdi/kokogram`:

- `KOKOGRAM_ANDROID_KEYSTORE_BASE64`: the base64 contents of `kokogram-release.p12`
- `KOKOGRAM_ANDROID_KEYSTORE_PASSWORD`: the store password
- `KOKOGRAM_ANDROID_KEY_ALIAS`: `kokogram` (or the alias chosen above)
- `KOKOGRAM_ANDROID_KEY_PASSWORD`: the key password

The package name remains `app.kokogram`, and release version codes use the GitHub Actions
run number, so later APKs install as updates when they use the same keystore. The already
published `0.8.0` APK used the temporary debug fallback because these secrets did not exist;
Android cannot upgrade that install to a differently signed production APK. That one-time
transition requires uninstalling the debug build, after which production releases update
in place.
