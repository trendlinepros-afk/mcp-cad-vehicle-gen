# Free public version: where it stands

Checked on 27 December 2026, after round 3 and the owner's answers. **Done** means built and tested here (on Linux, with the app's window in a browser and a stand-in backend). **Not tried on Windows** means exactly that. These changes reach players only with the next release.

## Decide first

1. **The repository and its releases are public, and stay so for now** (owner's decision). Making it private later also stops the update check and the download link, which use its public releases (see Updates).
2. **The e-mail address in the first commit is removed.** History was rewritten on 27 December 2026, so every commit has a new number. The old release tags still lead to the old first commit until the owner moves them (the build session may not change tags). GitHub can keep showing the old commit to someone who knows its number until its support clears it. To stop it happening again: GitHub, Settings, Emails, "Keep my email addresses private".
3. **Try the installer on a clean Windows 10 and a clean Windows 11.** Nobody has. The list is at the end.

## No costs or keys of ours

| Line of the brief | State | Notes |
| --- | --- | --- |
| Works fully with the player's own Claude or ChatGPT | Done, not tried with the real apps | Creating, building, checking, painting and exporting need no key. The chat box without a key keeps the message for the connected AI to answer. |
| No feature needs a key or account of the owner's | Done | The only key the app can use is one the player types in. |
| Paid research is off without the player's own key | Done | |
| Say what it costs before it runs | Done | Research and chat say beside the button that they spend the player's money and where they stop, and ask once before the first run. |
| Spending limit for the chat | Done | $3.00 per message to begin with, changed under the chat box. It is checked before every request, so the last request can go somewhat over. Research works the same way. Amounts are estimates from list prices. |
| A good machine without research | Done; judged in round 3 | Four new AI sessions built a dozer, a wheel loader, an articulated hauler and a wash plant from the app's texts alone, without research or photos. The last three passed the pack check. Strict reviewers still tell the finished machines from real ones (scores in the round 3 hand-back). |
| Search source, history and installer for keys, tokens, e-mail and private paths | Done | Source and all commits up to round 3: no keys or tokens. E-mail: only no-reply addresses, since the first commit was corrected. Paths: six lines in old commits name a temporary folder of the build session, with no person's name. Installer v0.1.32: no keys or tokens; the programs contain only the build machine's paths and an OpenSSL author's address. |
| The update check carries no token | Done | It asks GitHub's public address without signing in. |
| Updates need a public place | Done: the repository stays public for now | If it goes private, downloads need a public home, for example a second repository that holds only releases. |

## Connecting

| Line of the brief | State | Notes |
| --- | --- | --- |
| Claude: one click | Done, not tried in Claude on Windows | "Add to Claude Desktop" makes an `.mcpb` extension from the installed files and opens it; Claude asks to install it. The release workflow also packs one with the official tool (2.1.2), which accepted the manifest. Claude doesn't update such extensions by itself, so the guide says to click the button again after an update. |
| ChatGPT: check what it accepts | Done, from search results | OpenAI's sites are blocked from the build session, so their pages were read through a search engine's extracts, not directly. Someone should read [the MCP page](https://learn.chatgpt.com/docs/extend/mcp) before release. See the next section. |
| No tunnel by default | Done | None was built. |
| Local server: this PC only, secret, origin check | Not needed | The server opens no port at all. The AI app starts it and talks to it directly, so a web page has nothing to reach. This changes if a web address is ever added. |
| Tools touch only the projects folder | Done, one exception | `add_photo` copies a picture from any place the AI names (pictures only, checked). That is how a player says "use the photo on my desktop". |
| No tool runs commands | Done | |
| Web pictures only from public https addresses | Done | For the AI's tools and for paid research, at every redirect. Tested with home-network addresses. |
| One-page guide per AI | Done | In Settings: "Guide: Claude", "Guide: ChatGPT" (`app/src/guides`). |
| With pictures | **Open** | Real screenshots need Claude and ChatGPT on a Windows PC. None were made up. |
| Help at the first start | Done | Until the first machine exists, the main page shows three steps: connect your AI, test it, copy a first request. Also in Settings, First steps. A machine an AI makes appears in the list within seconds. |
| "Test connection" in plain words | Done | It starts the connector and asks for its tools, tests the projects folder, and reads the settings of Claude Desktop and ChatGPT for typing mistakes, a wrong path, an old copy or a switched-off entry. It can't see an extension added with the button, and says so. |

### ChatGPT: the options

What OpenAI's pages say: the **ChatGPT desktop app** can start a program on the PC as an MCP server (Settings, MCP servers, Add server, STDIO). It shares that setting with Codex, which OpenAI says is in every plan including Free. The **website and phone app** can't reach a PC; they need a server with a public https address or OpenAI's tunnel.

| Option | Cost | Risk | State |
| --- | --- | --- | --- |
| **A. ChatGPT desktop app (recommended)** | Nothing extra; the player's plan sets the usage | Lowest: nothing leaves the PC except what the AI is shown | Guide and test built |
| B. OpenAI's Secure MCP Tunnel | No price found; needs an OpenAI Platform account, a tunnel and an API key for each player | Medium: a program must keep running and a key must be kept; too hard for most players | Not built |
| C. A relay run by the owner | A server every month, plus sign-in, support and abuse handling | High: strangers' work passes through the owner's server, and a fault lets others into players' projects | Not built; not advised |
| D. A tunnel on the player's PC (ngrok, Cloudflare) | Free to a few dollars a month | High: puts the player's PC on a public address; needs a secret and an origin check first | Not built; not advised |

B, C and D would add only the website and the phone. Full MCP with changes, not only reading, may also need a Business or Enterprise plan there; the pages found disagree.

ChatGPT stops waiting for a step after 60 seconds, and painting a large machine takes longer. So a slow step now answers within 20 seconds with a job number, and the AI asks for its result (`get_job`). The guide still shows ChatGPT's setting for a longer wait. Not tried with ChatGPT itself.

## Rights

| Line of the brief | State | Notes |
| --- | --- | --- |
| Licence of the app itself | Done | Free for non-commercial use only (`LICENSE.txt`): shown by the installer and in Settings, About this beta. Written in plain words, not checked by a lawyer. |
| Exported machines show where they were made | Done | A hidden mark: `docs/WATERMARK.md`, read by `tools/check-watermark.mjs`. |
| Every library and its licence in the app | Done | Settings, About this beta, Licences. The installer also gets the full licence texts, collected at build time; 12 packages come without a text and are named in the file. |
| Open CASCADE's conditions | Done, in the installer since v0.1.34 | LGPL 2.1 with its exception: used as separate DLLs that can be replaced, with both texts in the installer and in the app and the source named. The texts are in this repository, so a cached OCCT build doesn't matter. This is not legal advice. |
| Reference photos never go into an export | Done | Exports are made from the model and the app's own baked maps. A test puts a photo in a project and looks for it in the exported model. |
| No-branding check on export: packs | Done | |
| No-branding check on the plain model export | Done | Refuses part and material names with a maker's name or the project's make or model. If the project's name has one, the file is called `machine.glb`. |
| ... and pictures | Partly | Pictures come only from the app's own patterns, or CC0 scans if a project turns them on. The ready-made signs have no words. Letters somebody shapes into the model by hand can't be read by a program here; since round 3 every review asks the AI to look for them and remove them. |

## A normal player's PC

| Line of the brief | State | Notes |
| --- | --- | --- |
| Test on clean Windows 10 and 11, and uninstall | **Needs owner** | See the list below. |
| Starts without developer tools | Fixed, proven by the v0.1.34 build | In v0.1.32 the connector (`vehicle-studio-mcp.exe`) needed `VCRUNTIME140.dll`, which a clean PC may not have, so Claude could not have started it. It is now built in, and the workflow checks. The app itself never needed it; the CAD engine has its own copy. |
| Signed installer | Won't be done (owner's decision) | Players see Windows' warning; see below. |
| Lowest memory and graphics card | Estimate only | 64-bit Windows 10 or 11, about 8 GB of memory, a graphics card with DirectX 12. Measured here: painting the default excavator took 600 MB and one minute on 4 shared cores. No other figure is measured. |
| PC without a good graphics card | Done, with a limit | A message says why and what to do; the rest of the app works. The crash in the older drawing method (WebGL 2) has a fix since v0.1.34 that nobody has tried in a browser without WebGPU, so such a PC may still get the message. |
| A blank window | Done | A crash of the interface shows a page with "Reopen" and the problem report. |
| No usage data without asking | Done | None is sent. The app asks GitHub for a newer version when it starts, which shows GitHub the PC's address like any download. Settings says so. |
| Says it's beta | Done | Beside the name, and in Settings. |
| "Report a problem" | Done, not tried on Windows | Saves a text file on the desktop and shows all of it. Key, photos, models, user name, folders, project files, e-mail and web pages are taken out (tested). It sends nothing; players post it in the Discord, which a button beside it opens. |
| Clean uninstall | Done, not tried on Windows | The uninstaller removes the program and downloaded textures. With "Delete the application data" ticked it also removes the settings and the saved API key. Projects in Documents always stay. An extension added to Claude is removed in Claude, and Settings says so. |
| Never deletes a project by itself | Done | The app has no delete button. An AI's delete needs the project's name and moves the folder to `_deleted`. |

## Signing: two different things

### The installer (Windows' "unknown publisher" warning)

**The owner decided not to buy a certificate.** Players will see "Windows protected your PC" and must click **More info**, then **Run anyway**: say so on the download page. If that changes, there are two ways:

- **Azure Artifact Signing**, about $10 a month. Needs a paid Azure subscription and an identity check. Microsoft lists individuals in the USA and Canada, and organisations with three years of tax history; some reports say new individuals are on hold.
- **An OV certificate** from a certificate company, about $150 to $500 a year, with the key on a hardware token or in their cloud.

Neither removes the warning at once: Microsoft says it fades after some weeks and hundreds of clean installs. Afterwards: add the signing login as GitHub Actions secrets and a sign command to the workflow.

### Updates

Today the app looks up the newest release on GitHub, downloads its installer over https from this repository only, and starts it. It doesn't check a signature. Whoever got into the GitHub account could therefore send any program to every player.

Tauri's own updater can check one, but its public key in `tauri.conf.json` is empty, so it isn't used. The owner has to:

1. Make the key pair on their own PC: `npx @tauri-apps/cli signer generate -w vehicle-studio.key`.
2. Add the GitHub secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and the variable `TAURI_UPDATER_PUBKEY`.
3. Keep the private key and password safe and out of the repository. If they are lost, installed copies can never accept another update.

The workflow then signs releases, and copies built from then on accept only an update signed with that key: the app switches to Tauri's checked updater by itself when the public key is built in (done, but it can't be tried without a key). Copies installed before that still take one unsigned update, which brings them over. Do this before many people have the app. Turn on two-factor sign-in for the GitHub account now.

## To try on Windows

On a clean Windows 10 and a clean Windows 11, without developer tools:

1. Download and run the installer. Note every warning.
2. Create a machine. Does the 3D view work?
3. Settings, Test connection: the first two lines should be ticks.
4. Add to Claude Desktop, then ask Claude for a small machine. Take the screenshots for the guide here.
5. The same with the ChatGPT desktop app.
6. Export, save a problem report, and read it.
7. Update from the version before.
8. Uninstall once without and once with "Delete the application data". The projects in Documents should stay both times; with it ticked, the API key should be gone from the Windows credential store (Credential Manager, Windows Credentials).

## The owner's decisions (27 December 2026)

1. The repository stays public for now.
2. The e-mail address is removed from the history.
3. No signing certificate for the installer.
4. Problem reports go to the Discord.
5. ChatGPT: only through its desktop app.
6. The app is called Vehicle Studio, is free, and may not be used for commercial purposes.
7. Exported machines carry a mark, so the website can tell where they were made.

Still open:

1. Making and keeping the update key (three steps above). It costs nothing.
2. The day it is announced.
