//! Internationalization (Chinese/English).
//!
//! UI-002: language switching with localStorage persistence.

mod dashboard;
mod nodes;
mod selection;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Zh,
    En,
}

impl Language {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Zh => "zh",
            Self::En => "en",
        }
    }

    #[must_use]
    pub fn from_str(s: &str) -> Self {
        match s {
            "en" => Self::En,
            _ => Self::Zh,
        }
    }
}

pub fn t(lang: Language, key: &str) -> &str {
    if key.starts_with("selection.") {
        return selection::t(lang, key);
    }
    if key.starts_with("dashboard.") {
        return dashboard::t(lang, key);
    }
    if key.starts_with("nodes.") {
        return nodes::t(lang, key);
    }
    match (lang, key) {
        (Language::Zh, "app.title") => "Deve Sub",
        (Language::En, "app.title") => "Deve Sub",
        (Language::Zh, "auth.logout") => "退出登录",
        (Language::En, "auth.logout") => "Logout",
        (Language::Zh, "auth.logout_failed") => "无法确认退出，请重试",
        (Language::En, "auth.logout_failed") => "Could not confirm sign-out. Try again.",
        (Language::Zh, "auth.login") => "登录",
        (Language::En, "auth.login") => "Login",
        (Language::Zh, "auth.login_title") => "登录",
        (Language::En, "auth.login_title") => "Sign in to",
        (Language::Zh, "auth.username") => "用户名",
        (Language::En, "auth.username") => "Username",
        (Language::Zh, "auth.password") => "密码",
        (Language::En, "auth.password") => "Password",
        (Language::Zh, "auth.login_failed") => "用户名或密码错误",
        (Language::En, "auth.login_failed") => "Invalid username or password",
        (Language::Zh, "auth.rate_limited") => "尝试次数过多，请稍后再试",
        (Language::En, "auth.rate_limited") => "Too many attempts, try again later",
        (Language::Zh, "auth.2fa_title") => "两步验证",
        (Language::En, "auth.2fa_title") => "Two-Factor Authentication",
        (Language::Zh, "auth.2fa_prompt") => "请输入验证器应用中的 6 位验证码",
        (Language::En, "auth.2fa_prompt") => "Enter the 6-digit code from your authenticator app",
        (Language::Zh, "auth.2fa_code") => "验证码",
        (Language::En, "auth.2fa_code") => "Verification Code",
        (Language::Zh, "auth.2fa_submit") => "验证",
        (Language::En, "auth.2fa_submit") => "Verify",
        (Language::Zh, "auth.2fa_login_code") => "验证码或恢复码",
        (Language::En, "auth.2fa_login_code") => "Verification or recovery code",
        (Language::Zh, "auth.2fa_invalid") => "验证码无效",
        (Language::En, "auth.2fa_invalid") => "Invalid verification code",
        (Language::Zh, "auth.2fa_back") => "返回登录",
        (Language::En, "auth.2fa_back") => "Back to login",
        (Language::Zh, "nav.menu") => "菜单",
        (Language::En, "nav.menu") => "Menu",
        (Language::Zh, "nav.dashboard") => "仪表盘",
        (Language::En, "nav.dashboard") => "Dashboard",
        (Language::Zh, "nav.nodes") => "节点管理",
        (Language::En, "nav.nodes") => "Nodes",
        (Language::Zh, "nav.sources") => "订阅源",
        (Language::En, "nav.sources") => "Sources",
        (Language::Zh, "nav.templates") => "模板",
        (Language::En, "nav.templates") => "Templates",
        (Language::Zh, "nav.subscriptions") => "长期订阅",
        (Language::En, "nav.subscriptions") => "Subscriptions",
        (Language::Zh, "nav.settings") => "设置",
        (Language::En, "nav.settings") => "Settings",
        (Language::Zh, "setup.title") => "初始化管理员",
        (Language::En, "setup.title") => "Admin Setup",
        (Language::Zh, "setup.description") => "创建管理员账户以开始使用",
        (Language::En, "setup.description") => "Create an admin account to start using",
        (Language::Zh, "setup.username") => "用户名",
        (Language::En, "setup.username") => "Username",
        (Language::Zh, "setup.password") => "密码",
        (Language::En, "setup.password") => "Password",
        (Language::Zh, "setup.confirm") => "确认密码",
        (Language::En, "setup.confirm") => "Confirm Password",
        (Language::Zh, "setup.submit") => "创建管理员",
        (Language::En, "setup.submit") => "Create Admin",
        (Language::Zh, "setup.password_mismatch") => "两次密码不一致",
        (Language::En, "setup.password_mismatch") => "Passwords do not match",
        (Language::Zh, "setup.password_weak") => "密码至少 12 个字符",
        (Language::En, "setup.password_weak") => "Password must be at least 12 characters",
        (Language::Zh, "setup.success") => "管理员创建成功",
        (Language::En, "setup.success") => "Admin created successfully",
        (Language::Zh, "settings.theme") => "主题",
        (Language::En, "settings.theme") => "Theme",
        (Language::Zh, "settings.light") => "浅色",
        (Language::En, "settings.light") => "Light",
        (Language::Zh, "settings.dark") => "深色",
        (Language::En, "settings.dark") => "Dark",
        (Language::Zh, "settings.warm") => "Minimal Warm",
        (Language::En, "settings.warm") => "Minimal Warm",
        (Language::Zh, "settings.violet") => "Fantasy Violet",
        (Language::En, "settings.violet") => "Fantasy Violet",
        (Language::Zh, "settings.language") => "语言",
        (Language::En, "settings.language") => "Language",
        (Language::Zh, "settings.chinese") => "中文",
        (Language::En, "settings.chinese") => "中文",
        (Language::Zh, "settings.english") => "English",
        (Language::En, "settings.english") => "English",
        (Language::Zh, "settings.reduce_motion") => "减少动画",
        (Language::En, "settings.reduce_motion") => "Reduce Motion",
        (Language::Zh, "settings.custom_theme") => "自定义主题",
        (Language::En, "settings.custom_theme") => "Custom Theme",
        (Language::Zh, "settings.accent_color") => "强调色",
        (Language::En, "settings.accent_color") => "Accent Color",
        (Language::Zh, "settings.product_name") => "产品名称",
        (Language::En, "settings.product_name") => "Product Name",
        (Language::Zh, "common.save") => "保存",
        (Language::En, "common.save") => "Save",
        (Language::Zh, "common.cancel") => "取消",
        (Language::En, "common.cancel") => "Cancel",
        (Language::Zh, "common.delete") => "删除",
        (Language::En, "common.delete") => "Delete",
        (Language::Zh, "common.edit") => "编辑",
        (Language::En, "common.edit") => "Edit",
        (Language::Zh, "common.import") => "导入",
        (Language::En, "common.import") => "Import",
        (Language::Zh, "common.refresh") => "刷新",
        (Language::En, "common.refresh") => "Refresh",
        (Language::Zh, "common.copy") => "复制",
        (Language::En, "common.copy") => "Copy",
        (Language::Zh, "common.search") => "搜索…",
        (Language::En, "common.search") => "Search…",
        (Language::Zh, "common.loading") => "加载中…",
        (Language::En, "common.loading") => "Loading…",
        (Language::Zh, "common.error") => "出错了",
        (Language::En, "common.error") => "Error",
        (Language::Zh, "common.success") => "成功",
        (Language::En, "common.success") => "Success",
        (Language::Zh, "common.cancelled") => "已取消",
        (Language::En, "common.cancelled") => "Cancelled",
        (Language::Zh, "common.done") => "完成",
        (Language::En, "common.done") => "Done",
        (Language::Zh, "sources.url_keep") => "留空保留当前 URL；填写新地址可替换",
        (Language::En, "sources.url_keep") => {
            "Leave blank to keep the current URL; enter a new URL to replace it"
        }
        (Language::Zh, "sources.name_required") => "请填写名称",
        (Language::En, "sources.name_required") => "Name is required",
        (Language::Zh, "sources.required") => "请填写名称和 URL",
        (Language::En, "sources.required") => "Name and URL are required",
        (Language::Zh, "sources.interval_invalid") => "请输入有效的更新间隔秒数",
        (Language::En, "sources.interval_invalid") => "Enter a valid interval in seconds",
        (Language::Zh, "sources.empty") => "暂无订阅源，点击添加订阅源开始导入节点。",
        (Language::En, "sources.empty") => "No sources yet. Add a source to start importing nodes.",
        (Language::Zh, "sources.title") => "订阅源管理",
        (Language::En, "sources.title") => "Source Management",
        (Language::Zh, "sources.add") => "添加订阅源",
        (Language::En, "sources.add") => "Add Source",
        (Language::Zh, "sources.url") => "URL",
        (Language::En, "sources.url") => "URL",
        (Language::Zh, "sources.name") => "名称",
        (Language::En, "sources.name") => "Name",
        (Language::Zh, "sources.last_refresh") => "上次刷新",
        (Language::En, "sources.last_refresh") => "Last Refresh",
        (Language::Zh, "sources.node_count") => "节点数",
        (Language::En, "sources.node_count") => "Nodes",
        (Language::Zh, "sources.source_type") => "格式",
        (Language::En, "sources.source_type") => "Format",
        (Language::Zh, "sources.auto_update") => "自动更新",
        (Language::En, "sources.auto_update") => "Auto Update",
        (Language::Zh, "sources.update_interval") => "更新间隔（秒）",
        (Language::En, "sources.update_interval") => "Interval (s)",
        (Language::Zh, "sources.keep_on_fail") => "失败时保留",
        (Language::En, "sources.keep_on_fail") => "Keep on Fail",
        (Language::Zh, "sources.edit_title") => "编辑订阅源",
        (Language::En, "sources.edit_title") => "Edit Source",
        (Language::Zh, "sources.delete_confirm") => {
            "确定删除此订阅源？仅由该源提供的节点将退出订阅，共有或手动导入的节点会保留。"
        }
        (Language::En, "sources.delete_confirm") => {
            "Delete this source? Nodes provided only by it will leave subscriptions. Shared and manually imported nodes are retained."
        }
        (Language::Zh, "sources.refresh_timeout") => "刷新超时，请稍后在任务列表查看结果",
        (Language::En, "sources.refresh_timeout") => "Refresh timed out, check the job list later",
        (Language::Zh, "subs.name") => "名称",
        (Language::En, "subs.name") => "Name",
        (Language::Zh, "subs.empty") => "暂无订阅",
        (Language::En, "subs.empty") => "No subscriptions yet",
        (Language::Zh, "subs.retry_list") => "重试",
        (Language::En, "subs.retry_list") => "Retry",
        (Language::Zh, "subs.more_actions") => "更多操作",
        (Language::En, "subs.more_actions") => "More actions",
        (Language::Zh, "subs.copied") => "已复制",
        (Language::En, "subs.copied") => "Copied",
        (Language::Zh, "subs.regenerated") => "短码已更新，可复制新链接。",
        (Language::En, "subs.regenerated") => "Short code updated. Copy the new link.",
        (Language::Zh, "subs.regenerate_confirm") => {
            "现有短链接将立即失效，需要向客户端提供新链接。Token 链接和临时链接不受影响。是否继续？"
        }
        (Language::En, "subs.regenerate_confirm") => {
            "Any existing short link will stop working immediately. Update your clients with the new link. Token and temporary links are unaffected. Continue?"
        }
        (Language::Zh, "subs.loading_templates") => "正在加载模板…",
        (Language::En, "subs.loading_templates") => "Loading templates…",
        (Language::Zh, "subs.templates_incomplete") => "模板列表加载未完成。",
        (Language::En, "subs.templates_incomplete") => "The template list did not finish loading.",
        (Language::Zh, "subs.retry_templates") => "重试",
        (Language::En, "subs.retry_templates") => "Retry",
        (Language::Zh, "subs.required_create") => "请填写名称、Slug 并选择模板",
        (Language::En, "subs.required_create") => "Name, slug, and template are required",
        (Language::Zh, "subs.required_edit") => "请填写名称和 Slug",
        (Language::En, "subs.required_edit") => "Name and slug are required",
        (Language::Zh, "subs.required_expiry") => "请填写过期时间",
        (Language::En, "subs.required_expiry") => "Expiry is required",
        (Language::Zh, "subs.add") => "添加订阅",
        (Language::En, "subs.add") => "Add Subscription",
        (Language::Zh, "subs.edit_title") => "编辑订阅",
        (Language::En, "subs.edit_title") => "Edit Subscription",
        (Language::Zh, "subs.delete_confirm") => {
            "删除后，此订阅的所有链接将停止分发，且无法撤销。确定删除？"
        }
        (Language::En, "subs.delete_confirm") => {
            "All links for this subscription will stop delivering content. This cannot be undone. Delete?"
        }
        (Language::Zh, "subs.slug") => "Slug",
        (Language::En, "subs.slug") => "Slug",
        (Language::Zh, "subs.template") => "模板",
        (Language::En, "subs.template") => "Template",
        (Language::Zh, "subs.profile") => "输出格式",
        (Language::En, "subs.profile") => "Profile",
        (Language::Zh, "subs.traffic_limit") => "流量限制（字节，留空=不限）",
        (Language::En, "subs.traffic_limit") => "Traffic Limit (bytes, empty=unlimited)",
        (Language::Zh, "subs.invalid_traffic_limit") => {
            "流量限制须为 1–9223372036854775807 的正整数；留空表示不限量"
        }
        (Language::En, "subs.invalid_traffic_limit") => {
            "Traffic limit must be a positive integer from 1 to 9223372036854775807; leave blank for unlimited"
        }
        (Language::Zh, "subs.expires_at") => "过期时间（留空=永不过期）",
        (Language::En, "subs.expires_at") => "Expires At (empty=never)",
        (Language::Zh, "subs.delivery_link") => "订阅链接",
        (Language::En, "subs.delivery_link") => "Subscription URL",
        (Language::Zh, "subs.generate_code_first") => {
            "尚未生成短链接，请先点击“重生成短码”；完整链接仅在创建或轮换时显示。"
        }
        (Language::En, "subs.generate_code_first") => {
            "Generate a short code first. Full token URLs are shown only on creation or rotation."
        }
        (Language::Zh, "subs.copy_failed") => "复制失败，请检查浏览器剪贴板权限",
        (Language::En, "subs.copy_failed") => "Copy failed. Check browser clipboard permissions.",
        (Language::Zh, "subs.rotate_confirm") => {
            "轮换后旧 Token 链接立即失效，需要更新客户端。短链接和临时链接不受影响，泄漏时请分别重生成或撤销。是否继续？"
        }
        (Language::En, "subs.rotate_confirm") => {
            "The old token URL will stop working immediately. Update your clients. Short codes and temporary links are unaffected; regenerate or revoke those separately if leaked. Continue?"
        }
        (Language::Zh, "subs.short_code") => "短码",
        (Language::En, "subs.short_code") => "Short Code",
        (Language::Zh, "subs.rotate_token") => "轮换Token",
        (Language::En, "subs.rotate_token") => "Rotate Token",
        (Language::Zh, "subs.regenerate_short_code") => "重生成短码",
        (Language::En, "subs.regenerate_short_code") => "Regenerate Code",
        (Language::Zh, "subs.temp_link") => "临时链接",
        (Language::En, "subs.temp_link") => "Temp Link",
        (Language::Zh, "subs.token_warning") => "此 Token 仅显示一次，请立即保存。",
        (Language::En, "subs.token_warning") => "This token is shown once. Save it now.",
        (Language::Zh, "subs.temp_link_expiry") => "过期时间（ISO 8601）",
        (Language::En, "subs.temp_link_expiry") => "Expiry (ISO 8601)",
        (Language::Zh, "subs.no_template") => "请先创建模板",
        (Language::En, "subs.no_template") => "Create a template first",
        (Language::Zh, "common.close") => "关闭",
        (Language::En, "common.close") => "Close",
        (Language::Zh, "tpl.add") => "新建模板",
        (Language::En, "tpl.add") => "New Template",
        (Language::Zh, "tpl.edit_title") => "编辑模板",
        (Language::En, "tpl.edit_title") => "Edit Template",
        (Language::Zh, "tpl.delete_confirm") => "确定删除此模板？请先解除相关订阅对它的引用。",
        (Language::En, "tpl.delete_confirm") => {
            "Delete this template? Unlink any subscriptions using it first."
        }
        (Language::Zh, "tpl.name") => "名称",
        (Language::En, "tpl.name") => "Name",
        (Language::Zh, "tpl.description") => "描述",
        (Language::En, "tpl.description") => "Description",
        (Language::Zh, "tpl.spec_yaml") => "Clash / Mihomo 分流 YAML",
        (Language::En, "tpl.spec_yaml") => "Clash / Mihomo routing YAML",
        (Language::Zh, "tpl.spec_help") => {
            "填写 rules、proxy-groups、rule-providers、dns 或 tun；也可仅粘贴规则列表，自动使用 PROXY 组。节点从节点池注入，旧 V3 模板仍可编辑。"
        }
        (Language::En, "tpl.spec_help") => {
            "Use rules, proxy-groups, rule-providers, dns or tun. A rule list alone gets a PROXY group. Nodes come from the pool; existing V3 templates remain supported."
        }
        (Language::Zh, "tpl.version") => "版本",
        (Language::En, "tpl.version") => "Version",
        (Language::Zh, "tpl.created_at") => "创建时间",
        (Language::En, "tpl.created_at") => "Created At",
        (Language::Zh, "tpl.updated_at") => "更新时间",
        (Language::En, "tpl.updated_at") => "Updated At",
        (Language::Zh, "tpl.active") => "活跃",
        (Language::En, "tpl.active") => "Active",
        (Language::Zh, "tpl.inactive") => "非活跃",
        (Language::En, "tpl.inactive") => "Inactive",
        (Language::Zh, "tpl.empty") => "暂无模板",
        (Language::En, "tpl.empty") => "No templates yet",
        (Language::Zh, "tpl.versions") => "版本",
        (Language::En, "tpl.versions") => "Versions",
        (Language::Zh, "tpl.versions_title") => "版本历史",
        (Language::En, "tpl.versions_title") => "Version History",
        (Language::Zh, "tpl.no_versions") => "暂无版本",
        (Language::En, "tpl.no_versions") => "No versions",
        (Language::Zh, "tpl.rollback") => "回滚",
        (Language::En, "tpl.rollback") => "Rollback",
        (Language::Zh, "tpl.rollback_title") => "回滚到版本",
        (Language::En, "tpl.rollback_title") => "Rollback to Version",
        (Language::Zh, "tpl.rollback_confirm") => "确定回滚到此版本？活跃版本将被替换。",
        (Language::En, "tpl.rollback_confirm") => {
            "Rollback to this version? The active version will be replaced."
        }
        (Language::Zh, "tpl.preview") => "预览",
        (Language::En, "tpl.preview") => "Preview",
        (Language::Zh, "tpl.preview_title") => "预览生成结果",
        (Language::En, "tpl.preview_title") => "Preview Generation",
        (Language::Zh, "tpl.generate") => "生成",
        (Language::En, "tpl.generate") => "Generate",
        (Language::Zh, "tpl.generate_title") => "生成订阅",
        (Language::En, "tpl.generate_title") => "Generate Subscription",
        (Language::Zh, "tpl.profile") => "目标格式",
        (Language::En, "tpl.profile") => "Profile",
        (Language::Zh, "tpl.mode") => "模式",
        (Language::En, "tpl.mode") => "Mode",
        (Language::Zh, "tpl.output") => "输出",
        (Language::En, "tpl.output") => "Output",
        (Language::Zh, "tpl.included") => "已包含节点",
        (Language::En, "tpl.included") => "Included",
        (Language::Zh, "tpl.excluded") => "已排除节点",
        (Language::En, "tpl.excluded") => "Excluded",
        (Language::Zh, "tpl.excluded_nodes") => "排除的节点（不兼容）",
        (Language::En, "tpl.excluded_nodes") => "Excluded nodes (incompatible)",
        (Language::Zh, "tpl.warnings") => "警告",
        (Language::En, "tpl.warnings") => "Warnings",
        (Language::Zh, "nav.users") => "用户",
        (Language::En, "nav.users") => "Users",
        (Language::Zh, "users.add") => "新建用户",
        (Language::En, "users.add") => "New User",
        (Language::Zh, "users.username") => "用户名",
        (Language::En, "users.username") => "Username",
        (Language::Zh, "users.password") => "密码",
        (Language::En, "users.password") => "Password",
        (Language::Zh, "users.role") => "角色",
        (Language::En, "users.role") => "Role",
        (Language::Zh, "users.2fa") => "2FA",
        (Language::En, "users.2fa") => "2FA",
        (Language::Zh, "users.enabled") => "已启用",
        (Language::En, "users.enabled") => "Enabled",
        (Language::Zh, "users.disabled") => "已禁用",
        (Language::En, "users.disabled") => "Disabled",
        (Language::Zh, "users.empty") => "暂无用户",
        (Language::En, "users.empty") => "No users",
        (Language::Zh, "users.last_login") => "最后登录",
        (Language::En, "users.last_login") => "Last Login",
        (Language::Zh, "users.disable") => "禁用",
        (Language::En, "users.disable") => "Disable",
        (Language::Zh, "users.disable_title") => "禁用用户",
        (Language::En, "users.disable_title") => "Disable User",
        (Language::Zh, "users.disable_confirm") => "确定禁用用户",
        (Language::En, "users.disable_confirm") => "Disable user",
        (Language::Zh, "users.force_logout") => "强制注销",
        (Language::En, "users.force_logout") => "Force Logout",
        (Language::Zh, "users.force_logout_title") => "强制注销",
        (Language::En, "users.force_logout_title") => "Force Logout",
        (Language::Zh, "users.force_logout_confirm") => "确定强制注销用户",
        (Language::En, "users.force_logout_confirm") => "Force logout user",
        (Language::Zh, "users.force_logout_done") => "已强制注销",
        (Language::En, "users.force_logout_done") => "Force logout done",
        (Language::Zh, "settings.2fa") => "两步验证",
        (Language::En, "settings.2fa") => "Two-Factor Authentication",
        (Language::Zh, "2fa.enabled_status") => "2FA 已启用",
        (Language::En, "2fa.enabled_status") => "2FA is enabled",
        (Language::Zh, "2fa.not_enabled") => "2FA 未启用。启用后登录需要验证码。",
        (Language::En, "2fa.not_enabled") => {
            "2FA is not enabled. Enabling requires a verification code on login."
        }
        (Language::Zh, "2fa.setup") => "启用 2FA",
        (Language::En, "2fa.setup") => "Enable 2FA",
        (Language::Zh, "2fa.setup_instructions") => "将密钥添加到验证器应用，然后输入 6 位验证码。",
        (Language::En, "2fa.setup_instructions") => {
            "Add the secret to your authenticator app, then enter the 6-digit code."
        }
        (Language::Zh, "2fa.secret") => "密钥（Base32）",
        (Language::En, "2fa.secret") => "Secret (Base32)",
        (Language::Zh, "2fa.otpauth_uri") => "otpauth URI",
        (Language::En, "2fa.otpauth_uri") => "otpauth URI",
        (Language::Zh, "2fa.recovery_warning") => "恢复码仅显示一次，请立即安全保存。",
        (Language::En, "2fa.recovery_warning") => {
            "Recovery codes are shown once. Save them securely now."
        }
        (Language::Zh, "2fa.disable") => "禁用 2FA",
        (Language::En, "2fa.disable") => "Disable 2FA",
        (Language::Zh, "2fa.regenerate") => "重新生成恢复码",
        (Language::En, "2fa.regenerate") => "Regenerate Recovery Codes",
        (Language::Zh, "2fa.password_required") => "请输入当前密码以确认操作。",
        (Language::En, "2fa.password_required") => "Enter your current password to confirm.",
        (Language::Zh, "nav.audit") => "审计日志",
        (Language::En, "nav.audit") => "Audit Log",
        (Language::Zh, "audit.action") => "操作",
        (Language::En, "audit.action") => "Action",
        (Language::Zh, "audit.actor") => "操作者",
        (Language::En, "audit.actor") => "Actor",
        (Language::Zh, "audit.all") => "全部",
        (Language::En, "audit.all") => "All",
        (Language::Zh, "audit.apply") => "筛选",
        (Language::En, "audit.apply") => "Apply",
        (Language::Zh, "audit.details") => "详情",
        (Language::En, "audit.details") => "Details",
        (Language::Zh, "audit.empty") => "暂无审计日志",
        (Language::En, "audit.empty") => "No audit log entries",
        (Language::Zh, "audit.load_more") => "加载更多",
        (Language::En, "audit.load_more") => "Load More",
        (Language::Zh, "audit.target") => "目标",
        (Language::En, "audit.target") => "Target",
        (Language::Zh, "audit.target_type") => "目标类型",
        (Language::En, "audit.target_type") => "Target Type",
        (Language::Zh, "audit.time") => "时间",
        (Language::En, "audit.time") => "Time",
        (_, _) => "",
    }
}

pub fn format_t(lang: Language, key: &str, n: usize) -> String {
    t(lang, key).replace("{n}", &n.to_string())
}
