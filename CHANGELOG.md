# Changelog

Notable changes to Followgrid. Versions follow [Semantic Versioning](https://semver.org/).

## [0.1.0]

First release, for Macs with Apple silicon and macOS 14.2 or later.

### Recording

- Records your microphone and the call's sound as two separate tracks. No bot joins the call.
- Starts and stops from the menu bar or with ⌥⌘R, and can record a single app instead of the whole system.
- Removes the echo of the speakers when you are not wearing headphones.

### After the call

- Transcribes on your Mac with a model you download once (about 670 MB), or with a cloud provider and your own key.
- Writes a summary with decisions, next steps and open questions. Each entry links to the moment it comes from.
- Shows who spoke when, and plays the audio from any line.
- Exports to PDF, Word or Markdown.
- Searches titles, notes and transcripts offline, and by meaning once the search model is installed.

### Privacy

- Meetings stay in a folder on your Mac. Nothing is sent until you choose a cloud provider.
- Local Strict blocks cloud providers. Model downloads still work.
- API keys are kept in the macOS keychain.
- Audio can be kept, deleted after a number of days, or deleted once the text is ready.

### Known limits

- The app is not notarized by Apple. See the install guide before the first launch.
- After an update, macOS may ask again for the microphone, the system audio and the keychain.
- Summaries need a cloud provider, or a model server that you run on your Mac such as Ollama.
- Audio is stored uncompressed, about 345 MB per hour.
- The `followgrid` command line and its MCP server are not in the app: build them from source.
