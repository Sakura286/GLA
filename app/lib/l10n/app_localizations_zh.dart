// ignore: unused_import
import 'package:intl/intl.dart' as intl;
import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for Chinese (`zh`).
class AppLocalizationsZh extends AppLocalizations {
  AppLocalizationsZh([String locale = 'zh']) : super(locale);

  @override
  String get appTitle => 'GLA 阅读侧边栏';

  @override
  String get readerTitle => '阅读会话';

  @override
  String get gameTitleLabel => '游戏名称';

  @override
  String get platformLabel => '平台标识（可选）';

  @override
  String get profileNameLabel => '配置名称';

  @override
  String get startSession => '选择游戏窗口';

  @override
  String get stopSession => '停止会话';

  @override
  String get selectingSource => '请在系统窗口中选择游戏窗口';

  @override
  String get selectRegionTitle => '框选对话区域';

  @override
  String get selectRegionHint => '在预览图上拖动，覆盖游戏中的对话文字区域。';

  @override
  String get confirmRegion => '使用此区域';

  @override
  String get waitingPreview => '正在等待第一帧预览…';

  @override
  String get readerIdle => '准备开始学习会话';

  @override
  String get monitoringStatus => '正在等待对话区域稳定';

  @override
  String get changeDetected => '检测到画面变化';

  @override
  String get stabilizingText => '正在等待文字稳定';

  @override
  String get recognizingText => '正在本地识别文字';

  @override
  String get duplicateIgnored => '已忽略短时间内的重复识别结果';

  @override
  String get recognizedTextLabel => '识别文本';

  @override
  String get saveCorrection => '保存修正';

  @override
  String get savingCorrection => '正在保存…';

  @override
  String get previousSentence => '上一句';

  @override
  String get nextSentence => '下一句';

  @override
  String historyPosition(int current, int total) {
    return '第 $current / $total 句';
  }

  @override
  String get confidenceLabel => '置信度';

  @override
  String get latencyLabel => '耗时';

  @override
  String get modelLabel => '模型';

  @override
  String get unavailable => '不可用';

  @override
  String milliseconds(int value) {
    return '$value ms';
  }

  @override
  String get importProfile => '导入配置';

  @override
  String get exportProfile => '导出配置';

  @override
  String get profileJsonLabel => 'Game profile JSON';

  @override
  String get validateImport => '校验并导入';

  @override
  String get cancel => '取消';

  @override
  String get copyProfile => '复制 JSON';

  @override
  String get profileCopied => '配置 JSON 已复制到剪贴板';

  @override
  String get profileImported => '配置已通过 schema 校验';

  @override
  String get noHistory => '识别结果会显示在这里';

  @override
  String get retry => '重试';

  @override
  String operationFailed(String message) {
    return '操作失败：$message';
  }

  @override
  String get lowConfidence => '低置信度，请复核';

  @override
  String get statusLabel => '状态';

  @override
  String get captureFallback => '系统快捷键不可用，可使用应用内按钮。';

  @override
  String get manualRecognize => '立即识别';

  @override
  String get advancedSettings => '监测参数';

  @override
  String get sampleStepLabel => '采样步长';

  @override
  String get deltaThresholdLabel => '变化阈值';

  @override
  String get stableDurationLabel => '稳定等待（ms）';

  @override
  String get resourceTitle => '安装语言资源';

  @override
  String get resourceChecking => '正在检查语言资源';

  @override
  String get resourceDownload => '自动下载并安装';

  @override
  String get resourceOffline => '离线导入';

  @override
  String get resourceCancel => '取消安装';

  @override
  String get resourceAttribution =>
      'Chinese Wiktionary · CC BY-SA 4.0 · 已修改；OpenCC 本地转换';

  @override
  String get resourceAnalyzerPath => 'Analyzer archive 路径';

  @override
  String get resourceSimplifiedPath => '日语 bucket JSONL 路径';

  @override
  String get resourceTraditionalPath => '日語 bucket JSONL 路径';

  @override
  String get resourceValidateInstall => '校验并安装';

  @override
  String get languageAnalysisTitle => '日语分析';

  @override
  String get furiganaToggle => '显示振假名';

  @override
  String uncertainFurigana(String surface) {
    return '$surface，假名对齐可能不准确';
  }

  @override
  String get editReading => '修正读音';

  @override
  String get removeReadingOverride => '移除修正';

  @override
  String get readingHiragana => '平假名读音';

  @override
  String get saveReadingOverride => '保存读音';

  @override
  String get chineseDictionary => '中文';

  @override
  String get englishDictionary => '英文';

  @override
  String get japaneseDictionary => '日文';

  @override
  String get dictionaryNotInstalled => '尚未安装这个语种的词典';

  @override
  String get noDictionaryMatch => '没有找到匹配词条';

  @override
  String get modified => '已修改';

  @override
  String get collectSense => '收藏此释义';

  @override
  String get collectDialogTitle => '收藏词汇';

  @override
  String get collectLemmaLabel => '词元';

  @override
  String get collectReadingLabel => '读音';

  @override
  String get collectDefinitionLabel => '释义';

  @override
  String collectionSource(String dictionary, int ordinal) {
    return '来源：$dictionary · 第 $ordinal 条释义';
  }

  @override
  String get screenshotAttached => '将附带截图';

  @override
  String get screenshotUnavailable => '无可用截图';

  @override
  String get confirmCollect => '确认收藏';

  @override
  String get collected => '已收藏';

  @override
  String get collectionRestored => '已恢复收藏';

  @override
  String get collectionExampleAdded => '已添加例句';

  @override
  String get collectionAlreadyCollected => '此前已收藏';

  @override
  String get uncollect => '取消收藏';

  @override
  String get uncollectConfirmTitle => '取消收藏';

  @override
  String get uncollectConfirmMessage => '取消收藏将移除这张词汇卡片。';

  @override
  String get readerTabLabel => '阅读';

  @override
  String get reviewTabLabel => '复习';

  @override
  String get reviewEmpty => '今天没有需要复习的卡片';

  @override
  String get reviewQuotaExhausted => '今日新卡与复习配额均已用完，明天继续';

  @override
  String reviewCompleted(int count) {
    return '今日复习完成，共复习 $count 张卡片';
  }

  @override
  String dailyProgress(
    int newUsed,
    int newLimit,
    int reviewUsed,
    int reviewLimit,
  ) {
    return '新卡 $newUsed/$newLimit · 复习 $reviewUsed/$reviewLimit';
  }

  @override
  String get revealAnswer => '显示答案';

  @override
  String get ratingAgain => '忘记';

  @override
  String get ratingHard => '困难';

  @override
  String get ratingGood => '良好';

  @override
  String get ratingEasy => '简单';

  @override
  String reviewIntervalDays(int days) {
    return '$days 天';
  }

  @override
  String get reviewLimitsTitle => '每日上限';

  @override
  String get reviewNewLimitLabel => '新卡上限';

  @override
  String get reviewDueLimitLabel => '复习上限';

  @override
  String get reviewLimitInvalid => '请输入 0–9999 的整数';

  @override
  String get saveLimits => '保存';

  @override
  String get reviewImageUnavailable => '截图不可用';

  @override
  String get dataTabLabel => '数据';

  @override
  String get backupSectionTitle => '自动备份';

  @override
  String get backupNeverRun => '尚未创建备份；首次收藏或复习后会自动备份';

  @override
  String backupLastSuccess(String time) {
    return '最近备份：$time';
  }

  @override
  String backupRetained(int count) {
    return '已保留 $count 份备份';
  }

  @override
  String backupLastFailure(String time, String reason) {
    return '最近备份失败：$time · $reason';
  }

  @override
  String get exportSectionTitle => '导出数据档案';

  @override
  String get exportDescription => '把全部学习数据（数据库、收藏截图、游戏配置与个人词典）打包成一个 ZIP 档案。';

  @override
  String get exportButton => '导出档案';

  @override
  String get exportWarningTitle => '导出前请注意';

  @override
  String get exportWarningMessage =>
      '导出的档案未加密，其中可能包含游戏对话文本、截图、学习历史和个人词典内容。请妥善保管。';

  @override
  String get exportConfirm => '继续导出';

  @override
  String get exportRunning => '正在导出…';

  @override
  String exportCompleted(int members, int sizeKb, String path) {
    return '已导出 $members 个条目（$sizeKb KB）到：\n$path';
  }

  @override
  String exportMediaMissing(int count) {
    return '注意：$count 张截图文件缺失，未包含在档案中';
  }

  @override
  String get restoreSectionTitle => '从档案恢复';

  @override
  String get restoreDescription => '用之前导出的档案替换当前全部学习数据。恢复前会自动创建安全备份。';

  @override
  String get restoreButton => '选择档案并恢复';

  @override
  String get restoreWarningTitle => '恢复前请注意';

  @override
  String get restoreWarningMessage =>
      '恢复将用档案内容替换当前的全部学习数据，档案本身未加密。恢复期间请勿进行其他操作；恢复前会自动创建安全备份。';

  @override
  String get restoreConfirm => '继续恢复';

  @override
  String get restoreRunning => '正在恢复…';

  @override
  String restoreCompleted(int members, int media, String backup) {
    return '恢复完成：$members 个条目、$media 张截图。安全备份：$backup';
  }

  @override
  String restoreReinstallRequired(String resources) {
    return '以下内置语言资源需要重新安装：$resources';
  }

  @override
  String get restoreRestartHint => '恢复已生效；进行中的阅读与复习会话已重置。';

  @override
  String get cancelDataJob => '取消任务';
}
