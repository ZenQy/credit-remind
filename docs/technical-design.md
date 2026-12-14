# 技术方案

## 架构总览

```text
浏览器（PC / 移动端）
        │  HTTPS / HTTP + Cookie Session
        ▼
┌─────────────────────────────┐
│  前端：Vue 3 + Vite + TS     │  静态资源由后端托管
└──────────────┬──────────────┘
               │ RESTful JSON API
               ▼
┌─────────────────────────────┐
│  后端：Rust + Axum           │
│  ├─ HTTP API（axum + serde） │
│  ├─ 鉴权（session cookie）   │
│  ├─ 调度器（tokio 后台任务）  │
│  └─ 推送客户端（reqwest）    │
└──────────────┬──────────────┘
               ▼
        SQLite（sqlx）
```

前后端同仓库，前端构建产物由后端静态托管，单一服务进程即可运行。

## 技术选型

| 层次 | 选型 | 理由 |
| --- | --- | --- |
| Web 框架 | **Axum** | Tokio 原生、高性能、中间件生态成熟，类型安全 |
| 异步运行时 | **Tokio** | Rust 事实标准 |
| 数据库 | **SQLite + sqlx** | 零外部依赖、单文件备份，适合单用户轻量服务 |
| HTTP 客户端 | **reqwest** | 推送渠道 POST 调用 |
| 序列化 | **serde / serde_json** | API 与 JSON 渠道数据 |
| 密码哈希 | **argon2** | 现代抗暴力破解 |
| 前端框架 | **Vue 3 + Vite + TypeScript** | 轻量、上手快、生态好，适合此类管理型单页应用 |
| 前端状态 | **Pinia** | Vue 3 官方推荐状态管理 |
| 前端样式 | 原生 CSS + 液态玻璃组件 | 玻璃拟态依赖 `backbox-filter`、渐变、半透明，框架类库反而不灵活 |

不引入 ORM，sqlx 编译期 SQL 校验 + 手写 SQL，保证数据层可控。

## 项目结构

```text
.
├── Cargo.toml                 # 后端 crate
├── src/
│   ├── main.rs                 # 启动：初始化 DB、首次随机密码、挂载路由、启动调度器
│   ├── config.rs              # 配置（端口、DB 路径、日志）
│   ├── db.rs                  # 连接池、迁移
│   ├── models.rs              # 数据模型与校验
│   ├── auth.rs                # session 签发/校验、密码哈希与修改
│   ├── api/
│   │   ├── mod.rs             # 路由汇总
│   │   ├── cards.rs           # 信用卡 CRUD
│   │   ├── channels.rs        # 推送渠道 CRUD
│   │   └── settings.rs        # 修改密码、当前用户信息
│   ├── scheduler.rs           # 提醒调度后台任务
│   ├── pusher.rs              # 渠道推送（JSON / form、占位符替换）
│   └── error.rs               # 统一错误类型 → HTTP 状态码
├── migrations/                 # SQL 迁移脚本
├── frontend/                  # Vue 3 工程
│   ├── src/
│   │   ├── api/               # 后端 API 封装
│   │   ├── stores/            # Pinia：auth / cards / channels
│   │   ├── views/             # 登录、信用卡、渠道、设置
│   │   └── components/        # 玻璃卡片、表单等可复用组件
│   └── vite.config.ts         # dev 代理到后端，build 输出到后端 static 目录
└── tests/
    ├── backend/               # Rust 集成测试（API + 调度 + 推送）
    └── frontend/              # Vitest 单元测试
```

## 数据模型

```sql
-- 信用卡
CREATE TABLE cards (
  id                INTEGER PRIMARY KEY AUTOINCREMENT,
  bank              TEXT    NOT NULL,          -- 所属银行
  limit             REAL    NOT NULL,          -- 额度
  billing_day       INTEGER NOT NULL,          -- 账单日 1-31
  due_day_type      TEXT    NOT NULL,          -- 'fixed' | 'after_billing'
  due_day_value     INTEGER NOT NULL,          -- fixed: 每月几日; after_billing: 账单日后 N 天
  annual_fee        REAL    NOT NULL DEFAULT 0,-- 年费
  annual_fee_month  INTEGER NOT NULL,          -- 年费月
  annual_fee_day    INTEGER NOT NULL,          -- 年费日
  due_remind        TEXT,                     -- JSON: {advance_days, hh:mm, channel_id}
  fee_remind        TEXT,                     -- JSON: {advance_days, hh:mm, channel_id}
  created_at        TEXT    NOT NULL,
  updated_at        TEXT    NOT NULL
);

-- 推送渠道
CREATE TABLE channels (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  name        TEXT    NOT NULL,
  url         TEXT    NOT NULL,
  content_type TEXT   NOT NULL,               -- 'json' | 'form'
  post_data   TEXT    NOT NULL,               -- 模板，含 {bank} 占位符
  created_at  TEXT    NOT NULL,
  updated_at  TEXT    NOT NULL
);

-- 登录会话（内存态亦可；持久化更简单：直接签发签名 cookie）
```

**还款日计算**：
- `fixed`：每月 `due_day_value` 日（该月无此日则取月末）
- `after_billing`：账单日 + N 天，跨月自动折算

**提醒时间点计算**：以目标日（还款日/年费日）减去 `advance_days` 得到提醒日，叠加设定 `hh:mm`，精确到分钟。

## API 设计

统一前缀 `/api`，除登录外均需 session cookie；未认证返回 `401`，前端拦截后跳转登录页。

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| POST | `/api/auth/login` | body: `{password}` → 签发 cookie |
| POST | `/api/auth/logout` | 清除 cookie |
| GET | `/api/auth/me` | 当前会话状态（前端首屏判断登录态） |
| POST | `/api/settings/password` | body: `{old, new}` 修改密码 |
| GET/POST | `/api/cards` | 列表 / 创建 |
| GET/PUT/DELETE | `/api/cards/:id` | 单卡详情 / 更新 / 删除 |
| GET/POST | `/api/channels` | 列表 / 创建 |
| GET/PUT/DELETE | `/api/channels/:id` | 单渠道详情 / 更新 / 删除 |
| POST | `/api/channels/:id/test` | 发送测试推送（便于配置渠道时验证） |

**校验规则**（后端强制）：
- `billing_day`、`due_day_value`、`annual_fee_month/day` 范围 1–31/1–12
- `advance_days` ∈ [0, 31]，时间格式 `HH:MM`
- `content_type` 仅允许 `json` / `form`
- 创建/更新信用卡时引用的 `channel_id` 必须存在，否则 400

## 鉴权设计

- 首次启动：`cards` 表为空且未设置密码时，随机生成 16 位密码，`tracing` 打印一次（INFO 级），同时写入 DB（argon2 哈希）
- 登录成功：签发 HMAC 签名的 session cookie（内含过期时间），HttpOnly + SameSite=Lax
- 修改密码：校验旧密码 → 更新哈希 → 现有会话失效需重新登录（可选，第一版保持会话有效）

## 推送与占位符

- 占位符语法：`{bank}`（如模板 `{"bank":"{bank}","amount":...}`）
- 发送前将 `{bank}` 替换为该卡 `bank` 字段值
- `json`：模板整体作为 JSON body；`form`：模板解析为键值对后 urlencode
- 推送失败：记录错误日志，不重试（第一版），前端可通过 `/test` 接口手动验证渠道可用性

## 调度器

- 启动时注册 tokio 后台任务，每 **60 秒** tick 一次
- 每次 tick：扫描所有卡片，计算「当前时刻」应触发的提醒（还款提醒、年费提醒各一）
- 去重：同一条提醒同一天只推一次（内存记录已推送的 `card_id + 类型 + 日期`，重启后重新计算，可能重复推送一次，可接受）
- 时间精度：分钟级，tick 间隔 60s 足够

## 前端设计

- **液态玻璃风格**：半透明卡片（`background: rgba(255,255,255,0.6~0.7)`）+ `backdrop-filter: blur(20px) saturate(180%)` + 细边框（`1px solid rgba(255,255,255,0.4)`）+ 柔和阴影 + 渐变背景（浅色为主，移动端深色模式适配 `prefers-color-scheme`）
- **响应式**：移动优先，断点 `768px`，PC 多列网格、移动单列
- **路由**：`/login`、`/cards`、`/channels`、`/settings`，未登录统一重定向 `/login`
- **表单交互**：还款日两种模式用单选切换动态显隐对应输入框；提醒配置支持「0-N 天 + HH:MM + 渠道下拉」

## 测试策略

- **后端**（Rust 集成测试，`cargo test`）：
  - 密码：首次生成、错误密码 401、修改密码
  - 卡片 CRUD + 字段校验（非法日期、未知渠道引用 400）
  - 还款日计算：fixed / after_billing 边界（月末、跨月）
  - 提醒调度：用可注入时钟验证触发时刻、去重
  - 推送：mock HTTP server 验证 JSON/form body 与 `{bank}` 替换
- **前端**（Vitest）：
  - API 封装、Pinia store、还款日模式切换组件逻辑

## 部署

- 单一二进制 + SQLite 文件 + 前端静态资源
- Docker：`debian/slim` + `cargo build --release`，暴露 80/443 端口
- 配置通过环境变量：`PORT`、`DATABASE_PATH`、`STATIC_DIR`

---

请确认技术方案，确认后我开始编写代码。
