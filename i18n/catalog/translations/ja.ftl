windows.about.app = windowsアプリ

windows.about.dayago = { $count ->
       *[other] { $count }日前
    }

windows.about.hourago = { $count ->
       *[other] { $count }時間前
    }

windows.about.journal = ジャーナル

windows.about.justnow = たった今

windows.about.lastseen = { $line } · 最後に確認: { $age }

windows.about.line0 = { $label } { $version }

windows.about.line1 = { $label } { $version } ({ $build })

windows.about.line2 = { $label } { $version } · { $platform }

windows.about.line3 = { $label } { $version } ({ $build }) · { $platform }

windows.about.line4 = { $label } { $version } · { $arch }

windows.about.line5 = { $label } { $version } ({ $build }) · { $arch }

windows.about.line6 = { $label } { $version } · { $platform } · { $arch }

windows.about.line7 = { $label } { $version } ({ $build }) · { $platform } · { $arch }

windows.about.minuteago = { $count ->
       *[other] { $count }分前
    }

windows.about.unknown = ジャーナルのバージョン不明

windows.addmore.browseall = ジャーナルのすべてのインポート機能を見る

windows.addmore.browsealldesc = 日記アプリ、ブログ、AIチャット、メモ、からだのデータ

windows.addmore.choosefiles = このPCのファイルを選択

windows.addmore.choosefilesdesc = PDF、音声、画像、またはアプリのエクスポート

windows.addmore.devicesunavailable = 現在、これらのソースを使っているほかのデバイスを読み込めません。

windows.addmore.empty = 「{ $query }」に一致するものはありません。

windows.addmore.guide = ガイド

windows.addmore.includesfamily = { $member }を含む

windows.addmore.loadingnote = ジャーナルを確認しています…

windows.addmore.localaudiodesc = マイクとコンピューターの音

windows.addmore.localbrowsersdesc = ブラウザで許可したサイトのページ

windows.addmore.localclaudecodedesc = Claude Codeで入力した内容、その前の返答、各セッションの最後の返答

windows.addmore.localcodexdesc = Codexで入力した内容、その前の返答、各セッションの最後の返答

windows.addmore.localfoldersdesc = 選んだフォルダのメモ、書類、画像

windows.addmore.localobsidiandesc = ローカルの保管庫（Vault）にあるMarkdownのメモ

windows.addmore.localscreendesc = 画面とアプリのアクティビティ

windows.addmore.localscreenshotsdesc = このPCに保存されたスクリーンショット

windows.addmore.needsjournal = ジャーナルが必要です

windows.addmore.offlinenote = 現在、ジャーナルに接続できません。このPCのソースとファイルのインポートは引き続き使えます。

windows.addmore.openfailed = 現在、ジャーナルを開けません。もう一度お試しください。

windows.addmore.openimports = ジャーナルでインポートを開く

windows.addmore.opensources = ジャーナルでソース画面を開く

windows.addmore.refusednote = ジャーナルがこのPCを受け付けなくなりました。もう一度ペアリングすると、ジャーナルに接続しているソース、アプリのインポート機能、ほかのデバイスのソースが表示されます。

windows.addmore.searcharia = ソース、アプリ、インポートを検索

windows.addmore.searchclear = 検索をクリア

windows.addmore.searchplaceholder = ソース、アプリ、エクスポートを検索

windows.addmore.sectionimports = 別のアプリからインポート

windows.addmore.sectionlocal = このPC上

windows.addmore.sectionlocalactive = すでにこのPCにあるもの

windows.addmore.sectionotherdevices = ほかのデバイスで利用できるもの

windows.addmore.sectionsyncs = ジャーナルに接続

windows.addmore.setup = セットアップ

windows.addmore.unpairednote = ジャーナルを接続すると、ジャーナルに接続しているソース、アプリのインポート機能、ほかのデバイスのソースが表示されます。

windows.addmore.unsupportednote = ここでジャーナルのソースとインポート機能を見るには、ジャーナルをアップデートしてください。

windows.addmore.usedon = 使用中: { $devices }

windows.agents.automationwarning = 自分で入力するセッションにだけ使ってください。ここで別のツールが{ $agent }を動かしたりラップしたりしている場合は、使わないでください。自動の入力は、自分の入力と同じに見えるためです。

windows.agents.checking = セッションを確認しています…

windows.agents.checkingdetail = { $agent }のセッションを確認しています…

windows.agents.choicehelper = 「オンのままにする」では、既存の履歴がジャーナルに入り、新しいセッションのためにソースはオンのままになります。「1回だけインポート」では、既存の履歴を1回取り込み、ソースはオフのままです。

windows.agents.claudecodebreath = solstoneアプリは、Claude Codeで入力した内容をその前の返答と一緒に受け取り、セッションで30分間やり取りがないと、そのセッションの最後の返答も受け取ります。そのすべてがジャーナルに入ります。ツールの出力と、非対話型またはSDKのセッションは含めません。Claude Codeに残っている会話履歴より古いプロンプトは、返答なしで届きます。

windows.agents.codexbreath = solstoneアプリは、Codexで入力した内容をその前の返答と一緒に受け取り、セッションで30分間やり取りがないと、そのセッションの最後の返答も受け取ります。そのすべてがジャーナルに入ります。ツールの出力と、非対話型またはSDKのセッションは含めません。

windows.agents.importing = 履歴をインポートしています…

windows.agents.importingdetail = { $agent }の履歴をインポートしています…

windows.agents.importonce = 1回だけインポート

windows.agents.keepon = オンのままにする

windows.agents.paused = solstoneアプリが一時停止中の間、一時停止しています。

windows.agents.staysinjournal = オフにしても、すでにジャーナルにあるものは残ります。

windows.agents.trouble = { $agent }のセッションで問題が発生しました。{ $agent }のセッションログを読み取れること、ジャーナルに接続できて最新の状態であることを確認して、もう一度お試しください。

windows.agents.troublesub = 完了できませんでした

windows.agents.turnoff = オフにする

windows.agents.waiting = { $count ->
       *[other] { $display }件が同期待ち
    }

windows.audio.enablemics = マイクをオンに戻す

windows.audio.micfaultdetail = 再試行しましたが、マイクの受け取りが停止しました。マイクの接続を確認してから、受け取りを再起動してください。

windows.audio.micfaulttile = マイクの受け取りが停止しました。

windows.audio.micsdisabled = すべてのマイクがオフになっています。

windows.audio.soundfaultdetail = 再試行しましたが、コンピューターの音の受け取りが停止しました。サウンド出力を確認してから、受け取りを再起動してください。

windows.audio.soundfaulttile = コンピューターの音の受け取りが停止しました。

windows.browser.discarded = 破棄済み
windows.browser.reopenfailed = もう一度試しましたが、このPCにあるブラウザのページはやはり読み取れませんでした。

windows.browser.storagefailed = このPCにあるブラウザのページを読み取れませんでした。何も削除されていません。

windows.dashboardlock.heading = ダッシュボードのロック

windows.dashboardlock.locked = ジャーナルのダッシュボードはロックされています

windows.dashboardlock.on = このPCのsolstoneアプリのジャーナルウィンドウでオンになっています。ブラウザで開いたページは、ジャーナルのPINも設定している場合にのみロックされます。

windows.dashboardlock.options = デバイスの設定を開く

windows.dashboardlock.paused = ダッシュボードのロックはオンですが、現在Windows Helloが設定されていないため、このアプリはダッシュボードをロックできません。ジャーナルのPINを設定している場合は、PINによるロックは有効です。「設定」の「サインイン オプション」でWindows Helloを設定するか、ここでダッシュボードのロックをオフにしてください。

windows.dashboardlock.pausedunavailable = ダッシュボードのロックはオンですが、現在このPCではデバイスのロック解除が利用できないため、このアプリはダッシュボードをロックできません。ジャーナルのPINでは引き続きロックできます。まだ設定していない場合はジャーナルの設定で設定するか、ここでダッシュボードのロックをオフにしてください。

windows.dashboardlock.pin = 代わりにジャーナルのPINを使う

windows.dashboardlock.reason = ジャーナルのダッシュボードのロックを解除

windows.dashboardlock.retry = ロックの解除が完了しませんでした。もう一度お試しください。

windows.dashboardlock.setup = ここでデバイスのロック解除を使うには、windowsのサインイン オプションでWindows Helloを設定してください。ジャーナルの設定で、ジャーナルのPINを設定することもできます。

windows.dashboardlock.toggle = Windows Helloでロックを解除

windows.dashboardlock.turnoff = ダッシュボードのロックをオフにする

windows.dashboardlock.unavailable = このPCでは、Windows Helloは利用できません。ダッシュボードをロックするには、ジャーナルの設定でジャーナルのPINを設定してください。

windows.desktop.shared.about.journalunknown = ジャーナルのバージョン不明

windows.desktop.shared.about.opensourcelocalfirst = オープンソースで、ローカルファーストです。

windows.desktop.shared.about.pendingsettingstab = ジャーナル

windows.desktop.shared.about.setupwelcomebody1 = 共有したものをsolstoneアプリが受け取り、そのすべてがジャーナルに入ります。

windows.desktop.shared.about.textcontent = コピー

windows.desktop.shared.about.textcontent2 = コピーできませんでした。テキストを選択してコピーしてください。

windows.desktop.shared.app.aboutsolstone = solstoneについて

windows.desktop.shared.app.emptytext = まだありません

windows.desktop.shared.app.frontendorigin = 設定

windows.desktop.shared.app.justnow = たった今

windows.desktop.shared.app.microphonemodeoff = オフ

windows.desktop.shared.app.notpaired = 未ペアリング

windows.desktop.shared.app.offlinetitle = ジャーナルに接続できません

windows.desktop.shared.app.settingsdiagnosticson = オン

windows.desktop.shared.app.sourcestitle = ソース

windows.desktop.shared.copy.audiosourcesystem = システムの音声

windows.desktop.shared.copy.checkagain = もう一度確認

windows.desktop.shared.copy.choosedevice = デバイスを選択

windows.desktop.shared.copy.decidingtitle = 選択を保存しています

windows.desktop.shared.copy.decisionrefusedbody = ジャーナルがこの選択を適用できませんでした。現在の接続は引き続き使えます。

windows.desktop.shared.copy.decisionrefusedtitle = 選択の確認が必要です

windows.desktop.shared.copy.decisionunknownbody = ジャーナルはまだ結果を確認していません。

windows.desktop.shared.copy.decisionunknowntitle = 選択を確認しています

windows.desktop.shared.copy.deferchoice = 今はしない

windows.desktop.shared.copy.journalmarkconfirmbutton = はい、自分のジャーナルです

windows.desktop.shared.copy.journalmarkconfirmquestion = ジャーナルと一致していますか？

windows.desktop.shared.copy.journalmarkmismatchbutton = 一致しません

windows.desktop.shared.copy.journalmarkunverifiedcancelbutton = ペアリングをキャンセル

windows.desktop.shared.copy.journalmarkunverifiedcontinuebutton = それでも続ける

windows.desktop.shared.copy.journalmarkunverifiedtitle = 確認できませんでした

windows.desktop.shared.copy.keepboth = 両方残す

windows.desktop.shared.copy.listunavailablebody = ジャーナルのデバイスを読み込めませんでした。ジャーナルに接続できるときに、もう一度お試しください。

windows.desktop.shared.copy.listunavailabletitle = デバイスは利用できません

windows.desktop.shared.copy.offlinebody = 送信待ちのものはこのPCに残ります。ジャーナルに接続できるときに、もう一度お試しください。

windows.desktop.shared.copy.pickerempty = ほかにペアリング済みのデバイスはありません

windows.desktop.shared.copy.replaceconfirmbody = このPCが、選択したデバイスの名前と、ジャーナル内の履歴を引き継ぎます。選択したデバイスはジャーナルにアクセスできなくなります。

windows.desktop.shared.copy.replaceconfirmtitle = 「{ $selecteddevicelabel }」を置き換えますか？

windows.desktop.shared.copy.replaceconfirmtitlefallback = 選択したデバイスを置き換えますか？

windows.desktop.shared.copy.replacedevice = デバイスを置き換える

windows.desktop.shared.copy.replaceofferbody = 両方残すことも、このデバイスで置き換えるデバイスを選ぶこともできます。

windows.desktop.shared.copy.replaceoffertitle = お使いのデバイスのどれかを、これに置き換えますか？

windows.desktop.shared.copy.settingsjournalopen = ジャーナルを開く

windows.desktop.shared.copy.settingslogexportsave = コピーを保存…

windows.desktop.shared.copy.settingslogexporttitle = 最近のログ

windows.desktop.shared.copy.settingstabattentiona11y = 確認が必要です

windows.desktop.shared.copy.settingstabupdatesdonea11y = solstoneは最新の状態です

windows.desktop.shared.copy.setupapplabel = solstoneアプリ

windows.desktop.shared.copy.setupback = 戻る

windows.desktop.shared.copy.setupconnectedtoyourjournal = ジャーナルに接続済み

windows.desktop.shared.copy.setupcontinue = 続ける

windows.desktop.shared.copy.setupjournalcardheading = ジャーナル

windows.desktop.shared.copy.setupmicrophoneheadline = 会話を共有

windows.desktop.shared.copy.setupopenyourjournal = ジャーナルを開く

windows.desktop.shared.copy.setupscreenframecaption = 少し前の画面

windows.desktop.shared.copy.setupwelcomebody2 = ジャーナルはいつも非公開で、自分だけのものです。

windows.desktop.shared.copy.setupwindowtitle = solstoneのセットアップ

windows.desktop.shared.copy.sourcesbrowserconnectednow = オン

windows.desktop.shared.copy.sourcesbrowserdiscard = ジャーナルに入らないページを破棄

windows.desktop.shared.copy.sourcesbrowserdiscardcommit = ページを破棄

windows.desktop.shared.copy.sourcesbrowserdiscardconfirm = ジャーナルに接続していてもジャーナルに入らないブラウザのページは、このPCから削除されます。

windows.desktop.shared.copy.sourcesbrowserheld = 現在、ブラウザの新しいページは受け取っていません。

windows.desktop.shared.copy.sourcesbrowserpages = ブラウザのページ

windows.desktop.shared.copy.storageunavailablebody = このPCは保存済みの接続を読み取れませんでした。送信待ちのものは削除されていません。

windows.desktop.shared.copy.storageunavailabletitle = 保存済みの接続は利用できません

windows.desktop.shared.copy.targetmissingbody = そのデバイスは、もうジャーナルの一覧にありません。別のデバイスを選ぶか、両方残してください。

windows.desktop.shared.copy.targetmissingtitle = デバイスはもう利用できません

windows.desktop.shared.copy.technicaldetails = 技術的な詳細

windows.desktop.shared.copy.text = { $value } · { $value2 }

windows.desktop.shared.copy.tryagain = 再試行

windows.desktop.shared.settings.add = 追加

windows.desktop.shared.settings.excludedapps = 除外するアプリ

windows.desktop.shared.settings.gethelp = ヘルプを見る

windows.desktop.shared.settings.help = ヘルプ

windows.desktop.shared.settings.reportaproblem = 問題を報告

windows.desktop.shared.settings.textcontent = 再試行

windows.desktop.shared.settings.updates = アップデート

windows.desktop.shared.settings.windowtitles = ウィンドウのタイトル

windows.desktop.shared.setup.cancel = キャンセル

windows.desktop.shared.setup.pair = ペアリング

windows.desktop.shared.setup.startatlogin = ログイン時に開く

windows.desktop.shared.setup.wizardpausefailure = 一時停止

windows.desktop.shared.setup.wizardpausefailure2 = 再開

windows.desktop.shared.updates.automaticupdates = 自動アップデート

windows.desktop.shared.updates.checkforupdatesautomatically = アップデートを自動で確認

windows.desktop.shared.updates.checknow = 今すぐ確認

windows.desktop.shared.updates.dismiss = 閉じる

windows.desktop.shared.updates.download = ダウンロード

windows.desktop.shared.updates.downloadupdatesinthebackground = アップデートをバックグラウンドでダウンロード

windows.desktop.shared.updates.everyday = 毎日

windows.desktop.shared.updates.everymonth = 毎月

windows.desktop.shared.updates.everyweek = 毎週

windows.desktop.shared.updates.howoften = 頻度

windows.desktop.shared.updates.nevercheckedforupdates = アップデートはまだ確認していません

windows.desktop.shared.updates.textcontent = 全文をオンラインで読む

windows.desktop.shared.updates.whatsnew = 新機能

windows.exclusions.activity = { $count ->
       *[other] このセッションで、画面の画像{ $display }枚をジャーナルに入れませんでした
    }

windows.exclusions.redactedcount = { $count ->
       *[other] 除外したウィンドウを黒塗りにした画像が、ほかに{ $display }枚ジャーナルに入りました
    }

windows.export.savingfromjournal = ジャーナルのコピーを保存しています。

windows.folders.addfolder = フォルダを追加

windows.folders.addfolderplus = + フォルダを追加

windows.folders.allfolders = すべてのフォルダ

windows.folders.alreadyadded = { $folder }はすでに追加されています。

windows.folders.back = フォルダ

windows.folders.backfillstatus = 最近の日が先に処理され、それより前の日はそのあとに処理されます。進行状況は、ジャーナルの「状態」で確認できます。

windows.folders.bringinmany = { $count }件を取り込む

windows.folders.bringinolder = 以前のファイルを取り込む

windows.folders.bringinone = 1件を取り込む

windows.folders.cantreadmany = ファイル{ $count }個を読み取れませんでした。

windows.folders.cantreadone = ファイル1個を読み取れませんでした。

windows.folders.checkingfolder = このフォルダを確認しています…

windows.folders.chooseatleastone = 取り込む種類を1つ以上選んでください。

windows.folders.cloud.confirmaction = オンラインのみのファイルをダウンロード

windows.folders.cloud.confirmbody = オンにすると、内容を取り込めるファイルがダウンロードされ、ジャーナルに入れられるようになります。ジャーナルにファイルが入ると、solstoneアプリは、ダウンロードしたコピーに変更がなければ、それを削除して空き容量を増やすようwindowsに依頼します。すでに持っていたファイル、またはこのPCに残すことにしたファイルはそのまま残ります。従量制課金接続のときと、バッテリー節約機能がオンの間は、ダウンロードは一時停止します。

windows.folders.cloud.confirmsize = 約{ $size }をダウンロードします。

windows.folders.cloud.confirmtitle = オンラインのみのファイルをダウンロードしますか？

windows.folders.cloud.downloadingmany = オンラインのみのファイル{ $count }個がダウンロードを待っています。

windows.folders.cloud.downloadingone = オンラインのみのファイル1個がダウンロードを待っています。

windows.folders.cloud.heading = オンラインのみのファイル

windows.folders.cloud.offnote = オンラインのみのファイルは、このPCで開くか、これをオンにするまでクラウドに残ります。種類またはサイズにより詳細のみで入るファイルは、ダウンロードせずにそのまま入ります。

windows.folders.cloud.onnote = 内容を取り込めるファイルだけがダウンロードされます。ジャーナルにファイルが入ると、solstoneアプリは、ダウンロードしたコピーに変更がなければ、それを削除して空き容量を増やすようwindowsに依頼します。従量制課金接続のときと、バッテリー節約機能がオンの間は、ダウンロードは一時停止します。

windows.folders.cloud.pausedbatterymany = オンラインのみのファイル{ $count }個が待機中です。バッテリー節約機能がオンの間、ダウンロードは一時停止します。

windows.folders.cloud.pausedbatteryone = オンラインのみのファイル1個が待機中です。バッテリー節約機能がオンの間、ダウンロードは一時停止します。

windows.folders.cloud.pausedmeteredmany = オンラインのみのファイル{ $count }個が待機中です。従量制課金接続では、ダウンロードは一時停止します。

windows.folders.cloud.pausedmeteredone = オンラインのみのファイル1個が待機中です。従量制課金接続では、ダウンロードは一時停止します。

windows.folders.cloud.pausedofflinemany = オンラインのみのファイル{ $count }個は、このPCがオンラインになってジャーナルに接続するまで待機します。

windows.folders.cloud.pausedofflineone = オンラインのみのファイル1個は、このPCがオンラインになってジャーナルに接続するまで待機します。

windows.folders.cloud.previewoffmany = ほかにファイル{ $count }個がオンラインのみです（{ $size }）。このPCで開くか、ダウンロードを許可しない限り入りません。

windows.folders.cloud.previewoffone = ほかにファイル1個がオンラインのみです（{ $size }）。このPCで開くか、ダウンロードを許可しない限り入りません。

windows.folders.cloud.previewonmany = このうち{ $count }個は、先にこのPCにダウンロードされます（{ $size }）。

windows.folders.cloud.previewonone = このうち1個は、先にこのPCにダウンロードされます（{ $size }）。

windows.folders.cloud.toggle = オンラインのみのファイルをダウンロード

windows.folders.cloud.waitingoffmany = ファイル{ $count }個はオンラインのみのため、まだ取り込めません。

windows.folders.cloud.waitingoffone = ファイル1個はオンラインのみのため、まだ取り込めません。

windows.folders.estdaysmany = { $count }日

windows.folders.estdaysone = 1日

windows.folders.estgloss = 5分以内に続けて変更されたファイルは、1つの区間を共有します。詳細のみのファイルは思考を使いません。

windows.folders.estheading = ジャーナルでの処理の見積もり

windows.folders.estoffline = ジャーナルがオフラインの間、ジャーナルの見積もりは利用できません。このまま確定することもでき、その場合ファイルはこのPCで待機します。

windows.folders.estsegmentsmany = 区間約{ $count }個

windows.folders.estsegmentsone = 区間約1個

windows.folders.estthoughtsmany = 思考約{ $count }回

windows.folders.estthoughtsone = 思考約1回

windows.folders.estunpaired = 見積もりを見るには、ジャーナルを接続してください。このまま確定することもでき、その場合ファイルはこのPCで待機します。

windows.folders.estvalues = { $segments } · { $days } · { $thoughts }

windows.folders.facetheading = 分野（任意）

windows.folders.facethelpactive = このフォルダの新しい区間は{ $facet }に入ります。

windows.folders.facethelpnone = 分野を選ぶと、今後このフォルダの区間にその分野が追加されます。

windows.folders.facethelpsetup = このフォルダから取り込んだ区間は{ $facet }に入ります。

windows.folders.facetjournalupdate = 分野を選ぶには、ジャーナルをアップデートしてください。

windows.folders.facetnone = なし

windows.folders.facetoffline = ジャーナルから分野を読み込めませんでした。

windows.folders.facetunpaired = 分野を選ぶには、ジャーナルを接続してください。

windows.folders.fallbackmany = ファイル{ $count }個の内容を追加できなかったため、詳細だけが入りました。

windows.folders.fallbackone = ファイル1個の内容を追加できなかったため、詳細だけが入りました。

windows.folders.finishsetup = { $folder }のセットアップを完了してください。

windows.folders.folderlabel = フォルダ

windows.folders.frombefore = 今日より前の分

windows.folders.intro = オンの間、solstoneアプリは選んだフォルダの変更を受け取り、5分間の区間にしてジャーナルに追加します。

windows.folders.journalupdate = ジャーナルのアップデートを待っています。変更はこのPCで待機します。

windows.folders.kind.documents = 書類

windows.folders.kind.documents.desc = PDFや長めのテキスト文書などのファイル。内容が1時間変更されないと、改訂した内容が入ります。

windows.folders.kind.notes = メモ

windows.folders.kind.notes.desc = Markdownとテキストのメモ。編集すると、変更が入ります。

windows.folders.kind.other = ほかのファイル（名前と詳細のみ）

windows.folders.kind.other.desc = インストーラー、音声、動画、そのほかのファイル。名前、サイズ、ファイルの詳細だけが入り、ファイルの中身が入ることはありません。

windows.folders.kind.photos = 写真

windows.folders.kind.photos.desc = 写真とそのほかの画像。

windows.folders.kind.screenshots = スクリーンショット

windows.folders.kind.screenshots.desc = このフォルダに保存されたスクリーンショット。

windows.folders.kind.transcripts = 文字起こし

windows.folders.kind.transcripts.desc = 字幕と保存済みの文字起こし。

windows.folders.kindsgoingforward = これらの種類の変更は、今後の分から適用されます。すでにジャーナルにあるものは残ります。

windows.folders.many = フォルダ{ $count }個

windows.folders.missing = { $folder }は、もうこのPCにありません。

windows.folders.needattentionmany = フォルダ{ $count }個の確認が必要です

windows.folders.norepeat = すでにジャーナルにある項目が、もう一度取り込まれることはありません。

windows.folders.nothinguntilconfirm = 確定するまで、このフォルダからは何も入りません。

windows.folders.off = このフォルダはオフです。すでにジャーナルにあるものは残ります。

windows.folders.oncount = { $count ->
       *[other] { $count }個オン
    }

windows.folders.oneintro = オンの間、solstoneアプリは{ $folder }の変更を受け取り、5分間の区間にしてジャーナルに追加します。

windows.folders.openfolder = { $folder }を開く

windows.folders.otheroff = 選んだ種類だけが入ります。ジャーナルが読み取れないファイルがある場合も、そのファイルの詳細は入ります。

windows.folders.otheron = ほかのファイルをオンにしている場合、オフにした種類と64 MBを超えるファイルは、名前と詳細だけが入ります。

windows.folders.overlapbody = 両方の場所にあるファイルは、ジャーナルに2回入る可能性があります。別のフォルダを選ぶことも、このままこのフォルダを使うこともできます。

windows.folders.overlapchoose = 別のフォルダを選択

windows.folders.overlapfact.folder = { $name }フォルダと重なっています。

windows.folders.overlapfact.obsidian = Obsidianの保管庫（Vault）「{ $name }」と重なっています。

windows.folders.overlapfact.screenshots = スクリーンショットのフォルダ（{ $name }）と重なっています。

windows.folders.overlapheading.folder = このフォルダは{ $name }フォルダと重なっています。

windows.folders.overlapheading.obsidian = このフォルダはObsidianの保管庫（Vault）「{ $name }」と重なっています。

windows.folders.overlapheading.screenshots = このフォルダはスクリーンショットのフォルダ（{ $name }）と重なっています。

windows.folders.overlapoverride = このままこのフォルダを使う

windows.folders.pageprogresscount = { $count ->
       *[other] { $total }件中{ $done }件がジャーナルにあります
    }

windows.folders.pausedcomputer = 変更はこのPCで待機します。

windows.folders.pausedcount = { $count ->
       *[other] { $count }個一時停止中
    }

windows.folders.pausedfolder = このフォルダの同期を一時停止しました。再開するまで、変更はこのPCで待機します。

windows.folders.pauselabel = 同期を一時停止

windows.folders.photos.chooseinjournal = 取り込む内容を選択

windows.folders.photos.chooseolderinjournal = ジャーナルで以前の写真を選択

windows.folders.photos.exportgeneric = 写真のエクスポートのようです。詳しくは、ジャーナルを開いてください。

windows.folders.photos.exporttakeout = Google Takeoutのエクスポートのようです。詳しくは、ジャーナルを開いてください。

windows.folders.photos.futureonlynote = 今後追加される新しい写真に適用されます。以前の写真は、スキャンしてジャーナルで選ばない限り、そのままです。

windows.folders.photos.heading = このフォルダの写真

windows.folders.photos.interpretation = フォルダの種類

windows.folders.photos.interpretationnote = 個人の写真コレクションでは、このフォルダにある日付のある写真の中からジャーナルが選べます。混在フォルダでは、日付があって、プラスの評価、キャプション、キーワードのいずれかが付いている写真か、ジャーナルで含めた写真でない限り、写真は含めません。

windows.folders.photos.keeporiginals = 元の写真ファイルを残す

windows.folders.photos.keeporiginalsnote = デフォルトでは、選んだ写真の小さなコピーが入ります。オンにすると、今後新しく選んだ写真について、元のファイル（対応している形式で最大64 MB）を残します。すでにジャーナルにある写真はそのままです。

windows.folders.photos.mixed = 混在フォルダ

windows.folders.photos.openjournal = ジャーナルで開く

windows.folders.photos.personal = 個人の写真コレクション

windows.folders.photos.scanolder = 以前の写真をスキャン

windows.folders.photos.setupintro = solstoneアプリは、ここに何があるかをジャーナルが数えられるように、まず写真の詳細をスキャンします。今後は条件に合う新しい写真が入り、以前の写真は、どこまでさかのぼるかをジャーナルで選ぶまでそのままです。

windows.folders.photos.spanactivityonly = この期間は、このフォルダにある写真以外のすべてに適用されます。以前の写真はそのままです。

windows.folders.photos.status = { $count ->
       *[other] 選んだ写真{ $selected }枚中{ $inJournal }枚がジャーナルにあります
    }

windows.folders.photos.statuschoose = スキャンが完了しました。ジャーナルを開いて枚数を確認し、取り込む内容を選んでください。

windows.folders.photos.statusinjournal = { $count ->
       *[other] 写真{ $display }枚がジャーナルにあります
    }

windows.folders.photos.statusnewonlyolder = 新しい写真を待っています。ジャーナルを開いて枚数を確認し、以前の写真を選んでください。

windows.folders.photos.statusnone = 選んだ写真はまだありません。

windows.folders.photos.statusolderscanned = 以前の写真のスキャンが完了しました。ジャーナルを開いて枚数を確認し、どこまでさかのぼるかを選んでください。

windows.folders.photos.statusoriginals = { $count ->
       *[other] 元のファイル{ $display }個を選択済み
    }

windows.folders.photos.statuspaused = 写真の選択は一時停止中です。現在は写真は入りません。

windows.folders.photos.statusscanning = 写真の詳細をスキャンしています… スキャン中は、写真は入りません。

windows.folders.photos.statusscanpaused = 写真のスキャンは一時停止中です。詳細のスキャンを完了するには、再開してください。

windows.folders.photos.statusundated = { $count ->
       *[other] 撮影日のない写真が{ $display }枚あります。ジャーナルで確認してください。
    }

windows.folders.photos.statuswaitingnew = 新しい写真を待っています。

windows.folders.photos.unavailablecount = { $count ->
       *[other] 写真{ $display }枚は利用できません
    }

windows.folders.photos.useselection = ジャーナルを使って写真を選ぶ

windows.folders.photos.useselectionoff = 既存の写真はそのままです。オンにすると、今後追加される新しい写真にだけ適用されます。

windows.folders.photos.useselectionon = solstoneアプリは、ファイル全体を読み取る前に写真の詳細を読み取り、どの写真を取り込むかをジャーナルが選べるようにします。

windows.folders.photos.waitingdevice = { $count ->
       *[other] 写真{ $display }枚がこのPCで待機中
    }

windows.folders.pickertitle = フォルダを選択

windows.folders.preview = プレビュー

windows.folders.previewboth = { $content } · { $meta }

windows.folders.previewcontentone = 内容ありのファイル1個（{ $size }）

windows.folders.previewcontentonly = 内容ありのファイル{ $content }個（{ $size }）

windows.folders.previewcount = { $count }件

windows.folders.previewcountone = 1件

windows.folders.previewfailed = このフォルダを読み取れず、中身を数えられませんでした。

windows.folders.previewfrom = { $date }から

windows.folders.previewmetaone = ほかのファイル1個（詳細のみ）

windows.folders.previewmetaonly = ほかのファイル{ $meta }個（詳細のみ）

windows.folders.previewspan = { $count }件 · { $start }～{ $end }

windows.folders.previewspanone = 1件 · { $start }～{ $end }

windows.folders.previewzero = 選択した既存の項目は0件

windows.folders.refused = solstoneアプリはこのフォルダを開けません。別のフォルダを選択してください。

windows.folders.remove = フォルダを外す

windows.folders.removebody = このフォルダからは、これ以上何もジャーナルに入りません。すでにジャーナルにあるものは残り、{ $folder }の中身は何も変わりません。

windows.folders.removeheading = { $folder }をsolstoneアプリから外しますか？

windows.folders.resumelabel = 同期を再開

windows.folders.scopenote = サブフォルダも含みます。ダウンロードが終わっていないファイルは完了するまで待機し、隠しファイルはスキップされます。

windows.folders.spanall = すべて

windows.folders.spannothing = 今日より前はなし

windows.folders.spansixmonths = 過去6か月間

windows.folders.spanthirty = 過去30日間

windows.folders.spanyear = 過去1年間

windows.folders.startfromtoday = 今日から始める

windows.folders.stays = フォルダからファイルを削除しても、一時停止しても、オフにしても、すでにジャーナルにあるものは残ります。

windows.folders.tileprogresscount = { $count ->
       *[other] { $folder } · { $total }件中{ $done }件がジャーナルにあります
    }

windows.folders.tiletitle = フォルダ

windows.folders.two = { $first }、{ $second }

windows.folders.unpaired = ジャーナルを接続するまで、変更はこのPCで待機します。

windows.folders.unreadable = { $folder }を読み取れません。

windows.folders.waitingcount = { $count ->
       *[other] { $display }件が同期待ち
    }

windows.folders.whatcomesin = 取り込む内容

windows.glow.close.a11y = glowを閉じる

windows.glow.editor.placeholder.a11y = 入力した考え

windows.glow.guide.desktop.body = 音声モードではマイクがオンになり、共有したものは直接ジャーナルに入ります。glowを使うと、自分の声をジャーナルに教えることにもなります。

windows.glow.guide.desktop.body.micdenied = マイクへのアクセスがオフのため、glowは文字入力モードで開きます。入力した内容は直接ジャーナルに入ります。

windows.glow.guide.desktop.cta = わかりました

windows.glow.guide.desktop.title = glowのしくみ

windows.glow.guide.footer.desktop = 文字を入力すると、マイクはミュートされます。ほかへの切り替え、最小化、画面のロックでも、glowは終わります。

windows.glow.guide.footer.shortcuts.desktop = glowの設定でキーボードショートカットを設定すると、どこからでもglowを開けます。

windows.glow.guide.motion.pause.a11y = アニメーションを一時停止

windows.glow.guide.motion.play.a11y = アニメーションを再生

windows.glow.guide.tile.finish.caption.winlinux = Esc、Ctrl+W、または右上にカーソルを合わせて×

windows.glow.guide.tile.finish.title = 終える

windows.glow.guide.tile.open.caption.windows = アプリ内でCtrl+G · 通知領域

windows.glow.guide.tile.open.title = glowを開く

windows.glow.guide.tile.type.caption.desktop = 中央をクリックするか、文字を入力

windows.glow.guide.tile.type.title = 代わりに文字を入力

windows.glow.guide.tile.voice.caption.winlinux = 端をクリックするか、Ctrl+Shift+M

windows.glow.guide.tile.voice.title = 音声に戻る

windows.glow.menu.item = glowを開く

windows.glow.mode.type.a11y = 文字入力に切り替える

windows.glow.mode.voice.a11y = 音声に切り替える

windows.glow.name = glow

windows.glow.settings.guide.button = glowのしくみを表示

windows.glow.settings.inputs.heading = 入力

windows.glow.settings.mic.default = システムのデフォルト

windows.glow.settings.mic.denied = マイクへのアクセスはオフです

windows.glow.settings.mic.label = マイク

windows.glow.settings.mic.listfailed = マイクを一覧表示できませんでした

windows.glow.settings.mic.none = マイクが見つかりません

windows.glow.settings.mic.selectedmissing = { $name }は接続されていません

windows.glow.settings.openossettings = 設定を開く

windows.glow.settings.savefailed = glowの設定を保存できませんでした。しばらくしてから、もう一度お試しください。

windows.glow.settings.scene.garden = 庭

windows.glow.settings.scene.heading = シーン

windows.glow.settings.scene.stars = 星

windows.glow.settings.sensitivity.heading = 声の感度

windows.glow.settings.sensitivity.help = 静かな声に、シーンがどのくらい強く反応するかを設定します。

windows.glow.settings.sensitivity.reset = 3xにリセット

windows.glow.settings.shortcut.heading = キーボードショートカット

windows.glow.settings.shortcut.help = このコンピューターのどこからでもglowを開きます。

windows.glow.settings.title = glow

windows.glow.state.micdenied.desktop = マイクはオフです · 文字入力のみ

windows.glow.state.miclost = マイクの接続が切れました · 文字入力に切り替えました

windows.glow.state.micmissing = マイクが見つかりません · 文字入力のみ

windows.glow.state.micselectedmissing = 選択したマイクは接続されていません · 文字入力のみ

windows.glow.state.micunavailable = マイクは利用できません · 文字入力のみ

windows.glow.state.notready = このデバイスでは、glowの準備がまだできていません。ジャーナルからのセットアップをまだ完了する必要があります。

windows.glow.state.notready.retry = 再試行

windows.glow.state.openfailed = 現在、glowを開けません。しばらくしてから、もう一度お試しください。

windows.glow.state.savefailed.generic = このデバイスにglowを保存できませんでした。しばらくしてから、もう一度お試しください。

windows.glow.state.savefailed.storagefull = ストレージがいっぱいのため、glowを保存できませんでした。このデバイスの空き容量を増やして、もう一度お試しください。

windows.glow.state.sendconflict = glowをジャーナルに追加できなかったため、このデバイスに残っています。

windows.home.addmoresub = このPC、ジャーナル、インポート

windows.home.allpausedcount = { $count ->
       *[other] 一時停止中（{ $display }）
    }

windows.home.allrunningcount = { $count ->
       *[other] バックグラウンドで実行中（{ $display }）
    }

windows.home.discoverynotnow = 今はしない

windows.home.discoveryobsidianheading = このPCで見つかりました: Obsidian

windows.home.discoveryobsidianmany = { $count ->
       *[other] このPCでObsidianの保管庫（Vault）が{ $display }個見つかりました。
    }

windows.home.discoveryobsidianone = Obsidianをオンにすると、{ $vault }のメモをジャーナルに取り込めます。

windows.home.discoveryturnon = オンにする

windows.home.pausedcount = { $count ->
       *[other] { $display }個が一時停止中
    }

windows.home.runningcount = { $count ->
       *[other] { $display }個がバックグラウンドで実行中
    }

windows.home.runningpausedpair = { $running }、{ $paused }

windows.home.tile.a11y.hint = このタイルを開きます

windows.home.tile.a11y.kind = タイル

windows.home.tile.a11y.moved = { $count }個中{ $position }番目に移動しました

windows.home.tile.menu.earlier = 前へ移動

windows.home.tile.menu.later = 後ろへ移動

windows.home.tile.menu.unpin = ホームから外す

windows.home.tile.offline = 接続すると開きます

windows.home.tile.origin.agent = 作成元: { $agent }

windows.home.tile.origin.file = ファイルから追加

windows.home.tile.origin.record = @{ $handle }より

windows.home.tile.origin.record.nohandle = 公開タイル

windows.import.allhistory = ジャーナルのすべてのインポート履歴

windows.import.cancelaction = キャンセル

windows.import.cancelactiona11y = { $name }をキャンセル

windows.import.discovery.a11ydismiss = { $name }を無視

windows.import.discovery.a11yimport = { $name }をインポート

windows.import.discovery.a11yimportblogger = { $name }からBloggerをインポート

windows.import.discovery.a11yimportkeep = { $name }からGoogle Keepをインポート

windows.import.discovery.a11yimportkeepblogger = { $name }からGoogle KeepとBloggerをインポート

windows.import.discovery.a11yrecover = { $name }を再表示

windows.import.discovery.a11yreveal = { $name }をエクスプローラーで表示

windows.import.discovery.actioncancel = キャンセル

windows.import.discovery.actioncheckagain = もう一度確認

windows.import.discovery.actioncheckanother = 別のフォルダを確認…

windows.import.discovery.actioncheckdefault = { $folder }を確認

windows.import.discovery.actionchecknow = 今すぐ確認

windows.import.discovery.actionchooseanother = 別のフォルダを選択…

windows.import.discovery.actionchoosefolder = フォルダを選択…

windows.import.discovery.actionchooselocal = ローカルフォルダを選択…

windows.import.discovery.actionclose = 結果を閉じる

windows.import.discovery.actiondismiss = 無視

windows.import.discovery.actionimport = インポート…

windows.import.discovery.actionimportblogger = Bloggerをインポート…

windows.import.discovery.actionimportkeep = Google Keepをインポート…

windows.import.discovery.actionimportkeepblogger = Google KeepとBloggerをインポート…

windows.import.discovery.actionreveal = エクスプローラーで表示

windows.import.discovery.actionshowagain = 再表示

windows.import.discovery.actionswitchrepeat = 繰り返しの確認を{ $folder }に切り替える

windows.import.discovery.actiontryagain = 再試行

windows.import.discovery.actionturnoff = オフにする

windows.import.discovery.alldismissed = この確認で見つかった候補は、すべて無視しました。

windows.import.discovery.cancelled = 確認をキャンセルしました。

windows.import.discovery.checkedheader = { $folder }を確認済み · { $when }

windows.import.discovery.checkingdetail = ファイル名と、ローカルのZIPのファイル一覧を読み取っています。

windows.import.discovery.checkingfolder = { $folder }を確認しています…

windows.import.discovery.confirmbtnentire = ファイル全体をインポート

windows.import.discovery.confirmbtnfile = ファイルをインポート

windows.import.discovery.confirmbtnleave = ここに残す

windows.import.discovery.confirmbtnsendentire = ファイル全体を送信

windows.import.discovery.confirmdestination = 取り込み先

windows.import.discovery.confirmhealthsized = { $size }のファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを1時間保管するため、何かを追加する前にプレビューして確認できます。実行が終わると、ジャーナルはアップロードしたコピーを自動で削除します。

windows.import.discovery.confirmhealthunsized = ファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを1時間保管するため、何かを追加する前にプレビューして確認できます。実行が終わると、ジャーナルはアップロードしたコピーを自動で削除します。

windows.import.discovery.confirmmixedbloggersized = このインポートで取り込むのはBloggerのみですが、{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmmixedbloggerunsized = このインポートで取り込むのはBloggerのみですが、ファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmmixedgeminisized = このインポートで取り込むのはGeminiのアクティビティのみですが、{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。ただし、ジャーナルでGeminiの「元のファイルを残す」がオンの場合は削除しません。

windows.import.discovery.confirmmixedgeminiunsized = このインポートで取り込むのはGeminiのアクティビティのみですが、ファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。ただし、ジャーナルでGeminiの「元のファイルを残す」がオンの場合は削除しません。

windows.import.discovery.confirmmixedkeepbloggersized = このインポートで取り込むのはGoogle KeepとBloggerのみですが、{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmmixedkeepbloggerunsized = このインポートで取り込むのはGoogle KeepとBloggerのみですが、ファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmmixedkeepsized = このインポートで取り込むのはGoogle Keepのみですが、{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmmixedkeepunsized = このインポートで取り込むのはGoogle Keepのみですが、ファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmregularautoremovesized = この{ $size }のファイルは、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmregularautoremoveunsized = このファイルは、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmregularkeepablesized = この{ $size }のファイルは、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。ただし、ジャーナルでこの形式の「元のファイルを残す」がオンの場合は削除しません。

windows.import.discovery.confirmregularkeepableunsized = このファイルは、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。ただし、ジャーナルでこの形式の「元のファイルを残す」がオンの場合は削除しません。

windows.import.discovery.confirmwithphotosbloggersized = Google フォトも含む{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはBloggerのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmwithphotosbloggerunsized = Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはBloggerのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmwithphotoskeepbloggersized = Google フォトも含む{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle KeepとBloggerのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmwithphotoskeepbloggerunsized = Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle KeepとBloggerのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmwithphotoskeepsized = Google フォトも含む{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle Keepのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.confirmwithphotoskeepunsized = Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle Keepのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

windows.import.discovery.defermark = エクスポートを確認する前に、ジャーナルのしるしを確認してください。手動でファイルを選ぶことはできます。

windows.import.discovery.deferoffline = 現在ジャーナルに接続できないため、ジャーナルがどのエクスポート形式に対応しているかを、このアプリは確認できません。手動でファイルを選ぶか、接続してからもう一度お試しください。

windows.import.discovery.deferunpaired = ここでエクスポートを見つけるには、ジャーナルを接続してください。どの形式に対応しているかは、ジャーナルがこのアプリに伝えます。手動でファイルを選ぶことはできます。

windows.import.discovery.deferunsupported = ここで対応しているエクスポートを見つけるには、ジャーナルをアップデートしてください。手動でファイルを選ぶことはできます。

windows.import.discovery.detailsb1 = 調べるのは、選んだフォルダの直下にあるファイルと、そこにあるローカルのZIPファイル内のファイル一覧だけです。

windows.import.discovery.detailsb2 = 項目の中身を読み取ることも、アーカイブを展開することも、ファイル名、パス、一致した結果をこのコンピューターの外に送信することもありません。

windows.import.discovery.detailsb3 = クラウド上のみのファイル、ダウンロード中のファイル、隠しファイル、リンク、暗号化されたアーカイブまたは読み取れないアーカイブはスキップします。

windows.import.discovery.detailsb4 = 同期中のフォルダとは別のものです。確認をオフにしても、それらのフォルダには影響しません。

windows.import.discovery.detailstoggle = 確認で調べる内容

windows.import.discovery.dismissedtoggle = 無視した候補（{ $count }）

windows.import.discovery.emptyclean = { $folder }には、対応しているエクスポートは見つかりませんでした。

windows.import.discovery.emptypartial = { $folder }には、対応しているエクスポートは見つかりませんでした。ただし、一部の項目は確認できませんでした。

windows.import.discovery.heading = エクスポートの検索

windows.import.discovery.issueaccess = solstoneアプリはこの項目を開けませんでした。フォルダの権限を確認するか、別のフォルダを選択してください。

windows.import.discovery.issuechanged = この項目は、前回の確認のあとに変更されました。更新された詳細を確認して、選び直してください。

windows.import.discovery.issuefailed = この項目のインポートを準備できませんでした。もう一度確認してから、再試行してください。

windows.import.discovery.issuegone = その項目は、もう{ $folder }にありません。一覧を更新するには、もう一度確認してください。

windows.import.discovery.issueunavailable = このインポートについて、ジャーナルを確認できませんでした。ジャーナルとの接続を確認して、もう一度お試しください。

windows.import.discovery.kindblogger = Bloggerのエクスポートの可能性

windows.import.discovery.kindchat = チャットのエクスポートの可能性

windows.import.discovery.kindenex = Evernoteのエクスポートの可能性

windows.import.discovery.kindgemini = Geminiのアクティビティのエクスポートの可能性

windows.import.discovery.kindhealth = Apple Healthのエクスポートの可能性

windows.import.discovery.kindjournal = Appleのジャーナルアプリのエクスポートの可能性

windows.import.discovery.kindkeep = Google Keepのエクスポートの可能性

windows.import.discovery.kindkeepblogger = Google KeepとBloggerのエクスポートの可能性

windows.import.discovery.metasized = { $folder } · { $size } · { $date }

windows.import.discovery.metaunsized = { $folder } · { $date }

windows.import.discovery.mixedcaveatgemini = 混在ZIP · これを選ぶと、インポート処理のためにファイル全体がジャーナルに送られます。完了すると、ジャーナルはアップロードしたコピーを削除します。ただし、Geminiの「元のファイルを残す」がオンの場合は削除しません。

windows.import.discovery.mixedcaveatphotosdualblogger = 写真のスキャンは、ファイル全体をコピーせずに元の場所のまま行い、思い出に残る写真だけが入ります。Bloggerをインポートする場合は、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られ、入るのはBloggerだけです。

windows.import.discovery.mixedcaveatphotosdualkeep = 写真のスキャンは、ファイル全体をコピーせずに元の場所のまま行い、思い出に残る写真だけが入ります。Google Keepをインポートする場合は、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られ、入るのはGoogle Keepだけです。

windows.import.discovery.mixedcaveatphotosdualkeepblogger = 写真のスキャンは、ファイル全体をコピーせずに元の場所のまま行い、思い出に残る写真だけが入ります。Google KeepとBloggerをインポートする場合は、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られ、入るのはGoogle KeepとBloggerだけです。

windows.import.discovery.mixedcaveatphotosnotesblogger = 混在ZIP · これを選ぶと、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはBloggerのみで、Google フォトは取り込みません。完了すると、ジャーナルはアップロードしたコピーを削除します。

windows.import.discovery.mixedcaveatphotosnoteskeep = 混在ZIP · これを選ぶと、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle Keepのみで、Google フォトは取り込みません。完了すると、ジャーナルはアップロードしたコピーを削除します。

windows.import.discovery.mixedcaveatphotosnoteskeepblogger = 混在ZIP · これを選ぶと、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle KeepとBloggerのみで、Google フォトは取り込みません。完了すると、ジャーナルはアップロードしたコピーを削除します。

windows.import.discovery.mixedcaveattakeout = 混在ZIP · これを選ぶと、インポート処理のためにファイル全体がジャーナルに送られます。完了すると、ジャーナルはアップロードしたコピーを削除します。

windows.import.discovery.onetimeaccess = solstoneアプリは{ $folder }を開けませんでした。フォルダの権限を確認するか、別のフォルダを選択してください。

windows.import.discovery.onetimecloudbody = このコンピューターにある別のフォルダを試すか、エクスポートファイルを自分で選んでください。

windows.import.discovery.onetimecloudheadline = solstoneアプリは{ $folder }を確認できません

windows.import.discovery.otherheader = 1回だけの確認 · { $folder }

windows.import.discovery.othersubnote = 繰り返しの確認は{ $repeatfolder }のままです。

windows.import.discovery.overlaponetime = { $folder }は、フォルダでも同期しています。ここでのエクスポートの確認はそれとは別で、フォルダでの同期には影響しません。

windows.import.discovery.overlaprepeat = { $folder }は、フォルダでも同期しています。ここでのエクスポートの確認はそれとは別で、オフにしてもフォルダでの同期は続きます。

windows.import.discovery.oversizechip = 大きすぎます

windows.import.discovery.oversizedetailsized = { $size } · このファイルは、インポートの上限の{ $limit }を超えています。サービスが小さめのエクスポートを提供している場合は、代わりにそれをリクエストしてください。

windows.import.discovery.oversizedetailunsized = このファイルは、インポートの上限の{ $limit }を超えています。サービスが小さめのエクスポートを提供している場合は、代わりにそれをリクエストしてください。

windows.import.discovery.pausedaccessbody = 以前の候補は非表示になりました。確認を再開するには、アクセスできる状態に戻すか、別のフォルダを選択してください。

windows.import.discovery.pausedaccessheadline = 確認は一時停止中 · solstoneアプリは{ $folder }にアクセスできません

windows.import.discovery.pausedcloudbody = このコンピューターにある別のフォルダを試すか、{ $folder }からエクスポートファイルを自分で選んでください。

windows.import.discovery.pausedcloudheadline = 確認は一時停止中 · solstoneアプリは{ $folder }を確認できません

windows.import.discovery.reasonblogger = ZIPのファイル一覧が、Bloggerのエクスポートに一致しています。

windows.import.discovery.reasonchat = ZIPのファイル一覧に、conversations.jsonが含まれています。ChatGPTとClaudeのどちらなのかは、ジャーナルが判別します。

windows.import.discovery.reasonenex = .enexファイル。

windows.import.discovery.reasongemini = ZIPのファイル一覧が、Geminiのアクティビティのエクスポートに一致しています。

windows.import.discovery.reasonhealth = ZIPのファイル一覧が、Apple Healthのエクスポートに一致しています。

windows.import.discovery.reasonjournalfolder = フォルダが、Appleのジャーナルアプリのエクスポートの構成に一致しています。

windows.import.discovery.reasonjournalzip = ZIPのファイル一覧が、Appleのジャーナルアプリのエクスポートに一致しています。

windows.import.discovery.reasonkeep = ZIPのファイル一覧が、Google Keepのエクスポートに一致しています。

windows.import.discovery.reasonkeepblogger = ZIPのファイル一覧が、Google KeepとBloggerに一致しています。

windows.import.discovery.reasonmixedblogger = ZIPのファイル一覧がBloggerに一致していて、ほかのファイルも含まれています。

windows.import.discovery.reasonmixedgemini = ZIPのファイル一覧がGeminiのアクティビティに一致していて、ほかのファイルも含まれています。

windows.import.discovery.reasonmixedkeep = ZIPのファイル一覧がGoogle Keepに一致していて、ほかのファイルも含まれています。

windows.import.discovery.reasonmixedkeepblogger = ZIPのファイル一覧がGoogle KeepとBloggerに一致していて、ほかのファイルも含まれています。

windows.import.discovery.reasonphotosblogger = ZIPのファイル一覧が、Google フォトとBloggerに一致しています。

windows.import.discovery.reasonphotoskeep = ZIPのファイル一覧が、Google フォトとGoogle Keepに一致しています。

windows.import.discovery.reasonphotoskeepblogger = ZIPのファイル一覧が、Google フォト、Google Keep、Bloggerに一致しています。

windows.import.discovery.repeatactiveidle = { $folder }を自動で確認しています

windows.import.discovery.repeatmeta = 最終確認: { $when }

windows.import.discovery.repeatmetapartial = 最終確認: { $when } · 一部の項目をスキップ

windows.import.discovery.repeatoptinempty = リクエストしたエクスポートがまだ届いていない場合、solstoneアプリは{ $folder }をもう一度確認できます。確認するのは、アプリの起動時、このコンピューターのスリープ解除時、インポートを開いたとき、アプリの実行中は約15分ごとです。繰り返しの確認では、ここにあるローカルのZIPファイル内のファイル一覧も調べ、新しいエクスポートが届くと、インポートに件数を表示します。

windows.import.discovery.repeatoptinenable = { $folder }の確認を続ける

windows.import.discovery.repeatoptinheading = { $folder }の確認を続けますか？

windows.import.discovery.repeatoptinmatches = solstoneアプリは{ $folder }をもう一度確認できます。確認するのは、アプリの起動時、このコンピューターのスリープ解除時、インポートを開いたとき、アプリの実行中は約15分ごとです。繰り返しの確認では、ここにあるローカルのZIPファイル内のファイル一覧も調べます。この確認の結果はそのまま残り、あとから届いた新しいエクスポートだけが、インポートに件数で表示されます。

windows.import.discovery.repeatoptinnotnow = 今はしない

windows.import.discovery.scopedefault = ジャーナルがインポートできるエクスポートがないか、{ $folder }を確認します。確認では、ファイル名と、そこにあるローカルのZIPファイル内のファイル一覧を、関係のないZIPファイルも含めて読み取ります。項目の中身は開かれず、項目を選ぶまで何もジャーナルに送られません。

windows.import.discovery.scopemanual = ジャーナルがインポートできるエクスポートがないか確認する、ローカルフォルダを選択してください。確認では、ファイル名と、そこにあるローカルのZIPファイル内のファイル一覧を、関係のないZIPファイルも含めて読み取ります。項目の中身は開かれず、項目を選ぶまで何もジャーナルに送られません。

windows.import.discovery.skippedbody = solstoneアプリは、何も勝手にダウンロードされないように、クラウド上のみのファイルをスキップします。ダウンロード中のファイル、リンク、非表示の項目、暗号化されたZIPファイルまたは読み取れないZIPファイル、一覧の上限を超えるアーカイブもスキップし、非常に大きなフォルダで確認の上限に達した場合は、残りの項目もスキップします。

windows.import.discovery.skippedcounted = { $count ->
       *[other] { $folder }で、確認できなかった{ $count }件をスキップしました。
    }

windows.import.discovery.skippedlimit = { $folder }の一部の項目を確認できませんでした。

windows.import.discovery.skippedtoggle = 一部の項目がスキップされた理由

windows.import.discovery.splitgap = { $count ->
       *[other] パート{ $missing }がここになく、パートの総数もわかりません。solstoneアプリは、パートを自動では結合しません。
    }

windows.import.discovery.splitguidance = 問題なくインポートするには、必要な製品だけを含む小さめのGoogle Takeoutのエクスポートをリクエストしてください。

windows.import.discovery.splitheading = { $count ->
       *[other] 分割されたエクスポートの可能性 · パートが{ $count }個見つかりました
    }

windows.import.discovery.splitunknown = { $count ->
       *[other] ここにあるのはパート{ $parts }だけで、パートの総数はわかりません。solstoneアプリは、パートを自動では結合しません。
    }

windows.import.discovery.stopped = { $folder }の確認を停止し、保存されていた候補と、無視した候補の情報を消去しました。すでに選んだインポートには影響しません。

windows.import.discovery.switchbody = { $oldfolder }の確認は停止し、保存されている、無視した候補の情報は消去されます。すでに選んだインポートには影響しません。

windows.import.discovery.switchconfirm = フォルダを切り替える

windows.import.discovery.switchheading = 繰り返しの確認を{ $newfolder }に切り替えますか？

windows.import.discovery.switchkeep = { $oldfolder }のままにする

windows.import.discovery.xdghome = このコンピューターには、個別のダウンロードフォルダが設定されていません。solstoneアプリはホームフォルダ全体を確認しません。代わりに特定のフォルダを選択してください。

windows.import.errorchecksum = ファイルが完全な状態で届きませんでした。もう一度送信してください。

windows.import.errorexpired = この未完了のインポートは、もうジャーナルで有効ではありません。もう一度試すと、最初からやり直します。

windows.import.errornospace = ジャーナルのある場所に、このファイルを入れる十分な空きがないか、そこで待機している未完了のインポートが多すぎます。空き容量を増やすか、ほかのインポートを終わらせてから、もう一度お試しください。

windows.import.errorunreadable = このPCにある待機中のコピーを読み取れなくなりました。コピーを削除して、ファイルを選び直してください。

windows.import.expiredword = 期限切れ

windows.import.holdoffline = ジャーナルの再接続を待っています。

windows.import.intro = ここで選んだファイル、またはこのウィンドウにドロップしたファイルを追加します。ジャーナルが種類を判別します。

windows.import.morehelper = ジャーナルにあるガイド、オプション、インポート履歴

windows.import.readytoreviewword = 確認できます

windows.import.recenta11y = { $name }、ジャーナルに届きました、{ $relative }。ジャーナルで開きます。

windows.import.recentarrivedplaina11y = { $name }、ジャーナルに届きました、{ $relative }。

windows.import.recentcomplete = インポート完了 · { $relative }

windows.import.recentcompletea11y = { $name }、インポート完了、{ $relative }。ジャーナルで開きます。

windows.import.recentcompleteplaina11y = { $name }、インポート完了、{ $relative }。

windows.import.recentfailed = インポートできませんでした · { $relative }

windows.import.recentfaileda11y = { $name }、インポートできませんでした、{ $relative }。ジャーナルで開きます。

windows.import.recentfailedplaina11y = { $name }、インポートできませんでした、{ $relative }。

windows.import.recentmeta = ジャーナルに届きました · { $relative }

windows.import.removereadybody = このデバイス上のコピーを削除します。ジャーナルにある待機中のコピーは、破棄するか、期限が切れるまで残ります。

windows.import.reviewaction = ジャーナルで確認

windows.import.reviewactiona11y = ジャーナルで{ $name }を確認

windows.import.reviewdetail = ジャーナルに保存されました。プレビューして確認すると開始します。

windows.import.reviewdetailbody = ジャーナルに保存されました。ジャーナルが待機中のコピーを削除する前に、1時間以内に確認してください。

windows.import.reviewexpired = ジャーナルにある待機中のコピーは期限切れになりました。ファイルは引き続きこのデバイスで保管しています。

windows.import.rowchecking = ファイル全体を確認しています

windows.import.rowpaused = { $total }中{ $sent }で一時停止中です。続けられるようになると、ここから再開します。

windows.import.rowprogress = { $total }中{ $sent }（{ $percent }%）

windows.import.rowsending = ジャーナルに送信しています…

windows.import.sectionreview = 確認待ち

windows.import.sendagainaction = もう一度確認に送る

windows.import.sendagainactiona11y = { $name }をもう一度確認に送る

windows.import.stageddays = { $count ->
       *[other] ジャーナルで{ $display }日分を確認できます。
    }

windows.import.stagedfile = ジャーナルで{ $file }を確認できます。

windows.import.stagedthoughts = { $count ->
       *[other] ジャーナルで思考{ $display }回分を確認できます。
    }

windows.import.stagedthoughtsdays = { $thoughts ->
       *[other] { $days ->
           *[other] ジャーナルで{ $daysDisplay }日分、思考{ $thoughtsDisplay }回分を確認できます。
    }
    }

windows.import.statusattentionheadline = インポートの確認が必要です

windows.import.statusattentionsub = インポートを開くと、理由を確認できます。

windows.import.statusreviewheadline = { $count ->
       *[other] インポート{ $display }件を確認できます
    }

windows.import.statusreviewsub = インポートを開き、確認して開始してください。

windows.import.tilea11y = インポート、{ $state }。{ $sub }。

windows.import.tilechecking = ファイルを確認しています

windows.import.tilediscovery = { $count ->
       *[other] エクスポートの可能性があるもの{ $count }件
    }

windows.import.tilediscoverya11y = { $count ->
       *[other] インポート、エクスポートの可能性があるもの{ $count }件
    }

windows.import.tilereadycount = ジャーナルで{ $display }件を確認できます

windows.import.tilesendingbytes = { $total }中{ $sent }

windows.import.tilesendingcount = { $count ->
       *[other] ファイル{ $display }個
    }

windows.import.tilesendingqueued = { $count ->
       *[other] { $total }中{ $sent } · ほか{ $count }件が待機中
    }

windows.import.tilewaitingjournal = ジャーナルを待っています

windows.import.waitingcount = { $count ->
       *[other] { $count }件待機中
    }

windows.local.confirm = 確認すると、待機中の記憶がこのジャーナルに入ります。

windows.local.connectsubmit = 接続

windows.local.create = ジャーナルを作成

windows.local.demodevices = デバイス

windows.local.demonetwork = ネットワーク

windows.local.demopair = デバイスをペアリング

windows.local.demowhere = 場所を見る

windows.local.dependency = これをセットアップするには、ジャーナルを接続してください。それまでの間も、このデバイスで記憶を集め続けられます。

windows.local.doorcreate = ジャーナルをセットアップ

windows.local.doorhaveone = すでに持っています

windows.local.doorhaveonesub = ジャーナルのペアリングリンクを貼り付け

windows.local.existing = ジャーナルをすでに持っています

windows.local.failed = このコンピューターはセットアップページを開けませんでした。下のリンクをコピーできます。

windows.local.help = ジャーナルが動いているコンピューターか、すでにジャーナルとペアリング済みのデバイスで、ジャーナルのダッシュボードを開いてください。画面が狭い場合は、「その他」から始めます。ネットワーク画面でデバイスまでスクロールし、「デバイスをペアリング」を選びます。

windows.local.history = 先にジャーナルを接続すると、どこまでさかのぼるかを選ぶのは1回だけで済みます。

windows.local.home = 記憶の居場所を作る

windows.local.homeconnected = ジャーナルは接続済みです

windows.local.homefilling = 記憶をジャーナルに入れています

windows.local.homeinvite = ソースはいつでもオンにできます。入ってきたものは、ジャーナルを接続するまで、このデバイスで待機します。

windows.local.homeleft = { $count ->
   *[other] まだジャーナルに届いていない記憶が{ $display }件あります
}

windows.local.homewaiting = { $count ->
   *[other] { $display }件の記憶がジャーナルを待っています
}

windows.local.homewaitingline = ジャーナルを接続すると、待機中のものがジャーナルに入ります。

windows.local.incomplete = 接続するまで、音声と画面の記憶がこの数に含まれていない可能性があります。

windows.local.intro = 今すぐ始められます。記憶は、ジャーナルを接続するまでこのデバイスで待機します。

windows.local.legendbook = ジャーナル内

windows.local.legenddevice = このデバイス上

windows.local.legendplay = アニメーションをもう一度再生

windows.local.link = このリンクを開くには、ジャーナルを接続してください。

windows.local.pairinglink = ペアリングリンク

windows.local.pasteplaceholder = ペアリングリンクを貼り付け

windows.local.save = このデバイスは選択を保存できませんでした。もう一度お試しください。
windows.local.saveretrying = このデバイスは、まだ選択を保存できていません。選択はここでは有効なままで、solstoneアプリが保存を引き続き試みます。

windows.local.start = 記憶を始める

windows.local.wait = 記憶は、ジャーナルを接続するまでこのデバイスで待機します。

windows.local.waiting = { $count ->
       *[other] { $display }件の記憶が待機中
    }

windows.local.welcome = solstoneへようこそ。

windows.logs.availablelogsareshownbelowcheckthe = 利用できるログを下に表示しています。コピーを保存する前に、注記で抜けがないか確認してください。

windows.logs.copysaved = コピーを保存しました。

windows.logs.couldntreadthelogfilestry = ログファイルを読み取れませんでした。もう一度お試しください。

windows.logs.nologfilesareavailableyettry = 利用できるログファイルはまだありません。アプリを使ったあとで、もう一度お試しください。

windows.logs.norecentlogsareavailableyettry = 利用できる最近のログはまだありません。アプリを使ったあとで、もう一度お試しください。

windows.logs.readthelogsbelowthenchoosewhether = 下のログを読んでから、コピーを保存するかどうかを選んでください。

windows.logs.textcontent = サポートへの報告用にコピーを保存する前に、solstoneアプリの最近のログを読んでください。ここからは何も送信されません。

windows.logs.textcontent2 = 最近のログを読む

windows.logs.textcontent3 = ログを読み込んでいます…

windows.logs.textcontent4 = ログを読み取れませんでした。もう一度お試しください。

windows.logs.textcontent5 = コピーを保存できませんでした。別のフォルダに保存してみてください。

windows.notice.everythingsavedonthispcisgoing = このPCに保存されているものはすべて、今ジャーナルに入っているところです。

windows.notice.everythingyouturnedonisgoinginto = オンにしたものはすべて、またジャーナルに入るようになりました。

windows.notice.intakeisrunningagain = 受け取りが再開しました

windows.notice.intakeranintoaproblem = 受け取りで問題が発生しました

windows.notice.itsgoingintoyourjournalagain = またジャーナルに入るようになりました。

windows.notice.solstoneisstilloneverythingissaved = solstoneはオンのままです。すべてこのPCに保存され、ジャーナルに再び接続できるようになるとジャーナルに入ります。

windows.notice.theisback = { $value }が戻りました

windows.notice.theneedsyourpermission = { $value }には権限が必要です

windows.notice.thesolstoneiconinthetaskbarsays = 何が問題なのかは、タスクバーのsolstoneアイコンに表示されます。

windows.notice.windowsprivacysettingsareblockingitturn = windowsのプライバシー設定でブロックされています。デスクトップアプリの{ $value }へのアクセスをオンにすると、またジャーナルに入るようになります。

windows.notice.yourjournalisbackinreach = ジャーナルに再び接続できるようになりました

windows.notice.yourjournalisoutofreach = ジャーナルに接続できません

windows.notices.apionly = ジャーナルの通知履歴は、まだ準備ができていません。ここで開くには、ジャーナルをアップデートしてください。

windows.notices.body = ジャーナルで通知を開きます。

windows.notices.denied = solstoneのwindows通知はオフになっています。オンにするには、設定 > システム > 通知を開いてください。

windows.notices.deniedcta = windowsの設定を開く

windows.notices.device.offline.body = ジャーナルに接続できない間、保存されたものはすべてこのPCに残ります。

windows.notices.device.offline.recovered = ジャーナルに再び接続できる状態になり、このPCは再接続しました。

windows.notices.device.offline.title = このPCはジャーナルに接続できませんでした

windows.notices.device.permission.body = windowsがソースへのアクセスをブロックしました。ソースと、windowsのプライバシー設定を確認してください。

windows.notices.device.permission.recovered = 権限の警告は消えました。何がオンになっているかは、ソースで確認してください。

windows.notices.device.permission.title = このPCのソースに権限が必要でした

windows.notices.device.resolved = 解決済み

windows.notices.device.stopped.body = 受け取りに問題が発生しました。解消していない場合は、タスクバーのsolstoneアイコンを確認してください。

windows.notices.device.stopped.recovered = 問題が解消し、受け取りが再開しました。

windows.notices.device.stopped.title = このPCで受け取りに問題が発生しました

windows.notices.history = 通知履歴

windows.notices.locked = ジャーナルはロックされています。ロックを解除して通知を読むには、ジャーナルを開いてください。

windows.notices.off = オフです。通知履歴はいつでも開けます。

windows.notices.offline = 現在ジャーナルに接続できません。

windows.notices.older = 通知履歴を読むには、ジャーナルをアップデートしてください。

windows.notices.on = オンです。新しい通知はwindowsに表示され、ほかの場所で読むと次の同期で消えます。

windows.notices.open = 通知履歴を開く

windows.notices.recovery = その通知を開けませんでした。見るには、通知履歴を開いてください。

windows.notices.section = 通知

windows.notices.toggle = このPCの通知

windows.notices.unpaired = 通知履歴を読むには、先にジャーナルをペアリングしてください。

windows.obsidian.chooseobsidianvault = Obsidianの保管庫（Vault）を選択

windows.obsidian.vault = 保管庫（Vault）

windows.obsidian.warning = ジャーナルには、別のデバイスの「{ $vault }」という名前の保管庫（Vault）がすでにあります。続けると、両方のデバイスの変更がジャーナルに入ります。

windows.obsidian.warningdate = ジャーナルには、別のデバイスの「{ $vault }」という名前の保管庫（Vault）がすでにあり、最終更新は{ $date }です。続けると、両方のデバイスの変更がジャーナルに入ります。

windows.obsidian.warningdevice = ジャーナルには、{ $device }の「{ $vault }」という名前の保管庫（Vault）がすでにあります。続けると、両方のデバイスの変更がジャーナルに入ります。

windows.obsidian.warningdevicedate = ジャーナルには、{ $device }の「{ $vault }」という名前の保管庫（Vault）がすでにあり、最終更新は{ $date }です。続けると、両方のデバイスの変更がジャーナルに入ります。

windows.pair.abandon = ペアリングを最初からやり直しますか？

windows.pair.abandonbody = 最初からやり直すと、ここにある未完了のペアリングが消去されます。ジャーナルの新しいリンクが必要になります。

windows.pair.alreadypaired = このPCはすでにペアリング済みです。現在のペアリングは変わっていません。

windows.pair.checking = 接続を確認しています…

windows.pair.compare = 両方の絵とその色と角度、そして両方の単語を、ジャーナルのネットワーク画面にあるしるしと見比べてください。

windows.pair.details = しるしの全体

windows.pair.disconnect = このPCの接続を解除

windows.pair.disconnectbody = すでにジャーナルに届いたものは、ジャーナルに残ります。このPCからは、これ以上何もジャーナルに入りません。まだ待機中のものは、次にペアリングするジャーナルに入ります。ジャーナルで外すまで、このPCがジャーナルの一覧に残っている場合があります。

windows.pair.disconnectconfirm = このPCの接続を解除しますか？

windows.pair.disconnectfailed = このPCの接続の解除を完了できませんでした。もう一度お試しください。

windows.pair.disconnectfirst = このPCはすでにペアリング済みです。新しいジャーナルとペアリングするには、先にこのPCの接続を解除してください。現在のペアリングは変わっていません。

windows.pair.ended = このペアリングは終了しました

windows.pair.endedbody = ジャーナルに接続するには、このデバイスで新しくペアリングする必要があります。

windows.pair.full = { $color1 } { $picture1 } { $angle1 }° · { $color2 } { $picture2 } { $angle2 }° · { $word1 } · { $word2 }

windows.pair.insecure = このリンクはHTTPSを使わないリレーのアドレスを使用しています。ジャーナルから新しいペアリングリンクを取得してください。

windows.pair.interrupted = しるしを確認する前にペアリングが停止しました。ジャーナルから新しいリンクを開いてください。

windows.pair.invalid = このペアリングリンクは使えません。ジャーナルから新しいリンクを取得してください。

windows.pair.keep = この試行を残す

windows.pair.keeppaired = ペアリングを維持

windows.pair.link = 新しいリンクを使う

windows.pair.local = このコンピューターのジャーナルとペアリングしますか？

windows.pair.localcheck = ペアリングする前に、ジャーナルのネットワーク画面でしるしを確認してください。

windows.pair.localfail = このコンピューターのジャーナルを確認できませんでした。コンピューターの同じアカウントでジャーナルを開いて、もう一度お試しください。

windows.pair.localmismatch = このコンピューターのジャーナルは、ペアリングリンクと一致しません。ジャーナルからもう一度始めてください。

windows.pair.mismatch = しるしが一致しません。ジャーナルから新しいペアリングリンクを取得してください。

windows.pair.pending = 進行状況はこのデバイスに残っています。ペアリングを完了するには、もう一度お試しください。

windows.pair.restart = ペアリングを最初からやり直す

windows.pair.retained = ペアリングは引き続きこのデバイスに残っています。ジャーナルが実行中であることを確認して、もう一度お試しください。

windows.pair.storagebody = このPCで、ペアリングの詳細の読み取りまたは保存ができませんでした。

windows.pair.unfinished = ペアリングは確認されていません

windows.pair.unknown = 接続を確認できませんでした

windows.pair.unreadable = ジャーナルのしるしを表示できませんでした。ペアリングする前に、もう一度お試しください。

windows.pill.held = しるしを確認

windows.pill.heldwaitingcount = { $count ->
       *[other] しるしを確認 · { $count }件待機中
    }

windows.pill.offline = オフライン

windows.pill.offlinewaitingcount = { $count ->
       *[other] オフライン · { $count }件待機中
    }

windows.pill.readytoreviewcount = { $count ->
       *[other] { $count }件を確認できます
    }

windows.pill.refused = もう一度ペアリング

windows.pill.refusedwaitingcount = { $count ->
       *[other] もう一度ペアリング · { $count }件待機中
    }

windows.pill.syncingcount = { $count ->
       *[other] { $count }件を同期中
    }

windows.pill.syncinglinger = 同期中

windows.pill.syncpaused = 同期は一時停止中

windows.pill.syncpausedwaitingcount = { $count ->
       *[other] 同期は一時停止中 · { $count }件待機中
    }

windows.pill.waitingcount = { $count ->
       *[other] { $count }件待機中
    }

windows.quantity.hours = { $count ->
       *[other] { $display }時間
    }

windows.quantity.items = { $count ->
       *[other] { $display }件
    }

windows.quantity.minutes = { $count ->
       *[other] { $display }分
    }

windows.quantity.notes = { $count ->
       *[other] メモ{ $display }件
    }

windows.quantity.pages = { $count ->
       *[other] { $display }ページ
    }

windows.quantity.screenshots = { $count ->
       *[other] スクリーンショット{ $display }枚
    }

windows.reopen.again = このページを開き直すには、もう一度お試しください。

windows.reopen.check = ジャーナルが実行中であることを確認してください。別のコンピューターにある場合は、両方のコンピューターがオンラインであることを確認してください。

windows.reopen.closed = ページを開き直す途中で、また閉じてしまいました。

windows.reopen.hide = 詳細を隠す

windows.reopen.page = このページを開けません

windows.reopen.preview = windowsは、ページの新しいプレビューを表示できませんでした。

windows.reopen.timeout = ページから時間内に応答がありませんでした。

windows.reopen.unverified = ページは、表示の準備ができていることを確認できませんでした。

windows.screen.activitydegradeddetail = このPCでアクティビティの受け取りが停止しました。今は必要ない場合は、アクティビティをオフにしてください。

windows.screen.activityfaultdetail = 再試行しましたが、アクティビティの受け取りが停止しました。もう一度試すには、受け取りを再起動してください。

windows.screen.activityfaulttile = アクティビティの受け取りが停止しました。

windows.screen.faultdetail = 再試行しましたが、画面の受け取りが停止しました。もう一度試すには、受け取りを再起動してください。

windows.screen.faulttile = 画面の受け取りが停止しました。

windows.screen.policyfaultdetail = 含めないもののリストを読み取れない間、画面と、アプリ、ウィンドウ、ページの詳細の受け取りは停止します。デフォルトのリストにリセットしてください。

windows.screen.policyfaulttile = 含めないもののリストを読み取れませんでした。

windows.screen.resetexclusions = 含めないもののリストをリセット

windows.screen.resetexclusionsfailed = 含めないもののリストを保存できませんでした。このPCの空き容量を確認してから、もう一度お試しください。

windows.screen.turnoffactivity = アクティビティをオフにする

windows.screenshots.bringcount = { $count ->
       *[other] スクリーンショット{ $display }枚を取り込む
    }

windows.screenshots.cantcount = { $count ->
       *[other] スクリーンショット{ $display }枚は取り込めないため、フォルダに残ります。
    }

windows.screenshots.unreadable = { $folder }を読み取れません。

windows.screenshots.unreadablecount = { $count ->
       *[other] スクリーンショット{ $display }枚を読み取れませんでした。
    }

windows.share.close = 閉じる

windows.share.image = 共有された画像

windows.share.many = これらをジャーナルに取り込みますか？

windows.share.one = これをジャーナルに取り込みますか？

windows.share.text = 共有されたテキスト

windows.share.uncertain = もう一度共有する前に、solstoneアプリのインポートで、保存されたものを確認してください。

windows.share.unsupported = テキスト、画像、またはファイルを共有してください。

windows.sharedsources.also = ほかのデバイス

windows.sharedsources.labelage = { $label } · { $relative }

windows.sharedsources.labelstate = { $label } · { $state }

windows.sharedsources.labelstateage = { $label } · { $state } · { $relative }

windows.sharedsources.many = ほかの{ $count }台のデバイスから

windows.sharedsources.one = 別のデバイスから

windows.sharedsources.stateage = { $state } · { $relative }

windows.socialjoin.checking = 確認しています…

windows.socialjoin.discardinvite = 招待を破棄

windows.socialjoin.needsupdatebody = この招待には、共有に対応した新しいバージョンのジャーナルが必要です。招待はこのデバイスに保存されたままなので、送り直してもらう必要はありません。ジャーナルをアップデートしたら、もう一度お試しください。

windows.socialjoin.needsupdatetitle = ジャーナルはまだこの招待を開けません

windows.socialjoin.notreadybody = ジャーナルはまだセットアップ中か復元中です。招待はこのデバイスに保存されたままなので、送り直してもらう必要はありません。ジャーナルで完了してから、もう一度お試しください。

windows.socialjoin.notreadytitle = ジャーナルの準備がまだできていません

windows.socialjoin.openyourjournal = ジャーナルを開く

windows.socialjoin.stillneedsupdate = たった今確認しました。ジャーナルはまだこの招待を開けません。

windows.socialjoin.stillnotready = たった今確認しました。ジャーナルはまだセットアップ中か復元中です。

windows.socialjoin.unreachable = 現在、ジャーナルを確認できません。招待は引き続きこのデバイスに保存されています。しばらくしてから、もう一度お試しください。

windows.technical.listfailed = 現在、保留中の項目を読み取れません。

windows.technical.onthisdevice = このPC上

windows.technical.quarantinenote = 保存を完了できなかった項目、またはジャーナルに入れられなかった項目です。削除しない限り、ここに残ります。

windows.technical.refusedcount = { $count ->
       *[other] { $count }件は、通常より長く待ってから再試行します。
    }

windows.technical.remove = 削除

windows.technical.removeconfirm = このPCから削除しますか？

windows.technical.removefailed = 現在、この項目を削除できません。

windows.tile.menu.manage = タイルページで管理

windows.tile.menu.moreoptions = その他のオプション

windows.tile.menu.reload = 再読み込み

windows.tile.menu.reloadtile = タイルを再読み込み

windows.tile.notice.busy = ジャーナルで開いているタイルが多すぎます。使っていないタイルを閉じるか、しばらくしてからお試しください。

windows.tile.notice.caption = タイル

windows.tile.notice.closed = このタイルは閉じました。まだホームにある場合は、もう一度ホームから開いてください。

windows.tile.notice.gate = タイルを開くには、より新しいバージョンのMicrosoft Edge WebView2が必要です。

windows.tile.notice.offline = 現在ジャーナルに接続できません。このタイルを開くには再接続してください。

windows.tile.notice.unpaired = このタイルを開くには、ジャーナルを接続してください。

windows.tile.window.title = { $name } · { $origin }

windows.time.checkedday = { $count ->
       *[other] { $display }日前に確認
    }

windows.time.checkedhour = { $count ->
       *[other] { $display }時間前に確認
    }

windows.time.checkedminute = { $count ->
       *[other] { $display }分前に確認
    }

windows.time.nextsave = あと{ $minutes }:{ $seconds }

windows.time.takenhours = { $count ->
       *[other] { $display }時間前
    }

windows.tray.checkforupdates = アップデートを確認…

windows.tray.connectedallcaughtup = 接続済み · すべて最新です

windows.tray.connectedwaitingcount = { $count ->
       *[other] 接続済み · { $count }件待機中
    }

windows.tray.lessthanaminute = 1分未満

windows.tray.needsarestart = 再起動が必要です

windows.tray.onbut = オンですが、{ $needs }

windows.tray.onconnectedtoyourjournal = オン、ジャーナルに接続済み

windows.tray.onnotconnectedtoajournal = オン、ジャーナルに未接続

windows.tray.onsavedonthispc = オン、このPCに保存済み

windows.tray.solstonewaitingforyoutoconfirmyour = solstone · ジャーナルのしるしの確認を待っています

windows.tray.starting = 起動しています…

windows.tray.storagefaultforowner = このPCに保存できません

windows.tray.text = { $tooltip }{ $notice }

windows.tray.theneedspermissioninwindowssettings = { $value }にはwindowsの設定で権限が必要です

windows.tray.thestoppedgoingintoyourjournal = { $value }がジャーナルに入らなくなりました

windows.tray.unknownjournalseenat = { $name }で不明なジャーナルを検出しました

windows.tray.unknownjournalseenthroughtherelay = リレー経由で不明なジャーナルを検出しました

windows.tray.updateavailable = アップデートがあります

windows.tray.updatecheckfailed = アップデートを確認できませんでした

windows.tray.updateready = アップデートの準備完了 · 終了して開き直すとインストールされます

windows.ui.accesswasdenied = アクセスが拒否されました。

windows.ui.accesswasdeniedcheckwindowspermissionsfor = アクセスが拒否されました。このソースのwindowsの権限を確認してから、再試行してください。

windows.ui.activex474d1b75 = アクティブ:

windows.ui.activex68f50a9b = { $leading }· アクティブ

windows.ui.activex96879611 = アクティブ

windows.ui.activity = アクティビティ

windows.ui.activityisstillon = アクティビティは引き続きオンです。

windows.ui.addappnameswindowtitlesandpage = アプリ名、ウィンドウのタイトル、ページのアドレス、操作中かどうか、このPCがロックされているかどうかをジャーナルに追加します。画面がオンの間はオンになり、画面と一緒に一時停止します。ページのアドレスにはサイトとパスが含まれ、?または#より後ろは含まれません。

windows.ui.addmore = さらに追加

windows.ui.addspdfsaudioimagesandtextyouchoosehereordropont = ジャーナルに取り込むファイルを選ぶか、このウィンドウにドロップしてください。

windows.ui.addthesolstoneextension = solstoneの拡張機能を追加してください。

windows.ui.addto = { $value }に追加

windows.ui.aglobalshortcuttopauseandresume = どこからでも受け取りを一時停止、再開できるグローバルショートカットです。

windows.ui.allcaughtup = すべて最新です

windows.ui.allofit = すべて

windows.ui.allsourceson = すべてのソースがオン

windows.ui.alouderinputforquietmicrophoneschanges = 小さい音のマイク用に、入力を大きくします。変更はすぐに適用されます。ブーストを強くすると、静かな部屋では背景の雑音をより多く拾うことがあります。

windows.ui.alreadyonhome = すでにホームにあります

windows.ui.amountsince = { $total }、{ $date }から

windows.ui.anewlinkfromyourjournalcanbepastedhere = ジャーナルの新しいリンクをここに貼り付けられます。

windows.ui.anotherpairinglinkcouldnotbeadded = 別のペアリングリンクを追加できませんでした。

windows.ui.april = 4月

windows.ui.arg0 = { $leading }· { $arg0 }

windows.ui.arg0arg1 = { $arg0 }
    { $arg1 }

windows.ui.arg0arg1arg2 = { $arg2 }年{ $arg0 }{ $arg1 }日

windows.ui.arg0bytes = { $arg0 }バイト

windows.ui.arg0gb = { $arg0 } GB

windows.ui.arg0kb = { $arg0 } KB

windows.ui.arg0kbx75b11ba1 = { $arg0 } KB

windows.ui.arg0mb = { $arg0 } MB

windows.ui.arg0mbxff882f00 = { $arg0 } MB

windows.ui.arg0minago = { $arg0 }分前

windows.ui.arg0needsattention = { $arg0 }の確認が必要です

windows.ui.arg0ofarg1inyourjournal = { $arg1 }枚中{ $arg0 }枚がジャーナルにあります

windows.ui.arg0tb = { $arg0 } TB

windows.ui.arg0x211b8ba1 = { $arg0 }%

windows.ui.ascreenshotalreadyinyourjournalstaysthereifyoude = すでにジャーナルにあるスクリーンショットは、フォルダから削除してもジャーナルに残ります。

windows.ui.ascreenshotthatsonlycopiedtotheclipboardisntsave = クリップボードにコピーしただけのスクリーンショットは保存されないため、入りません。

windows.ui.asegmentisa5minutelocal = 区間は5分間のローカルのまとまりで、ジャーナルが受け取るまでここに残ります。

windows.ui.attentionneeded = 要確認

windows.ui.audio = 音声

windows.ui.august = 8月

windows.ui.automaticchecksareoff = 自動確認はオフです

windows.ui.automaticchecksareon = 自動確認はオンです

windows.ui.awindowthatclosesormovescan = 閉じたり動いたりしたウィンドウは、除外が適用されるまでに最大1フレーム映ることがあります。

windows.ui.backgrounddatauserestricted = バックグラウンドのデータ使用が制限されています

windows.ui.browsers = ブラウザ

windows.ui.browserstateunavailable = 現在、ブラウザの状態を確認できません。しばらくしてから、もう一度お試しください。

windows.ui.change = 変更

windows.ui.checkedjustnow = たった今確認済み

windows.ui.checkforupdates = アップデートを確認

windows.ui.checking = 確認しています…

windows.ui.checkingforupdates = アップデートを確認しています…

windows.ui.checkingword = 確認しています…

windows.ui.checkingyourjournal = ジャーナルを確認しています。

windows.ui.chooseafolder = フォルダを選択してください。

windows.ui.chooseafolderxdbec742d = フォルダを選択…

windows.ui.chooseanapptoexclude = 除外するアプリを選択

windows.ui.choosearunningapp = 実行中のアプリを選択…

windows.ui.choosefiles = ファイルを選択…

windows.ui.choosefolder = フォルダを選択

windows.ui.choosehowfarbacktostartthenbringthemin = どこまでさかのぼるかを選んでから取り込みます。

windows.ui.choosethefolderyourscreenshotssaveto = スクリーンショットの保存先のフォルダを選択

windows.ui.choosewhatstaysoutofyourjournal = ジャーナルに入れないものを選んでください。変更はすぐに反映されます。

windows.ui.claimednotverified = 自己申告、未検証

windows.ui.clickthenpressyourshortcut = クリックしてから、ショートカットのキーを押してください

windows.ui.closenavigation = ナビゲーションを閉じる

windows.ui.computersound = コンピューターの音

windows.ui.computersoundlevel = コンピューターの音のレベル

windows.ui.confirmthemark = しるしを確認

windows.ui.confirmyourjournalsmarktoopen = 開くにはジャーナルのしるしを確認してください

windows.ui.connectajournal = ジャーナルを接続

windows.ui.connected = 接続済み

windows.ui.connectedto = { $value }に接続済み

windows.ui.connecting = 接続しています…

windows.ui.connectingx3d6df245 = 接続中

windows.ui.connection = 接続

windows.ui.connecttoyourjournal = ジャーナルに接続

windows.ui.connectyourjournal = ジャーナルを接続

windows.ui.continuethisconnection = この接続を続ける

windows.ui.copied = コピーしました

windows.ui.copythefulllinkfromyourchatandopenitagain = チャットからリンク全体をコピーして、もう一度開いてください。

windows.ui.couldnotpausetryagain = 一時停止できませんでした。もう一度お試しください。

windows.ui.couldnotresumetryagain = 再開できませんでした。もう一度お試しください。

windows.ui.couldnotsavethischoiceitmay = この選択を保存できませんでした。再起動後に変わる可能性があります。もう一度お試しください。

windows.ui.couldnotsavethisdismissaltryagain = 閉じたことを保存できませんでした。もう一度お試しください。

windows.ui.couldnotsaveturningthisoffitisoffnowbutmayturnon = オフにしたことを保存できませんでした。現在はオフですが、再起動後にまたオンになる可能性があります。もう一度お試しください。

windows.ui.couldnotsaveturningthisonitstaysofftryagain = オンにしたことを保存できませんでした。オフのままです。もう一度お試しください。

windows.ui.couldnotsaveyoursetupprogresstry = セットアップの進行状況を保存できませんでした。もう一度お試しください。

windows.ui.couldnotupdatestartatlogin = ログイン時に開く設定を変更できませんでした

windows.ui.couldntcheckforupdates = アップデートを確認できませんでした

windows.ui.couldntcheckforupdatessolstonewas = アップデートを確認できませんでした。以前の確認でsolstone { $v }が見つかっています

windows.ui.couldntcountyourscreenshots = スクリーンショットの枚数を数えられませんでした。

windows.ui.couldntdownloadsolstone = solstone { $value }をダウンロードできませんでした

windows.ui.couldntdownloadupdate = アップデートをダウンロードできませんでした

windows.ui.couldntfindascreenshotsfolderonthispcchoosethefo = このPCに「スクリーンショット」フォルダが見つかりませんでした。スクリーンショットの保存先のフォルダを選択してください。

windows.ui.couldntfinishdiscardingwhatsleft = 破棄を完了できませんでした。残りはまだこのPCにあります。

windows.ui.couldntinstallupdate = アップデートをインストールできませんでした

windows.ui.couldntloadthesolstoneapps = 今、solstoneアプリの状態を読み込めませんでした。

windows.ui.couldntopenthestorepagein = { $value }でストアのページを開けませんでした。しばらくしてから、もう一度お試しください。

windows.ui.couldntopenyourjournal = ジャーナルを開けませんでした。

windows.ui.couldntopenyourjournaltryagain = ジャーナルを開けませんでした。もう一度お試しください。

windows.ui.couldntreachyourjournaloveryour = プライベートネットワーク経由でジャーナルに接続できませんでした。ジャーナルと同じWi-Fiに接続してから、ジャーナルの新しいペアリングリンクでもう一度お試しください。

windows.ui.couldntreadimportsonthisdevicenothinghasbeenremo = このPCのインポートを読み取れませんでした。何も削除されていません。

windows.ui.couldntreadyoursavedsourcechoices = 保存済みのソースの選択を読み取れませんでした。ソースはオフです。設定でソースを選び直してください。

windows.ui.couldntregisterthatshortcut = そのショートカットを登録できませんでした

windows.ui.couldntremovethistryagain = 外せませんでした。もう一度お試しください。

windows.ui.couldntturntryagain = オンにできませんでした。もう一度お試しください。

windows.ui.couldntverifyjournalsonothing = ジャーナルを確認できなかったため、何も接続していません。もう一度試すか、ペアリングリンクを貼り付けてください。

windows.ui.dayago = { $count ->
       *[other] { $count }日前
    }

windows.ui.december = 12月

windows.ui.deliveredcount = { $count ->
       *[other] { $count }個到着済み
    }

windows.ui.desktopactivity = デスクトップのアクティビティ

windows.ui.devicechoice = デバイスの選択

windows.ui.devicepriority = デバイスの優先順位

windows.ui.disable = オフにする

windows.ui.dontstartatlogin = ログイン時に開かない

windows.ui.downloaddeferredconnectionstatusunknown = ダウンロードを延期しました: 接続の状態が不明です

windows.ui.downloaddeferredmeteredconnection = 従量制課金接続のためダウンロードを延期しました

windows.ui.downloaddeferredwhileroaming = ローミング中のためダウンロードを延期しました

windows.ui.downloadingsolstone = solstone { $v }をダウンロードしています

windows.ui.downloadthelatestfromsolstoneappdownloadwindows = solstone.app/download/windowsから最新版をダウンロード

windows.ui.edgeandfirefoxsettoenglish = 英語に設定されたEdgeとFirefox

windows.ui.enable = オンにする

windows.ui.enablethepauseresumeshortcut = 一時停止 / 再開のショートカットをオンにする

windows.ui.errorword = エラー

windows.ui.esctocancel = Escでキャンセル

windows.ui.everypicturesavedinarg0comesinnotonlyyourscreens = スクリーンショットだけでなく、{ $arg0 }に保存されたすべての画像が入ります。

windows.ui.everythingisinyourjournal = すべてジャーナルに入っています

windows.ui.exclude = 除外

windows.ui.exclusionactivity = 除外のアクティビティ

windows.ui.failedtoacquiresetuplock = 現在、セットアップは利用できません。solstoneアプリを再起動して、もう一度お試しください。

windows.ui.february = 2月

windows.ui.file = ファイル

windows.ui.files = ファイル

windows.ui.finishconnecting = 接続を完了

windows.ui.finishconnectingtoyourjournal = ジャーナルへの接続を完了

windows.ui.finishthecurrentconnectionthentryagain = 現在の接続を完了してから、もう一度お試しください。

windows.ui.folder = フォルダ

windows.ui.foundjournalpc = このPCでジャーナルが見つかりました

windows.ui.from = { $value }から

windows.ui.frombeforetoday = 今日より前の分

windows.ui.gettingready = 準備しています…

windows.ui.gettingreadyconnectingtoyourjournal = 準備しています。ジャーナルに接続しています。

windows.ui.gettingthisdeviceready = このPCを準備しています

windows.ui.globalshortcut = グローバルショートカット

windows.ui.goesalongwithit = 一緒に入るもの

windows.ui.goodafternoon = こんにちは

windows.ui.goodevening = こんばんは

windows.ui.goodlateafternoon = こんにちは

windows.ui.goodmorning = おはようございます

windows.ui.holdoneormoreofctrlalt = Ctrl、Alt、Shift、Winのうち1つ以上を押しながら、キーを押してください。

windows.ui.home = ホーム

windows.ui.homex4e7a5cec = ‹ ホーム

windows.ui.hourago = { $count ->
       *[other] { $count }時間前
    }

windows.ui.hourscount = { $count ->
       *[other] { $count }時間
    }

windows.ui.howoftentocheckforupdates = アップデートを確認する頻度

windows.ui.idle = 待機中

windows.ui.ifyouhaventyetaddthe = まだの場合は、このPCのブラウザにsolstoneの拡張機能を追加してください。共有したものはジャーナルに入ります。

windows.ui.import = インポート

windows.ui.importswaitonthisdeviceuntilyouconnectajournal = ジャーナルを接続するまで、インポートはこのデバイスで待機します。

windows.ui.importswaituntilyouconfirmyourjournalsmark = ジャーナルのしるしを確認するまで、インポートは待機します。

windows.ui.importswaituntilyourjournalisupdated = ジャーナルがアップデートされるまで、インポートは待機します。

windows.ui.inputgain = 入力ゲイン

windows.ui.installing = インストールしています…

windows.ui.installingsolstone = solstone { $v }をインストールしています…

windows.ui.inyourjournal = ジャーナルに届きました。

windows.ui.inyourjournalchoosepairadeviceandpastethelinkher = ジャーナルで「デバイスをペアリング」を選び、リンクをここに貼り付けてください。

windows.ui.itinstallsthenexttimethesolstoneappstartsincludi = windowsへのサインイン時も含め、次にsolstoneアプリが起動したときにインストールされます

windows.ui.itslargerthanyourjournaltakes = ジャーナルが受け取れるサイズを超えています

windows.ui.january = 1月

windows.ui.journaldetails = ジャーナルの詳細

windows.ui.journallastreached = ジャーナルへの最終接続

windows.ui.journalneedsupdatebeforecantake = ジャーナルがこれらのメモを受け取るには、アップデートが必要です。メモはこのコンピューターで待機しています。

windows.ui.journalsync = ジャーナルの同期

windows.ui.journalupdateneeded = ジャーナルのアップデートが必要です

windows.ui.journalversion = ジャーナルのバージョン

windows.ui.july = 7月

windows.ui.june = 6月

windows.ui.keeponwhilepausedorscreenis = 一時停止中または画面がオフの間もオンのままにする

windows.ui.keepprivatewindowsoutofyourjournal = プライベートウィンドウをジャーナルに入れない: 英語に設定されたEdgeとFirefox

windows.ui.keptonthispc = このPCに残しているもの

windows.ui.keptonthispcnotreachingyour = このPCに残しています。現在ジャーナルに届いていません

windows.ui.key.alt = Alt

windows.ui.key.ctrl = Ctrl

windows.ui.key.shift = Shift

windows.ui.key.space = Space

windows.ui.key.win = Win

windows.ui.label = ペアリングされていません。ジャーナルを同期するにはペアリングしてください

windows.ui.lastchecked = 最終確認

windows.ui.lastreached = 最終接続

windows.ui.lasttakenin = 最終受け取り

windows.ui.leftout = 含めないもの

windows.ui.madebysolpbc = sol pbcが作っています。

windows.ui.march = 3月

windows.ui.mark = しるし

windows.ui.markunavailable = しるし·利用できません

windows.ui.markunavailablex5acbd11e = しるし · 利用できません

windows.ui.may = 5月

windows.ui.microphone = マイク

windows.ui.microphonelevel = マイクのレベル

windows.ui.microphones = マイク

windows.ui.minuteago = { $count ->
       *[other] { $count }分前
    }

windows.ui.minutescount = { $count ->
       *[other] { $count }分
    }

windows.ui.moreaboutthis = これについて詳しく

windows.ui.moreimports = ほかのインポート

windows.ui.movedown = { $name }を下へ移動

windows.ui.moveup = { $name }を上へ移動

windows.ui.n1passwordbitwardenandtheotherpasswordmanager = 1Password、Bitwarden、そのほか設定の一覧にあるパスワードマネージャーのアプリは除外されますが、ブラウザ内のパスワードマネージャーは除外されません。いつでも一時停止できます。

windows.ui.needsattentionword = 要確認

windows.ui.needspermission = 権限が必要です

windows.ui.next = 次へ

windows.ui.nextsave = 次の保存

windows.ui.nobrowserconnectednow = 現在接続中のブラウザはありません

windows.ui.nocredentialaccess = このPCは保存済みの接続を読み取れませんでした。solstoneアプリを再起動して、もう一度お試しください。

windows.ui.noexclusionsactive = 有効な除外はありません

windows.ui.noidentitypresented = アイデンティティは提示されていません

windows.ui.noinputdevice = 入力デバイスがありません

windows.ui.nokeywordsyet = キーワードはまだありません

windows.ui.nolocaljournaltoconnectto = このPCにジャーナルが見つかりませんでした。ジャーナルを開くか、ペアリングリンクを貼り付けてください。

windows.ui.nomicrophonefound = マイクが見つかりません。

windows.ui.nomicrophoneinputdevices = マイクの入力デバイスがありません

windows.ui.nomicrophoneisavailableconnectorenableoneinwindo = 利用できるマイクがありません。windowsのサウンド設定で接続するかオンにしてください。solstoneアプリは自動で使い始めます。

windows.ui.nonedisplay = なし

windows.ui.nootherappsrunning = ほかに実行中のアプリはありません

windows.ui.noroommorerightnownew = 現在、これ以上の空きがありません。空きができたら、新しいページの受け取りを再開します。

windows.ui.noshortcutset = ショートカットは未設定です

windows.ui.nosoundoutputfound = サウンド出力が見つかりません。

windows.ui.nosoundoutputisavailableconnectorenableoneinwind = 利用できるサウンド出力がありません。windowsのサウンド設定で接続するかオンにしてください。solstoneアプリは自動で使い始めます。

windows.ui.notpresented = 未 · 提示

windows.ui.notanswered = 未回答

windows.ui.notavailable = 利用不可

windows.ui.notavailablerightnow = 現在は利用できません。

windows.ui.notcheckedforupdatesyet = アップデートはまだ確認していません

windows.ui.notesinjournal = { $count ->
       *[other] { $found }件中{ $sent }件のメモがジャーナルにあります
    }

windows.ui.notgoingtoyourjournalrightnoweachonesayswhy = 現在、ジャーナルに送信していません。理由はそれぞれに表示されます。

windows.ui.nothingexcludedyet = 除外したものはまだありません

windows.ui.nothingfrombeforetoday = 今日より前はなし

windows.ui.nothingwaitingtosync = 同期を待っているものはありません

windows.ui.nothingwassavedonthisdevice = このデバイスには何も保存されませんでした。

windows.ui.nothingyet = まだありません

windows.ui.nothingyetxec5a8da6 = まだありません。

windows.ui.notonthiscomputer = このコンピューターにはありません

windows.ui.notreachingyourjournalrightnow = 現在ジャーナルに接続できません

windows.ui.notreported = 報告なし

windows.ui.notyet = まだありません

windows.ui.nousagedataiseversentupdate = アップデートの確認では、updates.solstone.appから署名付きのアップデートファイルを取得します。どのウェブサイトを開いたときとも同じように、通常のサーバーログが残ります。使用状況データは送信されません。

windows.ui.november = 11月

windows.ui.october = 10月

windows.ui.offline = オフライン

windows.ui.onlywhatthesolstoneappcantellisascreenshotcomesi = solstoneアプリがスクリーンショットだと判別できるものだけが入ります。

windows.ui.onthesitesyouallowthesolstoneextensiontakesinthe = 許可したサイトでは、solstoneの拡張機能がページのテキストとおおまかなレイアウトを受け取り、そのすべてがジャーナルに入ります。

windows.ui.onthisdevice = このデバイス上

windows.ui.openfolder = フォルダを開く

windows.ui.opennavigation = ナビゲーションを開く

windows.ui.opensettings = 設定を開く

windows.ui.opensoundsettings = サウンド設定を開く

windows.ui.openwindowssettings = windowsの設定を開く

windows.ui.otherfilesinarg0staywheretheyare = { $arg0 }内のほかのファイルは、今の場所に残ります。

windows.ui.pageaddresses = ページのアドレス

windows.ui.pageaddressesedgeandchrome = ページのアドレス（EdgeとChrome）

windows.ui.pairagain = もう一度ペアリング

windows.ui.pairedwith = { $value }とペアリング済み

windows.ui.pairing = ペアリング

windows.ui.pairingcancellednothingthispchaskept = ペアリングをキャンセルしました。準備ができたら、ジャーナルの新しいリンクを貼り付けてください。

windows.ui.pairingdidntgothroughgeta = ペアリングできませんでした。ジャーナルから新しいペアリングリンクを取得して、もう一度お試しください。

windows.ui.pairinglinkfromyourjournal = ジャーナルのペアリングリンク

windows.ui.pairthispctoyourjournalto = 開くにはこのPCをジャーナルとペアリングしてください

windows.ui.pairtodelivertoyourjournal = ジャーナルに届けるにはペアリングしてください

windows.ui.pairwithyourjournalfirst = 先にジャーナルとペアリングしてください

windows.ui.partvaultcantberead = この保管庫（Vault）の一部を読み取れません。中にあるフォルダの権限を確認してください。保管庫（Vault）の残りの部分は、引き続きジャーナルに入ります。

windows.ui.pausedhoursleft = { $count ->
       *[other] 一時停止中、残り{ $count }時間
    }

windows.ui.pausedhoursminutesleft = 一時停止中、残り{ $hours }{ $minutes }

windows.ui.pausedlessthanaminuteleft = 一時停止中、残り1分未満

windows.ui.pausedminutesleft = { $count ->
       *[other] 一時停止中、残り{ $count }分
    }

windows.ui.pauseduntilyouresume = 再開するまで一時停止中

windows.ui.pausedwiththerestofthesolstone = solstoneアプリ全体と一緒に一時停止中です。一時停止しても、すでに受け取ったものが保留されることはありません。

windows.ui.pausedword = 一時停止中

windows.ui.pausedxa7a9dc5b = 一時停止中

windows.ui.pauseresume = 一時停止 / 再開

windows.ui.pausesallsources = すべてのソースを一時停止します。

windows.ui.pendingcount = { $count ->
       *[other] { $count }個未到着
    }

windows.ui.placeholder = ペアリングリンクを貼り付け

windows.ui.placeholder2 = キーワード（例: 銀行）

windows.ui.pressyourshortcut = ショートカットのキーを押してください…

windows.ui.previewpaused = プレビューは一時停止中

windows.ui.privacy = プライバシー

windows.ui.privatewindows = プライベートウィンドウ

windows.ui.progresstext = 手順{ $stepnum }/{ $totalsteps }

windows.ui.quitsolstone = solstoneを終了

windows.ui.readytosetupword = セットアップできます

windows.ui.recent = 最近

windows.ui.relaunchtoinstall = アプリを再起動してインストール

windows.ui.remove = { $value }を外す

windows.ui.removearg0 = { $arg0 }を外しますか？

windows.ui.removex7e5608ab = 外す

windows.ui.restartintake = 受け取りを再起動

windows.ui.retrying = 再試行中: { $value }

windows.ui.saveacopyofrecentlogs = 最近のログのコピーを保存

windows.ui.savedonthisdevicearg0 = このデバイスに保存済み: { $arg0 }

windows.ui.savingonthisdevicearg0ofarg1 = このデバイスに保存しています: { $arg1 }中{ $arg0 }

windows.ui.screen = 画面

windows.ui.screenalsoaddstheappsyouuse = 画面では、使っているアプリも、ウィンドウのタイトルとページのアドレスとともにジャーナルに入ります。設定でオフにできます。

windows.ui.screenarg0computersoundarg1micarg2desktopactivit = 画面: { $arg0 } · コンピューターの音: { $arg1 } · マイク: { $arg2 } · デスクトップのアクティビティ: { $arg3 }

windows.ui.screenpreview = 画面のプレビュー

windows.ui.screenshots = スクリーンショット

windows.ui.screenshotsalreadyinyourjournalarentbroughtinaga = すでにジャーナルにあるスクリーンショットが、もう一度取り込まれることはありません。

windows.ui.screenshotsinjournal = { $count ->
       *[other] スクリーンショット{ $total }枚中{ $done }枚がジャーナルにあります
    }

windows.ui.screenshotsyoutakewhileitspauseddontcomein = 一時停止中に撮ったスクリーンショットは入りません。

windows.ui.segmentsthathavenotreachedyourjournal = ジャーナルに届いていない区間は、ジャーナルが受け取りを確認するまで、または技術的な詳細で保留中の項目を削除することを選ぶまで、このPCに残ります。

windows.ui.selecteddevice = 選択したデバイス

windows.ui.sendingtoyourjournal = ジャーナルに送信しています。

windows.ui.sendingword = 送信中

windows.ui.september = 9月

windows.ui.set = 設定

windows.ui.settingupword = セットアップ中

windows.ui.setupconnectionchanged = セットアップ中に接続が変わりました。ジャーナルからもう一度始めてください。

windows.ui.setupisbusytryagainina = セットアップは処理中です。しばらくしてから、もう一度お試しください。

windows.ui.setupprogresscouldnotbesaved = セットアップの進行状況をこのPCに保存できませんでした。空き容量を確認して、もう一度お試しください。

windows.ui.setupsequenceisunavailableinthisbuild = このバージョンのsolstoneアプリでは、セットアップの案内は利用できません。代わりにジャーナルから接続してください。

windows.ui.setupunavailable = 現在、セットアップは利用できません。solstoneアプリを再起動して、もう一度お試しください。

windows.ui.sharesoundfromthiscomputer = このPCの音を共有

windows.ui.shareyourscreen = 画面を共有

windows.ui.shortcut = ショートカット

windows.ui.shortcutsetbutturnedoff = ショートカットは設定済みですが、オフです

windows.ui.skip = スキップ

windows.ui.sofar = これまで

windows.ui.solstoneappcantreadvault = solstoneアプリはこの保管庫（Vault）を読み取れません。フォルダがあることと、フォルダのあるドライブが接続されていることを確認してください。接続できない間、ジャーナルの内容は何も変わりません。

windows.ui.solstoneappcouldntsaveits = solstoneアプリは、この保管庫（Vault）をどこまで読み取ったかを保存できませんでした。このコンピューターに空き容量があることを確認してください。

windows.ui.solstoneappdidntfindvault = solstoneアプリは、このコンピューターで保管庫（Vault）を見つけられませんでした。代わりにフォルダを選択してください。

windows.ui.solstoneapptakesnotesonevault = solstoneアプリは、このコンピューターにある1つの保管庫（Vault）のメモを受け取ります。まずすべてのメモがジャーナルに入り、その後は変更されるたびに1件ずつ入ります。保管庫（Vault）はそのまま残ります。

windows.ui.solstonearg0installsthenexttimethesolstoneappsta = solstone { $arg0 }は、windowsへのサインイン時も含め、次にsolstoneアプリが起動したときにインストールされます

windows.ui.solstoneisavailable = solstone { $v }を利用できます

windows.ui.solstoneisreadytoinstall = solstone { $v }のインストール準備ができました

windows.ui.solstonereadyinstall = solstoneのインストール準備ができました

windows.ui.somenotescouldntgointo = 一部のメモをジャーナルに入れられませんでした。solstoneアプリは、次に起動したときにもう一度試します。

windows.ui.somethingansweredpcatisnt = { $value }で何かがこのPCに応答しましたが、このPCがペアリングしているジャーナルではありません。今そのアドレスを使っている別のデバイスか、アイデンティティがリセットされた場合は自分のジャーナルの可能性があります。「応答したもの」の下にあるしるしが、今ジャーナルに表示されているしるしと一致する場合は、このPCをもう一度ペアリングしてください。

windows.ui.somethingansweredpcthroughrelayisn = リレー経由で何かがこのPCに応答しましたが、このPCがペアリングしているジャーナルではありません。これは直接の接続ほど確実ではありません。「応答したもの」の下にあるしるしが、今ジャーナルに表示されているしるしと一致する場合は、このPCをもう一度ペアリングしてください。そうでない場合は、ペアリングしないでください。

windows.ui.somethingotherthanyourjournalansweredcompare = ジャーナルの代わりに別のものが応答しました

windows.ui.somethingyouwereaddingdidntfinishsavingadditagai = 追加中だったものの保存が完了しませんでした。もう一度追加してください。

windows.ui.sourcesetupisunfinished = ソースのセットアップを完了してから、もう一度お試しください。

windows.ui.startfromtoday = 今日から始める

windows.ui.state = 状態

windows.ui.status = 状態

windows.ui.storage = ストレージ

windows.ui.storagelocation = 保存場所

windows.ui.storeappsallappsfromthemicrosoft = ストアアプリ（すべて）。Microsoft Storeのアプリは1つの項目を共有しているため、それを除外するとすべて除外されます

windows.ui.storedlocally = { $value }をローカルに保存済み

windows.ui.storedonthispc = このPCに保存済み

windows.ui.sync = 同期

windows.ui.syncingtoyourjournal = ジャーナルに同期しています…

windows.ui.takeoutphotos.action.addmissingparts = 足りないパートを追加…

windows.ui.takeoutphotos.action.addmoreparts = さらにパートを追加…

windows.ui.takeoutphotos.action.cancel = キャンセル

windows.ui.takeoutphotos.action.cancelimport = インポートをキャンセル

windows.ui.takeoutphotos.action.cancelscan = スキャンをキャンセル

windows.ui.takeoutphotos.action.chooseanotherfolder = 別のフォルダを選択…

windows.ui.takeoutphotos.action.choosearchives = アーカイブのパートを選択…

windows.ui.takeoutphotos.action.chooseexporttoresume = 再開するエクスポートを選択…

windows.ui.takeoutphotos.action.choosefolder = 展開済みのフォルダを選択…

windows.ui.takeoutphotos.action.close = 閉じる

windows.ui.takeoutphotos.action.dismiss = 閉じる

windows.ui.takeoutphotos.action.done = 完了

windows.ui.takeoutphotos.action.locateexport = エクスポートの場所を指定…

windows.ui.takeoutphotos.action.openreview = ジャーナルで確認

windows.ui.takeoutphotos.action.remove = 外す

windows.ui.takeoutphotos.action.removea11y = 選択から{ $name }を外す

windows.ui.takeoutphotos.action.rescantoresume = 再スキャンして再開

windows.ui.takeoutphotos.action.scanagain = もう一度スキャン

windows.ui.takeoutphotos.action.scanexport = エクスポートをスキャン

windows.ui.takeoutphotos.action.startfreshscan = 新しくスキャンを開始

windows.ui.takeoutphotos.action.stophere = ここで停止

windows.ui.takeoutphotos.action.tryagain = 再試行

windows.ui.takeoutphotos.action.viewinjournal = ジャーナルで表示

windows.ui.takeoutphotos.availability.featuredisabled = Google Takeoutの写真のスキャンは、このビルドではまだ準備ができていません。エクスポートはそのまま残り、コピーされません。

windows.ui.takeoutphotos.availability.markunconfirmed = Google Takeoutのエクスポートをスキャンする前に、ジャーナルのしるしを確認してください。確認するまで、ジャーナルには何も送られません。

windows.ui.takeoutphotos.availability.offline = 現在ジャーナルに接続できません。思い出に残る写真のうちどれを取り込むかを選ぶため、solstoneアプリにはジャーナルが必要です。接続してから、もう一度お試しください。

windows.ui.takeoutphotos.availability.serviceunavailable = 現在、Google Takeoutの写真のスキャンは利用できません。エクスポートはそのまま残り、コピーされません。

windows.ui.takeoutphotos.availability.unpaired = Google Takeoutの写真をインポートするには、ジャーナルを接続してください。思い出に残る写真のうちどれを取り込むかは、ジャーナルが選びます。

windows.ui.takeoutphotos.cancelconfirm.heading = 写真の取り込みを停止しますか？

windows.ui.takeoutphotos.cancelconfirm.keepgoing = 続ける

windows.ui.takeoutphotos.cancelconfirm.matched = { $count ->
       *[other] 写真{ $display }枚はすでにジャーナルの写真と一致していて、関連付けられたままになります。
    }

windows.ui.takeoutphotos.cancelconfirm.received = { $count ->
       *[other] 写真{ $display }枚はすでにジャーナルに届いていて、そのまま残ります。このインポートの確認や、写真の個別の削除は、ジャーナルでできます。
    }

windows.ui.takeoutphotos.cancelconfirm.remaining = { $count ->
       *[other] 残りの写真{ $display }枚は取り込まれません。
    }

windows.ui.takeoutphotos.cancelconfirm.stop = 写真の取り込みを停止

windows.ui.takeoutphotos.cancelconfirm.untouched = エクスポートには手を加えません。

windows.ui.takeoutphotos.cancelled.bodynone = ジャーナルには何も追加されませんでした。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.cancelled.heading = インポートをキャンセルしました

windows.ui.takeoutphotos.cancelled.nomore = これ以上の写真は取り込まれません。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.cancelled.received = { $count ->
       *[other] すでに届いた写真{ $display }枚は、ジャーナルに残ります。
    }

windows.ui.takeoutphotos.cancelled.stoppedheading = インポートが停止しました

windows.ui.takeoutphotos.completed.availability = { $count ->
       *[other] ジャーナルが残す写真は、ジャーナルが説明を付けると、撮影された日に表示されます。
    }

windows.ui.takeoutphotos.completed.localdups = { $count ->
       *[other] このエクスポート内の重複コピー{ $display }枚を、ローカルでまとめました。
    }

windows.ui.takeoutphotos.completed.maincopyplain = エクスポートはそのまま主なコピーとして残ります。

windows.ui.takeoutphotos.completed.maincopyreceived = エクスポートはそのまま主なコピーとして残ります。このインポートの確認や、写真の個別の削除は、ジャーナルでできます。

windows.ui.takeoutphotos.completed.matched.allbody = { $count ->
       *[other] 選んだ写真{ $display }枚はすべて、すでにジャーナルにある写真と一致し、別のコピーを追加せずに関連付けられました。
    }

windows.ui.takeoutphotos.completed.matched.heading = Google Takeoutの写真が一致しました

windows.ui.takeoutphotos.completed.matched.partialbody = { $count ->
       *[other] 選んだ写真のうち{ $display }枚がすでにジャーナルにある写真と一致し、別のコピーを追加せずに関連付けられました。
    }

windows.ui.takeoutphotos.completed.otherleftout = { $count ->
       *[other] 選んだ写真のうち、ほかの{ $display }枚は、以前ジャーナルで除外されていたため、今回も除外されました。
    }

windows.ui.takeoutphotos.completed.othermatched = { $count ->
       *[other] 選んだ写真のうち、ほかの{ $display }枚は、すでにジャーナルにある写真と一致し、別のコピーを追加せずに関連付けられました。
    }

windows.ui.takeoutphotos.completed.othersuppressed = { $count ->
       *[other] 選んだ写真のうち、ほかの{ $display }枚は、以前ジャーナルから外されていたため、今回も除外されました。
    }

windows.ui.takeoutphotos.completed.received.heading = Google Takeoutの写真を受け取りました

windows.ui.takeoutphotos.completed.received.plain = { $count ->
       *[other] 写真{ $display }枚がジャーナルに届きました。
    }

windows.ui.takeoutphotos.completed.received.single = { $count ->
       *[other] 写真{ $display }枚がジャーナルに届きました（{ $date }）。
    }

windows.ui.takeoutphotos.completed.received.span = 写真{ $display }枚がジャーナルに届きました（{ $earliest }～{ $latest }）。

windows.ui.takeoutphotos.completed.stayedout.allleftout = { $count ->
       *[other] 選んだ写真{ $display }枚はすべて、以前ジャーナルで除外されていたため、今回も除外されました。
    }

windows.ui.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
       *[other] 選んだ写真{ $display }枚はすべて、以前ジャーナルから外されていたため、今回も除外されました。
    }

windows.ui.takeoutphotos.completed.stayedout.heading = 新しく追加された写真はありません

windows.ui.takeoutphotos.destination = 取り込み先

windows.ui.takeoutphotos.details.leftoutreceipt = { $count ->
       *[other] 以前ジャーナルで除外された写真{ $display }枚（今回も除外）
    }

windows.ui.takeoutphotos.details.linked = { $count ->
       *[other] すでにジャーナルにある写真と一致した{ $display }枚（関連付け済み）
    }

windows.ui.takeoutphotos.details.localdups = { $count ->
       *[other] エクスポート内でまとめた重複コピー{ $display }枚
    }

windows.ui.takeoutphotos.details.otherleftout = { $count ->
       *[other] そのほかに除外された項目{ $display }件
    }

windows.ui.takeoutphotos.details.summary = インポートの詳細

windows.ui.takeoutphotos.details.suppressed = { $count ->
       *[other] 以前ジャーナルから外された写真{ $display }枚（今回も除外）
    }

windows.ui.takeoutphotos.details.unreadable = { $count ->
       *[other] 読み取れない項目{ $display }件をスキップ
    }

windows.ui.takeoutphotos.details.unsupported = { $count ->
       *[other] 対応していない形式の写真{ $display }枚をスキップ
    }

windows.ui.takeoutphotos.discovery.a11y.scanphotos = { $name }の写真を確認してスキャン

windows.ui.takeoutphotos.discovery.action.scanphotos = 写真をスキャン…

windows.ui.takeoutphotos.discovery.guarantee = 元の場所のままスキャンします。アーカイブ全体はコピーされず、思い出に残る写真だけが入り、エクスポートは主なコピーのままです。

windows.ui.takeoutphotos.discovery.kindphotos = Google フォトのエクスポートの可能性

windows.ui.takeoutphotos.discovery.kindphotosmixedexport = Google フォトのエクスポートの可能性 · 混在エクスポート

windows.ui.takeoutphotos.discovery.kindphotosmixedzip = Google フォトのエクスポートの可能性 · 混在ZIP

windows.ui.takeoutphotos.discovery.mixedcaveat = このエクスポートに含まれる、ほかのGoogle Takeout製品は、ここではインポートされません。対応しているほかのGoogle Takeout製品を取り込むには、Google フォトを含まない別のエクスポートをリクエストしてください。

windows.ui.takeoutphotos.discovery.reasonphotos = ZIPのファイル一覧が、Google フォトに一致しています。

windows.ui.takeoutphotos.discovery.reasonphotosgroup = { $count ->
       *[other] パート{ $display }個で、ZIPのファイル一覧がGoogle フォトに一致しています。
    }

windows.ui.takeoutphotos.empty.noeligible.body = solstoneアプリは、このエクスポートの中に、確認の対象になるJPEGまたはPNGの写真を見つけられませんでした。エクスポートには手を加えません。

windows.ui.takeoutphotos.empty.noeligible.heading = 確認の対象になる写真がありません

windows.ui.takeoutphotos.empty.nomemorable.body = { $count ->
       *[other] 確認した写真{ $display }枚の中に、思い出に残る写真はありませんでした。エクスポートには手を加えません。
    }

windows.ui.takeoutphotos.empty.nomemorable.heading = 取り込む思い出に残る写真はありません

windows.ui.takeoutphotos.empty.nophotos.body = solstoneアプリは、このエクスポートの中に、確認する写真ファイルを見つけられませんでした。エクスポートには手を加えません。

windows.ui.takeoutphotos.empty.nophotos.heading = 確認する写真が見つかりませんでした

windows.ui.takeoutphotos.failed.archive.body = アーカイブのパートの1つ以上が、破損しているか不完全なようです。該当するパートをダウンロードし直すか、Google Takeoutで新しいエクスポートをリクエストして、もう一度お試しください。何もコピーされていません。

windows.ui.takeoutphotos.failed.archive.bodypartial = アーカイブのパートの1つ以上が、破損しているか不完全なようです。該当するパートをダウンロードし直すか、Google Takeoutで新しいエクスポートをリクエストしてから、再スキャンして残りの写真を取り込んでください。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.failed.archive.heading = このアーカイブを読み取れませんでした

windows.ui.takeoutphotos.failed.encrypted.body = solstoneアプリは、パスワードで保護されたアーカイブをスキャンできません。先に展開して、代わりにそのフォルダを選択してください。何もコピーされていません。

windows.ui.takeoutphotos.failed.encrypted.heading = 暗号化されたアーカイブを読み取れませんでした

windows.ui.takeoutphotos.failed.folder.body = solstoneアプリは、このフォルダの読み取りを完了できませんでした。ショートカット、エイリアス、クラウド上のみのファイルがなく、読み取れるローカルファイルが入っていることを確認して、もう一度お試しください。何もコピーされていません。

windows.ui.takeoutphotos.failed.folder.bodypartial = solstoneアプリは、このフォルダの読み取りを完了できませんでした。ショートカット、エイリアス、クラウド上のみのファイルがなく、読み取れるローカルファイルが入っていることを確認してから、再スキャンして残りの写真を取り込んでください。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.failed.folder.heading = このエクスポートのフォルダを読み取れませんでした

windows.ui.takeoutphotos.failed.generic.body = インポートが完了する前に問題が発生しました。エクスポートはそのまま残り、コピーされません。

windows.ui.takeoutphotos.failed.generic.bodypartial = インポートが完了する前に問題が発生しました。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.failed.generic.heading = Google Takeoutの写真のインポートを完了できませんでした

windows.ui.takeoutphotos.failed.limit.body = このエクスポートのファイル数またはデータ量は、元の場所のままで行う1回のインポートの上限を超えています。番号付きのパートを省くのではなく、Google Takeoutで範囲を絞った完全なエクスポートをリクエストしてください。何もコピーされていません。

windows.ui.takeoutphotos.failed.limit.bodypartial = このエクスポートは、元の場所のままで行う1回のインポートの上限を超えました。番号付きのパートを省くのではなく、Google Takeoutで範囲を絞った完全なエクスポートをリクエストしてください。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.failed.limit.heading = エクスポートが大きすぎて一度にインポートできません

windows.ui.takeoutphotos.failed.limittgz.body = このTGZのエクスポートは、TGZのインポートの上限を超えました。先に展開してそのフォルダを選ぶか、Google TakeoutでZIPまたは範囲を絞った完全なエクスポートをリクエストしてください。何もコピーされていません。

windows.ui.takeoutphotos.failed.limittgz.bodypartial = このTGZのエクスポートは、TGZのインポートの上限を超えました。残りの写真を取り込むには、先に展開してそのフォルダを選ぶか、Google TakeoutでZIPまたは範囲を絞った完全なエクスポートをリクエストしてください。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.failed.limittgz.heading = エクスポートが大きすぎてTGZとしてインポートできません

windows.ui.takeoutphotos.failed.space.body = ジャーナルのある場所の空き容量を増やしてから、もう一度始めてください。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.failed.space.bodypartial = ジャーナルのある場所の空き容量を増やしてから、変更していないエクスポートを再スキャンして、残りを取り込んでください。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.failed.space.heading = ジャーナルのための空き容量が足りません

windows.ui.takeoutphotos.heading = Google Takeoutの写真

windows.ui.takeoutphotos.how.b1 = solstoneアプリは、ZIPまたはTGZのパートか、展開済みのエクスポートフォルダから、写真の日付、場所、お気に入り、そして項目がスクリーンショットか、共有されたものか、ゴミ箱にあるものかを、ローカルで読み取ります。

windows.ui.takeoutphotos.how.b2 = ジャーナルは、それらの詳細だけをもとに、思い出に残る写真のうちどれを日々に加えるかを選びます。ファイルのパス、ファイル名、アルバム名、人物の一覧は、このPCに残ります。

windows.ui.takeoutphotos.how.b3 = 確認するまで、写真の画像がジャーナルに入ることはありません。確認したあとも、入るのは選んだ写真の小さなコピーだけです。

windows.ui.takeoutphotos.how.b4 = 共有された写真は、お気に入りに登録したものでない限り入りません。

windows.ui.takeoutphotos.how.b5 = このバージョンは、JPEGとPNGの写真を読み取ります。動画はスキップし、HEICなどのほかの写真形式はスキップして数を数えます。

windows.ui.takeoutphotos.how.b6 = TGZのアーカイブでは、確認したあと、選んだ写真のためにもう一度ローカルで読み取る必要があります。

windows.ui.takeoutphotos.how.b7 = クラウド上のみのファイルはダウンロードしません。また、Googleにサインインしたり、エクスポートを自動で確認し続けたりすることは決してありません。

windows.ui.takeoutphotos.how.trigger = スキャンのしくみ

windows.ui.takeoutphotos.interrupted.changedheading = 一時停止中 · エクスポートが変更されました

windows.ui.takeoutphotos.interrupted.changedscanbody = スキャン中にエクスポートが変更されたため、新しくスキャンを開始してください。ジャーナルには何も入りませんでした。

windows.ui.takeoutphotos.interrupted.changedtransferbody = スキャン後にエクスポートが変更されたため、残りの写真を取り込むには、新しくスキャンを開始してください。

windows.ui.takeoutphotos.interrupted.errorbodyinplace = このインポートは、完了する前に中断されました。変更していないエクスポートを再スキャンし、もう一度確認して、残りの写真を取り込んでください。

windows.ui.takeoutphotos.interrupted.errorbodyrechoose = このインポートは、完了する前に中断されました。変更していないエクスポートをもう一度選んで再スキャンし、残りの写真を取り込むことを確認してください。

windows.ui.takeoutphotos.interrupted.journalerror.title = インポートの確認が必要です

windows.ui.takeoutphotos.interrupted.missingbody = ドライブを再接続するか、変更していないエクスポートの場所を指定して再スキャンし、残りの取り込みを完了してください。

windows.ui.takeoutphotos.interrupted.missingheading = 再開できませんでした · エクスポートが見つかりません

windows.ui.takeoutphotos.interrupted.offlineautobody = この実行の期限が切れる前にジャーナルが再接続すると、自動で再開します。そうでない場合は、変更していないエクスポートを再スキャンして完了できます。

windows.ui.takeoutphotos.interrupted.offlineautoheading = 一時停止中 · ジャーナルを待っています

windows.ui.takeoutphotos.interrupted.offlinemanualheading = 一時停止中 · ジャーナルに接続できません

windows.ui.takeoutphotos.interrupted.offlinemanualinplacebody = ジャーナルに接続できませんでした。再接続したら、変更していないエクスポートを再スキャンし、もう一度確認して、残りの写真を取り込んでください。

windows.ui.takeoutphotos.interrupted.offlinemanualrechoosebody = ジャーナルに接続できませんでした。再接続したら、変更していないエクスポートをもう一度選んで再スキャンし、残りの写真を取り込むことを確認してください。

windows.ui.takeoutphotos.interrupted.restartbodyinplace = { $count ->
       *[other] 取り込む写真があと{ $display }枚残っています。変更していないエクスポートを再スキャンし、もう一度確認して、残りを取り込んでください。
    }

windows.ui.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
       *[other] 取り込む写真があと{ $display }枚残っています。変更していないエクスポートをもう一度選んで再スキャンし、残りを取り込むことを確認してください。
    }

windows.ui.takeoutphotos.interrupted.restartbodyunknown = 前回のインポートは完了しませんでした。変更していないエクスポートをもう一度選んで再スキャンし、残りの写真を取り込むことを確認してください。

windows.ui.takeoutphotos.interrupted.restartheadingcounts = { $count ->
       *[other] 選んだ写真{ $totalDisplay }枚中{ $doneDisplay }枚でインポートを一時停止中
    }

windows.ui.takeoutphotos.interrupted.restartheadingplain = インポートは一時停止中

windows.ui.takeoutphotos.interrupted.scanbody = ジャーナルには何も入りませんでした。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.interrupted.scanheading = スキャンが完了しませんでした

windows.ui.takeoutphotos.issue.cloud.body = solstoneアプリは、ダウンロードが始まらないように、クラウド上のみのファイルを開きません。先にエクスポート全体をローカルにダウンロードしてから、もう一度選んでください。

windows.ui.takeoutphotos.issue.cloud.heading = { $count ->
       *[other] ファイル{ $display }個がこのPCにダウンロードされていません
    }

windows.ui.takeoutphotos.issue.gap.bodyplural = Google Takeoutでは、写真とその日付のファイルが別々のパートに入ることがあります。パートをまたいで写真と日付のファイルが対応するように、スキャンの前にパート{ $missing }を追加してください。

windows.ui.takeoutphotos.issue.gap.bodysingular = Google Takeoutでは、写真とその日付のファイルが別々のパートに入ることがあります。パートをまたいで写真と日付のファイルが対応するように、スキャンの前にパート{ $missing }を追加してください。

windows.ui.takeoutphotos.issue.gap.headingplural = パート{ $missing }がありません

windows.ui.takeoutphotos.issue.gap.headingsingular = パート{ $missing }がありません

windows.ui.takeoutphotos.issue.location.body = ショートカット、エイリアス、ネットワークフォルダではなく、ローカルドライブ上のファイルかフォルダを選んでください。何もコピーされていません。

windows.ui.takeoutphotos.issue.location.heading = エクスポートの場所に対応していません

windows.ui.takeoutphotos.issue.mixed.body = 1つのGoogle Takeoutのエクスポートから、重複のない番号付きのZIPまたはTGZのパートを選んでください。

windows.ui.takeoutphotos.issue.mixed.heading = これらのパートは一緒にスキャンできません

windows.ui.takeoutphotos.issue.notphotos.body = solstoneアプリは、選んだものの中にGoogle フォトのエクスポートを見つけられませんでした。ファイルには手を加えません。

windows.ui.takeoutphotos.issue.notphotos.bodysuggested = これはGoogle フォトではなく、{ $kind }のようです。代わりに「ファイルを選択…」から選んでください。

windows.ui.takeoutphotos.issue.notphotos.heading = ここにGoogle フォトは見つかりませんでした

windows.ui.takeoutphotos.issue.pickerlimit.body = 一度に選べるアーカイブのパートは128個までなので、以前に選んだパートも含めて、この選択は解除されました。「さらにパートを追加…」を使って、すべてのパートを最大128個ずつ選び直してから、スキャンを1回だけ開始してください。この上限は、新しいエクスポートが必要だという意味ではありません。以前のインポートと、一時停止中のインポートには影響しません。

windows.ui.takeoutphotos.issue.pickerlimit.heading = 一度に選んだアーカイブのパートが多すぎます

windows.ui.takeoutphotos.issue.unreadable.body = solstoneアプリは、このローカルのエクスポートを開けませんでした。ファイルがローカルドライブ上にあって読み取れることを確認して、もう一度お試しください。何もコピーされていません。

windows.ui.takeoutphotos.issue.unreadable.heading = 選んだものを読み取れませんでした

windows.ui.takeoutphotos.picker.helper = 1つのエクスポートのZIPまたはTGZのパートをすべて選ぶか、展開済みのGoogle Takeoutのフォルダを選んでください。

windows.ui.takeoutphotos.preparing.archives = { $count ->
       *[other] アーカイブのパート{ $display }個を選択済み（{ $size }）
    }

windows.ui.takeoutphotos.preparing.folder = 展開済みのエクスポートフォルダ: { $folder }

windows.ui.takeoutphotos.preparing.tgznote = TGZのパートは先頭から順に読み取られるため、スキャンと、選んだ写真の取り込みで、それぞれ1回ずつアーカイブをローカルで読み取ります。

windows.ui.takeoutphotos.preparing.unknowntotal = { $count ->
       *[other] パート{ $parts }を選択しています。Google Takeoutはエクスポートのパートの数を示さないため、残りのパートがあれば、スキャンの前に追加してください。
    }

windows.ui.takeoutphotos.prescan.disclosure = エクスポートは今の場所にそのまま残り、これからも主なコピーです。solstoneアプリがアーカイブ全体をコピーすることは決してなく、思い出に残る写真だけが小さなコピーとして入ります。大きなエクスポートは、ローカルでの読み取りに時間がかかることがあります。

windows.ui.takeoutphotos.recap.leftout = { $count ->
       *[other] 選んだ写真のうち{ $display }枚は以前ジャーナルで除外されていたため、今回も除外されました。
    }

windows.ui.takeoutphotos.recap.matched = { $count ->
       *[other] 選んだ写真のうち{ $display }枚がすでにジャーナルにある写真と一致し、関連付けられたままになっています。
    }

windows.ui.takeoutphotos.recap.none = 新しく届いた写真はまだありません。

windows.ui.takeoutphotos.recap.received = { $count ->
       *[other] 写真{ $display }枚はすでにジャーナルに届いていて、そのまま残ります。
    }

windows.ui.takeoutphotos.recap.suppressed = { $count ->
       *[other] 選んだ写真のうち{ $display }枚は以前ジャーナルから外されていたため、今回も除外されました。
    }

windows.ui.takeoutphotos.review.body = スキャンが完了しました。何かが入る前に、選んだ写真、期間、詳細をジャーナルで確認してください。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.review.bodyresuming = 変更していないエクスポートの再スキャンが完了しました。残りの写真を取り込むには、ジャーナルで確定してください。エクスポートはそのまま残ります。

windows.ui.takeoutphotos.review.heading = ジャーナルで確認できます

windows.ui.takeoutphotos.review.headingresuming = ジャーナルで確定できます

windows.ui.takeoutphotos.scan.localdetail = 写真の詳細を読み取り、日付をローカルで対応させています。写真はまだ取り込まれていません。

windows.ui.takeoutphotos.scan.localheading = エクスポートを元の場所のままスキャンしています…

windows.ui.takeoutphotos.scan.partcounter = パート{ $done }/{ $total }

windows.ui.takeoutphotos.scan.photoschecked = { $count ->
       *[other] 写真{ $display }枚を確認済み
    }

windows.ui.takeoutphotos.scan.photosfound = { $count ->
       *[other] 写真{ $display }枚が見つかりました
    }

windows.ui.takeoutphotos.scan.selectingdetail = ジャーナルが、それらの詳細をもとに、どの写真を日々に加えるかを選んでいます。写真はまだ取り込まれていません。

windows.ui.takeoutphotos.scan.selectingheading = ジャーナルを使って思い出に残る写真を選んでいます…

windows.ui.takeoutphotos.scan.unreadableskipped = { $count ->
       *[other] 読み取れない項目{ $display }件をスキップ
    }

windows.ui.takeoutphotos.scan.unsupportedskipped = { $count ->
       *[other] 対応していない形式の写真{ $display }枚をスキップ
    }

windows.ui.takeoutphotos.tile.attention = Google Takeoutの写真 · インポートを開いて理由を確認

windows.ui.takeoutphotos.tile.paused = Google Takeoutの写真

windows.ui.takeoutphotos.tile.review = Google Takeoutの写真を確認

windows.ui.takeoutphotos.tile.scanning = Google Takeoutの写真

windows.ui.takeoutphotos.tile.scanningword = スキャン中

windows.ui.takeoutphotos.tile.sending = { $count ->
       *[other] Google Takeoutの写真{ $totalDisplay }枚中{ $doneDisplay }枚
    }

windows.ui.takeoutphotos.transfer.arrived = { $count ->
       *[other] 写真{ $display }枚がジャーナルに届きました。
    }

windows.ui.takeoutphotos.transfer.availability = ジャーナルが残す写真は、ジャーナルが説明を付けると、撮影された日に表示されます。

windows.ui.takeoutphotos.transfer.heading = 選んだ写真を取り込んでいます…

windows.ui.takeoutphotos.transfer.linked = { $count ->
       *[other] 写真{ $display }枚がすでにジャーナルにある写真と一致し、別のコピーを追加せずに関連付けられました。
    }

windows.ui.takeoutphotos.transfer.progressarrived = { $count ->
       *[other] 写真{ $totalDisplay }枚中{ $doneDisplay }枚がジャーナルに届きました
    }

windows.ui.takeoutphotos.transfer.progressfinished = { $count ->
       *[other] 選んだ写真{ $totalDisplay }枚中{ $doneDisplay }枚が完了
    }

windows.ui.takeoutphotos.transfer.tgznote = 選んだ写真をTGZのアーカイブからローカルで読み取っています。

windows.ui.takeoutphotos.transfer.unreadableskipped = { $count ->
       *[other] スキャン中に、読み取れない項目{ $display }件をスキップしました。
    }

windows.ui.takeoutphotos.transfer.unsupportedskipped = { $count ->
       *[other] スキャン中に、対応していない形式の写真{ $display }枚をスキップしました。
    }

windows.ui.takeoutphotos.unsupported.body = 元の場所のままスキャンしたGoogle Takeoutから写真を選ぶには、ジャーナルのアップデートが必要です。エクスポートはそのまま残り、コピーされません。

windows.ui.takeoutphotos.unsupported.heading = Google Takeoutの写真をインポートするには、ジャーナルをアップデートしてください

windows.ui.text = { $name }。{ $value2 }

windows.ui.text3 = { $name }、{ $name2 } · { $value3 } { $value4 }

windows.ui.text6 = { $status }: { $reason }

windows.ui.textcontent = 別のペアリングリンクが届きました: 使うか、閉じてください。

windows.ui.textcontent2 = ペアリングしています…

windows.ui.textcontent4 = ショートカットをクリア

windows.ui.textcontent5 = { $level }×

windows.ui.textfilestxt = テキストファイル (*.txt)

windows.ui.thatcomboisinusebyanother = その組み合わせは別のアプリで使われています。ほかの組み合わせを選んでください。

windows.ui.thatdidnotfinish = 完了しませんでした

windows.ui.thatfolderisntobsidianvault = そのフォルダはObsidianの保管庫（Vault）ではないため、何も送信されませんでした。

windows.ui.thatfoldersnamecant = そのフォルダの名前は、ジャーナルで保管庫（Vault）の名前として使えません。フォルダの名前を変更して、もう一度お試しください。

windows.ui.thatpairinglinkisntonethe = そのペアリングリンクは、solstoneアプリが読み取れるものではありません。ジャーナルから新しいペアリングリンクを取得して、もう一度お試しください。

windows.ui.thearg0folderisntonthispcanymore = { $arg0 }フォルダは、もうこのPCにありません。

windows.ui.thecopyisalreadygonesothisonlyclearsitfromhere = コピーはすでにないため、ここの表示から消えるだけです。

windows.ui.thecopyonthisdeviceismissing = このデバイス上のコピーがありません

windows.ui.thedownloaddidnotfinish = { $leading }· ダウンロードは完了しませんでした

windows.ui.thelast30days = 過去30日間

windows.ui.thelast6months = 過去6か月間

windows.ui.thelastcheckforupdatesfailed = { $leading }· 前回はアップデートを確認できませんでした

windows.ui.thelastyear = 過去1年間

windows.ui.thepairingwindowclosedgetanew = ペアリングの受付時間が終わりました。ジャーナルから新しいペアリングリンクを取得して、もう一度お試しください。

windows.ui.thereisntenoughroomonthisdevice = このデバイスには十分な空き容量がありません

windows.ui.theserulesareactivenowbutcouldn = これらのルールは現在有効ですが、保存できなかったため、再起動すると失われる可能性があります。

windows.ui.thesolstoneappusesonemicrophoneat = solstoneアプリが一度に使うマイクは1つです。どれを使うかと、どのくらいブーストするかを設定します。

windows.ui.thetopenabledmicrophoneisuseduse = オンになっているマイクのうち、いちばん上のものが使われます。順番は↑ ↓で設定します。利用できないマイクがある場合、solstoneアプリは次のマイクに切り替えます。

windows.ui.theupdatecouldntbeinstalled = { $leading }· アップデートをインストールできませんでした

windows.ui.thisbuildcantupdateitself = このビルドは自動ではアップデートできません

windows.ui.thisconnectioncouldnotbesavedtry = この接続を保存できませんでした。もう一度試すか、ジャーナルのペアリングリンクを貼り付けてください。

windows.ui.thisconnectioncouldnotfinishtryagain = この接続を完了できませんでした。もう一度試すか、ジャーナルの新しいペアリングリンクを貼り付けてください。

windows.ui.thisconnectioncouldnotfinishtryagain2 = この接続を完了できませんでした。もう一度お試しください。

windows.ui.thiscouldntbereadadditagain = 読み取れませんでした。もう一度追加してください

windows.ui.thisdevicecantconvertthisphoto = このデバイスはこの写真を変換できません

windows.ui.thisdevicecouldntopenitssaved = このPCは、保存済みのジャーナルへの接続を開けませんでした。送信待ちのものは引き続きここにあります。再接続するには、もう一度ペアリングしてください。

windows.ui.thisdeviceisnotpairedwithyourjournalimportswaith = このデバイスはジャーナルとペアリングされていません。ジャーナルを接続するまで、インポートはここで待機します。

windows.ui.thisdeviceisntonanetwork = このPCはネットワークに接続していません。ペアリングではジャーナルに直接接続する必要があるため、ジャーナルと同じWi-Fiに接続して、もう一度お試しください。solstoneアプリが受け取ったものはすべてこのPCにあり、再接続すると同期されます。

windows.ui.thisjournallinkisntvalid = このジャーナルのリンクは無効です。

windows.ui.thislinkcouldnotbedismissedtry = このリンクを閉じられませんでした。もう一度お試しください。

windows.ui.thislinkcouldnotbeusedtry = このリンクを使えませんでした。もう一度お試しください。

windows.ui.thislistappliestoactivitytoo = このリストはアクティビティにも適用されます

windows.ui.thisonlytakesamoment = すぐに終わります

windows.ui.thispc = このPC

windows.ui.thispccantconnecttoyour = このPCは、保存済みのペアリングではジャーナルに接続できません。ジャーナルから新しいペアリングリンクを取得して、もう一度ペアリングしてください。

windows.ui.thispccouldntworkoutyour = このPCはジャーナルのしるしを割り出せなかったため、見比べるものがありません。リンクが自分のジャーナルのものだと確信できる場合にのみ続けてください。

windows.ui.thisreadsthewindowtitleandmatches = ウィンドウのタイトルを読み取り、EdgeとFirefoxのプライベートウィンドウを判別します。確認したのはEdge 153とFirefox 156で、どちらも英語に設定した状態です。ブラウザのアップデートや別の言語によってタイトルが変わることがあり、その場合、そこでのプライベートウィンドウがジャーナルに入る可能性があります。Chrome 153とBrave 153はタイトルにプライベートモードを表示せず、ほかのブラウザは判別の対象外のため、それらのプライベートウィンドウはジャーナルに入ります。あるブラウザのすべてのウィンドウをジャーナルに入れないようにするには、下の除外するアプリにそのブラウザを追加してください。

windows.ui.thisremovesthecopyonthisdevicesoitwontreachyourj = このデバイス上のコピーを削除するため、ジャーナルには届きません。

windows.ui.thisremovesthecopyonthisdeviceyourjournalmaystil = このデバイス上のコピーを削除します。ジャーナルは、すでに持っているコピーを取り込む可能性があります。

windows.ui.thissetuplinkcouldnotbeused = このセットアップリンクを使えませんでした。ジャーナルに戻って新しいリンクを取得するか、ここにペアリングリンクを貼り付けてください。

windows.ui.thisstepcouldnotfinishtryagain = このステップを完了できませんでした。もう一度お試しください。

windows.ui.thisstepcouldntfinishtryagain = このステップを完了できませんでした。もう一度お試しください。

windows.ui.titlekeywords = タイトルのキーワード

windows.ui.titlekeywordtoexclude = 除外するタイトルのキーワード

windows.ui.toolargebring = 大きすぎて取り込めません

windows.ui.trynow = 今すぐ試す

windows.ui.trynowarg0 = 今すぐ試す、{ $arg0 }

windows.ui.tryopeningthelinkagain = リンクをもう一度開いてみてください。

windows.ui.turningoffstopsbringingchangeswhat = オフにすると、変更は取り込まれなくなります。すでにジャーナルにあるものはジャーナルに残り、待機中のものは、もう一度オンにするまでこのコンピューターに残ります。

windows.ui.turnitonanytime = いつでもオンにできます。

windows.ui.turnoff = オフにする

windows.ui.turnon = { $accessiblename }をオンにする

windows.ui.unavailable = 利用できません

windows.ui.unavailableword = 利用不可

windows.ui.unknown = 不明

windows.ui.unknownjournals = 不明なジャーナル

windows.ui.untiliresume = 自分で再開するまで

windows.ui.usethislink = このリンクを使う

windows.ui.usevault = この保管庫（Vault）を使う

windows.ui.value15minutes = 15分

windows.ui.value1hour = 1時間

windows.ui.value30minutes = 30分

windows.ui.vaults = 保管庫（Vault）

windows.ui.vaultscomputer = このコンピューターの保管庫（Vault）

windows.ui.vaultwithnamealreadyjournal = この名前の保管庫（Vault）は、すでにジャーナルにあります

windows.ui.viewdetails = 詳細を表示

windows.ui.waiting = 待機中

windows.ui.waitingforajournalupdateyourscreenshotswaitonthi = ジャーナルのアップデートを待っています。スクリーンショットはこのPCで待機します。

windows.ui.waitingforyouranswer = 回答を待っています

windows.ui.waitingforyoutoconfirmyourjournalsmark = ジャーナルのしるしの確認を待っています

windows.ui.waitingjournalupdate = ジャーナルのアップデートを待っています

windows.ui.waitingreachjournal = ジャーナルへの接続を待っています

windows.ui.waitingsynccount = { $count ->
       *[other] { $count }件が同期待ち
    }

windows.ui.waitingtogotoyourjournal = ジャーナルに入るのを待っています

windows.ui.waitingtogotoyourjournalx5d789db5 = ジャーナルに入るのを待っています。

windows.ui.waitingtosync = 同期待ち

windows.ui.waitingword = 待機中

windows.ui.whatanswered = 応答したもの

windows.ui.whatiswaiting = 待機中のもの

windows.ui.whatsalreadyinyourjournalstayswhenyoupauseorturn = すでにジャーナルにあるものは、一時停止してもオフにしても残ります。

windows.ui.whatyousharestaysonthispc = 共有したものは、自分のデバイスにあるジャーナルに入るまで、このPCに残ります。ジャーナルはいつも非公開で、自分だけのものです。

windows.ui.whatyouturnongoesintoyour = オンにしたものはジャーナルに入ります。

windows.ui.whilethisisonthesolstoneapptakesinsoundandallofi = オンの間、solstoneアプリは音を受け取り、そのすべてがジャーナルに入ります。

windows.ui.whilethisisonthesolstoneapptakesinthescreenshots = オンの間、solstoneアプリはこのPCで撮ったスクリーンショットを受け取り、ジャーナルは1枚ずつ、撮った時刻（分）のところに残します。

windows.ui.whilethisisonthesolstoneapptakesinwhatsonyourscr = オンの間、solstoneアプリは画面に表示されているものを受け取り、そのすべてがジャーナルに入ります。

windows.ui.windowsfromtheseappsneverreachyour = これらのアプリのウィンドウがジャーナルに入ることはありません。

windows.ui.windowswhosetitlecontainsawordyou = 選んだ単語がタイトルに含まれるウィンドウがジャーナルに入ることはありません。

windows.ui.withactivity = アクティビティを含む

windows.ui.withcomputersound = コンピューターの音を含む

windows.ui.yesterday = 昨日

windows.ui.youcanturneachsourceonor = 各ソースは、ソース画面でオンまたはオフにできます。

windows.ui.youchoosewhichsourcesareon = どのソースをオンにするかは、自分で選びます。

windows.ui.youllseehowmanyscreenshotstherearebeforeanycomei = 取り込む前に、スクリーンショットが何枚あるかを確認できます。

windows.ui.yourjournal = 自分の · ジャーナル

windows.ui.yourjournalcanttakethiskindoffile = ジャーナルはこの種類のファイルを受け取れません

windows.ui.yourjournalcouldntacceptthis = ジャーナルがこの項目を受け入れられませんでした。ジャーナルを確認するか、この項目を外してもう一度インポートしてください。

windows.ui.yourjournaldoesntsupportthismove = ジャーナルはまだこの移行に対応していません。送信待ちのものはこのPCに残ります。ジャーナルをアップデートして、もう一度お試しください。

windows.ui.yourjournalneedsanewlink = ジャーナルの新しいリンクが必要です

windows.ui.yourjournalnotsetupyet = ジャーナル、まだセットアップされていません

windows.ui.yourjournalopenedbutsetupprogresscould = ジャーナルは開きましたが、セットアップの進行状況を保存できませんでした。もう一度お試しください。

windows.ui.yourjournalshowsthissamemarkbeside = ジャーナルでは、ペアリングリンクの横にこれと同じしるしが表示されます。完全に一致している必要があります。

windows.ui.yourjournalsmarkunavailablerightnow = ジャーナルのしるし、現在は利用できません

windows.ui.yourjournalstoppedacceptingthisdeviceimportswait = ジャーナルがこのデバイスを受け付けなくなりました。もう一度ペアリングするまで、送信待ちのものはここに残ります。

windows.ui.yourshortcut = 設定したショートカット

windows.ui.yousaidthismarkdoesntmatch = このしるしはジャーナルに表示されているものと一致しないと答えたため、このPCはペアリングされていません。間違ったリンクを貼り付けたか、何か問題があるのかもしれません。ジャーナルの新しいリンクを貼り付けるか、support@solstone.appにメールで連絡してください。お手伝いします。
windows.updates.lastcheckedunknown = 最終確認の日時: 不明

windows.window.exitfullscreen = 全画面表示を終了

windows.folders.software.confirmaction = 取り込む

windows.folders.software.confirmbody = ソフトウェアパッケージの中にあるもののうち、選んだ種類と期間に合うものがジャーナルに入ります。数千個のファイルになることもあり、あとでこれをオフにしても、ジャーナルに残ります。

windows.folders.software.confirmtitle = ソフトウェアパッケージを取り込みますか？

windows.folders.software.heading = ソフトウェアパッケージ

windows.folders.software.leftout = 除外中のソフトウェアパッケージ

windows.folders.software.offnote = ツールキット、コードライブラリ、ビルドの生成物は、通常は自分で作ったものではないため、これをオンにしない限り除外されます。

windows.folders.software.onnote = ツールキット、コードライブラリ、ビルドの生成物も入りますが、選んだ種類と期間に合うものだけです。

windows.folders.software.showall = { $count }個をすべて表示

windows.folders.software.staysnote = すでにジャーナルにあるものは残ります。

windows.folders.software.toggle = ソフトウェアパッケージを取り込む
