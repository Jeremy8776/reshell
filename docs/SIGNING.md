# Signing Reshell with SignPath

A short guide for Jeremy. Nothing here has been done yet: no account, no repository, no release.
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
| A public repository, with everything needed to build it | Missing. There is no repository on GitHub |
| An open source licence approved by the OSI, for all parts, and no second commercial licence | Missing. You have to choose one |
| Already released, in the form that will be signed | Missing. An unsigned release comes first |
| A page that says what the program does | Missing. A README |
| A page called "Code signing policy" | Missing. See below |
| Sign-in with a second factor, on GitHub and SignPath | You |
| Built by GitHub's own machines, from the source in the repository | Missing. See below |
| Product name and version written in the program file, the same in every build | Done, in `crates/reshell/build.rs` |
| Warns before it changes the system, and can be removed | Hiding the taskbar asks first and is undone at the end. An installer, if there is one, needs a way to uninstall |
| Says what data it sends | It sends none. The policy has to say so |

The code from others is no obstacle: Smooth's three crates and all libraries we use have a licence such as MIT or Apache-2.0.

**You decide the licence.** I suggest "MIT OR Apache-2.0", as most of the Rust world does. Anybody may then use the code, also in
products they sell. GPL-3.0 is the choice if those who change it have to publish their changes. A licence that was given for
a version cannot be taken back for it.

## What to do, in this order

1. Choose the licence. Tell Claude, who adds the licence files and the README.
2. Read through the repository for anything private, also in its history. Then make it public on GitHub.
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
- A workflow on GitHub that builds the release, uploads it, has it signed and attaches it to the release. The part for
  SignPath looks like this, where the words in capitals come from your SignPath page:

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
  says that Reshell sends no data, and thanks SignPath in the words that their conditions give.

The skins, the scripts and `restore-taskbar.cmd` are text and stay unsigned.
