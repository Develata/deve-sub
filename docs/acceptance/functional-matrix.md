# 并发功能验收矩阵

机器证据绑定在 `tests/acceptance/matrix.yaml`；此处解释测试维度及其限度。
主代理负责实现和真实执行，只读审查按每轮涉及的后端或 UI/验收边界复核。
范围是 M4/M5/M6/M7 中已复现的管理操作，以及 M10 的仪表盘呈现、日志查询、清理与回收。日志索引迁移和 Compose 轮转各有单独验收；本矩阵不执行远端发布。

## 执行与隔离

```sh
cargo build --locked -p deve-sub-cli --all-features --bin deve-sub
npm ci --prefix apps/web
npm run --prefix apps/web build:css
bash scripts/build-web-release.sh
cd tests/e2e
npm ci
DEVE_SUB_BINARY=../../target/debug/deve-sub npm run test:functional
```

配置 `functional.config.ts` 本地使用 4 workers、0 retries。CI 将 API、桌面、
移动端分为三个独立 lane，每个 runner 显式使用 2 workers；第四个 legacy lane
保留共享种子状态的串行执行及进程生命周期测试。所有 lane 都执行，
`fail-fast: false`，最多四个 runner 并发；任何失败或取消都阻断最终验收。
`cargo run --locked -p deve-sub-ci -- inventory` 校验这些 lane 及实际命令完整，
报告按 lane 独立命名，避免并发上传覆盖。每个测试独占服务进程、
临时数据库、密钥、管理员会话及回环端口；只有同一竞争用例内的并发请求共享
目标。借用已有 server-lifecycle 的启动检查、有限退出和 finally 清理。结果按
run UUID 和 test/project 分目录保留 JSON、失败 trace、截图及服务日志；fixture
凭据只用于隔离测试，不能用于真实部署或发布截图。

单请求 10 秒，浏览器动作 10 秒、导航 15 秒，单例 60 秒、整组 600 秒。
实际 Web Fetch 使用 30 秒 AbortSignal。并行运行不等于证明所有线程交错：
API 竞争用真实 Promise.all，链路用例重复 8 轮；源配置交错使用 Notify 屏障，
UI 乱序用受控响应释放顺序，不依赖固定 sleep。

共享导航助手在判断移动端侧栏是否展开前，等待响应式样式生效：未加载样式的
`aside` 默认可见，不能据此跳过 Menu 按钮。等待条件检查侧栏的布局状态，仍通过
真实按钮和导航项完成操作，不强制点击隐藏元素，也不放宽动作超时。

## 场景

API 行各运行一次；浏览器行在桌面 Chromium 与 Pixel 5 视口各运行一次，
当前清单共 111 项（15 API + 48 × 2 浏览器，可用 `test --list` 核对）。
清单数量不是单轮执行结果。每项检查最终状态或用户实际可执行的操作，不能只把
HTTP 请求发出当成通过。

| 场景标识 | 绑定 | 维度/操作 | 必须成立的结果 |
|---|---|---|---|
| FUNC-TAG-INPUT | NODE-005 | 空白、Unicode、重复成员、缺失引用 | 规范化正确，错误为 400/404，失败无部分写入 |
| FUNC-TAG-RACE | NODE-005 | 同节点并发添加，替换失败，移除，重复目标 | 保留并集；替换整批回滚；移除不动其他标签 |
| FUNC-TAG-IDENTITY | NODE-005 | 同名并发创建、重命名、删除与赋值竞争 | 同名仅一个成功；ID/成员保留；删除后无悬挂关系 |
| FUNC-CHAIN-RACE | NODE-017/018 | A→B 与 B→A 并发写入 | 一个成功、一个冲突，最终图无环 |
| FUNC-NODE-FILTER | NODE-004/006 | 并发启停与地区修改、筛选 | 两字段均保留；计数按唯一节点；筛选与有效值一致 |
| FUNC-IMPORT-RACE | NODE-001/003 | 四次同时导入同样节点 | 相同身份，池内数量不增殖，无 SQLite 517 错误 |
| FUNC-IMPORT-PENDING | NODE-001 | 导入挂起、重复提交、Escape、503 后重试 | 锁定草稿和取消；只发一次请求；失败保留输入，重试实际保存 |
| FUNC-IMPORT-RETURN | NODE-001/UI-010 | 成功后 Escape 返回 | 节点列表已刷新，焦点返回导入入口 |
| FUNC-IMPORT-LAYOUT | NODE-001/UI-009/010 | 390×420、空白内容、Tab 循环及 Escape | 面板不超出视口、错误可见、焦点留在窗口内并可返回 |
| FUNC-TAG-MODES | NODE-005 | Web 批量移除与空替换 | 移除保留其余标签，空替换清空 |
| FUNC-TAG-EDIT | NODE-005 | 打开已有成员并清空 | 预选与存储一致，清空真正持久化 |
| FUNC-TAG-MANAGE | NODE-005/UI-009 | 创建、改名/色标、批量添加、筛选、删除 | 列表与持久成员一致，色标可见，页面不横向溢出 |
| FUNC-CATEGORY-VISIBLE | NODE-005 | 多标签节点、空分类、未分类、搜索交集、重载与键盘切换 | 每个自定义分类直接可见，计数不受其他筛选影响，切换清除勾选 |
| FUNC-CATEGORY-LIFECYCLE | NODE-005 | 选中分类后改名、移除最后成员、删除分类 | 按ID保留当前分类，空分类仍可见，删除后回全部 |
| FUNC-CATEGORY-INLINE | NODE-005 | 节点标签弹窗新建后取消分配 | 空分类立即显示，节点未被赋值 |
| FUNC-CATEGORY-PAGES | NODE-005 | 分类成员在下一页、加载更多、刷新后释放旧页 | 目录完整，计数随加载更新，旧分页不能追加到刷新结果 |
| FUNC-CATEGORY-ORDER | NODE-005 | 旧目录成功/失败晚于新改名目录返回 | 新分类名与选中ID保留，旧错误不覆盖成功 |
| FUNC-CATEGORY-RECOVERY | NODE-005 | 首次目录失败、已有目录刷新失败、重试 | 节点可看，已有分类与选择不丢失，错误可恢复 |
| FUNC-CATEGORY-LAYOUT | NODE-005/UI-009 | 126字名称、18个空分类、桌面/手机、暗色、英文 | 名称可读，入口可达，44px触控高度，容器不横向溢出 |
| FUNC-CATEGORY-SELECTION | NODE-005 | 勾选后由另一请求移出分类，再刷新 | 当前分类仍选中，已移出节点不再是批量目标 |
| FUNC-CATEGORY-REFRESH-PAGE | NODE-005 | 勾选后续页节点，再刷新首批 | 已退出加载集的勾选被取消 |
| FUNC-CATEGORY-BATCH-ORDER | NODE-004/005 | A批量请求挂起，切到B并勾选，再释放A | A请求仅修改A，B的新勾选保留 |
| FUNC-CATEGORY-BATCH-RESELECT | NODE-004/005 | 批量等待中取消再勾选同一ID，对比无新操作 | 新意图保留；未改动的旧选择在成功后清空 |
| FUNC-CATEGORY-NODE-RECOVERY | NODE-005 | 下一页及刷新各失败一次，再重试 | 已加载行、勾选和重试入口保留，成功后错误清除 |
| FUNC-OVERRIDE | NODE-010 | 重开覆盖编辑器，只改名称 | 其他覆盖字段完整保留 |
| FUNC-TEMPLATE-ROLLBACK | GEN-004 | v2 回滚确认到 v1 | 实际 POST 成功，活动版本及内容恢复 |
| FUNC-SUB-QUOTA | OUT-016 | 非整数、负值、零、i64边界、清空额度 | 非法草稿保留且不发送；最大值精确存取；仅空白取消限制 |
| FUNC-FORM-PENDING | OUT-016/UI-010 | 用户及订阅表单挂起、取消/切换尝试、503后重试 | 等待期间不切换草稿，失败保留输入，重试真实保存 |
| FUNC-SUB-CREATE | OUT-016 | Web 默认表单创建订阅 | 201，返回链接可获取内容 |
| FUNC-DELIVERY-RETENTION | OUT-014 | 12个不同selector并发生成，共用模板；全部节点不可用后并发下载 | 每个订阅仍返回各自最后成功内容，不能被其他selector挤掉或串用 |
| FUNC-PAGINATION | SRC-001/GEN-001/OUT-016 | 源从 20 条增至 21 条，模板和订阅从 50 条增至 51 条，再核对订阅表单中的 100 和 101 个模板选项 | 填满末页时结束分页。后续记录可达，模板选项完整。读取 100 个模板用一次请求，读取 101 个用两次 |
| FUNC-SOURCE-FORM | SRC-001/UI-009/010 | 焦点循环、Enter/Escape、390×420视口、挂起保存与503后重试 | 焦点不逃逸、可取消并返回入口、等待不重复提交、填写保留、重试真实保存、改名省略URL而显式新地址才替换；移动端长URL不挤出操作、桌面保持多列 |
| FUNC-SOURCE-DELETE | SRC-001/UI-010 | 删除具体源，默认取消，再次确认 | 显示源名，取消未删除，确认后API返回404 |
| FUNC-SOURCE-JOBS | SRC-002/013 | A/B 同时刷新，A先成功、B后失败 | 忙碌状态独立，失败后列表和重试入口保留 |
| FUNC-REQUEST-TIMEOUT | UI-009 | 节点请求不返回 | 实际 AbortSignal 到期后显示错误，结束等待 |
| FUNC-LIST-ORDER | SRC-013 | 新列表成功后旧列表失败 | 旧错误不能隐藏当前数据 |
| FUNC-TEMPLATE-ORDER | GEN-003 | A加载挂起、关闭、B加载完成、再释放A | B编辑器及实际保存均保持B内容 |

`refresh_source/hardening.rs::reclaimed_refresh_failure_preserves_source_edits_and_current_policy`
另以可控屏障覆盖 SRC-005：回收旧任务租约后更新源名称/URL/周期和两种
keep_on_fail 策略，旧任务失败不能覆盖新字段或禁用源。有效刷新租约期间编辑返回
409；快照和任务完成状态同事务发布，配置更新清除旧 ETag。

## 前端状态与可达性补充（M4/M6/M10）

下列标识均为测试标题的首个符号；路径相对仓库根目录。它们补充现有 case 的
Web 证据，不改变 TRAFFIC-002 的历史查询语义或 OUT-016 的订阅管理语义。

| 测试入口 | 绑定 | 维度/操作 | 必须成立的结果 |
|---|---|---|---|
| `tests/e2e/functional/dashboard.ui.spec.ts::FUNC-DASHBOARD-STATES` | TRAFFIC-002/UI-009/010 | 两请求挂起，汇总 503、历史成功，再单独重试汇总 | 等待和错误不伪报零；成功历史保留；仅重试失败请求；真正零值显示 `0 B` |
| `tests/e2e/functional/dashboard.ui.spec.ts::FUNC-DASHBOARD-HISTORY` | TRAFFIC-002/UI-009 | 汇总成功，历史 503 后重试为空 | 错误与空历史提示分开，汇总值保留且不重复请求 |
| `tests/e2e/functional/dashboard.ui.spec.ts::FUNC-DASHBOARD-CHART` | TRAFFIC-002/UI-002/009 | 30 天受控值、中英文、浅深色主题、强调色覆盖 | 日期范围、UTC 日期表头、IEC 单位和文字图例可读，上传有纹理，每日数值表完整，页面无横向溢出，纵向滚动不超出可见内容/视口范围 |
| `tests/e2e/functional/subscription-actions.ui.spec.ts::FUNC-SUB-ACTIONS` | OUT-016/UI-009/010 | 常用动作、键盘展开、重生成和删除的取消/确认 | 44px 常用按钮在视口内，六个既有动作可达；取消不写入并恢复入口焦点；确认后真实链接/删除结果成立，焦点回到列表区域 |
| `tests/e2e/functional/subscription-actions.ui.spec.ts::FUNC-SUB-DIALOG` | OUT-016/UI-009/010 | 390×420，注入链接、summary、tabindex、可编辑与不可编辑内容及隐藏/禁用项 | 窗口有界，Tab/Shift+Tab 边界正确，禁用 fieldset、关闭 details、inert 与不可见内容不进入顺序，Escape 返回编辑入口 |
| `tests/e2e/functional/subscription-focus.ui.spec.ts::FUNC-SUB-COMPLETION` | OUT-016/UI-009/010 | 创建、轮转、临时链接各自挂起、503、键盘重试与复制；420px 高视口 | 等待、失败和一次性链接均接收窗口内焦点；草稿保留、键盘重试真实保存，链接可获取内容，复制值正确，关闭返回入口 |
| `tests/e2e/functional/subscription-template-catalog.ui.spec.ts::FUNC-SUB-TEMPLATE-EMPTY` | OUT-016 | 打开新建订阅时模板目录为空 | 提示先创建模板，保存不可用 |
| `tests/e2e/functional/subscription-template-catalog.ui.spec.ts::FUNC-SUB-TEMPLATE-RETRY` | OUT-016 | 首批模板成功，下一批延迟后返回 503，原地重试 | 完整目录就绪后才可提交，重试保留草稿，默认模板可实际保存 |
| `tests/e2e/functional/subscription-template-catalog.ui.spec.ts::FUNC-SUB-TEMPLATE-REOPEN` | OUT-016 | 首次加载中按 Escape，再打开新建订阅，最后返回旧响应 | 关闭恢复入口焦点，旧响应不改变新表单的选项和选中值 |
| `tests/e2e/functional/subscription-list-lifecycle.ui.spec.ts::FUNC-SUB-LIST-STALE` | OUT-016 | 旧分页请求挂起时保存编辑，分页到新列表后收到旧响应，新页返回 503 | 新列表可立即分页；旧响应无法追加记录或结束新请求；后续页失败保留记录并用原游标重试 |
| `tests/e2e/functional/subscription-list-lifecycle.ui.spec.ts::FUNC-SUB-LIST-RETRY` | OUT-016 | 编辑保存后延迟首屏重读，返回 503，用键盘重试并在等待时转移焦点，移动配置为 390×420 | 列表区域承接焦点，按 Tab 到重试；迟到响应不抢焦点，恢复后可按 Tab 到列表操作，编辑只提交一次 |
| `tests/e2e/functional/node-table.ui.spec.ts::FUNC-NODE-TABLE` | UI-008/009/010 | 真实导入 10,000 节点，首尾虚拟行、窄屏键盘滚动、行内操作与筛选。追加第 10,001 条并翻页 | 表格具备六列语义，含表头总数为 10,001、首末位置为 2/10,001。渲染不超过 24 行、元素少于 500。筛选后总数和位置更新，操作可达，页面无横向溢出。10,000 条时隐藏「加载更多」，加载第 10,001 条后结束分页 |
| `tests/e2e/functional/node-projection.ui.spec.ts::FUNC-NODE-PROJECTION-SOURCE` | NODE-004/005 | 列表换源和缩短、刷新 503 后沿非空 cursor 续页 | 已加载行和选择保留，失败不丢 cursor；索引位置变化后批量请求仍只包含当前匹配 ID |
| `tests/e2e/functional/node-projection.ui.spec.ts::FUNC-NODE-PROJECTION-CONTENT` | NODE-005 | 相同索引、相同分类统计，行内容变化且目录响应延迟 | 名称、状态、地区和标签即时更新；分类身份和目录更新独立，计数一致 |
| `tests/e2e/functional/node-projection.ui.spec.ts::FUNC-NODE-PROJECTION-SELECT-NOW` | UI-008/NODE-004 | 同一任务内输入再点击选择；选择 50 个已加载节点 | 批量请求使用点击时筛选结果；全选覆盖全部匹配节点，超过虚拟窗口的部分也包含 |
| `tests/e2e/functional/node-projection.ui.spec.ts::FUNC-NODE-PROJECTION-FILTERS` | NODE-004/005 | 空源后加载、Unicode 搜索、协议/分类/地区/状态交集 | 每个依赖更新结果；普通筛选保留显式选择，切换分类清空选择，统计基于全部已加载节点 |

功能投影见 [仪表盘流量](../features/dashboard.md) 与
[节点整理与管理操作](../features/node-organization.md)。

## 证据边界

标签、覆盖、分页、模板和订阅使用真实 CLI、REST、SQLite 与生产 WASM。
FUNC-SOURCE-JOBS 的刷新/任务传输被控制，用于 UI 状态验证；真实刷新失败和
并发配置保护由 Rust 集成测试补充。超时和乱序测试同样只控制传输，使用真实
页面代码。用户和订阅表单用受控 503 验证失败恢复，重试通过真实 API 保存。
订阅获取成功不等于已导入真实代理客户端。

仪表盘用例控制汇总和历史响应以复现等待、503、零值、空列表及固定图表数据，
执行的仍是生产 WASM。它们只证明状态与呈现；历史聚合和无记录日期补零继续由
TRAFFIC-002 的服务端测试证明。虚拟表格记录浏览器可访问性树，模态用例验证
真实键盘焦点与选择的 DOM 边界；没有运行真实读屏软件，不宣称 WCAG 认证。

分类分页用例用真实节点响应构造小页，专门验证 Web 的目录与分页边界；目录
仍由真实 API 提供。目录错误和乱序只控制传输。参考项目的展开分类入口予以
采用；拖拽重排和点击即自动勾选不在本次范围，Deve Sub 保持显式批量选择。

节点派生状态用例通过受控列表快照复现换源、相同索引内容更新和空源恢复，
使用真实节点身份检查提交的批量目标。SELECT-NOW 使用真实列表和批量接口；
同一页面任务内的相邻事件专门覆盖下次渲染前的窗口。它们验证状态一致性，
不代替服务端筛选或性能预算测试。

既有 Playwright 生命周期、鉴权、主题、键盘、移动端和 10,000 节点套件继续保留。
协议兼容、长时间 soak、Docker/arm64 和其他浏览器引擎不由本组测试代替。
最终执行结果记录在 [gates.md](gates.md)，不把历史 `pass` 当成本轮运行结果。


## 日志生命周期补充（M10）

| 场景标识 | 绑定 | 并发与边界 | 必须成立的结果 |
|---|---|---|---|
| audit001_ui_old_response_cannot_replace_new_filter | AUDIT-001 | 持有初次响应，先应用新筛选，再释放旧响应并等待渲染 | 新列表不被旧结果覆盖 |
| audit004_ui_preview_cancel_confirm_and_receipt | AUDIT-004 | 关闭自动回收，独立种入3条100天前事件；桌面与手机 | 预览不删除、取消不删除、改变范围使预览失效、确认后保留回执 |
| audit004_ui_concurrent_cleanup_requires_new_preview | AUDIT-004 | Web持有预览，另一个API客户端先清理 | Web收到409要求重新预览，只有一条回执 |
| audit005_runtime_retention_reclaims_only_expired_events | AUDIT-005 | 配置0、环境90，启动真实后台维护 | 环境覆盖生效，旧日志删除，当前登录记录保留 |
| log001_default_logs_correlate_results_and_redact_secrets | LOG-001、AUDIT-003 | 公开订阅200/304/404和节点/标签操作 | 关联ID可查，状态/耗时可见，秘密、查询、Cookie和ANSI不入日志 |

存储集成测试另外覆盖501条探针与500条删除上限、并发确认+25次当前写入、
回执插入故障回滚、锁等待取消后重试、排他时间边界、0禁用、索引查询计划和迁移备份恢复。
CLI回归注入审计回执故障，确认过期outbox仍回收。Docker实测以独立标签标记容器，
无网络/端口/磁盘挂载，镜像声明卷替换为tmpfs防止匿名卷遗留，写入45000条合成记录验证轮转，最后只删除本次容器。


## 订阅模板补充（M5/M6）

| 场景标识 | 绑定 | 并发与边界 | 必须成立的结果 |
|---|---|---|---|
| FUNC-CLASH-ROUNDTRIP | GEN-001/002/015/016 | 原生配置保存、预览、生成、错误编辑 | 原文保留，预览等于生成，错误不增加版本、不替换产物 |
| FUNC-CLASH-FIDELITY | GEN-002/016 | DNS policy顺序、规则集、逻辑规则、节点重名 | 映射顺序保留，输出名称唯一且稳定 |
| FUNC-CLASH-VALIDATION | GEN-002/015 | 并发提交非法规则、生成时节点失效 | 无部分模板或错误产物，报告不可用成员 |
| FUNC-TEMPLATE-VERSION | GEN-003/004 | v2→v1→再次保存 | 新编号为v3，历史保留 |
| FUNC-TEMPLATE-CONCURRENT | GEN-003/004 | 12次并发保存，8次保存/回滚交错 | 每次成功保存独立编号，活动指针和唯一活动行一致 |
| FUNC-TEMPLATE-PIN | GEN-015/OUT-014 | pin1与跟随v2交替生成、节点全部失效 | 回退各自成功内容；引用删除返回409 |
| FUNC-CLASH-EDITOR | GEN-001/016 | Web默认示例、新建、预览、重开、改profile | 无V3外壳也能生成；失败后不保留旧结果 |
| FUNC-TEMPLATE-HISTORY | GEN-003/004 | 并发创建101版、回滚v1、分页、再编辑 | 老版本可达，保存为v102 |
| FUNC-TEMPLATE-DIALOG | GEN-003/016 | A请求延迟→关闭→打开B→释放A | 历史与预览不串模板，B可正常继续操作 |

Rust另覆盖 YAML 解码预算、重复键、custom tag、merge保序，以及持有删除写锁
时发起回滚的受控交错。真实客户端检查运行：

```sh
PATH=/path/to/validators:$PATH cargo test --locked -p deve-sub-emitter \
  --test out001_mihomo_check out001_native_routing_templates_pass_mihomo -- --ignored
```

该检查使用默认示例和本地file规则集fixture，不访问外部规则提供方。只证明
仓库固定Mihomo版本对这些配置的接受，不覆盖所有新版本选项和实际代理连通性。
