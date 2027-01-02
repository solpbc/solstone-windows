windows.about.app = windows 앱

windows.about.dayago = { $count ->
       *[other] { $count }일 전
    }

windows.about.hourago = { $count ->
       *[other] { $count }시간 전
    }

windows.about.journal = 저널

windows.about.justnow = 방금

windows.about.lastseen = { $line } · 마지막으로 확인됨: { $age }

windows.about.line0 = { $label } { $version }

windows.about.line1 = { $label } { $version } ({ $build })

windows.about.line2 = { $label } { $version } · { $platform }

windows.about.line3 = { $label } { $version } ({ $build }) · { $platform }

windows.about.line4 = { $label } { $version } · { $arch }

windows.about.line5 = { $label } { $version } ({ $build }) · { $arch }

windows.about.line6 = { $label } { $version } · { $platform } · { $arch }

windows.about.line7 = { $label } { $version } ({ $build }) · { $platform } · { $arch }

windows.about.minuteago = { $count ->
       *[other] { $count }분 전
    }

windows.about.unknown = 저널 버전을 알 수 없음

windows.addmore.browseall = 내 저널의 모든 가져오기 도구 둘러보기

windows.addmore.browsealldesc = 일기 앱, 블로그, AI 채팅, 메모, 신체

windows.addmore.choosefiles = 이 PC에서 파일 선택

windows.addmore.choosefilesdesc = PDF, 오디오, 이미지 또는 앱 내보내기 파일

windows.addmore.devicesunavailable = 지금은 다른 기기 중 어떤 기기가 이 소스를 사용하는지 불러오지 못했습니다.

windows.addmore.empty = "{ $query }"에 대한 검색 결과가 없습니다.

windows.addmore.guide = 가이드

windows.addmore.includesfamily = { $member } 포함

windows.addmore.loadingnote = 내 저널을 확인하는 중…

windows.addmore.localaudiodesc = 마이크와 컴퓨터 소리

windows.addmore.localbrowsersdesc = 브라우저에서 허용한 사이트의 페이지

windows.addmore.localclaudecodedesc = Claude Code에 입력한 내용, 그 직전의 답변, 각 세션의 마지막 답변

windows.addmore.localcodexdesc = Codex에 입력한 내용, 그 직전의 답변, 각 세션의 마지막 답변

windows.addmore.localfoldersdesc = 선택한 폴더의 메모, 문서, 사진

windows.addmore.localobsidiandesc = 로컬 보관함의 Markdown 메모

windows.addmore.localscreendesc = 화면과 앱 활동

windows.addmore.localscreenshotsdesc = 이 PC에 저장된 스크린샷

windows.addmore.needsjournal = 저널 필요

windows.addmore.offlinenote = 지금은 내 저널에 연결하지 못했습니다. 이 PC의 소스와 파일 가져오기는 계속 작동합니다.

windows.addmore.openfailed = 지금은 내 저널을 열지 못했습니다. 다시 시도하세요.

windows.addmore.openimports = 내 저널에서 가져오기 열기

windows.addmore.opensources = 내 저널에서 소스 열기

windows.addmore.refusednote = 내 저널이 더 이상 이 PC의 연결을 허용하지 않습니다. 다시 페어링하면 저널에 연결된 소스, 앱 가져오기 도구, 다른 기기의 소스를 볼 수 있습니다.

windows.addmore.searcharia = 소스, 앱, 가져오기 검색

windows.addmore.searchclear = 검색 지우기

windows.addmore.searchplaceholder = 소스, 앱, 내보내기 파일 검색

windows.addmore.sectionimports = 다른 앱에서 가져오기

windows.addmore.sectionlocal = 이 PC에서

windows.addmore.sectionlocalactive = 이미 이 PC에 있음

windows.addmore.sectionotherdevices = 다른 기기에서 사용 가능

windows.addmore.sectionsyncs = 내 저널에 연결

windows.addmore.setup = 설정

windows.addmore.unpairednote = 저널을 연결하면 저널에 연결된 소스, 앱 가져오기 도구, 다른 기기의 소스를 볼 수 있습니다.

windows.addmore.unsupportednote = 여기에서 저널 소스와 가져오기 도구를 둘러보려면 내 저널을 업데이트하세요.

windows.addmore.usedon = 사용 중인 기기: { $devices }

windows.agents.automationwarning = 직접 입력하는 세션에만 사용하세요. 여기에서 다른 도구가 { $agent }의 실행을 제어하거나 래핑한다면 사용하지 마세요. 자동으로 입력된 내용도 직접 입력한 내용과 똑같아 보이기 때문입니다.

windows.agents.checking = 세션 확인 중…

windows.agents.checkingdetail = { $agent } 세션을 확인하는 중…

windows.agents.choicehelper = "계속 켜 두기"를 선택하면 기존 기록이 내 저널에 들어가고, 새 세션을 위해 소스가 계속 켜져 있습니다. "한 번만 가져오기"를 선택하면 기존 기록을 한 번 가져오고 소스는 꺼진 상태로 유지됩니다.

windows.agents.claudecodebreath = solstone 앱은 Claude Code에 입력한 내용을 그 직전의 답변과 함께 받고, 세션에 30분 동안 활동이 없으면 그 세션의 마지막 답변도 받습니다. 이 모든 것은 내 저널에 들어갑니다. 도구 출력과 비대화형 세션 또는 SDK 세션은 제외됩니다. Claude Code가 보관하는 대화 기록보다 오래된 프롬프트는 답변 없이 들어옵니다.

windows.agents.codexbreath = solstone 앱은 Codex에 입력한 내용을 그 직전의 답변과 함께 받고, 세션에 30분 동안 활동이 없으면 그 세션의 마지막 답변도 받습니다. 이 모든 것은 내 저널에 들어갑니다. 도구 출력과 비대화형 세션 또는 SDK 세션은 제외됩니다.

windows.agents.importing = 기록 가져오는 중…

windows.agents.importingdetail = { $agent } 기록을 가져오는 중…

windows.agents.importonce = 한 번만 가져오기

windows.agents.keepon = 계속 켜 두기

windows.agents.paused = solstone 앱이 일시 중지된 동안 이 소스도 일시 중지됩니다.

windows.agents.staysinjournal = 이 소스를 꺼도 이미 내 저널에 있는 것은 그대로 남습니다.

windows.agents.trouble = { $agent } 세션에 문제가 있습니다. { $agent } 세션 로그를 읽을 수 있는지, 내 저널에 연결할 수 있고 내 저널이 최신 상태인지 확인한 다음 다시 시도하세요.

windows.agents.troublesub = 완료하지 못함

windows.agents.turnoff = 끄기

windows.agents.waiting = { $count ->
       *[other] { $display }개 동기화 대기 중
    }

windows.audio.enablemics = 마이크 다시 켜기

windows.audio.micfaultdetail = 다시 시도했지만 마이크 수신이 중지되었습니다. 마이크 연결을 확인한 다음 수신을 다시 시작하세요.

windows.audio.micfaulttile = 마이크 수신이 중지되었습니다.

windows.audio.micsdisabled = 모든 마이크가 꺼져 있습니다.

windows.audio.soundfaultdetail = 다시 시도했지만 컴퓨터 소리 수신이 중지되었습니다. 소리 출력을 확인한 다음 수신을 다시 시작하세요.

windows.audio.soundfaulttile = 컴퓨터 소리 수신이 중지되었습니다.

windows.browser.discarded = 버림

windows.browser.reopenfailed = 다시 시도했지만 이 PC에 있는 브라우저 페이지를 여전히 읽지 못했습니다.

windows.browser.storagefailed = 이 PC에 있는 브라우저 페이지를 읽지 못했습니다. 삭제된 것은 없습니다.

windows.dashboardlock.heading = 대시보드 잠금

windows.dashboardlock.locked = 내 저널의 대시보드가 잠겨 있습니다

windows.dashboardlock.on = 이 PC의 solstone 앱에 있는 저널 창에 적용됩니다. 브라우저에서 연 페이지는 저널 PIN도 설정한 경우에만 잠깁니다.

windows.dashboardlock.options = 기기 설정 열기

windows.dashboardlock.paused = 대시보드 잠금이 켜져 있지만 지금은 Windows Hello가 설정되어 있지 않아 이 앱이 대시보드를 잠글 수 없습니다. 저널 PIN을 설정했다면 저널 PIN은 여전히 대시보드를 잠급니다. 설정의 로그인 옵션에서 Windows Hello를 설정하거나, 여기에서 대시보드 잠금을 끄세요.

windows.dashboardlock.pausedunavailable = 대시보드 잠금이 켜져 있지만 지금은 이 PC에서 기기 잠금 해제를 사용할 수 없어 이 앱이 대시보드를 잠글 수 없습니다. 저널 PIN은 여전히 대시보드를 잠급니다. 아직 설정하지 않았다면 내 저널의 설정에서 저널 PIN을 설정하거나, 여기에서 대시보드 잠금을 끄세요.

windows.dashboardlock.pin = 저널 PIN으로 잠금 해제

windows.dashboardlock.reason = 내 저널의 대시보드 잠금 해제

windows.dashboardlock.retry = 잠금 해제가 끝나지 않았습니다. 다시 시도하세요.

windows.dashboardlock.setup = 여기에서 기기 잠금 해제를 사용하려면 windows 로그인 옵션에서 Windows Hello를 설정하세요. 내 저널의 설정에서 저널 PIN을 설정할 수도 있습니다.

windows.dashboardlock.toggle = Windows Hello로 잠금 해제

windows.dashboardlock.turnoff = 대시보드 잠금 끄기

windows.dashboardlock.unavailable = 이 PC에서는 Windows Hello를 사용할 수 없습니다. 대시보드를 잠그려면 내 저널의 설정에서 저널 PIN을 설정하세요.

windows.desktop.shared.about.journalunknown = 저널 버전을 알 수 없음

windows.desktop.shared.about.opensourcelocalfirst = 오픈 소스, 로컬 우선.

windows.desktop.shared.about.pendingsettingstab = 저널

windows.desktop.shared.about.setupwelcomebody1 = solstone 앱은 앱에 공유한 것을 받고, 그 모두가 내 저널에 들어갑니다.

windows.desktop.shared.about.textcontent = 복사

windows.desktop.shared.about.textcontent2 = 복사하지 못했습니다. 텍스트를 선택한 다음 복사하세요.

windows.desktop.shared.app.aboutsolstone = solstone 정보

windows.desktop.shared.app.emptytext = 아직 없음

windows.desktop.shared.app.frontendorigin = 설정

windows.desktop.shared.app.justnow = 방금

windows.desktop.shared.app.microphonemodeoff = 꺼짐

windows.desktop.shared.app.notpaired = 페어링되지 않음

windows.desktop.shared.app.offlinetitle = 내 저널에 연결할 수 없습니다

windows.desktop.shared.app.settingsdiagnosticson = 켜짐

windows.desktop.shared.app.sourcestitle = 소스

windows.desktop.shared.copy.audiosourcesystem = 시스템 오디오

windows.desktop.shared.copy.checkagain = 다시 확인

windows.desktop.shared.copy.choosedevice = 기기 선택

windows.desktop.shared.copy.decidingtitle = 선택 저장 중

windows.desktop.shared.copy.decisionrefusedbody = 내 저널이 이 선택을 적용하지 못했습니다. 현재 연결은 여전히 작동합니다.

windows.desktop.shared.copy.decisionrefusedtitle = 선택 확인 필요

windows.desktop.shared.copy.decisionunknownbody = 내 저널에서 아직 결과를 확인해 주지 않았습니다.

windows.desktop.shared.copy.decisionunknowntitle = 선택 확인 중

windows.desktop.shared.copy.deferchoice = 지금 안 함

windows.desktop.shared.copy.journalmarkconfirmbutton = 예, 내 저널입니다

windows.desktop.shared.copy.journalmarkconfirmquestion = 내 저널의 표식과 일치합니까?

windows.desktop.shared.copy.journalmarkmismatchbutton = 일치하지 않습니다

windows.desktop.shared.copy.journalmarkunverifiedcancelbutton = 페어링 취소

windows.desktop.shared.copy.journalmarkunverifiedcontinuebutton = 그래도 계속

windows.desktop.shared.copy.journalmarkunverifiedtitle = 확인하지 못했습니다

windows.desktop.shared.copy.keepboth = 둘 다 유지

windows.desktop.shared.copy.listunavailablebody = 내 저널의 기기를 불러오지 못했습니다. 내 저널에 연결할 수 있을 때 다시 시도하세요.

windows.desktop.shared.copy.listunavailabletitle = 기기 목록을 사용할 수 없음

windows.desktop.shared.copy.offlinebody = 전송 대기 중인 항목은 이 PC에 남아 있습니다. 내 저널에 연결할 수 있을 때 다시 시도하세요.

windows.desktop.shared.copy.pickerempty = 페어링된 다른 기기 없음

windows.desktop.shared.copy.replaceconfirmbody = 이 PC가 내 저널에 있는 선택한 기기의 이름과 기록을 이어받습니다. 선택한 기기는 내 저널에 접근할 수 없게 됩니다.

windows.desktop.shared.copy.replaceconfirmtitle = "{ $selecteddevicelabel }" 기기를 교체하시겠습니까?

windows.desktop.shared.copy.replaceconfirmtitlefallback = 선택한 기기를 교체하시겠습니까?

windows.desktop.shared.copy.replacedevice = 기기 교체

windows.desktop.shared.copy.replaceofferbody = 둘 다 유지하거나, 이 기기로 교체할 기기를 선택할 수 있습니다.

windows.desktop.shared.copy.replaceoffertitle = 이 기기로 내 기기 중 하나를 교체하는 것입니까?

windows.desktop.shared.copy.settingsjournalopen = 저널 열기

windows.desktop.shared.copy.settingslogexportsave = 사본 저장…

windows.desktop.shared.copy.settingslogexporttitle = 최근 로그

windows.desktop.shared.copy.settingstabattentiona11y = 확인 필요

windows.desktop.shared.copy.settingstabupdatesdonea11y = solstone이 최신 버전입니다

windows.desktop.shared.copy.setupapplabel = solstone 앱

windows.desktop.shared.copy.setupback = 뒤로

windows.desktop.shared.copy.setupconnectedtoyourjournal = 내 저널에 연결됨

windows.desktop.shared.copy.setupcontinue = 계속

windows.desktop.shared.copy.setupjournalcardheading = 내 저널

windows.desktop.shared.copy.setupmicrophoneheadline = 내 대화 공유

windows.desktop.shared.copy.setupopenyourjournal = 내 저널 열기

windows.desktop.shared.copy.setupscreenframecaption = 조금 전의 내 화면

windows.desktop.shared.copy.setupwelcomebody2 = 내 저널은 언제나 비공개이며, 오직 나만의 것입니다.

windows.desktop.shared.copy.setupwindowtitle = solstone 초기 설정

windows.desktop.shared.copy.sourcesbrowserconnectednow = 켜짐

windows.desktop.shared.copy.sourcesbrowserdiscard = 내 저널에 들어가지 않을 페이지 버리기

windows.desktop.shared.copy.sourcesbrowserdiscardcommit = 페이지 버리기

windows.desktop.shared.copy.sourcesbrowserdiscardconfirm = 내 저널이 연결되어 있어도 내 저널에 들어가지 않을 브라우저 페이지가 이 PC에서 삭제됩니다.

windows.desktop.shared.copy.sourcesbrowserheld = 지금은 새 브라우저 페이지를 받지 않습니다.

windows.desktop.shared.copy.sourcesbrowserpages = 브라우저 페이지

windows.desktop.shared.copy.storageunavailablebody = 이 PC가 저장된 연결을 읽지 못했습니다. 전송 대기 중인 항목은 삭제되지 않았습니다.

windows.desktop.shared.copy.storageunavailabletitle = 저장된 연결을 사용할 수 없음

windows.desktop.shared.copy.targetmissingbody = 그 기기는 더 이상 내 저널의 목록에 없습니다. 다른 기기를 선택하거나 둘 다 유지하세요.

windows.desktop.shared.copy.targetmissingtitle = 기기를 더 이상 사용할 수 없음

windows.desktop.shared.copy.technicaldetails = 기술 세부 정보

windows.desktop.shared.copy.text = { $value } · { $value2 }

windows.desktop.shared.copy.tryagain = 다시 시도

windows.desktop.shared.settings.add = 추가

windows.desktop.shared.settings.excludedapps = 제외한 앱

windows.desktop.shared.settings.gethelp = 도움 받기

windows.desktop.shared.settings.help = 도움말

windows.desktop.shared.settings.reportaproblem = 문제 신고

windows.desktop.shared.settings.textcontent = 다시 시도

windows.desktop.shared.settings.updates = 업데이트

windows.desktop.shared.settings.windowtitles = 창 제목

windows.desktop.shared.setup.cancel = 취소

windows.desktop.shared.setup.pair = 페어링

windows.desktop.shared.setup.startatlogin = 로그인 시 시작

windows.desktop.shared.setup.wizardpausefailure = 일시 중지

windows.desktop.shared.setup.wizardpausefailure2 = 재개

windows.desktop.shared.updates.automaticupdates = 자동 업데이트

windows.desktop.shared.updates.checkforupdatesautomatically = 자동으로 업데이트 확인

windows.desktop.shared.updates.checknow = 지금 확인

windows.desktop.shared.updates.dismiss = 닫기

windows.desktop.shared.updates.download = 다운로드

windows.desktop.shared.updates.downloadupdatesinthebackground = 백그라운드에서 업데이트 다운로드

windows.desktop.shared.updates.everyday = 매일

windows.desktop.shared.updates.everymonth = 매월

windows.desktop.shared.updates.everyweek = 매주

windows.desktop.shared.updates.howoften = 확인 주기

windows.desktop.shared.updates.nevercheckedforupdates = 업데이트를 확인한 적 없음

windows.desktop.shared.updates.textcontent = 온라인에서 전체 업데이트 내용 보기

windows.desktop.shared.updates.whatsnew = 새로운 기능

windows.exclusions.activity = { $count ->
       *[other] 이 세션에서 화면 이미지 { $display }장을 내 저널에서 제외함
    }

windows.exclusions.redactedcount = { $count ->
       *[other] 추가로 { $display }장은 제외한 창을 검게 가린 채 내 저널에 도착함
    }

windows.export.savingfromjournal = 내 저널의 사본을 저장하고 있습니다.

windows.folders.addfolder = 폴더 추가

windows.folders.addfolderplus = + 폴더 추가

windows.folders.allfolders = 모든 폴더

windows.folders.alreadyadded = { $folder } 폴더는 이미 추가되어 있습니다.

windows.folders.back = 폴더

windows.folders.backfillstatus = 이전 날짜는 최근 날짜보다 나중에 처리됩니다. 내 저널의 상태 화면에서 진행 상황을 확인하세요.

windows.folders.bringinmany = 항목 { $count }개 가져오기

windows.folders.bringinolder = 이전 파일 가져오기

windows.folders.bringinone = 항목 1개 가져오기

windows.folders.cantreadmany = 파일 { $count }개를 읽지 못했습니다.

windows.folders.cantreadone = 파일 1개를 읽지 못했습니다.

windows.folders.checkingfolder = 이 폴더 확인 중…

windows.folders.chooseatleastone = 가져올 종류를 하나 이상 선택하세요.

windows.folders.cloud.confirmaction = 온라인 전용 파일 다운로드

windows.folders.cloud.confirmbody = 이 옵션을 켜면 내용이 들어올 수 있는 파일을 다운로드하여 내 저널에 들어갈 수 있게 합니다. 내 저널에 파일이 들어온 뒤, 다운로드한 사본이 변경되지 않았으면 solstone 앱이 그 사본을 지워 공간을 확보하도록 windows에 요청합니다. 이미 있던 파일이나 이 PC에 보관하기로 선택한 파일은 그대로 남습니다. 다운로드는 데이터 통신 연결을 사용할 때와 배터리 절약 모드가 켜져 있는 동안 일시 중지됩니다.

windows.folders.cloud.confirmsize = 다운로드 크기: 약 { $size }.

windows.folders.cloud.confirmtitle = 온라인 전용 파일을 다운로드하시겠습니까?

windows.folders.cloud.downloadingmany = 온라인 전용 파일 { $count }개가 다운로드 대기 중입니다.

windows.folders.cloud.downloadingone = 온라인 전용 파일 1개가 다운로드 대기 중입니다.

windows.folders.cloud.heading = 온라인 전용 파일

windows.folders.cloud.offnote = 온라인 전용 파일은 이 PC에서 열거나 이 옵션을 켤 때까지 클라우드에 남아 있습니다. 유형이나 크기 때문에 세부 정보만 들어오는 파일은 다운로드하지 않아도 들어옵니다.

windows.folders.cloud.onnote = 내용이 들어올 수 있는 파일만 다운로드합니다. 내 저널에 파일이 들어온 뒤, 다운로드한 사본이 변경되지 않았으면 solstone 앱이 그 사본을 지워 공간을 확보하도록 windows에 요청합니다. 다운로드는 데이터 통신 연결을 사용할 때와 배터리 절약 모드가 켜져 있는 동안 일시 중지됩니다.

windows.folders.cloud.pausedbatterymany = 온라인 전용 파일 { $count }개가 대기 중입니다. 배터리 절약 모드가 켜져 있는 동안 다운로드가 일시 중지됩니다.

windows.folders.cloud.pausedbatteryone = 온라인 전용 파일 1개가 대기 중입니다. 배터리 절약 모드가 켜져 있는 동안 다운로드가 일시 중지됩니다.

windows.folders.cloud.pausedmeteredmany = 온라인 전용 파일 { $count }개가 대기 중입니다. 데이터 통신 연결에서는 다운로드가 일시 중지됩니다.

windows.folders.cloud.pausedmeteredone = 온라인 전용 파일 1개가 대기 중입니다. 데이터 통신 연결에서는 다운로드가 일시 중지됩니다.

windows.folders.cloud.pausedofflinemany = 이 PC가 온라인 상태가 되고 내 저널에 연결될 때까지 온라인 전용 파일 { $count }개가 대기합니다.

windows.folders.cloud.pausedofflineone = 이 PC가 온라인 상태가 되고 내 저널에 연결될 때까지 온라인 전용 파일 1개가 대기합니다.

windows.folders.cloud.previewoffmany = 온라인 전용 파일 { $count }개({ $size })가 더 있으며, 이 PC에서 열거나 다운로드를 허용하지 않으면 들어오지 않습니다.

windows.folders.cloud.previewoffone = 온라인 전용 파일 1개({ $size })가 더 있으며, 이 PC에서 열거나 다운로드를 허용하지 않으면 들어오지 않습니다.

windows.folders.cloud.previewonmany = 이 중 { $count }개는 먼저 이 PC에 다운로드됩니다({ $size }).

windows.folders.cloud.previewonone = 이 중 1개는 먼저 이 PC에 다운로드됩니다({ $size }).

windows.folders.cloud.toggle = 온라인 전용 파일 다운로드

windows.folders.cloud.waitingoffmany = 파일 { $count }개는 온라인 전용이어서 아직 들어올 수 없습니다.

windows.folders.cloud.waitingoffone = 파일 1개는 온라인 전용이어서 아직 들어올 수 없습니다.

windows.folders.estdaysmany = { $count }일

windows.folders.estdaysone = 1일

windows.folders.estgloss = 5분 안에 변경된 파일들은 한 구간에 함께 들어갑니다. 세부 정보만 들어오는 파일에는 생각이 쓰이지 않습니다.

windows.folders.estheading = 내 저널의 예상 작업량

windows.folders.estoffline = 내 저널이 오프라인인 동안에는 저널의 예상치를 볼 수 없습니다. 그래도 확인할 수 있으며, 파일은 이 PC에서 대기합니다.

windows.folders.estsegmentsmany = 구간 약 { $count }개

windows.folders.estsegmentsone = 구간 약 1개

windows.folders.estthoughtsmany = 생각 약 { $count }개

windows.folders.estthoughtsone = 생각 약 1개

windows.folders.estunpaired = 예상치를 보려면 저널을 연결하세요. 연결하지 않아도 확인할 수 있으며, 파일은 이 PC에서 대기합니다.

windows.folders.estvalues = { $segments } · { $days } · { $thoughts }

windows.folders.facetheading = 패싯(선택 사항)

windows.folders.facethelpactive = 이 폴더의 새 구간은 { $facet } 패싯에 들어갑니다.

windows.folders.facethelpnone = 패싯을 선택하면 앞으로 이 폴더에서 오는 구간에 추가됩니다.

windows.folders.facethelpsetup = 이 폴더에서 가져온 구간은 { $facet } 패싯에 들어갑니다.

windows.folders.facetjournalupdate = 패싯을 선택하려면 내 저널을 업데이트하세요.

windows.folders.facetnone = 없음

windows.folders.facetoffline = 내 저널에서 패싯을 불러오지 못했습니다.

windows.folders.facetunpaired = 패싯을 선택하려면 저널을 연결하세요.

windows.folders.fallbackmany = 파일 { $count }개의 내용을 추가하지 못해 세부 정보만 들어왔습니다.

windows.folders.fallbackone = 파일 1개의 내용을 추가하지 못해 세부 정보만 들어왔습니다.

windows.folders.finishsetup = { $folder } 폴더 설정을 마치세요.

windows.folders.folderlabel = 폴더

windows.folders.frombefore = 오늘 이전 항목

windows.folders.intro = 이 소스가 켜져 있는 동안 solstone 앱은 선택한 폴더의 변경 사항을 받아 5분 단위 구간으로 내 저널에 추가합니다.

windows.folders.journalupdate = 저널 업데이트를 기다리고 있습니다. 변경 사항은 이 PC에서 대기합니다.

windows.folders.kind.documents = 문서

windows.folders.kind.documents.desc = PDF나 비교적 긴 텍스트 문서 같은 파일입니다. 문서 내용이 한 시간 동안 바뀌지 않으면 수정본이 들어옵니다.

windows.folders.kind.notes = 메모

windows.folders.kind.notes.desc = Markdown 및 텍스트 메모. 편집하는 대로 변경 사항이 들어옵니다.

windows.folders.kind.other = 기타 파일(이름과 세부 정보만)

windows.folders.kind.other.desc = 설치 프로그램, 오디오, 동영상 및 기타 파일. 이름, 크기, 파일 세부 정보만 들어오고 파일 내용은 절대 들어오지 않습니다.

windows.folders.kind.photos = 사진

windows.folders.kind.photos.desc = 사진 및 기타 이미지.

windows.folders.kind.screenshots = 스크린샷

windows.folders.kind.screenshots.desc = 이 폴더에 저장된 스크린샷.

windows.folders.kind.transcripts = 전사문

windows.folders.kind.transcripts.desc = 자막과 저장된 전사문.

windows.folders.kindsgoingforward = 종류를 변경하면 앞으로 들어오는 항목부터 적용됩니다. 이미 내 저널에 있는 것은 그대로 남습니다.

windows.folders.many = 폴더 { $count }개

windows.folders.missing = { $folder } 폴더가 더 이상 이 PC에 없습니다.

windows.folders.needattentionmany = 폴더 { $count }개 확인 필요

windows.folders.norepeat = 이미 내 저널에 있는 항목은 다시 가져오지 않습니다.

windows.folders.nothinguntilconfirm = 직접 확인할 때까지 이 폴더에서는 아무것도 들어오지 않습니다.

windows.folders.off = 이 폴더는 꺼져 있습니다. 이미 내 저널에 있는 것은 그대로 남습니다.

windows.folders.oncount = { $count ->
       *[other] { $count }개 켜짐
    }

windows.folders.oneintro = 이 소스가 켜져 있는 동안 solstone 앱은 { $folder } 폴더의 변경 사항을 받아 5분 단위 구간으로 내 저널에 추가합니다.

windows.folders.openfolder = { $folder } 폴더 열기

windows.folders.otheroff = 선택한 종류만 들어옵니다. 그중 내 저널이 읽을 수 없는 파일이 있어도 파일의 세부 정보는 내 저널이 받습니다.

windows.folders.otheron = 기타 파일을 켜면, 꺼 둔 종류의 파일과 64 MB를 초과하는 파일은 이름과 세부 정보만 들어옵니다.

windows.folders.overlapbody = 두 곳에 모두 있는 파일은 내 저널에 두 번 들어올 수 있습니다. 다른 폴더를 선택하거나, 그래도 이 폴더를 사용할 수 있습니다.

windows.folders.overlapchoose = 다른 폴더 선택

windows.folders.overlapfact.folder = { $name } 폴더와 겹칩니다.

windows.folders.overlapfact.obsidian = Obsidian 보관함({ $name })과 겹칩니다.

windows.folders.overlapfact.screenshots = 스크린샷 폴더({ $name })와 겹칩니다.

windows.folders.overlapheading.folder = 이 폴더는 { $name } 폴더와 겹칩니다.

windows.folders.overlapheading.obsidian = 이 폴더는 Obsidian 보관함({ $name })과 겹칩니다.

windows.folders.overlapheading.screenshots = 이 폴더는 스크린샷 폴더({ $name })와 겹칩니다.

windows.folders.overlapoverride = 그래도 이 폴더 사용

windows.folders.pageprogresscount = { $count ->
       *[other] 항목 { $total }개 중 { $done }개가 내 저널에 있음
    }

windows.folders.pausedcomputer = 변경 사항은 이 PC에서 대기합니다.

windows.folders.pausedcount = { $count ->
       *[other] { $count }개 일시 중지됨
    }

windows.folders.pausedfolder = 이 폴더의 동기화를 일시 중지했습니다. 변경 사항은 재개할 때까지 이 PC에서 대기합니다.

windows.folders.pauselabel = 동기화 일시 중지

windows.folders.photos.chooseinjournal = 가져올 내용 선택

windows.folders.photos.chooseolderinjournal = 내 저널에서 이전 사진 선택

windows.folders.photos.exportgeneric = 사진 내보내기 파일로 보입니다. 자세한 내용은 내 저널을 열어 확인하세요.

windows.folders.photos.exporttakeout = Google 테이크아웃 내보내기 파일로 보입니다. 자세한 내용은 내 저널을 열어 확인하세요.

windows.folders.photos.futureonlynote = 앞으로 추가되는 새 사진에 적용됩니다. 이전 사진은 스캔하여 내 저널에서 선택하지 않는 한 그대로 있습니다.

windows.folders.photos.heading = 이 폴더의 사진

windows.folders.photos.interpretation = 이 폴더의 종류

windows.folders.photos.interpretationnote = 개인 사진 모음에서는 내 저널이 이 폴더의 날짜가 있는 사진 중에서 선택합니다. 혼합 폴더에서는 날짜가 있고 긍정적인 평점, 캡션 또는 키워드가 있는 사진이거나 내 저널에서 직접 포함한 사진이 아니면 제외됩니다.

windows.folders.photos.keeporiginals = 원본 사진 파일 보관

windows.folders.photos.keeporiginalsnote = 기본적으로 선택된 사진의 작은 사본이 들어옵니다. 이 옵션을 켜면 앞으로 새로 선택되는 사진의 원본 파일(지원되는 형식, 최대 64 MB)을 보관합니다. 이미 내 저널에 있는 사진은 그대로 있습니다.

windows.folders.photos.mixed = 혼합 폴더

windows.folders.photos.openjournal = 내 저널에서 열기

windows.folders.photos.personal = 개인 사진 모음

windows.folders.photos.scanolder = 이전 사진 스캔

windows.folders.photos.setupintro = solstone 앱이 먼저 사진 세부 정보를 스캔하여 내 저널이 이곳에 몇 장이 있는지 셀 수 있게 합니다. 조건에 맞는 새 사진은 앞으로 들어오고, 이전 사진은 내 저널에서 얼마나 이전까지 가져올지 선택할 때까지 그대로 있습니다.

windows.folders.photos.spanactivityonly = 이 범위는 이 폴더의 나머지 모든 항목에 적용됩니다. 이전 사진은 그대로 있습니다.

windows.folders.photos.status = { $count ->
       *[other] 선택된 사진 { $selected }장 중 { $inJournal }장이 내 저널에 있음
    }

windows.folders.photos.statuschoose = 스캔이 완료되었습니다. 내 저널을 열어 개수를 보고 들어올 항목을 선택하세요.

windows.folders.photos.statusinjournal = { $count ->
       *[other] 내 저널에 있는 사진 { $display }장
    }

windows.folders.photos.statusnewonlyolder = 새 사진을 기다리고 있습니다. 내 저널을 열어 개수를 보고 이전 사진을 선택하세요.

windows.folders.photos.statusnone = 아직 선택된 사진이 없습니다.

windows.folders.photos.statusolderscanned = 이전 사진을 스캔했습니다. 내 저널을 열어 개수를 보고 얼마나 이전까지 가져올지 선택하세요.

windows.folders.photos.statusoriginals = { $count ->
       *[other] 원본 파일 { $display }개 선택됨
    }

windows.folders.photos.statuspaused = 사진 선택이 일시 중지되었습니다. 들어오는 사진이 없습니다.

windows.folders.photos.statusscanning = 사진 세부 정보 스캔 중… 스캔하는 동안에는 사진이 들어오지 않습니다.

windows.folders.photos.statusscanpaused = 사진 스캔이 일시 중지되었습니다. 세부 정보 스캔을 마치려면 재개하세요.

windows.folders.photos.statusundated = { $count ->
       *[other] 촬영 날짜가 없는 사진 { $display }장. 내 저널에서 검토하세요.
    }

windows.folders.photos.statuswaitingnew = 새 사진을 기다리고 있습니다.

windows.folders.photos.unavailablecount = { $count ->
       *[other] 사진 { $display }장을 사용할 수 없음
    }

windows.folders.photos.useselection = 내 저널과 함께 사진 선택

windows.folders.photos.useselectionoff = 기존 사진은 그대로 있습니다. 이 옵션을 켜면 앞으로 추가되는 새 사진에만 적용됩니다.

windows.folders.photos.useselectionon = solstone 앱이 전체 파일을 읽기 전에 사진 세부 정보를 읽어, 내 저널이 가져올 사진을 선택할 수 있게 합니다.

windows.folders.photos.waitingdevice = { $count ->
       *[other] 이 PC에서 사진 { $display }장 대기 중
    }

windows.folders.pickertitle = 폴더 선택

windows.folders.preview = 미리보기

windows.folders.previewboth = { $content } · { $meta }

windows.folders.previewcontentone = 내용 포함 파일 1개({ $size })

windows.folders.previewcontentonly = 내용 포함 파일 { $content }개({ $size })

windows.folders.previewcount = 항목 { $count }개

windows.folders.previewcountone = 항목 1개

windows.folders.previewfailed = 이 폴더를 읽지 못해 안에 있는 항목 수를 세지 못했습니다.

windows.folders.previewfrom = { $date }부터

windows.folders.previewmetaone = 기타 파일 1개(세부 정보만)

windows.folders.previewmetaonly = 기타 파일 { $meta }개(세부 정보만)

windows.folders.previewspan = 항목 { $count }개 · { $start }부터 { $end }까지

windows.folders.previewspanone = 항목 1개 · { $start }부터 { $end }까지

windows.folders.previewzero = 선택한 기존 항목 0개

windows.folders.refused = solstone 앱이 이 폴더를 열 수 없습니다. 다른 폴더를 선택하세요.

windows.folders.remove = 폴더 제거

windows.folders.removebody = 이 폴더에서 더 이상 아무것도 내 저널에 들어가지 않습니다. 이미 내 저널에 있는 것은 그대로 남으며, { $folder } 폴더에서 바뀌는 것은 없습니다.

windows.folders.removeheading = solstone 앱에서 { $folder } 폴더를 제거하시겠습니까?

windows.folders.resumelabel = 동기화 재개

windows.folders.scopenote = 하위 폴더를 포함합니다. 완료되지 않은 다운로드는 완료될 때까지 대기하고, 숨겨진 파일은 건너뜁니다.

windows.folders.spanall = 전체

windows.folders.spannothing = 오늘 이전 항목 가져오지 않음

windows.folders.spansixmonths = 지난 6개월

windows.folders.spanthirty = 지난 30일

windows.folders.spanyear = 지난 1년

windows.folders.startfromtoday = 오늘부터 시작

windows.folders.stays = 폴더에서 파일을 삭제하거나, 폴더를 일시 중지하거나 꺼도 이미 내 저널에 있는 것은 그대로 남습니다.

windows.folders.tileprogresscount = { $count ->
       *[other] { $folder } · { $total }개 중 { $done }개가 내 저널에 있음
    }

windows.folders.tiletitle = 폴더

windows.folders.two = { $first }, { $second }

windows.folders.unpaired = 변경 사항은 저널을 연결할 때까지 이 PC에서 대기합니다.

windows.folders.unreadable = { $folder } 폴더를 읽을 수 없습니다.

windows.folders.waitingcount = { $count ->
       *[other] { $display }개 동기화 대기 중
    }

windows.folders.whatcomesin = 들어오는 항목

windows.glow.close.a11y = glow 닫기

windows.glow.editor.placeholder.a11y = 입력한 생각

windows.glow.guide.desktop.body = 음성 모드에서는 마이크가 켜져 있으며, 공유하는 내용은 곧바로 내 저널에 들어갑니다. glow는 내 저널에 내 목소리를 알려 주기도 합니다.

windows.glow.guide.desktop.cta = 확인

windows.glow.guide.desktop.title = glow 작동 방식

windows.glow.guide.footer.desktop = 입력하면 마이크가 음소거됩니다. 다른 창으로 전환하거나, 창을 최소화하거나, 화면을 잠가도 glow가 끝납니다.

windows.glow.guide.footer.shortcuts.desktop = glow 설정에서 단축키를 지정하면 어디서나 glow를 열 수도 있습니다.

windows.glow.guide.motion.pause.a11y = 애니메이션 일시 중지

windows.glow.guide.motion.play.a11y = 애니메이션 재생

windows.glow.guide.tile.finish.caption.winlinux = Esc, Ctrl+W 또는 오른쪽 위에 마우스를 올리면 나오는 ×

windows.glow.guide.tile.finish.title = 마치기

windows.glow.guide.tile.open.caption.windows = 앱에서 Ctrl+G · 알림 영역

windows.glow.guide.tile.open.title = glow 열기

windows.glow.guide.tile.type.caption.desktop = 가운데 클릭 또는 입력 시작

windows.glow.guide.tile.type.title = 대신 입력하기

windows.glow.guide.tile.voice.caption.winlinux = 가장자리 클릭 또는 Ctrl+Shift+M

windows.glow.guide.tile.voice.title = 음성으로 돌아가기

windows.glow.menu.item = glow 열기

windows.glow.mode.type.a11y = 입력으로 전환

windows.glow.mode.voice.a11y = 음성으로 전환

windows.glow.name = glow

windows.glow.settings.guide.button = glow 작동 방식 보기

windows.glow.settings.inputs.heading = 입력 장치

windows.glow.settings.mic.default = 시스템 기본값

windows.glow.settings.mic.denied = 마이크 접근 꺼짐

windows.glow.settings.mic.label = 마이크

windows.glow.settings.mic.listfailed = 마이크 목록을 불러오지 못했습니다

windows.glow.settings.mic.none = 마이크를 찾을 수 없습니다

windows.glow.settings.mic.selectedmissing = { $name } 연결되지 않음

windows.glow.settings.openossettings = 설정 열기

windows.glow.settings.savefailed = glow 설정을 저장하지 못했습니다. 잠시 후 다시 시도하세요.

windows.glow.settings.scene.garden = 정원

windows.glow.settings.scene.heading = 배경

windows.glow.settings.scene.stars = 별

windows.glow.settings.sensitivity.heading = 음성 감도

windows.glow.settings.sensitivity.help = 작은 목소리에 배경이 얼마나 강하게 반응하는지 정합니다.

windows.glow.settings.sensitivity.reset = 3x로 초기화

windows.glow.settings.shortcut.heading = 단축키

windows.glow.settings.shortcut.help = 이 컴퓨터 어디서나 glow를 엽니다.

windows.glow.settings.title = glow

windows.glow.state.micdenied.desktop = 마이크 꺼짐 · 입력만 가능

windows.glow.state.miclost = 마이크 연결 끊김 · 입력으로 전환됨

windows.glow.state.micmissing = 마이크를 찾을 수 없음 · 입력만 가능

windows.glow.state.micselectedmissing = 선택한 마이크가 연결되지 않음 · 입력만 가능

windows.glow.state.micunavailable = 마이크를 사용할 수 없음 · 입력만 가능

windows.glow.state.notready = 이 기기에서는 glow가 아직 준비되지 않았습니다. 내 저널에서 필요한 것을 받아 설정을 마쳐야 합니다.

windows.glow.state.notready.retry = 다시 시도

windows.glow.state.openfailed = 지금은 glow를 열지 못했습니다. 잠시 후 다시 시도하세요.

windows.glow.state.savefailed.generic = 이 기기에 glow를 저장하지 못했습니다. 잠시 후 다시 시도하세요.

windows.glow.state.savefailed.storagefull = 저장 공간이 가득 차서 glow를 저장하지 못했습니다. 이 기기의 공간을 확보한 다음 다시 시도하세요.

windows.glow.state.sendconflict = glow 하나를 내 저널에 추가하지 못해 이 기기에 남아 있습니다.

windows.home.addmoresub = 이 PC, 저널, 가져오기

windows.home.allpausedcount = { $count ->
       *[other] 일시 중지됨({ $display })
    }

windows.home.allrunningcount = { $count ->
       *[other] 백그라운드에서 실행 중({ $display })
    }

windows.home.discoverynotnow = 지금 안 함

windows.home.discoveryobsidianheading = 이 PC에서 찾음: Obsidian

windows.home.discoveryobsidianmany = { $count ->
       *[other] 이 PC에서 Obsidian 보관함 { $display }개를 찾았습니다.
    }

windows.home.discoveryobsidianone = Obsidian을 켜면 { $vault } 보관함의 메모를 내 저널로 가져옵니다.

windows.home.discoveryturnon = 켜기

windows.home.pausedcount = { $count ->
       *[other] { $display }개 일시 중지됨
    }

windows.home.runningcount = { $count ->
       *[other] { $display }개 백그라운드에서 실행 중
    }

windows.home.runningpausedpair = { $running }, { $paused }

windows.home.tile.a11y.hint = 이 타일을 엽니다

windows.home.tile.a11y.kind = 타일

windows.home.tile.a11y.moved = { $count }개 중 { $position }번째로 옮김

windows.home.tile.menu.earlier = 앞으로 옮기기

windows.home.tile.menu.later = 뒤로 옮기기

windows.home.tile.menu.unpin = 홈에서 제거

windows.home.tile.offline = 연결되면 열림

windows.home.tile.origin.agent = 만든 에이전트: { $agent }

windows.home.tile.origin.file = 파일에서 추가됨

windows.home.tile.origin.record = 게시자: @{ $handle }

windows.home.tile.origin.record.nohandle = 공개 타일

windows.import.allhistory = 내 저널의 전체 가져오기 기록

windows.import.cancelaction = 취소

windows.import.cancelactiona11y = { $name } 취소

windows.import.discovery.a11ydismiss = { $name } 무시

windows.import.discovery.a11yimport = { $name } 가져오기

windows.import.discovery.a11yimportblogger = { $name }에서 Blogger 가져오기

windows.import.discovery.a11yimportkeep = { $name }에서 Google Keep 가져오기

windows.import.discovery.a11yimportkeepblogger = { $name }에서 Google Keep과 Blogger 가져오기

windows.import.discovery.a11yrecover = { $name } 다시 표시

windows.import.discovery.a11yreveal = 파일 탐색기에서 { $name } 보기

windows.import.discovery.actioncancel = 취소

windows.import.discovery.actioncheckagain = 다시 확인

windows.import.discovery.actioncheckanother = 다른 폴더 확인…

windows.import.discovery.actioncheckdefault = { $folder } 폴더 확인

windows.import.discovery.actionchecknow = 지금 확인

windows.import.discovery.actionchooseanother = 다른 폴더 선택…

windows.import.discovery.actionchoosefolder = 폴더 선택…

windows.import.discovery.actionchooselocal = 로컬 폴더 선택…

windows.import.discovery.actionclose = 결과 닫기

windows.import.discovery.actiondismiss = 무시

windows.import.discovery.actionimport = 가져오기…

windows.import.discovery.actionimportblogger = Blogger 가져오기…

windows.import.discovery.actionimportkeep = Google Keep 가져오기…

windows.import.discovery.actionimportkeepblogger = Google Keep과 Blogger 가져오기…

windows.import.discovery.actionreveal = 파일 탐색기에서 보기

windows.import.discovery.actionshowagain = 다시 표시

windows.import.discovery.actionswitchrepeat = 반복 확인을 { $folder } 폴더로 전환

windows.import.discovery.actiontryagain = 다시 시도

windows.import.discovery.actionturnoff = 끄기

windows.import.discovery.alldismissed = 이번 확인에서 나온 제안을 모두 무시했습니다.

windows.import.discovery.cancelled = 확인이 취소되었습니다.

windows.import.discovery.checkedheader = { $folder } 폴더 확인함 · { $when }

windows.import.discovery.checkingdetail = 파일 이름과 로컬 ZIP 파일의 파일 목록을 읽고 있습니다.

windows.import.discovery.checkingfolder = { $folder } 폴더 확인 중…

windows.import.discovery.confirmbtnentire = 전체 파일 가져오기

windows.import.discovery.confirmbtnfile = 파일 가져오기

windows.import.discovery.confirmbtnleave = 여기에 두기

windows.import.discovery.confirmbtnsendentire = 전체 파일 보내기

windows.import.discovery.confirmdestination = 보낼 곳

windows.import.discovery.confirmhealthsized = 가져오기 처리를 위해 { $size } 파일 전체가 내 저널로 전송됩니다. 항목을 추가하기 전에 미리 보고 확인할 수 있도록 내 저널이 파일을 한 시간 동안 보관하며, 실행이 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmhealthunsized = 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 항목을 추가하기 전에 미리 보고 확인할 수 있도록 내 저널이 파일을 한 시간 동안 보관하며, 실행이 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmmixedbloggersized = 이 가져오기는 Blogger만 가져오지만, 가져오기 처리를 위해 { $size } 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmmixedbloggerunsized = 이 가져오기는 Blogger만 가져오지만, 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmmixedgeminisized = 이 가져오기는 Gemini 활동만 가져오지만, 가져오기 처리를 위해 { $size } 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다. 단, 내 저널에서 Gemini의 원본 보관이 켜져 있으면 삭제하지 않습니다.

windows.import.discovery.confirmmixedgeminiunsized = 이 가져오기는 Gemini 활동만 가져오지만, 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다. 단, 내 저널에서 Gemini의 원본 보관이 켜져 있으면 삭제하지 않습니다.

windows.import.discovery.confirmmixedkeepbloggersized = 이 가져오기는 Google Keep과 Blogger만 가져오지만, 가져오기 처리를 위해 { $size } 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmmixedkeepbloggerunsized = 이 가져오기는 Google Keep과 Blogger만 가져오지만, 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmmixedkeepsized = 이 가져오기는 Google Keep만 가져오지만, 가져오기 처리를 위해 { $size } 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmmixedkeepunsized = 이 가져오기는 Google Keep만 가져오지만, 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmregularautoremovesized = 가져오기 처리를 위해 이 { $size } 파일이 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmregularautoremoveunsized = 가져오기 처리를 위해 이 파일이 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmregularkeepablesized = 가져오기 처리를 위해 이 { $size } 파일이 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다. 단, 내 저널에서 이 형식의 원본 보관이 켜져 있으면 삭제하지 않습니다.

windows.import.discovery.confirmregularkeepableunsized = 가져오기 처리를 위해 이 파일이 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다. 단, 내 저널에서 이 형식의 원본 보관이 켜져 있으면 삭제하지 않습니다.

windows.import.discovery.confirmwithphotosbloggersized = 가져오기 처리를 위해 Google Photos를 포함한 { $size } 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Blogger만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmwithphotosbloggerunsized = 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Blogger만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmwithphotoskeepbloggersized = 가져오기 처리를 위해 Google Photos를 포함한 { $size } 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep과 Blogger만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmwithphotoskeepbloggerunsized = 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep과 Blogger만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmwithphotoskeepsized = 가져오기 처리를 위해 Google Photos를 포함한 { $size } 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.confirmwithphotoskeepunsized = 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

windows.import.discovery.defermark = 내보내기 파일이 있는지 확인하기 전에 내 저널의 표식을 확인하세요. 그래도 파일은 직접 선택할 수 있습니다.

windows.import.discovery.deferoffline = 지금은 내 저널에 연결할 수 없어, 내 저널이 어떤 내보내기 형식을 지원하는지 이 앱이 확인할 수 없습니다. 파일을 직접 선택하거나 연결된 다음 다시 시도하세요.

windows.import.discovery.deferunpaired = 여기에서 내보내기 파일을 찾으려면 저널을 연결하세요. 지원하는 형식은 내 저널이 이 앱에 알려 줍니다. 그래도 파일은 직접 선택할 수 있습니다.

windows.import.discovery.deferunsupported = 여기에서 지원되는 내보내기 파일을 찾으려면 내 저널을 업데이트하세요. 그래도 파일은 직접 선택할 수 있습니다.

windows.import.discovery.detailsb1 = 선택한 폴더 바로 안에 있는 파일과, 그 폴더에 있는 로컬 ZIP 파일 안의 파일 목록만 살펴봅니다.

windows.import.discovery.detailsb2 = 항목의 내용을 읽거나, 압축을 풀거나, 파일 이름, 경로 또는 일치 결과를 이 컴퓨터 밖으로 보내는 일은 절대 없습니다.

windows.import.discovery.detailsb3 = 클라우드에만 있는 자리 표시자, 진행 중인 다운로드, 숨겨진 파일, 링크, 암호화되었거나 읽을 수 없는 압축 파일은 건너뜁니다.

windows.import.discovery.detailsb4 = 동기화하는 폴더와는 별개입니다. 확인을 꺼도 그 폴더에는 영향이 없습니다.

windows.import.discovery.detailstoggle = 확인할 때 살펴보는 것

windows.import.discovery.dismissedtoggle = 무시됨({ $count })

windows.import.discovery.emptyclean = { $folder } 폴더에서 지원되는 내보내기 파일을 찾지 못했습니다.

windows.import.discovery.emptypartial = { $folder } 폴더에서 지원되는 내보내기 파일을 찾지 못했지만, 확인하지 못한 항목이 일부 있습니다.

windows.import.discovery.heading = 내보내기 파일 찾기

windows.import.discovery.issueaccess = solstone 앱이 이 항목을 열지 못했습니다. 폴더 권한을 확인하거나 다른 폴더를 선택하세요.

windows.import.discovery.issuechanged = 마지막으로 확인한 뒤 이 항목이 변경되었습니다. 업데이트된 세부 정보를 검토한 다음 다시 선택하세요.

windows.import.discovery.issuefailed = 이 항목의 가져오기를 준비하지 못했습니다. 다시 확인한 다음 한 번 더 시도하세요.

windows.import.discovery.issuegone = 그 항목은 더 이상 { $folder } 폴더에 없습니다. 목록을 새로 고치려면 다시 확인하세요.

windows.import.discovery.issueunavailable = 이 가져오기에 사용할 내 저널을 확인하지 못했습니다. 저널 연결을 확인한 다음 다시 시도하세요.

windows.import.discovery.kindblogger = Blogger 내보내기 파일로 보임

windows.import.discovery.kindchat = 채팅 내보내기 파일로 보임

windows.import.discovery.kindenex = Evernote 내보내기 파일로 보임

windows.import.discovery.kindgemini = Gemini 활동 내보내기 파일로 보임

windows.import.discovery.kindhealth = Apple Health 내보내기 파일로 보임

windows.import.discovery.kindjournal = Apple 일기 내보내기 파일로 보임

windows.import.discovery.kindkeep = Google Keep 내보내기 파일로 보임

windows.import.discovery.kindkeepblogger = Google Keep과 Blogger 내보내기 파일로 보임

windows.import.discovery.metasized = { $folder } · { $size } · { $date }

windows.import.discovery.metaunsized = { $folder } · { $date }

windows.import.discovery.mixedcaveatgemini = 혼합 ZIP · 이 항목을 선택하면 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 작업이 끝나면 내 저널이 업로드한 사본을 삭제하지만, Gemini의 원본 보관이 켜져 있으면 삭제하지 않습니다.

windows.import.discovery.mixedcaveatphotosdualblogger = 사진 스캔은 파일 전체를 복사하지 않고 제자리에서 이루어지며, 기억에 남는 사진만 들어옵니다. Blogger를 가져오려면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송되고, Blogger만 들어옵니다.

windows.import.discovery.mixedcaveatphotosdualkeep = 사진 스캔은 파일 전체를 복사하지 않고 제자리에서 이루어지며, 기억에 남는 사진만 들어옵니다. Google Keep을 가져오려면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송되고, Google Keep만 들어옵니다.

windows.import.discovery.mixedcaveatphotosdualkeepblogger = 사진 스캔은 파일 전체를 복사하지 않고 제자리에서 이루어지며, 기억에 남는 사진만 들어옵니다. Google Keep과 Blogger를 가져오려면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송되고, Google Keep과 Blogger만 들어옵니다.

windows.import.discovery.mixedcaveatphotosnotesblogger = 혼합 ZIP · 이 항목을 선택하면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Blogger만 가져오고 Google Photos는 가져오지 않으며, 작업이 끝나면 내 저널이 업로드한 사본을 삭제합니다.

windows.import.discovery.mixedcaveatphotosnoteskeep = 혼합 ZIP · 이 항목을 선택하면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep만 가져오고 Google Photos는 가져오지 않으며, 작업이 끝나면 내 저널이 업로드한 사본을 삭제합니다.

windows.import.discovery.mixedcaveatphotosnoteskeepblogger = 혼합 ZIP · 이 항목을 선택하면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep과 Blogger만 가져오고 Google Photos는 가져오지 않으며, 작업이 끝나면 내 저널이 업로드한 사본을 삭제합니다.

windows.import.discovery.mixedcaveattakeout = 혼합 ZIP · 이 항목을 선택하면 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 작업이 끝나면 내 저널이 업로드한 사본을 삭제합니다.

windows.import.discovery.onetimeaccess = solstone 앱이 { $folder } 폴더를 열지 못했습니다. 폴더 권한을 확인하거나 다른 폴더를 선택하세요.

windows.import.discovery.onetimecloudbody = 이 컴퓨터의 다른 폴더로 시도하거나, 내보내기 파일을 직접 선택하세요.

windows.import.discovery.onetimecloudheadline = solstone 앱이 { $folder } 폴더를 확인할 수 없습니다

windows.import.discovery.otherheader = 한 번만 확인 · { $folder }

windows.import.discovery.othersubnote = 반복 확인은 { $repeatfolder } 폴더에서 그대로 유지됩니다.

windows.import.discovery.overlaponetime = { $folder } 폴더는 폴더 소스에서도 동기화되고 있습니다. 여기에서 내보내기 파일을 확인하는 것은 별개이며, 폴더 소스의 동기화에는 영향이 없습니다.

windows.import.discovery.overlaprepeat = { $folder } 폴더는 폴더 소스에서도 동기화되고 있습니다. 여기에서 내보내기 파일을 확인하는 것은 별개이며, 이 확인을 꺼도 폴더 소스에서는 계속 동기화됩니다.

windows.import.discovery.oversizechip = 너무 큼

windows.import.discovery.oversizedetailsized = { $size } · 이 파일은 가져오기 한도({ $limit })를 초과합니다. 서비스에서 더 작은 내보내기 파일을 제공한다면 대신 그 파일을 요청하세요.

windows.import.discovery.oversizedetailunsized = 이 파일은 가져오기 한도({ $limit })를 초과합니다. 서비스에서 더 작은 내보내기 파일을 제공한다면 대신 그 파일을 요청하세요.

windows.import.discovery.pausedaccessbody = 이전 제안은 숨겨졌습니다. 확인을 재개하려면 접근 권한을 복원하거나 다른 폴더를 선택하세요.

windows.import.discovery.pausedaccessheadline = 확인 일시 중지됨 · solstone 앱이 { $folder } 폴더에 접근할 수 없습니다

windows.import.discovery.pausedcloudbody = 이 컴퓨터의 다른 폴더로 시도하거나, { $folder } 폴더에서 내보내기 파일을 직접 선택하세요.

windows.import.discovery.pausedcloudheadline = 확인 일시 중지됨 · solstone 앱이 { $folder } 폴더를 확인할 수 없습니다

windows.import.discovery.reasonblogger = ZIP 파일 목록이 Blogger 내보내기 파일과 일치합니다.

windows.import.discovery.reasonchat = ZIP 파일 목록에 conversations.json 파일이 있습니다. ChatGPT인지 Claude인지는 내 저널이 알아냅니다.

windows.import.discovery.reasonenex = .enex 파일입니다.

windows.import.discovery.reasongemini = ZIP 파일 목록이 Gemini 활동 내보내기 파일과 일치합니다.

windows.import.discovery.reasonhealth = ZIP 파일 목록이 Apple Health 내보내기 파일과 일치합니다.

windows.import.discovery.reasonjournalfolder = 폴더 구성이 Apple 일기 내보내기 파일과 일치합니다.

windows.import.discovery.reasonjournalzip = ZIP 파일 목록이 Apple 일기 내보내기 파일과 일치합니다.

windows.import.discovery.reasonkeep = ZIP 파일 목록이 Google Keep 내보내기 파일과 일치합니다.

windows.import.discovery.reasonkeepblogger = ZIP 파일 목록이 Google Keep 및 Blogger와 일치합니다.

windows.import.discovery.reasonmixedblogger = ZIP 파일 목록이 Blogger와 일치하며 다른 파일도 들어 있습니다.

windows.import.discovery.reasonmixedgemini = ZIP 파일 목록이 Gemini 활동과 일치하며 다른 파일도 들어 있습니다.

windows.import.discovery.reasonmixedkeep = ZIP 파일 목록이 Google Keep과 일치하며 다른 파일도 들어 있습니다.

windows.import.discovery.reasonmixedkeepblogger = ZIP 파일 목록이 Google Keep 및 Blogger와 일치하며 다른 파일도 들어 있습니다.

windows.import.discovery.reasonphotosblogger = ZIP 파일 목록이 Google Photos 및 Blogger와 일치합니다.

windows.import.discovery.reasonphotoskeep = ZIP 파일 목록이 Google Photos 및 Google Keep과 일치합니다.

windows.import.discovery.reasonphotoskeepblogger = ZIP 파일 목록이 Google Photos, Google Keep 및 Blogger와 일치합니다.

windows.import.discovery.repeatactiveidle = { $folder } 폴더 자동 확인 중

windows.import.discovery.repeatmeta = 마지막 확인: { $when }

windows.import.discovery.repeatmetapartial = 마지막 확인: { $when } · 일부 항목 건너뜀

windows.import.discovery.repeatoptinempty = 요청한 내보내기 파일이 아직 도착하지 않았다면, solstone 앱이 { $folder } 폴더를 다시 확인할 수 있습니다. 앱이 시작될 때, 이 컴퓨터가 깨어날 때, 가져오기를 열 때, 그리고 앱이 실행되는 동안 약 15분마다 확인합니다. 반복 확인은 이곳에 있는 로컬 ZIP 파일 안의 파일 목록도 살펴보며, 새 내보내기 파일이 도착하면 가져오기에 개수를 표시합니다.

windows.import.discovery.repeatoptinenable = { $folder } 폴더 계속 확인

windows.import.discovery.repeatoptinheading = { $folder } 폴더를 계속 확인하시겠습니까?

windows.import.discovery.repeatoptinmatches = solstone 앱이 { $folder } 폴더를 다시 확인할 수 있습니다. 앱이 시작될 때, 이 컴퓨터가 깨어날 때, 가져오기를 열 때, 그리고 앱이 실행되는 동안 약 15분마다 확인합니다. 반복 확인은 이곳에 있는 로컬 ZIP 파일 안의 파일 목록도 살펴봅니다. 이번 확인의 결과는 그대로 유지되며, 나중에 도착하는 새 내보내기 파일만 가져오기에 개수로 표시됩니다.

windows.import.discovery.repeatoptinnotnow = 지금 안 함

windows.import.discovery.scopedefault = { $folder } 폴더에 내 저널이 가져올 수 있는 내보내기 파일이 있는지 확인하세요. 확인할 때는 그 폴더의 파일 이름과 로컬 ZIP 파일 안의 파일 목록을 읽으며, 관련 없는 ZIP 파일도 포함됩니다. 항목의 내용은 열지 않으며, 항목을 선택할 때까지 아무것도 내 저널로 전송되지 않습니다.

windows.import.discovery.scopemanual = 내 저널이 가져올 수 있는 내보내기 파일이 있는지 확인할 로컬 폴더를 선택하세요. 확인할 때는 그 폴더의 파일 이름과 로컬 ZIP 파일 안의 파일 목록을 읽으며, 관련 없는 ZIP 파일도 포함됩니다. 항목의 내용은 열지 않으며, 항목을 선택할 때까지 아무것도 내 저널로 전송되지 않습니다.

windows.import.discovery.skippedbody = solstone 앱은 아무것도 저절로 다운로드되지 않도록 클라우드 자리 표시자를 건너뜁니다. 진행 중인 다운로드, 링크, 숨겨진 항목, 암호화되었거나 읽을 수 없는 ZIP 파일, 목록 한도를 넘는 압축 파일도 건너뛰며, 매우 큰 폴더에서 확인 한도에 도달하면 나머지 항목도 건너뜁니다.

windows.import.discovery.skippedcounted = { $count ->
       *[other] { $folder } 폴더에서 확인하지 못한 항목 { $count }개를 건너뛰었습니다.
    }

windows.import.discovery.skippedlimit = { $folder } 폴더의 일부 항목을 확인하지 못했습니다.

windows.import.discovery.skippedtoggle = 일부 항목을 건너뛴 이유

windows.import.discovery.splitgap = { $count ->
       *[other] 분할 파일 { $missing }번이 여기에 없으며, 전체 분할 파일 수는 알 수 없습니다. solstone 앱은 분할 파일을 자동으로 합치지 않습니다.
    }

windows.import.discovery.splitguidance = 문제없이 가져오려면 원하는 제품만 포함한 더 작은 Google 테이크아웃 내보내기를 요청하세요.

windows.import.discovery.splitheading = { $count ->
       *[other] 분할된 내보내기 파일로 보임 · 분할 파일 { $count }개 찾음
    }

windows.import.discovery.splitunknown = { $count ->
       *[other] 분할 파일 { $parts }번만 여기에 있으며, 전체 분할 파일 수는 알 수 없습니다. solstone 앱은 분할 파일을 자동으로 합치지 않습니다.
    }

windows.import.discovery.stopped = { $folder } 폴더 확인을 중지하고, 저장된 제안과 무시한 기록을 지웠습니다. 이미 선택한 가져오기에는 영향이 없습니다.

windows.import.discovery.switchbody = { $oldfolder } 폴더 확인이 중지되고, 저장된 무시 기록이 지워집니다. 이미 선택한 가져오기에는 영향이 없습니다.

windows.import.discovery.switchconfirm = 폴더 전환

windows.import.discovery.switchheading = 반복 확인을 { $newfolder } 폴더로 전환하시겠습니까?

windows.import.discovery.switchkeep = { $oldfolder } 폴더 유지

windows.import.discovery.xdghome = 이 컴퓨터에 별도의 다운로드 폴더가 설정되어 있지 않습니다. solstone 앱은 홈 폴더 전체를 확인하지 않습니다. 대신 특정 폴더를 선택하세요.

windows.import.errorchecksum = 파일이 온전하게 도착하지 않았습니다. 다시 보내세요.

windows.import.errorexpired = 완료되지 않은 이 가져오기는 더 이상 내 저널에 열려 있지 않습니다. 처음부터 시작하려면 다시 시도하세요.

windows.import.errornospace = 내 저널이 있는 곳에 이 파일을 넣을 공간이 부족하거나, 완료되지 않은 가져오기가 그곳에 너무 많이 대기 중입니다. 공간을 확보하거나 다른 가져오기를 완료한 다음 다시 시도하세요.

windows.import.errorunreadable = 이 PC에서 대기 중인 사본을 더 이상 읽을 수 없습니다. 항목을 제거하고 파일을 다시 선택하세요.

windows.import.expiredword = 만료됨

windows.import.holdoffline = 내 저널이 다시 연결되기를 기다리고 있습니다.

windows.import.intro = 여기에서 선택하거나 이 창에 끌어다 놓은 파일을 모두 추가합니다. 어떤 파일인지는 내 저널이 알아냅니다.

windows.import.morehelper = 내 저널의 가이드, 옵션, 가져오기 기록

windows.import.readytoreviewword = 검토할 준비가 됨

windows.import.recenta11y = { $name }, 내 저널에 도착함, { $relative }. 내 저널에서 열기.

windows.import.recentarrivedplaina11y = { $name }, 내 저널에 도착함, { $relative }.

windows.import.recentcomplete = 가져오기 완료 · { $relative }

windows.import.recentcompletea11y = { $name }, 가져오기 완료, { $relative }. 내 저널에서 열기.

windows.import.recentcompleteplaina11y = { $name }, 가져오기 완료, { $relative }.

windows.import.recentfailed = 가져오기 실패 · { $relative }

windows.import.recentfaileda11y = { $name }, 가져오기 실패, { $relative }. 내 저널에서 열기.

windows.import.recentfailedplaina11y = { $name }, 가져오기 실패, { $relative }.

windows.import.recentmeta = 내 저널에 도착함 · { $relative }

windows.import.removereadybody = 이 기기에 있는 사본을 삭제합니다. 내 저널에 대기 중인 사본은 직접 버리거나 만료될 때까지 그대로 남습니다.

windows.import.reviewaction = 내 저널에서 검토

windows.import.reviewactiona11y = 내 저널에서 { $name } 검토

windows.import.reviewdetail = 내 저널에 저장되었습니다. 시작하려면 미리 보고 확인하세요.

windows.import.reviewdetailbody = 내 저널에 저장되었습니다. 내 저널이 대기 중인 사본을 삭제하기 전에 한 시간 안에 검토하세요.

windows.import.reviewexpired = 내 저널에 대기 중이던 사본이 만료되었습니다. 파일은 여전히 이 기기에 있습니다.

windows.import.rowchecking = 전체 파일 확인 중

windows.import.rowpaused = { $total } 중 { $sent }에서 일시 중지되었습니다. 계속할 수 있게 되면 여기서부터 이어집니다.

windows.import.rowprogress = { $total } 중 { $sent }({ $percent }%)

windows.import.rowsending = 내 저널로 보내는 중…

windows.import.sectionreview = 검토 대기 중

windows.import.sendagainaction = 검토 목록으로 다시 보내기

windows.import.sendagainactiona11y = { $name } 항목을 검토 목록으로 다시 보내기

windows.import.stageddays = { $count ->
       *[other] 내 저널에서 { $display }일 치를 검토할 준비가 되었습니다.
    }

windows.import.stagedfile = 내 저널에서 { $file } 파일을 검토할 준비가 되었습니다.

windows.import.stagedthoughts = { $count ->
       *[other] 내 저널에서 생각 { $display }개를 검토할 준비가 되었습니다.
    }

windows.import.stagedthoughtsdays = { $thoughts ->
       *[other] { $days ->
           *[other] 내 저널에서 { $daysDisplay }일에 걸친 생각 { $thoughtsDisplay }개를 검토할 준비가 되었습니다.
    }
    }

windows.import.statusattentionheadline = 가져오기 확인 필요

windows.import.statusattentionsub = 이유를 보려면 가져오기를 여세요.

windows.import.statusreviewheadline = { $count ->
       *[other] 가져오기 { $display }건 검토할 준비가 됨
    }

windows.import.statusreviewsub = 가져오기를 열어 검토하고 시작하세요.

windows.import.tilea11y = 가져오기, { $state }. { $sub }.

windows.import.tilechecking = 파일 확인 중

windows.import.tilediscovery = { $count ->
       *[other] 내보내기 파일로 보이는 항목 { $count }개
    }

windows.import.tilediscoverya11y = { $count ->
       *[other] 가져오기, 내보내기 파일로 보이는 항목 { $count }개
    }

windows.import.tilereadycount = 내 저널에 { $display }건 준비됨

windows.import.tilesendingbytes = { $total } 중 { $sent }

windows.import.tilesendingcount = { $count ->
       *[other] 파일 { $display }개
    }

windows.import.tilesendingqueued = { $count ->
       *[other] { $total } 중 { $sent } · { $count }개 더 대기 중
    }

windows.import.tilewaitingjournal = 내 저널을 기다리는 중

windows.import.waitingcount = { $count ->
       *[other] { $count }개 대기 중
    }

windows.local.confirm = 확인하면 대기 중인 기억이 이 저널로 들어갑니다.

windows.local.connectsubmit = 연결

windows.local.create = 내 저널 만들기

windows.local.demodevices = 기기

windows.local.demonetwork = 네트워크

windows.local.demopair = 기기 페어링

windows.local.demowhere = 어디인지 보기

windows.local.dependency = 이 항목을 설정하려면 내 저널을 연결하세요. 그동안 이 기기에서 계속 기억을 모을 수 있습니다.

windows.local.doorcreate = 저널 설정

windows.local.doorhaveone = 이미 있습니다

windows.local.doorhaveonesub = 내 저널에서 받은 페어링 링크를 붙여넣으세요

windows.local.existing = 이미 저널이 있습니다

windows.local.failed = 이 컴퓨터에서 설정 페이지를 열지 못했습니다. 아래 링크를 복사할 수 있습니다.

windows.local.help = 내 저널이 실행되는 컴퓨터나 이미 내 저널과 페어링된 기기에서 내 저널의 대시보드를 여세요. 좁은 화면에서는 "더 보기"부터 시작하세요. 네트워크 화면에서 기기까지 스크롤한 다음 기기 페어링을 선택하세요.

windows.local.history = 얼마나 이전까지 가져올지 한 번만 선택하면 되도록 먼저 내 저널을 연결하세요.

windows.local.incomplete = 연결할 때까지 오디오와 화면 기억이 이 개수에서 빠져 있을 수 있습니다.

windows.local.intro = 지금 시작할 수 있습니다. 내 저널을 연결할 때까지 기억은 이 기기에서 대기합니다.

windows.local.legendbook = 내 저널에 있음

windows.local.legenddevice = 이 기기에 있음

windows.local.legendplay = 애니메이션 다시 재생

windows.local.link = 이 링크를 열려면 내 저널을 연결하세요.

windows.local.pairinglink = 페어링 링크

windows.local.pasteplaceholder = 페어링 링크 붙여넣기

windows.local.save = 이 기기에 선택한 내용을 저장하지 못했습니다. 다시 시도하세요.

windows.local.saveretrying = 이 기기에 선택한 내용을 아직 저장하지 못했습니다. 선택한 내용은 여기에서 계속 적용되며, solstone 앱이 저장을 계속 시도합니다.

windows.local.start = 기억 시작하기

windows.local.wait = 내 저널을 연결할 때까지 기억은 이 기기에서 대기합니다.

windows.local.waiting = { $count ->
       *[other] 기억 { $display }개 대기 중
    }

windows.local.welcome = solstone에 오신 것을 환영합니다.

windows.logs.availablelogsareshownbelowcheckthe = 사용할 수 있는 로그가 아래에 표시됩니다. 사본을 저장하기 전에 빠진 부분이 있는지 안내를 확인하세요.

windows.logs.copysaved = 사본을 저장했습니다.

windows.logs.couldntreadthelogfilestry = 로그 파일을 읽지 못했습니다. 다시 시도하세요.

windows.logs.nologfilesareavailableyettry = 아직 로그 파일이 없습니다. 앱을 사용한 뒤 다시 시도하세요.

windows.logs.norecentlogsareavailableyettry = 아직 최근 로그가 없습니다. 앱을 사용한 뒤 다시 시도하세요.

windows.logs.readthelogsbelowthenchoosewhether = 아래 로그를 읽은 다음 사본을 저장할지 선택하세요.

windows.logs.textcontent = 지원 신고용 사본을 저장하기 전에 solstone 앱의 최근 로그를 읽어 보세요. 여기에서는 아무것도 전송되지 않습니다.

windows.logs.textcontent2 = 최근 로그 읽기

windows.logs.textcontent3 = 로그 읽는 중…

windows.logs.textcontent4 = 로그를 읽지 못했습니다. 다시 시도하세요.

windows.logs.textcontent5 = 사본을 저장하지 못했습니다. 다른 폴더에 저장해 보세요.

windows.notice.everythingsavedonthispcisgoing = 이제 이 PC에 저장된 모든 것이 내 저널에 들어가고 있습니다.

windows.notice.everythingyouturnedonisgoinginto = 켜 둔 모든 것이 다시 내 저널에 들어가고 있습니다.

windows.notice.intakeisrunningagain = 수신이 다시 실행 중입니다

windows.notice.intakeranintoaproblem = 수신에 문제가 발생했습니다

windows.notice.itsgoingintoyourjournalagain = 다시 내 저널에 들어가고 있습니다.

windows.notice.solstoneisstilloneverythingissaved = solstone은 계속 켜져 있습니다. 모든 것이 이 PC에 저장되며, 내 저널에 다시 연결되면 내 저널에 들어갑니다.

windows.notice.theisback = { $value } 소스가 다시 작동합니다

windows.notice.theneedsyourpermission = { $value } 권한이 필요합니다

windows.notice.thesolstoneiconinthetaskbarsays = 작업 표시줄의 solstone 아이콘에서 무엇이 문제인지 확인할 수 있습니다.

windows.notice.windowsprivacysettingsareblockingitturn = windows 개인정보 보호 설정이 차단하고 있습니다. 데스크톱 앱의 { $value } 접근을 켜면 다시 내 저널에 들어갑니다.

windows.notice.yourjournalisbackinreach = 내 저널에 다시 연결할 수 있습니다

windows.notice.yourjournalisoutofreach = 내 저널에 연결할 수 없습니다

windows.notices.apionly = 내 저널에서 알림 기록이 아직 준비되지 않았습니다. 여기에서 열려면 내 저널을 업데이트하세요.

windows.notices.body = 내 저널에서 알림을 엽니다.

windows.notices.denied = solstone의 windows 알림이 꺼져 있습니다. 켜려면 설정 > 시스템 > 알림을 여세요.

windows.notices.deniedcta = windows 설정 열기

windows.notices.device.offline.body = 내 저널에 연결할 수 없는 동안 저장된 모든 것은 이 PC에 남아 있습니다.

windows.notices.device.offline.recovered = 내 저널에 다시 연결할 수 있게 되어 이 PC가 다시 연결했습니다.

windows.notices.device.offline.title = 이 PC가 내 저널에 연결하지 못했습니다

windows.notices.device.permission.body = windows가 소스에 대한 접근을 차단했습니다. 소스와 windows 개인정보 보호 설정을 확인하세요.

windows.notices.device.permission.recovered = 권한 경고가 사라졌습니다. 소스를 확인하여 무엇이 켜져 있는지 보세요.

windows.notices.device.permission.title = 이 PC의 소스에 권한이 필요했습니다

windows.notices.device.resolved = 해결됨

windows.notices.device.stopped.body = 수신에 문제가 발생했습니다. 해결되지 않았으면 작업 표시줄의 solstone 아이콘을 확인하세요.

windows.notices.device.stopped.recovered = 문제가 해결되어 수신이 재개되었습니다.

windows.notices.device.stopped.title = 이 PC에서 수신에 문제가 발생했습니다

windows.notices.history = 알림 기록

windows.notices.locked = 내 저널이 잠겨 있습니다. 내 저널을 열어 잠금을 해제하고 알림을 읽으세요.

windows.notices.off = 꺼져 있습니다. 그래도 언제든 알림 기록을 열 수 있습니다.

windows.notices.offline = 지금은 내 저널에 연결할 수 없습니다.

windows.notices.older = 알림 기록을 읽으려면 내 저널을 업데이트하세요.

windows.notices.on = 켜져 있습니다. 새 알림은 windows에 표시되며, 다른 곳에서 읽으면 다음 동기화 때 사라집니다.

windows.notices.open = 알림 기록 열기

windows.notices.recovery = 그 알림을 열지 못했습니다. 알림 기록을 열어 확인하세요.

windows.notices.section = 알림

windows.notices.toggle = 이 PC의 알림

windows.notices.unpaired = 알림 기록을 읽으려면 먼저 저널을 페어링하세요.

windows.obsidian.chooseobsidianvault = Obsidian 보관함 선택

windows.obsidian.vault = 보관함

windows.obsidian.warning = 내 저널에 다른 기기에서 온 { $vault } 보관함이 이미 있습니다. 계속하면 두 기기의 변경 사항이 모두 내 저널에 들어갑니다.

windows.obsidian.warningdate = 내 저널에 다른 기기에서 온 { $vault } 보관함이 이미 있습니다. 마지막 업데이트: { $date }. 계속하면 두 기기의 변경 사항이 모두 내 저널에 들어갑니다.

windows.obsidian.warningdevice = 내 저널에 { $device }에서 온 { $vault } 보관함이 이미 있습니다. 계속하면 두 기기의 변경 사항이 모두 내 저널에 들어갑니다.

windows.obsidian.warningdevicedate = 내 저널에 { $device }에서 온 { $vault } 보관함이 이미 있습니다. 마지막 업데이트: { $date }. 계속하면 두 기기의 변경 사항이 모두 내 저널에 들어갑니다.

windows.pair.abandon = 페어링을 처음부터 다시 시작하시겠습니까?

windows.pair.abandonbody = 처음부터 다시 시작하면 완료되지 않은 이 페어링이 여기에서 지워집니다. 내 저널에서 받은 새 링크가 필요합니다.

windows.pair.alreadypaired = 이 PC는 이미 페어링되어 있습니다. 현재 페어링은 변경되지 않았습니다.

windows.pair.checking = 연결 확인 중…

windows.pair.compare = 두 그림과 그 색상 및 각도, 그리고 두 단어를 모두 내 저널의 네트워크 화면에 있는 표식과 비교하세요.

windows.pair.details = 전체 표식

windows.pair.disconnect = 이 PC 연결 끊기

windows.pair.disconnectbody = 이미 내 저널에 도착한 것은 그곳에 그대로 남습니다. 이 PC에서 더 이상 아무것도 내 저널에 들어가지 않으며, 아직 대기 중인 것은 다음에 페어링하는 저널로 들어갑니다. 내 저널에서 이 PC를 제거할 때까지 내 저널의 목록에 이 PC가 계속 표시될 수 있습니다.

windows.pair.disconnectconfirm = 이 PC의 연결을 끊으시겠습니까?

windows.pair.disconnectfailed = 이 PC의 연결 끊기를 완료하지 못했습니다. 다시 시도하세요.

windows.pair.disconnectfirst = 이 PC는 이미 페어링되어 있습니다. 새 저널을 페어링하려면 먼저 이 PC의 연결을 끊으세요. 현재 페어링은 변경되지 않았습니다.

windows.pair.ended = 이 페어링은 끝났습니다

windows.pair.endedbody = 이 기기를 내 저널에 연결하려면 새로 페어링해야 합니다.

windows.pair.full = { $color1 } { $picture1 } { $angle1 }° · { $color2 } { $picture2 } { $angle2 }° · { $word1 } · { $word2 }

windows.pair.insecure = 이 링크는 HTTPS를 사용하지 않는 릴레이 주소를 사용합니다. 내 저널에서 새 페어링 링크를 받으세요.

windows.pair.interrupted = 표식을 확인하기 전에 페어링이 중단되었습니다. 내 저널에서 새 링크를 여세요.

windows.pair.invalid = 이 페어링 링크는 사용할 수 없습니다. 내 저널에서 새 링크를 받으세요.

windows.pair.keep = 이 페어링 시도 유지

windows.pair.keeppaired = 페어링 유지

windows.pair.link = 새 링크 사용

windows.pair.local = 이 컴퓨터에 있는 저널과 페어링하시겠습니까?

windows.pair.localcheck = 페어링하기 전에 내 저널의 네트워크 화면에서 표식을 확인하세요.

windows.pair.localfail = 이 컴퓨터에 있는 저널을 확인하지 못했습니다. 이 컴퓨터에 로그인한 것과 같은 계정으로 내 저널을 열고 다시 시도하세요.

windows.pair.localmismatch = 이 컴퓨터에 있는 저널이 페어링 링크와 일치하지 않습니다. 내 저널에서 다시 시작하세요.

windows.pair.mismatch = 표식이 일치하지 않습니다. 내 저널에서 새 페어링 링크를 받으세요.

windows.pair.pending = 진행 상황은 이 기기에 있습니다. 페어링을 마치려면 다시 시도하세요.

windows.pair.restart = 페어링 처음부터 다시 시작

windows.pair.retained = 페어링은 여전히 이 기기에 있습니다. 내 저널이 실행 중인지 확인하고 다시 시도하세요.

windows.pair.storagebody = 이 PC에서 페어링 세부 정보를 읽거나 저장하지 못했습니다.

windows.pair.unfinished = 페어링이 확인되지 않았습니다

windows.pair.unknown = 연결을 확인하지 못했습니다

windows.pair.unreadable = 내 저널의 표식을 표시하지 못했습니다. 페어링하기 전에 다시 시도하세요.

windows.pill.held = 표식 확인

windows.pill.heldwaitingcount = { $count ->
       *[other] 표식 확인 · { $count }개 대기 중
    }

windows.pill.offline = 오프라인

windows.pill.offlinewaitingcount = { $count ->
       *[other] 오프라인 · { $count }개 대기 중
    }

windows.pill.readytoreviewcount = { $count ->
       *[other] { $count }건 검토할 준비가 됨
    }

windows.pill.refused = 다시 페어링

windows.pill.refusedwaitingcount = { $count ->
       *[other] 다시 페어링 · { $count }개 대기 중
    }

windows.pill.syncingcount = { $count ->
       *[other] { $count }개 동기화 중
    }

windows.pill.syncinglinger = 동기화 중

windows.pill.syncpaused = 동기화 일시 중지됨

windows.pill.syncpausedwaitingcount = { $count ->
       *[other] 동기화 일시 중지됨 · { $count }개 대기 중
    }

windows.pill.waitingcount = { $count ->
       *[other] { $count }개 대기 중
    }

windows.quantity.hours = { $count ->
       *[other] { $display }시간
    }

windows.quantity.items = { $count ->
       *[other] 항목 { $display }개
    }

windows.quantity.minutes = { $count ->
       *[other] { $display }분
    }

windows.quantity.notes = { $count ->
       *[other] 메모 { $display }개
    }

windows.quantity.pages = { $count ->
       *[other] { $display }페이지
    }

windows.quantity.screenshots = { $count ->
       *[other] 스크린샷 { $display }장
    }

windows.screen.activitydegradeddetail = 이 PC에서 활동 수신이 중지되었습니다. 지금 활동이 필요하지 않으면 끄세요.

windows.screen.activityfaultdetail = 다시 시도했지만 활동 수신이 중지되었습니다. 한 번 더 시도하려면 수신을 다시 시작하세요.

windows.screen.activityfaulttile = 활동 수신이 중지되었습니다.

windows.screen.faultdetail = 다시 시도했지만 화면 수신이 중지되었습니다. 한 번 더 시도하려면 수신을 다시 시작하세요.

windows.screen.faulttile = 화면 수신이 중지되었습니다.

windows.screen.policyfaultdetail = 제외 목록을 읽을 수 없는 동안에는 화면 수신과 앱, 창, 페이지 세부 정보 수신이 중지됩니다. 제외 목록을 기본 목록으로 초기화하세요.

windows.screen.policyfaulttile = 제외 목록을 읽지 못했습니다.

windows.screen.resetexclusions = 제외 목록 초기화

windows.screen.resetexclusionsfailed = 제외 목록을 저장하지 못했습니다. 이 PC의 남은 공간을 확인한 다음 다시 시도하세요.

windows.screen.turnoffactivity = 활동 끄기

windows.screenshots.bringcount = { $count ->
       *[other] 스크린샷 { $display }장 가져오기
    }

windows.screenshots.cantcount = { $count ->
       *[other] 스크린샷 { $display }장은 들어올 수 없어 폴더에 그대로 있습니다.
    }

windows.screenshots.unreadable = { $folder } 폴더를 읽을 수 없습니다.

windows.screenshots.unreadablecount = { $count ->
       *[other] 스크린샷 { $display }장을 읽지 못했습니다.
    }

windows.share.close = 닫기

windows.share.image = 공유한 이미지

windows.share.many = 이 항목들을 내 저널로 가져오시겠습니까?

windows.share.one = 이 항목을 내 저널로 가져오시겠습니까?

windows.share.text = 공유한 텍스트

windows.share.uncertain = 다시 공유하기 전에 solstone 앱의 가져오기에서 무엇이 저장되었는지 확인하세요.

windows.share.unsupported = 텍스트, 이미지 또는 파일을 공유하세요.

windows.sharedsources.also = 이 소스가 있는 다른 기기

windows.sharedsources.labelage = { $label } · { $relative }

windows.sharedsources.labelstate = { $label } · { $state }

windows.sharedsources.labelstateage = { $label } · { $state } · { $relative }

windows.sharedsources.many = 다른 기기 { $count }대에서

windows.sharedsources.one = 다른 기기에서

windows.sharedsources.stateage = { $state } · { $relative }

windows.socialjoin.checking = 확인 중…

windows.socialjoin.discardinvite = 초대 버리기

windows.socialjoin.needsupdatebody = 이 초대를 열려면 공유를 지원하는 더 새로운 버전의 내 저널이 필요합니다. 초대는 이 기기에 저장되어 있으므로 다시 받지 않아도 됩니다. 내 저널을 업데이트한 다음 다시 시도하세요.

windows.socialjoin.needsupdatetitle = 내 저널에서 아직 이 초대를 열 수 없습니다

windows.socialjoin.notreadybody = 내 저널을 아직 설정하거나 복원하고 있습니다. 초대는 이 기기에 저장되어 있으므로 다시 받지 않아도 됩니다. 내 저널에서 마친 다음 다시 시도하세요.

windows.socialjoin.notreadytitle = 내 저널이 아직 준비되지 않았습니다

windows.socialjoin.openyourjournal = 내 저널 열기

windows.socialjoin.stillneedsupdate = 방금 확인했습니다. 내 저널에서 여전히 이 초대를 열 수 없습니다.

windows.socialjoin.stillnotready = 방금 확인했습니다. 내 저널을 아직 설정하거나 복원하고 있습니다.

windows.socialjoin.unreachable = 지금은 내 저널을 확인하지 못했습니다. 초대는 여전히 이 기기에 저장되어 있습니다. 잠시 후 다시 시도하세요.

windows.technical.listfailed = 지금은 보관 중인 항목을 읽지 못했습니다.

windows.technical.onthisdevice = 이 PC에서

windows.technical.quarantinenote = 저장을 마치지 못했거나 내 저널에 들어가지 못한 항목입니다. 직접 삭제하지 않는 한 여기에 남아 있습니다.

windows.technical.refusedcount = { $count ->
       *[other] { $count }개는 더 오래 기다린 뒤 다시 시도합니다.
    }

windows.technical.remove = 삭제

windows.technical.removeconfirm = 이 PC에서 삭제하시겠습니까?

windows.technical.removefailed = 지금은 이 항목을 삭제하지 못했습니다.

windows.tile.menu.manage = 타일 페이지에서 관리

windows.tile.menu.moreoptions = 추가 옵션

windows.tile.menu.reload = 새로 고침

windows.tile.menu.reloadtile = 타일 새로 고침

windows.tile.notice.busy = 내 저널에서 열린 타일이 너무 많습니다. 사용하지 않는 타일을 닫거나 나중에 다시 시도하세요.

windows.tile.notice.caption = 타일

windows.tile.notice.closed = 이 타일이 닫혔습니다. 홈에 아직 있으면 홈에서 다시 여세요.

windows.tile.notice.gate = 타일을 열려면 더 새로운 버전의 Microsoft Edge WebView2가 필요합니다.

windows.tile.notice.offline = 지금은 내 저널에 연결할 수 없습니다. 이 타일을 열려면 다시 연결하세요.

windows.tile.notice.unpaired = 이 타일을 열려면 내 저널을 연결하세요.

windows.local.home = 기억이 머물 곳을 마련하세요

windows.local.homeinvite = 언제든 소스를 켜세요. 들어오는 것은 내 저널을 연결할 때까지 이 기기에서 대기합니다.

windows.local.homewaiting = { $count ->
    *[other] 기억 { $display }개가 내 저널을 기다리고 있습니다
}

windows.local.homewaitingline = 내 저널이 연결되면 대기 중인 것이 들어갑니다.

windows.local.homefilling = 기억이 내 저널에 들어가고 있습니다

windows.local.homeconnected = 내 저널이 연결되었습니다

windows.local.homeleft = { $count ->
    *[other] 들어갈 기억 { $display }개 남음
}

windows.tile.window.title = { $name } · { $origin }

windows.time.checkedday = { $count ->
       *[other] { $display }일 전에 확인함
    }

windows.time.checkedhour = { $count ->
       *[other] { $display }시간 전에 확인함
    }

windows.time.checkedminute = { $count ->
       *[other] { $display }분 전에 확인함
    }

windows.time.nextsave = { $minutes }:{ $seconds } 뒤

windows.time.takenhours = { $count ->
       *[other] { $display }시간 전
    }

windows.tray.checkforupdates = 업데이트 확인…

windows.tray.connectedallcaughtup = 연결됨 · 밀린 항목 없음

windows.tray.connectedwaitingcount = { $count ->
       *[other] 연결됨 · { $count }개 대기 중
    }

windows.tray.lessthanaminute = 1분 미만

windows.tray.needsarestart = 다시 시작 필요

windows.tray.onbut = 켜져 있지만 { $needs }

windows.tray.onconnectedtoyourjournal = 켜짐, 내 저널에 연결됨

windows.tray.onnotconnectedtoajournal = 켜짐, 저널에 연결되지 않음

windows.tray.onsavedonthispc = 켜짐, 이 PC에 저장됨

windows.tray.solstonewaitingforyoutoconfirmyour = solstone · 내 저널의 표식 확인을 기다리는 중

windows.tray.starting = 시작 중…

windows.tray.storagefaultforowner = 이 PC에 저장할 수 없음

windows.tray.text = { $tooltip } { $notice }

windows.tray.theneedspermissioninwindowssettings = windows 설정에서 { $value } 권한을 허용해야 합니다

windows.tray.thestoppedgoingintoyourjournal = { $value } 소스가 더 이상 내 저널에 들어가지 않습니다

windows.tray.unknownjournalseenat = { $name }에서 알 수 없는 저널이 확인됨

windows.tray.unknownjournalseenthroughtherelay = 릴레이를 통해 알 수 없는 저널이 확인됨

windows.tray.updateavailable = 사용 가능한 업데이트 있음

windows.tray.updatecheckfailed = 업데이트 확인 실패

windows.tray.updateready = 업데이트 준비됨 · 종료 후 다시 열면 설치됨

windows.ui.accesswasdenied = 접근이 거부되었습니다.

windows.ui.accesswasdeniedcheckwindowspermissionsfor = 접근이 거부되었습니다. 이 소스의 windows 권한을 확인한 다음 다시 시도하세요.

windows.ui.activex474d1b75 = 활성:

windows.ui.activex68f50a9b = { $leading }· 활성

windows.ui.activex96879611 = 활성

windows.ui.activity = 활동

windows.ui.activityisstillon = 활동은 여전히 켜져 있습니다.

windows.ui.addappnameswindowtitlesandpage = 앱 이름, 창 제목, 페이지 주소와 함께 활동 중인지 아닌지, 이 PC가 잠겨 있는지를 내 저널에 추가합니다. 화면 소스가 켜져 있는 동안 켜지고, 화면 소스와 함께 일시 중지됩니다. 페이지 주소에는 사이트와 경로가 포함되며, ? 또는 # 뒤의 내용은 포함되지 않습니다.

windows.ui.addmore = 더 추가

windows.ui.addspdfsaudioimagesandtextyouchoosehereordropont = 내 저널로 가져올 파일을 선택하거나 이 창에 끌어다 놓으세요.

windows.ui.addthesolstoneextension = solstone 확장 프로그램을 추가하세요.

windows.ui.addto = { $value }에 추가

windows.ui.aglobalshortcuttopauseandresume = 어디서나 수신을 일시 중지하고 재개하는 전역 단축키입니다.

windows.ui.allcaughtup = 밀린 항목 없음

windows.ui.allofit = 전체

windows.ui.allsourceson = 모든 소스 켜짐

windows.ui.alouderinputforquietmicrophoneschanges = 소리가 작은 마이크의 입력을 키웁니다. 변경 사항은 즉시 적용됩니다. 조용한 방에서는 더 크게 증폭할수록 주변 소음이 더 많이 들어올 수 있습니다.

windows.ui.alreadyonhome = 이미 홈에 있음

windows.ui.amountsince = { $date }부터 { $total }

windows.ui.anewlinkfromyourjournalcanbepastedhere = 내 저널에서 받은 새 링크를 여기에 붙여넣을 수 있습니다.

windows.ui.anotherpairinglinkcouldnotbeadded = 다른 페어링 링크를 추가하지 못했습니다.

windows.ui.april = 4월

windows.ui.arg0 = { $leading }· { $arg0 }

windows.ui.arg0arg1 = { $arg0 }
    { $arg1 }

windows.ui.arg0arg1arg2 = { $arg2 }년 { $arg0 } { $arg1 }일

windows.ui.arg0bytes = { $arg0 }바이트

windows.ui.arg0gb = { $arg0 } GB

windows.ui.arg0kb = { $arg0 } KB

windows.ui.arg0kbx75b11ba1 = { $arg0 } KB

windows.ui.arg0mb = { $arg0 } MB

windows.ui.arg0mbxff882f00 = { $arg0 } MB

windows.ui.arg0minago = { $arg0 }분 전

windows.ui.arg0needsattention = { $arg0 }: 확인 필요

windows.ui.arg0ofarg1inyourjournal = { $arg1 }장 중 { $arg0 }장이 내 저널에 있음

windows.ui.arg0tb = { $arg0 } TB

windows.ui.arg0x211b8ba1 = { $arg0 }%

windows.ui.ascreenshotalreadyinyourjournalstaysthereifyoude = 이미 내 저널에 있는 스크린샷은 폴더에서 삭제해도 내 저널에 남습니다.

windows.ui.ascreenshotthatsonlycopiedtotheclipboardisntsave = 클립보드에만 복사한 스크린샷은 저장되지 않으므로 들어오지 않습니다.

windows.ui.asegmentisa5minutelocal = 구간은 내 저널이 받을 때까지 여기에 남아 있는 5분 길이의 로컬 묶음입니다.

windows.ui.attentionneeded = 확인 필요

windows.ui.audio = 오디오

windows.ui.august = 8월

windows.ui.automaticchecksareoff = 자동 확인이 꺼져 있습니다

windows.ui.automaticchecksareon = 자동 확인이 켜져 있습니다

windows.ui.awindowthatclosesormovescan = 닫히거나 움직이는 창은 제외가 적용되기 전에 최대 한 프레임까지 나타날 수 있습니다.

windows.ui.backgrounddatauserestricted = 백그라운드 데이터 사용이 제한되어 있습니다

windows.ui.browsers = 브라우저

windows.ui.browserstateunavailable = 지금은 브라우저 상태를 확인할 수 없습니다. 잠시 후 다시 시도하세요.

windows.ui.change = 변경

windows.ui.checkedjustnow = 방금 확인함

windows.ui.checkforupdates = 업데이트 확인

windows.ui.checking = 확인 중…

windows.ui.checkingforupdates = 업데이트 확인 중…

windows.ui.checkingword = 확인 중…

windows.ui.checkingyourjournal = 내 저널을 확인하고 있습니다.

windows.ui.chooseafolder = 폴더를 선택하세요.

windows.ui.chooseafolderxdbec742d = 폴더 선택…

windows.ui.chooseanapptoexclude = 제외할 앱 선택

windows.ui.choosearunningapp = 실행 중인 앱 선택…

windows.ui.choosefiles = 파일 선택…

windows.ui.choosefolder = 폴더 선택

windows.ui.choosehowfarbacktostartthenbringthemin = 얼마나 이전까지 가져올지 선택한 다음 가져오세요.

windows.ui.choosethefolderyourscreenshotssaveto = 스크린샷이 저장되는 폴더 선택

windows.ui.choosewhatstaysoutofyourjournal = 내 저널에서 제외할 것을 선택하세요. 변경 사항은 즉시 적용됩니다.

windows.ui.claimednotverified = 주장됨, 검증되지 않음

windows.ui.clickthenpressyourshortcut = 클릭한 다음 단축키를 누르세요

windows.ui.closenavigation = 탐색 닫기

windows.ui.computersound = 컴퓨터 소리

windows.ui.computersoundlevel = 컴퓨터 소리 크기

windows.ui.confirmthemark = 표식 확인

windows.ui.confirmyourjournalsmarktoopen = 내 저널을 열려면 표식을 확인하세요

windows.ui.connectajournal = 저널 연결

windows.ui.connected = 연결됨

windows.ui.connectedto = { $value } 저널에 연결됨

windows.ui.connecting = 연결 중…

windows.ui.connectingx3d6df245 = 연결 중

windows.ui.connection = 연결

windows.ui.connecttoyourjournal = 내 저널에 연결

windows.ui.connectyourjournal = 내 저널 연결

windows.ui.continuethisconnection = 이 연결 계속

windows.ui.copied = 복사됨

windows.ui.copythefulllinkfromyourchatandopenitagain = 채팅에서 전체 링크를 복사한 다음 다시 여세요.

windows.ui.couldnotpausetryagain = 일시 중지하지 못했습니다. 다시 시도하세요.

windows.ui.couldnotresumetryagain = 재개하지 못했습니다. 다시 시도하세요.

windows.ui.couldnotsavethischoiceitmay = 이 선택을 저장하지 못했습니다. 다시 시작하면 바뀔 수 있습니다. 다시 시도하세요.

windows.ui.couldnotsavethisdismissaltryagain = 닫은 상태를 저장하지 못했습니다. 다시 시도하세요.

windows.ui.couldnotsaveturningthisoffitisoffnowbutmayturnon = 끈 상태를 저장하지 못했습니다. 지금은 꺼져 있지만 다시 시작하면 다시 켜질 수 있습니다. 다시 시도하세요.

windows.ui.couldnotsaveturningthisonitstaysofftryagain = 켠 상태를 저장하지 못했습니다. 꺼진 상태로 유지됩니다. 다시 시도하세요.

windows.ui.couldnotsaveyoursetupprogresstry = 설정 진행 상황을 저장하지 못했습니다. 다시 시도하세요.

windows.ui.couldnotupdatestartatlogin = 로그인 시 시작 설정을 업데이트하지 못했습니다

windows.ui.couldntcheckforupdates = 업데이트를 확인하지 못했습니다

windows.ui.couldntcheckforupdatessolstonewas = 업데이트를 확인하지 못했습니다. 이전에 solstone { $v } 버전을 찾았습니다

windows.ui.couldntcountyourscreenshots = 스크린샷 수를 세지 못했습니다.

windows.ui.couldntdownloadsolstone = solstone { $value } 버전을 다운로드하지 못했습니다

windows.ui.couldntdownloadupdate = 업데이트를 다운로드하지 못했습니다

windows.ui.couldntfindascreenshotsfolderonthispcchoosethefo = 이 PC에서 스크린샷 폴더를 찾지 못했습니다. 스크린샷이 저장되는 폴더를 선택하세요.

windows.ui.couldntfinishdiscardingwhatsleft = 버리기를 완료하지 못했습니다. 남은 것은 여전히 이 PC에 있습니다.

windows.ui.couldntinstallupdate = 업데이트를 설치하지 못했습니다

windows.ui.couldntloadthesolstoneapps = 방금 solstone 앱의 상태를 불러오지 못했습니다.

windows.ui.couldntopenthestorepagein = { $value }에서 스토어 페이지를 열지 못했습니다. 잠시 후 다시 시도하세요.

windows.ui.couldntopenyourjournal = 내 저널을 열지 못했습니다.

windows.ui.couldntopenyourjournaltryagain = 내 저널을 열지 못했습니다. 다시 시도하세요.

windows.ui.couldntreachyourjournaloveryour = 비공개 네트워크로 내 저널에 연결하지 못했습니다. 내 저널과 같은 Wi-Fi에 연결한 다음, 내 저널에서 받은 새 페어링 링크로 다시 시도하세요.

windows.ui.couldntreadimportsonthisdevicenothinghasbeenremo = 이 PC에 있는 가져오기 항목을 읽지 못했습니다. 삭제된 것은 없습니다.

windows.ui.couldntreadyoursavedsourcechoices = 저장된 소스 선택을 읽지 못했습니다. 소스가 꺼져 있습니다. 설정에서 소스를 다시 선택하세요.

windows.ui.couldntregisterthatshortcut = 그 단축키를 등록하지 못했습니다

windows.ui.couldntremovethistryagain = 제거하지 못했습니다. 다시 시도하세요.

windows.ui.couldntturntryagain = 켜지 못했습니다. 다시 시도하세요.

windows.ui.couldntverifyjournalsonothing = 내 저널을 확인하지 못해 아무것도 연결되지 않았습니다. 다시 시도하거나 페어링 링크를 붙여넣으세요.

windows.ui.dayago = { $count ->
       *[other] { $count }일 전
    }

windows.ui.december = 12월

windows.ui.deliveredcount = { $count ->
       *[other] { $count }개 전달됨
    }

windows.ui.desktopactivity = 데스크톱 활동

windows.ui.devicechoice = 기기 선택

windows.ui.devicepriority = 기기 우선순위

windows.ui.disable = 끄기

windows.ui.dontstartatlogin = 로그인 시 시작 안 함

windows.ui.downloaddeferredconnectionstatusunknown = 다운로드 미룸: 연결 상태를 알 수 없음

windows.ui.downloaddeferredmeteredconnection = 다운로드 미룸: 데이터 통신 연결 사용 중

windows.ui.downloaddeferredwhileroaming = 다운로드 미룸: 로밍 중

windows.ui.downloadingsolstone = solstone { $v } 다운로드 중

windows.ui.downloadthelatestfromsolstoneappdownloadwindows = solstone.app/download/windows에서 최신 버전을 다운로드하세요

windows.ui.edgeandfirefoxsettoenglish = 영어로 설정된 Edge 및 Firefox

windows.ui.enable = 켜기

windows.ui.enablethepauseresumeshortcut = 일시 중지 / 재개 단축키 켜기

windows.ui.errorword = 오류

windows.ui.esctocancel = Esc 키로 취소

windows.ui.everypicturesavedinarg0comesinnotonlyyourscreens = 스크린샷뿐 아니라 { $arg0 }에 저장된 모든 이미지가 들어옵니다.

windows.ui.everythingisinyourjournal = 모든 것이 내 저널에 있습니다

windows.ui.exclude = 제외

windows.ui.exclusionactivity = 제외 현황

windows.ui.failedtoacquiresetuplock = 지금은 설정을 사용할 수 없습니다. solstone 앱을 다시 시작한 다음 다시 시도하세요.

windows.ui.february = 2월

windows.ui.file = 파일

windows.ui.files = 파일

windows.ui.finishconnecting = 연결 마치기

windows.ui.finishconnectingtoyourjournal = 내 저널 연결 마치기

windows.ui.finishthecurrentconnectionthentryagain = 현재 연결을 마친 다음 다시 시도하세요.

windows.ui.folder = 폴더

windows.ui.foundjournalpc = 이 PC에서 내 저널을 찾았습니다

windows.ui.from = { $value }에서

windows.ui.frombeforetoday = 오늘 이전 항목

windows.ui.gettingready = 준비 중…

windows.ui.gettingreadyconnectingtoyourjournal = 준비 중입니다. 내 저널에 연결하고 있습니다.

windows.ui.gettingthisdeviceready = 이 PC 준비 중

windows.ui.globalshortcut = 전역 단축키

windows.ui.goesalongwithit = 함께 받는 항목

windows.ui.goodafternoon = 안녕하세요

windows.ui.goodevening = 안녕하세요

windows.ui.goodlateafternoon = 안녕하세요

windows.ui.goodmorning = 좋은 아침입니다

windows.ui.holdoneormoreofctrlalt = Ctrl, Alt, Shift, Win 중 하나 이상을 누른 채로 다른 키를 누르세요.

windows.ui.home = 홈

windows.ui.homex4e7a5cec = ‹ 홈

windows.ui.hourago = { $count ->
       *[other] { $count }시간 전
    }

windows.ui.hourscount = { $count ->
       *[other] { $count }시간
    }

windows.ui.howoftentocheckforupdates = 업데이트 확인 주기

windows.ui.idle = 활동 없음

windows.ui.ifyouhaventyetaddthe = 아직 추가하지 않았다면 이 PC의 브라우저에 solstone 확장 프로그램을 추가하세요. 공유한 것은 내 저널에 들어갑니다.

windows.ui.import = 가져오기

windows.ui.importswaitonthisdeviceuntilyouconnectajournal = 가져오기 항목은 저널을 연결할 때까지 이 기기에서 대기합니다.

windows.ui.importswaituntilyouconfirmyourjournalsmark = 가져오기 항목은 내 저널의 표식을 확인할 때까지 대기합니다.

windows.ui.importswaituntilyourjournalisupdated = 가져오기 항목은 내 저널이 업데이트될 때까지 대기합니다.

windows.ui.inputgain = 입력 증폭

windows.ui.installing = 설치 중…

windows.ui.installingsolstone = solstone { $v } 설치 중…

windows.ui.inyourjournal = 내 저널에 도착했습니다.

windows.ui.inyourjournalchoosepairadeviceandpastethelinkher = 내 저널에서 "기기 페어링"을 선택하고 링크를 여기에 붙여넣으세요.

windows.ui.itinstallsthenexttimethesolstoneappstartsincludi = windows에 로그인할 때를 포함해 solstone 앱이 다음에 시작될 때 설치됩니다

windows.ui.itslargerthanyourjournaltakes = 내 저널이 받을 수 있는 크기보다 큽니다

windows.ui.january = 1월

windows.ui.journaldetails = 저널 세부 정보

windows.ui.journallastreached = 마지막으로 저널에 연결한 시각

windows.ui.journalneedsupdatebeforecantake = 이 메모를 받으려면 먼저 내 저널을 업데이트해야 합니다. 메모는 이 컴퓨터에서 대기 중입니다.

windows.ui.journalsync = 저널 동기화

windows.ui.journalupdateneeded = 저널 업데이트 필요

windows.ui.journalversion = 저널 버전

windows.ui.july = 7월

windows.ui.june = 6월

windows.ui.keeponwhilepausedorscreenis = 일시 중지 중이거나 화면 소스가 꺼져 있어도 계속 켜 두기

windows.ui.keepprivatewindowsoutofyourjournal = 시크릿 창을 내 저널에서 제외: 영어로 설정된 Edge 및 Firefox

windows.ui.keptonthispc = 이 PC에 보관됨

windows.ui.keptonthispcnotreachingyour = 이 PC에 보관됨, 지금은 내 저널에 전달되지 않음

windows.ui.key.alt = Alt

windows.ui.key.ctrl = Ctrl

windows.ui.key.shift = Shift

windows.ui.key.space = Space

windows.ui.key.win = Win

windows.ui.label = 페어링되지 않음. 내 저널을 동기화하려면 페어링하세요

windows.ui.lastchecked = 마지막으로 확인한 시각

windows.ui.lastreached = 마지막으로 연결한 시각

windows.ui.lasttakenin = 마지막으로 받은 시각

windows.ui.leftout = 제외됨

windows.ui.madebysolpbc = sol pbc가 만들었습니다.

windows.ui.march = 3월

windows.ui.mark = 표식

windows.ui.markunavailable = 표식·없음

windows.ui.markunavailablex5acbd11e = 표식 · 없음

windows.ui.may = 5월

windows.ui.microphone = 마이크

windows.ui.microphonelevel = 마이크 소리 크기

windows.ui.microphones = 마이크

windows.ui.minuteago = { $count ->
       *[other] { $count }분 전
    }

windows.ui.minutescount = { $count ->
       *[other] { $count }분
    }

windows.ui.moreaboutthis = 자세한 내용

windows.ui.moreimports = 가져오기 더 보기

windows.ui.movedown = { $name } 아래로 이동

windows.ui.moveup = { $name } 위로 이동

windows.ui.n1passwordbitwardenandtheotherpasswordmanager = 1Password, Bitwarden을 비롯해 설정에 나열된 비밀번호 관리자 앱은 제외되지만, 브라우저 안의 비밀번호 관리자는 제외되지 않습니다. 언제든 일시 중지할 수 있습니다.

windows.ui.needsattentionword = 확인 필요

windows.ui.needspermission = 권한 필요

windows.ui.next = 다음

windows.ui.nextsave = 다음 저장

windows.ui.nobrowserconnectednow = 지금 연결된 브라우저 없음

windows.ui.nocredentialaccess = 이 PC가 저장된 연결을 읽지 못했습니다. solstone 앱을 다시 시작한 다음 다시 시도하세요.

windows.ui.noexclusionsactive = 적용 중인 제외 항목 없음

windows.ui.noidentitypresented = 제시된 신원 없음

windows.ui.noinputdevice = 입력 기기 없음

windows.ui.nokeywordsyet = 아직 키워드 없음

windows.ui.nolocaljournaltoconnectto = 이 PC에서 저널을 찾지 못했습니다. 내 저널을 열거나 페어링 링크를 붙여넣으세요.

windows.ui.nomicrophonefound = 마이크를 찾을 수 없습니다.

windows.ui.nomicrophoneinputdevices = 마이크 입력 기기 없음

windows.ui.nomicrophoneisavailableconnectorenableoneinwindo = 사용할 수 있는 마이크가 없습니다. windows 소리 설정에서 마이크를 연결하거나 켜세요. solstone 앱이 알아서 사용하기 시작합니다.

windows.ui.nonedisplay = 없음

windows.ui.nootherappsrunning = 실행 중인 다른 앱 없음

windows.ui.noroommorerightnownew = 지금은 더 받을 공간이 없습니다. 공간이 생기면 새 페이지를 다시 받습니다.

windows.ui.noshortcutset = 설정된 단축키 없음

windows.ui.nosoundoutputfound = 소리 출력을 찾을 수 없습니다.

windows.ui.nosoundoutputisavailableconnectorenableoneinwind = 사용할 수 있는 소리 출력이 없습니다. windows 소리 설정에서 출력 기기를 연결하거나 켜세요. solstone 앱이 알아서 사용하기 시작합니다.

windows.ui.notpresented = 제시되지 · 않음

windows.ui.notanswered = 답하지 않음

windows.ui.notavailable = 사용할 수 없음

windows.ui.notavailablerightnow = 지금은 사용할 수 없습니다.

windows.ui.notcheckedforupdatesyet = 아직 업데이트를 확인하지 않음

windows.ui.notesinjournal = { $count ->
       *[other] 메모 { $found }개 중 { $sent }개가 내 저널에 있음
    }

windows.ui.notgoingtoyourjournalrightnoweachonesayswhy = 지금은 내 저널에 들어가지 않고 있습니다. 각 항목에 이유가 표시됩니다.

windows.ui.nothingexcludedyet = 아직 제외한 항목 없음

windows.ui.nothingfrombeforetoday = 오늘 이전 항목 가져오지 않음

windows.ui.nothingwassavedonthisdevice = 이 기기에 아무것도 저장되지 않았습니다.

windows.ui.nothingyet = 아직 아무것도 없음

windows.ui.nothingyetxec5a8da6 = 아직 없습니다.

windows.ui.notonthiscomputer = 이 컴퓨터에 없음

windows.ui.notreachingyourjournalrightnow = 지금은 내 저널에 연결할 수 없음

windows.ui.notreported = 보고되지 않음

windows.ui.notyet = 아직 없음

windows.ui.nousagedataiseversentupdate = 업데이트를 확인할 때는 updates.solstone.app에서 서명된 업데이트 파일을 가져오며, 웹사이트를 방문할 때와 같은 일반적인 서버 로그가 남습니다. 사용 데이터는 전송되지 않습니다.

windows.ui.november = 11월

windows.ui.october = 10월

windows.ui.offline = 오프라인

windows.ui.onlywhatthesolstoneappcantellisascreenshotcomesi = solstone 앱이 스크린샷으로 알아볼 수 있는 것만 들어옵니다.

windows.ui.onthesitesyouallowthesolstoneextensiontakesinthe = 허용한 사이트에서 solstone 확장 프로그램은 페이지의 텍스트와 대략적인 레이아웃을 받으며, 그 모두가 내 저널에 들어갑니다.

windows.ui.onthisdevice = 이 기기에 있음

windows.ui.openfolder = 폴더 열기

windows.ui.opennavigation = 탐색 열기

windows.ui.opensettings = 설정 열기

windows.ui.opensoundsettings = 소리 설정 열기

windows.ui.openwindowssettings = windows 설정 열기

windows.ui.otherfilesinarg0staywheretheyare = { $arg0 }에 있는 다른 파일은 원래 위치에 그대로 있습니다.

windows.ui.pageaddresses = 페이지 주소

windows.ui.pageaddressesedgeandchrome = 페이지 주소(Edge 및 Chrome)

windows.ui.pairagain = 다시 페어링

windows.ui.pairedwith = { $value } 저널과 페어링됨

windows.ui.pairing = 페어링

windows.ui.pairingcancellednothingthispchaskept = 페어링이 취소되었습니다. 준비되면 내 저널에서 받은 새 링크를 붙여넣으세요.

windows.ui.pairingdidntgothroughgeta = 페어링하지 못했습니다. 내 저널에서 새 페어링 링크를 받아 다시 시도하세요.

windows.ui.pairinglinkfromyourjournal = 내 저널에서 받은 페어링 링크

windows.ui.pairthispctoyourjournalto = 내 저널을 열려면 이 PC를 페어링하세요

windows.ui.pairtodelivertoyourjournal = 내 저널에 전달하려면 페어링하세요

windows.ui.pairwithyourjournalfirst = 먼저 내 저널과 페어링하세요

windows.ui.partvaultcantberead = 이 보관함의 일부를 읽을 수 없습니다. 보관함 안에 있는 폴더의 권한을 확인하세요. 보관함의 나머지는 계속 내 저널에 들어갑니다.

windows.ui.pausedhoursleft = { $count ->
       *[other] 일시 중지됨, { $count }시간 남음
    }

windows.ui.pausedhoursminutesleft = 일시 중지됨, { $hours } { $minutes } 남음

windows.ui.pausedlessthanaminuteleft = 일시 중지됨, 1분 미만 남음

windows.ui.pausedminutesleft = { $count ->
       *[other] 일시 중지됨, { $count }분 남음
    }

windows.ui.pauseduntilyouresume = 재개할 때까지 일시 중지됨

windows.ui.pausedwiththerestofthesolstone = solstone 앱의 나머지 부분과 함께 일시 중지되었습니다. 일시 중지해도 이미 받은 것은 보류되지 않습니다.

windows.ui.pausedword = 일시 중지됨

windows.ui.pausedxa7a9dc5b = 일시 중지됨

windows.ui.pauseresume = 일시 중지 / 재개

windows.ui.pausesallsources = 모든 소스를 일시 중지합니다.

windows.ui.pendingcount = { $count ->
       *[other] { $count }개 대기 중
    }

windows.ui.placeholder = 페어링 링크 붙여넣기

windows.ui.placeholder2 = 키워드, 예: 은행

windows.ui.pressyourshortcut = 단축키를 누르세요…

windows.ui.previewpaused = 미리보기 일시 중지됨

windows.ui.privacy = 개인정보 보호

windows.ui.privatewindows = 시크릿 창

windows.ui.progresstext = { $totalsteps }단계 중 { $stepnum }단계

windows.ui.quitsolstone = solstone 종료

windows.ui.readytosetupword = 설정할 준비가 됨

windows.ui.recent = 최근 항목

windows.ui.relaunchtoinstall = 다시 실행하여 설치

windows.ui.remove = { $value } 제거

windows.ui.removearg0 = { $arg0 } 항목을 제거하시겠습니까?

windows.ui.removex7e5608ab = 제거

windows.ui.restartintake = 수신 다시 시작

windows.ui.retrying = { $value } 다시 시도 중

windows.ui.saveacopyofrecentlogs = 최근 로그의 사본 저장

windows.ui.savedonthisdevicearg0 = 이 기기에 저장됨: { $arg0 }

windows.ui.savingonthisdevicearg0ofarg1 = 이 기기에 저장 중: { $arg1 } 중 { $arg0 }

windows.ui.screen = 화면

windows.ui.screenalsoaddstheappsyouuse = 화면 소스는 사용하는 앱도 창 제목 및 페이지 주소와 함께 내 저널에 추가합니다. 설정에서 끌 수 있습니다.

windows.ui.screenarg0computersoundarg1micarg2desktopactivit = 화면: { $arg0 } · 컴퓨터 소리: { $arg1 } · 마이크: { $arg2 } · 데스크톱 활동: { $arg3 }

windows.ui.screenpreview = 화면 미리보기

windows.ui.screenshots = 스크린샷

windows.ui.screenshotsalreadyinyourjournalarentbroughtinaga = 이미 내 저널에 있는 스크린샷은 다시 가져오지 않습니다.

windows.ui.screenshotsinjournal = { $count ->
       *[other] 스크린샷 { $total }장 중 { $done }장이 내 저널에 있음
    }

windows.ui.screenshotsyoutakewhileitspauseddontcomein = 일시 중지된 동안 찍은 스크린샷은 들어오지 않습니다.

windows.ui.segmentsthathavenotreachedyourjournal = 내 저널에 도착하지 않은 구간은 내 저널이 받았다고 확인할 때까지, 또는 기술 세부 정보에서 보관 중인 항목을 삭제하기로 선택할 때까지 이 PC에 남아 있습니다.

windows.ui.selecteddevice = 선택한 기기

windows.ui.sendingtoyourjournal = 내 저널로 보내고 있습니다.

windows.ui.sendingword = 보내는 중

windows.ui.september = 9월

windows.ui.set = 설정

windows.ui.settingupword = 설정 중

windows.ui.setupconnectionchanged = 설정하는 동안 연결이 변경되었습니다. 내 저널에서 다시 시작하세요.

windows.ui.setupisbusytryagainina = 다른 설정 작업을 처리하는 중입니다. 잠시 후 다시 시도하세요.

windows.ui.setupprogresscouldnotbesaved = 이 PC에 설정 진행 상황을 저장하지 못했습니다. 남은 공간을 확인한 다음 다시 시도하세요.

windows.ui.setupsequenceisunavailableinthisbuild = 이 버전의 solstone 앱에서는 안내식 설정을 사용할 수 없습니다. 대신 내 저널에서 연결하세요.

windows.ui.setupunavailable = 지금은 설정을 사용할 수 없습니다. solstone 앱을 다시 시작한 다음 다시 시도하세요.

windows.ui.sharesoundfromthiscomputer = 이 PC의 소리 공유

windows.ui.shareyourscreen = 내 화면 공유

windows.ui.shortcut = 단축키

windows.ui.shortcutsetbutturnedoff = 단축키가 설정되었지만 꺼져 있음

windows.ui.skip = 건너뛰기

windows.ui.sofar = 지금까지

windows.ui.solstoneappcantreadvault = solstone 앱이 이 보관함을 읽을 수 없습니다. 보관함 폴더가 그대로 있는지, 폴더가 있는 드라이브가 연결되어 있는지 확인하세요. 보관함에 접근할 수 없는 동안 내 저널에서 바뀌는 것은 없습니다.

windows.ui.solstoneappcouldntsaveits = solstone 앱이 이 보관함을 어디까지 처리했는지 저장하지 못했습니다. 이 컴퓨터에 남은 공간이 있는지 확인하세요.

windows.ui.solstoneappdidntfindvault = solstone 앱이 이 컴퓨터에서 보관함을 찾지 못했습니다. 대신 보관함 폴더를 선택하세요.

windows.ui.solstoneapptakesnotesonevault = solstone 앱은 이 컴퓨터에 있는 보관함 하나의 메모를 받습니다. 모든 메모가 내 저널에 들어가고, 그다음에는 변경되는 메모가 각각 들어갑니다. 보관함은 그대로 유지됩니다.

windows.ui.solstonearg0installsthenexttimethesolstoneappsta = windows에 로그인할 때를 포함해 solstone 앱이 다음에 시작될 때 solstone { $arg0 } 버전이 설치됩니다

windows.ui.solstoneisavailable = solstone { $v } 버전을 사용할 수 있습니다

windows.ui.solstoneisreadytoinstall = solstone { $v } 버전을 설치할 준비가 되었습니다

windows.ui.solstonereadyinstall = solstone을 설치할 준비가 되었습니다

windows.ui.somenotescouldntgointo = 일부 메모가 내 저널에 들어가지 못했습니다. solstone 앱이 다음에 시작될 때 다시 시도합니다.

windows.ui.somethingansweredpcatisnt = { $value }에서 이 PC에 응답한 것이 있지만, 이 PC와 페어링된 저널이 아닙니다. 지금 그 주소를 사용하는 다른 기기이거나, 신원이 초기화된 내 저널일 수 있습니다. "응답한 대상" 아래의 표식이 지금 내 저널에 표시되는 표식과 일치하면 이 PC를 다시 페어링하세요.

windows.ui.somethingansweredpcthroughrelayisn = 릴레이를 통해 이 PC에 응답한 것이 있지만, 이 PC와 페어링된 저널이 아닙니다. 직접 연결했을 때보다 덜 확실합니다. "응답한 대상" 아래의 표식이 지금 내 저널에 표시되는 표식과 일치하면 이 PC를 다시 페어링하세요. 그렇지 않으면 페어링하지 마세요.

windows.ui.somethingotherthanyourjournalansweredcompare = 내 저널이 아닌 다른 것이 응답했습니다

windows.ui.somethingyouwereaddingdidntfinishsavingadditagai = 추가하던 항목이 끝까지 저장되지 않았습니다. 다시 추가하세요.

windows.ui.sourcesetupisunfinished = 소스 설정을 마친 다음 다시 시도하세요.

windows.ui.startfromtoday = 오늘부터 시작

windows.ui.state = 상태

windows.ui.status = 상태

windows.ui.storage = 저장 공간

windows.ui.storagelocation = 저장 위치

windows.ui.storeappsallappsfromthemicrosoft = 스토어 앱(전체). Microsoft Store의 앱은 항목 하나를 함께 사용하므로, 이 항목을 제외하면 모두 제외됩니다

windows.ui.storedlocally = { $value } 로컬에 저장됨

windows.ui.storedonthispc = 이 PC에 저장됨

windows.ui.sync = 동기화

windows.ui.syncingtoyourjournal = 내 저널에 동기화하는 중…

windows.ui.takeoutphotos.action.addmissingparts = 빠진 분할 파일 추가…

windows.ui.takeoutphotos.action.addmoreparts = 분할 파일 더 추가…

windows.ui.takeoutphotos.action.cancel = 취소

windows.ui.takeoutphotos.action.cancelimport = 가져오기 취소

windows.ui.takeoutphotos.action.cancelscan = 스캔 취소

windows.ui.takeoutphotos.action.chooseanotherfolder = 다른 폴더 선택…

windows.ui.takeoutphotos.action.choosearchives = 분할 압축 파일 선택…

windows.ui.takeoutphotos.action.chooseexporttoresume = 재개할 내보내기 파일 선택…

windows.ui.takeoutphotos.action.choosefolder = 압축을 푼 폴더 선택…

windows.ui.takeoutphotos.action.close = 닫기

windows.ui.takeoutphotos.action.dismiss = 닫기

windows.ui.takeoutphotos.action.done = 완료

windows.ui.takeoutphotos.action.locateexport = 내보내기 파일 찾기…

windows.ui.takeoutphotos.action.openreview = 내 저널에서 검토

windows.ui.takeoutphotos.action.remove = 제거

windows.ui.takeoutphotos.action.removea11y = 선택 항목에서 { $name } 제거

windows.ui.takeoutphotos.action.rescantoresume = 다시 스캔하여 재개

windows.ui.takeoutphotos.action.scanagain = 다시 스캔

windows.ui.takeoutphotos.action.scanexport = 내보내기 파일 스캔

windows.ui.takeoutphotos.action.startfreshscan = 새 스캔 시작

windows.ui.takeoutphotos.action.stophere = 여기서 중지

windows.ui.takeoutphotos.action.tryagain = 다시 시도

windows.ui.takeoutphotos.action.viewinjournal = 내 저널에서 보기

windows.ui.takeoutphotos.availability.featuredisabled = 이 빌드에서는 Google 테이크아웃 사진 스캔이 아직 준비되지 않았습니다. 내보내기 파일은 원래 위치에 그대로 있으며 복사되지 않습니다.

windows.ui.takeoutphotos.availability.markunconfirmed = Google 테이크아웃 내보내기 파일을 스캔하기 전에 내 저널의 표식을 확인하세요. 확인할 때까지 아무것도 내 저널로 전송되지 않습니다.

windows.ui.takeoutphotos.availability.offline = 지금은 내 저널에 연결할 수 없습니다. 기억에 남는 사진 중 무엇을 가져올지 선택하려면 solstone 앱에 내 저널이 필요합니다. 연결된 다음 다시 시도하세요.

windows.ui.takeoutphotos.availability.serviceunavailable = 지금은 Google 테이크아웃 사진 스캔을 사용할 수 없습니다. 내보내기 파일은 원래 위치에 그대로 있으며 복사되지 않습니다.

windows.ui.takeoutphotos.availability.unpaired = Google 테이크아웃 사진을 가져오려면 저널을 연결하세요. 기억에 남는 사진 중 무엇을 가져올지는 내 저널이 선택합니다.

windows.ui.takeoutphotos.cancelconfirm.heading = 사진 가져오기를 중지하시겠습니까?

windows.ui.takeoutphotos.cancelconfirm.keepgoing = 계속 진행

windows.ui.takeoutphotos.cancelconfirm.matched = { $count ->
       *[other] 사진 { $display }장은 이미 내 저널에 있는 사진과 일치하여 연결된 상태로 유지됩니다.
    }

windows.ui.takeoutphotos.cancelconfirm.received = { $count ->
       *[other] 사진 { $display }장은 이미 내 저널에 도착했으며 그대로 유지됩니다. 내 저널에서 이 가져오기를 검토하거나 사진을 개별적으로 삭제할 수 있습니다.
    }

windows.ui.takeoutphotos.cancelconfirm.remaining = { $count ->
       *[other] 남은 사진 { $display }장은 가져오지 않습니다.
    }

windows.ui.takeoutphotos.cancelconfirm.stop = 사진 가져오기 중지

windows.ui.takeoutphotos.cancelconfirm.untouched = 내보내기 파일은 그대로 유지됩니다.

windows.ui.takeoutphotos.cancelled.bodynone = 내 저널에 아무것도 추가되지 않았습니다. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.cancelled.heading = 가져오기 취소됨

windows.ui.takeoutphotos.cancelled.nomore = 사진이 더 들어오지 않습니다. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.cancelled.received = { $count ->
       *[other] 이미 도착한 사진 { $display }장은 내 저널에 남습니다.
    }

windows.ui.takeoutphotos.cancelled.stoppedheading = 가져오기 중지됨

windows.ui.takeoutphotos.completed.availability = { $count ->
       *[other] 내 저널이 보관하는 사진은 내 저널이 설명을 마치면 해당 날짜에 표시됩니다.
    }

windows.ui.takeoutphotos.completed.localdups = { $count ->
       *[other] 이 내보내기 파일 안의 중복 사본 { $display }개를 로컬에서 하나로 합쳤습니다.
    }

windows.ui.takeoutphotos.completed.maincopyplain = 내보내기 파일은 기본 사본으로 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.completed.maincopyreceived = 내보내기 파일은 기본 사본으로 원래 위치에 그대로 있습니다. 내 저널에서 이 가져오기를 검토하거나 사진을 개별적으로 삭제할 수 있습니다.

windows.ui.takeoutphotos.completed.matched.allbody = { $count ->
       *[other] 선택된 사진 { $display }장 모두 이미 내 저널에 있는 사진과 일치하여, 사본을 더 추가하지 않고 연결했습니다.
    }

windows.ui.takeoutphotos.completed.matched.heading = Google 테이크아웃 사진이 일치했습니다

windows.ui.takeoutphotos.completed.matched.partialbody = { $count ->
       *[other] 선택된 사진 { $display }장은 이미 내 저널에 있는 사진과 일치하여, 사본을 더 추가하지 않고 연결했습니다.
    }

windows.ui.takeoutphotos.completed.otherleftout = { $count ->
       *[other] 선택된 다른 사진 { $display }장은 이전에 내 저널에서 제외되어 이번에도 들어오지 않았습니다.
    }

windows.ui.takeoutphotos.completed.othermatched = { $count ->
       *[other] 선택된 다른 사진 { $display }장은 이미 내 저널에 있는 사진과 일치하여, 사본을 더 추가하지 않고 연결했습니다.
    }

windows.ui.takeoutphotos.completed.othersuppressed = { $count ->
       *[other] 선택된 다른 사진 { $display }장은 이전에 내 저널에서 제거되어 이번에도 들어오지 않았습니다.
    }

windows.ui.takeoutphotos.completed.received.heading = Google 테이크아웃 사진을 받았습니다

windows.ui.takeoutphotos.completed.received.plain = { $count ->
       *[other] 사진 { $display }장이 내 저널에 도착했습니다.
    }

windows.ui.takeoutphotos.completed.received.single = { $count ->
       *[other] 사진 { $display }장이 내 저널에 도착했습니다({ $date }).
    }

windows.ui.takeoutphotos.completed.received.span = 사진 { $display }장이 내 저널에 도착했습니다({ $earliest }~{ $latest }).

windows.ui.takeoutphotos.completed.stayedout.allleftout = { $count ->
       *[other] 선택된 사진 { $display }장 모두 이전에 내 저널에서 제외되어 이번에도 들어오지 않았습니다.
    }

windows.ui.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
       *[other] 선택된 사진 { $display }장 모두 이전에 내 저널에서 제거되어 이번에도 들어오지 않았습니다.
    }

windows.ui.takeoutphotos.completed.stayedout.heading = 추가된 새 사진 없음

windows.ui.takeoutphotos.destination = 보낼 곳

windows.ui.takeoutphotos.details.leftoutreceipt = { $count ->
       *[other] 이전에 내 저널에서 제외된 사진 { $display }장(들어오지 않음)
    }

windows.ui.takeoutphotos.details.linked = { $count ->
       *[other] 이미 내 저널에 있는 사진과 일치한 사진 { $display }장(연결됨)
    }

windows.ui.takeoutphotos.details.localdups = { $count ->
       *[other] 내보내기 파일에서 하나로 합친 중복 사본 { $display }개
    }

windows.ui.takeoutphotos.details.otherleftout = { $count ->
       *[other] 제외된 다른 항목 { $display }개
    }

windows.ui.takeoutphotos.details.summary = 가져오기 세부 정보

windows.ui.takeoutphotos.details.suppressed = { $count ->
       *[other] 이전에 내 저널에서 제거된 사진 { $display }장(들어오지 않음)
    }

windows.ui.takeoutphotos.details.unreadable = { $count ->
       *[other] 읽을 수 없는 항목 { $display }개 건너뜀
    }

windows.ui.takeoutphotos.details.unsupported = { $count ->
       *[other] 지원되지 않는 형식의 사진 { $display }장 건너뜀
    }

windows.ui.takeoutphotos.discovery.a11y.scanphotos = { $name }의 사진 검토 및 스캔

windows.ui.takeoutphotos.discovery.action.scanphotos = 사진 스캔…

windows.ui.takeoutphotos.discovery.guarantee = 제자리에서 스캔합니다. 압축 파일 전체는 복사되지 않고 기억에 남는 사진만 들어오며, 내보내기 파일은 계속 기본 사본으로 남습니다.

windows.ui.takeoutphotos.discovery.kindphotos = Google Photos 내보내기 파일로 보임

windows.ui.takeoutphotos.discovery.kindphotosmixedexport = Google Photos 내보내기 파일로 보임 · 혼합 내보내기 파일

windows.ui.takeoutphotos.discovery.kindphotosmixedzip = Google Photos 내보내기 파일로 보임 · 혼합 ZIP

windows.ui.takeoutphotos.discovery.mixedcaveat = 이 내보내기 파일에 있는 다른 Google 테이크아웃 제품은 여기에서 가져오지 않습니다. 지원되는 다른 Google 테이크아웃 제품을 가져오려면 Google Photos를 뺀 별도의 내보내기를 요청하세요.

windows.ui.takeoutphotos.discovery.reasonphotos = ZIP 파일 목록이 Google Photos와 일치합니다.

windows.ui.takeoutphotos.discovery.reasonphotosgroup = { $count ->
       *[other] 분할 파일 { $display }개의 ZIP 파일 목록이 Google Photos와 일치합니다.
    }

windows.ui.takeoutphotos.empty.noeligible.body = solstone 앱이 이 내보내기 파일에서 확인 조건에 맞는 JPEG 또는 PNG 사진을 찾지 못했습니다. 내보내기 파일은 그대로 유지됩니다.

windows.ui.takeoutphotos.empty.noeligible.heading = 확인 조건에 맞는 사진 없음

windows.ui.takeoutphotos.empty.nomemorable.body = { $count ->
       *[other] 확인한 사진 { $display }장 중에 기억에 남는 사진이 없었습니다. 내보내기 파일은 그대로 유지됩니다.
    }

windows.ui.takeoutphotos.empty.nomemorable.heading = 가져올 기억에 남는 사진 없음

windows.ui.takeoutphotos.empty.nophotos.body = solstone 앱이 이 내보내기 파일에서 확인할 사진 파일을 찾지 못했습니다. 내보내기 파일은 그대로 유지됩니다.

windows.ui.takeoutphotos.empty.nophotos.heading = 확인할 사진을 찾을 수 없음

windows.ui.takeoutphotos.failed.archive.body = 분할 압축 파일이 하나 이상 손상되었거나 불완전해 보입니다. 해당 분할 파일을 다시 다운로드하거나 Google 테이크아웃에서 새 내보내기를 요청한 다음 다시 시도하세요. 복사된 것은 없습니다.

windows.ui.takeoutphotos.failed.archive.bodypartial = 분할 압축 파일이 하나 이상 손상되었거나 불완전해 보입니다. 해당 분할 파일을 다시 다운로드하거나 Google 테이크아웃에서 새 내보내기를 요청한 다음, 다시 스캔하여 남은 사진을 가져오세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.failed.archive.heading = 이 압축 파일을 읽지 못했습니다

windows.ui.takeoutphotos.failed.encrypted.body = solstone 앱은 비밀번호로 보호된 압축 파일을 스캔할 수 없습니다. 먼저 압축을 푼 다음 대신 그 폴더를 선택하세요. 복사된 것은 없습니다.

windows.ui.takeoutphotos.failed.encrypted.heading = 암호화된 압축 파일을 읽지 못했습니다

windows.ui.takeoutphotos.failed.folder.body = solstone 앱이 이 폴더를 끝까지 읽지 못했습니다. 바로 가기, 별칭, 클라우드에만 있는 자리 표시자 없이 읽을 수 있는 로컬 파일만 들어 있는지 확인한 다음 다시 시도하세요. 복사된 것은 없습니다.

windows.ui.takeoutphotos.failed.folder.bodypartial = solstone 앱이 이 폴더를 끝까지 읽지 못했습니다. 바로 가기, 별칭, 클라우드에만 있는 자리 표시자 없이 읽을 수 있는 로컬 파일만 들어 있는지 확인한 다음, 다시 스캔하여 남은 사진을 가져오세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.failed.folder.heading = 이 내보내기 폴더를 읽지 못했습니다

windows.ui.takeoutphotos.failed.generic.body = 가져오기가 끝나기 전에 문제가 발생했습니다. 내보내기 파일은 원래 위치에 그대로 있으며 복사되지 않습니다.

windows.ui.takeoutphotos.failed.generic.bodypartial = 가져오기가 끝나기 전에 문제가 발생했습니다. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.failed.generic.heading = Google 테이크아웃 사진 가져오기를 완료하지 못했습니다

windows.ui.takeoutphotos.failed.limit.body = 이 내보내기는 파일이나 데이터가 너무 많아 제자리에서 한 번에 가져올 수 없습니다. 번호가 붙은 분할 파일을 빼지 말고, Google 테이크아웃에서 범위를 좁힌 온전한 내보내기를 요청하세요. 복사된 것은 없습니다.

windows.ui.takeoutphotos.failed.limit.bodypartial = 이 내보내기는 제자리에서 한 번에 가져올 수 있는 한도를 초과했습니다. 번호가 붙은 분할 파일을 빼지 말고, Google 테이크아웃에서 범위를 좁힌 온전한 내보내기를 요청하세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.failed.limit.heading = 내보내기 파일이 너무 커서 한 번에 가져올 수 없습니다

windows.ui.takeoutphotos.failed.limittgz.body = 이 TGZ 내보내기 파일은 TGZ 가져오기 한도를 초과했습니다. 먼저 압축을 풀고 그 폴더를 선택하거나, Google 테이크아웃에서 ZIP 또는 범위를 좁힌 온전한 내보내기를 요청하세요. 복사된 것은 없습니다.

windows.ui.takeoutphotos.failed.limittgz.bodypartial = 이 TGZ 내보내기 파일은 TGZ 가져오기 한도를 초과했습니다. 남은 사진을 가져오려면 먼저 압축을 풀고 그 폴더를 선택하거나, Google 테이크아웃에서 ZIP 또는 범위를 좁힌 온전한 내보내기를 요청하세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.failed.limittgz.heading = 내보내기 파일이 너무 커서 TGZ로 가져올 수 없습니다

windows.ui.takeoutphotos.failed.space.body = 내 저널이 있는 곳의 공간을 확보한 다음 다시 시작하세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.failed.space.bodypartial = 내 저널이 있는 곳의 공간을 확보한 다음, 변경하지 않은 내보내기 파일을 다시 스캔하여 나머지를 가져오세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.failed.space.heading = 내 저널을 위한 공간이 부족합니다

windows.ui.takeoutphotos.heading = Google 테이크아웃 사진

windows.ui.takeoutphotos.how.b1 = solstone 앱은 ZIP 또는 TGZ 분할 파일이나 압축을 푼 내보내기 폴더에서 사진의 날짜, 위치, 즐겨찾기 여부, 그리고 스크린샷인지, 공유된 것인지, 휴지통에 있는지를 로컬에서 읽습니다.

windows.ui.takeoutphotos.how.b2 = 내 저널은 그 세부 정보만으로 기억에 남는 사진 중 어떤 사진이 내 하루하루에 어울리는지 선택합니다. 파일 경로, 파일 이름, 앨범 이름, 인물 목록은 이 PC에 남아 있습니다.

windows.ui.takeoutphotos.how.b3 = 확인하기 전에는 어떤 사진 이미지도 내 저널에 들어가지 않으며, 확인한 뒤에도 선택된 사진의 작은 사본만 들어옵니다.

windows.ui.takeoutphotos.how.b4 = 공유된 사진은 즐겨찾기로 표시한 것이 아니면 제외됩니다.

windows.ui.takeoutphotos.how.b5 = 이 버전은 JPEG 및 PNG 사진을 읽습니다. 동영상은 건너뛰며, HEIC 같은 다른 사진 형식은 건너뛰고 개수를 셉니다.

windows.ui.takeoutphotos.how.b6 = TGZ 압축 파일은 확인한 뒤 선택된 사진을 위해 로컬에서 한 번 더 읽어야 합니다.

windows.ui.takeoutphotos.how.b7 = 클라우드에만 있는 자리 표시자는 다운로드하지 않으며, 이 기능이 Google에 로그인하거나 저절로 내보내기 파일을 계속 확인하는 일은 절대 없습니다.

windows.ui.takeoutphotos.how.trigger = 스캔 방식

windows.ui.takeoutphotos.interrupted.changedheading = 일시 중지됨 · 내보내기 파일 변경됨

windows.ui.takeoutphotos.interrupted.changedscanbody = 스캔하는 동안 내보내기 파일이 변경되었으므로 새 스캔을 시작하세요. 내 저널에 들어간 것은 없습니다.

windows.ui.takeoutphotos.interrupted.changedtransferbody = 스캔한 뒤 내보내기 파일이 변경되었으므로, 남은 사진을 가져오려면 새 스캔을 시작하세요.

windows.ui.takeoutphotos.interrupted.errorbodyinplace = 이 가져오기가 끝나기 전에 중단되었습니다. 남은 사진을 가져오려면 변경하지 않은 내보내기 파일을 다시 스캔하고 다시 확인하세요.

windows.ui.takeoutphotos.interrupted.errorbodyrechoose = 이 가져오기가 끝나기 전에 중단되었습니다. 변경하지 않은 내보내기 파일을 다시 선택하여 다시 스캔하고, 남은 사진 가져오기를 확인하세요.

windows.ui.takeoutphotos.interrupted.journalerror.title = 가져오기 확인 필요

windows.ui.takeoutphotos.interrupted.missingbody = 드라이브를 다시 연결하거나 변경하지 않은 내보내기 파일을 찾아, 다시 스캔하고 나머지 가져오기를 마치세요.

windows.ui.takeoutphotos.interrupted.missingheading = 재개하지 못함 · 내보내기 파일을 찾을 수 없음

windows.ui.takeoutphotos.interrupted.offlineautobody = 이 실행이 만료되기 전에 내 저널이 다시 연결되면 자동으로 재개됩니다. 그렇지 않으면 변경하지 않은 내보내기 파일을 다시 스캔하여 마칠 수 있습니다.

windows.ui.takeoutphotos.interrupted.offlineautoheading = 일시 중지됨 · 내 저널을 기다리는 중

windows.ui.takeoutphotos.interrupted.offlinemanualheading = 일시 중지됨 · 내 저널에 연결할 수 없음

windows.ui.takeoutphotos.interrupted.offlinemanualinplacebody = 내 저널에 연결할 수 없었습니다. 다시 연결되면 변경하지 않은 내보내기 파일을 다시 스캔하고 다시 확인하여 남은 사진을 가져오세요.

windows.ui.takeoutphotos.interrupted.offlinemanualrechoosebody = 내 저널에 연결할 수 없었습니다. 다시 연결되면 변경하지 않은 내보내기 파일을 다시 선택하여 다시 스캔하고, 남은 사진 가져오기를 확인하세요.

windows.ui.takeoutphotos.interrupted.restartbodyinplace = { $count ->
       *[other] 가져올 사진이 { $display }장 남았습니다. 변경하지 않은 내보내기 파일을 다시 스캔하고 다시 확인하여 마저 가져오세요.
    }

windows.ui.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
       *[other] 가져올 사진이 { $display }장 남았습니다. 변경하지 않은 내보내기 파일을 다시 선택하여 다시 스캔하고, 남은 사진 가져오기를 확인하세요.
    }

windows.ui.takeoutphotos.interrupted.restartbodyunknown = 이전 가져오기가 완료되지 않았습니다. 변경하지 않은 내보내기 파일을 다시 선택하여 다시 스캔하고, 남은 사진 가져오기를 확인하세요.

windows.ui.takeoutphotos.interrupted.restartheadingcounts = { $count ->
       *[other] 선택된 사진 { $totalDisplay }장 중 { $doneDisplay }장에서 가져오기 일시 중지됨
    }

windows.ui.takeoutphotos.interrupted.restartheadingplain = 가져오기 일시 중지됨

windows.ui.takeoutphotos.interrupted.scanbody = 내 저널에 들어간 것은 없습니다. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.interrupted.scanheading = 스캔을 완료하지 못했습니다

windows.ui.takeoutphotos.issue.cloud.body = solstone 앱은 다운로드가 시작되지 않도록 클라우드에만 있는 자리 표시자를 열지 않습니다. 먼저 전체 내보내기 파일을 로컬에 다운로드한 다음 다시 선택하세요.

windows.ui.takeoutphotos.issue.cloud.heading = { $count ->
       *[other] 파일 { $display }개가 이 PC에 다운로드되어 있지 않습니다
    }

windows.ui.takeoutphotos.issue.gap.bodyplural = Google 테이크아웃은 사진과 그 날짜 파일을 서로 다른 분할 파일에 넣을 수 있습니다. 모든 분할 파일에서 사진과 날짜 파일이 짝이 맞도록, 스캔하기 전에 분할 파일 { $missing }번을 추가하세요.

windows.ui.takeoutphotos.issue.gap.bodysingular = Google 테이크아웃은 사진과 그 날짜 파일을 서로 다른 분할 파일에 넣을 수 있습니다. 모든 분할 파일에서 사진과 날짜 파일이 짝이 맞도록, 스캔하기 전에 분할 파일 { $missing }번을 추가하세요.

windows.ui.takeoutphotos.issue.gap.headingplural = 분할 파일 { $missing }번이 없습니다

windows.ui.takeoutphotos.issue.gap.headingsingular = 분할 파일 { $missing }번이 없습니다

windows.ui.takeoutphotos.issue.location.body = 바로 가기, 별칭 또는 네트워크 폴더가 아닌, 로컬 드라이브에 있는 파일이나 폴더를 선택하세요. 복사된 것은 없습니다.

windows.ui.takeoutphotos.issue.location.heading = 지원되지 않는 내보내기 파일 위치

windows.ui.takeoutphotos.issue.mixed.body = 하나의 Google 테이크아웃 내보내기에서 나온, 번호가 서로 다른 ZIP 또는 TGZ 분할 파일을 선택하세요.

windows.ui.takeoutphotos.issue.mixed.heading = 이 분할 파일들은 함께 스캔할 수 없습니다

windows.ui.takeoutphotos.issue.notphotos.body = solstone 앱이 선택한 항목에서 Google Photos 내보내기 파일을 찾지 못했습니다. 파일은 그대로 유지됩니다.

windows.ui.takeoutphotos.issue.notphotos.bodysuggested = Google Photos가 아니라 { $kind } 파일로 보입니다. 대신 "파일 선택…"으로 선택하세요.

windows.ui.takeoutphotos.issue.notphotos.heading = 여기에서 Google Photos를 찾을 수 없습니다

windows.ui.takeoutphotos.issue.pickerlimit.body = 분할 압축 파일은 한 번에 128개까지 선택할 수 있으므로, 앞서 선택한 분할 파일을 포함해 이 선택이 지워졌습니다. "분할 파일 더 추가…"를 사용해 모든 분할 파일을 한 번에 128개까지 나누어 다시 선택한 다음, 스캔을 한 번만 시작하세요. 이 한도 때문에 새 내보내기가 필요한 것은 아니며, 이전 가져오기와 일시 중지된 가져오기는 그대로 유지됩니다.

windows.ui.takeoutphotos.issue.pickerlimit.heading = 한 번에 선택한 분할 압축 파일이 너무 많습니다

windows.ui.takeoutphotos.issue.unreadable.body = solstone 앱이 이 로컬 내보내기 파일을 열지 못했습니다. 로컬 드라이브에 있는 읽을 수 있는 파일인지 확인한 다음 다시 시도하세요. 복사된 것은 없습니다.

windows.ui.takeoutphotos.issue.unreadable.heading = 선택한 항목을 읽지 못했습니다

windows.ui.takeoutphotos.picker.helper = 한 내보내기의 ZIP 또는 TGZ 분할 파일을 모두 선택하거나, 압축을 푼 Google 테이크아웃 폴더를 선택하세요.

windows.ui.takeoutphotos.preparing.archives = { $count ->
       *[other] 분할 압축 파일 { $display }개 선택됨({ $size })
    }

windows.ui.takeoutphotos.preparing.folder = 압축을 푼 내보내기 폴더: { $folder }

windows.ui.takeoutphotos.preparing.tgznote = TGZ 분할 파일은 처음부터 끝까지 차례로 읽습니다. 그래서 스캔할 때와 선택된 사진을 가져올 때 각각 한 번씩 로컬에서 압축 파일을 읽습니다.

windows.ui.takeoutphotos.preparing.unknowntotal = { $count ->
       *[other] 분할 파일 { $parts }번을 선택했습니다. Google 테이크아웃은 내보내기에 분할 파일이 몇 개인지 알려 주지 않으므로, 남은 분할 파일이 있으면 스캔하기 전에 추가하세요.
    }

windows.ui.takeoutphotos.prescan.disclosure = 내보내기 파일은 원래 위치에 그대로 있으며 계속 기본 사본으로 남습니다. solstone 앱은 압축 파일 전체를 절대 복사하지 않으며, 기억에 남는 사진만 작은 사본으로 들어옵니다. 큰 내보내기 파일은 로컬에서 읽는 데 시간이 걸릴 수 있습니다.

windows.ui.takeoutphotos.recap.leftout = { $count ->
       *[other] 선택된 사진 { $display }장은 이전에 내 저널에서 제외되어 이번에도 들어오지 않았습니다.
    }

windows.ui.takeoutphotos.recap.matched = { $count ->
       *[other] 선택된 사진 { $display }장은 이미 내 저널에 있는 사진과 일치하여 연결된 상태로 유지됩니다.
    }

windows.ui.takeoutphotos.recap.none = 아직 도착한 새 사진이 없습니다.

windows.ui.takeoutphotos.recap.received = { $count ->
       *[other] 사진 { $display }장은 이미 내 저널에 도착했으며 그대로 유지됩니다.
    }

windows.ui.takeoutphotos.recap.suppressed = { $count ->
       *[other] 선택된 사진 { $display }장은 이전에 내 저널에서 제거되어 이번에도 들어오지 않았습니다.
    }

windows.ui.takeoutphotos.review.body = 스캔이 끝났습니다. 항목이 들어오기 전에 내 저널에서 선택된 사진, 날짜 범위, 세부 정보를 검토하세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.review.bodyresuming = 변경하지 않은 내보내기 파일의 재스캔이 끝났습니다. 남은 사진을 가져오려면 내 저널에서 확인하세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

windows.ui.takeoutphotos.review.heading = 내 저널에서 검토할 준비가 됨

windows.ui.takeoutphotos.review.headingresuming = 내 저널에서 확인할 준비가 됨

windows.ui.takeoutphotos.scan.localdetail = 로컬에서 사진 세부 정보를 읽고 날짜를 맞추고 있습니다. 아직 가져온 사진은 없습니다.

windows.ui.takeoutphotos.scan.localheading = 내보내기 파일을 제자리에서 스캔하는 중…

windows.ui.takeoutphotos.scan.partcounter = 분할 파일 { $total }개 중 { $done }번째

windows.ui.takeoutphotos.scan.photoschecked = { $count ->
       *[other] 사진 { $display }장 확인함
    }

windows.ui.takeoutphotos.scan.photosfound = { $count ->
       *[other] 사진 { $display }장 찾음
    }

windows.ui.takeoutphotos.scan.selectingdetail = 내 저널이 그 세부 정보로 어떤 사진이 내 하루하루에 어울리는지 선택하고 있습니다. 아직 가져온 사진은 없습니다.

windows.ui.takeoutphotos.scan.selectingheading = 내 저널과 함께 기억에 남는 사진을 선택하는 중…

windows.ui.takeoutphotos.scan.unreadableskipped = { $count ->
       *[other] 읽을 수 없는 항목 { $display }개 건너뜀
    }

windows.ui.takeoutphotos.scan.unsupportedskipped = { $count ->
       *[other] 지원되지 않는 형식의 사진 { $display }장 건너뜀
    }

windows.ui.takeoutphotos.tile.attention = Google 테이크아웃 사진 · 이유를 보려면 가져오기 열기

windows.ui.takeoutphotos.tile.paused = Google 테이크아웃 사진

windows.ui.takeoutphotos.tile.review = Google 테이크아웃 사진 검토

windows.ui.takeoutphotos.tile.scanning = Google 테이크아웃 사진

windows.ui.takeoutphotos.tile.scanningword = 스캔 중

windows.ui.takeoutphotos.tile.sending = { $count ->
       *[other] Google 테이크아웃 사진 { $totalDisplay }장 중 { $doneDisplay }장
    }

windows.ui.takeoutphotos.transfer.arrived = { $count ->
       *[other] 사진 { $display }장이 내 저널에 도착했습니다.
    }

windows.ui.takeoutphotos.transfer.availability = 내 저널이 보관하는 사진은 내 저널이 설명을 마치면 해당 날짜에 표시됩니다.

windows.ui.takeoutphotos.transfer.heading = 선택된 사진 가져오는 중…

windows.ui.takeoutphotos.transfer.linked = { $count ->
       *[other] 사진 { $display }장은 이미 내 저널에 있는 사진과 일치하여, 사본을 더 추가하지 않고 연결했습니다.
    }

windows.ui.takeoutphotos.transfer.progressarrived = { $count ->
       *[other] 사진 { $totalDisplay }장 중 { $doneDisplay }장이 내 저널에 도착함
    }

windows.ui.takeoutphotos.transfer.progressfinished = { $count ->
       *[other] 선택된 사진 { $totalDisplay }장 중 { $doneDisplay }장 완료
    }

windows.ui.takeoutphotos.transfer.tgznote = TGZ 압축 파일에서 선택된 사진을 로컬로 읽고 있습니다.

windows.ui.takeoutphotos.transfer.unreadableskipped = { $count ->
       *[other] 스캔하는 동안 읽을 수 없는 항목 { $display }개를 건너뛰었습니다.
    }

windows.ui.takeoutphotos.transfer.unsupportedskipped = { $count ->
       *[other] 스캔하는 동안 지원되지 않는 형식의 사진 { $display }장을 건너뛰었습니다.
    }

windows.ui.takeoutphotos.unsupported.body = 제자리 Google 테이크아웃 스캔에서 사진을 선택하려면 내 저널을 업데이트해야 합니다. 내보내기 파일은 원래 위치에 그대로 있으며 복사되지 않습니다.

windows.ui.takeoutphotos.unsupported.heading = Google 테이크아웃 사진을 가져오려면 내 저널을 업데이트하세요

windows.ui.text = { $name }. { $value2 }

windows.ui.text3 = { $name }, { $name2 } · { $value3 } { $value4 }

windows.ui.text6 = { $status }: { $reason }

windows.ui.textcontent = 다른 페어링 링크가 도착했습니다. 사용하거나 닫으세요.

windows.ui.textcontent2 = 페어링 중…

windows.ui.textcontent4 = 단축키 지우기

windows.ui.textcontent5 = { $level }×

windows.ui.textfilestxt = 텍스트 파일(*.txt)

windows.ui.thatcomboisinusebyanother = 그 키 조합은 다른 앱에서 사용 중입니다. 다른 조합을 선택하세요.

windows.ui.thatdidnotfinish = 완료하지 못했습니다

windows.ui.thatfolderisntobsidianvault = 그 폴더는 Obsidian 보관함이 아니므로 아무것도 전송되지 않았습니다.

windows.ui.thatfoldersnamecant = 그 폴더의 이름은 내 저널에서 보관함 이름으로 사용할 수 없습니다. 폴더 이름을 바꾼 다음 다시 시도하세요.

windows.ui.thatpairinglinkisntonethe = solstone 앱이 읽을 수 없는 페어링 링크입니다. 내 저널에서 새 페어링 링크를 받아 다시 시도하세요.

windows.ui.thearg0folderisntonthispcanymore = { $arg0 } 폴더가 더 이상 이 PC에 없습니다.

windows.ui.thecopyisalreadygonesothisonlyclearsitfromhere = 사본은 이미 없으므로 여기에서만 지워집니다.

windows.ui.thecopyonthisdeviceismissing = 이 기기에 있던 사본을 찾을 수 없습니다

windows.ui.thedownloaddidnotfinish = { $leading }· 다운로드를 완료하지 못했습니다

windows.ui.thelast30days = 지난 30일

windows.ui.thelast6months = 지난 6개월

windows.ui.thelastcheckforupdatesfailed = { $leading }· 마지막 업데이트 확인에 실패했습니다

windows.ui.thelastyear = 지난 1년

windows.ui.thepairingwindowclosedgetanew = 페어링 시간이 끝났습니다. 내 저널에서 새 페어링 링크를 받은 다음 다시 시도하세요.

windows.ui.thereisntenoughroomonthisdevice = 이 기기에 공간이 부족합니다

windows.ui.theserulesareactivenowbutcouldn = 이 규칙은 지금 적용되고 있지만 저장하지 못했으므로, 다시 시작하면 유지되지 않을 수 있습니다.

windows.ui.thesolstoneappusesonemicrophoneat = solstone 앱은 한 번에 마이크 하나를 사용합니다. 사용할 마이크와 증폭 정도를 설정하세요.

windows.ui.thetopenabledmicrophoneisuseduse = 켜져 있는 마이크 중 맨 위의 마이크를 사용합니다. ↑ ↓ 버튼으로 순서를 설정하세요. 마이크를 사용할 수 없으면 solstone 앱이 그다음 마이크를 사용합니다.

windows.ui.theupdatecouldntbeinstalled = { $leading }· 업데이트를 설치하지 못했습니다

windows.ui.thisbuildcantupdateitself = 이 빌드는 자체적으로 업데이트할 수 없습니다

windows.ui.thisconnectioncouldnotbesavedtry = 이 연결을 저장하지 못했습니다. 다시 시도하거나 내 저널에서 받은 페어링 링크를 붙여넣으세요.

windows.ui.thisconnectioncouldnotfinishtryagain = 이 연결을 완료하지 못했습니다. 다시 시도하거나 내 저널에서 받은 새 페어링 링크를 붙여넣으세요.

windows.ui.thisconnectioncouldnotfinishtryagain2 = 이 연결을 완료하지 못했습니다. 다시 시도하세요.

windows.ui.thiscouldntbereadadditagain = 읽지 못했습니다. 다시 추가하세요

windows.ui.thisdevicecantconvertthisphoto = 이 기기에서 이 사진을 변환할 수 없습니다

windows.ui.thisdevicecouldntopenitssaved = 이 PC가 저장된 내 저널 연결을 열지 못했습니다. 전송 대기 중인 항목은 여전히 여기에 있습니다. 다시 연결하려면 다시 페어링하세요.

windows.ui.thisdeviceisnotpairedwithyourjournalimportswaith = 이 기기는 내 저널과 페어링되어 있지 않습니다. 가져오기 항목은 저널을 연결할 때까지 여기에서 대기합니다.

windows.ui.thisdeviceisntonanetwork = 이 PC가 네트워크에 연결되어 있지 않습니다. 페어링하려면 내 저널에 직접 연결해야 하므로, 내 저널과 같은 Wi-Fi에 연결한 다음 다시 시도하세요. solstone 앱이 받은 모든 것은 이 PC에 있으며, 다시 연결하면 동기화됩니다.

windows.ui.thisjournallinkisntvalid = 올바르지 않은 저널 링크입니다.

windows.ui.thislinkcouldnotbedismissedtry = 이 링크를 닫지 못했습니다. 다시 시도하세요.

windows.ui.thislinkcouldnotbeusedtry = 이 링크를 사용하지 못했습니다. 다시 시도하세요.

windows.ui.thislistappliestoactivitytoo = 이 목록은 활동에도 적용됩니다

windows.ui.thisonlytakesamoment = 잠깐이면 됩니다

windows.ui.thispc = 이 PC

windows.ui.thispccantconnecttoyour = 이 PC는 저장된 페어링으로 내 저널에 연결할 수 없습니다. 내 저널에서 새 페어링 링크를 받아 다시 페어링하세요.

windows.ui.thispccouldntworkoutyour = 이 PC가 내 저널의 표식을 알아내지 못해 비교할 것이 없습니다. 링크가 내 저널에서 온 것이 확실할 때만 계속하세요.

windows.ui.thisreadsthewindowtitleandmatches = 이 설정은 창 제목을 읽어 Edge와 Firefox의 시크릿 창을 찾아냅니다. 이 동작은 각각 영어로 설정된 Edge 153과 Firefox 156에서 확인했습니다. 브라우저 업데이트나 다른 언어로 제목이 달라질 수 있으며, 그러면 그 브라우저의 시크릿 창이 내 저널에 들어갈 수 있습니다. Chrome 153과 Brave 153은 제목에 시크릿 모드를 표시하지 않고 다른 브라우저는 찾아내지 않으므로, 이런 브라우저의 시크릿 창은 내 저널에 들어갑니다. 어떤 브라우저의 모든 창을 내 저널에서 제외하려면 아래의 제외한 앱에 그 브라우저를 추가하세요.

windows.ui.thisremovesthecopyonthisdevicesoitwontreachyourj = 이 기기에 있는 사본을 삭제하므로 내 저널에 전달되지 않습니다.

windows.ui.thisremovesthecopyonthisdeviceyourjournalmaystil = 이 기기에 있는 사본을 삭제합니다. 내 저널은 이미 가지고 있는 사본을 그래도 가져올 수 있습니다.

windows.ui.thissetuplinkcouldnotbeused = 이 설정 링크를 사용하지 못했습니다. 내 저널로 돌아가 새 링크를 받거나 여기에 페어링 링크를 붙여넣으세요.

windows.ui.thisstepcouldnotfinishtryagain = 이 단계를 완료하지 못했습니다. 다시 시도하세요.

windows.ui.thisstepcouldntfinishtryagain = 이 단계를 완료하지 못했습니다. 다시 시도하세요.

windows.ui.titlekeywords = 제목 키워드

windows.ui.titlekeywordtoexclude = 제외할 제목 키워드

windows.ui.toolargebring = 너무 커서 가져올 수 없음

windows.ui.trynow = 지금 시도

windows.ui.trynowarg0 = 지금 시도, { $arg0 }

windows.ui.tryopeningthelinkagain = 링크를 다시 열어 보세요.

windows.ui.turningoffstopsbringingchangeswhat = 이 소스를 끄면 변경 사항을 더 이상 가져오지 않습니다. 이미 내 저널에 있는 것은 그대로 남고, 대기 중인 것은 다시 켤 때까지 이 컴퓨터에 남아 있습니다.

windows.ui.turnitonanytime = 언제든 켤 수 있습니다.

windows.ui.turnoff = 끄기

windows.ui.turnon = { $accessiblename } 켜기

windows.ui.unavailable = 없음

windows.ui.unavailableword = 사용할 수 없음

windows.ui.unknown = 알 수 없음

windows.ui.unknownjournals = 알 수 없는 저널

windows.ui.untiliresume = 재개할 때까지

windows.ui.usethislink = 이 링크 사용

windows.ui.usevault = 이 보관함 사용

windows.ui.value15minutes = 15분

windows.ui.value1hour = 1시간

windows.ui.value30minutes = 30분

windows.ui.vaults = 보관함

windows.ui.vaultscomputer = 이 컴퓨터의 보관함

windows.ui.vaultwithnamealreadyjournal = 같은 이름의 보관함이 이미 내 저널에 있습니다

windows.ui.viewdetails = 자세히 보기

windows.ui.waiting = 대기 중

windows.ui.waitingforajournalupdateyourscreenshotswaitonthi = 저널 업데이트를 기다리고 있습니다. 스크린샷은 이 PC에서 대기합니다.

windows.ui.waitingforyouranswer = 답변 대기 중

windows.ui.waitingforyoutoconfirmyourjournalsmark = 내 저널의 표식 확인을 기다리는 중

windows.ui.waitingjournalupdate = 저널 업데이트 대기 중

windows.ui.waitingreachjournal = 내 저널 연결 대기 중

windows.ui.waitingsynccount = { $count ->
       *[other] { $count }개 동기화 대기 중
    }

windows.ui.waitingtogotoyourjournal = 내 저널로 전송 대기 중

windows.ui.waitingtogotoyourjournalx5d789db5 = 내 저널로 전송되기를 기다리고 있습니다.

windows.ui.waitingtosync = 동기화 대기 중

windows.ui.waitingword = 대기 중

windows.ui.whatanswered = 응답한 대상

windows.ui.whatiswaiting = 대기 중인 항목

windows.ui.whatsalreadyinyourjournalstayswhenyoupauseorturn = 이미 내 저널에 있는 것은 이 소스를 일시 중지하거나 꺼도 그대로 남습니다.

windows.ui.whatyousharestaysonthispc = 공유한 것은 내 기기에 있는 내 저널에 들어갈 때까지 이 PC에 남아 있습니다. 내 저널은 언제나 비공개이며, 오직 나만의 것입니다.

windows.ui.whatyouturnongoesintoyour = 켜 둔 것은 내 저널에 들어갑니다.

windows.ui.whilethisisonthesolstoneapptakesinsoundandallofi = 이 소스가 켜져 있는 동안 solstone 앱은 소리를 받으며, 그 모두가 내 저널에 들어갑니다.

windows.ui.whilethisisonthesolstoneapptakesinthescreenshots = 이 소스가 켜져 있는 동안 solstone 앱은 이 PC에서 찍은 스크린샷을 받으며, 내 저널은 각 스크린샷을 찍은 시각에 맞춰 분 단위로 보관합니다.

windows.ui.whilethisisonthesolstoneapptakesinwhatsonyourscr = 이 소스가 켜져 있는 동안 solstone 앱은 화면에 있는 것을 받으며, 그 모두가 내 저널에 들어갑니다.

windows.ui.windowsfromtheseappsneverreachyour = 이 앱의 창은 내 저널에 절대 들어가지 않습니다.

windows.ui.windowswhosetitlecontainsawordyou = 선택한 단어가 제목에 포함된 창은 내 저널에 절대 들어가지 않습니다.

windows.ui.withactivity = 활동 포함

windows.ui.withcomputersound = 컴퓨터 소리 포함

windows.ui.yesterday = 어제

windows.ui.youcanturneachsourceonor = 각 소스는 소스 화면에서 켜거나 끌 수 있습니다.

windows.ui.youchoosewhichsourcesareon = 켤 소스는 직접 선택합니다.

windows.ui.youllseehowmanyscreenshotstherearebeforeanycomei = 스크린샷이 들어오기 전에 몇 장이 있는지 볼 수 있습니다.

windows.ui.yourjournal = 내 · 저널

windows.ui.yourjournalcanttakethiskindoffile = 내 저널은 이런 종류의 파일을 받을 수 없습니다

windows.ui.yourjournalcouldntacceptthis = 내 저널이 이 항목을 받지 못했습니다. 내 저널을 확인하거나, 이 항목을 제거한 다음 다시 가져와 보세요.

windows.ui.yourjournaldoesntsupportthismove = 내 저널은 아직 이렇게 옮기는 것을 지원하지 않습니다. 전송 대기 중인 항목은 이 PC에 남아 있습니다. 내 저널을 업데이트한 다음 다시 시도하세요.

windows.ui.yourjournalneedsanewlink = 내 저널에 새 링크가 필요합니다

windows.ui.yourjournalnotsetupyet = 내 저널, 아직 설정되지 않음

windows.ui.yourjournalopenedbutsetupprogresscould = 내 저널을 열었지만 설정 진행 상황을 저장하지 못했습니다. 다시 시도하세요.

windows.ui.yourjournalshowsthissamemarkbeside = 내 저널의 페어링 링크 옆에 이와 똑같은 표식이 표시됩니다. 정확히 일치해야 합니다.

windows.ui.yourjournalsmarkunavailablerightnow = 내 저널의 표식, 지금은 사용할 수 없음

windows.ui.yourjournalstoppedacceptingthisdeviceimportswait = 내 저널이 더 이상 이 기기의 연결을 허용하지 않습니다. 전송 대기 중인 것은 다시 페어링할 때까지 여기에 남습니다.

windows.ui.yourshortcut = 내 단축키

windows.ui.yousaidthismarkdoesntmatch = 이 표식이 내 저널에 표시된 표식과 일치하지 않는다고 답했으므로 이 PC는 페어링되지 않았습니다. 잘못된 링크를 붙여넣었거나 무언가 잘못되었을 수 있습니다. 내 저널에서 받은 새 링크를 붙여넣거나 support@solstone.app으로 이메일을 보내세요. sol pbc가 돕겠습니다.

windows.updates.lastcheckedunknown = 마지막 확인 시각을 알 수 없음

windows.window.exitfullscreen = 전체 화면 종료

windows.folders.software.confirmaction = 가져오기

windows.reopen.page = 이 페이지를 열 수 없습니다

windows.reopen.check = 내 저널이 실행 중인지 확인하세요. 내 저널이 다른 컴퓨터에 있으면 두 컴퓨터가 모두 온라인 상태인지 확인하세요.

windows.reopen.again = 이 페이지를 다시 열려면 다시 시도하세요.

windows.reopen.hide = 세부 정보 숨기기

windows.reopen.timeout = 페이지가 제시간에 응답하지 않았습니다.

windows.reopen.unverified = 페이지가 표시할 준비가 되었는지 확인하지 못했습니다.

windows.reopen.closed = 페이지가 다시 열리기 전에 또 닫혔습니다.

windows.reopen.preview = windows가 페이지의 새 미리보기를 표시하지 못했습니다.

windows.folders.software.confirmbody = 패키지 안에서 선택한 종류와 범위에 맞는 것은 모두 내 저널로 들어갑니다. 파일이 수천 개에 이를 수 있으며, 나중에 이 옵션을 꺼도 그 파일들은 내 저널에 그대로 남습니다.

windows.folders.software.confirmtitle = 소프트웨어 패키지를 가져오시겠습니까?

windows.folders.software.heading = 소프트웨어 패키지

windows.folders.software.leftout = 제외된 소프트웨어 패키지

windows.folders.software.offnote = 툴킷, 코드 라이브러리, 빌드 결과물은 대개 직접 만든 것이 아니므로, 이 옵션을 켜지 않으면 들어오지 않습니다.

windows.folders.software.onnote = 툴킷, 코드 라이브러리, 빌드 결과물도 들어오지만, 선택한 종류와 범위에 맞는 것만 들어옵니다.

windows.folders.software.showall = { $count }개 모두 보기

windows.folders.software.staysnote = 이미 내 저널에 있는 것은 그대로 남습니다.

windows.folders.software.toggle = 소프트웨어 패키지 가져오기

windows.ui.nothingwaitingtosync = 동기화 대기 중인 항목 없음

windows.glow.guide.desktop.body.micdenied = 마이크 접근이 꺼져 있어 glow가 입력 모드로 열립니다. 입력하는 내용은 곧바로 내 저널에 들어갑니다.
