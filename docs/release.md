# Preparing a release

## Check the exact revision

1. Check the author and committer addresses with `git log --all --format="%h %ae %ce"`. Set a [GitHub noreply address](https://docs.github.com/en/account-and-profile/how-tos/email-preferences/setting-your-commit-email-address) in the publishing checkout before committing. Do not push the private development history to the public remote.
2. Before changing visibility, inspect every branch, tag, issue and pull request. Review [Actions runs](https://docs.github.com/en/actions/how-tos/manage-workflow-runs) and any retained downloads. With an authenticated GitHub CLI, use `gh run list --repo OWNER/REPO --limit 100`, then `gh run view RUN_ID --repo OWNER/REPO --log` and `gh run download RUN_ID --repo OWNER/REPO --dir PATH` for relevant runs. Keep downloaded files outside the checkout. Check for private paths, email addresses, tokens, signing materials and missing notices. Do not execute old artifacts to inspect them.
3. Require passing formatting, Clippy, all-target tests, release builds and a RustSec audit for the candidate. The CI workflow tests all three operating systems. It uploads unsigned test packages for seven days. It does not publish releases: the Release workflow does, when a version tag is pushed.
4. Confirm that the README images render, the animation plays and the build matches the gallery. Check the attribution files in every package. Review DEPENDENCIES.txt against the actual target, including upstream notices and source links.

## Native smoke test

On each target, start with a fresh directory in `FUSEAU_CONFIG_DIR`. Test the default renderer and `ICED_BACKEND=tiny-skia`. Check the following in a desktop session.

- Add Kathmandu, change a face, reorder, cancel a drag with Escape and undo a removal. Restart and verify persistence.
- Watch the seconds advance for at least a minute. Scroll the first watch off screen. Check animation while the search overlay is open and after minimizing and restoring.
- Confirm the tourbillon moves continuously. Compare idle CPU with and without Grande Complication at the same grid size and display refresh rate.
- Check the transparency control, scaling on a second display, and local time after sleep and wake. On Linux try both X11 and Wayland. On macOS test ⌘K.
- In a disposable configuration directory, place malformed bytes in settings.ron. Launch, make a change and confirm the original bytes remain intact.

## Build packages

Use Python 3.10 or newer on the native host. Start with an empty output directory. The packager reads the current host’s locked Cargo metadata offline after building. It respects `CARGO_TARGET_DIR`.

```sh
cargo build --release --locked
python tools/package.py
```

Look in `target/dist`. The portable ZIP or tarball contains the binary and notices. Use `--portable-only` to skip native tools. The script also builds a Windows MSIX using the Windows SDK, a macOS app and disk image using Apple tools, or a Debian package using dpkg-deb. Test the Linux build on the oldest distribution you intend to support. Cross-compilation is outside the scope of this script.

### Publishing on GitHub

Pushing a tag that matches the version in Cargo.toml, such as `v0.1.27`, runs the Release workflow. It tests, builds and packages on Windows, macOS and Linux, then creates a GitHub release for the tag with the packages and a `SHA256SUMS.txt`. These builds are unsigned, and the unsigned MSIX is left out because it cannot be installed. The macOS build is for Apple Silicon.

```sh
git tag -a v0.1.27 -m "Fuseau 0.1.27"
git push origin v0.1.27
```

To publish signed packages, build and sign them as described below and attach them to the release by hand.

### Windows

The portable ZIP works without installation. An unsigned MSIX is a packaging test. To produce a signed installer, use a trusted code-signing certificate from the current user’s personal store. Set `FUSEAU_PUBLISHER` to the certificate’s exact subject before packaging. From a Developer PowerShell with SignTool available, sign a copy using the certificate thumbprint and the timestamp URL supplied by the issuer.

```powershell
$cert = Get-Item "Cert:\CurrentUser\My\$env:FUSEAU_CERT_THUMBPRINT"
$env:FUSEAU_PUBLISHER = $cert.Subject
python tools/package.py
if ($LASTEXITCODE) { throw "Package build failed" }
$files = @(Get-ChildItem -Path target/dist/*-unsigned.msix)
if ($files.Count -ne 1) { throw "Expected one package" }
$signed = $files[0].FullName.Replace("-unsigned.msix", ".msix")
Copy-Item -LiteralPath $files[0].FullName -Destination $signed -ErrorAction Stop
signtool sign /sha1 $cert.Thumbprint /fd SHA256 /tr $env:FUSEAU_TIMESTAMP_URL /td SHA256 $signed
if ($LASTEXITCODE) { throw "Signing failed" }
signtool verify /pa /v $signed
```

Only distribute the verified file. See [Microsoft’s MSIX signing guide](https://learn.microsoft.com/en-us/windows/msix/package/sign-app-package-using-signtool).

### macOS and Linux

On macOS, set `FUSEAU_MAC_IDENTITY` to the installed Developer ID Application identity before running the packager. It signs and verifies the app inside the disk image. Submit the DMG with `xcrun notarytool submit FILE.dmg --keychain-profile PROFILE --wait`, check for acceptance, then run `xcrun stapler staple FILE.dmg` and `xcrun stapler validate FILE.dmg`. See [Apple’s notarization workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow).

On Linux, inspect the package with `dpkg-deb --contents FILE.deb`. Verify runtime dependencies, launch from the desktop menu and test removal on a disposable system. For direct downloads, sign checksums using the maintainer’s release key. Keep private keys and certificates outside the repository.
