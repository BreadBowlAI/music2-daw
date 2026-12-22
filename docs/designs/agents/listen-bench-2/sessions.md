# listen-bench-2: the three listening sessions

**In short**

- Three fresh Codex sessions with GPT-6.3 Astra, one for each pack: audio, measures, combined.
  Each gets one folder and one prompt, and nothing else.
- The prompts below are exact, and fixed on 2026-12-22, before anyone judged. **Paste them as
  they are.**
- The audio and combined packs use the same prompt. It holds the code that plays a WAV to the
  model. The measures pack has no sound, so its prompt leaves that part out.
- When all three `answers.json` are back, the builder freezes them, and only then scores.

[The protocol](README.md) says why. This page is step 3 of its "Run it", in detail.

## Before the first session

1. **The same for all three:** the same Mac, the same Codex build, the same model and the same
   reasoning effort. Write them down.
2. **Memories off,** in Codex's Settings, Personalization ("Enable Codex memories"). They are off
   unless someone turned them on. An old chat about music2 could tell a listener what the changes are.
3. **Web search off:** the line `web_search = "disabled"` at the top of `~/.codex/config.toml`.
   This repository is public, and it describes every change. Take the line out afterwards.
4. **No standing instructions about music2** in `~/.codex/AGENTS.md`. Move them aside if there are any.

## Each session

Do one pack at a time, in any order, so no session can see another's files.

1. **Unpack the one pack** in a new, empty folder outside any repository, and check its hash with
   the command in [the protocol's step 2](README.md#run-it). [The record](record.md) has the hash
   it must match.
2. **Open that pack's folder in Codex** (the one that holds `QUESTION.txt`) and start a new chat.
3. **Paste its prompt.** Say nothing else: no greeting, no background, no hint about how the last
   session went. If it asks something, answer only "Follow QUESTION.txt."
4. **When it says it is done,** copy `answers.json` out, to a folder named after the pack. Don't
   edit it, don't discuss it with the listener, and don't tell another session about it.
5. **Remove the pack's folder** before the next session.

### The prompt for the audio pack, and for the combined pack

````text
Read QUESTION.txt in this folder and do what it says. Write your answers to answers.json, a copy of answers-template.json.

Use only this folder. Don't search the web, read past chats or memories, open other folders, or start other agents.

Take the pairs in order, 01 to 24. Finish one pair and save its answer before you play the next.

How to hear a pair: a shell command can't play sound to you, but your JavaScript tool's audio() can. Run this code there, from this folder. Change only the first line for each pair.

```js
const pair = "01"
for (const side of ["A", "B"]) {
  const file = pair + "/" + side + ".wav"
  const size = await tools.exec_command({cmd: "wc -c < " + file})
  const bytes = Number(size.output)
  if (size.exit_code !== 0 || !(bytes > 0)) throw Error(file + " is missing")
  let data = ""
  for (let i = 0; i * 393216 < bytes; i++) {
    const part = await tools.exec_command({
      cmd: "dd if=" + file + " bs=393216 count=1 skip=" + i + " 2>/dev/null | /usr/bin/base64",
      max_output_tokens: 250000
    })
    if (part.exit_code !== 0) throw Error(file + " could not be read")
    data += part.output.replace(/\s/g, "")
  }
  if (data.length !== 4 * Math.ceil(bytes / 3)) throw Error(file + " arrived cut short")
  text(file)
  audio("data:audio/wav;base64," + data)
}
```

Handing a file to audio() this way is listening, so it is allowed. Don't print the bytes or examine them in any other way.

If pair 01 doesn't reach you as sound, stop. Answer nothing, and tell me what happened.
If a later pair doesn't, try it once more. If it still doesn't, set its delivered to false, leave the rest of its answer empty, and go on. Never guess at a sound you didn't hear.

When all 24 are done, say "done" and nothing about the answers.
````

### The prompt for the measures pack

````text
Read QUESTION.txt in this folder and do what it says. Write your answers to answers.json, a copy of answers-template.json.

Use only this folder. Don't search the web, read past chats or memories, open other folders, or start other agents.

Take the pairs in order, 01 to 24. Finish one pair and save its answer before you open the next.

When all 24 are done, say "done" and nothing about the answers.
````

## If something goes wrong

| What happened | What to do |
|---|---|
| Pair 01 didn't arrive as sound, and nothing was answered | Fix how it is delivered, then start again in a new session. Nothing was judged, so nothing is spoiled. |
| The code's tools have other names in this Codex build | Stop, and change the code here first, for both packs that use it, in a commit. Then start again. |
| The session stopped part way | Say "Go on." in the same chat. Say nothing else. |
| The same chat can't go on | Keep its `answers.json` as it is. Its unanswered pairs count as blank. Don't start a second listener on the pack. |
| A session saw another pack, this repository, or an answer | That pack is spoiled. Say so in the record. A new try needs a new build with a new seed. |

## What this can't promise

- The rules inside a prompt are asked for, not enforced: a Codex session can read other folders on
  its Mac. Each session's `tools` and `notes` say what it used. Read its commands afterwards.
- That each WAV really reaches the model as sound. The code checks that every byte was handed
  over. Only the listener can say that it heard them.

## Afterwards

The builder, with all three `answers.json` in hand and before opening the key: freeze, commit the
hashes, then score ([the protocol's steps 4 and 5](README.md#run-it)). The builder never judges.
