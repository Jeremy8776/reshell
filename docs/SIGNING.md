# Signing Reshell with SignPath

A short guide for Jeremy. The repository, its licence and its README are there since 27/12/2026. There is no account at SignPath yet.
Read on 27/12/2026 from [the conditions](https://signpath.org/terms) and
[the page about GitHub](https://docs.signpath.io/trusted-build-systems/github). SignPath calls its conditions a draft, so
look at them again before you begin.

## What it gives

Without a signature Windows warns about a program that was downloaded, and shows no publisher. The SignPath Foundation signs
open source programs for free. Three things to know first:

- **The publisher that Windows shows is "SignPath Foundation"**, not you and not Reshell.
- They can say no, and they can take a certificate back. There is no right to one.
- A signature does not promise that all warnings stop at once. Windows also looks at how well known a file is.

## What it needs

| Condition | Reshell today |
|---|---|
| A public repository, with everything needed to build it | Done: https://github.com/Jeremy8776/reshell |
| An open source licence approved by the OSI, for all parts, and no second commercial licence | Done: MIT or Apache-2.0 |
| Already released, in the form that will be signed | Prepared: version 0.2.1, unsigned. It counts once it is published |
| A page that says what the program does | Done: the README |
| A page called "Code signing policy" | Done: [the policy](CODE-SIGNING-POLICY.md), linked from the README and the release. Its second paragraph changes once they have said yes |
| Sign-in with a second factor, on GitHub and SignPath | You |
| Built by GitHub's own machines, from the source in the repository | Done: `.github/workflows/release.yml` |
| Product name and version written in the program file, the same in every build | Done, in `crates/reshell/build.rs` |
| Warns before it changes the system, and can be removed | Done: hiding the taskbar asks first and is undone at the end. The installer has an uninstaller, and `reshell --remove` does the same for the ZIP file |
| Says what data it sends | It sends none about the person. After a yes it asks GitHub once a day for the newest version, and not without one. The policy says so |

The code from others is no obstacle: Smooth's three crates and all libraries we use have a licence such as MIT or Apache-2.0.

**The licence is "MIT OR Apache-2.0"**, as in most of the Rust world. Anybody may use the code, also in products they sell. A licence that was given
for a version cannot be taken back for it.

## What to do, in this order

1. Done: the licence and the README.
2. Done: the repository is public. Its history was searched for passwords, keys and addresses first.
3. Switch on two-factor sign-in on GitHub.
4. Publish a first release without a signature.
5. Open [signpath.org/apply](https://signpath.org/apply) and fill in the form: the address of the repository, its licence and
   the release. The form could not be read for this guide, so it may ask for more.
6. Wait for the answer. They name no time.
7. When it is a yes: sign in at SignPath, add "GitHub.com" as trusted build system, and link it to the project Reshell. Make an API token.
8. On GitHub: Settings, Secrets and variables, Actions, New repository secret. Call it `SIGNPATH_API_TOKEN` and paste the token
   there. Do not paste it in a chat.
9. At SignPath, make the two artifact configurations that are below.
10. Switch it on: Settings, Secrets and variables, Actions, Variables, New repository variable. Call it `SIGNPATH_ORGANIZATION_ID`, with the ID from your page at SignPath. It is no secret.
11. For each release: press "Approve" at SignPath, twice. First for the program, and a little later for the installer that it is in.

## The switch

[release.yml](../.github/workflows/release.yml) has all the steps. They are left out until the variable `SIGNPATH_ORGANIZATION_ID` is there, and in runs that are started by hand. To switch signing off again, delete the variable.

| Name on GitHub | Kind | What |
|---|---|---|
| `SIGNPATH_ORGANIZATION_ID` | Variable | The switch, and the ID of the organisation |
| `SIGNPATH_API_TOKEN` | Secret | The token. Only the two steps that sign can read it |
| `SIGNPATH_PROJECT` | Variable | The slug of the project, if it is not `reshell` |
| `SIGNPATH_POLICY` | Variable | The slug of the signing policy, if it is not `release-signing` |

The order matters: the program is signed before it is packed, and the installer after it is made. Then both signatures are looked at, the installer is tried out, and the SHA-256 is written down last, because a signature changes a file.
Each of the two waits up to two hours for your yes. After that the run fails, and "Re-run failed jobs" starts it again. Nothing is released without you.

GitHub hands over each file in a ZIP file, so both artifact configurations have one around them. The slugs have to be `program` and `installer`:

```xml
<artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
  <zip-file>
    <pe-file path="reshell.exe" product-name="Reshell">
      <authenticode-sign/>
    </pe-file>
  </zip-file>
</artifact-configuration>
```

```xml
<artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
  <zip-file>
    <pe-file path="reshell-*-setup.exe" product-name="Reshell">
      <authenticode-sign/>
    </pe-file>
  </zip-file>
</artifact-configuration>
```

These two are written from the documentation of SignPath and were not tried, because there is no account yet.

## What is left to do after their yes

- The publisher inside `reshell.exe`. The icon, product name and version are there.
- The page [Code signing policy](CODE-SIGNING-POLICY.md): let it say that releases are signed, with their thanks as a fact and not as a plan. Also the lines about the warning in [INSTALL.md](INSTALL.md), the README, and the README of the
  package in `tools/make-release.py`.

The skins, the scripts and `restore-taskbar.cmd` are text and stay unsigned. So does the uninstaller, see [the decisions](DECISIONS.md#installing-updating-removing).
