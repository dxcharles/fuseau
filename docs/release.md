# Preparing a release

## Check the exact revision

1. Check the author and committer addresses with `git log --all --format="%h %ae %ce"`. Set a [GitHub noreply address](https://docs.github.com/en/account-and-profile/how-tos/email-preferences/setting-your-commit-email-address) in the publishing checkout before committing. Do not push the private development history to the public remote.
2. Before changing visibility, inspect every branch, tag, issue and pull request. Review [Actions runs](https://docs.github.com/en/actions/how-tos/manage-workflow-runs) and any retained downloads. With an authenticated GitHub CLI, use `gh run list --repo OWNER/REPO --limit 100`, then `gh run view RUN_ID --repo OWNER/REPO --log` and `gh run download RUN_ID --repo OWNER/REPO --dir PATH` for relevant runs. Keep downloaded files outside the checkout. Check for private paths, email addresses, tokens, signing materials and missing notices. Do not execute old artifacts to inspect them.
3. Require passing formatting, Clippy, all-target tests, release builds and a RustSec audit for the candidate. The CI workflow tests all three operating systems. It uploads unsigned test packages for seven days. It does not publish releases: the Release workflow does, when a version tag is pushed.
4. Confirm that the gallery, detail, dial, [Astronomique](astronomique.png), [winding crowns](crowns.png), [Cyclorama](cyclorama.png), [Grande Complication](grande.png) and [case picker](case-picker.png) screenshots render in the README, the animation plays and the build matches the images. The [rendering instructions](../README.md#running-the-tests-and-rendering-the-gallery) cover each screenshot. Check the attribution files in every package, including the Poly Haven room credits. Review DEPENDENCIES.txt against the actual target, including upstream notices and source links.

## Native smoke test

On each target, start with a fresh directory in `FUSEAU_CONFIG_DIR`. Test the default renderer and `ICED_BACKEND=tiny-skia`. Check the following in a desktop session.

- Add Kathmandu, change a face, reorder, cancel a drag with Escape and undo a removal. Restart and verify persistence.
- Scroll the editor controls and check that **Done** stays visible at the bottom of the panel. Verify that Enter returns to the grid. In city search and the hex field, Enter should submit the input and leave the editor open.
- Open the editor and choose **Midnight Blue**. Open the **+** under **Case**, drag both color controls and cancel with Escape. Check that Midnight Blue remains selected. Apply a different hex color to one watch, restart and verify the color. Repeat at the minimum window size.
- In the gear panel, choose **Case → +** and **Apply to all**. Confirm all cases match, then choose **Undo** and check that individual finishes return.
- Check that **Watch hover menu** starts off. Turn it on, hover over a watch and change a finish. Verify that **Edit** still opens the full editor, then restart and check that the preference persists.
- Turn **Winding crowns** on and off in the gear panel. Check the conical crown on Aviateur, guards on Plongeur and hexagonal crown on Octogone. Octogone’s dial and date window should stay in place. Check the smallest grid, the editor and the color picker.
- Compare Astronomique in two cities. The equation of time should agree while daylight pointers follow the local date and location. Check a zone without coordinates and inspect the exact readings in the editor.
- With GPU rendering, enable **Ray-traced lighting** and change the **Environment** and case roughness. Check the custom color preview. With software rendering, confirm that the cases still show their colors and the ray-tracing controls are hidden.
- On Windows, set opacity below 100% and drag a grid corner across several column counts. Release, then repeat and cancel with Escape. Check that no white strip remains along the edges and that the seconds hands, tourbillon and gear menu respond immediately afterward.
- In **Window → Title bar**, try Automatic and System, restarting after each change. Check the effective mode and the startup override `FUSEAU_SYSTEM_TITLEBAR=1`. On a Windows desktop with DWM, run `cargo test --release --locked native_caption_and_resize -- --ignored`. Check actual minimize, maximize, restore, close, Snap hover, Win+Z, Alt+Space and double-click. Repeat at 100%, 125%, 150% and 200% scaling and across monitors. Verify both light and dark themes at full and reduced opacity. Confirm software and opaque surfaces retain the standard frame.
- On macOS, select Integrated, restart and verify the traffic lights, native zoom, window dragging, double-click preference, full screen, and moving between display scales. On Linux verify normal window management and taskbar grouping under Wayland, X11 and xrdp.
- At 340 × 360, ensure the plus and gear are clickable, search retains focus, and the editor and custom color picker keep their actions accessible. Check Tab, F6, Enter, Space and Escape. At 20% opacity, toggle Full menu bar and Auto-hide menu. Check that the theme stays solid through the last visible row, the integrated Fuseau name stays in place and the scrolled grid remains fixed. Set `FUSEAU_BENCH_TITLEBAR=1` to exercise the integrated layout in the frame-time tests. Use `cargo test --release --locked review_headers -- --ignored` to render client-only checks under `target`.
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

Choose an unused version, update `Cargo.toml` and `Cargo.lock`, and commit the tested revision before tagging it. Update any README notes about features available only from source. The Release workflow checks that the tag matches the manifest, tests, builds and packages on Windows, macOS and Linux, [signs the Windows program](#signing-the-windows-build), [signs and notarizes the macOS disk image](#signing-the-macos-build), then creates a GitHub release with the packages and a `SHA256SUMS.txt`. The Linux packages and the macOS tarball are unsigned, and the unsigned MSIX is left out because it cannot be installed. The macOS build is for Apple Silicon.

```sh
version=$(cargo metadata --locked --no-deps --format-version 1 | python -c 'import json, sys; print(json.load(sys.stdin)["packages"][0]["version"])')
git tag -a "v$version" -m "Fuseau $version" && git push origin "v$version"
```

To publish a signed MSIX, build and sign it as described below and attach it to the release by hand.

### Signing the Windows build

The `sign` job of the Release workflow signs `fuseau.exe` with [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/) and repacks the portable ZIP around it. It signs in to Azure through OpenID Connect, so GitHub stores no certificate or password. The job has no checkout and runs no tests or build scripts. If signing fails, nothing is published.

Set it up once.

1. In Microsoft Entra, register an application for the workflow and add a federated credential to it. The issuer is `https://token.actions.githubusercontent.com` and the audience is `api://AzureADTokenExchange`. The subject names the repository and the environment. Read its first part from GitHub, because repositories created after 15 July 2026 include their numeric ids: `gh api repos/OWNER/REPO/actions/oidc/customization/sub` returns it as `sub_claim_prefix`. Append `:environment:release`.
2. Give the application’s service principal the **Artifact Signing Certificate Profile Signer** role on the certificate profile alone, not on the signing account or the subscription. The Azure CLI accepts the profile’s resource ID as the scope. The service principal’s object ID is listed under **Enterprise applications**.
3. On GitHub, create an environment named `release`. Limit its deployment branches and tags to `main` and `v*`. Add a required reviewer if each signature should wait for an approval.
4. In that environment, add the secrets `AZURE_CLIENT_ID`, `AZURE_TENANT_ID` and `AZURE_SUBSCRIPTION_ID`. Add the variables `SIGNING_ENDPOINT`, `SIGNING_ACCOUNT`, `SIGNING_PROFILE` and `SIGNING_PUBLISHER`. The endpoint is the regional address of the signing account, such as `https://wus2.codesigning.azure.net`. The publisher is the exact subject of the signing certificate, as `(Get-AuthenticodeSignature FILE).SignerCertificate.Subject` prints it for a file signed with the profile. The job fails if the signed program names any other publisher.

```sh
az ad app federated-credential create --id APP_ID --parameters '{"name":"github-release","issuer":"https://token.actions.githubusercontent.com","subject":"SUBJECT","audiences":["api://AzureADTokenExchange"]}'
az role assignment create --assignee-object-id SP_OBJECT_ID --assignee-principal-type ServicePrincipal --role "Artifact Signing Certificate Profile Signer" --scope PROFILE_RESOURCE_ID
```

To rehearse, run the Release workflow by hand from `main` under **Actions → Release → Run workflow**. It tests, builds and signs, then stops without publishing. Download the `fuseau-Windows` artifact, unpack it and check the program from a Developer PowerShell.

```powershell
signtool verify /pa /v /tw fuseau.exe
```

If Azure rejects the sign-in, its message quotes the subject that GitHub presented. Compare it with the federated credential. The signing certificate lasts three days and only the timestamp keeps a signature valid after that, so the job fails when the timestamp is missing.

The two Azure actions in the job are pinned to commits. To update one, read its release notes, then change the commit and the version in its comment together.

### Signing the macOS build

The `sign-macos` job of the Release workflow takes the app out of the unsigned disk image, signs it with a Developer ID Application certificate, builds and signs a new disk image, has Apple notarize it and staples the ticket. Like the Windows job, it has no checkout and runs no tests or build scripts. It fails, and nothing is published, unless Gatekeeper accepts the result and both signatures name the expected team.

Unlike the Windows setup, GitHub stores the signing key here. Environment secrets cannot be read back, but a workflow run on `main` or on a `v*` tag can use them, so anyone who can push to the repository could sign. Keep write access to yourself, and revoke the certificate and the password at Apple if the account is ever compromised.

Set it up once, in the same `release` environment.

1. Export the Developer ID Application identity, certificate and private key together, from Keychain Access as a `.p12` file with a strong password. Keep the file outside the repository and delete it afterwards.
2. Add the secret `MACOS_CERTIFICATE` with the file in Base64 and `MACOS_CERTIFICATE_PASSWORD` with its password.
3. Create an app-specific password for the workflow alone at [account.apple.com](https://account.apple.com). Add the secrets `APPLE_ID` and `APPLE_APP_PASSWORD`.
4. Add the variable `MACOS_TEAM_ID` with the ten-character team identifier, as it appears in parentheses in the certificate’s name.

```sh
base64 -i FILE.p12 | gh secret set MACOS_CERTIFICATE --env release
gh secret set MACOS_CERTIFICATE_PASSWORD --env release
gh secret set APPLE_ID --env release
gh secret set APPLE_APP_PASSWORD --env release
gh variable set MACOS_TEAM_ID --env release --body TEAMID
```

To rehearse, run the Release workflow by hand from `main`, then download the `fuseau-macOS` artifact and run `spctl --assess --type open --context context:primary-signature --verbose FILE.dmg`. If Apple rejects a submission, `xcrun notarytool log ID` with the same sign-in gives the reasons. The certificate expires after five years: replace the two certificate secrets when it is renewed.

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

The Release workflow signs the macOS disk image. To do the same on a Mac, set `FUSEAU_MAC_IDENTITY` to the installed Developer ID Application identity before running the packager, as `security find-identity -v -p codesigning` lists it. The packager signs and verifies the app, then the disk image around it. To notarize as well, store the credentials once with `xcrun notarytool store-credentials PROFILE` and set `FUSEAU_NOTARY_PROFILE` to that name. The packager then submits the disk image to Apple, waits, staples the ticket and checks the result with Gatekeeper. It fails if Apple rejects the file: `xcrun notarytool log ID --keychain-profile PROFILE` gives the reasons. The tarball stays unsigned. See [Apple’s notarization workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow).

```sh
FUSEAU_MAC_IDENTITY="Developer ID Application: NAME (TEAMID)" FUSEAU_NOTARY_PROFILE=PROFILE python tools/package.py
```

On Linux, inspect the package with `dpkg-deb --contents FILE.deb`. Verify runtime dependencies, launch from the desktop menu and test removal on a disposable system. For direct downloads, sign checksums using the maintainer’s release key. Keep private keys and certificates outside the repository.
