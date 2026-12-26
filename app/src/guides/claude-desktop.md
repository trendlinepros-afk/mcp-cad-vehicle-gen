# Connect Claude

Vehicle Studio is the workshop. Claude is the designer. Once they are connected you talk to Claude in its own window, and the machine grows here while you watch. You need no key and pay nothing extra: it uses your own Claude account.

## What you need

- **The Claude app for Windows**, from claude.com/download. The website in your browser is not enough: it can't reach a program on your PC.
- **A Claude account**, signed in. Building a whole machine takes many steps, so a free account can reach its usage limit partway. Nothing is lost: carry on later.

## Connect them

1. In Vehicle Studio, open **Settings** and click **Add to Claude Desktop**.
2. Claude opens and shows Vehicle Studio. Click **Install**, then confirm.
3. That's all.

If Claude doesn't open by itself: in Claude, go to **Settings**, then **Desktop app**, then **Manage** next to **Extensions** (in some versions there is an **Extensions** row right in Settings). Drag the file onto that page. Vehicle Studio shows you where the file is after you click the button.

## Try it

1. Start a new chat in Claude.
2. Click **+** under the message box, then **Connectors**. Vehicle Studio is in the list and switched on.
3. Type: **List my Vehicle Studio projects.**
4. Claude asks if it may use Vehicle Studio. Allow it.

Then ask for something real: **Build a 20 tonne excavator in Vehicle Studio.** Keep Vehicle Studio open beside Claude, and click the new machine in its list to watch.

## What Claude can and can't do here

- It can make, change, check, picture and export machines in Vehicle Studio's projects folder, and add a picture you name.
- It can't run other programs or change other files through Vehicle Studio. A project it removes is moved aside, not destroyed.

## If it doesn't work

- Click **Test connection** in Settings: it says what is wrong and what to do.
- Quit Claude completely, also from the icons beside the clock, and open it again.
- No **Extensions** in Claude's settings? A work or school account can have them switched off. Ask whoever runs it, or use your own account.
- After you update Vehicle Studio, click **Add to Claude Desktop** again, so that Claude gets the new version too.

## Another way: the settings file

Only if the button doesn't work. In Claude, go to **Settings**, then **Developer**, then **Edit Config**. Put this in the file, save it, then quit Claude completely and open it again. If the file already has something in it, add only the vehicle-studio part inside its mcpServers.

```
{{CLAUDE_CONFIG}}
```

*Written from Claude's own help pages on 26 December 2026. Not tried in the real app yet: a button may have another name.*
