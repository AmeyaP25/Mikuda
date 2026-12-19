# Dependencies: one place for everything Mikuda can download

Phase 13. Asked for by the user on 2026-12-19. Windows and Mac are described here together, so both stay the same.

Mikuda itself stays small. Everything big is downloaded later, inside Mikuda, with one click, and only what this person needs. The place is **Settings > Dependencies**.

## 1. What is in the tab

| Part | What it shows |
|---|---|
| Local AI engine | llama.cpp: size, Download, percent, Stop, Ready, Remove |
| Local models | Our short list: size, memory needed, whether it suits this computer, Download, Use, Remove |
| Your own model | The path of a `.gguf` file, or of a folder with one model in it |
| Voice | The voice files and speech models of [voice.md](voice.md), the same rows as in Settings > Voice |
| Cloud AI | A button to Settings > Brain, where every brain is chosen and connected: [brains.md](brains.md) section 2b |

**Only a local model needs llama.cpp.** Cloud brains work without it. Download on a model brings the engine too when it is missing, so it is one click.

## 2. Windows and Mac

| | Windows | Mac |
|---|---|---|
| Engine | llama.cpp v1.2.0, build `b13368`, Vulkan, 31 MB | The same build, Metal, 18 MB |
| Runs on | 64-bit Intel and AMD PCs. Graphics cards of NVIDIA, AMD and Intel through Vulkan; without one, the processor | Apple chips (M1 and newer), macOS 13.3 or newer |
| Not offered on | Windows on ARM | Intel Macs: its makers have no ready file |
| Engine folder | `%LOCALAPPDATA%\Mikuda\llama.cpp` | `~/Library/Application Support/Mikuda/llama.cpp` |
| Models folder | `%LOCALAPPDATA%\Mikuda\models\<model>` | `~/Library/Application Support/Mikuda/models/<model>` |
| Unpacked with | Windows' own `tar.exe` | macOS's own `tar` |
| Also needs | Microsoft's Visual C++ runtime, which most PCs have | Nothing |
| Saving API keys | Windows Credential Manager | The Keychain. After an update macOS may ask once more to allow it |
| Codex sign-in | Works | Shows the right command for the Mac's Terminal |

Linux: the tab says that the engine is not offered yet. A `llama-server` on the search path works on all three.

Vulkan, not CUDA, on Windows: one file of 31 MB works on every card. CUDA is faster on some NVIDIA cards, but is over 600 MB and only for them. To measure later.

## 3. The models

All three see pictures and use tools, are made by Qwen, and are Apache 2.0. Each is two files: the model (Q4_K_M) and what lets it see (`mmproj`, Q8_0).

| Name | Model | Download | Memory |
|---|---|---|---|
| Small | Qwen3-VL 2B Instruct | 1.6 GB | 8 GB |
| Medium | Qwen3-VL 4B Instruct | 3.0 GB | 16 GB |
| Large | Qwen3-VL 8B Instruct | 5.8 GB | 16 GB, better with a graphics card of 8 GB or more |

The memory figures are our estimate. Measured only on an M1 Mac with 8 GB, Small: 17 s to load, 3.4 GB used, words in under 2 s, the first picture in 11 s. With less memory the row says it may be slow; the user may still take it.

## 4. Rules

- Nothing downloads before a click. The size is shown before it.
- Every file has a fixed address, size and SHA-256 in the program. A file with another size or SHA-256 is thrown away.
- There must be room for the download and 1 GB more, or it does not start, and says how much is missing.
- What lets a model see is fetched first, so a half-finished model is never offered as one that cannot see.
- One local download at a time.
- A download never changes the brain. The user presses Use.
- Remove deletes only the files Mikuda downloaded, by their names, after a second click. Not while that model, or for the engine any local model, is the chosen brain.
- Your own model is never copied, changed or deleted.
- The engine listens only on this computer, at a random port, and ends with Mikuda: [brains.md](brains.md) section 4.

## 5. How to test

- With the pretend desktop: what is missing, one click for both, a broken and a stopped download, too little room, removing, refusing to remove what is in use, systems with no engine.
- The real archives of Windows and Mac hold every file named in the program.
- Live tests 160 to 165.
