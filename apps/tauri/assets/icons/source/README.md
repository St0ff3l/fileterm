# FileTerm 图标源文件

## 液态玻璃

默认图标为白色液态玻璃（`glass-light`）。深色液态玻璃（`glass-dark`）是独立选项。二者共享 `FileTerm-liquid-glass.icon` 工程，分别导出 macOS 的 Default 和 Dark，使用 design generation 27、1024×1024、scale 1。将结果保存到 `apps/tauri/src-tauri/icons/app/shared/` 下的 `glass-light-1024.png` 和 `glass-dark-1024.png`。白色用于安装包、网页和插件。

原生工程的四个组包含九份主体 SVG和三份边缘蒙版。文件夹后盖和页签使用连续轮廓，提示符也保持完整，避免系统在内部接缝生成额外高光。白色款和深色款共用 `02-paper.svg`，沿前盖上沿裁剪，仅露出顶部。深色款使用炭黑底板。两款前后盖分别使用 `fill-specializations` 中的蓝色渐变，后盖两段上沿与弧线共用青蓝高光。透明度、材质、投影和深色填色由工程控制。

`svg-glass-light/` 和 `svg-glass-dark/` 各提供十二个可独立编辑的 SVG，使用同一 1024×1024 画布。按从后到前的顺序叠放底板、后盖、页签、纸张、前盖、终端面板、左中右三个标签、提示符上下两笔和光标。修改轮廓时同步原生工程的对应部件，合并页签和后盖、提示符上下两笔后再应用原生材质。叠加下表的三层后，白色和深色各有十五个可独立编辑的部件。最终材质以 Icon Composer 导出为准。

### 液态玻璃边缘

两款共用 `svg-glass-edges/` 中的透明蒙版。用 resvg 在透明背景上将修改后的 SVG 渲染为 4096×4096 同名 PNG，放入 `FileTerm-liquid-glass.icon/Assets/`，保持 25% 缩放和零偏移。白色与深色的填色、强度分别保存在各层的 `fill-specializations`。底板四周只使用系统原生效果。隐藏这三层即可还原文件夹与终端的原生高光。

| 蒙版           | 叠放位置                       |
| -------------- | ------------------------------ |
| `back-rim`     | 后盖两段上沿及连接弧线         |
| `cover-rim`    | 文件夹前盖之上，终端之下       |
| `terminal-rim` | 终端和三段标签之上，提示符之下 |

## 新版

新版使用白底蓝色文件夹。每款的可编辑图层位于 `svg-<变体>/`，Icon Composer 工程位于 `FileTerm-<变体>.icon/`。

| 变体              | 外观                         | 图层组（从后到前）          |
| ----------------- | ---------------------------- | --------------------------- |
| `folder-straight` | 矩形叠放，终端水平且两侧垂直 | tile、folder、terminal      |
| `folder-stack`    | 叠放，终端逆时针旋转 8°      | tile、folder、terminal      |
| `folder-parallel` | 平行四边形终端，标签栏水平   | tile、folder、terminal      |
| `folder-pocket`   | 终端嵌入文件夹               | tile、back、terminal、front |

### 独立部件

叠放和矩形叠放各有 23 层，平行有 19 层，内嵌有 13 层。层数包含阴影，白色渐变底板由工程单独控制。展开组后，可按下表的名称在 Icon Composer 或同名 SVG 中找到每个部件。

| 部件                             | 图层                                                                           | 适用款式             |
| -------------------------------- | ------------------------------------------------------------------------------ | -------------------- |
| 文件夹页签、后盖、前盖、前盖描边 | `folder-tab`、`folder-back`、`folder-front`、`folder-rim`                      | 全部                 |
| 纸张、前盖高光                   | `paper`、`folder-highlight`                                                    | 叠放、矩形叠放、平行 |
| 终端底板、描边、提示符、光标     | `terminal-surface`、`terminal-rim`、`chevron`、`cursor`                        | 全部                 |
| 左、中、右标签                   | `tab-left`、`tab-middle`、`tab-right`                                          | 叠放、矩形叠放、平行 |
| 标签高光和三条分隔线             | `tab-highlight`、`tab-divider-left`、`tab-divider-right`、`tab-divider-bottom` | 叠放、矩形叠放       |

内嵌款的后盖和前盖分属 `back` 和 `front`，中间是 `terminal`。单独查看后盖时，可隐藏前盖组和终端组。除内嵌外，其他三款可隐藏终端组、前盖、前盖高光和描边来查看纸张。

### 底板外沿

新版四款的 `tile` 组位于图案下方。`tile-highlight` 是沿圆角轮廓变化的白色高光，`tile-contour` 是其内侧的柔和灰色过渡。两层可以分别调整透明度。隐藏整个组即可恢复原白底，文件夹和终端不受影响。

### 独立阴影

在 Icon Composer 中展开图层组，选择名称以 `-shadow` 结尾的图层，可单独调整填色、透明度和显隐。隐藏整个 `terminal` 组会同时移除终端和它投下的阴影。只隐藏终端本体时，阴影仍然可见。

| 图层                      | 作用                                   | 叠放 / 矩形叠放 / 平行 | 内嵌 |
| ------------------------- | -------------------------------------- | ---------------------- | ---- |
| `folder-shadow`           | 文件夹在白色底板上的投影               | 20%                    | 20%  |
| `paper-shadow`            | 纸张在文件夹后盖上的投影               | 45%                    | —    |
| `terminal-contact-shadow` | 终端在蓝色封面上的投影，仅覆盖封面范围 | 58%                    | —    |
| `terminal-shadow`         | 终端下方的柔和投影                     | 26%                    | 40%  |
| `front-shadow`            | 前盖投在终端上的阴影                   | —                      | 60%  |

阴影 SVG 和 PNG 是黑色透明蒙版。颜色与强度由工程 `icon.json` 中对应图层的 `fill.solid` 和 `opacity` 控制。编辑模糊半径和裁剪范围时修改对应的 SVG。移动终端或前盖时，请连同投影一起调整，并检查接触阴影的裁剪范围。

### 导出

修改 SVG 后，使用 resvg 按 4096×4096 尺寸（4 倍采样）、透明背景渲染至工程 `Assets/` 内的同名 PNG，保留裁剪和模糊效果。在 Icon Composer 中将每层缩放设为 25%，位移设为零，由工程绘制白色渐变底板。使用 macOS、Default、design generation 27 导出满版母图。Dock 图标由满版母图等比缩放到 824px，再居中放入 1024px 透明画布。

## 旧版

- `FileTerm.icon/`、`FileTerm-material.icon/`、`FileTerm-clean.icon/` 分别对应 classic、material、clean 三种 Icon Composer 文稿包；在访达中打开即可。VS Code 会把 `.icon` 包显示成文件夹。
- `svg/`、`svg-material/`、`svg-clean/` 是对应变体可单独编辑的图层 SVG。

Windows/Linux 的 1024px 满版母图从各工程直接导出到 `apps/tauri/src-tauri/icons/app/shared/<variant>-1024.png`（深色液态玻璃使用 Dark，其余使用 Default，1024×1024、scale 1），然后运行 `apps/tauri/scripts/generate-platform-app-icons.py` 生成较小 PNG、ICO 和 tray 资源。不要从带留白的 macOS Dock PNG 放大生成母图；macOS `dock-*.png` 单独保留四边各 100px 的透明安全边距。

旧版图层使用 1024×1024 坐标，Composer 缩放为 100%、偏移为 0。旧版银圈内沿由 Apple ictool 渲染的系统蒙版轮廓等距内缩 40px 得到；外沿由系统裁切。终端符号保留原版形状与尺寸，并按可见轮廓整体居中。
