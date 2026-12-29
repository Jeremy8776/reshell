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
| Already released, in the form that will be signed | Prepared: version 0.1.0, unsigned. It counts once it is published |
| A page that says what the program does | Done: the README |
| A page called "Code signing policy" | Missing. See below |
| Sign-in with a second factor, on GitHub and SignPath | You |
| Built by GitHub's own machines, from the source in the repository | Done: `.github/workflows/release.yml` |
| Product name and version written in the program file, the same in every build | Done, in `crates/reshell/build.rs` |
| Warns before it changes the system, and can be removed | Hiding the taskbar asks first and is undone at the end. An installer, if there is one, needs a way to uninstall |
| Says what data it sends | It sends none about the person. After a yes it asks GitHub once a day for the newest version, and not without one. The policy has to say so |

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
9. For each release: press "Approve" at SignPath. Each one needs a person.

## What we would add to the build

- The publisher inside `reshell.exe`. The icon, product name and version are there.
- The step for SignPath in `.github/workflows/release.yml`, which builds, tests and packs the release already. It looks like this, where the words in capitals come from your SignPath page:

```yaml
- id: upload
  uses: actions/upload-artifact@v7
  with: { name: reshell, path: dist/ }
- uses: signpath/github-action-submit-signing-request@v3
  with:
    api-token: ${{ secrets.SIGNPATH_API_TOKEN }}
    organization-id: ORGANISATION
    project-slug: PROJECT
    signing-policy-slug: POLICY
    github-artifact-id: ${{ steps.upload.outputs.artifact-id }}
    output-artifact-directory: signed
```

- The page "Code signing policy", linked from the README and from each release. It names who may commit, review and approve,
  says what goes out (the question for the newest version, and what a skin was allowed to ask), and thanks SignPath in the words that their conditions give.

The skins, the scripts and `restore-taskbar.cmd` are text and stay unsigned.
