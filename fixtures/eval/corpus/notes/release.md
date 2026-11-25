# Release checklist

1. Run the full test suite and the fake eval gate.
2. Bump the version in `tauri.conf.json` and write the changelog.
3. Build the AppImage and the NSIS installer.
4. Publish the composite checksum next to the artifacts.
5. Push the annotated tag `v0.1.0`.
6. Announce the release in the notes channel.

## Rollback

If a release breaks startup, move traffic back to the previous tag. Rollback
means checking out the previous tag, rebuilding the bundle and re-publishing
the checksum. Never edit an already published artifact.
