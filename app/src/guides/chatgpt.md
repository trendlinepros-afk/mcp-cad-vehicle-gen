# Connect ChatGPT

Vehicle Studio is the workshop. ChatGPT is the designer. Once they are connected you talk to ChatGPT in its own window, and the machine grows here while you watch. You need no key: it uses your own ChatGPT account.

## What you need

- **The ChatGPT desktop app for Windows.** The ChatGPT website and the phone app can't do this: they can't reach a program on your PC.
- **A ChatGPT account**, signed in. The part of ChatGPT that builds things is called **Codex**. OpenAI says it comes with every plan, with a small allowance on the free one. When that runs out nothing is lost: carry on later.

## Connect them

1. In the ChatGPT app, open **Settings**, then **MCP servers**. (MCP is only the name of the plug between an AI and a program.)
2. Click **Add server**.
3. Fill in:
   Name: **vehicle-studio**.
   Type: **STDIO**.
   Command: the line below. Copy it whole.
4. Click **Save**, then **Restart**.

```
{{CONNECTOR}}
```

## Try it

1. In the ChatGPT app, choose **Codex** and start a new task on this PC (not in the cloud: the cloud can't reach your PC).
2. Type **/mcp**. Vehicle Studio is in the list.
3. Type: **List my Vehicle Studio projects.** If it asks for permission, allow it.

Then ask for something real: **Build a 20 tonne excavator in Vehicle Studio. Start with create_project and next_step.** Keep Vehicle Studio open beside ChatGPT, and click the new machine in its list to watch.

## Give it time for textures

ChatGPT gives up on a step after one minute, and painting a big machine takes longer. To give it 15 minutes, open the file **config.toml** in the folder **.codex** in your user folder with Notepad, and make the Vehicle Studio part look like this. Save it and restart ChatGPT.

```
{{CHATGPT_CONFIG}}
```

Or click **Bake textures** in Vehicle Studio yourself.

## If it doesn't work

- Click **Test connection** in Vehicle Studio's Settings: it says what is wrong and what to do.
- Quit ChatGPT completely, also from the icons beside the clock, and open it again.
- A work or school account can have this switched off. Ask whoever runs it, or use your own account.

*Written on 26 December 2026 from search results of OpenAI's help pages, and not tried in the real app yet. A button may have another name.*
