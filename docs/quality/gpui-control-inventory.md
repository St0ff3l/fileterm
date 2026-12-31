# GPUI 控件清单

从仓库根目录运行 `node apps/gpui/scripts/control-inventory.mjs --write` 更新本页，使用 `--check` 检查漂移，`--self-test` 自测。无参数输出逐项位置，`--json` 输出相对 apps/gpui/src 的文件、行号、分类和符号。

运行 `node apps/gpui/scripts/control-inventory.mjs --audit` 查看分级和逐项原因。正常项含公共封装、主题定义及普通布局间距。基础构造器、显式字号、圆角和其他颜色列入人工复核。只有业务层直接给背景、文字、边框或前景属性传入 RGB/HSL 系列颜色字面量才判违规。重复造控件需要结合行为判断。

运行 `node apps/gpui/scripts/control-inventory.mjs --check-new` 对比工作区和 HEAD，也可以在命令末尾指定基准提交。按文件、属性、颜色表达式和次数比较，忽略行号和空白变化。移到其他文件算新增。仅新增违规导致检查失败，更新清单不会重置基准。

统计 Rust 源码中的静态调用点。公共调用统计业务代码对已登记封装的使用，直接构造统计基础控件构造器。ui.rs、ui/components/ 和公共文件输入、选择、分段、开关及确认控件实现单列为公共层内部。样式命中包含部分显式颜色、字号、间距和圆角字面量，需结合控件用途判断。

扫描器跳过常见测试、注释与字符串，按词法识别常见导入别名。没有类型推断和宏展开，同名符号、间接封装、条件编译与动态生成的控件需要人工核实。次数不代表屏幕控件数量或合规率。

## 按等级统计

- 违规 0 处
- 复核 1036 处
- 正常 1705 处

## 按模块统计

| 模块        | 公共调用 | 直接构造 | 公共层内部 | 样式命中 |
| ----------- | -------: | -------: | ---------: | -------: |
| approval    |        4 |        0 |          0 |       12 |
| chrome      |        1 |        6 |          0 |       40 |
| close       |        2 |        0 |          0 |        0 |
| commands    |       16 |        3 |          0 |       88 |
| editor      |       29 |        6 |          0 |      168 |
| file_editor |        5 |        2 |          0 |       28 |
| form_window |        4 |        0 |          0 |       10 |
| interaction |        5 |        0 |          0 |       41 |
| library     |       42 |        0 |          0 |      184 |
| lock_screen |        2 |        1 |          0 |       17 |
| main        |        0 |        0 |          0 |        2 |
| manager     |       28 |        7 |          0 |      195 |
| overview    |        0 |        0 |          0 |       33 |
| prompts     |        2 |        1 |          0 |       17 |
| session     |      149 |       20 |          0 |      942 |
| settings    |       77 |        3 |          0 |      385 |
| status      |        1 |        0 |          0 |        6 |
| tabs        |        3 |        0 |          0 |        0 |
| topology    |       25 |        0 |          0 |       63 |
| tray        |        0 |        1 |          0 |        0 |
| ui          |        2 |        1 |         15 |       38 |
| updates     |        1 |        0 |          0 |        6 |
| visual      |        0 |        0 |          0 |        2 |
| 总计        |      398 |       51 |         15 |     2277 |

## 按符号统计

| 符号                     | 公共调用 | 直接构造 | 公共层内部 | 样式命中 |
| ------------------------ | -------: | -------: | ---------: | -------: |
| `Button::new`            |        0 |       14 |          3 |        0 |
| `Checkbox::new`          |        0 |        0 |          1 |        0 |
| `Dialog::new`            |        0 |        1 |          0 |        0 |
| `Editor::new`            |        0 |        1 |          0 |        0 |
| `FileField::filter`      |        1 |        0 |          0 |        0 |
| `FileField::path`        |        2 |        0 |          0 |        0 |
| `Input::new`             |        0 |        7 |          2 |        0 |
| `Menu::new`              |        0 |        6 |          0 |        0 |
| `Popover::new`           |        0 |       10 |          0 |        0 |
| `Radio::new`             |        0 |        2 |          1 |        0 |
| `Segments`               |       11 |        0 |          0 |        0 |
| `Select::new`            |        0 |        0 |          1 |        0 |
| `SelectionControl::new`  |       35 |        0 |          0 |        0 |
| `Slider::new`            |        0 |        1 |          0 |        0 |
| `Textarea::new`          |        0 |        4 |          1 |        0 |
| `Toggle`                 |        6 |        0 |          0 |        0 |
| `Tree::new`              |        0 |        5 |          0 |        0 |
| `action_button`          |      137 |        0 |          2 |        0 |
| `close_button`           |       14 |        0 |          2 |        0 |
| `confirm::action`        |       33 |        0 |          0 |        0 |
| `confirm::dialog_button` |        8 |        0 |          0 |        0 |
| `form_input`             |       29 |        0 |          1 |        0 |
| `gap`                    |        0 |        0 |          0 |      574 |
| `icon_button`            |       51 |        0 |          1 |        0 |
| `menu_item`              |        4 |        0 |          0 |        0 |
| `p`                      |        0 |        0 |          0 |       74 |
| `panel_button`           |       11 |        0 |          0 |        0 |
| `pb`                     |        0 |        0 |          0 |       55 |
| `pl`                     |        0 |        0 |          0 |       49 |
| `pr`                     |        0 |        0 |          0 |       40 |
| `pt`                     |        0 |        0 |          0 |       70 |
| `px`                     |        0 |        0 |          0 |      287 |
| `py`                     |        0 |        0 |          0 |      126 |
| `rgb`                    |        0 |        0 |          0 |       19 |
| `rgba`                   |        0 |        0 |          0 |        4 |
| `rounded`                |        0 |        0 |          0 |      226 |
| `select`                 |       51 |        0 |          0 |        0 |
| `select::form_field`     |        5 |        0 |          0 |        0 |
| `text`                   |        0 |        0 |          0 |      753 |
