// Preference types, defaults, normalization, and profile resolution.
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SavedTheme {
    pub id: String,
    pub name: String,
    pub config: ThemeConfig,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variants: BTreeMap<String, ThemeConfig>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LocalTerminalShellPreferences {
    #[serde(default = "default_windows_local_terminal_shell")]
    pub win32: String,
    #[serde(default = "default_macos_local_terminal_shell")]
    pub darwin: String,
    #[serde(default = "default_linux_local_terminal_shell")]
    pub linux: String,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LocalTerminalShellPreferencesInput {
    pub win32: Option<String>,
    pub darwin: Option<String>,
    pub linux: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TerminalInteractionPreferencesInput {
    pub scrollback_lines: Option<u32>,
    pub unlimited_scrollback: Option<bool>,
    pub copy_on_select: Option<bool>,
    pub right_click_paste: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FileIconTheme {
    JetBrains,
    #[default]
    #[serde(other)]
    FileTerm,
}

fn default_version_control_file_icon_theme() -> FileIconTheme {
    FileIconTheme::JetBrains
}

fn deserialize_version_control_file_icon_theme<'de, D>(
    deserializer: D,
) -> Result<FileIconTheme, D::Error>
where
    D: serde::Deserializer<'de>,
{
    match Value::deserialize(deserializer)?.as_str() {
        Some("fileterm") => Ok(FileIconTheme::FileTerm),
        _ => Ok(FileIconTheme::JetBrains),
    }
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UiPreferences {
    #[serde(default)]
    pub terminal_interaction: TerminalInteractionPreferences,
    #[serde(default)]
    pub follow_system_theme: bool,
    pub theme: String,
    pub locale: String,
    #[serde(default = "default_terminal_renderer")]
    pub terminal_renderer: String,
    #[serde(default = "default_terminal_font_weight")]
    pub terminal_font_weight: u16,
    #[serde(default = "default_terminal_line_height")]
    pub terminal_line_height: f64,
    #[serde(default = "crate::services::logging::default_categories")]
    pub diagnostic_log_categories: BTreeMap<String, bool>,
    #[serde(default = "default_basic_logging_enabled")]
    pub basic_logging_enabled: bool,
    #[serde(default)]
    diagnostic_log_defaults_version: u8,
    #[serde(default = "default_theme_config")]
    pub theme_config: ThemeConfig,
    #[serde(default)]
    pub custom_themes: Vec<SavedTheme>,
    #[serde(default = "default_auto_check_updates")]
    pub auto_check_updates: bool,
    #[serde(default = "default_show_macos_menu_bar_icon")]
    pub show_macos_menu_bar_icon: bool,
    #[serde(default = "default_app_icon")]
    pub app_icon: String,
    #[serde(default)]
    app_icon_defaults_version: u8,
    #[serde(default = "default_update_channel")]
    pub update_channel: String,
    #[serde(default)]
    pub update_routes: crate::services::updates::RoutePreferences,
    #[serde(default = "default_terminal_command_completion")]
    pub terminal_command_completion: bool,
    #[serde(default)]
    pub terminal_zoom_locked: bool,
    #[serde(default, alias = "fileListZoomLocked")]
    pub ui_zoom_locked: bool,
    #[serde(default = "default_ui_zoom_percent")]
    pub ui_zoom_percent: i32,
    #[serde(default = "default_ui_font_scale_percent")]
    pub ui_font_scale_percent: i32,
    #[serde(default = "default_remember_window_size")]
    pub remember_window_size: bool,
    #[serde(default = "default_workspace_mode", alias = "tabBarLayout")]
    pub workspace_mode: String,
    #[serde(default = "default_topology_service_probe_interval_seconds")]
    pub topology_service_probe_interval_seconds: i32,
    #[serde(default = "default_compact_tab_bar")]
    pub compact_tab_bar: bool,
    #[serde(default = "default_pill_buttons")]
    pub pill_buttons: bool,
    #[serde(default)]
    pub file_icon_theme: FileIconTheme,
    #[serde(
        default = "default_version_control_file_icon_theme",
        deserialize_with = "deserialize_version_control_file_icon_theme"
    )]
    pub version_control_file_icon_theme: FileIconTheme,
    #[serde(default = "default_mask_connection_addresses")]
    pub mask_connection_addresses: bool,
    // Preserve the previous file-list-only zoom when reading an older state
    // file, then omit the legacy key on the next preference save.
    #[serde(default, skip_serializing, alias = "fileListFontSize")]
    pub legacy_file_list_font_size: Option<i32>,
    #[serde(default)]
    pub show_local_terminal_commands: bool,
    #[serde(default = "default_local_terminal_shells")]
    pub local_terminal_shells: LocalTerminalShellPreferences,
    #[serde(default = "default_file_panel_remember_ratio")]
    pub file_panel_remember_ratio: bool,
    #[serde(default = "default_transfer_sidebar_collapsed_by_default")]
    pub transfer_sidebar_collapsed_by_default: bool,
    #[serde(default)]
    pub sftp_concurrent_reads: bool,
    #[serde(default = "default_resource_monitoring_metrics")]
    pub resource_monitoring_metrics: Vec<String>,
    #[serde(default = "default_resource_monitoring_metric_order")]
    pub resource_monitoring_metric_order: Vec<String>,
    #[serde(default)]
    pub connection_defaults: SshConnectionDefaults,
    #[serde(default)]
    pub mcp_agent: McpAgentPreferences,
    #[serde(default = "default_overview_show_stats")]
    pub overview_show_stats: bool,
    #[serde(default = "default_overview_show_recent")]
    pub overview_show_recent: bool,
    #[serde(default = "default_overview_show_all_connections")]
    pub overview_show_all_connections: bool,
    #[serde(default = "default_overview_show_quick_actions")]
    pub overview_show_quick_actions: bool,
    #[serde(default = "default_overview_section_order")]
    pub overview_section_order: Vec<String>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UiPreferencesInput {
    pub terminal_interaction: Option<TerminalInteractionPreferencesInput>,
    pub follow_system_theme: Option<bool>,
    pub theme: Option<String>,
    pub locale: Option<String>,
    pub terminal_renderer: Option<String>,
    pub terminal_font_weight: Option<u16>,
    pub terminal_line_height: Option<f64>,
    pub diagnostic_log_categories: Option<BTreeMap<String, bool>>,
    pub basic_logging_enabled: Option<bool>,
    pub theme_config: Option<ThemeConfig>,
    pub custom_themes: Option<Vec<SavedTheme>>,
    pub auto_check_updates: Option<bool>,
    pub show_macos_menu_bar_icon: Option<bool>,
    pub app_icon: Option<String>,
    pub update_channel: Option<String>,
    pub update_routes: Option<crate::services::updates::RoutePreferences>,
    pub terminal_command_completion: Option<bool>,
    pub terminal_zoom_locked: Option<bool>,
    pub ui_zoom_locked: Option<bool>,
    pub ui_zoom_percent: Option<i32>,
    pub ui_font_scale_percent: Option<i32>,
    pub remember_window_size: Option<bool>,
    #[serde(alias = "tabBarLayout")]
    pub workspace_mode: Option<String>,
    pub topology_service_probe_interval_seconds: Option<i32>,
    pub compact_tab_bar: Option<bool>,
    pub pill_buttons: Option<bool>,
    pub file_icon_theme: Option<FileIconTheme>,
    pub version_control_file_icon_theme: Option<FileIconTheme>,
    pub mask_connection_addresses: Option<bool>,
    pub show_local_terminal_commands: Option<bool>,
    pub local_terminal_shells: Option<LocalTerminalShellPreferencesInput>,
    pub file_panel_remember_ratio: Option<bool>,
    pub transfer_sidebar_collapsed_by_default: Option<bool>,
    pub sftp_concurrent_reads: Option<bool>,
    pub resource_monitoring_metrics: Option<Vec<String>>,
    pub resource_monitoring_metric_order: Option<Vec<String>>,
    pub connection_defaults: Option<SshConnectionDefaultsInput>,
    pub mcp_agent: Option<McpAgentPreferencesInput>,
    pub overview_show_stats: Option<bool>,
    pub overview_show_recent: Option<bool>,
    pub overview_show_all_connections: Option<bool>,
    pub overview_show_quick_actions: Option<bool>,
    pub overview_section_order: Option<Vec<String>>,
}

const DEFAULT_UI_THEME: &str = "fileterm-dark";
const DEFAULT_UI_LOCALE: &str = "enUS";
const DEFAULT_TERMINAL_RENDERER: &str = "webgl";
const INVALID_TERMINAL_RENDERER_FALLBACK: &str = "dom";
const DEFAULT_UI_ZOOM_PERCENT: i32 = 100;
const MIN_UI_ZOOM_PERCENT: i32 = 80;
const MAX_UI_ZOOM_PERCENT: i32 = 200;
const UI_ZOOM_PERCENT_STEP: i32 = 10;
const DEFAULT_UI_FONT_SCALE_PERCENT: i32 = 100;
const MIN_UI_FONT_SCALE_PERCENT: i32 = 80;
const MAX_UI_FONT_SCALE_PERCENT: i32 = 150;
const DEFAULT_OVERVIEW_SECTION_ORDER: [&str; 4] =
    ["stats", "recent", "allConnections", "quickActions"];

fn ui_locale_for_system_tag(locale: Option<&str>) -> &'static str {
    let is_chinese = locale.is_some_and(|locale| {
        let locale = locale.trim().to_ascii_lowercase();
        locale == "zh" || locale.starts_with("zh-") || locale.starts_with("zh_")
    });
    if is_chinese {
        "zhCN"
    } else {
        DEFAULT_UI_LOCALE
    }
}

fn default_ui_locale() -> &'static str {
    ui_locale_for_system_tag(sys_locale::get_locale().as_deref())
}

fn default_terminal_font_weight() -> u16 {
    400
}

fn default_terminal_line_height() -> f64 {
    1.05
}

const TERMINAL_LINE_HEIGHT_OPTIONS: [f64; 11] = [
    1.0, 1.05, 1.1, 1.15, 1.2, 1.25, 1.3, 1.35, 1.4, 1.45, 1.5,
];

#[derive(Serialize, Deserialize, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct TerminalInteractionPreferences {
    pub scrollback_lines: u32,
    pub unlimited_scrollback: bool,
    pub copy_on_select: bool,
    pub right_click_paste: bool,
}

impl Default for TerminalInteractionPreferences {
    fn default() -> Self {
        Self {
            scrollback_lines: 6000,
            unlimited_scrollback: false,
            copy_on_select: false,
            right_click_paste: false,
        }
    }
}

fn default_terminal_renderer() -> String {
    DEFAULT_TERMINAL_RENDERER.to_string()
}

fn is_light_theme_mode(theme: &str) -> bool {
    matches!(theme, "fileterm-light" | "codex-light" | "default-light")
}

fn default_basic_logging_enabled() -> bool {
    true
}

fn default_auto_check_updates() -> bool {
    true
}

fn default_show_macos_menu_bar_icon() -> bool {
    true
}

pub const DEFAULT_APP_ICON: &str = "glass-light";
pub const APP_ICON_VARIANTS: [&str; 9] = [
    DEFAULT_APP_ICON,
    "glass-dark",
    "folder-straight",
    "folder-stack",
    "folder-parallel",
    "folder-pocket",
    "classic",
    "material",
    "clean",
];

fn default_app_icon() -> String {
    DEFAULT_APP_ICON.to_string()
}

fn default_update_channel() -> String {
    "beta".to_string()
}

fn default_windows_local_terminal_shell() -> String {
    #[cfg(target_os = "windows")]
    {
        crate::sessions::local_terminal::default_launch().shell
    }

    #[cfg(not(target_os = "windows"))]
    {
        "pwsh.exe".to_string()
    }
}

fn default_macos_local_terminal_shell() -> String {
    #[cfg(target_os = "macos")]
    {
        crate::sessions::local_terminal::default_launch().shell
    }

    #[cfg(not(target_os = "macos"))]
    {
        "/bin/zsh".to_string()
    }
}

fn default_linux_local_terminal_shell() -> String {
    #[cfg(target_os = "linux")]
    {
        crate::sessions::local_terminal::default_launch().shell
    }

    #[cfg(not(target_os = "linux"))]
    {
        "/bin/bash".to_string()
    }
}

fn default_local_terminal_shells() -> LocalTerminalShellPreferences {
    LocalTerminalShellPreferences {
        win32: default_windows_local_terminal_shell(),
        darwin: default_macos_local_terminal_shell(),
        linux: default_linux_local_terminal_shell(),
    }
}

fn default_file_panel_remember_ratio() -> bool {
    true
}

fn default_transfer_sidebar_collapsed_by_default() -> bool {
    true
}

fn default_remember_window_size() -> bool {
    false
}

fn default_workspace_mode() -> String {
    "standard".to_string()
}

fn default_topology_service_probe_interval_seconds() -> i32 {
    60
}

fn default_compact_tab_bar() -> bool {
    false
}

fn default_pill_buttons() -> bool {
    false
}

fn default_mask_connection_addresses() -> bool {
    false
}

fn default_ui_zoom_percent() -> i32 {
    DEFAULT_UI_ZOOM_PERCENT
}

fn default_ui_font_scale_percent() -> i32 {
    DEFAULT_UI_FONT_SCALE_PERCENT
}

fn default_resource_monitoring_metrics() -> Vec<String> {
    [
        "load",
        "cpu",
        "memory",
        "swap",
        "disk",
        "processes",
        "network",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

fn default_resource_monitoring_metric_order() -> Vec<String> {
    [
        "load",
        "cpu",
        "memory",
        "swap",
        "disk",
        "gpu",
        "gpuMemory",
        "gpuTemperature",
        "gpuPower",
        "processes",
        "network",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

fn default_use_empty_password() -> bool {
    false
}

fn default_enable_exec_channel() -> bool {
    true
}

fn default_enable_resource_monitoring() -> bool {
    true
}

fn default_resource_monitoring_interval_seconds() -> u64 {
    1
}

fn default_reconnect_mode() -> String {
    "none".to_string()
}

fn default_legacy_algorithms() -> bool {
    false
}

fn default_mcp_connection_scope() -> String {
    "selected-connections".to_string()
}

fn default_mcp_operation_policy() -> String {
    "basic-safe-operations".to_string()
}

fn normalize_mcp_operation_policy(operation_policy: &str) -> String {
    match operation_policy {
        "read-only" => "read-only".to_string(),
        // Keep the previous persisted value readable, but write the clearer
        // policy name back whenever preferences are saved.
        "approved-operations" | "basic-safe-operations" => "basic-safe-operations".to_string(),
        "full-access" => "full-access".to_string(),
        _ => default_mcp_operation_policy(),
    }
}

fn normalize_mcp_allowed_profile_ids(profile_ids: Vec<String>) -> Vec<String> {
    let mut normalized = Vec::new();
    for profile_id in profile_ids {
        let profile_id = profile_id.trim();
        if profile_id.is_empty() || profile_id.len() > 256 {
            continue;
        }
        if !normalized.iter().any(|existing| existing == profile_id) {
            normalized.push(profile_id.to_string());
        }
        if normalized.len() >= 256 {
            break;
        }
    }
    normalized
}

fn default_overview_show_stats() -> bool {
    true
}

fn default_overview_show_recent() -> bool {
    true
}

fn default_overview_show_all_connections() -> bool {
    true
}

fn default_overview_show_quick_actions() -> bool {
    true
}

fn default_overview_section_order() -> Vec<String> {
    DEFAULT_OVERVIEW_SECTION_ORDER
        .iter()
        .map(|section| (*section).to_string())
        .collect()
}

fn normalize_overview_section_order(order: Vec<String>) -> Vec<String> {
    let mut normalized = Vec::with_capacity(DEFAULT_OVERVIEW_SECTION_ORDER.len());
    for section in order {
        if DEFAULT_OVERVIEW_SECTION_ORDER.contains(&section.as_str())
            && !normalized.iter().any(|existing| existing == &section)
        {
            normalized.push(section);
        }
    }
    for section in DEFAULT_OVERVIEW_SECTION_ORDER {
        if !normalized.iter().any(|existing| existing == section) {
            normalized.push(section.to_string());
        }
    }
    normalized
}

fn normalize_resource_monitoring_metrics(metrics: Vec<String>) -> Vec<String> {
    const VALID_METRICS: [&str; 11] = [
        "load",
        "cpu",
        "memory",
        "swap",
        "disk",
        "gpu",
        "gpuMemory",
        "gpuTemperature",
        "gpuPower",
        "processes",
        "network",
    ];

    let mut normalized = Vec::with_capacity(metrics.len());
    for metric in metrics {
        if VALID_METRICS.contains(&metric.as_str()) && !normalized.contains(&metric) {
            normalized.push(metric);
        }
    }
    normalized
}

fn normalize_resource_monitoring_metric_order(order: Vec<String>) -> Vec<String> {
    const VALID_METRICS: [&str; 11] = [
        "load",
        "cpu",
        "memory",
        "swap",
        "disk",
        "gpu",
        "gpuMemory",
        "gpuTemperature",
        "gpuPower",
        "processes",
        "network",
    ];

    let mut normalized = Vec::with_capacity(VALID_METRICS.len());
    for metric in order {
        if VALID_METRICS.contains(&metric.as_str()) && !normalized.contains(&metric) {
            normalized.push(metric);
        }
    }
    for metric in VALID_METRICS {
        if !normalized.iter().any(|existing| existing == metric) {
            normalized.push(metric.to_string());
        }
    }
    normalized
}

fn normalize_local_terminal_shell(value: String, fallback: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn normalize_local_terminal_shells(
    mut shells: LocalTerminalShellPreferences,
) -> LocalTerminalShellPreferences {
    let defaults = default_local_terminal_shells();
    shells.win32 = normalize_local_terminal_shell(shells.win32, &defaults.win32);
    shells.darwin = normalize_local_terminal_shell(shells.darwin, &defaults.darwin);
    shells.linux = normalize_local_terminal_shell(shells.linux, &defaults.linux);
    shells
}

fn normalize_saved_themes(themes: Vec<SavedTheme>) -> Vec<SavedTheme> {
    let mut normalized = Vec::new();
    for mut saved in themes {
        let id = saved.id.trim();
        let name = saved.name.trim();
        if id.is_empty()
            || id.len() > 128
            || name.is_empty()
            || name.len() > 128
            || normalized
                .iter()
                .any(|existing: &SavedTheme| existing.id == id)
        {
            continue;
        }

        saved.id = id.to_string();
        saved.name = name.to_string();
        let variant = if saved.config.variant == "light" {
            "light"
        } else {
            "dark"
        };
        saved.config = normalize_theme_config(saved.config, variant);
        saved.variants = std::mem::take(&mut saved.variants)
            .into_iter()
            .filter_map(|(variant, config)| {
                if !matches!(variant.as_str(), "dark" | "light") {
                    return None;
                }
                Some((variant.clone(), normalize_theme_config(config, &variant)))
            })
            .collect();
        normalized.push(saved);
        if normalized.len() >= 64 {
            break;
        }
    }
    normalized
}

fn normalize_ui_preferences(mut preferences: UiPreferences) -> UiPreferences {
    if preferences.app_icon_defaults_version == 0 {
        if preferences.app_icon == "classic" {
            preferences.app_icon = default_app_icon();
        }
        preferences.app_icon_defaults_version = 1;
    }
    if !matches!(
        preferences.topology_service_probe_interval_seconds,
        20 | 30 | 60 | 120 | 300
    ) {
        preferences.topology_service_probe_interval_seconds =
            default_topology_service_probe_interval_seconds();
    }
    if preferences.diagnostic_log_defaults_version < 2 {
        preferences.diagnostic_log_categories = crate::services::logging::migrate_categories(preferences.diagnostic_log_categories);
        preferences.diagnostic_log_defaults_version = 2;
    }
    if !matches!(preferences.terminal_font_weight, 400 | 500 | 600) {
        preferences.terminal_font_weight = default_terminal_font_weight();
    }
    if !TERMINAL_LINE_HEIGHT_OPTIONS.contains(&preferences.terminal_line_height) {
        preferences.terminal_line_height = default_terminal_line_height();
    }
    preferences.diagnostic_log_categories = crate::services::logging::normalize_categories(
        preferences.diagnostic_log_categories,
    );
    if !matches!(preferences.terminal_renderer.as_str(), "dom" | "webgl") {
        preferences.terminal_renderer = INVALID_TERMINAL_RENDERER_FALLBACK.to_string();
    }
    if let Some(legacy_size) = preferences.legacy_file_list_font_size.take() {
        // The previous control used 11px as its 100% baseline. Convert saved
        // values proportionally so existing users keep a similar visual size.
        let legacy_size = legacy_size.clamp(9, 24);
        if preferences.ui_zoom_percent == DEFAULT_UI_ZOOM_PERCENT {
            let migrated_percent = (legacy_size * 100 + 5) / 11;
            preferences.ui_zoom_percent =
                ((migrated_percent + UI_ZOOM_PERCENT_STEP / 2) / UI_ZOOM_PERCENT_STEP)
                    * UI_ZOOM_PERCENT_STEP;
        }
    }
    preferences.ui_zoom_percent = preferences
        .ui_zoom_percent
        .clamp(MIN_UI_ZOOM_PERCENT, MAX_UI_ZOOM_PERCENT);
    preferences.ui_font_scale_percent = preferences
        .ui_font_scale_percent
        .clamp(MIN_UI_FONT_SCALE_PERCENT, MAX_UI_FONT_SCALE_PERCENT);
    if !APP_ICON_VARIANTS.contains(&preferences.app_icon.as_str()) {
        preferences.app_icon = default_app_icon();
    }
    if !matches!(
        preferences.theme.as_str(),
        "fileterm-dark"
            | "fileterm-light"
            | "codex-dark"
            | "codex-light"
            | "default-dark"
            | "default-light"
    ) {
        preferences.theme = DEFAULT_UI_THEME.to_string();
    }
    if !matches!(preferences.locale.as_str(), "zhCN" | "enUS") {
        preferences.locale = default_ui_locale().to_string();
    }
    preferences.update_routes = preferences.update_routes.validate().unwrap_or_default();
    if !matches!(preferences.update_channel.as_str(), "stable" | "beta") {
        preferences.update_channel = default_update_channel();
    }
    preferences.workspace_mode = match preferences.workspace_mode.as_str() {
        "server-management" | "host-groups" => "server-management".to_string(),
        "standard" | "single-row" => "standard".to_string(),
        _ => default_workspace_mode(),
    };
    if !matches!(
        preferences
            .connection_defaults
            .resource_monitoring_interval_seconds,
        1 | 5 | 15 | 30 | 60
    ) {
        preferences
            .connection_defaults
            .resource_monitoring_interval_seconds = default_resource_monitoring_interval_seconds();
    }
    if !matches!(
        preferences.connection_defaults.reconnect_mode.as_str(),
        "none" | "enter" | "auto"
    ) {
        preferences.connection_defaults.reconnect_mode = default_reconnect_mode();
    }
    // DBX-style MCP policy has only two connection modes: all saved
    // connections or an explicit allowlist. Migrate the two older runtime
    // target modes when loading preferences. An active-session policy has no
    // stable saved profile to recover, so it fails closed with an empty
    // allowlist; a default-connection policy can be preserved exactly.
    let legacy_default_profile_id = preferences
        .mcp_agent
        .legacy_default_profile_id
        .take()
        .and_then(|profile_id| {
            let trimmed = profile_id.trim();
            (!trimmed.is_empty() && trimmed.len() <= 256).then(|| trimmed.to_string())
        });
    match preferences.mcp_agent.connection_scope.as_str() {
        "all-saved-connections" | "selected-connections" => {}
        "active-session" => {
            preferences.mcp_agent.connection_scope = "selected-connections".to_string();
            preferences.mcp_agent.allowed_profile_ids.clear();
        }
        "default-connection" => {
            preferences.mcp_agent.connection_scope = "selected-connections".to_string();
            if let Some(profile_id) = legacy_default_profile_id {
                preferences.mcp_agent.allowed_profile_ids.push(profile_id);
            }
        }
        _ => {
            preferences.mcp_agent.connection_scope = default_mcp_connection_scope();
        }
    }
    preferences.mcp_agent.operation_policy =
        normalize_mcp_operation_policy(&preferences.mcp_agent.operation_policy);
    preferences.mcp_agent.allowed_profile_ids =
        normalize_mcp_allowed_profile_ids(preferences.mcp_agent.allowed_profile_ids);
    preferences.overview_section_order =
        normalize_overview_section_order(preferences.overview_section_order);
    preferences.local_terminal_shells =
        normalize_local_terminal_shells(preferences.local_terminal_shells);
    preferences.resource_monitoring_metrics =
        normalize_resource_monitoring_metrics(preferences.resource_monitoring_metrics);
    preferences.resource_monitoring_metric_order =
        normalize_resource_monitoring_metric_order(preferences.resource_monitoring_metric_order);
    preferences.theme_config = normalize_theme_config(
        preferences.theme_config,
        if is_light_theme_mode(&preferences.theme) {
            "light"
        } else {
            "dark"
        },
    );
    preferences.custom_themes = normalize_saved_themes(preferences.custom_themes);
    preferences
}

/// Resolve the effective SSH behavior for a live session without mutating the
/// persisted profile. Global values are creation-time defaults; saved profile
/// fields remain authoritative and legacy explicit overrides take precedence.
/// Defaults are only a fallback for profiles that do not have a saved value.
fn resolve_profile_with_connection_defaults(
    profile: &Value,
    defaults: &SshConnectionDefaults,
) -> Value {
    if profile.get("type").and_then(Value::as_str) != Some("ssh") {
        return profile.clone();
    }

    let Some(mut resolved) = profile.as_object().cloned() else {
        return profile.clone();
    };
    let overrides = resolved
        .get("connectionOverrides")
        .and_then(Value::as_object)
        .cloned();
    let saved_values = resolved.clone();
    let value_for = |key: &str, fallback: Value| {
        overrides
            .as_ref()
            .and_then(|values| values.get(key).cloned())
            .or_else(|| saved_values.get(key).cloned())
            .unwrap_or(fallback)
    };

    resolved.insert(
        "terminalCommandCompletion".to_string(),
        value_for("terminalCommandCompletion", Value::Bool(true)),
    );
    resolved.insert(
        "useEmptyPassword".to_string(),
        value_for("useEmptyPassword", Value::Bool(defaults.use_empty_password)),
    );
    resolved.insert(
        "enableExecChannel".to_string(),
        value_for(
            "enableExecChannel",
            Value::Bool(defaults.enable_exec_channel),
        ),
    );
    resolved.insert(
        "enableResourceMonitoring".to_string(),
        value_for(
            "enableResourceMonitoring",
            Value::Bool(defaults.enable_resource_monitoring),
        ),
    );
    resolved.insert(
        "resourceMonitoringIntervalSeconds".to_string(),
        value_for(
            "resourceMonitoringIntervalSeconds",
            Value::Number(defaults.resource_monitoring_interval_seconds.into()),
        ),
    );
    resolved.insert(
        "reconnectMode".to_string(),
        value_for(
            "reconnectMode",
            Value::String(defaults.reconnect_mode.clone()),
        ),
    );
    resolved.insert(
        "legacyAlgorithms".to_string(),
        value_for("legacyAlgorithms", Value::Bool(defaults.legacy_algorithms)),
    );
    // The agent socket is an application-wide setting, never a per-profile
    // value; it only travels with the runtime profile to the SSH worker.
    resolved.insert(
        "sshAgentSocketPath".to_string(),
        Value::String(defaults.ssh_agent_socket_path.clone()),
    );

    Value::Object(resolved)
}

// Tests use the edited form; live sessions use the latest saved credentials and settings.
fn session_profile_input<'a>(
    profile: &'a Value,
    profiles: &'a [Value],
    prefer_saved_profile: bool,
) -> &'a Value {
    if prefer_saved_profile {
        if let Some(current) = profile.get("id").and_then(Value::as_str).and_then(|id| {
            profiles.iter().find(|candidate| candidate.get("id").and_then(Value::as_str) == Some(id))
        }) {
            return current;
        }
    }
    profile
}

fn resolve_profile_for_session(
    app: &AppHandle,
    profile: &Value,
    prefer_saved_profile: bool,
) -> Result<Value, AppError> {
    // Opening a profile starts from the public profiles.json record. Resolve
    // reusable proxy/tunnel references from the canonical stores here so a
    // connection always sees the latest shared definition instead of the
    // copied values that happened to be present when it was edited.
    let (profiles, _) = crate::services::profile_ops::read_and_heal_profiles(app)?;
    let effective_profile = session_profile_input(profile, &profiles, prefer_saved_profile);

    let mut resolved = resolve_connection_defaults(app, effective_profile)?;
    if resolved.get("type").and_then(Value::as_str) == Some("ssh") {
        if let Some(tunnel_profile_id) = resolved
            .get("tunnelProfileId")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
        {
            let storage_path = crate::storage::workspace_file(app, "profiles.json")?;
            let storage_root = storage_path
                .parent()
                .ok_or_else(|| AppError::Storage("无法解析隧道配置存储目录".to_string()))?;
            let tunnel = crate::services::tunnels::get_internal(storage_root, tunnel_profile_id)?
                .ok_or_else(|| AppError::Command("找不到所选的 SSH 隧道配置".to_string()))?;
            if tunnel.tunnel_type != "ssh" {
                return Err(AppError::Command(
                    "HTTP 隧道是独立的 HTTP 中继配置，当前不能作为 SSH 运行时隧道使用".to_string(),
                ));
            }
            if let Some(object) = resolved.as_object_mut() {
                object.insert("forwards".to_string(), Value::Array(tunnel.forwards));
            }
        }
    }
    Ok(resolved)
}

pub(crate) fn resolve_connection_defaults(
    app: &AppHandle,
    profile: &Value,
) -> Result<Value, AppError> {
    let preferences = app_get_ui_preferences(app.clone())?;
    let resolved =
        resolve_profile_with_connection_defaults(profile, &preferences.connection_defaults);
    crate::services::ssh_network_interface::validate(&resolved).map_err(AppError::Command)?;
    Ok(resolved)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalCommandHistoryEntry {
    pub command: String,
    pub created_at: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandSendPreferences {
    pub remember_selection: bool,
    pub send_scope: String,
    pub selected_tab_ids: Vec<String>,
}

impl Default for CommandSendPreferences {
    fn default() -> Self {
        Self {
            remember_selection: false,
            send_scope: "current".to_string(),
            selected_tab_ids: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSshKeyInput {
    pub source_path: Option<String>,
    pub content: Option<String>,
    pub note: Option<String>,
}

fn write_json_object(app: &AppHandle, name: &str, value: &Value) -> Result<(), AppError> {
    let path = crate::storage::workspace_file(app, name)?;
    let temporary = path.with_file_name(format!(".{name}.{}.tmp", uuid::Uuid::new_v4()));
    let content = serde_json::to_vec_pretty(value)
        .map_err(|error| AppError::Serialization(error.to_string()))?;
    std::fs::write(&temporary, content).map_err(|error| AppError::Storage(error.to_string()))?;
    crate::storage::replace_file_atomically(&temporary, &path)
}

fn default_terminal_command_completion() -> bool {
    true
}
