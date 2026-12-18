# Mem Reduct（Rust 重写）测试计划与测试用例

版本：v0.1.5　｜　日期：2026-12-18　｜　工具链：stable-x86_64-pc-windows-gnu

## 1. 测试目标

1. 证明已实现的功能在正常与异常输入下行为正确（功能测试）。
2. 证明界面在各种状态组合下不崩溃、不卡死（稳定性测试）。
3. 为 v0.1.5 发布提供可复核的准入依据。

## 2. 范围

### 2.1 覆盖范围

| 模块 | 内容 |
| --- | --- |
| `crates/core` | 配置读写、设置类型与取值范围、本地化、热键编码、命令行、内存快照与清理区域、更新检查 |
| `crates/gui` | 应用状态与后台任务、托盘菜单模型、键盘与热键捕获、清理与更新流程、各页面渲染与点击 |
| 发布产物 | `memreduct.exe` 的提权清单、`memreduct-cli.exe` 的命令行入口 |

### 2.2 不在范围内

- 真实窗口的像素级外观：本次没有可用的桌面操作工具，无法启动界面截图。
- 真实的内存清理、注册表写入、计划任务与开机启动项：测试进程不申请管理员权限，相关路径只验证逻辑。
- 托盘图标的实际绘制与气泡提示。
- 第三方加速代理的可用性：联网冒烟测试默认跳过。

## 3. 测试环境

- 操作系统：Windows 11 10.0.26300 x64
- 工具链：`stable-x86_64-pc-windows-gnu`，MinGW-w64（WinLibs）
- 界面框架：gpui 0.3.0（关闭默认特性，自带应用清单）
- 测试进程清单：`crates/gui/app.test.manifest`（`asInvoker`），由环境变量 `MEMREDUCT_TEST_MANIFEST=1` 选择

## 4. 测试策略

分四层，越往下越接近真实使用：

1. **核心库单元测试**：纯函数与数据结构，覆盖取值范围、编码、往返一致性。
2. **应用逻辑测试**：用 `AppView::new_for_test` 构造不触碰系统的视图（`dry_run = true`），直接驱动状态机。
3. **无头渲染与点击测试**：用 gpui 的 `TestAppContext` 真实布局、绘制并派发鼠标事件，覆盖页面 × 主题 × 语言 × 缩放 × 窗口尺寸。
4. **发布产物冒烟**：检查可执行文件的提权清单与命令行入口。

所有会改动系统或启动外部进程的动作，在 `dry_run` 下都是空操作；测试配置写入临时目录，不触碰用户的 `%APPDATA%`。

## 5. 测试用例

### 5.1 核心库（52 项通过，1 项联网测试默认跳过）

| 编号 | 用例 | 预期 | 自动化 |
| --- | --- | --- | --- |
| C-01 | 只读取 `[memreduct]` 节 | 其它节的键被忽略，注释与 BOM 不影响解析 | `config::tests::only_the_memreduct_section_is_read` |
| C-02 | 保存后重新读取 | 字符串、整数、浮点原样返回 | `config::tests::values_survive_a_save_and_a_load` |
| C-03 | 布尔值的常见写法 | `1/true/yes` 为真，其余为假，缺键用默认值 | `config::tests::booleans_accept_the_usual_spellings` |
| C-04 | 配置文件不存在 | 读取为空，全部回退默认值 | `config::tests::a_missing_file_reads_as_empty` |
| C-05 | 中英文键一致 | 两张表键集合相同 | `i18n::tests::both_languages_carry_the_same_keys` |
| C-06 | 译文非空 | 没有任何空字符串 | `i18n::tests::no_translation_is_empty` |
| C-07 | 未知键 | 回退为键名本身 | `i18n::tests::an_unknown_key_falls_back_to_itself` |
| C-08 | `%s` 占位符 | 被替换且不残留 | `i18n::tests::the_placeholder_is_replaced` |
| C-09 | 每个清理区域都有名称 | 区域键与文案都存在 | `i18n::tests::every_region_has_a_name` |
| C-10 | 内置语言可选 | 列表含英文与简体中文，未知语言回退英文 | `i18n::tests::the_built_in_languages_are_offered` |
| C-11 | 默认设置 | 与文档一致（掩码、阈值、动作、通道、线路、代理） | `settings::tests::a_fresh_installation_gets_the_documented_defaults` |
| C-12 | 空配置 | 等同默认设置 | `settings::tests::an_empty_file_reads_as_the_defaults` |
| C-13 | 全字段往返 | 全部设置项保存后读取完全一致 | `settings::tests::every_setting_survives_a_save_and_a_load` |
| C-14 | 越界取值 | 阈值、缩放、字体、托盘动作全部夹到合法范围 | `settings::tests::values_outside_their_range_are_clamped` |
| C-15 | 损坏的缩放值 | `NaN`、非数字、过小值都得到可用结果 | `settings::tests::a_broken_scale_falls_back_to_a_usable_value` |
| C-16 | 清理掩码 | 只保留已知区域位 | `settings::tests::the_cleaning_mask_never_leaves_the_known_regions` |
| C-17 | 颜色换算 | COLORREF 与 RGB 互转一致，四个内置颜色可往返 | `settings::tests::colours_round_trip_through_colorref` |
| C-18 | 更新通道与线路 | `from_u8`/`as_u8` 互逆，未知值回退默认 | `settings::tests::the_update_channel_and_route_round_trip` |
| C-19 | 默认热键 | 等于 Ctrl+F1，显示为 `Ctrl+F1` | `settings::tests::the_default_hotkey_is_ctrl_f1`、`hotkey::tests::the_default_hotkey_is_ctrl_f1` |
| C-20 | 旧版错误默认热键 | 配置里残留的 `0x023B` 读作未设置 | `settings::tests::the_old_default_hotkey_is_replaced_on_load` |
| C-21 | 热键编码 | 修饰键与虚拟键互转一致，始终带 `MOD_NOREPEAT` | `hotkey::tests::encoding_and_decoding_agree` |
| C-22 | 虚拟键只取低字节 | 越界值被截断 | `hotkey::tests::only_the_low_byte_of_the_key_is_kept` |
| C-23 | 热键文案 | `Ctrl+Alt+Shift+A`、`Num*`、`VK 0x2F` 等写法正确 | `hotkey::tests::the_label_reads_like_a_shortcut` |
| C-24 | 功能键编号 | F1–F24 连续 | `hotkey::tests::the_function_keys_are_numbered_from_f1` |
| C-25 | 旧版开关 | `-clean` → `clean`，`-clean:full` → `clean --full` | `cli::tests::the_legacy_switches_become_the_clean_subcommand` |
| C-26 | 是否走命令行 | 只有六个文档化开关为真，程序名不算 | `cli::tests::only_the_documented_switches_ask_for_the_command_line` |
| C-27 | `-clean:full` 语义 | 解析后 `full = true` | `cli::tests::the_legacy_full_switch_asks_for_every_region` |
| C-28 | `-clean` 语义 | 保留配置掩码 | `cli::tests::the_legacy_plain_switch_keeps_the_configured_mask` |
| C-29 | 子命令解析 | `clean --mask`、`status`、`regions`、`config-path`、`tweaks` 均可用 | `cli::tests::the_subcommands_parse` |
| C-30 | 错误命令行 | 缺少子命令、未知子命令、非法掩码都被拒绝 | `cli::tests::a_wrong_command_line_is_rejected` |
| C-31 | 帮助与版本 | 走标准输出，不算错误 | `cli::tests::help_and_version_are_not_errors` |
| C-32 | 内存快照 | 物理内存、页面文件、系统工作集可读且自洽 | `native::tests::the_memory_snapshot_is_plausible` |
| C-33 | 系统版本 | 主版本不小于 6，构建号非零 | `native::tests::the_windows_version_is_reported` |
| C-34 | 区域表 | 八个区域各占一位、互不重复、恰好覆盖全掩码 | `native::tests::every_region_is_listed_once_inside_the_full_mask` |
| C-35 | 默认掩码 | 不包含可能卡顿的备用列表与已修改页列表 | `native::tests::the_default_mask_stays_away_from_the_freezing_regions` |
| C-36 | 清理来源 | 四种来源的日志标签互不相同 | `native::tests::the_cleaning_sources_are_told_apart` |
| C-37 | 空掩码清理 | 不执行任何区域 | `native::tests::an_empty_mask_cleans_nothing` |
| C-38 | 无权限清理 | 每个区域都报告缺少权限，释放为 0 | `native::tests::without_privileges_every_region_reports_the_missing_privilege` |
| C-39 | 失败汇总 | `failures()` 只返回失败步骤 | `native::tests::failures_are_listed_on_their_own` |
| C-40 | 状态码文案 | 已知状态码有可读文案，未知码回退十六进制 | `native::tests::status_codes_read_as_text` |
| C-41 | 版本比较 | 去掉 `v` 前缀后按段比较 | `update::tests::newer_versions_compare_higher`、`update::tests::versions_lose_their_prefix` |
| C-42 | 线路与下载入口 | 自动线路先试 GitHub 再试代理，下载入口跟随实际成功的线路 | `update::tests::auto_tries_github_then_the_proxies`、`update::tests::the_download_url_follows_the_route` |
| C-43 | 通道筛选 | 稳定版取最新正式版，测试版取最新非草稿 | `update::tests::the_stable_channel_reads_the_latest_release`、`update::tests::the_beta_channel_takes_the_newest_release_without_drafts` |
| C-44 | 安装包选择 | 从资产里挑出安装器 | `update::tests::the_installer_is_picked_from_the_assets` |
| C-45 | 代理地址拼接 | 缺少斜杠也能正确拼接 | `update::tests::a_proxy_without_a_slash_still_joins` |
| C-46 | 联网冒烟（默认跳过） | 线路与通道组合都能拿到仓库发布信息 | `update::tests::the_automatic_route_reaches_the_repository`（`#[ignore]`） |

### 5.2 应用逻辑（`crates/gui/src/app.rs`，38 项）

| 编号 | 用例 | 预期 | 自动化 |
| --- | --- | --- | --- |
| A-01 | 启动状态 | 停在概览页，无对话框，曲线有首个采样 | `a_new_view_starts_on_the_overview_without_a_dialog` |
| A-02 | 阈值菜单取值 | 含十的倍数与当前值附近，排序去重，不超过 13 项 | `the_threshold_menu_lists_multiples_of_ten_around_the_value` |
| A-03 | 极端阈值 | 0、1、5000、99 都得到可用菜单 | `an_out_of_range_threshold_still_yields_a_usable_menu` |
| A-04 | 可捕获的键 | 功能键、命名键、字母数字可捕获，其余拒绝 | `only_known_keys_can_be_captured` |
| A-05 | 自动清理掩码 | 未允许时跳过备用列表与已修改页列表，手动清理不跳过 | `automatic_cleaning_skips_the_freezing_regions_unless_allowed` |
| A-06 | F1 / F2 | 打开关于框 / 跳到常规页 | `f1_opens_the_about_box_and_f2_the_general_page` |
| A-07 | 带修饰键 | 不触发任何快捷动作 | `a_modified_key_and_an_unknown_key_are_not_shortcuts` |
| A-08 | 热键捕获 | Ctrl+Alt+F5 写入设置并结束捕获 | `capturing_a_hotkey_stores_the_combination` |
| A-09 | Esc 与不支持的键 | Esc 退出捕获且不改热键，不支持的键继续等待 | `escape_leaves_the_capture_and_an_unsupported_key_keeps_it_open` |
| A-10 | 托盘菜单结构 | 三个子菜单，区域项与阈值项数量正确 | `the_tray_menu_offers_every_region_and_both_thresholds` |
| A-11 | 非管理员 | 所有区域项灰显 | `regions_the_system_cannot_clean_are_greyed_out` |
| A-12 | 区域开关 | 同一命令点两次来回切换 | `the_tray_menu_toggles_a_region` |
| A-13 | 阈值与间隔 | 「禁用」关闭对应开关，选项写入对应数值 | `the_tray_menu_sets_the_thresholds` |
| A-14 | 未知命令 | 设置、页面、对话框都不变 | `an_unknown_tray_command_changes_nothing` |
| A-15 | 显示、设置、关于 | 页面与可见性按预期变化 | `the_tray_menu_opens_the_settings_and_the_about_box` |
| A-16 | 托盘清理 | 弹出确认框，不直接开始 | `cleaning_from_the_tray_asks_first` |
| A-17 | 干跑保护 | 网站与退出命令不产生外部动作 | `the_tray_commands_that_leave_the_process_do_nothing_in_a_dry_run` |
| A-18 | 双击去抖 | 第二次点击被忽略 | `a_double_click_only_acts_once` |
| A-19 | 托盘鼠标动作 | 单击与中键按设置执行显示、清理或任务管理器 | `the_tray_click_actions_follow_the_settings` |
| A-20 | 手动清理确认 | 弹出确认框并逐行列出已选区域 | `a_manual_clean_asks_and_lists_the_selected_regions` |
| A-21 | 确认清理 | 记录「不再询问」，干跑下不启动清理线程 | `accepting_the_confirmation_starts_nothing_in_a_dry_run` |
| A-22 | 自动清理 | 不弹确认 | `an_automatic_clean_never_asks` |
| A-23 | 已有对话框 | 清理请求不覆盖已打开的对话框 | `an_open_dialog_is_not_replaced_by_a_clean_request` |
| A-24 | 全局热键 | 直接清理，不弹确认（见第 8 节） | `the_global_hotkey_cleans_without_asking` |
| A-25 | 清理完成 | 关闭清理状态，结果行包含释放量，记录时间戳 | `a_finished_clean_reports_the_freed_memory` |
| A-26 | 异步回收 | 下一次轮询取回结果并更新界面 | `a_finished_job_is_picked_up_by_the_next_tick` |
| A-27 | 有新版本 | 弹出下载对话框，链接指向该版本 | `a_newer_release_opens_the_download_dialog` |
| A-28 | 已是最新 | 提示没有可用更新 | `the_same_version_reports_that_there_is_nothing_new` |
| A-29 | 检查失败 | 提示连接失败 | `a_failed_check_reports_the_error` |
| A-30 | 干跑更新检查 | 不发起网络请求 | `a_dry_run_never_asks_the_update_server` |
| A-31 | 保存配置 | 写入临时配置文件，成功时不弹错误 | `saving_writes_the_configuration_file` |
| A-32 | 切换语言 | 文案随之变化，未知语言回退英文 | `switching_the_language_changes_the_text` |
| A-33 | 重置设置 | 全部恢复默认，页面不变 | `resetting_restores_every_default` |
| A-34 | 干跑保护汇总 | 开机启动、跳过 UAC、更新、打开链接、打开目录、退出都不产生副作用 | `a_dry_run_never_touches_the_system` |
| A-35 | 关闭与退出 | 关闭只隐藏窗口，退出在干跑下被忽略 | `closing_the_window_hides_it_and_exiting_is_ignored_in_a_dry_run` |
| A-36 | 区域名称 | 可能卡顿的区域带 `*`，注册表缓存与合并列表带系统版本注记 | `the_freezing_regions_are_marked` |
| A-37 | 区域可用性 | 非管理员全禁用；旧系统禁用注册表缓存与合并列表 | `regions_the_system_cannot_clean_are_disabled` |
| A-38 | 长时间运行 | 连续两倍采样周期后曲线仍限制在 120 点 | `ticking_keeps_the_history_bounded` |

### 5.3 渲染与交互（`crates/gui/src/pages.rs`，6 项）

| 编号 | 用例 | 预期 | 自动化 |
| --- | --- | --- | --- |
| P-01 | 长提示文字 | 提示换行，控件仍留在卡片内可点 | `a_long_hint_wraps_instead_of_pushing_the_control_out` |
| P-02 | 展开的下拉列表 | 列表压在下方行之上，点击命中序列连续不交错 | `an_open_list_is_above_the_row_below_it` |
| P-03 | 渲染矩阵 | 6 页 × 2 主题 × 2 语言 × 4 缩放 = 96 种组合全部渲染成功 | `every_page_renders_in_both_themes_and_both_languages` |
| P-04 | 六种对话框 | 确认清理、确认重置、卡顿警告、消息、更新、关于全部可渲染、可点击、可关闭 | `every_dialog_renders_and_closes` |
| P-05 | 全页点击扫描 | 每页 2376 次点击不崩溃，且确有控件被点到 | `clicking_all_over_a_page_never_panics_and_changes_something` |
| P-06 | 窗口尺寸 | 最小 680×480 与 1280×800 下每页都能渲染并点中控件 | `every_page_survives_the_smallest_and_a_large_window` |

P-05 的实测命中数（每页 2376 次点击中改变了状态的次数）：概览 6、常规 477、内存 56、外观 271、托盘 114、高级 155。概览页几乎只有底部「清理内存」按钮可点，内存页大部分控件在非管理员下被禁用，符合预期。

P-06 在模拟提权下运行（`elevated = true`），这样最小窗口里也有可点的控件；它们对系统的副作用仍由 `dry_run` 拦截。实测命中数：680×480 下每页 108 次点击中 2–42 次生效，1280×800 下每页 380 次点击中 2–140 次生效。

### 5.4 发布产物冒烟

| 编号 | 检查 | 方法 | 结果 |
| --- | --- | --- | --- |
| S-01 | `memreduct.exe` 要求管理员权限 | 以 `CreateProcess` 启动 `--version` | 返回 740（需要提升），说明 `requireAdministrator` 清单生效 |
| S-02 | 重复清单告警 | 链接器提示 `.rsrc merge failure: multiple non-default manifests` | 来自 `embed-manifest` 自带的第二份清单，不影响 S-01 |
| S-03 | 工作区可编译 | `cargo check --workspace` | 通过 |
| S-04 | 发布构建 | `cargo build --release` | 通过 |

## 6. 稳定性测试

| 项目 | 做法 | 结论 |
| --- | --- | --- |
| 不崩溃 | 96 项渲染组合、6 种对话框与约 1.5 万次模拟点击中没有任何 panic | 通过 |
| 不卡死 | 扫描中每次点击后重绘并复位状态，未出现挂起 | 通过 |
| 状态不泄漏 | 每页扫描后重置设置、对话框、下拉与颜色面板 | 通过 |
| 长时间运行 | 连续 240 次心跳后历史曲线长度仍受控 | 通过 |
| 资源不越界 | 阈值菜单始终不超过 13 项，掩码始终在已知位内 | 通过 |
| 异常输入 | 越界、损坏、非数字、空值输入全部回退到合法值 | 通过 |

## 7. 本轮发现的问题与处理

| 编号 | 问题 | 影响 | 处理 |
| --- | --- | --- | --- |
| D-01 | 默认热键常量写成 `0x023B`，实际是 Ctrl+分号，与注释和抓键界面都矛盾 | 默认热键无法用界面录出，标签显示为 `Ctrl+VK 0x3B` | 改为 `0x0270`（Ctrl+F1），并把配置里残留的旧值读作未设置 |
| D-02 | `-clean:full` 被翻译成 `clean`，丢掉了「全部区域」 | 命令行全量清理实际按配置掩码执行 | 改为翻译成 `clean --full` |
| D-03 | 高级页的注册表优化项在测试中会真实写注册表 | 自动化测试可能改动系统 | 加入 `dry_run` 保护 |
| D-04 | 可执行文件内嵌两份清单 | 担心提权清单失效 | 实测确认 `requireAdministrator` 生效（见 S-01），仅保留告警说明 |

## 8. 已知限制与未验证项

1. **没有做真实界面验证。** 本次无法启动图形界面，窗口外观、托盘图标、气泡提示、真实热键注册都没有端到端确认，需要安装后人工过一遍。
2. **提权路径只验证逻辑。** 测试进程不是管理员，真实内存清理、注册表写入、计划任务、开机启动项都没有被真正执行过。
3. **自动清理的触发条件没有被直接测试。** `check_autoreduct` 在非管理员下直接返回，只覆盖了掩码逻辑（A-05）；时间与阈值触发需要管理员环境。
4. **全局热键不弹确认。** 「清理内存前确认」只对手动清理生效，热键会直接清理（A-24 已固定该行为）。这与设置名称的字面含义不完全一致，是否改为弹确认需要产品决定；若改，窗口隐藏时确认框无处显示，需要一并设计。
5. **联网冒烟测试默认跳过**，加速代理的可用性没有在本轮复测。

## 9. 如何执行

```powershell
$mingw = 'C:\Users\Berton.Zheng\AppData\Local\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.MSVCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin'
$env:PATH = "$mingw;$env:USERPROFILE\.cargo\bin;$env:PATH"
$repo = 'D:\Users\Berton.Zheng\Documents\MiniMax\memreductRust'

# 核心库
cargo test --manifest-path "$repo\Cargo.toml" -p memreduct-core

# 联网冒烟（可选）
cargo test --manifest-path "$repo\Cargo.toml" -p memreduct-core -- --ignored --nocapture

# 界面：必须使用测试清单，并分两步执行
$env:MEMREDUCT_TEST_MANIFEST = '1'
cargo test --manifest-path "$repo\Cargo.toml" -p memreduct --no-run
& "$repo\target\debug\build\memreduct\<hash>\out\memreduct-<hash>.exe" --test-threads=1
```

说明：

- 界面测试必须带 `MEMREDUCT_TEST_MANIFEST=1`，否则测试程序会带着管理员清单启动而无法运行。
- 建议 `--test-threads=1`：界面缩放是线程本地状态，单线程下结果最稳定。
- 直接 `cargo test -p memreduct` 偶发被杀毒软件拦截（拒绝访问），改为先 `--no-run` 再直接运行测试程序。

## 10. 发布准入标准

1. 核心库与界面测试全部通过，跳过项仅有联网冒烟测试。
2. `cargo check --workspace` 与 `cargo build --release` 均无错误。
3. S-01 提权清单检查通过。
4. 第 7 节的问题全部已处理或已明确记录。
