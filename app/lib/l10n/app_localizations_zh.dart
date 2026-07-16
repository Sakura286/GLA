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
}
