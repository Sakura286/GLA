import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:intl/intl.dart' as intl;

import 'app_localizations_zh.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of AppLocalizations
/// returned by `AppLocalizations.of(context)`.
///
/// Applications need to include `AppLocalizations.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'l10n/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: AppLocalizations.localizationsDelegates,
///   supportedLocales: AppLocalizations.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the AppLocalizations.supportedLocales
/// property.
abstract class AppLocalizations {
  AppLocalizations(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static AppLocalizations of(BuildContext context) {
    return Localizations.of<AppLocalizations>(context, AppLocalizations)!;
  }

  static const LocalizationsDelegate<AppLocalizations> delegate =
      _AppLocalizationsDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegate, GlobalCupertinoLocalizations.delegate,
  /// and GlobalWidgetsLocalizations.delegate.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[Locale('zh')];

  /// No description provided for @appTitle.
  ///
  /// In zh, this message translates to:
  /// **'GLA 阅读侧边栏'**
  String get appTitle;

  /// No description provided for @readerTitle.
  ///
  /// In zh, this message translates to:
  /// **'阅读会话'**
  String get readerTitle;

  /// No description provided for @gameTitleLabel.
  ///
  /// In zh, this message translates to:
  /// **'游戏名称'**
  String get gameTitleLabel;

  /// No description provided for @platformLabel.
  ///
  /// In zh, this message translates to:
  /// **'平台标识（可选）'**
  String get platformLabel;

  /// No description provided for @profileNameLabel.
  ///
  /// In zh, this message translates to:
  /// **'配置名称'**
  String get profileNameLabel;

  /// No description provided for @startSession.
  ///
  /// In zh, this message translates to:
  /// **'选择游戏窗口'**
  String get startSession;

  /// No description provided for @stopSession.
  ///
  /// In zh, this message translates to:
  /// **'停止会话'**
  String get stopSession;

  /// No description provided for @selectingSource.
  ///
  /// In zh, this message translates to:
  /// **'请在系统窗口中选择游戏窗口'**
  String get selectingSource;

  /// No description provided for @selectRegionTitle.
  ///
  /// In zh, this message translates to:
  /// **'框选对话区域'**
  String get selectRegionTitle;

  /// No description provided for @selectRegionHint.
  ///
  /// In zh, this message translates to:
  /// **'在预览图上拖动，覆盖游戏中的对话文字区域。'**
  String get selectRegionHint;

  /// No description provided for @confirmRegion.
  ///
  /// In zh, this message translates to:
  /// **'使用此区域'**
  String get confirmRegion;

  /// No description provided for @waitingPreview.
  ///
  /// In zh, this message translates to:
  /// **'正在等待第一帧预览…'**
  String get waitingPreview;

  /// No description provided for @readerIdle.
  ///
  /// In zh, this message translates to:
  /// **'准备开始学习会话'**
  String get readerIdle;

  /// No description provided for @monitoringStatus.
  ///
  /// In zh, this message translates to:
  /// **'正在等待对话区域稳定'**
  String get monitoringStatus;

  /// No description provided for @changeDetected.
  ///
  /// In zh, this message translates to:
  /// **'检测到画面变化'**
  String get changeDetected;

  /// No description provided for @stabilizingText.
  ///
  /// In zh, this message translates to:
  /// **'正在等待文字稳定'**
  String get stabilizingText;

  /// No description provided for @recognizingText.
  ///
  /// In zh, this message translates to:
  /// **'正在本地识别文字'**
  String get recognizingText;

  /// No description provided for @duplicateIgnored.
  ///
  /// In zh, this message translates to:
  /// **'已忽略短时间内的重复识别结果'**
  String get duplicateIgnored;

  /// No description provided for @recognizedTextLabel.
  ///
  /// In zh, this message translates to:
  /// **'识别文本'**
  String get recognizedTextLabel;

  /// No description provided for @saveCorrection.
  ///
  /// In zh, this message translates to:
  /// **'保存修正'**
  String get saveCorrection;

  /// No description provided for @savingCorrection.
  ///
  /// In zh, this message translates to:
  /// **'正在保存…'**
  String get savingCorrection;

  /// No description provided for @previousSentence.
  ///
  /// In zh, this message translates to:
  /// **'上一句'**
  String get previousSentence;

  /// No description provided for @nextSentence.
  ///
  /// In zh, this message translates to:
  /// **'下一句'**
  String get nextSentence;

  /// No description provided for @historyPosition.
  ///
  /// In zh, this message translates to:
  /// **'第 {current} / {total} 句'**
  String historyPosition(int current, int total);

  /// No description provided for @confidenceLabel.
  ///
  /// In zh, this message translates to:
  /// **'置信度'**
  String get confidenceLabel;

  /// No description provided for @latencyLabel.
  ///
  /// In zh, this message translates to:
  /// **'耗时'**
  String get latencyLabel;

  /// No description provided for @modelLabel.
  ///
  /// In zh, this message translates to:
  /// **'模型'**
  String get modelLabel;

  /// No description provided for @unavailable.
  ///
  /// In zh, this message translates to:
  /// **'不可用'**
  String get unavailable;

  /// No description provided for @milliseconds.
  ///
  /// In zh, this message translates to:
  /// **'{value} ms'**
  String milliseconds(int value);

  /// No description provided for @importProfile.
  ///
  /// In zh, this message translates to:
  /// **'导入配置'**
  String get importProfile;

  /// No description provided for @exportProfile.
  ///
  /// In zh, this message translates to:
  /// **'导出配置'**
  String get exportProfile;

  /// No description provided for @profileJsonLabel.
  ///
  /// In zh, this message translates to:
  /// **'Game profile JSON'**
  String get profileJsonLabel;

  /// No description provided for @validateImport.
  ///
  /// In zh, this message translates to:
  /// **'校验并导入'**
  String get validateImport;

  /// No description provided for @cancel.
  ///
  /// In zh, this message translates to:
  /// **'取消'**
  String get cancel;

  /// No description provided for @copyProfile.
  ///
  /// In zh, this message translates to:
  /// **'复制 JSON'**
  String get copyProfile;

  /// No description provided for @profileCopied.
  ///
  /// In zh, this message translates to:
  /// **'配置 JSON 已复制到剪贴板'**
  String get profileCopied;

  /// No description provided for @profileImported.
  ///
  /// In zh, this message translates to:
  /// **'配置已通过 schema 校验'**
  String get profileImported;

  /// No description provided for @noHistory.
  ///
  /// In zh, this message translates to:
  /// **'识别结果会显示在这里'**
  String get noHistory;

  /// No description provided for @retry.
  ///
  /// In zh, this message translates to:
  /// **'重试'**
  String get retry;

  /// No description provided for @operationFailed.
  ///
  /// In zh, this message translates to:
  /// **'操作失败：{message}'**
  String operationFailed(String message);

  /// No description provided for @lowConfidence.
  ///
  /// In zh, this message translates to:
  /// **'低置信度，请复核'**
  String get lowConfidence;

  /// No description provided for @statusLabel.
  ///
  /// In zh, this message translates to:
  /// **'状态'**
  String get statusLabel;

  /// No description provided for @captureFallback.
  ///
  /// In zh, this message translates to:
  /// **'系统快捷键不可用，可使用应用内按钮。'**
  String get captureFallback;

  /// No description provided for @manualRecognize.
  ///
  /// In zh, this message translates to:
  /// **'立即识别'**
  String get manualRecognize;

  /// No description provided for @advancedSettings.
  ///
  /// In zh, this message translates to:
  /// **'监测参数'**
  String get advancedSettings;

  /// No description provided for @sampleStepLabel.
  ///
  /// In zh, this message translates to:
  /// **'采样步长'**
  String get sampleStepLabel;

  /// No description provided for @deltaThresholdLabel.
  ///
  /// In zh, this message translates to:
  /// **'变化阈值'**
  String get deltaThresholdLabel;

  /// No description provided for @stableDurationLabel.
  ///
  /// In zh, this message translates to:
  /// **'稳定等待（ms）'**
  String get stableDurationLabel;

  /// No description provided for @resourceTitle.
  ///
  /// In zh, this message translates to:
  /// **'安装语言资源'**
  String get resourceTitle;

  /// No description provided for @resourceChecking.
  ///
  /// In zh, this message translates to:
  /// **'正在检查语言资源'**
  String get resourceChecking;

  /// No description provided for @resourceDownload.
  ///
  /// In zh, this message translates to:
  /// **'自动下载并安装'**
  String get resourceDownload;

  /// No description provided for @resourceOffline.
  ///
  /// In zh, this message translates to:
  /// **'离线导入'**
  String get resourceOffline;

  /// No description provided for @resourceCancel.
  ///
  /// In zh, this message translates to:
  /// **'取消安装'**
  String get resourceCancel;

  /// No description provided for @resourceAttribution.
  ///
  /// In zh, this message translates to:
  /// **'Chinese Wiktionary · CC BY-SA 4.0 · 已修改；OpenCC 本地转换'**
  String get resourceAttribution;

  /// No description provided for @resourceAnalyzerPath.
  ///
  /// In zh, this message translates to:
  /// **'Analyzer archive 路径'**
  String get resourceAnalyzerPath;

  /// No description provided for @resourceSimplifiedPath.
  ///
  /// In zh, this message translates to:
  /// **'日语 bucket JSONL 路径'**
  String get resourceSimplifiedPath;

  /// No description provided for @resourceTraditionalPath.
  ///
  /// In zh, this message translates to:
  /// **'日語 bucket JSONL 路径'**
  String get resourceTraditionalPath;

  /// No description provided for @resourceValidateInstall.
  ///
  /// In zh, this message translates to:
  /// **'校验并安装'**
  String get resourceValidateInstall;

  /// No description provided for @languageAnalysisTitle.
  ///
  /// In zh, this message translates to:
  /// **'日语分析'**
  String get languageAnalysisTitle;

  /// No description provided for @furiganaToggle.
  ///
  /// In zh, this message translates to:
  /// **'显示振假名'**
  String get furiganaToggle;

  /// No description provided for @uncertainFurigana.
  ///
  /// In zh, this message translates to:
  /// **'{surface}，假名对齐可能不准确'**
  String uncertainFurigana(String surface);

  /// No description provided for @editReading.
  ///
  /// In zh, this message translates to:
  /// **'修正读音'**
  String get editReading;

  /// No description provided for @removeReadingOverride.
  ///
  /// In zh, this message translates to:
  /// **'移除修正'**
  String get removeReadingOverride;

  /// No description provided for @readingHiragana.
  ///
  /// In zh, this message translates to:
  /// **'平假名读音'**
  String get readingHiragana;

  /// No description provided for @saveReadingOverride.
  ///
  /// In zh, this message translates to:
  /// **'保存读音'**
  String get saveReadingOverride;

  /// No description provided for @chineseDictionary.
  ///
  /// In zh, this message translates to:
  /// **'中文'**
  String get chineseDictionary;

  /// No description provided for @englishDictionary.
  ///
  /// In zh, this message translates to:
  /// **'英文'**
  String get englishDictionary;

  /// No description provided for @japaneseDictionary.
  ///
  /// In zh, this message translates to:
  /// **'日文'**
  String get japaneseDictionary;

  /// No description provided for @dictionaryNotInstalled.
  ///
  /// In zh, this message translates to:
  /// **'尚未安装这个语种的词典'**
  String get dictionaryNotInstalled;

  /// No description provided for @noDictionaryMatch.
  ///
  /// In zh, this message translates to:
  /// **'没有找到匹配词条'**
  String get noDictionaryMatch;

  /// No description provided for @modified.
  ///
  /// In zh, this message translates to:
  /// **'已修改'**
  String get modified;

  /// No description provided for @collectSense.
  ///
  /// In zh, this message translates to:
  /// **'收藏此释义'**
  String get collectSense;

  /// No description provided for @collectDialogTitle.
  ///
  /// In zh, this message translates to:
  /// **'收藏词汇'**
  String get collectDialogTitle;

  /// No description provided for @collectLemmaLabel.
  ///
  /// In zh, this message translates to:
  /// **'词元'**
  String get collectLemmaLabel;

  /// No description provided for @collectReadingLabel.
  ///
  /// In zh, this message translates to:
  /// **'读音'**
  String get collectReadingLabel;

  /// No description provided for @collectDefinitionLabel.
  ///
  /// In zh, this message translates to:
  /// **'释义'**
  String get collectDefinitionLabel;

  /// No description provided for @collectionSource.
  ///
  /// In zh, this message translates to:
  /// **'来源：{dictionary} · 第 {ordinal} 条释义'**
  String collectionSource(String dictionary, int ordinal);

  /// No description provided for @screenshotAttached.
  ///
  /// In zh, this message translates to:
  /// **'将附带截图'**
  String get screenshotAttached;

  /// No description provided for @screenshotUnavailable.
  ///
  /// In zh, this message translates to:
  /// **'无可用截图'**
  String get screenshotUnavailable;

  /// No description provided for @confirmCollect.
  ///
  /// In zh, this message translates to:
  /// **'确认收藏'**
  String get confirmCollect;

  /// No description provided for @collected.
  ///
  /// In zh, this message translates to:
  /// **'已收藏'**
  String get collected;

  /// No description provided for @collectionRestored.
  ///
  /// In zh, this message translates to:
  /// **'已恢复收藏'**
  String get collectionRestored;

  /// No description provided for @collectionExampleAdded.
  ///
  /// In zh, this message translates to:
  /// **'已添加例句'**
  String get collectionExampleAdded;

  /// No description provided for @collectionAlreadyCollected.
  ///
  /// In zh, this message translates to:
  /// **'此前已收藏'**
  String get collectionAlreadyCollected;

  /// No description provided for @uncollect.
  ///
  /// In zh, this message translates to:
  /// **'取消收藏'**
  String get uncollect;

  /// No description provided for @uncollectConfirmTitle.
  ///
  /// In zh, this message translates to:
  /// **'取消收藏'**
  String get uncollectConfirmTitle;

  /// No description provided for @uncollectConfirmMessage.
  ///
  /// In zh, this message translates to:
  /// **'取消收藏将移除这张词汇卡片。'**
  String get uncollectConfirmMessage;

  /// No description provided for @readerTabLabel.
  ///
  /// In zh, this message translates to:
  /// **'阅读'**
  String get readerTabLabel;

  /// No description provided for @reviewTabLabel.
  ///
  /// In zh, this message translates to:
  /// **'复习'**
  String get reviewTabLabel;

  /// No description provided for @reviewEmpty.
  ///
  /// In zh, this message translates to:
  /// **'今天没有需要复习的卡片'**
  String get reviewEmpty;

  /// No description provided for @reviewQuotaExhausted.
  ///
  /// In zh, this message translates to:
  /// **'今日新卡与复习配额均已用完，明天继续'**
  String get reviewQuotaExhausted;

  /// No description provided for @reviewCompleted.
  ///
  /// In zh, this message translates to:
  /// **'今日复习完成，共复习 {count} 张卡片'**
  String reviewCompleted(int count);

  /// No description provided for @dailyProgress.
  ///
  /// In zh, this message translates to:
  /// **'新卡 {newUsed}/{newLimit} · 复习 {reviewUsed}/{reviewLimit}'**
  String dailyProgress(
    int newUsed,
    int newLimit,
    int reviewUsed,
    int reviewLimit,
  );

  /// No description provided for @revealAnswer.
  ///
  /// In zh, this message translates to:
  /// **'显示答案'**
  String get revealAnswer;

  /// No description provided for @ratingAgain.
  ///
  /// In zh, this message translates to:
  /// **'忘记'**
  String get ratingAgain;

  /// No description provided for @ratingHard.
  ///
  /// In zh, this message translates to:
  /// **'困难'**
  String get ratingHard;

  /// No description provided for @ratingGood.
  ///
  /// In zh, this message translates to:
  /// **'良好'**
  String get ratingGood;

  /// No description provided for @ratingEasy.
  ///
  /// In zh, this message translates to:
  /// **'简单'**
  String get ratingEasy;

  /// No description provided for @reviewIntervalDays.
  ///
  /// In zh, this message translates to:
  /// **'{days} 天'**
  String reviewIntervalDays(int days);

  /// No description provided for @reviewLimitsTitle.
  ///
  /// In zh, this message translates to:
  /// **'每日上限'**
  String get reviewLimitsTitle;

  /// No description provided for @reviewNewLimitLabel.
  ///
  /// In zh, this message translates to:
  /// **'新卡上限'**
  String get reviewNewLimitLabel;

  /// No description provided for @reviewDueLimitLabel.
  ///
  /// In zh, this message translates to:
  /// **'复习上限'**
  String get reviewDueLimitLabel;

  /// No description provided for @reviewLimitInvalid.
  ///
  /// In zh, this message translates to:
  /// **'请输入 0–9999 的整数'**
  String get reviewLimitInvalid;

  /// No description provided for @saveLimits.
  ///
  /// In zh, this message translates to:
  /// **'保存'**
  String get saveLimits;

  /// No description provided for @reviewImageUnavailable.
  ///
  /// In zh, this message translates to:
  /// **'截图不可用'**
  String get reviewImageUnavailable;

  /// No description provided for @dataTabLabel.
  ///
  /// In zh, this message translates to:
  /// **'数据'**
  String get dataTabLabel;

  /// No description provided for @backupSectionTitle.
  ///
  /// In zh, this message translates to:
  /// **'自动备份'**
  String get backupSectionTitle;

  /// No description provided for @backupNeverRun.
  ///
  /// In zh, this message translates to:
  /// **'尚未创建备份；首次收藏或复习后会自动备份'**
  String get backupNeverRun;

  /// No description provided for @backupLastSuccess.
  ///
  /// In zh, this message translates to:
  /// **'最近备份：{time}'**
  String backupLastSuccess(String time);

  /// No description provided for @backupRetained.
  ///
  /// In zh, this message translates to:
  /// **'已保留 {count} 份备份'**
  String backupRetained(int count);

  /// No description provided for @backupLastFailure.
  ///
  /// In zh, this message translates to:
  /// **'最近备份失败：{time} · {reason}'**
  String backupLastFailure(String time, String reason);

  /// No description provided for @exportSectionTitle.
  ///
  /// In zh, this message translates to:
  /// **'导出数据档案'**
  String get exportSectionTitle;

  /// No description provided for @exportDescription.
  ///
  /// In zh, this message translates to:
  /// **'把全部学习数据（数据库、收藏截图、游戏配置与个人词典）打包成一个 ZIP 档案。'**
  String get exportDescription;

  /// No description provided for @exportButton.
  ///
  /// In zh, this message translates to:
  /// **'导出档案'**
  String get exportButton;

  /// No description provided for @exportWarningTitle.
  ///
  /// In zh, this message translates to:
  /// **'导出前请注意'**
  String get exportWarningTitle;

  /// No description provided for @exportWarningMessage.
  ///
  /// In zh, this message translates to:
  /// **'导出的档案未加密，其中可能包含游戏对话文本、截图、学习历史和个人词典内容。请妥善保管。'**
  String get exportWarningMessage;

  /// No description provided for @exportConfirm.
  ///
  /// In zh, this message translates to:
  /// **'继续导出'**
  String get exportConfirm;

  /// No description provided for @exportRunning.
  ///
  /// In zh, this message translates to:
  /// **'正在导出…'**
  String get exportRunning;

  /// No description provided for @exportCompleted.
  ///
  /// In zh, this message translates to:
  /// **'已导出 {members} 个条目（{sizeKb} KB）到：\n{path}'**
  String exportCompleted(int members, int sizeKb, String path);

  /// No description provided for @exportMediaMissing.
  ///
  /// In zh, this message translates to:
  /// **'注意：{count} 张截图文件缺失，未包含在档案中'**
  String exportMediaMissing(int count);

  /// No description provided for @restoreSectionTitle.
  ///
  /// In zh, this message translates to:
  /// **'从档案恢复'**
  String get restoreSectionTitle;

  /// No description provided for @restoreDescription.
  ///
  /// In zh, this message translates to:
  /// **'用之前导出的档案替换当前全部学习数据。恢复前会自动创建安全备份。'**
  String get restoreDescription;

  /// No description provided for @restoreButton.
  ///
  /// In zh, this message translates to:
  /// **'选择档案并恢复'**
  String get restoreButton;

  /// No description provided for @restoreWarningTitle.
  ///
  /// In zh, this message translates to:
  /// **'恢复前请注意'**
  String get restoreWarningTitle;

  /// No description provided for @restoreWarningMessage.
  ///
  /// In zh, this message translates to:
  /// **'恢复将用档案内容替换当前的全部学习数据，档案本身未加密。恢复期间请勿进行其他操作；恢复前会自动创建安全备份。'**
  String get restoreWarningMessage;

  /// No description provided for @restoreConfirm.
  ///
  /// In zh, this message translates to:
  /// **'继续恢复'**
  String get restoreConfirm;

  /// No description provided for @restoreRunning.
  ///
  /// In zh, this message translates to:
  /// **'正在恢复…'**
  String get restoreRunning;

  /// No description provided for @restoreCompleted.
  ///
  /// In zh, this message translates to:
  /// **'恢复完成：{members} 个条目、{media} 张截图。安全备份：{backup}'**
  String restoreCompleted(int members, int media, String backup);

  /// No description provided for @restoreReinstallRequired.
  ///
  /// In zh, this message translates to:
  /// **'以下内置语言资源需要重新安装：{resources}'**
  String restoreReinstallRequired(String resources);

  /// No description provided for @restoreRestartHint.
  ///
  /// In zh, this message translates to:
  /// **'恢复已生效；进行中的阅读与复习会话已重置。'**
  String get restoreRestartHint;

  /// No description provided for @cancelDataJob.
  ///
  /// In zh, this message translates to:
  /// **'取消任务'**
  String get cancelDataJob;
}

class _AppLocalizationsDelegate
    extends LocalizationsDelegate<AppLocalizations> {
  const _AppLocalizationsDelegate();

  @override
  Future<AppLocalizations> load(Locale locale) {
    return SynchronousFuture<AppLocalizations>(lookupAppLocalizations(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['zh'].contains(locale.languageCode);

  @override
  bool shouldReload(_AppLocalizationsDelegate old) => false;
}

AppLocalizations lookupAppLocalizations(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'zh':
      return AppLocalizationsZh();
  }

  throw FlutterError(
    'AppLocalizations.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
