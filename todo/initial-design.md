# Galgame Language Assistant 初期设计与实施计划

> **For implementation agents:** 实施前加载仓库共享的 `test-driven-development` skill；按阶段执行，每个阶段结束后用真实工具输出验证。未经用户确认，不跨越 Spike 直接开发完整产品。

**Goal:** 构建一个 Linux 优先、核心可移植的 Galgame 日语学习助手：自动从游戏窗口获取日文文本，本地拆词、查词与振假名，收藏生词并用 FSRS 复习，同时可选调用 OpenAI-compatible API 做结构化翻译与语法解释。

**Architecture:** Flutter/Dart 负责跨平台 UI，Rust 以内嵌库形式负责领域核心、OCR/NLP 管线、SQLite、FSRS 和 AI 编排；Linux 平台适配层通过 XDG Desktop Portal + PipeWire 捕获 Steam/Proton 游戏窗口。所有外部能力先以内部接口隔离，MVP 不加载第三方可执行插件。

**Tech Stack:** Flutter/Dart、Rust、flutter_rust_bridge、XDG Desktop Portal、PipeWire、ONNX Runtime、SQLite、FSRS、OpenAI-compatible HTTP API。

---

## 1. 已确认的产品决策

### 1.1 平台与样板

- 首发与唯一承诺环境：Ubuntu 26.04 LTS、GNOME Wayland。
- 首个样板游戏：Steam/Proton 下的《Fate/stay night REMASTERED》（Steam App ID `2396980`）。
- Windows、Android 暂不提供可运行版本，但核心数据模型和 UI 组件不得绑定 Linux 概念。
- Android 最终功能范围以后决定；MVP 不实现 MediaProjection、悬浮窗或跨应用 OCR。
- 游戏首版要求窗口化或无边框窗口模式。
- 首版只提供源码构建。
- 阅读 UI 使用独立、可调整大小的 floating side-panel window；MVP 不保证 always-on-top。用户可自行使用 GNOME window management，程序控制置顶、XWayland 专用路径和 GNOME Shell extension 留待 post-MVP。
- Phase 0 使用工作标识：产品显示名 `GLA`、Dart package `gla_app`、Linux executable `gla`、Linux application ID `dev.gla.GLA`、Rust FFI crate `gla-ffi`。正式发布前如需改名，使用独立 migration 处理。

### 1.2 文本捕获

- 通用性优先，因此 OCR 是主路径；文本 Hook 后置。
- 用户开始学习会话时，通过 ScreenCast Portal 选择游戏窗口。
- 用户首次框选对话框区域；区域使用相对坐标保存到游戏配置档。
- 软件监测区域变化，等待文本稳定后自动 OCR。
- 提供 GlobalShortcuts Portal 全局热键进行手动重识别；不支持 Portal 的环境退化为应用内按钮。
- 不持续识别整个屏幕。
- 阅读历史保存文本和元信息；临时截图 OCR 完成后删除，只有收藏或明确标记时永久保存截图。

### 1.3 OCR 策略

- 本地 OCR 默认运行，CPU 路径必须可用；GPU/NPU 只作可选加速。
- OCR 引擎以内部接口隔离，可选择不同模型和预处理方案。
- 低置信度结果明确标记；不得静默“纠正”为看似合理的句子。
- 用户可编辑 OCR 结果；原始文本与修正文同时保留，后续分词、AI 和卡片基于修正文重新计算。
- MVP 不实现 cloud visual OCR review；AI 只接收文本，截图永不上传。多模态复核留待 post-MVP 独立评估。
- 样板游戏建立人工真值数据集；候选硬门槛为 content CER ≤ 1%、content-exact 整句准确率 ≥ 90%。Content CER 使用 holdout 语料级 micro CER；整句准确率使用人工冻结的 sentence boundaries，并在整帧 content sequence alignment 后按句统计。标点不进入这两个 content gate，但按 versioned punctuation classes 独立计算 micro F1，放宽后的辅助门槛为 ≥ 80%；`ー` 是内容字符，不得按标点豁免。完整冻结规则见 `docs/ocr-spike-phase1b-r-protocol.md`。未知游戏不承诺统一准确率，只透明报告置信度和兼容情况。
- 从稳定帧到 OCR、分词和振假名显示的长期 CPU-only 目标为 warmed P95 ≤ 1.5 秒；AI 延迟单独计算。首个可复核 reference machine 是 Intel Core i7-12700F（12 cores / 20 threads），结果不得泛化为所有“普通 CPU”。

### 1.4 日语学习能力

- 本地分词、振假名和词典查询为基础能力；API 不可用时仍能工作。
- 阅读侧边栏默认显示汉字振假名，可全局一键隐藏。
- 复习卡正面默认隐藏读音，答案面显示。
- 用户点击词语查看释义，再明确点击收藏；不自动把查过的词全部做成卡。
- 收藏时自动保存词元、读音、所选义项、原句、游戏、说话人（若有）和裁剪截图。
- 同一“词元 + 读音 + 义项”默认只有一张主卡，不同场景追加为多个例句；不同读音或义项可拆分。
- 默认只生成“日文词语/原句 → 读音与释义”识别卡；其他卡型后置或由用户选择启用。
- 音频和 TTS 后置，但数据模型预留附件字段。

### 1.5 词典

- 支持多个词典同时启用、排序和按语言筛选。
- 目标释义语言包括中文、英文、日文。
- MVP release gate 是至少一个经过完整 license/quality audit 的日中 production dictionary dataset，必须可由项目合法 bundled 或按需下载，并真实通过安装、索引、查询、升级和 attribution 测试。用户自行导入或仅用自制 fixture 不得替代该 gate。
- 英文、日文释义保留 schema、导入、查询与 UI capability，但 production datasets 延后，不阻塞首版。
- 内置或下载的数据必须允许合法再分发；来源、版本和许可证独立记录。
- 支持导入 Yomitan 风格词典，但导入器只兼容数据格式，不复制 Yomitan GPL 代码。
- AI 解释必须与词典原文分开标记。
- 卡片保存释义快照，避免词典更新或删除后破坏旧卡。

### 1.6 复习

- 本地 SQLite 是唯一事实来源。
- 使用 FSRS 调度。
- 评分采用 Again / Hard / Good / Easy 四档，并显示预计下次复习时间。
- 新卡上限和每日复习上限可配置。
- 首版不实现 Anki 导出或双向同步；后续考虑 APKG/CSV 导出。

### 1.7 AI

- 首版只实现 OpenAI-compatible Provider：Base URL、模型名、API Key 和能力开关均可配置。
- API Key 存系统密钥环，不进入 SQLite、日志、备份或诊断包。
- 默认不自动调用 AI；用户可用按钮或全局热键调用。
- 设置中可开启自动模式。
- 用户可设置每个学习会话的 token cap，防止自动模式失控；达到 cap 后停止自动调用，手动调用也必须先显式提高 cap。
- 每次请求记录 input/output token、当前会话累计和全部历史累计。Provider 返回 usage 时标记为 `reported`；否则使用统一近似算法并标记为 `estimated`。
- Token 记录必须包含 Provider、模型和 estimator/version；不同 Provider 的 token 口径只作近似观察，不伪装成精确可比。
- 金额、currency、模型单价、账单对账和 monetary hard cap 全部留待 post-MVP。
- AI 请求默认只包含当前用户确认过的修正文。最近上下文、游戏名、说话人和术语表分别 opt-in；截图永不发送。
- 首次使用每个 Provider 时展示 endpoint、可能发送的字段和本地保存策略。Manual mode 发送前可查看 payload preview；auto mode 必须单独明确启用，并只沿用用户确认过的字段范围。
- 默认输出中文，目标语言可切换并分别缓存。
- 返回值使用版本化 JSON Schema：整句翻译、分段对应、语法点、歧义/不确定性、专有名词备注。
- Provider 不支持原生 Structured Outputs 时，退化为“JSON 指令 + 客户端 Schema 校验 + 有限重试”，并允许查看失败的原始响应。
- 缓存键至少包含：规范化原文、上下文摘要哈希、游戏元信息哈希、目标语言、Provider、模型、提示词版本、Schema 版本。

### 1.8 数据、隐私与发布

- 本地优先；首版无账号、服务端或云同步。
- SQLite 使用 WAL；通过 SQLite Backup API 生成轮换备份，不直接复制活动数据库。
- 提供版本化归档的手动导入/导出，包含数据库、收藏截图、个人词典、游戏配置和 manifest。
- 自动轮换备份保存在 user-private XDG 目录，目录权限 `0700`、文件权限 `0600`。手动 export 在 MVP 中不加密，导出前必须提示可能包含台词、截图和学习记录；使用安全临时文件、原子写入和完整性 checksum。API Key 与 keyring secret 永不进入任何备份。
- 存储遵循 XDG Base Directory：`$XDG_CONFIG_HOME/gla/` 放非敏感设置与 game profiles；`$XDG_DATA_HOME/gla/` 放 SQLite、收藏截图、个人词典和下载的 models/dictionaries/manifests；`$XDG_STATE_HOME/gla/` 放日志、诊断状态和自动备份；`$XDG_CACHE_HOME/gla/` 放可删除重建的缓存与临时 OCR 数据；`$XDG_RUNTIME_DIR/gla/` 放当前 session 的临时 IPC/runtime files。手动 export 由用户选路径，API Key 只在 keyring。
- 所有 XDG 路径和标准 fallback 由单一 Rust path service 解析；Dart 不自行拼接持久化路径。
- 默认零遥测。
- 用户主动导出诊断包；默认剔除 API Key、台词、截图和词典正文。
- 项目自有代码与文档采用 MIT。第三方依赖、模型、数据、fixture 和 skill 保留各自许可证与署名要求，不因主项目许可证而改变。
- UI 首版为简体中文，但从第一天使用 Flutter 本地化资源；词典语言独立于 UI 语言。
- 模型与词典按需下载，显示大小、版本、来源和许可证，校验 SHA-256；支持离线导入。

## 2. MVP 明确排除项

以下能力不得在 MVP 中以“顺手做一下”为由加入：

- 文本 Hook、Wine 内存读取、Textractor 集成。
- 游戏内透明 Overlay。
- Windows/Android 可运行版本。
- 云同步、账号系统、服务端。
- Anki 导出或双向同步。
- 游戏原声音频截取、TTS。
- 在线游戏配置社区。
- 第三方动态库、脚本或独立进程插件系统。
- Flatpak、AppImage、deb/rpm 安装包。
- 对 Ubuntu 26.04 + GNOME Wayland 以外环境作首版支持承诺。
- 程序保证 always-on-top、为置顶强制 XWayland 或安装 GNOME Shell extension。
- Cloud visual OCR review、截图上传和多模态 Provider capability。
- Password-encrypted backup/export；在完成独立格式与密码恢复设计前不得自创加密方案。
- 项目提供的英文、日文 production dictionary datasets；MVP 先解决中文，仍保留相应导入与显示 capability。

## 3. 推荐技术架构

### 3.1 分层

```text
┌──────────────── Flutter / Dart ────────────────┐
│ Side Panel │ Review UI │ Settings │ Model UI  │
│ Riverpod state │ l10n │ keyboard/button UX    │
└──────────────────────┬─────────────────────────┘
                       │ generated FFI API
                 flutter_rust_bridge
                       │
┌──────────────────────▼──── Rust Core ──────────┐
│ Application services / task orchestration      │
│ Capture contracts │ OCR pipeline │ NLP         │
│ Dictionary index │ Vocabulary │ FSRS           │
│ AI gateway + budget │ SQLite repositories      │
│ Backup/import/export │ diagnostics/redaction   │
└───────────────┬──────────────────┬──────────────┘
                │                  │
┌───────────────▼────────┐  ┌──────▼─────────────┐
│ Linux platform adapter │  │ External resources │
│ ashpd / Portal         │  │ ONNX models        │
│ PipeWire frames        │  │ dictionaries       │
│ GlobalShortcuts        │  │ OpenAI-compatible  │
│ Secret Service/keyring │  │ API                │
└────────────────────────┘  └────────────────────┘
```

### 3.2 语言职责

**Dart/Flutter 负责：**

- 窗口布局、侧边栏、复习页、设置页、模型/词典管理 UI。
- UI 状态与异步任务展示。
- 本地化和无障碍标签。
- 不直接操作数据库，不持有 API Key，不实现 OCR/NLP 业务规则。

**Rust 负责：**

- 捕获会话状态机和平台能力抽象。
- 图像变化检测、稳定判断、预处理和 OCR 调度。
- 日语分词、读音、振假名对齐和个人词典覆盖。
- 词典导入、索引和查询。
- SQLite schema、迁移、事务和备份。
- 词汇去重、例句关联、FSRS 调度和复习日志。
- AI 请求构建、Schema 校验、缓存、重试、token 估算、会话 cap 与累计统计。
- 日志脱敏、诊断包 manifest。

### 3.3 并发模型

- Flutter 主 isolate 只做 UI。
- Rust 暴露异步命令和事件流；不得在 FFI 调用线程执行长时间推理。
- 使用有界任务队列，至少区分：捕获帧、OCR、NLP、数据库写入、AI 网络请求。
- 每个捕获会话只允许一个“当前句”OCR 任务；新稳定帧可取消尚未开始的旧任务，已完成结果用 generation ID 丢弃过时输出。
- SQLite 由专用 worker 串行写入；读请求可通过受控连接执行。
- OCR 与 AI 分开限流；AI 自动模式不得因快速翻页形成无界队列。

## 4. 核心接口草案

以下是概念接口，Spike 后再锁定具体 Rust 签名。

```rust
pub trait CaptureBackend: Send {
    fn capabilities(&self) -> CaptureCapabilities;
    async fn start(&mut self, request: CaptureRequest) -> Result<CaptureSession>;
    async fn stop(&mut self) -> Result<()>;
}

pub trait OcrEngine: Send + Sync {
    fn descriptor(&self) -> OcrEngineDescriptor;
    async fn recognize(&self, image: &ImageFrame, options: &OcrOptions)
        -> Result<OcrResult>;
}

pub trait JapaneseAnalyzer: Send + Sync {
    fn analyze(&self, text: &str) -> Result<AnalyzedSentence>;
}

pub trait DictionarySource: Send + Sync {
    fn metadata(&self) -> DictionaryMetadata;
    fn lookup(&self, query: &DictionaryQuery) -> Result<Vec<DictionaryEntry>>;
}

pub trait AiProvider: Send + Sync {
    fn capabilities(&self) -> AiCapabilities;
    async fn analyze(&self, request: AiAnalysisRequest) -> Result<AiAnalysisResponse>;
}
```

MVP 只在编译期注册实现；这些 trait 不是稳定公共插件 ABI。

## 5. 捕获与 OCR 状态机

```text
Idle
  └─ start session
SelectingSource (Portal dialog)
  └─ PipeWire node + optional restore token
SelectingRegion
  └─ normalized crop saved in GameProfile
Monitoring
  ├─ no meaningful change → remain
  └─ meaningful change → Stabilizing
Stabilizing
  ├─ changed again → reset timer
  └─ stable threshold reached → Recognizing
Recognizing
  ├─ stale generation → discard
  ├─ low confidence → PresentLowConfidence
  └─ accepted → AnalyzeLocally
AnalyzeLocally
  └─ Present
Present
  ├─ user correction → Reanalyze + persist correction
  ├─ manual AI → BudgetGate → AI
  ├─ collect word → Vocabulary service
  └─ next frame change → Stabilizing
```

### 建议的变化检测步骤

1. 只裁剪配置档中的对话区域。
2. 降采样为灰度小图。
3. 使用轻量差异指标过滤无变化帧；具体选择在 Spike 比较绝对差、感知哈希和 SSIM。
4. 变化后等待区域连续稳定若干采样周期。
5. 对稳定帧做预处理候选：原图、放大、灰度/对比度、颜色遮罩、二值化。
6. OCR 适配器返回文本、整体置信度、可选字符/行置信度、耗时和模型版本。
7. 用文本规范化哈希和短时间窗口去重，但不把相隔很久出现的相同台词从阅读历史中删除。

所有阈值存入 `GameProfile`，而不是硬编码 Fate 专用条件。

## 6. 日语分析与振假名

### 6.1 输出模型

每个 token 至少包含：

```rust
pub struct JapaneseToken {
    pub surface: String,
    pub lemma: String,
    pub reading_katakana: Option<String>,
    pub reading_hiragana: Option<String>,
    pub part_of_speech: Vec<String>,
    pub conjugation: Option<String>,
    pub source_range_utf8: TextRange,
    pub furigana_segments: Vec<FuriganaSegment>,
}
```

### 6.2 振假名规则

- 先取形态分析器读音，再做 surface 与 reading 的字符对齐。
- 已经是平假名/片假名的部分不重复标注。
- 汉字连续段用 Ruby 显示读音。
- 对无法唯一对齐的词标记 `alignment_uncertain`，允许用户修正。
- 用户修正进入个人读音词典，优先级高于系统分析结果。
- Unicode 范围必须以 UTF-8 字节范围或明确的 scalar index 表示，Dart/Rust 两端不得混用索引语义。

### 6.3 分词器候选

在 Spike 中比较而不是现在锁死：

- `vibrato` + 合法可分发的 MeCab/UniDic 系词典。
- `lindera` + 对应日文词典。

比较指标：词元、读音、活用信息、专有名词行为、Rust/Android 可编译性、模型大小、许可证、加载时间和句级耗时。

## 7. 词典架构

### 7.1 规范化模型

```text
Dictionary
- id, title, revision, source_url
- source_language, target_languages[]
- license_id, license_text_path, attribution
- format, checksum, enabled, priority

DictionaryEntry
- dictionary_id, entry_key
- headwords[]
- readings[]
- senses[]
- tags[], frequencies[], pitch_accents[]
- raw_payload (optional, versioned)
```

查询先按 surface、lemma、reading 建候选，再按用户词典优先级合并展示；不得丢失词典归属。

### 7.2 初筛结果（不是最终许可证批准）

- PaddleOCR 源码仓库：Apache-2.0；模型权重仍需逐个读取模型卡和下载条款。
- `manga-ocr` 源码仓库：Apache-2.0；仍需确认具体 Hugging Face 权重和依赖数据的条款。
- `ort`：GitHub API 报告 Apache-2.0。
- `ashpd`：MIT。
- `flutter_rust_bridge`：MIT。
- `vibrato`：GitHub API 报告 Apache-2.0。
- `lindera`：GitHub API 报告 MIT。
- `fsrs-rs`：BSD-3-Clause。
- JMdict/JMnedict/KANJIDIC 发布数据：候选为 CC BY-SA 4.0，采用前必须保存官方许可文本和署名要求。
- Jitendex：官方搜索结果标注 CC BY-SA 4.0，可作为英文候选。
- Yomitan 主项目为 GPL-3.0；`yomitan-import` GitHub API 报告 MIT。MVP 应自行实现格式读取或研究 MIT 导入器，禁止复制 GPL 主项目代码进入可能采用宽松许可证的核心。
- 中文释义和日文释义词典尚未批准候选；必须先核验内容权利与再分发条件，不得抓取商业词典。

### 7.3 模型/词典包 manifest

每个资源包必须包含：

```json
{
  "schema_version": 1,
  "id": "resource-id",
  "kind": "ocr-model-or-dictionary",
  "version": "upstream-version",
  "source_url": "https://...",
  "license": "SPDX-or-custom",
  "license_files": ["LICENSE"],
  "sha256": "...",
  "files": [],
  "runtime_requirements": {}
}
```

安装时校验路径穿越、解压大小、文件数量和 SHA-256。

## 8. 数据模型草案

建议 SQLite 主表：

- `schema_migrations`
- `games`
- `game_profiles`
- `capture_sessions`
- `utterances`
- `utterance_revisions`
- `analysis_runs`
- `tokens`
- `dictionaries`
- `dictionary_entries`（或每词典独立索引库）
- `lexeme_notes`
- `lexeme_senses`
- `examples`
- `media_assets`
- `cards`
- `review_states`
- `review_logs`
- `ai_providers`（不含密钥）
- `ai_requests`
- `ai_usage_ledger`
- `ai_cache`
- `resource_packages`
- `user_reading_overrides`

### 8.1 关键约束

- `utterances` 保存 OCR 原文，`utterance_revisions` 保存用户修正文和修订原因。
- 所有派生分析记录输入 revision ID、引擎/模型版本与配置哈希。
- `lexeme_notes` 不直接等同 tokenizer token；用户可以修正词元和义项。
- `examples` 是词汇笔记与台词的多对多关系。
- `cards` 与 `lexeme_notes` 分离，未来一个笔记可生成多卡型。
- `review_logs` 只追加不修改；`review_states` 保存当前调度快照。
- AI usage 区分 Provider-reported 与 locally-estimated token，并记录 Provider、模型和 estimator/version；维护 request、session 与 lifetime totals。
- 截图以内容哈希命名并由 `media_assets` 引用；无引用时可安全回收。

## 9. AI JSON Schema 草案

```json
{
  "schema_version": 1,
  "source_language": "ja",
  "target_language": "zh-CN",
  "translation": "...",
  "segments": [
    {
      "source": "...",
      "translation": "...",
      "grammar_role": "..."
    }
  ],
  "grammar_points": [
    {
      "pattern": "...",
      "explanation": "...",
      "source_span": "..."
    }
  ],
  "proper_nouns": [
    {
      "surface": "...",
      "rendering": "...",
      "note": "..."
    }
  ],
  "ambiguities": [
    {
      "source": "...",
      "alternatives": ["..."],
      "reason": "..."
    }
  ],
  "confidence_note": "..."
}
```

- JSON Schema 必须设置长度、数组项数和字符串大小上限。
- 模型返回内容永远视为不可信数据：验证、截断、转义后再渲染。
- 不允许 AI 返回内容触发工具调用、文件访问或任意 HTML。

## 10. 目标仓库结构

这是完整产品的渐进式目标结构，不是 Phase 0 的一次性脚手架清单。仅在对应阶段创建所需目录和 crate。

```text
GLA/
├── .github/workflows/
│   ├── rust.yml
│   └── flutter.yml
├── app/                         # Flutter UI
│   ├── lib/
│   │   ├── app/
│   │   ├── features/capture/
│   │   ├── features/reader/
│   │   ├── features/dictionary/
│   │   ├── features/vocabulary/
│   │   ├── features/review/
│   │   ├── features/ai/
│   │   ├── features/settings/
│   │   ├── l10n/
│   │   └── bridge/
│   └── test/
├── crates/
│   ├── gla-domain/              # 纯领域类型与规则
│   ├── gla-application/         # 用例与任务编排
│   ├── gla-storage-sqlite/      # schema、迁移、repository
│   ├── gla-capture/             # 平台无关捕获契约
│   ├── gla-capture-linux/       # Portal/PipeWire/GlobalShortcuts
│   ├── gla-image-pipeline/      # 变化检测与预处理
│   ├── gla-ocr/                 # OCR trait 与 ONNX 实现
│   ├── gla-japanese/            # tokenizer、读音与振假名
│   ├── gla-dictionary/          # 导入、索引、查询
│   ├── gla-srs/                 # FSRS 适配层
│   ├── gla-ai/                  # provider、Schema、token cap、缓存
│   ├── gla-backup/              # 备份、归档与恢复
│   └── gla-ffi/                 # 唯一 Dart/Rust 边界
├── resources/
│   ├── schemas/
│   └── manifests/
├── fixtures/
│   ├── ocr/                     # 只提交 synthetic、明确授权或可合法再分发的样本
│   ├── ocr-local/               # 整体 gitignore：真实截图、裁剪、真值和逐句结果
│   └── dictionaries/
├── scripts/
│   ├── doctor.sh
│   ├── bootstrap-ubuntu-26.04.sh
│   └── verify-licenses.sh
├── docs/
│   ├── architecture.md
│   ├── privacy.md
│   ├── resource-licenses.md
│   └── game-profile-format.md
├── Cargo.toml
├── rust-toolchain.toml
├── justfile
├── README.md
└── THIRD_PARTY_LICENSES.md
```

游戏真实截图和相应台词真值可能受版权保护。公开仓库只提交 synthetic、明确授权或可合法再分发的样本。真实截图、裁剪图、人工真值、逐句 OCR 输出和包含完整台词的 manifest 全部放入 gitignored `fixtures/ocr-local/`。只可提交不能还原台词的 aggregate report，并记录本地 fixture-set hash、样本量、机器配置和计分规则。

## 11. 分阶段实施计划

### Phase 0：工具链与最小桥接

**目标：** 在 Ubuntu 26.04 上建立可复现的 Flutter + Rust 最小工程，不实现产品功能。

开始前先执行只读 prerequisite audit，报告精确安装方案并停止。未经用户明确批准，不安装 system package、user-local SDK、`cargo install` tool 或其他 global tooling。

1. 在现有仓库根目录创建 Flutter Linux 工程和 Cargo workspace；不得重复初始化 Git。
2. 只创建 `app/` 与 `crates/gla-ffi/`。其他 crate 在对应阶段按需创建，不生成未来空壳。
3. Rust 在 `rust-toolchain.toml` 固定为已观测的 `1.93.1`；Flutter 在 Gate 1 选择并提议一个精确 stable patch，经批准安装后写入仓库版本文件并由 doctor 校验；`flutter_rust_bridge` runtime 与 codegen 使用完全相同的精确版本。Pre-release dependency 必须单独说明理由并获批。提交 `Cargo.lock` 与 `pubspec.lock`；system tool 记录 compatibility minimum 和 observed version，不锁死 Ubuntu package patch。
4. 添加 `just doctor`：检查 Flutter、Dart、Clang、CMake、Ninja、pkg-config、Portal、PipeWire 和 Secret Service。
5. 写 Dart→Rust `health_check()` 失败测试，再实现最小桥接。Rust unit test 验证函数；Flutter widget test 可用 fake 验证 loading/result/error UI；Linux integration test 必须通过 generated binding 调用真实 Rust library 并断言结果已渲染，mock/fake 不得作为 bridge 成功证据。
   提交 deterministic generated Dart/Rust bridge source，明确禁止手改，并以 `just generate` 作为唯一 regeneration 入口；连续生成两次时第二次不得产生 diff。
6. 当前仓库未配置 remote，Phase 0 不创建无法真实运行的 CI workflow。配置 remote 后用独立任务建立并验证 Ubuntu 26.04 CI；preview runner 状态必须明确记录。
7. 验证：源码构建、启动窗口、Rust 单测、Flutter 测试全部真实通过。

### Phase 1A：中文词典 feasibility/license/quality Spike

**目标：** 在投入完整 application layers 前证明至少一个日中 production dictionary dataset 可以合法分发且质量可接受。

1. 盘点有明确原始权利人和 license text 的候选；公开下载、Yomitan-compatible 或社区打包本身不构成再分发授权。
2. 对每个候选记录精确版本、原始 upstream、内容来源链、license、attribution、share-alike/redistribution 条件、更新机制、大小与 checksum 方案。
3. 定义并在调研前冻结 quality protocol：词条覆盖抽样、常见 Galgame 词汇、读音/义项映射、简体中文质量、缺失与错误分类。
4. 对候选完整包执行可复现的获取、完整性检查和只读内容审计；Spike 工具与数据不得冒充正式 importer 或进入产品路径。
5. Go/No-Go：至少一个候选同时通过 legal provenance、redistribution 与 quality gate。否则停止完整功能开发，报告购买授权、自建数据或调整范围等选项，不得用用户导入替代。

### Phase 1B：风险优先 OCR Spike

**目标：** 在搭完整 UI 前证明“真实游戏截图 → 可接受 OCR”成立。

1. 等游戏下载完成并通过 Proton 正常运行。
2. 下载候选模型或调参前，先提交 benchmark protocol 并取得用户批准。Protocol 必须定义样本量、场景分层、空白/标点/说话人计分规则、warm-up、重复次数、CPU/线程配置和 latency 统计方法。
3. 手工采集至少包含普通台词、不同背景、人物名、标点、字体描边和过渡动画的本地截图，并划分 tuning set 与冻结的 holdout set。
4. 人工录入真值；最终 Go/No-Go 只看未参与调参的 holdout。
5. 建立离线 benchmark CLI，输入图片目录和 manifest，输出 CER、整句准确率、P50/P95 延迟、模型版本和 CPU 信息。
   强制 CPU-only，记录 CPU、线程数、runtime、power mode 与模型版本，并分别报告 cold start 和 warmed runs。Phase 1B 只报告 preprocessing + OCR P50/P95，不宣称已达到完整 pipeline latency。
6. 比较至少一个 PaddleOCR 日文 ONNX 候选和一个特殊字体候选；确认每个权重的许可证。
7. 比较预处理组合，禁止只挑成功截图汇报。
8. 用《命运石之门 Elite》或可合法取得的特殊字体样本做第二组压力测试，但不把它设为 MVP 支持承诺。
9. Go/No-Go：Fate holdout 达到门槛或形成明确可修正差距；否则暂停完整功能开发，先解决 OCR。冻结后若修改 protocol、计分规则或门槛，必须保留原结果、说明理由并再次取得用户确认。

#### Phase 1B-R：原始候选门槛复验（2026-07-15 获批）

原 Phase 1B conditional GO 已由用户重新打开，不再作为进入 Phase 2 的
充分条件。复验使用 `docs/ocr-spike-phase1b-r-protocol.md` 中已获批并冻结的
规则：旧 60 帧全部降级为 development/regression data；另建至少 60 个稳定帧、
至少 150 个非空 content sentence units 的全新 blind holdout。最终 hard gates
为语料级 content micro CER ≤ 1% 与 content-exact sentence accuracy ≥ 90%，
另有 class-normalized punctuation micro F1 ≥ 80% 的放宽辅助门槛。三个 gate
必须在单次最终 holdout run 中同时通过；本复验不设 conditional-GO 例外。
通过并由用户签字前，Phase 2 及后续完整 application layers 均未获授权。

Phase 1A 与 Phase 1B-R 均通过并由用户签字后，才可提议进入完整
application layers；仍须由用户另行授权具体下一阶段。

### Phase 2：领域模型与 SQLite

**目标：** 先固定可迁移的数据语义，再接 UI。

1. 为 utterance/revision、token、lexeme note/example、card/review log、AI usage 建纯 Rust 类型和约束测试。
2. 写 migration v1 和 repository 集成测试。
3. 测试 OCR 原文不可被修正操作覆盖。
4. 测试同词同义项合并例句、不同读音/义项可拆分。
5. 测试 review log 追加语义。
6. 测试 SQLite Backup API 在 WAL 活跃写入时可恢复一致数据库。

### Phase 3：Wayland 捕获 Spike 与正式适配器

**目标：** Portal 选择 Fate 窗口并持续获得 PipeWire 帧。

1. 用 `ashpd` 完成 ScreenCast session、SelectSources、Start 和 restore token Spike。
2. 比较 `pipewire` Rust crate 与 GStreamer 管线的构建、延迟、帧格式和关闭行为，选择更小的可靠实现。
3. 把 Portal 和 PipeWire 细节封装进 `gla-capture-linux`。
4. 实现相对区域选择和缩放/窗口尺寸变化映射。
5. 实现变化检测、稳定等待、有界队列和 generation ID。
6. 实现 GlobalShortcuts Portal；模拟接口缺失并验证按钮退化路径。
7. 验证停止会话后释放 PipeWire stream、文件描述符和 Portal session。

### Phase 4：阅读侧边栏

**目标：** 完成从真实游戏到可编辑文本的最小闭环。

1. Flutter 实现会话开始、窗口选择状态、区域选择向导。
2. 实现独立、可调整大小的 floating side-panel window 和捕获状态指示，不做透明 Overlay，也不把 always-on-top 作为验收条件。
3. 展示 OCR 文本、置信度、耗时和模型名。
4. 允许编辑并保存 revision；重新分析时显示 loading/error 而不冻结 UI。
5. 实现文本阅读历史和当前/前后句导航。
6. 实现游戏配置档 JSON 导入导出和 schema validation。

### Phase 5：本地日语分析与词典

**目标：** 无 AI 完成拆词、振假名和多词典查询。

1. 通过 benchmark 选择 Vibrato 或 Lindera，并锁定词典包许可证。
2. 为活用、混合汉字假名、片假名、专有名词和标点写固定测试。
3. 实现振假名对齐与不确定标记。
4. 实现用户读音覆盖。
5. 定义内部词典 schema 和索引。
6. 用最小自制 fixture 实现 Yomitan 格式导入；测试恶意 zip、路径穿越、超大文件和未知 schema。
7. 接入经过批准的日中 production dataset，并对完整包运行下载、checksum、安装、索引、查询、升级和 attribution integration tests。找不到合法、质量可接受的候选时，Phase 5 与 MVP No-Go；不得用用户导入替代。英文、日文 production datasets 延后。
8. Flutter 实现按 token 点击、三语分栏和词典来源/许可证展示。

### Phase 6：收藏与 FSRS

**目标：** 完成“读到生词 → 收藏 → 当天复习”的闭环。

1. 实现 lexeme/义项确认和同词合并。
2. 收藏时复制释义快照并保存截图内容哈希。
3. 集成 `fsrs-rs`，用官方/固定测试向量验证调度结果。
4. 实现 Again/Hard/Good/Easy 和预计复习时间。
5. 实现新卡/复习上限。
6. 验证时区与跨午夜行为；数据库存 UTC，展示使用本地时区。
7. 实现轮换备份与版本化归档恢复：private permissions、安全临时文件、原子写入、checksum、敏感内容提示，并验证 secret 不进入归档。MVP export 不加密。

### Phase 7：AI Provider、结构化输出与 token accounting

**目标：** 在不破坏离线能力的前提下加入可控 AI 增强。

1. 定义 Provider 能力矩阵：JSON Schema、usage、streaming、max tokens。
2. 实现 OpenAI-compatible `/v1/chat/completions` 基线；不要假定所有端点支持 Responses API。
3. API Key 写入 Secret Service/keyring，测试 SQLite/日志/备份中不存在密钥。
4. 实现 minimal-disclosure 上下文构建与 payload preview：默认仅当前修正文，其他文本字段分别 opt-in；首次使用 Provider 显示 endpoint、字段范围和本地保存策略。
5. 实现 JSON Schema 校验、有限重试和原始失败响应查看。
6. 实现缓存键和提示词版本化。
7. 实现 request/session/lifetime token accounting；优先使用 reported usage，否则使用带版本的 estimator。实现用户可配置的 per-session token cap。
8. 自动模式只接收稳定、高于置信度阈值、未命中缓存的新句子。
9. 实现手动热键和设置中的自动模式。Auto mode 需要单独 consent，并锁定用户已确认的 outbound field scope。
10. 用本地 mock server 测试成功、429、超时、无 usage、非法 JSON、token cap 耗尽和中途取消。

### Phase 8：隐私、诊断与 MVP 验收

**目标：** 用真实用户流程证明 MVP，而不是只通过单元测试。

1. 实现结构化日志与字段级脱敏。
2. 实现诊断包导出，默认不含台词、截图、密钥和词典正文。
3. 运行完整 Fate OCR benchmark，保存机器配置和真实结果。
4. 连续运行捕获会话，检查 CPU、内存、句子遗漏、重复和资源释放。
5. 走通：开始会话 → 自动 OCR → 修正 → 查词 → 收藏 → 复习 → 备份 → 恢复。
6. 断网运行，确认除 AI/资源下载外的核心流程可用。
7. 删除/禁用模型、词典、Portal 权限和 Secret Service，验证错误提示与恢复路径。
8. 完成 `README.md`、隐私说明、资源许可证清单和已知限制。

## 12. 测试矩阵

### Rust 单元测试

- 文本规范化和 Unicode 范围。
- 振假名对齐。
- 词汇身份与例句合并。
- FSRS 评分映射。
- Reported/estimated token 标记、会话累计、历史累计和 cap enforcement。
- AI 缓存键稳定性。
- 游戏配置 schema 与相对坐标。
- 日志脱敏。

### Rust 集成测试

- SQLite migrations、WAL、并发和 backup/restore。
- 词典 zip 导入安全。
- 完整日中 production dataset 的下载、checksum、安装、索引、查询、升级和 attribution。
- ONNX 模型加载失败与取消。
- Mock OpenAI-compatible server。
- Portal/PipeWire 用接口替身测试状态机；真实 Portal 另做手工/环境测试。

### Flutter 测试

- 侧边栏不同宽度。
- Ruby/Furigana 显示和隐藏。
- OCR 低置信度视觉状态。
- 原文编辑与重新分析。
- 三语词典标签和来源。
- 复习四按钮与键盘导航。
- AI session token cap 耗尽、失败 JSON 和缓存状态。
- 简中 l10n，不允许业务页面出现散落硬编码字符串。

### 性能与真实验收

- OCR benchmark：CER、整句准确率、P50/P95 延迟。
- Phase 8 在 i7-12700F reference machine 上以 CPU-only warmed P95 测量“稳定帧 → OCR → tokenization → furigana”，目标 ≤ 1.5 秒；同时报告 cold start。该结果不构成其他 CPU 的性能保证。
- 快速翻页不会形成无界 OCR/AI 队列。
- 30 分钟捕获会话无持续内存增长和句子重复爆炸。
- Portal 取消授权、游戏关闭、分辨率变化后可恢复或明确结束。

## 13. 主要风险与缓解

1. **特殊字体 OCR 不稳定**  
   缓解：模型接口、每游戏预处理配置、置信度、手动修正、第二引擎/云复核、真值 benchmark。

2. **Wayland/Portal 实现差异**  
   缓解：MVP 只承诺当前 GNOME 50.1；Portal 能力探测；应用内按钮退化；保存 restore token 但不假定一定可恢复。

3. **Flutter ↔ Rust FFI 复杂度**  
   缓解：只有 `gla-ffi` 暴露边界；传领域 DTO 和事件，不传数据库连接、原始推理指针或平台句柄。

4. **词典/模型版权污染**  
   缓解：资源 manifest、独立许可文件、SBOM、采用前审计、用户导入与随程序分发严格区分。

5. **不同 Provider 的 token 口径不一致**
   缓解：优先保存 Provider-reported usage；否则使用版本化 estimator 并明确标记近似值。Per-session cap 用于限制本地请求行为，不声称对应实际账单；金额计费留待 post-MVP。

6. **OCR 语言模型幻觉**  
   缓解：保留图片与原始结果、显示置信度、AI 不静默覆盖、允许逐句修正和引擎对比。

7. **数据 schema 过早围绕 tokenizer 固化**  
   缓解：台词 revision、analysis run、token 和用户 lexeme note 分层，所有派生数据记录引擎版本。

8. **“核心可移植”演变为提前开发三端**  
   缓解：只抽象平台边界，不实现 Windows/Android backend；MVP 验收只针对 Ubuntu 26.04。

## 14. 尚待 Spike/审计决定的问题

这些不是遗漏，而是刻意延迟的技术决策：

- OCR 主模型与特殊字体备用模型。
- ~~PipeWire 使用原生 Rust crate 还是 GStreamer。~~ Phase 3 已选择 direct
  `pipewire 0.10.0`；GStreamer 仅保留为通过但未采用的 Spike 对照。
- Vibrato 与 Lindera 的最终选择及其日语词典包。
- 可合法 bundled/下载且质量可接受的日中 production dictionary dataset；这是 MVP release gate。英文、日文 production datasets 后置。
- 外部模型、词典与数据的许可证兼容性、署名和再分发方式。
- Flutter 状态管理、窗口管理和 secure storage 插件的具体包及许可证。
- OCR 变化检测的最终指标与阈值。
- Fate benchmark 的具体样本量和分层；必须在下载候选模型或调参前通过用户批准的 protocol 固定。

任何 direct dependency、SDK、code generator、build tool 或 shared skill 采用前，都要在 `THIRD_PARTY_LICENSES.md` 记录精确版本/commit、上游 URL、SPDX、用途、分发状态、选择理由和主要替代方案。Transitive dependency 由 lockfile 与自动 license/SBOM audit 管理；OCR model 和 dictionary dataset 使用独立 resource manifest。

## 15. 参考来源（初筛）

- Flutter desktop support: https://docs.flutter.dev/platform-integration/desktop
- Flutter supported platforms: https://docs.flutter.dev/reference/supported-platforms
- flutter_rust_bridge: https://github.com/fzyzcjy/flutter_rust_bridge
- XDG ScreenCast Portal: https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html
- XDG GlobalShortcuts Portal: https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html
- ashpd: https://github.com/bilelmoussaoui/ashpd
- PaddleOCR: https://github.com/PaddlePaddle/PaddleOCR
- manga-ocr: https://github.com/kha-white/manga-ocr
- Rust ONNX Runtime bindings (`ort`): https://github.com/pykeio/ort
- Vibrato: https://github.com/daac-tools/vibrato
- Lindera: https://github.com/lindera/lindera
- JMdict project: https://www.edrdg.org/jmdict/j_jmdict.html
- EDRDG license: https://www.edrdg.org/edrdg/licence.html
- Jitendex legal: https://jitendex.org/pages/legal.html
- Yomitan dictionaries: https://yomitan.wiki/dictionaries/
- Yomitan importer: https://github.com/yomidevs/yomitan-import
- fsrs-rs: https://github.com/open-spaced-repetition/fsrs-rs
- SQLite backup API: https://sqlite.org/backup.html
- SQLite WAL: https://sqlite.org/wal.html
- OpenAI structured outputs: https://developers.openai.com/api/docs/guides/structured-outputs

## 16. 下一步建议

Phase 4 已于 2026-07-16 完成：真实 Fate Portal 捕获、区域选择、本地 OCR、
可编辑 revision、阅读历史、严格 game-profile JSON、GlobalShortcuts/按钮退化
以及 side-panel UI 均已有实现和真实环境证据。下一建议阶段是 Phase 5 本地
日语分析与词典，但完成 Phase 4 不自动授权 Phase 5；开始前仍需用户单独明确授权。
