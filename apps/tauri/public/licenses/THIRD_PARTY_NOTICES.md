# Third-party notices

FileTerm is open-sourced under the MIT License in the repository root
(`LICENSE`). That MIT License applies to FileTerm's own source code only.
The bundled fonts and icons below remain under their own licenses.

## Native dependencies

### keepawake

- Version: 0.6.1
- Copyright: (c) 2022 Segev Finer
- License: MIT
- Source: <https://github.com/segevfiner/keepawake-rs>
- Purpose: inhibit idle system sleep while file transfers are running.
- Packaged license: `licenses/keepawake/LICENSE.txt`

### SQLite and rusqlite

FileTerm stores local transfer history with [SQLite 3.55.0](https://sqlite.org/)
and [rusqlite 0.44.0](https://github.com/rusqlite/rusqlite). SQLite is in the public domain.
The MIT notices for rusqlite, libsqlite3-sys, fallible-iterator and
fallible-streaming-iterator are bundled in `licenses/sqlite/LICENSE.txt`.

## Bundled fonts

### HarmonyOS Sans and HarmonyOS Sans SC

FileTerm uses HarmonyOS Sans Fonts by default on Windows, Linux and the web.
Copyright 2021 Huawei Device Co., Ltd.

The variable fonts in `apps/tauri/src/renderer/assets/fonts/text/harmonyos-sans/`
come from [Huawei Developers](https://developer.huawei.com/consumer/en/doc/design-guides/font-0000001828772001/)
and ship unchanged with FileTerm. The HarmonyOS Sans Fonts License Agreement
in `licenses/harmonyos-sans/LICENSE.txt` prohibits modifying the fonts and
redistributing or selling them separately.

### Outfit

- Files: `apps/tauri/src/renderer/assets/fonts/text/outfit/*`
- Copyright: 2021 The Outfit Project Authors
- License: SIL Open Font License 1.1
- Source: <https://github.com/Outfitio/Outfit-Fonts>
- Packaged license: `licenses/outfit/OFL.txt`

### JetBrains Mono

- Files: `apps/tauri/src/renderer/assets/fonts/text/jetbrains-mono/*`
- Copyright: 2020 The JetBrains Mono Project Authors
- License: SIL Open Font License 1.1
- Source: <https://github.com/JetBrains/JetBrainsMono>
- Packaged license: `licenses/jetbrains-mono/OFL.txt`

### Cascadia Code

- Files: `apps/tauri/src/renderer/assets/fonts/text/cascadia-code/*`
- Copyright: 2019 - Present, Microsoft Corporation, with Reserved Font Name Cascadia Code
- License: SIL Open Font License 1.1
- Source: <https://github.com/microsoft/cascadia-code/releases/tag/v2407.24>
- Packaged license: `licenses/cascadia-code/OFL.txt`
- Changes: the regular and italic variable TTFs are copied from the official release archive without modification.

### Geist

- Files: `apps/tauri/src/renderer/assets/fonts/text/geist/*`
- Copyright: 2024 The Geist Project Authors
- License: SIL Open Font License 1.1
- Source: <https://github.com/vercel/geist-font>
- Packaged license: `licenses/geist/OFL.txt`

### Hanken Grotesk

- Files: `apps/tauri/src/renderer/assets/fonts/text/hanken-grotesk/*`
- Copyright: 2021 The Hanken Grotesk Project Authors
- License: SIL Open Font License 1.1
- Source: <https://github.com/marcologous/hanken-grotesk>
- Packaged license: `licenses/hanken-grotesk/OFL.txt`

### Inter

- Files: `apps/tauri/src/renderer/assets/fonts/text/inter/*`
- Copyright: 2016 The Inter Project Authors
- License: SIL Open Font License 1.1
- Source: <https://github.com/rsms/inter>
- Packaged license: `licenses/inter/OFL.txt`

### Noto Sans SC

- Files: `apps/tauri/src/renderer/assets/fonts/text/noto-sans-sc/*`
- Copyright: 2014-2021 Adobe, with Reserved Font Name "Source"
- License: SIL Open Font License 1.1
- Source: <https://github.com/google/fonts/tree/main/ofl/notosanssc>
- Packaged license: `licenses/noto-sans-sc/OFL.txt`

## Bundled UI icon artwork and editor icon fonts

### OpenAI Apps SDK UI

- FileTerm's monochrome file and folder symbols use SVG paths from [OpenAI Apps SDK UI](https://github.com/openai/apps-sdk-ui/tree/0f00143c7a639906f1621fe58e1b6be7b5bea46d/src/components/Icon/svg).
- Copyright 2025 OpenAI. The MIT license is bundled in `licenses/openai-apps-sdk-ui/LICENSE.txt`.
- FileTerm extracted the paths, view boxes and fill rules into `apps/tauri/src/renderer/assets/file-icons/openai.ts`. The application supplies the size, foreground color and file associations.

### JetBrains New UI File Icon Theme Extended

- The optional color theme uses original SVGs and file associations from [version 1.6.0 of the VS Code theme](https://github.com/St0ff3l/vscode-jetbrains-file-icon-theme/tree/ff5474ba7c3ff3e679134ca55b65f16ade459bd4/themes) by [fogio-org](https://github.com/fogio-org/vscode-jetbrains-file-icon-theme). Copyright (c) 2025 fogio-org. The MIT license is bundled in `licenses/jetbrains-file-icon-theme/LICENSE.txt`.
- The included JetBrains SVGs marked Apache 2.0 retain their individual JetBrains s.r.o. and contributors copyright notices. The Apache License 2.0 text is bundled in `licenses/material-symbols/LICENSE.txt`.
- FileTerm stores a subset of the original SVGs under `apps/tauri/src/renderer/assets/file-icons/jetbrains/` and normalizes the light and dark file associations to lowercase keys in `jetbrains.json`. The application supplies fallback icons. The extension code and font files are excluded.

### Material Symbols Outlined

- Files: `apps/tauri/src/renderer/assets/icons/*/material-*.svg`
- Copyright: Google LLC
- License: Apache License 2.0
- Source: <https://github.com/google/material-design-icons>
- Changes: FileTerm extracted the used glyph outlines from the previously bundled static 400-weight font into individual SVG files, preserving the original outlines and font baseline. The SVG files replace the application's icon font dependency.
- Additional artwork: `apps/tauri/src/renderer/assets/icons/actions/material-fit_screen.svg` adapts the outlined `fit_screen` SVG from [`@material-design-icons/svg` 0.10.5](https://github.com/marella/material-design-icons) under Apache License 2.0. FileTerm removed the center rectangle and redrew the corners with rounded strokes.
- Packaged license: `licenses/material-symbols/LICENSE.txt`

### Codicons (via Monaco Editor)

- Files: `node_modules/monaco-editor/esm/vs/base/browser/ui/codicons/codicon/codicon.ttf`, emitted as `assets/codicon-*.ttf`
- Attribution: Microsoft and contributors, Visual Studio Code Codicons
- Icon artwork license: Creative Commons Attribution 4.0 International (CC BY 4.0)
- Source: <https://github.com/microsoft/vscode-codicons>
- License: <https://creativecommons.org/licenses/by/4.0/>
- Packaged license: `licenses/codicons/LICENSE.txt`
- Changes: FileTerm distributes the font from the installed Monaco Editor package without modifying its bytes; Vite changes only the output filename.
- Monaco Editor code is MIT-licensed. Its license and third-party notices are included at `licenses/monaco-editor/LICENSE` and `licenses/monaco-editor/ThirdPartyNotices.txt`.

### Monaco Editor dependencies

- DOMPurify, copyright Cure53 and other contributors, is distributed under the Apache License 2.0. FileTerm uses the npm release in place of Monaco's embedded copy. See `licenses/dompurify/LICENSE.txt`.
- @vscode/diff, copyright Microsoft Corporation, is distributed under the MIT License. See `licenses/vscode-diff/LICENSE.txt`.

Material Symbols artwork retains its Apache 2.0 license; FileTerm's MIT license
does not replace it. The OFL font files also
retain their original copyright and license, including Noto Sans SC's Reserved
Font Name notice. A build asset hash check verifies that packaging does not
modify these checked-in fonts.

System fallback fonts such as SF Pro Text, PingFang SC, Microsoft YaHei,
Segoe UI, SF Mono, Menlo, and Consolas are not bundled by FileTerm and remain
subject to their platform owners' terms.

The same notice is copied to the packaged application's
`licenses/THIRD_PARTY_NOTICES.md` file.

## Vendored russh compatibility fork

- Files: `vendor/russh/*`
- Upstream: [https://github.com/warp-tech/russh](https://github.com/warp-tech/russh)
- License: Apache License 2.0
- Modification: adds an explicit opt-in client GEX constructor that permits
  the 1024-bit minimum needed by older Comware SSH peers, and selects the
  `1024/1024/8192` request only for matching Comware banners when FileTerm's
  legacy SSH compatibility is enabled; secure/default client validation and
  behavior remain unchanged.
