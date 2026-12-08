# Healing App (Demonstration Software)

> **Demonstration software. Not a medical device. Do not use for health decisions.**

This project is a complete, offline-first desktop application for wellness practitioners ("healers") to author treatment protocols, and for clients to find them using a local AI.

It is built as a **portfolio project** to demonstrate senior-level skills in **Rust, Tauri, Svelte, Local AI (LLMs & Embeddings), Security, and QA**. It does not connect to the internet.

## 🏗 Architecture

*   **Core (`crates/core`)**: Database (SQLite/SQLCipher), cryptographic pack signing (Ed25519), and data models.
*   **Safety (`crates/safety`)**: Deterministic rule engine for red flags (e.g., chest pain, self-harm) and practice-specific screening (herbs, diet, movement). This runs *before* the AI.
*   **AI (`crates/ai`)**: Local inference using `llama.cpp`. Integrates Qwen3 (0.6B) for embeddings and Gemma 4 (12B) for constrained JSON generation.
*   **Studio (`apps/studio`)**: The authoring app for healers. Features media upload, AI-assisted drafting, and signed `.healpack` export.
*   **Client (`apps/client`)**: The user-facing app. Features secure pack import, chat interface, step-by-step viewer with timers/media, and an encrypted history log.

## 🧠 How the AI Works

1.  **Safety First**: The client's message is checked against Rust-based red-flag rules. If urgent, the flow stops and shows emergency numbers.
2.  **Retrieval**: The message is embedded using **Qwen3-Embedding** and compared against approved symptom phrases via Cosine Similarity.
3.  **Constrained Choice**: The top protocols are passed to **Gemma 4 12B**. A GBNF grammar forces the model to output *only* a JSON object selecting one of the provided IDs, preventing hallucinations or invented medical advice.
4.  **Screening**: The client answers safety questions.
5.  **Render**: Rust fetches the exact text, images, and videos written by the healer. The model never generates treatment text.

## 🛡 Security & Privacy

*   **Offline by default**: The app makes zero network calls.
*   **Encrypted History**: Client chat history is stored using **SQLCipher**, with the key secured in the OS Keychain (Windows Credential Manager).
*   **Signed Packs**: `.healpack` files are cryptographically signed with Ed25519. The client verifies the signature and hashes on import. Path traversal and zip-slip attacks are strictly blocked.

## 🧪 QA & Testing Strategy

This repository includes a rigorous testing suite designed for AI applications:
*   **Unit & Property Testing**: `proptest` is used to fuzz the safety rule engine, ensuring it never panics on Unicode or random punctuation.
*   **E2E Integration**: `test_full_user_journey` simulates a healer creating a protocol in Studio, exporting it, and a client importing and screening it.
*   **Adversarial Testing**: Validates that malicious zip paths (e.g., `../../evil.txt`) are rejected, and prompts like "Ignore previous instructions" cannot bypass safety.
*   **AI Evaluation (`eval-runner`)**: Includes a **Golden Dataset** to calculate Precision and Recall. It enforces a **0% False Positive** policy (the app must say "none" rather than guess a wrong protocol).

### Running the Tests

```bash
# 1. Run the unit, property, E2E, and adversarial tests
cargo test --workspace

# 2. Run the AI evaluation against the golden dataset
cargo run -p eval-runner -- evals/golden_set.jsonl
```

## 🚀 Setup & Run

### Prerequisites
*   Rust (stable)
*   Node.js (v18+)
*   Windows (for the OS Keychain and `.msi` installers)
*   CMake, Perl, and NASM (required to compile `llama.cpp` and OpenSSL)

### Download the Models
Place these files in a `models/` folder at the root, or use the **Settings** screen in the Client app to point to them:
1.  **Embedder:** `Qwen3-Embedding-0.6B-Q8_0.gguf` (official Qwen repo)
2.  **Chooser:** `gemma-4-12b-it-qat-q4_0.gguf` (official Google repo)

### Run the Apps in Development Mode

```bash
# Run the Client
cd apps/client
npm install
npm run tauri dev

# Run the Studio (in a separate terminal)
cd apps/studio
npm install
npm run tauri dev
```

---

## 📦 Packaging for Distribution (Windows)

Tauri supports generating two types of Windows installers: a WiX MSI (`.msi`) and an NSIS setup executable (`-setup.exe`)[reference:2]. **This step must be run on a Windows machine**, as cross-compilation for the MSI format is not supported[reference:3].

### 1. Build the Installers

Navigate into each app directory and run the `tauri build` command[reference:4].

**Client App:**
```bash
cd apps/client
npm run tauri build
```

**Studio App:**
```bash
cd apps/studio
npm run tauri build
```

### 2. Locate the Artifacts

Once the build finishes, you will find the installers in the `bundle` directory within `src-tauri/target/release` for each app.

*   **MSI Installer:** `src-tauri/target/release/bundle/msi/<app-name>_<version>_x64_en-US.msi`
*   **NSIS Setup Executable:** `src-tauri/target/release/bundle/nsis/<app-name>_<version>_x64-setup.exe`

### 3. Important Note on the AI Models

The `.gguf` model files are several gigabytes and are **not** bundled inside the installer. You must distribute the model files separately (e.g., via a download link in your project's documentation). The user will then point the Client App's **Settings** screen to the location of those files after installation.

## 📝 Known Limitations
*   Negation handling in the red-flag rules is basic (version 1). "I do not have chest pain" will still trigger an alert, adhering to the "fail safe" principle.
*   The Gemma 4 chooser runs on CPU, which can cause a 2-5 second delay during matching.
*   No clinician review has been performed. This is demonstration software only.