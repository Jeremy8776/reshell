# Code signing policy

**Reshell is not signed yet.** We want to ask the [SignPath Foundation](https://signpath.org) for a free certificate for open source programs. This page says
what holds from the first signed release on. Until then, compare the SHA-256 of your download with the one in `SHA256SUMS` beside it. [How to do that](INSTALL.md#windows-protected-your-pc).

Once SignPath has said yes, this will hold too: free code signing provided by [SignPath.io](https://signpath.io), certificate by
[SignPath Foundation](https://signpath.org). Windows will then show "SignPath Foundation" as the publisher.

## Who does what

| Role | Who |
|---|---|
| Authors, who may change the source | [Jeremy8776](https://github.com/Jeremy8776) |
| Reviewers, who look at each change that comes from somebody else | [Jeremy8776](https://github.com/Jeremy8776) |
| Approvers, who say yes to signing a release | [Jeremy8776](https://github.com/Jeremy8776) |

## What gets signed

- Only `reshell.exe` and the installer, `reshell-VERSION-setup.exe`, built by GitHub's own machines from the source in this repository, by [release.yml](../.github/workflows/release.yml). A program built on somebody's own computer is never signed.
- Each release needs the yes of a person.
- The uninstaller that the installer makes on your computer, `unins000.exe`, has no signature.
- Skins, themes, scripts and `restore-taskbar.cmd` are text and pictures, and stay unsigned.

## Privacy

There is no telemetry. This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. These are all the ways in which it goes online:

| When | Where to | What goes along |
|---|---|---|
| You said yes to looking for new versions, or clicked "Check now" | GitHub, once a day or at the click | The same question from everybody. Not even your version |
| You allowed an address for a skin | That address only | What you filled in for the skin. Nothing that it sees on your computer |
| You allowed a skin to ping an address | That address only | A ping with nothing in it |
| You connected a calendar or an account | That service only | Its address, or the key that your sign-in gave |
| You allowed another computer for the file window | That computer only | What Windows needs to open a folder there |
| You switched on "Use the proxy of Windows" | The proxy that Windows is set to, or that your network names | All of the above that is on the internet goes through it. Your sign-in to Windows is never sent |

A helper is a program of your own that you allowed. Where that goes is up to it, and Reshell does not see it.

Each of them sees your internet address, as every website does. What they do with it is in their own policies, such as those of
[GitHub](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement) and [Google](https://policies.google.com/privacy).

## What Reshell changes in Windows

Reshell changes a setting of Windows only after you have asked for it with a switch, a click or a yes. Hiding the taskbar asks first, and is undone when Reshell ends. `reshell --remove`, or the uninstaller, takes all of it back: [how to remove Reshell](INSTALL.md#remove).

Something wrong with a signed file? [Tell us](https://github.com/Jeremy8776/reshell/issues).
