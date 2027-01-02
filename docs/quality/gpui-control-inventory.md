# GPUI 控件清单

从仓库根目录运行 `node apps/gpui/scripts/control-inventory.mjs --write` 更新本页，使用 `--check` 检查漂移，`--self-test` 自测。无参数输出逐项位置，`--json` 输出相对 apps/gpui/src 的文件、行号、分类和符号。

运行 `node apps/gpui/scripts/control-inventory.mjs --audit` 查看分级和逐项原因。正常项含公共封装、主题定义及普通布局间距。基础构造器、显式字号、圆角和其他颜色列入人工复核。只有业务层直接给背景、文字、边框或前景属性传入 RGB/HSL 系列颜色字面量才判违规。重复造控件需要结合行为判断。

运行 `node apps/gpui/scripts/control-inventory.mjs --check-new` 对比工作区和 HEAD，也可以在命令末尾指定基准提交。按文件、属性、颜色表达式和次数比较，忽略行号和空白变化。移到其他文件算新增。仅新增违规导致检查失败，更新清单不会重置基准。

统计 Rust 源码中的静态调用点。公共调用统计业务代码对已登记封装的使用，直接构造统计基础控件构造器。ui.rs、ui/components/ 和公共文件输入、选择、分段、开关及确认控件实现单列为公共层内部。样式命中包含部分显式颜色、字号、间距和圆角字面量，需结合控件用途判断。

扫描器跳过常见测试、注释与字符串，按词法识别常见导入别名。没有类型推断和宏展开，同名符号、间接封装、条件编译与动态生成的控件需要人工核实。次数不代表屏幕控件数量或合规率。

## 按等级统计

- 违规 0 处
- 复核 1186 处
- 正常 1950 处

## 按模块统计

| 模块        | 公共调用 | 直接构造 | 公共层内部 | 样式命中 |
| ----------- | -------: | -------: | ---------: | -------: |
| approval    |        4 |        0 |          0 |       28 |
| chrome      |        2 |        6 |          0 |       42 |
| close       |        2 |        0 |          0 |        0 |
| commands    |       20 |        1 |          0 |       95 |
| editor      |       40 |        3 |          0 |      302 |
| file_editor |        9 |        4 |          0 |       51 |
| form_window |        4 |        0 |          0 |       10 |
| interaction |        5 |        0 |          0 |       48 |
| library     |       44 |        0 |          0 |      231 |
| lock_screen |        3 |        0 |          0 |       16 |
| main        |        0 |        0 |          0 |        2 |
| manager     |       30 |        6 |          0 |      219 |
| overview    |        0 |        0 |          0 |       30 |
| prompts     |        3 |        0 |          0 |       16 |
| session     |      165 |       14 |          0 |      992 |
| settings    |       82 |        0 |          0 |      430 |
| status      |        1 |        0 |          0 |        6 |
| tabs        |        3 |        0 |          0 |        0 |
| topology    |       26 |        0 |          0 |       65 |
| tray        |        0 |        1 |          0 |        0 |
| ui          |        4 |        0 |         18 |       39 |
| updates     |        1 |        0 |          0 |        6 |
| visual      |        0 |        0 |          0 |        7 |
| 总计        |      448 |       35 |         18 |     2635 |

## 按符号统计

| 符号                     | 公共调用 | 直接构造 | 公共层内部 | 样式命中 |
| ------------------------ | -------: | -------: | ---------: | -------: |
| `Button::new`            |        0 |        7 |          3 |        0 |
| `Checkbox::new`          |        0 |        0 |          1 |        0 |
| `Dialog::new`            |        0 |        1 |          0 |        0 |
| `Editor::new`            |        0 |        1 |          0 |        0 |
| `FileField::filter`      |        1 |        0 |          0 |        0 |
| `FileField::path`        |        1 |        0 |          0 |        0 |
| `Input::new`             |        0 |        2 |          3 |        0 |
| `Menu::new`              |        0 |        6 |          0 |        0 |
| `Popover::new`           |        0 |       12 |          0 |        0 |
| `Radio::new`             |        0 |        0 |          2 |        0 |
| `Segments`               |       13 |        0 |          0 |        0 |
| `Select::new`            |        0 |        0 |          1 |        0 |
| `SelectionControl::new`  |       35 |        0 |          0 |        0 |
| `Slider::new`            |        0 |        1 |          0 |        0 |
| `Textarea::new`          |        0 |        0 |          2 |        0 |
| `Toggle`                 |        7 |        0 |          0 |        0 |
| `Tree::new`              |        0 |        5 |          0 |        0 |
| `action_button`          |      147 |        0 |          2 |        0 |
| `close_button`           |       17 |        0 |          2 |        0 |
| `compact_input`          |       10 |        0 |          0 |        0 |
| `confirm::action`        |       31 |        0 |          0 |        0 |
| `confirm::dialog_button` |        9 |        0 |          0 |        0 |
| `embedded_input`         |        8 |        0 |          0 |        0 |
| `embedded_textarea`      |        3 |        0 |          0 |        0 |
| `form_input`             |       29 |        0 |          1 |        0 |
| `form_textarea`          |        6 |        0 |          0 |        0 |
| `gap`                    |        0 |        0 |          0 |      658 |
| `icon_button`            |       53 |        0 |          1 |        0 |
| `menu_item`              |        4 |        0 |          0 |        0 |
| `p`                      |        0 |        0 |          0 |       74 |
| `panel_button`           |       11 |        0 |          0 |        0 |
| `pb`                     |        0 |        0 |          0 |       63 |
| `pl`                     |        0 |        0 |          0 |       54 |
| `pr`                     |        0 |        0 |          0 |       49 |
| `pt`                     |        0 |        0 |          0 |       81 |
| `px`                     |        0 |        0 |          0 |      328 |
| `py`                     |        0 |        0 |          0 |      160 |
| `rgb`                    |        0 |        0 |          0 |       19 |
| `rgba`                   |        0 |        0 |          0 |       10 |
| `rounded`                |        0 |        0 |          0 |      251 |
| `select`                 |       56 |        0 |          0 |        0 |
| `select::form_field`     |        5 |        0 |          0 |        0 |
| `selection::radio_card`  |        2 |        0 |          0 |        0 |
| `text`                   |        0 |        0 |          0 |      884 |
| `text_size`              |        0 |        0 |          0 |        4 |
