windows.about.app = ứng dụng windows

windows.about.dayago = { $count ->
   *[other] { $count } ngày trước
}

windows.about.hourago = { $count ->
   *[other] { $count } giờ trước
}

windows.about.journal = journal

windows.about.justnow = vừa xong

windows.about.lastseen = { $line } · kết nối lần cuối { $age }

windows.about.line0 = { $label } { $version }

windows.about.line1 = { $label } { $version } ({ $build })

windows.about.line2 = { $label } { $version } · { $platform }

windows.about.line3 = { $label } { $version } ({ $build }) · { $platform }

windows.about.line4 = { $label } { $version } · { $arch }

windows.about.line5 = { $label } { $version } ({ $build }) · { $arch }

windows.about.line6 = { $label } { $version } · { $platform } · { $arch }

windows.about.line7 = { $label } { $version } ({ $build }) · { $platform } · { $arch }

windows.about.minuteago = { $count ->
   *[other] { $count } phút trước
}

windows.about.unknown = không rõ phiên bản nhật ký

windows.addmore.browseall = xem mọi trình nhập trong nhật ký của bạn

windows.addmore.browsealldesc = ứng dụng nhật ký, blog, trò chuyện AI, ghi chú và cơ thể

windows.addmore.choosefiles = chọn tệp trên PC này

windows.addmore.choosefilesdesc = PDF, âm thanh, hình ảnh hoặc bản xuất từ ứng dụng

windows.addmore.devicesunavailable = lúc này không tải được danh sách thiết bị khác đang dùng các nguồn này.

windows.addmore.empty = không có gì khớp với "{ $query }".

windows.addmore.guide = hướng dẫn

windows.addmore.includesfamily = gồm { $member }

windows.addmore.loadingnote = đang kiểm tra nhật ký của bạn…

windows.addmore.localaudiodesc = micrô và âm thanh máy tính

windows.addmore.localbrowsersdesc = các trang trên những trang web bạn cho phép trong trình duyệt

windows.addmore.localclaudecodedesc = những gì bạn gõ trong Claude Code, câu trả lời trước đó và câu trả lời cuối của mỗi phiên

windows.addmore.localcodexdesc = những gì bạn gõ trong Codex, câu trả lời trước đó và câu trả lời cuối của mỗi phiên

windows.addmore.localfoldersdesc = ghi chú, tài liệu và ảnh từ các thư mục đã chọn

windows.addmore.localobsidiandesc = ghi chú markdown từ vault trên máy

windows.addmore.localscreendesc = màn hình và hoạt động ứng dụng

windows.addmore.localscreenshotsdesc = ảnh chụp màn hình lưu trên PC này

windows.addmore.needsjournal = cần nhật ký

windows.addmore.offlinenote = hiện không kết nối được tới nhật ký của bạn. nguồn trên PC này và nhập tệp vẫn hoạt động.

windows.addmore.openfailed = lúc này không mở được nhật ký của bạn. thử lại.

windows.addmore.openimports = mở bản nhập trong nhật ký của bạn

windows.addmore.opensources = mở phần nguồn trong nhật ký của bạn

windows.addmore.refusednote = nhật ký của bạn ngừng chấp nhận PC này. ghép nối lại để xem nguồn đã kết nối, trình nhập ứng dụng và nguồn trên thiết bị khác của bạn.

windows.addmore.searcharia = tìm nguồn, ứng dụng và bản nhập

windows.addmore.searchclear = xóa tìm kiếm

windows.addmore.searchplaceholder = tìm nguồn, ứng dụng hoặc bản xuất

windows.addmore.sectionimports = nhập từ ứng dụng khác

windows.addmore.sectionlocal = trên PC này

windows.addmore.sectionlocalactive = đã có trên PC này

windows.addmore.sectionotherdevices = có trên thiết bị khác của bạn

windows.addmore.sectionsyncs = kết nối tới nhật ký của bạn

windows.addmore.setup = thiết lập

windows.addmore.unpairednote = kết nối nhật ký để xem nguồn đã kết nối, trình nhập ứng dụng và nguồn trên thiết bị khác của bạn.

windows.addmore.unsupportednote = cập nhật nhật ký của bạn để xem nguồn và trình nhập tại đây.

windows.addmore.usedon = đang dùng trên { $devices }

windows.agents.automationwarning = chỉ dùng mục này cho các phiên bạn tự gõ vào. tránh dùng nếu một công cụ khác điều khiển hoặc bọc { $agent } tại đây, vì đầu vào tự động trông giống đầu vào của bạn.

windows.agents.checking = đang kiểm tra phiên…

windows.agents.checkingdetail = đang kiểm tra các phiên { $agent } của bạn…

windows.agents.choicehelper = với "giữ bật", lịch sử hiện có đi vào nhật ký của bạn và nguồn vẫn bật cho các phiên mới. với "nhập một lần", bạn đưa lịch sử hiện có vào một lần và nguồn vẫn tắt.

windows.agents.claudecodebreath = ứng dụng solstone nhận những gì bạn gõ trong Claude Code kèm câu trả lời trước đó, và câu trả lời cuối của mỗi phiên sau khi phiên yên lặng 30 phút. tất cả đi vào nhật ký của bạn. đầu ra công cụ và các phiên không tương tác hoặc SDK không được đưa vào. các câu lệnh cũ hơn bản chép lời Claude Code đang giữ sẽ vào mà không có câu trả lời.

windows.agents.codexbreath = ứng dụng solstone nhận những gì bạn gõ trong Codex kèm câu trả lời trước đó, và câu trả lời cuối của mỗi phiên sau khi phiên yên lặng 30 phút. tất cả đi vào nhật ký của bạn. đầu ra công cụ và các phiên không tương tác hoặc SDK không được đưa vào.

windows.agents.importing = đang nhập lịch sử…

windows.agents.importingdetail = đang nhập lịch sử { $agent } của bạn…

windows.agents.importonce = nhập một lần

windows.agents.keepon = giữ bật

windows.agents.paused = đã tạm dừng trong lúc ứng dụng solstone đang tạm dừng.

windows.agents.staysinjournal = những gì đã có trong nhật ký của bạn vẫn ở đó nếu bạn tắt mục này.

windows.agents.trouble = gặp sự cố với các phiên { $agent } của bạn. kiểm tra xem log phiên { $agent } có đọc được không và nhật ký của bạn có kết nối được và đã cập nhật chưa, rồi thử lại.

windows.agents.troublesub = không hoàn tất được

windows.agents.turnoff = tắt

windows.agents.waiting = { $count ->
   *[other] { $display } đang chờ đồng bộ
}

windows.audio.enablemics = bật lại micrô

windows.audio.micfaultdetail = việc tiếp nhận micrô đã dừng sau khi thử lại. kiểm tra kết nối micrô, rồi khởi động lại việc tiếp nhận.

windows.audio.micfaulttile = việc tiếp nhận micrô đã dừng.

windows.audio.micsdisabled = mọi micrô đang tắt.

windows.audio.soundfaultdetail = việc tiếp nhận âm thanh máy tính đã dừng sau khi thử lại. kiểm tra đầu ra âm thanh, rồi khởi động lại việc tiếp nhận.

windows.audio.soundfaulttile = việc tiếp nhận âm thanh máy tính đã dừng.

windows.browser.discarded = đã bỏ

windows.browser.reopenfailed = đã thử lại nhưng vẫn không đọc được trang trình duyệt trên PC này.

windows.browser.storagefailed = không đọc được trang trình duyệt trên PC này. chưa có gì bị gỡ.

windows.dashboardlock.heading = khóa trang tổng quan

windows.dashboardlock.locked = trang tổng quan của nhật ký đã khóa

windows.dashboardlock.on = đang bật cho cửa sổ nhật ký trong ứng dụng solstone trên PC này. các trang mở trong trình duyệt chỉ khóa nếu bạn cũng đặt mã PIN nhật ký.

windows.dashboardlock.options = mở cài đặt thiết bị

windows.dashboardlock.paused = khóa trang tổng quan đang bật, nhưng hiện chưa thiết lập Windows Hello nên ứng dụng không khóa được trang tổng quan. mã PIN nhật ký vẫn khóa được nếu bạn đã đặt. thiết lập Windows Hello trong Cài đặt, mục Tùy chọn đăng nhập, hoặc tắt khóa trang tổng quan tại đây.

windows.dashboardlock.pausedunavailable = khóa trang tổng quan đang bật, nhưng mở khóa thiết bị hiện không có sẵn trên PC này nên ứng dụng này không khóa được trang tổng quan của bạn. mã PIN nhật ký vẫn khóa được. đặt mã PIN trong cài đặt nhật ký nếu bạn chưa có, hoặc tắt khóa trang tổng quan tại đây.

windows.dashboardlock.pin = dùng mã PIN nhật ký

windows.dashboardlock.reason = mở khóa trang tổng quan của nhật ký

windows.dashboardlock.retry = mở khóa không hoàn tất. thử lại.

windows.dashboardlock.setup = thiết lập Windows Hello trong tùy chọn đăng nhập windows để dùng tính năng mở khóa thiết bị tại đây. bạn cũng có thể đặt mã PIN nhật ký trong cài đặt nhật ký của bạn.

windows.dashboardlock.toggle = mở khóa bằng Windows Hello

windows.dashboardlock.turnoff = tắt khóa trang tổng quan

windows.dashboardlock.unavailable = Windows Hello không có sẵn trên PC này. để khóa trang tổng quan, đặt mã PIN nhật ký trong cài đặt nhật ký của bạn.

windows.desktop.shared.about.journalunknown = không rõ phiên bản nhật ký

windows.desktop.shared.about.opensourcelocalfirst = mã nguồn mở, ưu tiên trên máy của bạn.

windows.desktop.shared.about.pendingsettingstab = nhật ký

windows.desktop.shared.about.setupwelcomebody1 = ứng dụng solstone nhận những gì bạn chia sẻ với ứng dụng, và tất cả đi vào nhật ký của bạn.

windows.desktop.shared.about.textcontent = sao chép

windows.desktop.shared.about.textcontent2 = không sao chép được. chọn văn bản rồi sao chép.

windows.desktop.shared.app.aboutsolstone = giới thiệu về solstone

windows.desktop.shared.app.emptytext = chưa có

windows.desktop.shared.app.frontendorigin = cài đặt

windows.desktop.shared.app.justnow = vừa xong

windows.desktop.shared.app.microphonemodeoff = đang tắt

windows.desktop.shared.app.notpaired = chưa ghép nối

windows.desktop.shared.app.offlinetitle = không kết nối được tới nhật ký của bạn

windows.desktop.shared.app.settingsdiagnosticson = đang bật

windows.desktop.shared.app.sourcestitle = nguồn

windows.desktop.shared.copy.audiosourcesystem = âm thanh hệ thống

windows.desktop.shared.copy.checkagain = kiểm tra lại

windows.desktop.shared.copy.choosedevice = chọn thiết bị

windows.desktop.shared.copy.decidingtitle = đang lưu lựa chọn của bạn

windows.desktop.shared.copy.decisionrefusedbody = nhật ký của bạn không áp dụng được lựa chọn này. kết nối hiện tại vẫn hoạt động.

windows.desktop.shared.copy.decisionrefusedtitle = lựa chọn cần bạn xem

windows.desktop.shared.copy.decisionunknownbody = nhật ký của bạn chưa xác nhận kết quả.

windows.desktop.shared.copy.decisionunknowntitle = đang kiểm tra lựa chọn của bạn

windows.desktop.shared.copy.deferchoice = để sau

windows.desktop.shared.copy.journalmarkconfirmbutton = đúng, đây là nhật ký của tôi

windows.desktop.shared.copy.journalmarkconfirmquestion = có khớp với nhật ký của bạn không?

windows.desktop.shared.copy.journalmarkmismatchbutton = không khớp

windows.desktop.shared.copy.journalmarkunverifiedcancelbutton = dừng ghép nối

windows.desktop.shared.copy.journalmarkunverifiedcontinuebutton = vẫn tiếp tục

windows.desktop.shared.copy.journalmarkunverifiedtitle = không xác minh được

windows.desktop.shared.copy.keepboth = giữ cả hai

windows.desktop.shared.copy.listunavailablebody = không tải được danh sách thiết bị trong nhật ký của bạn. thử lại khi kết nối được tới nhật ký của bạn.

windows.desktop.shared.copy.listunavailabletitle = thiết bị không có sẵn

windows.desktop.shared.copy.offlinebody = mọi thứ đang chờ gửi vẫn ở trên PC này. thử lại khi kết nối được tới nhật ký của bạn.

windows.desktop.shared.copy.pickerempty = không có thiết bị đã ghép nối nào khác

windows.desktop.shared.copy.replaceconfirmbody = PC này tiếp quản tên và lịch sử của thiết bị đã chọn trong nhật ký của bạn. thiết bị đã chọn sẽ mất quyền truy cập vào nhật ký của bạn.

windows.desktop.shared.copy.replaceconfirmtitle = thay thế "{ $selecteddevicelabel }"?

windows.desktop.shared.copy.replaceconfirmtitlefallback = thay thế thiết bị đã chọn?

windows.desktop.shared.copy.replacedevice = thay thế thiết bị

windows.desktop.shared.copy.replaceofferbody = bạn có thể giữ cả hai, hoặc chọn thiết bị để thiết bị này thay thế.

windows.desktop.shared.copy.replaceoffertitle = thiết bị này có thay thế một trong các thiết bị của bạn không?

windows.desktop.shared.copy.settingsjournalopen = mở nhật ký

windows.desktop.shared.copy.settingslogexportsave = lưu bản sao…

windows.desktop.shared.copy.settingslogexporttitle = log gần đây

windows.desktop.shared.copy.settingstabattentiona11y = cần bạn xem

windows.desktop.shared.copy.settingstabupdatesdonea11y = solstone đã là bản mới nhất

windows.desktop.shared.copy.setupapplabel = ứng dụng solstone

windows.desktop.shared.copy.setupback = quay lại

windows.desktop.shared.copy.setupconnectedtoyourjournal = đã kết nối tới nhật ký của bạn

windows.desktop.shared.copy.setupcontinue = tiếp tục

windows.desktop.shared.copy.setupjournalcardheading = nhật ký của bạn

windows.desktop.shared.copy.setupmicrophoneheadline = chia sẻ cuộc trò chuyện của bạn

windows.desktop.shared.copy.setupopenyourjournal = mở nhật ký của bạn

windows.desktop.shared.copy.setupscreenframecaption = màn hình của bạn, vừa rồi

windows.desktop.shared.copy.setupwelcomebody2 = nhật ký của bạn luôn riêng tư, chỉ là của bạn.

windows.desktop.shared.copy.setupwindowtitle = thiết lập solstone

windows.desktop.shared.copy.sourcesbrowserconnectednow = đang bật

windows.desktop.shared.copy.sourcesbrowserdiscard = bỏ các trang không vào được nhật ký của bạn

windows.desktop.shared.copy.sourcesbrowserdiscardcommit = bỏ các trang

windows.desktop.shared.copy.sourcesbrowserdiscardconfirm = các trang trình duyệt không vào được nhật ký của bạn, kể cả khi đã kết nối, sẽ bị xóa khỏi PC này.

windows.desktop.shared.copy.sourcesbrowserheld = hiện không nhận trang trình duyệt mới.

windows.desktop.shared.copy.sourcesbrowserpages = trang trình duyệt

windows.desktop.shared.copy.storageunavailablebody = PC này không đọc được kết nối đã lưu. mọi thứ đang chờ gửi chưa bị gỡ.

windows.desktop.shared.copy.storageunavailabletitle = không dùng được kết nối đã lưu

windows.desktop.shared.copy.targetmissingbody = thiết bị đó không còn trong danh sách của nhật ký. chọn thiết bị khác, hoặc giữ cả hai.

windows.desktop.shared.copy.targetmissingtitle = thiết bị không còn nữa

windows.desktop.shared.copy.technicaldetails = chi tiết kỹ thuật

windows.desktop.shared.copy.text = { $value } · { $value2 }

windows.desktop.shared.copy.tryagain = thử lại

windows.desktop.shared.settings.add = thêm

windows.desktop.shared.settings.excludedapps = ứng dụng không đưa vào

windows.desktop.shared.settings.gethelp = nhận trợ giúp

windows.desktop.shared.settings.help = trợ giúp

windows.desktop.shared.settings.reportaproblem = báo sự cố

windows.desktop.shared.settings.textcontent = thử lại

windows.desktop.shared.settings.updates = cập nhật

windows.desktop.shared.settings.windowtitles = tiêu đề cửa sổ

windows.desktop.shared.setup.cancel = hủy

windows.desktop.shared.setup.pair = ghép nối

windows.desktop.shared.setup.startatlogin = khởi động cùng máy

windows.desktop.shared.setup.wizardpausefailure = tạm dừng

windows.desktop.shared.setup.wizardpausefailure2 = tiếp tục

windows.desktop.shared.updates.automaticupdates = cập nhật tự động

windows.desktop.shared.updates.checkforupdatesautomatically = tự động kiểm tra cập nhật

windows.desktop.shared.updates.checknow = kiểm tra ngay

windows.desktop.shared.updates.dismiss = bỏ qua

windows.desktop.shared.updates.download = tải xuống

windows.desktop.shared.updates.downloadupdatesinthebackground = tải xuống bản cập nhật trong nền

windows.desktop.shared.updates.everyday = hàng ngày

windows.desktop.shared.updates.everymonth = hàng tháng

windows.desktop.shared.updates.everyweek = hàng tuần

windows.desktop.shared.updates.howoften = tần suất

windows.desktop.shared.updates.nevercheckedforupdates = chưa bao giờ kiểm tra cập nhật

windows.desktop.shared.updates.textcontent = đọc ghi chú đầy đủ trực tuyến

windows.desktop.shared.updates.whatsnew = có gì mới

windows.exclusions.activity = { $count ->
   *[other] đã giữ { $display } khung hình ngoài nhật ký của bạn trong phiên này
}

windows.exclusions.redactedcount = { $count ->
   *[other] thêm { $display } khung hình đã vào nhật ký của bạn, trong đó cửa sổ không đưa vào đã được che đen
}

windows.export.savingfromjournal = đang lưu bản sao từ nhật ký của bạn.

windows.folders.addfolder = thêm thư mục

windows.folders.addfolderplus = + thêm thư mục

windows.folders.allfolders = tất cả thư mục

windows.folders.alreadyadded = đã thêm { $folder } rồi.

windows.folders.back = thư mục

windows.folders.backfillstatus = những ngày cũ hơn được xử lý sau những ngày gần đây. xem tiến độ ở mục trạng thái trong nhật ký của bạn.

windows.folders.bringinmany = đưa vào { $count } mục

windows.folders.bringinolder = đưa tệp cũ hơn vào

windows.folders.bringinone = đưa vào 1 mục

windows.folders.cantreadmany = không đọc được { $count } tệp.

windows.folders.cantreadone = không đọc được 1 tệp.

windows.folders.checkingfolder = đang kiểm tra thư mục này…

windows.folders.chooseatleastone = chọn ít nhất một loại để đưa vào.

windows.folders.cloud.confirmaction = tải xuống tệp chỉ có trên mạng

windows.folders.cloud.confirmbody = bật mục này sẽ tải xuống các tệp mà nội dung có thể đi vào, để các tệp đó vào nhật ký của bạn. khi nhật ký của bạn đã nhận tệp, ứng dụng solstone sẽ yêu cầu windows gỡ bản đã tải để lấy lại dung lượng nếu tệp không đổi. các tệp bạn đã có hoặc chọn giữ trên PC này vẫn nằm nguyên đó, và việc tải xuống tạm dừng trên kết nối có giới hạn dữ liệu và khi Trình tiết kiệm pin đang bật.

windows.folders.cloud.confirmsize = cần tải xuống khoảng { $size }.

windows.folders.cloud.confirmtitle = tải xuống tệp chỉ có trên mạng?

windows.folders.cloud.downloadingmany = { $count } tệp chỉ có trên mạng đang chờ tải xuống.

windows.folders.cloud.downloadingone = 1 tệp chỉ có trên mạng đang chờ tải xuống.

windows.folders.cloud.heading = tệp chỉ có trên mạng

windows.folders.cloud.offnote = tệp chỉ có trên mạng vẫn nằm trên đám mây cho đến khi bạn mở trên PC này hoặc bật mục này. những tệp do loại hoặc kích thước mà chỉ đi vào dưới dạng thông tin chi tiết thì vẫn vào mà không cần tải xuống.

windows.folders.cloud.onnote = chỉ những tệp mà nội dung có thể đi vào mới được tải xuống. khi nhật ký của bạn đã nhận tệp, ứng dụng solstone sẽ yêu cầu windows gỡ bản đã tải để lấy lại dung lượng nếu tệp không đổi. việc tải xuống tạm dừng trên kết nối có giới hạn dữ liệu và khi Trình tiết kiệm pin đang bật.

windows.folders.cloud.pausedbatterymany = { $count } tệp chỉ có trên mạng đang chờ. việc tải xuống tạm dừng khi Trình tiết kiệm pin đang bật.

windows.folders.cloud.pausedbatteryone = 1 tệp chỉ có trên mạng đang chờ. việc tải xuống tạm dừng khi Trình tiết kiệm pin đang bật.

windows.folders.cloud.pausedmeteredmany = { $count } tệp chỉ có trên mạng đang chờ. việc tải xuống tạm dừng trên kết nối có giới hạn dữ liệu.

windows.folders.cloud.pausedmeteredone = 1 tệp chỉ có trên mạng đang chờ. việc tải xuống tạm dừng trên kết nối có giới hạn dữ liệu.

windows.folders.cloud.pausedofflinemany = { $count } tệp chỉ có trên mạng đang chờ cho đến khi PC này trực tuyến và đã kết nối tới nhật ký của bạn.

windows.folders.cloud.pausedofflineone = 1 tệp chỉ có trên mạng đang chờ cho đến khi PC này trực tuyến và đã kết nối tới nhật ký của bạn.

windows.folders.cloud.previewoffmany = còn { $count } tệp chỉ có trên mạng ({ $size }) và sẽ không vào nhật ký trừ khi bạn mở trên PC này hoặc cho phép tải xuống.

windows.folders.cloud.previewoffone = còn 1 tệp chỉ có trên mạng ({ $size }) và sẽ không vào nhật ký trừ khi bạn mở trên PC này hoặc cho phép tải xuống.

windows.folders.cloud.previewonmany = { $count } tệp trong số này sẽ tải xuống PC này trước ({ $size }).

windows.folders.cloud.previewonone = 1 tệp trong số này sẽ tải xuống PC này trước ({ $size }).

windows.folders.cloud.toggle = tải xuống tệp chỉ có trên mạng

windows.folders.cloud.waitingoffmany = { $count } tệp chỉ có trên mạng nên chưa vào được.

windows.folders.cloud.waitingoffone = 1 tệp chỉ có trên mạng nên chưa vào được.

windows.folders.estdaysmany = { $count } ngày

windows.folders.estdaysone = 1 ngày

windows.folders.estgloss = các tệp thay đổi trong vòng 5 phút dùng chung một đoạn. tệp chỉ có thông tin chi tiết không tốn lượt suy nghĩ.

windows.folders.estheading = khối lượng công việc ước tính trong nhật ký của bạn

windows.folders.estoffline = không có ước tính khi nhật ký của bạn ngoại tuyến. bạn vẫn có thể xác nhận và tệp sẽ chờ trên PC này.

windows.folders.estsegmentsmany = ~{ $count } đoạn

windows.folders.estsegmentsone = ~1 đoạn

windows.folders.estthoughtsmany = ~{ $count } lượt suy nghĩ

windows.folders.estthoughtsone = ~1 lượt suy nghĩ

windows.folders.estunpaired = kết nối nhật ký để xem ước tính. bạn vẫn có thể xác nhận và tệp sẽ chờ trên PC này.

windows.folders.estvalues = { $segments } · { $days } · { $thoughts }

windows.folders.facetheading = khía cạnh (không bắt buộc)

windows.folders.facethelpactive = các đoạn mới từ thư mục này sẽ xếp vào { $facet }.

windows.folders.facethelpnone = chọn một khía cạnh để thêm vào các đoạn từ thư mục này từ giờ về sau.

windows.folders.facethelpsetup = các đoạn đưa vào từ thư mục này sẽ xếp vào { $facet }.

windows.folders.facetjournalupdate = cập nhật nhật ký của bạn để chọn khía cạnh.

windows.folders.facetnone = không có

windows.folders.facetoffline = không tải được danh sách khía cạnh từ nhật ký của bạn.

windows.folders.facetunpaired = kết nối nhật ký để chọn khía cạnh.

windows.folders.fallbackmany = không thêm được nội dung của { $count } tệp nên chỉ đưa thông tin chi tiết vào.

windows.folders.fallbackone = không thêm được nội dung của 1 tệp nên chỉ đưa thông tin chi tiết vào.

windows.folders.finishsetup = hoàn tất thiết lập { $folder }.

windows.folders.folderlabel = thư mục

windows.folders.frombefore = từ trước hôm nay

windows.folders.intro = khi mục này đang bật, ứng dụng solstone nhận thay đổi từ các thư mục bạn chọn và thêm vào nhật ký của bạn theo từng đoạn 5 phút.

windows.folders.journalupdate = đang chờ cập nhật nhật ký. thay đổi chờ trên PC này.

windows.folders.kind.documents = tài liệu

windows.folders.kind.documents.desc = các tệp như PDF và tài liệu văn bản dài hơn. bản sửa đổi đi vào sau một giờ nội dung tài liệu không thay đổi.

windows.folders.kind.notes = ghi chú

windows.folders.kind.notes.desc = ghi chú markdown và văn bản. thay đổi đi vào khi bạn chỉnh sửa.

windows.folders.kind.other = tệp khác (chỉ tên và thông tin chi tiết)

windows.folders.kind.other.desc = trình cài đặt, âm thanh, video và tệp khác. chỉ tên, kích thước và thông tin chi tiết của tệp đi vào, không bao giờ gồm nội dung tệp.

windows.folders.kind.photos = ảnh

windows.folders.kind.photos.desc = ảnh và hình ảnh khác.

windows.folders.kind.screenshots = ảnh chụp màn hình

windows.folders.kind.screenshots.desc = ảnh chụp màn hình lưu trong thư mục này.

windows.folders.kind.transcripts = bản chép lời

windows.folders.kind.transcripts.desc = phụ đề và bản chép lời đã lưu.

windows.folders.kindsgoingforward = thay đổi với các loại này áp dụng từ giờ về sau. những gì đã có trong nhật ký của bạn vẫn ở lại.

windows.folders.many = { $count } thư mục

windows.folders.missing = { $folder } không còn trên PC này nữa.

windows.folders.needattentionmany = { $count } thư mục cần bạn xem

windows.folders.norepeat = mục đã có trong nhật ký của bạn không được đưa vào lại.

windows.folders.nothinguntilconfirm = chưa có gì từ thư mục này đi vào cho đến khi bạn xác nhận.

windows.folders.off = thư mục này đang tắt. những gì đã có trong nhật ký của bạn vẫn ở lại.

windows.folders.oncount = { $count ->
   *[other] { $count } đang bật
}

windows.folders.oneintro = khi mục này đang bật, ứng dụng solstone nhận thay đổi từ { $folder } và thêm vào nhật ký của bạn theo từng đoạn 5 phút.

windows.folders.openfolder = mở { $folder }

windows.folders.otheroff = chỉ các loại bạn chọn mới đi vào. nếu nhật ký của bạn không đọc được một tệp thuộc loại đó, nhật ký vẫn nhận thông tin chi tiết của tệp.

windows.folders.otheron = khi bật tệp khác, các loại bạn tắt và tệp trên 64 MB sẽ đi vào chỉ với tên và thông tin chi tiết.

windows.folders.overlapbody = tệp ở cả hai nơi có thể vào nhật ký của bạn hai lần. bạn có thể chọn thư mục khác hoặc vẫn dùng thư mục này.

windows.folders.overlapchoose = chọn thư mục khác

windows.folders.overlapfact.folder = trùng với thư mục { $name } của bạn.

windows.folders.overlapfact.obsidian = trùng với vault Obsidian ({ $name }).

windows.folders.overlapfact.screenshots = trùng với thư mục ảnh chụp màn hình ({ $name }).

windows.folders.overlapheading.folder = thư mục này trùng với thư mục { $name } của bạn.

windows.folders.overlapheading.obsidian = thư mục này trùng với vault Obsidian ({ $name }).

windows.folders.overlapheading.screenshots = thư mục này trùng với thư mục ảnh chụp màn hình ({ $name }).

windows.folders.overlapoverride = vẫn dùng thư mục này

windows.folders.pageprogresscount = { $count ->
   *[other] { $done }/{ $total } mục trong nhật ký của bạn
}

windows.folders.pausedcomputer = thay đổi chờ trên PC này.

windows.folders.pausedcount = { $count ->
   *[other] { $count } đã tạm dừng
}

windows.folders.pausedfolder = bạn đã tạm dừng đồng bộ cho thư mục này. thay đổi chờ trên PC này cho đến khi bạn tiếp tục.

windows.folders.pauselabel = tạm dừng đồng bộ

windows.folders.photos.chooseinjournal = chọn những gì đi vào

windows.folders.photos.chooseolderinjournal = chọn ảnh cũ hơn trong nhật ký của bạn

windows.folders.photos.exportgeneric = thư mục này trông giống bản xuất ảnh. mở nhật ký của bạn để xem chi tiết.

windows.folders.photos.exporttakeout = thư mục này trông giống bản xuất Google Takeout. mở nhật ký của bạn để xem chi tiết.

windows.folders.photos.futureonlynote = áp dụng cho ảnh mới thêm từ giờ về sau. ảnh cũ vẫn giữ nguyên trừ khi bạn quét để chọn trong nhật ký của bạn.

windows.folders.photos.heading = ảnh trong thư mục này

windows.folders.photos.interpretation = đây là loại thư mục nào

windows.folders.photos.interpretationnote = bộ sưu tập ảnh cá nhân cho phép nhật ký của bạn chọn từ các ảnh có ngày chụp trong thư mục này. thư mục hỗn hợp bỏ qua ảnh trừ khi có ngày chụp kèm đánh giá tích cực, chú thích hoặc từ khóa, hoặc bạn tự thêm trong nhật ký.

windows.folders.photos.keeporiginals = giữ tệp ảnh gốc

windows.folders.photos.keeporiginalsnote = mặc định chỉ bản sao nhỏ của ảnh được chọn đi vào nhật ký. bật mục này sẽ giữ tệp gốc (tối đa 64 MB với các định dạng được hỗ trợ) cho ảnh mới chọn từ giờ về sau. ảnh đã có trong nhật ký của bạn vẫn giữ nguyên.

windows.folders.photos.mixed = thư mục hỗn hợp

windows.folders.photos.openjournal = mở trong nhật ký của bạn

windows.folders.photos.personal = bộ sưu tập ảnh cá nhân

windows.folders.photos.scanolder = quét ảnh cũ hơn

windows.folders.photos.setupintro = ứng dụng solstone quét thông tin chi tiết của ảnh trước để nhật ký của bạn đếm được những gì đang có. ảnh mới phù hợp sẽ đi vào từ giờ về sau, còn ảnh cũ vẫn giữ nguyên cho đến khi bạn chọn lùi lại bao xa trong nhật ký.

windows.folders.photos.spanactivityonly = khoảng thời gian này áp dụng cho mọi thứ khác trong thư mục này. ảnh cũ vẫn giữ nguyên.

windows.folders.photos.status = { $count ->
   *[other] { $inJournal }/{ $selected } ảnh đã chọn trong nhật ký của bạn
}

windows.folders.photos.statuschoose = quét xong. mở nhật ký của bạn để xem số lượng và chọn những gì đi vào.

windows.folders.photos.statusinjournal = { $count ->
   *[other] { $display } ảnh trong nhật ký của bạn
}

windows.folders.photos.statusnewonlyolder = đang chờ ảnh mới. mở nhật ký của bạn để xem số lượng và chọn ảnh cũ hơn.

windows.folders.photos.statusnone = chưa chọn ảnh nào.

windows.folders.photos.statusolderscanned = đã quét ảnh cũ hơn. mở nhật ký của bạn để xem số lượng và chọn lùi lại bao xa.

windows.folders.photos.statusoriginals = { $count ->
   *[other] đã chọn { $display } tệp gốc
}

windows.folders.photos.statuspaused = đã tạm dừng chọn ảnh. không có ảnh nào đi vào.

windows.folders.photos.statusscanning = đang quét thông tin chi tiết ảnh… chưa có ảnh nào đi vào trong lúc quét.

windows.folders.photos.statusscanpaused = đã tạm dừng quét ảnh. tiếp tục để quét xong thông tin chi tiết.

windows.folders.photos.statusundated = { $count ->
   *[other] { $display } ảnh không có ngày chụp. xem lại trong nhật ký của bạn.
}

windows.folders.photos.statuswaitingnew = đang chờ ảnh mới.

windows.folders.photos.unavailablecount = { $count ->
   *[other] { $display } ảnh không có sẵn
}

windows.folders.photos.useselection = chọn ảnh cùng nhật ký của bạn

windows.folders.photos.useselectionoff = ảnh hiện có vẫn giữ nguyên. bật mục này chỉ áp dụng cho ảnh mới thêm từ giờ về sau.

windows.folders.photos.useselectionon = ứng dụng solstone đọc thông tin chi tiết của ảnh để nhật ký của bạn chọn ảnh cần đưa vào trước khi ứng dụng đọc toàn bộ tệp.

windows.folders.photos.waitingdevice = { $count ->
   *[other] { $display } ảnh đang chờ trên PC này
}

windows.folders.pickertitle = chọn thư mục

windows.folders.preview = xem trước

windows.folders.previewboth = { $content } · { $meta }

windows.folders.previewcontentone = 1 tệp có nội dung ({ $size })

windows.folders.previewcontentonly = { $content } tệp có nội dung ({ $size })

windows.folders.previewcount = { $count } mục

windows.folders.previewcountone = 1 mục

windows.folders.previewfailed = không đọc được thư mục này để đếm nội dung bên trong.

windows.folders.previewfrom = từ { $date }

windows.folders.previewmetaone = 1 tệp khác (chỉ có thông tin chi tiết)

windows.folders.previewmetaonly = { $meta } tệp khác (chỉ có thông tin chi tiết)

windows.folders.previewspan = { $count } mục · từ { $start } đến { $end }

windows.folders.previewspanone = 1 mục · từ { $start } đến { $end }

windows.folders.previewzero = đã chọn 0 mục hiện có

windows.folders.refused = ứng dụng solstone không mở được thư mục này. chọn thư mục khác.

windows.folders.remove = gỡ thư mục

windows.folders.removebody = sẽ không còn gì từ thư mục này đi vào nhật ký của bạn nữa. những gì đã có trong nhật ký của bạn vẫn ở lại, và không có gì trong { $folder } thay đổi.

windows.folders.removeheading = gỡ { $folder } khỏi ứng dụng solstone?

windows.folders.resumelabel = tiếp tục đồng bộ

windows.folders.scopenote = gồm cả thư mục con. tệp đang tải xuống dở sẽ chờ cho đến khi xong; tệp ẩn được bỏ qua.

windows.folders.software.confirmaction = đưa vào

windows.folders.software.confirmbody = mọi thứ bên trong gói phần mềm khớp với loại và khoảng thời gian bạn chọn sẽ đi vào nhật ký của bạn. có thể lên tới hàng nghìn tệp, và vẫn ở đó nếu bạn tắt mục này sau.

windows.folders.software.confirmtitle = đưa gói phần mềm vào?

windows.folders.software.heading = gói phần mềm

windows.folders.software.leftout = các gói phần mềm không đưa vào

windows.folders.software.offnote = bộ công cụ, thư viện mã nguồn và kết quả bản dựng thường không phải sản phẩm của chính bạn nên sẽ không đưa vào trừ khi bạn bật mục này.

windows.folders.software.onnote = bộ công cụ, thư viện mã nguồn và kết quả bản dựng cũng sẽ đi vào, nhưng chỉ những gì khớp với loại và khoảng thời gian bạn chọn.

windows.folders.software.showall = hiện tất cả { $count }

windows.folders.software.staysnote = những gì đã có trong nhật ký của bạn vẫn ở lại.

windows.folders.software.toggle = đưa gói phần mềm vào

windows.folders.spanall = tất cả

windows.folders.spannothing = không lấy gì từ trước hôm nay

windows.folders.spansixmonths = 6 tháng qua

windows.folders.spanthirty = 30 ngày qua

windows.folders.spanyear = năm qua

windows.folders.startfromtoday = bắt đầu từ hôm nay

windows.folders.stays = những gì đã có trong nhật ký của bạn vẫn ở lại nếu bạn xóa tệp khỏi thư mục, tạm dừng hoặc tắt mục này.

windows.folders.tileprogresscount = { $count ->
   *[other] { $folder } · { $done }/{ $total } trong nhật ký của bạn
}

windows.folders.tiletitle = thư mục

windows.folders.two = { $first }, { $second }

windows.folders.unpaired = thay đổi chờ trên PC này cho đến khi bạn kết nối nhật ký.

windows.folders.unreadable = không đọc được { $folder }.

windows.folders.waitingcount = { $count ->
   *[other] { $display } đang chờ đồng bộ
}

windows.folders.whatcomesin = những gì đi vào

windows.glow.close.a11y = đóng glow

windows.glow.editor.placeholder.a11y = suy nghĩ đã gõ

windows.glow.guide.desktop.body = ở chế độ giọng nói, micrô của bạn đang bật và những gì bạn chia sẻ sẽ đi thẳng vào nhật ký của bạn. glow cũng dạy nhật ký nhận giọng nói của chính bạn.

windows.glow.guide.desktop.cta = đã hiểu

windows.glow.guide.desktop.title = cách glow hoạt động

windows.glow.guide.footer.desktop = khi gõ, micrô sẽ tự tắt tiếng. chuyển sang cửa sổ khác, thu nhỏ hoặc khóa màn hình cũng sẽ kết thúc glow.

windows.glow.guide.footer.shortcuts.desktop = bạn cũng có thể đặt phím tắt trong cài đặt glow để mở glow từ bất cứ đâu.

windows.glow.guide.motion.pause.a11y = tạm dừng hoạt ảnh

windows.glow.guide.motion.play.a11y = phát hoạt ảnh

windows.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W hoặc di chuột lên × ở góc trên bên phải

windows.glow.guide.tile.finish.title = hoàn tất

windows.glow.guide.tile.open.caption.windows = Ctrl+G trong ứng dụng · khay hệ thống

windows.glow.guide.tile.open.title = mở glow

windows.glow.guide.tile.type.caption.desktop = nhấp vào giữa hoặc bắt đầu gõ

windows.glow.guide.tile.type.title = gõ thay vì nói

windows.glow.guide.tile.voice.caption.winlinux = nhấp vào cạnh hoặc nhấn Ctrl+Shift+M

windows.glow.guide.tile.voice.title = quay lại giọng nói

windows.glow.menu.item = mở glow

windows.glow.mode.type.a11y = chuyển sang gõ

windows.glow.mode.voice.a11y = chuyển sang giọng nói

windows.glow.name = glow

windows.glow.settings.guide.button = xem cách glow hoạt động

windows.glow.settings.inputs.heading = đầu vào

windows.glow.settings.mic.default = mặc định của hệ thống

windows.glow.settings.mic.denied = quyền micrô đang tắt

windows.glow.settings.mic.label = micrô

windows.glow.settings.mic.listfailed = không liệt kê được micrô

windows.glow.settings.mic.none = không tìm thấy micrô

windows.glow.settings.mic.selectedmissing = { $name } chưa kết nối

windows.glow.settings.openossettings = mở cài đặt

windows.glow.settings.savefailed = không lưu được cài đặt glow. thử lại sau một lát.

windows.glow.settings.scene.garden = khu vườn

windows.glow.settings.scene.heading = cảnh nền

windows.glow.settings.scene.stars = bầu trời sao

windows.glow.settings.sensitivity.heading = độ nhạy giọng nói

windows.glow.settings.sensitivity.help = mức độ cảnh nền phản ứng với giọng nói nhỏ.

windows.glow.settings.sensitivity.reset = đặt lại về 3x

windows.glow.settings.shortcut.heading = phím tắt

windows.glow.settings.shortcut.help = mở glow từ bất cứ đâu trên máy tính này.

windows.glow.settings.title = glow

windows.glow.state.micdenied.desktop = micrô đang tắt · chỉ gõ

windows.glow.state.miclost = micrô đã ngắt kết nối · đã chuyển sang gõ

windows.glow.state.micmissing = không tìm thấy micrô · chỉ gõ

windows.glow.state.micselectedmissing = micrô đã chọn chưa kết nối · chỉ gõ

windows.glow.state.micunavailable = micrô không có sẵn · chỉ gõ

windows.glow.state.notready = glow chưa sẵn sàng trên thiết bị này. glow vẫn cần hoàn tất thiết lập từ nhật ký của bạn.

windows.glow.state.notready.retry = thử lại

windows.glow.state.openfailed = lúc này không mở được glow. thử lại sau một lát.

windows.glow.state.savefailed.generic = không lưu được glow trên thiết bị này. thử lại sau một lát.

windows.glow.state.savefailed.storagefull = không lưu được glow vì dung lượng lưu trữ đã đầy. giải phóng dung lượng trên thiết bị này rồi thử lại.

windows.glow.state.sendconflict = không thêm được glow vào nhật ký của bạn nên glow vẫn ở trên thiết bị này.

windows.home.addmoresub = PC này, nhật ký, bản nhập

windows.home.allpausedcount = { $count ->
   *[other] đã tạm dừng ({ $display })
}

windows.home.allrunningcount = { $count ->
   *[other] đang chạy trong nền ({ $display })
}

windows.home.discoverynotnow = để sau

windows.home.discoveryobsidianheading = tìm thấy trên PC này: Obsidian

windows.home.discoveryobsidianmany = { $count ->
   *[other] đã tìm thấy { $display } vault Obsidian trên PC này.
}

windows.home.discoveryobsidianone = bật Obsidian để đưa ghi chú từ { $vault } vào nhật ký của bạn.

windows.home.discoveryturnon = bật

windows.home.pausedcount = { $count ->
   *[other] { $display } đã tạm dừng
}

windows.home.runningcount = { $count ->
   *[other] { $display } đang chạy trong nền
}

windows.home.runningpausedpair = { $running }, { $paused }

windows.home.tile.a11y.hint = mở ô này

windows.home.tile.a11y.kind = ô

windows.home.tile.a11y.moved = đã chuyển đến vị trí { $position } trên { $count }

windows.home.tile.menu.earlier = chuyển lên trước

windows.home.tile.menu.later = chuyển xuống sau

windows.home.tile.menu.unpin = gỡ khỏi trang chính

windows.home.tile.offline = mở khi có kết nối

windows.home.tile.origin.agent = do { $agent } tạo

windows.home.tile.origin.file = đã thêm từ tệp

windows.home.tile.origin.record = từ @{ $handle }

windows.home.tile.origin.record.nohandle = ô công khai

windows.import.allhistory = toàn bộ lịch sử nhập trong nhật ký của bạn

windows.import.cancelaction = hủy

windows.import.cancelactiona11y = hủy { $name }

windows.import.discovery.a11ydismiss = bỏ qua { $name }

windows.import.discovery.a11yimport = nhập { $name }

windows.import.discovery.a11yimportblogger = nhập Blogger từ { $name }

windows.import.discovery.a11yimportkeep = nhập Google Keep từ { $name }

windows.import.discovery.a11yimportkeepblogger = nhập Google Keep và Blogger từ { $name }

windows.import.discovery.a11yrecover = hiện lại { $name }

windows.import.discovery.a11yreveal = hiện { $name } trong File Explorer

windows.import.discovery.actioncancel = hủy

windows.import.discovery.actioncheckagain = kiểm tra lại

windows.import.discovery.actioncheckanother = kiểm tra thư mục khác…

windows.import.discovery.actioncheckdefault = kiểm tra { $folder }

windows.import.discovery.actionchecknow = kiểm tra ngay

windows.import.discovery.actionchooseanother = chọn thư mục khác…

windows.import.discovery.actionchoosefolder = chọn thư mục…

windows.import.discovery.actionchooselocal = chọn thư mục trên máy…

windows.import.discovery.actionclose = đóng kết quả

windows.import.discovery.actiondismiss = bỏ qua

windows.import.discovery.actionimport = nhập…

windows.import.discovery.actionimportblogger = nhập Blogger…

windows.import.discovery.actionimportkeep = nhập Google Keep…

windows.import.discovery.actionimportkeepblogger = nhập Google Keep và Blogger…

windows.import.discovery.actionreveal = hiện trong File Explorer

windows.import.discovery.actionshowagain = hiện lại

windows.import.discovery.actionswitchrepeat = chuyển kiểm tra định kỳ sang { $folder }

windows.import.discovery.actiontryagain = thử lại

windows.import.discovery.actionturnoff = tắt

windows.import.discovery.alldismissed = mọi đề xuất từ lần kiểm tra này đã được bỏ qua.

windows.import.discovery.cancelled = đã hủy kiểm tra.

windows.import.discovery.checkedheader = đã kiểm tra { $folder } · { $when }

windows.import.discovery.checkingdetail = đang đọc tên tệp và danh sách tệp trong các tệp ZIP trên máy.

windows.import.discovery.checkingfolder = đang kiểm tra { $folder }…

windows.import.discovery.confirmbtnentire = nhập toàn bộ tệp

windows.import.discovery.confirmbtnfile = nhập tệp

windows.import.discovery.confirmbtnleave = để lại đây

windows.import.discovery.confirmbtnsendentire = gửi toàn bộ tệp

windows.import.discovery.confirmdestination = đích

windows.import.discovery.confirmhealthsized = toàn bộ tệp { $size } đi vào nhật ký của bạn để xử lý nhập. nhật ký giữ tệp một giờ để bạn xem trước và xác nhận trước khi thêm gì, và tự động gỡ bản đã tải lên khi lần chạy kết thúc.

windows.import.discovery.confirmhealthunsized = toàn bộ tệp đi vào nhật ký của bạn để xử lý nhập. nhật ký giữ tệp một giờ để bạn xem trước và xác nhận trước khi thêm gì, và tự động gỡ bản đã tải lên khi lần chạy kết thúc.

windows.import.discovery.confirmmixedbloggersized = toàn bộ tệp { $size } đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Blogger vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmmixedbloggerunsized = toàn bộ tệp đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Blogger vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmmixedgeminisized = toàn bộ tệp { $size } đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa hoạt động Gemini vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong, trừ khi "giữ bản gốc" đang bật cho Gemini trong nhật ký của bạn.

windows.import.discovery.confirmmixedgeminiunsized = toàn bộ tệp đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa hoạt động Gemini vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong, trừ khi "giữ bản gốc" đang bật cho Gemini trong nhật ký của bạn.

windows.import.discovery.confirmmixedkeepbloggersized = toàn bộ tệp { $size } đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Google Keep và Blogger vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmmixedkeepbloggerunsized = toàn bộ tệp đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Google Keep và Blogger vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmmixedkeepsized = toàn bộ tệp { $size } đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Google Keep vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmmixedkeepunsized = toàn bộ tệp đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Google Keep vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmregularautoremovesized = tệp { $size } này đi vào nhật ký của bạn để xử lý nhập. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmregularautoremoveunsized = tệp này đi vào nhật ký của bạn để xử lý nhập. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmregularkeepablesized = tệp { $size } này đi vào nhật ký của bạn để xử lý nhập. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong, trừ khi "giữ bản gốc" đang bật cho định dạng này trong nhật ký của bạn.

windows.import.discovery.confirmregularkeepableunsized = tệp này đi vào nhật ký của bạn để xử lý nhập. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong, trừ khi "giữ bản gốc" đang bật cho định dạng này trong nhật ký của bạn.

windows.import.discovery.confirmwithphotosbloggersized = toàn bộ tệp { $size } đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Blogger vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmwithphotosbloggerunsized = toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Blogger vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmwithphotoskeepbloggersized = toàn bộ tệp { $size } đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep và Blogger vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmwithphotoskeepbloggerunsized = toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep và Blogger vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmwithphotoskeepsized = toàn bộ tệp { $size } đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.confirmwithphotoskeepunsized = toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

windows.import.discovery.defermark = xác nhận dấu nhận biết của nhật ký trước khi kiểm tra bản xuất. bạn vẫn có thể chọn tệp thủ công.

windows.import.discovery.deferoffline = hiện không kết nối được tới nhật ký của bạn nên ứng dụng này không xác nhận được định dạng bản xuất nào được hỗ trợ. chọn tệp thủ công, hoặc thử lại khi đã kết nối.

windows.import.discovery.deferunpaired = kết nối nhật ký để tìm bản xuất tại đây. nhật ký sẽ cho ứng dụng này biết định dạng nào được hỗ trợ. bạn vẫn có thể chọn tệp thủ công.

windows.import.discovery.deferunsupported = cập nhật nhật ký của bạn để tìm bản xuất được hỗ trợ tại đây. bạn vẫn có thể chọn tệp thủ công.

windows.import.discovery.detailsb1 = chỉ xem các tệp trực tiếp trong thư mục bạn chọn và danh sách tệp trong các tệp ZIP trên máy tại đó.

windows.import.discovery.detailsb2 = không bao giờ đọc nội dung bên trong, giải nén tệp nén hay gửi tên tệp, đường dẫn hoặc kết quả khớp ra khỏi máy tính này.

windows.import.discovery.detailsb3 = bỏ qua tệp giữ chỗ chỉ có trên đám mây, tệp đang tải xuống, tệp ẩn, liên kết và tệp nén bị mã hóa hoặc không đọc được.

windows.import.discovery.detailsb4 = tách riêng khỏi các thư mục đang đồng bộ của bạn; tắt kiểm tra không ảnh hưởng đến những thư mục đó.

windows.import.discovery.detailstoggle = những gì được xem khi kiểm tra

windows.import.discovery.dismissedtoggle = đã bỏ qua ({ $count })

windows.import.discovery.emptyclean = không tìm thấy bản xuất được hỗ trợ nào trong { $folder }.

windows.import.discovery.emptypartial = không tìm thấy bản xuất được hỗ trợ nào trong { $folder }, dù có một số mục không kiểm tra được.

windows.import.discovery.heading = tìm bản xuất

windows.import.discovery.issueaccess = ứng dụng solstone không mở được mục này. kiểm tra quyền thư mục hoặc chọn thư mục khác.

windows.import.discovery.issuechanged = mục này đã thay đổi từ lần kiểm tra trước. xem lại thông tin chi tiết mới rồi chọn lại.

windows.import.discovery.issuefailed = không chuẩn bị được mục này để nhập. kiểm tra lại rồi thử lần nữa.

windows.import.discovery.issuegone = mục đó không còn trong { $folder } nữa. kiểm tra lại để làm mới danh sách.

windows.import.discovery.issueunavailable = không xác nhận được nhật ký của bạn cho bản nhập này. kiểm tra kết nối nhật ký rồi thử lại.

windows.import.discovery.kindblogger = có thể là bản xuất Blogger

windows.import.discovery.kindchat = có thể là bản xuất trò chuyện

windows.import.discovery.kindenex = có thể là bản xuất Evernote

windows.import.discovery.kindgemini = có thể là bản xuất hoạt động Gemini

windows.import.discovery.kindhealth = có thể là bản xuất Apple Health

windows.import.discovery.kindjournal = có thể là bản xuất ứng dụng Nhật ký của Apple

windows.import.discovery.kindkeep = có thể là bản xuất Google Keep

windows.import.discovery.kindkeepblogger = có thể là bản xuất Google Keep và Blogger

windows.import.discovery.metasized = { $folder } · { $size } · { $date }

windows.import.discovery.metaunsized = { $folder } · { $date }

windows.import.discovery.mixedcaveatgemini = ZIP hỗn hợp · chọn mục này sẽ đưa toàn bộ tệp tới nhật ký của bạn để xử lý nhập; nhật ký gỡ bản đã tải lên khi xong trừ khi "giữ bản gốc" đang bật cho Gemini.

windows.import.discovery.mixedcaveatphotosdualblogger = quét ảnh chạy tại chỗ không cần sao chép toàn bộ tệp, và chỉ ảnh đáng nhớ đi vào. để nhập Blogger, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos, và chỉ Blogger đi vào.

windows.import.discovery.mixedcaveatphotosdualkeep = quét ảnh chạy tại chỗ không cần sao chép toàn bộ tệp, và chỉ ảnh đáng nhớ đi vào. để nhập Google Keep, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos, và chỉ Google Keep đi vào.

windows.import.discovery.mixedcaveatphotosdualkeepblogger = quét ảnh chạy tại chỗ không cần sao chép toàn bộ tệp, và chỉ ảnh đáng nhớ đi vào. để nhập Google Keep và Blogger, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos, và chỉ Google Keep và Blogger đi vào.

windows.import.discovery.mixedcaveatphotosnotesblogger = ZIP hỗn hợp · nếu bạn chọn mục này, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Blogger vào, không bao giờ là Google Photos, và nhật ký gỡ bản đã tải lên khi xong.

windows.import.discovery.mixedcaveatphotosnoteskeep = ZIP hỗn hợp · nếu bạn chọn mục này, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep vào, không bao giờ là Google Photos, và nhật ký gỡ bản đã tải lên khi xong.

windows.import.discovery.mixedcaveatphotosnoteskeepblogger = ZIP hỗn hợp · nếu bạn chọn mục này, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep và Blogger vào, không bao giờ là Google Photos, và nhật ký gỡ bản đã tải lên khi xong.

windows.import.discovery.mixedcaveattakeout = ZIP hỗn hợp · chọn mục này sẽ đưa toàn bộ tệp tới nhật ký của bạn để xử lý nhập; nhật ký gỡ bản đã tải lên khi xong.

windows.import.discovery.onetimeaccess = ứng dụng solstone không mở được { $folder }. kiểm tra quyền thư mục, hoặc chọn thư mục khác.

windows.import.discovery.onetimecloudbody = thử thư mục khác trên máy tính này, hoặc tự chọn tệp bản xuất.

windows.import.discovery.onetimecloudheadline = ứng dụng solstone không kiểm tra được { $folder }

windows.import.discovery.otherheader = kiểm tra một lần · { $folder }

windows.import.discovery.othersubnote = kiểm tra định kỳ vẫn áp dụng cho { $repeatfolder }.

windows.import.discovery.overlaponetime = { $folder } cũng đang đồng bộ trong mục thư mục. kiểm tra bản xuất tại đây tách riêng và không ảnh hưởng đến đồng bộ trong mục thư mục.

windows.import.discovery.overlaprepeat = { $folder } cũng đang đồng bộ trong mục thư mục. kiểm tra bản xuất tại đây tách riêng; tắt mục này vẫn giữ nguyên đồng bộ trong mục thư mục.

windows.import.discovery.oversizechip = quá lớn

windows.import.discovery.oversizedetailsized = { $size } · tệp này lớn hơn mức giới hạn nhập { $limit }. nếu dịch vụ có bản xuất nhỏ hơn, yêu cầu bản đó.

windows.import.discovery.oversizedetailunsized = tệp này lớn hơn mức giới hạn nhập { $limit }. nếu dịch vụ có bản xuất nhỏ hơn, yêu cầu bản đó.

windows.import.discovery.pausedaccessbody = các đề xuất trước đó đã được ẩn. khôi phục quyền truy cập hoặc chọn thư mục khác để kiểm tra tiếp.

windows.import.discovery.pausedaccessheadline = đã tạm dừng kiểm tra · ứng dụng solstone không truy cập được { $folder }

windows.import.discovery.pausedcloudbody = thử thư mục khác trên máy tính này, hoặc tự chọn tệp bản xuất từ { $folder }.

windows.import.discovery.pausedcloudheadline = đã tạm dừng kiểm tra · ứng dụng solstone không kiểm tra được { $folder }

windows.import.discovery.reasonblogger = danh sách ZIP khớp với bản xuất Blogger.

windows.import.discovery.reasonchat = danh sách ZIP có conversations.json. nhật ký của bạn tự nhận ra đó là ChatGPT hay Claude.

windows.import.discovery.reasonenex = tệp .enex.

windows.import.discovery.reasongemini = danh sách ZIP khớp với bản xuất hoạt động Gemini.

windows.import.discovery.reasonhealth = danh sách ZIP khớp với bản xuất Apple Health.

windows.import.discovery.reasonjournalfolder = thư mục khớp với bố cục bản xuất ứng dụng Nhật ký của Apple.

windows.import.discovery.reasonjournalzip = danh sách ZIP khớp với bản xuất ứng dụng Nhật ký của Apple.

windows.import.discovery.reasonkeep = danh sách ZIP khớp với bản xuất Google Keep.

windows.import.discovery.reasonkeepblogger = danh sách ZIP khớp với Google Keep và Blogger.

windows.import.discovery.reasonmixedblogger = danh sách ZIP khớp với Blogger cùng các tệp khác.

windows.import.discovery.reasonmixedgemini = danh sách ZIP khớp với hoạt động Gemini cùng các tệp khác.

windows.import.discovery.reasonmixedkeep = danh sách ZIP khớp với Google Keep cùng các tệp khác.

windows.import.discovery.reasonmixedkeepblogger = danh sách ZIP khớp với Google Keep và Blogger cùng các tệp khác.

windows.import.discovery.reasonphotosblogger = danh sách ZIP khớp với Google Photos và Blogger.

windows.import.discovery.reasonphotoskeep = danh sách ZIP khớp với Google Photos và Google Keep.

windows.import.discovery.reasonphotoskeepblogger = danh sách ZIP khớp với Google Photos, Google Keep và Blogger.

windows.import.discovery.repeatactiveidle = đang tự động kiểm tra { $folder }

windows.import.discovery.repeatmeta = kiểm tra lần cuối { $when }

windows.import.discovery.repeatmetapartial = kiểm tra lần cuối { $when } · đã bỏ qua một số mục

windows.import.discovery.repeatoptinempty = nếu bạn đã yêu cầu bản xuất nhưng chưa có, ứng dụng solstone có thể kiểm tra lại { $folder } khi khởi động, khi máy tính này thức dậy, khi bạn mở mục nhập và khoảng mỗi 15 phút trong lúc ứng dụng đang chạy. các lần kiểm tra định kỳ cũng xem danh sách tệp bên trong tệp ZIP trên máy tại đây và hiện số lượng trong mục nhập khi có bản xuất mới.

windows.import.discovery.repeatoptinenable = tiếp tục kiểm tra { $folder }

windows.import.discovery.repeatoptinheading = tiếp tục kiểm tra { $folder }?

windows.import.discovery.repeatoptinmatches = ứng dụng solstone có thể kiểm tra lại { $folder } khi khởi động, khi máy tính này thức dậy, khi bạn mở mục nhập và khoảng mỗi 15 phút trong lúc ứng dụng đang chạy. các lần kiểm tra định kỳ cũng xem danh sách tệp bên trong tệp ZIP trên máy tại đây. kết quả từ lần kiểm tra này vẫn giữ nguyên; chỉ các bản xuất mới xuất hiện sau mới hiện số lượng trong mục nhập.

windows.import.discovery.repeatoptinnotnow = để sau

windows.import.discovery.scopedefault = kiểm tra { $folder } để tìm bản xuất mà nhật ký của bạn có thể nhập. lần kiểm tra đọc tên tệp và danh sách tệp bên trong các tệp ZIP trên máy tại đó, kể cả tệp ZIP không liên quan; nội dung bên trong vẫn đóng, và không có gì đi vào nhật ký của bạn cho đến khi bạn chọn một mục.

windows.import.discovery.scopemanual = chọn thư mục trên máy để tìm bản xuất mà nhật ký của bạn có thể nhập. lần kiểm tra đọc tên tệp và danh sách tệp bên trong các tệp ZIP trên máy tại đó, kể cả tệp ZIP không liên quan; nội dung bên trong vẫn đóng, và không có gì đi vào nhật ký của bạn cho đến khi bạn chọn một mục.

windows.import.discovery.skippedbody = ứng dụng solstone bỏ qua tệp giữ chỗ trên đám mây để không có gì tự tải xuống, cùng các tệp đang tải xuống, liên kết, mục ẩn, tệp ZIP bị mã hóa hoặc không đọc được, tệp nén vượt giới hạn danh sách và các mục còn lại nếu thư mục rất lớn chạm giới hạn kiểm tra.

windows.import.discovery.skippedcounted = { $count ->
   *[other] đã bỏ qua { $count } mục không kiểm tra được trong { $folder }.
}

windows.import.discovery.skippedlimit = một số mục trong { $folder } không kiểm tra được.

windows.import.discovery.skippedtoggle = vì sao một số mục bị bỏ qua

windows.import.discovery.splitgap = { $count ->
   *[other] thiếu phần { $missing } và chưa rõ tổng số phần. ứng dụng solstone không tự gộp các phần lại.
}

windows.import.discovery.splitguidance = để nhập gọn, yêu cầu bản xuất Google Takeout nhỏ hơn chỉ gồm sản phẩm bạn muốn.

windows.import.discovery.splitheading = { $count ->
   *[other] có thể là bản xuất chia nhiều phần · tìm thấy { $count } phần
}

windows.import.discovery.splitunknown = { $count ->
   *[other] chỉ có phần { $parts } và chưa rõ tổng số phần. ứng dụng solstone không tự gộp các phần lại.
}

windows.import.discovery.stopped = đã dừng kiểm tra { $folder } và xóa các đề xuất cùng lựa chọn bỏ qua đã lưu. các bản nhập bạn đã chọn không bị ảnh hưởng.

windows.import.discovery.switchbody = sẽ dừng kiểm tra { $oldfolder } và xóa các lựa chọn bỏ qua đã lưu. các bản nhập bạn đã chọn không bị ảnh hưởng.

windows.import.discovery.switchconfirm = đổi thư mục

windows.import.discovery.switchheading = chuyển kiểm tra định kỳ sang { $newfolder }?

windows.import.discovery.switchkeep = giữ { $oldfolder }

windows.import.discovery.xdghome = chưa đặt thư mục Tải xuống riêng trên máy tính này. ứng dụng solstone không kiểm tra toàn bộ thư mục chính của bạn; chọn một thư mục cụ thể.

windows.import.errorchecksum = tệp không đến nơi nguyên vẹn. thử gửi lại.

windows.import.errorexpired = bản nhập chưa xong này không còn mở trong nhật ký của bạn. thử lại để làm lại từ đầu.

windows.import.errornospace = không đủ dung lượng ở nơi đặt nhật ký của bạn cho tệp này, hoặc đang có quá nhiều bản nhập chưa xong chờ ở đó. giải phóng dung lượng hoặc hoàn tất các bản nhập khác, rồi thử lại.

windows.import.errorunreadable = không đọc được bản đang chờ trên PC này nữa. gỡ bản này rồi chọn lại tệp.

windows.import.expiredword = đã hết hạn

windows.import.holdoffline = đang chờ nhật ký của bạn kết nối lại.

windows.import.intro = thêm mọi tệp bạn chọn tại đây hoặc thả vào cửa sổ này. nhật ký của bạn tự nhận ra loại tệp.

windows.import.morehelper = hướng dẫn, tùy chọn và lịch sử nhập trong nhật ký của bạn

windows.import.readytoreviewword = sẵn sàng để xem lại

windows.import.recenta11y = { $name }, đã đến nhật ký của bạn, { $relative }. mở trong nhật ký của bạn.

windows.import.recentarrivedplaina11y = { $name }, đã đến nhật ký của bạn, { $relative }.

windows.import.recentcomplete = nhập xong · { $relative }

windows.import.recentcompletea11y = { $name }, nhập xong, { $relative }. mở trong nhật ký của bạn.

windows.import.recentcompleteplaina11y = { $name }, nhập xong, { $relative }.

windows.import.recentfailed = không nhập được · { $relative }

windows.import.recentfaileda11y = { $name }, không nhập được, { $relative }. mở trong nhật ký của bạn.

windows.import.recentfailedplaina11y = { $name }, không nhập được, { $relative }.

windows.import.recentmeta = đã đến nhật ký của bạn · { $relative }

windows.import.removereadybody = thao tác này gỡ bản sao trên thiết bị này. bản đang chờ trong nhật ký của bạn vẫn ở đó cho đến khi bạn bỏ bản đó hoặc bản đó hết hạn.

windows.import.reviewaction = xem lại trong nhật ký của bạn

windows.import.reviewactiona11y = xem lại { $name } trong nhật ký của bạn

windows.import.reviewdetail = đã lưu trong nhật ký của bạn. xem trước và xác nhận để bắt đầu.

windows.import.reviewdetailbody = đã lưu trong nhật ký của bạn. xem lại trong vòng một giờ trước khi nhật ký của bạn gỡ bản đang chờ.

windows.import.reviewexpired = bản đang chờ trong nhật ký của bạn đã hết hạn. thiết bị này vẫn giữ tệp.

windows.import.rowchecking = đang kiểm tra toàn bộ tệp

windows.import.rowpaused = đã tạm dừng ở { $sent }/{ $total }. sẽ tiếp tục từ đây khi có thể.

windows.import.rowprogress = { $sent }/{ $total } ({ $percent }%)

windows.import.rowsending = đang gửi tới nhật ký của bạn…

windows.import.sectionreview = đang chờ bạn xem lại

windows.import.sendagainaction = gửi lại để xem lại

windows.import.sendagainactiona11y = gửi lại { $name } để xem lại

windows.import.stageddays = { $count ->
   *[other] { $display } ngày sẵn sàng để xem lại trong nhật ký của bạn.
}

windows.import.stagedfile = { $file } sẵn sàng để xem lại trong nhật ký của bạn.

windows.import.stagedthoughts = { $count ->
   *[other] { $display } lượt suy nghĩ sẵn sàng để xem lại trong nhật ký của bạn.
}

windows.import.stagedthoughtsdays = { $thoughts ->
   *[other] { $thoughtsDisplay } lượt suy nghĩ qua { $days ->
       *[other] { $daysDisplay } ngày
    } sẵn sàng để xem lại trong nhật ký của bạn.
}

windows.import.statusattentionheadline = bản nhập cần bạn xem

windows.import.statusattentionsub = mở mục nhập để xem lý do.

windows.import.statusreviewheadline = { $count ->
   *[other] { $display } bản nhập sẵn sàng để xem lại
}

windows.import.statusreviewsub = mở mục nhập để xem lại và bắt đầu.

windows.import.tilea11y = nhập, { $state }. { $sub }.

windows.import.tilechecking = đang kiểm tra tệp

windows.import.tilediscovery = { $count ->
   *[other] { $count } mục có thể là bản xuất
}

windows.import.tilediscoverya11y = { $count ->
   *[other] nhập, { $count } mục có thể là bản xuất
}

windows.import.tilereadycount = { $display } mục sẵn sàng trong nhật ký của bạn

windows.import.tilesendingbytes = { $sent }/{ $total }

windows.import.tilesendingcount = { $count ->
   *[other] { $display } tệp
}

windows.import.tilesendingqueued = { $count ->
   *[other] { $sent }/{ $total } · còn { $count } tệp đang chờ
}

windows.import.tilewaitingjournal = đang chờ nhật ký của bạn

windows.import.waitingcount = { $count ->
   *[other] { $count } tệp đang chờ
}

windows.local.confirm = khi bạn xác nhận, các ký ức đang chờ sẽ đi vào nhật ký này.

windows.local.connectsubmit = kết nối

windows.local.create = tạo nhật ký của bạn

windows.local.demodevices = thiết bị

windows.local.demonetwork = kết nối mạng

windows.local.demopair = ghép nối thiết bị

windows.local.demowhere = chỉ cho tôi chỗ đó

windows.local.dependency = kết nối nhật ký của bạn để thiết lập mục này. trong lúc đó bạn vẫn có thể gom ký ức trên thiết bị này.

windows.local.doorcreate = thiết lập nhật ký

windows.local.doorhaveone = tôi đã có nhật ký

windows.local.doorhaveonesub = dán liên kết ghép nối từ nhật ký của bạn

windows.local.existing = tôi đã có nhật ký

windows.local.failed = máy tính này không mở được trang thiết lập. bạn có thể sao chép liên kết bên dưới.

windows.local.help = mở trang tổng quan của nhật ký trên máy tính đang chạy nhật ký hoặc trên thiết bị bất kỳ đã ghép nối với nhật ký. trên màn hình hẹp, bắt đầu từ "thêm". trong trang kết nối mạng, cuộn đến mục thiết bị rồi chọn "ghép nối thiết bị".

windows.local.history = kết nối nhật ký trước để bạn chỉ phải chọn lùi lại bao xa một lần.

windows.local.incomplete = ký ức âm thanh và màn hình có thể bị thiếu trong số lượng này cho đến khi bạn kết nối.

windows.local.intro = bạn có thể bắt đầu ngay. ký ức của bạn chờ trên thiết bị này cho đến khi bạn kết nối nhật ký.

windows.local.legendbook = trong nhật ký của bạn

windows.local.legenddevice = trên thiết bị này

windows.local.legendplay = phát lại hoạt ảnh

windows.local.link = kết nối nhật ký để mở liên kết này.

windows.local.pairinglink = liên kết ghép nối

windows.local.pasteplaceholder = dán liên kết ghép nối

windows.local.save = thiết bị này không lưu được lựa chọn của bạn. thử lại.

windows.local.saveretrying = thiết bị này chưa lưu được lựa chọn của bạn. lựa chọn vẫn có hiệu lực tại đây, và ứng dụng solstone vẫn đang thử lưu lại.

windows.local.start = bắt đầu ghi nhớ

windows.local.wait = ký ức của bạn chờ trên thiết bị này cho đến khi bạn kết nối nhật ký.

windows.local.waiting = { $count ->
   *[other] { $display } ký ức đang chờ
}

windows.local.welcome = chào mừng bạn đến với solstone.

windows.logs.availablelogsareshownbelowcheckthe = các log hiện có ở bên dưới. kiểm tra ghi chú xem có khoảng trống nào không trước khi lưu bản sao.

windows.logs.copysaved = đã lưu bản sao.

windows.logs.couldntreadthelogfilestry = không đọc được tệp log. thử lại.

windows.logs.nologfilesareavailableyettry = chưa có tệp log nào. thử lại sau khi dùng ứng dụng.

windows.logs.norecentlogsareavailableyettry = chưa có log gần đây nào. thử lại sau khi dùng ứng dụng.

windows.logs.readthelogsbelowthenchoosewhether = đọc các log bên dưới, rồi chọn có lưu bản sao không.

windows.logs.textcontent = đọc log gần đây của ứng dụng solstone trước khi lưu bản sao cho báo cáo hỗ trợ. không có gì được gửi từ đây.

windows.logs.textcontent2 = đọc log gần đây

windows.logs.textcontent3 = đang đọc log…

windows.logs.textcontent4 = không đọc được log. thử lại.

windows.logs.textcontent5 = không lưu được bản sao. thử lưu vào thư mục khác.

windows.notice.everythingsavedonthispcisgoing = mọi thứ đã lưu trên PC này đang đi vào nhật ký của bạn.

windows.notice.everythingyouturnedonisgoinginto = mọi thứ bạn bật đang đi vào nhật ký của bạn trở lại.

windows.notice.intakeisrunningagain = việc tiếp nhận đang chạy lại

windows.notice.intakeranintoaproblem = việc tiếp nhận gặp sự cố

windows.notice.itsgoingintoyourjournalagain = đang đi vào nhật ký của bạn trở lại.

windows.notice.solstoneisstilloneverythingissaved = solstone vẫn đang bật. mọi thứ được lưu trên PC này và đi vào nhật ký của bạn khi kết nối lại được.

windows.notice.theisback = { $value } đã hoạt động lại

windows.notice.theneedsyourpermission = { $value } cần bạn cấp quyền

windows.notice.thesolstoneiconinthetaskbarsays = biểu tượng solstone trên thanh tác vụ cho biết có sự cố gì.

windows.notice.windowsprivacysettingsareblockingitturn = cài đặt quyền riêng tư của windows đang chặn mục này. bật quyền truy cập { $value } cho ứng dụng máy tính để mục này đi vào nhật ký của bạn trở lại.

windows.notice.yourjournalisbackinreach = nhật ký của bạn đã kết nối lại được

windows.notice.yourjournalisoutofreach = không kết nối được tới nhật ký của bạn

windows.notices.apionly = lịch sử thông báo chưa sẵn sàng trong nhật ký của bạn. cập nhật nhật ký để mở tại đây.

windows.notices.body = mở thông báo trong nhật ký của bạn.

windows.notices.denied = thông báo windows đã tắt đối với solstone. mở Cài đặt > Hệ thống > Thông báo để bật.

windows.notices.deniedcta = mở cài đặt windows

windows.notices.device.offline.body = mọi thứ đã lưu vẫn ở trên PC này trong lúc không kết nối được tới nhật ký của bạn.

windows.notices.device.offline.recovered = PC này đã kết nối lại ngay khi tới được nhật ký của bạn.

windows.notices.device.offline.title = PC này không kết nối được tới nhật ký của bạn

windows.notices.device.permission.body = windows đã chặn quyền truy cập vào một nguồn. kiểm tra nguồn và cài đặt quyền riêng tư của windows.

windows.notices.device.permission.recovered = cảnh báo quyền đã biến mất. kiểm tra nguồn để xem mục nào đang bật.

windows.notices.device.permission.title = một nguồn trên PC này cần quyền

windows.notices.device.resolved = đã giải quyết

windows.notices.device.stopped.body = việc tiếp nhận gặp sự cố. kiểm tra biểu tượng solstone trên thanh tác vụ nếu cảnh báo chưa biến mất.

windows.notices.device.stopped.recovered = sự cố đã được giải quyết và việc tiếp nhận đã chạy lại.

windows.notices.device.stopped.title = việc tiếp nhận gặp sự cố trên PC này

windows.notices.history = lịch sử thông báo

windows.notices.locked = nhật ký của bạn đã khóa. mở nhật ký để mở khóa và đọc thông báo.

windows.notices.off = đang tắt. bạn vẫn có thể mở lịch sử thông báo lúc nào cũng được.

windows.notices.offline = hiện không kết nối được tới nhật ký của bạn.

windows.notices.older = cập nhật nhật ký của bạn để đọc lịch sử thông báo.

windows.notices.on = đang bật. thông báo mới hiện trên windows và tự biến mất ở lần đồng bộ tiếp theo sau khi bạn đọc ở nơi khác.

windows.notices.open = mở lịch sử thông báo

windows.notices.recovery = không mở được thông báo đó. mở lịch sử thông báo để xem.

windows.notices.section = thông báo

windows.notices.toggle = thông báo trên PC này

windows.notices.unpaired = ghép nối nhật ký trước để đọc lịch sử thông báo.

windows.obsidian.chooseobsidianvault = chọn vault Obsidian của bạn

windows.obsidian.vault = vault

windows.obsidian.warning = nhật ký của bạn đã có vault tên { $vault } từ thiết bị khác. nếu bạn tiếp tục, thay đổi từ cả hai thiết bị sẽ đi vào nhật ký của bạn.

windows.obsidian.warningdate = nhật ký của bạn đã có vault tên { $vault } từ thiết bị khác, cập nhật lần cuối { $date }. nếu bạn tiếp tục, thay đổi từ cả hai thiết bị sẽ đi vào nhật ký của bạn.

windows.obsidian.warningdevice = nhật ký của bạn đã có vault tên { $vault } từ { $device }. nếu bạn tiếp tục, thay đổi từ cả hai thiết bị sẽ đi vào nhật ký của bạn.

windows.obsidian.warningdevicedate = nhật ký của bạn đã có vault tên { $vault } từ { $device }, cập nhật lần cuối { $date }. nếu bạn tiếp tục, thay đổi từ cả hai thiết bị sẽ đi vào nhật ký của bạn.

windows.pair.abandon = ghép nối lại từ đầu?

windows.pair.abandonbody = ghép nối lại từ đầu sẽ xóa lần ghép nối chưa xong này tại đây. bạn sẽ cần liên kết mới từ nhật ký của bạn.

windows.pair.alreadypaired = PC này đã ghép nối rồi. ghép nối hiện tại không thay đổi.

windows.pair.checking = đang kiểm tra kết nối…

windows.pair.compare = đối chiếu cả hai hình, màu sắc và góc của hai hình, cùng cả hai từ với dấu nhận biết trong trang kết nối mạng của nhật ký.

windows.pair.details = dấu nhận biết đầy đủ

windows.pair.disconnect = ngắt kết nối PC này

windows.pair.disconnectbody = những gì đã đến nhật ký của bạn vẫn ở đó. không còn gì từ PC này đi vào nhật ký của bạn nữa, và mọi thứ còn chờ sẽ đi tới nhật ký bạn ghép nối tiếp theo. nhật ký của bạn có thể vẫn liệt kê PC này cho đến khi bạn gỡ ở đó.

windows.pair.disconnectconfirm = ngắt kết nối PC này?

windows.pair.disconnectfailed = không ngắt kết nối xong PC này được. thử lại.

windows.pair.disconnectfirst = PC này đã ghép nối rồi. ngắt kết nối PC này trước để ghép nối nhật ký mới. ghép nối hiện tại không thay đổi.

windows.pair.ended = ghép nối này đã kết thúc

windows.pair.endedbody = thiết bị này cần ghép nối mới để kết nối tới nhật ký của bạn.

windows.pair.full = { $color1 } { $picture1 } { $angle1 }° · { $color2 } { $picture2 } { $angle2 }° · { $word1 } · { $word2 }

windows.pair.insecure = liên kết này dùng địa chỉ máy chủ chuyển tiếp không có HTTPS. lấy liên kết ghép nối mới từ nhật ký của bạn.

windows.pair.interrupted = việc ghép nối đã dừng trước khi bạn kiểm tra dấu nhận biết. mở liên kết mới từ nhật ký của bạn.

windows.pair.invalid = liên kết ghép nối này không dùng được. lấy liên kết mới từ nhật ký của bạn.

windows.pair.keep = giữ lần thử này

windows.pair.keeppaired = giữ ghép nối

windows.pair.link = dùng liên kết mới

windows.pair.local = ghép nối với nhật ký trên máy tính này?

windows.pair.localcheck = kiểm tra dấu nhận biết trong trang kết nối mạng của nhật ký trước khi ghép nối.

windows.pair.localfail = không xác minh được nhật ký trên máy tính này. mở nhật ký dưới cùng tài khoản đăng nhập máy tính rồi thử lại.

windows.pair.localmismatch = nhật ký trên máy tính này không khớp với liên kết ghép nối. bắt đầu lại từ nhật ký của bạn.

windows.pair.mismatch = hai dấu nhận biết không khớp. lấy liên kết ghép nối mới từ nhật ký của bạn.

windows.pair.pending = tiến độ của bạn vẫn ở trên thiết bị này. thử lại để ghép nối xong.

windows.pair.restart = ghép nối lại từ đầu

windows.pair.retained = ghép nối của bạn vẫn ở trên thiết bị này. kiểm tra xem nhật ký của bạn có đang chạy không rồi thử lại.

windows.pair.storagebody = không đọc được hoặc không lưu được chi tiết ghép nối trên PC này.

windows.pair.unfinished = việc ghép nối chưa được xác nhận

windows.pair.unknown = không xác minh được kết nối

windows.pair.unreadable = không hiện được dấu nhận biết của nhật ký. thử lại trước khi ghép nối.

windows.pill.held = xác nhận dấu nhận biết

windows.pill.heldwaitingcount = { $count ->
   *[other] xác nhận dấu nhận biết · { $count } mục đang chờ
}

windows.pill.offline = ngoại tuyến

windows.pill.offlinewaitingcount = { $count ->
   *[other] ngoại tuyến · { $count } mục đang chờ
}

windows.pill.readytoreviewcount = { $count ->
   *[other] { $count } bản nhập sẵn sàng để xem lại
}

windows.pill.refused = ghép nối lại

windows.pill.refusedwaitingcount = { $count ->
   *[other] ghép nối lại · { $count } mục đang chờ
}

windows.pill.syncingcount = { $count ->
   *[other] { $count } mục đang đồng bộ
}

windows.pill.syncinglinger = đang đồng bộ

windows.pill.syncpaused = đã tạm dừng đồng bộ

windows.pill.syncpausedwaitingcount = { $count ->
   *[other] đã tạm dừng đồng bộ · { $count } mục đang chờ
}

windows.pill.waitingcount = { $count ->
   *[other] { $count } mục đang chờ
}

windows.quantity.hours = { $count ->
   *[other] { $display } giờ
}

windows.quantity.items = { $count ->
   *[other] { $display } mục
}

windows.quantity.minutes = { $count ->
   *[other] { $display } phút
}

windows.quantity.notes = { $count ->
   *[other] { $display } ghi chú
}

windows.quantity.pages = { $count ->
   *[other] { $display } trang
}

windows.quantity.screenshots = { $count ->
   *[other] { $display } ảnh chụp màn hình
}

windows.screen.activitydegradeddetail = việc tiếp nhận hoạt động đã dừng trên PC này. tắt hoạt động nếu bạn chưa cần lúc này.

windows.screen.activityfaultdetail = việc tiếp nhận hoạt động đã dừng sau khi thử lại. khởi động lại việc tiếp nhận để thử lại.

windows.screen.activityfaulttile = việc tiếp nhận hoạt động đã dừng.

windows.screen.faultdetail = việc tiếp nhận màn hình đã dừng sau khi thử lại. khởi động lại việc tiếp nhận để thử lại.

windows.screen.faulttile = việc tiếp nhận màn hình đã dừng.

windows.screen.policyfaultdetail = việc tiếp nhận màn hình và thông tin chi tiết về ứng dụng, cửa sổ và trang dừng khi không đọc được danh sách không đưa vào của bạn. đặt lại về danh sách mặc định.

windows.screen.policyfaulttile = không đọc được danh sách không đưa vào của bạn.

windows.screen.resetexclusions = đặt lại danh sách không đưa vào

windows.screen.resetexclusionsfailed = không lưu được danh sách không đưa vào của bạn. kiểm tra dung lượng trống trên PC này, rồi thử lại.

windows.screen.turnoffactivity = tắt hoạt động

windows.screenshots.bringcount = { $count ->
   *[other] đưa vào { $display } ảnh chụp màn hình
}

windows.screenshots.cantcount = { $count ->
   *[other] { $display } ảnh chụp màn hình không vào được nên vẫn nằm trong thư mục.
}

windows.screenshots.unreadable = không đọc được { $folder }.

windows.screenshots.unreadablecount = { $count ->
   *[other] không đọc được { $display } ảnh chụp màn hình.
}

windows.share.close = đóng

windows.share.image = hình ảnh được chia sẻ

windows.share.many = đưa các mục này vào nhật ký của bạn?

windows.share.one = đưa mục này vào nhật ký của bạn?

windows.share.text = văn bản được chia sẻ

windows.share.uncertain = kiểm tra mục nhập trong ứng dụng solstone để xem những gì đã được lưu trước khi chia sẻ lại.

windows.share.unsupported = chia sẻ văn bản, hình ảnh hoặc tệp.

windows.sharedsources.also = cũng có trên

windows.sharedsources.labelage = { $label } · { $relative }

windows.sharedsources.labelstate = { $label } · { $state }

windows.sharedsources.labelstateage = { $label } · { $state } · { $relative }

windows.sharedsources.many = từ { $count } thiết bị khác

windows.sharedsources.one = từ thiết bị khác

windows.sharedsources.stateage = { $state } · { $relative }

windows.socialjoin.checking = đang kiểm tra…

windows.socialjoin.discardinvite = bỏ lời mời

windows.socialjoin.needsupdatebody = lời mời này cần phiên bản nhật ký mới hơn có hỗ trợ chia sẻ. lời mời vẫn được lưu trên thiết bị này nên bạn không cần nhờ gửi lại. cập nhật nhật ký của bạn xong thì thử lại.

windows.socialjoin.needsupdatetitle = nhật ký của bạn chưa mở được lời mời này

windows.socialjoin.notreadybody = nhật ký của bạn vẫn đang được thiết lập hoặc khôi phục. lời mời vẫn được lưu trên thiết bị này nên bạn không cần nhờ gửi lại. hoàn tất trong nhật ký của bạn, rồi thử lại.

windows.socialjoin.notreadytitle = nhật ký của bạn chưa sẵn sàng

windows.socialjoin.openyourjournal = mở nhật ký của bạn

windows.socialjoin.stillneedsupdate = vừa kiểm tra xong. nhật ký của bạn vẫn chưa mở được lời mời này.

windows.socialjoin.stillnotready = vừa kiểm tra xong. nhật ký của bạn vẫn đang được thiết lập hoặc khôi phục.

windows.socialjoin.unreachable = lúc này không kiểm tra được nhật ký của bạn. lời mời vẫn được lưu trên thiết bị này. thử lại sau một lát.

windows.technical.listfailed = lúc này không đọc được các mục đang giữ.

windows.technical.onthisdevice = trên PC này

windows.technical.quarantinenote = các mục không lưu xong hoặc không vào được nhật ký của bạn. các mục này vẫn ở đây trừ khi bạn xóa.

windows.technical.refusedcount = { $count ->
   *[other] { $count } mục chờ lâu hơn trước khi thử lại.
}

windows.technical.remove = xóa

windows.technical.removeconfirm = xóa khỏi PC này?

windows.technical.removefailed = lúc này không xóa được mục này.

windows.tile.menu.manage = quản lý trong mục ô

windows.tile.menu.moreoptions = tùy chọn khác

windows.tile.menu.reload = tải lại

windows.tile.menu.reloadtile = tải lại ô

windows.tile.notice.busy = quá nhiều ô đang mở trong nhật ký của bạn. đóng bớt ô không dùng hoặc thử lại sau.

windows.tile.notice.caption = ô

windows.tile.notice.closed = ô này đã đóng. mở lại từ trang chính nếu vẫn còn.

windows.tile.notice.gate = ô cần phiên bản Microsoft Edge WebView2 mới hơn để mở.

windows.tile.notice.offline = hiện không kết nối được tới nhật ký của bạn. kết nối lại để mở ô này.

windows.tile.notice.unpaired = kết nối nhật ký để mở ô này.

windows.tile.window.title = { $name } · { $origin }

windows.time.checkedday = { $count ->
   *[other] đã kiểm tra { $display } ngày trước
}

windows.time.checkedhour = { $count ->
   *[other] đã kiểm tra { $display } giờ trước
}

windows.time.checkedminute = { $count ->
   *[other] đã kiểm tra { $display } phút trước
}

windows.time.nextsave = sau { $minutes }:{ $seconds }

windows.time.takenhours = { $count ->
   *[other] { $display } giờ trước
}

windows.tray.checkforupdates = kiểm tra cập nhật…

windows.tray.connectedallcaughtup = đã kết nối · đã xử lý xong tất cả

windows.tray.connectedwaitingcount = { $count ->
   *[other] đã kết nối · { $count } mục đang chờ
}

windows.tray.lessthanaminute = chưa tới một phút

windows.tray.needsarestart = cần khởi động lại

windows.tray.onbut = đang bật, nhưng { $needs }

windows.tray.onconnectedtoyourjournal = đang bật, đã kết nối tới nhật ký của bạn

windows.tray.onnotconnectedtoajournal = đang bật, chưa kết nối tới nhật ký

windows.tray.onsavedonthispc = đang bật, đã lưu trên PC này

windows.tray.solstonewaitingforyoutoconfirmyour = solstone · đang chờ bạn xác nhận dấu nhận biết của nhật ký

windows.tray.starting = đang khởi động…

windows.tray.storagefaultforowner = không lưu được trên PC này

windows.tray.text = { $tooltip } { $notice }

windows.tray.theneedspermissioninwindowssettings = { $value } cần cấp quyền trong cài đặt windows

windows.tray.thestoppedgoingintoyourjournal = { $value } đã ngừng đi vào nhật ký của bạn

windows.tray.unknownjournalseenat = thấy nhật ký không rõ tại { $name }

windows.tray.unknownjournalseenthroughtherelay = thấy nhật ký không rõ qua máy chủ chuyển tiếp

windows.tray.updateavailable = có bản cập nhật

windows.tray.updatecheckfailed = không kiểm tra được bản cập nhật

windows.tray.updateready = có bản cập nhật sẵn sàng · cài khi bạn thoát rồi mở lại

windows.ui.accesswasdenied = bị từ chối quyền truy cập.

windows.ui.accesswasdeniedcheckwindowspermissionsfor = bị từ chối quyền truy cập. kiểm tra quyền trên windows cho nguồn này, rồi thử lại.

windows.ui.activex474d1b75 = đang hoạt động:

windows.ui.activex68f50a9b = { $leading }· đang hoạt động

windows.ui.activex96879611 = đang hoạt động

windows.ui.activity = hoạt động

windows.ui.activityisstillon = hoạt động vẫn đang bật.

windows.ui.addappnameswindowtitlesandpage = thêm tên ứng dụng, tiêu đề cửa sổ và địa chỉ trang web, cùng việc bạn đang hoạt động hay đang rảnh, hoặc PC này đã khóa, vào nhật ký của bạn. mục này bật khi nguồn màn hình đang bật, và tạm dừng cùng nguồn màn hình. địa chỉ trang web gồm tên miền và đường dẫn, không gồm phần sau ? hoặc #.

windows.ui.addmore = thêm nguồn

windows.ui.addspdfsaudioimagesandtextyouchoosehereordropont = chọn tệp để đưa vào nhật ký của bạn, hoặc thả vào cửa sổ này.

windows.ui.addthesolstoneextension = thêm tiện ích mở rộng solstone.

windows.ui.addto = thêm vào { $value }

windows.ui.aglobalshortcuttopauseandresume = phím tắt toàn hệ thống để tạm dừng và tiếp tục tiếp nhận từ bất cứ đâu.

windows.ui.allcaughtup = đã xử lý xong tất cả

windows.ui.allofit = tất cả

windows.ui.allsourceson = mọi nguồn đang bật

windows.ui.alouderinputforquietmicrophoneschanges = tăng âm lượng đầu vào cho micrô nhỏ tiếng. thay đổi có hiệu lực ngay. tăng mạnh hơn có thể lẫn thêm tiếng ồn nền trong phòng yên tĩnh.

windows.ui.alreadyonhome = đã có trên trang chính

windows.ui.amountsince = { $total }, từ { $date }

windows.ui.anewlinkfromyourjournalcanbepastedhere = có thể dán liên kết mới từ nhật ký của bạn tại đây.

windows.ui.anotherpairinglinkcouldnotbeadded = không thêm được liên kết ghép nối khác.

windows.ui.april = tháng 4

windows.ui.arg0 = { $leading }· { $arg0 }

windows.ui.arg0arg1 = { $arg0 }
    { $arg1 }

windows.ui.arg0arg1arg2 = { $arg1 } { $arg0 }, { $arg2 }

windows.ui.arg0bytes = { $arg0 } byte

windows.ui.arg0gb = { $arg0 } GB

windows.ui.arg0kb = { $arg0 } KB

windows.ui.arg0kbx75b11ba1 = { $arg0 } KB

windows.ui.arg0mb = { $arg0 } MB

windows.ui.arg0mbxff882f00 = { $arg0 } MB

windows.ui.arg0minago = { $arg0 } phút trước

windows.ui.arg0needsattention = { $arg0 } cần bạn xem

windows.ui.arg0ofarg1inyourjournal = { $arg0 }/{ $arg1 } trong nhật ký của bạn

windows.ui.arg0tb = { $arg0 } TB

windows.ui.arg0x211b8ba1 = { $arg0 }%

windows.ui.ascreenshotalreadyinyourjournalstaysthereifyoude = ảnh chụp màn hình đã có trong nhật ký của bạn vẫn ở đó nếu bạn xóa khỏi thư mục.

windows.ui.ascreenshotthatsonlycopiedtotheclipboardisntsave = ảnh chụp màn hình chỉ sao chép vào bảng nhớ tạm sẽ không được lưu, nên không vào nhật ký.

windows.ui.asegmentisa5minutelocal = một đoạn là gói 5 phút trên máy, nằm tại đây cho đến khi nhật ký của bạn nhận được.

windows.ui.attentionneeded = cần bạn xem

windows.ui.audio = âm thanh

windows.ui.august = tháng 8

windows.ui.automaticchecksareoff = tự động kiểm tra đang tắt

windows.ui.automaticchecksareon = tự động kiểm tra đang bật

windows.ui.awindowthatclosesormovescan = cửa sổ vừa đóng hoặc di chuyển có thể xuất hiện tối đa một khung hình trước khi quy tắc bỏ qua có hiệu lực.

windows.ui.backgrounddatauserestricted = việc dùng dữ liệu trong nền đang bị hạn chế

windows.ui.browsers = trình duyệt

windows.ui.browserstateunavailable = hiện không có trạng thái trình duyệt. thử lại sau một lát.

windows.ui.change = thay đổi

windows.ui.checkedjustnow = vừa kiểm tra

windows.ui.checkforupdates = kiểm tra cập nhật

windows.ui.checking = đang kiểm tra…

windows.ui.checkingforupdates = đang kiểm tra cập nhật…

windows.ui.checkingword = đang kiểm tra…

windows.ui.checkingyourjournal = đang kiểm tra nhật ký của bạn.

windows.ui.chooseafolder = chọn thư mục.

windows.ui.chooseafolderxdbec742d = chọn thư mục…

windows.ui.chooseanapptoexclude = chọn ứng dụng không đưa vào nhật ký

windows.ui.choosearunningapp = chọn ứng dụng đang chạy…

windows.ui.choosefiles = chọn tệp…

windows.ui.choosefolder = chọn thư mục

windows.ui.choosehowfarbacktostartthenbringthemin = chọn lùi lại bao xa để bắt đầu, rồi đưa vào nhật ký.

windows.ui.choosethefolderyourscreenshotssaveto = chọn thư mục lưu ảnh chụp màn hình của bạn

windows.ui.choosewhatstaysoutofyourjournal = chọn những gì không đưa vào nhật ký của bạn. thay đổi có hiệu lực ngay.

windows.ui.claimednotverified = tự khai, chưa xác minh

windows.ui.clickthenpressyourshortcut = nhấp, rồi nhấn phím tắt của bạn

windows.ui.closenavigation = đóng điều hướng

windows.ui.computersound = âm thanh máy tính

windows.ui.computersoundlevel = mức âm thanh máy tính

windows.ui.confirmthemark = xác nhận dấu nhận biết

windows.ui.confirmyourjournalsmarktoopen = xác nhận dấu nhận biết của nhật ký để mở

windows.ui.connectajournal = kết nối nhật ký

windows.ui.connected = đã kết nối

windows.ui.connectedto = đã kết nối tới { $value }

windows.ui.connecting = đang kết nối…

windows.ui.connectingx3d6df245 = đang kết nối

windows.ui.connection = kết nối

windows.ui.connecttoyourjournal = kết nối tới nhật ký của bạn

windows.ui.connectyourjournal = kết nối nhật ký của bạn

windows.ui.continuethisconnection = tiếp tục kết nối này

windows.ui.copied = đã sao chép

windows.ui.copythefulllinkfromyourchatandopenitagain = sao chép toàn bộ liên kết từ cuộc trò chuyện của bạn rồi mở lại.

windows.ui.couldnotpausetryagain = không tạm dừng được. thử lại.

windows.ui.couldnotresumetryagain = không tiếp tục được. thử lại.

windows.ui.couldnotsavethischoiceitmay = không lưu được lựa chọn này. lựa chọn có thể thay đổi sau khi khởi động lại. thử lại.

windows.ui.couldnotsavethisdismissaltryagain = không lưu được thao tác bỏ qua này. thử lại.

windows.ui.couldnotsaveturningthisoffitisoffnowbutmayturnon = không lưu được thao tác tắt mục này. mục hiện đã tắt, nhưng có thể tự bật lại sau khi khởi động lại. thử lại.

windows.ui.couldnotsaveturningthisonitstaysofftryagain = không lưu được thao tác bật mục này. mục vẫn tắt. thử lại.

windows.ui.couldnotsaveyoursetupprogresstry = không lưu được tiến độ thiết lập của bạn. thử lại.

windows.ui.couldnotupdatestartatlogin = không cập nhật được cài đặt khởi động cùng máy

windows.ui.couldntcheckforupdates = không kiểm tra được cập nhật

windows.ui.couldntcheckforupdatessolstonewas = không kiểm tra được cập nhật. đã thấy solstone { $v } trước đó

windows.ui.couldntcountyourscreenshots = không đếm được ảnh chụp màn hình của bạn.

windows.ui.couldntdownloadsolstone = không tải xuống được solstone { $value }

windows.ui.couldntdownloadupdate = không tải xuống được bản cập nhật

windows.ui.couldntfindascreenshotsfolderonthispcchoosethefo = không tìm thấy thư mục Ảnh chụp màn hình trên PC này. chọn thư mục lưu ảnh chụp màn hình của bạn.

windows.ui.couldntfinishdiscardingwhatsleft = không bỏ xong được. phần còn lại vẫn ở trên PC này.

windows.ui.couldntinstallupdate = không cài được bản cập nhật

windows.ui.couldntloadthesolstoneapps = không tải được trạng thái của ứng dụng solstone lúc này.

windows.ui.couldntopenthestorepagein = không mở được trang cửa hàng trong { $value }. thử lại sau một lát.

windows.ui.couldntopenyourjournal = không mở được nhật ký của bạn.

windows.ui.couldntopenyourjournaltryagain = không mở được nhật ký của bạn. thử lại.

windows.ui.couldntreachyourjournaloveryour = không kết nối được tới nhật ký của bạn qua mạng riêng. vào cùng Wi-Fi với nhật ký của bạn, rồi thử lại bằng liên kết ghép nối mới từ nhật ký.

windows.ui.couldntreadimportsonthisdevicenothinghasbeenremo = không đọc được các bản nhập trên PC này. chưa có gì bị gỡ.

windows.ui.couldntreadyoursavedsourcechoices = không đọc được các lựa chọn nguồn đã lưu của bạn. các nguồn đang tắt. chọn lại nguồn trong cài đặt.

windows.ui.couldntregisterthatshortcut = không gán được phím tắt đó

windows.ui.couldntremovethistryagain = không gỡ được mục này. thử lại.

windows.ui.couldntturntryagain = không bật được mục này. thử lại.

windows.ui.couldntverifyjournalsonothing = không xác minh được nhật ký của bạn nên chưa có gì kết nối. thử lại, hoặc dán liên kết ghép nối.

windows.ui.dayago = { $count ->
   *[other] { $count } ngày trước
}

windows.ui.december = tháng 12

windows.ui.deliveredcount = { $count ->
   *[other] đã gửi { $count }
}

windows.ui.desktopactivity = hoạt động trên máy tính

windows.ui.devicechoice = lựa chọn thiết bị

windows.ui.devicepriority = thứ tự ưu tiên thiết bị

windows.ui.disable = tắt

windows.ui.dontstartatlogin = không khởi động cùng máy

windows.ui.downloaddeferredconnectionstatusunknown = tạm hoãn tải xuống: không rõ trạng thái kết nối

windows.ui.downloaddeferredmeteredconnection = tạm hoãn tải xuống trên kết nối có giới hạn dữ liệu

windows.ui.downloaddeferredwhileroaming = tạm hoãn tải xuống khi chuyển vùng

windows.ui.downloadingsolstone = đang tải xuống solstone { $v }

windows.ui.downloadthelatestfromsolstoneappdownloadwindows = tải xuống bản mới nhất từ solstone.app/download/windows

windows.ui.edgeandfirefoxsettoenglish = Edge và Firefox đặt ngôn ngữ tiếng Anh

windows.ui.enable = bật

windows.ui.enablethepauseresumeshortcut = bật phím tắt tạm dừng / tiếp tục

windows.ui.errorword = lỗi

windows.ui.esctocancel = esc để hủy

windows.ui.everypicturesavedinarg0comesinnotonlyyourscreens = mọi ảnh lưu trong { $arg0 } đều vào nhật ký, không chỉ ảnh chụp màn hình của bạn.

windows.ui.everythingisinyourjournal = mọi thứ đã ở trong nhật ký của bạn

windows.ui.exclude = không đưa vào

windows.ui.exclusionactivity = phần không đưa vào

windows.ui.failedtoacquiresetuplock = hiện chưa thiết lập được. khởi động lại ứng dụng solstone rồi thử lại.

windows.ui.february = tháng 2

windows.ui.file = tệp

windows.ui.files = tệp

windows.ui.finishconnecting = hoàn tất kết nối

windows.ui.finishconnectingtoyourjournal = hoàn tất kết nối tới nhật ký của bạn

windows.ui.finishthecurrentconnectionthentryagain = hoàn tất kết nối hiện tại, rồi thử lại.

windows.ui.folder = thư mục

windows.ui.foundjournalpc = đã tìm thấy nhật ký của bạn trên PC này

windows.ui.from = từ { $value }

windows.ui.frombeforetoday = từ trước hôm nay

windows.ui.gettingready = đang chuẩn bị…

windows.ui.gettingreadyconnectingtoyourjournal = đang chuẩn bị. đang kết nối tới nhật ký của bạn.

windows.ui.gettingthisdeviceready = đang chuẩn bị PC này

windows.ui.globalshortcut = phím tắt toàn hệ thống

windows.ui.goesalongwithit = đi kèm với mục này

windows.ui.goodafternoon = chào buổi chiều

windows.ui.goodevening = chào buổi tối

windows.ui.goodlateafternoon = chào buổi chiều

windows.ui.goodmorning = chào buổi sáng

windows.ui.holdoneormoreofctrlalt = giữ một hoặc nhiều phím Ctrl, Alt, Shift hoặc Win rồi nhấn một phím.

windows.ui.home = trang chính

windows.ui.homex4e7a5cec = ‹ trang chính

windows.ui.hourago = { $count ->
   *[other] { $count } giờ trước
}

windows.ui.hourscount = { $count ->
   *[other] { $count } giờ
}

windows.ui.howoftentocheckforupdates = tần suất kiểm tra cập nhật

windows.ui.idle = đang rảnh

windows.ui.ifyouhaventyetaddthe = nếu chưa, hãy thêm tiện ích mở rộng solstone vào trình duyệt trên PC này. những gì bạn chia sẻ sẽ đi vào nhật ký của bạn.

windows.ui.import = nhập

windows.ui.importswaitonthisdeviceuntilyouconnectajournal = bản nhập chờ trên thiết bị này cho đến khi bạn kết nối nhật ký.

windows.ui.importswaituntilyouconfirmyourjournalsmark = bản nhập chờ cho đến khi bạn xác nhận dấu nhận biết của nhật ký.

windows.ui.importswaituntilyourjournalisupdated = bản nhập chờ cho đến khi nhật ký của bạn được cập nhật.

windows.ui.inputgain = độ khuếch đại đầu vào

windows.ui.installing = đang cài…

windows.ui.installingsolstone = đang cài solstone { $v }…

windows.ui.inyourjournal = đã đến nhật ký của bạn.

windows.ui.inyourjournalchoosepairadeviceandpastethelinkher = trong nhật ký của bạn, chọn "ghép nối thiết bị" rồi dán liên kết vào đây.

windows.ui.itinstallsthenexttimethesolstoneappstartsincludi = bản cập nhật sẽ cài vào lần tới ứng dụng solstone khởi động, kể cả khi bạn đăng nhập vào windows

windows.ui.itslargerthanyourjournaltakes = tệp lớn hơn mức nhật ký của bạn nhận

windows.ui.january = tháng 1

windows.ui.journaldetails = chi tiết nhật ký

windows.ui.journallastreached = lần cuối kết nối được tới nhật ký

windows.ui.journalneedsupdatebeforecantake = nhật ký của bạn cần cập nhật trước khi nhận được các ghi chú này. các ghi chú đang chờ trên máy tính này.

windows.ui.journalsync = đồng bộ nhật ký

windows.ui.journalupdateneeded = cần cập nhật nhật ký

windows.ui.journalversion = phiên bản nhật ký

windows.ui.july = tháng 7

windows.ui.june = tháng 6

windows.ui.keeponwhilepausedorscreenis = vẫn bật khi tạm dừng hoặc khi nguồn màn hình đang tắt

windows.ui.keepprivatewindowsoutofyourjournal = không đưa cửa sổ riêng tư vào nhật ký của bạn: Edge và Firefox đặt ngôn ngữ tiếng Anh

windows.ui.keptonthispc = đang giữ trên PC này

windows.ui.keptonthispcnotreachingyour = đang giữ trên PC này, hiện chưa kết nối được tới nhật ký của bạn

windows.ui.key.alt = Alt

windows.ui.key.ctrl = Ctrl

windows.ui.key.shift = Shift

windows.ui.key.space = dấu cách

windows.ui.key.win = Win

windows.ui.label = chưa ghép nối. ghép nối để đồng bộ nhật ký của bạn

windows.ui.lastchecked = kiểm tra lần cuối

windows.ui.lastreached = kết nối lần cuối

windows.ui.lasttakenin = nhận lần cuối

windows.ui.leftout = không đưa vào

windows.ui.madebysolpbc = do sol pbc làm.

windows.ui.march = tháng 3

windows.ui.mark = dấu nhận biết

windows.ui.markunavailable = dấu nhận biết·không có sẵn

windows.ui.markunavailablex5acbd11e = dấu nhận biết · không có sẵn

windows.ui.may = tháng 5

windows.ui.microphone = micrô

windows.ui.microphonelevel = mức âm lượng micrô

windows.ui.microphones = micrô

windows.ui.minuteago = { $count ->
   *[other] { $count } phút trước
}

windows.ui.minutescount = { $count ->
   *[other] { $count } phút
}

windows.ui.moreaboutthis = tìm hiểu thêm về mục này

windows.ui.moreimports = thêm bản nhập

windows.ui.movedown = chuyển { $name } xuống

windows.ui.moveup = chuyển { $name } lên

windows.ui.n1passwordbitwardenandtheotherpasswordmanager = 1Password, Bitwarden và các trình quản lý mật khẩu khác có trong danh sách cài đặt đều được bỏ qua, nhưng trình quản lý mật khẩu trong trình duyệt thì không. bạn có thể tạm dừng bất cứ lúc nào.

windows.ui.needsattentionword = cần bạn xem

windows.ui.needspermission = cần quyền

windows.ui.next = tiếp

windows.ui.nextsave = lần lưu tiếp theo

windows.ui.nobrowserconnectednow = hiện chưa có trình duyệt nào kết nối

windows.ui.nocredentialaccess = PC này không đọc được kết nối đã lưu. khởi động lại ứng dụng solstone rồi thử lại.

windows.ui.noexclusionsactive = chưa có mục không đưa vào nào đang bật

windows.ui.noidentitypresented = không hiển thị danh tính

windows.ui.noinputdevice = không có thiết bị đầu vào

windows.ui.nokeywordsyet = chưa có từ khóa nào

windows.ui.nolocaljournaltoconnectto = không tìm thấy nhật ký trên PC này. mở nhật ký của bạn hoặc dán liên kết ghép nối.

windows.ui.nomicrophonefound = không tìm thấy micrô.

windows.ui.nomicrophoneinputdevices = không có thiết bị micrô đầu vào

windows.ui.nomicrophoneisavailableconnectorenableoneinwindo = không có micrô nào. kết nối hoặc bật một micrô trong cài đặt âm thanh windows. ứng dụng solstone sẽ tự bắt đầu dùng micrô đó.

windows.ui.nonedisplay = không có

windows.ui.nootherappsrunning = không có ứng dụng nào khác đang chạy

windows.ui.noroommorerightnownew = hiện hết chỗ chứa thêm. trang mới sẽ lại được nhận khi có chỗ.

windows.ui.noshortcutset = chưa đặt phím tắt

windows.ui.nosoundoutputfound = không tìm thấy đầu ra âm thanh.

windows.ui.nosoundoutputisavailableconnectorenableoneinwind = không có đầu ra âm thanh nào. kết nối hoặc bật một đầu ra âm thanh trong cài đặt âm thanh windows. ứng dụng solstone sẽ tự bắt đầu dùng đầu ra đó.

windows.ui.notanswered = chưa trả lời

windows.ui.notavailable = không có sẵn

windows.ui.notavailablerightnow = hiện không có sẵn.

windows.ui.notcheckedforupdatesyet = chưa kiểm tra cập nhật

windows.ui.notesinjournal = { $count ->
   *[other] { $sent }/{ $found } ghi chú trong nhật ký của bạn
}

windows.ui.notgoingtoyourjournalrightnoweachonesayswhy = hiện chưa đi vào nhật ký của bạn. từng mục có ghi lý do.

windows.ui.nothingexcludedyet = danh sách không đưa vào đang trống

windows.ui.nothingfrombeforetoday = không lấy gì từ trước hôm nay

windows.ui.nothingwassavedonthisdevice = chưa có gì được lưu trên thiết bị này.

windows.ui.nothingyet = chưa có gì

windows.ui.nothingyetxec5a8da6 = chưa có gì.

windows.ui.notonthiscomputer = không có trên máy tính này

windows.ui.notpresented = không · hiển thị

windows.ui.notreachingyourjournalrightnow = hiện không kết nối được tới nhật ký của bạn

windows.ui.notreported = chưa báo về

windows.ui.notyet = chưa

windows.ui.nousagedataiseversentupdate = lần kiểm tra cập nhật lấy tệp cập nhật đã ký từ updates.solstone.app và để lại log máy chủ thông thường, như khi bạn vào bất kỳ trang web nào. không gửi dữ liệu sử dụng.

windows.ui.november = tháng 11

windows.ui.october = tháng 10

windows.ui.offline = ngoại tuyến

windows.ui.onlywhatthesolstoneappcantellisascreenshotcomesi = chỉ những gì ứng dụng solstone nhận ra là ảnh chụp màn hình mới vào nhật ký.

windows.ui.onthesitesyouallowthesolstoneextensiontakesinthe = trên các trang web bạn cho phép, tiện ích mở rộng solstone nhận văn bản và bố cục sơ lược của trang, và tất cả đi vào nhật ký của bạn.

windows.ui.onthisdevice = trên thiết bị này

windows.ui.openfolder = mở thư mục

windows.ui.opennavigation = mở điều hướng

windows.ui.opensettings = mở cài đặt

windows.ui.opensoundsettings = mở cài đặt âm thanh

windows.ui.openwindowssettings = mở cài đặt windows

windows.ui.otherfilesinarg0staywheretheyare = các tệp khác trong { $arg0 } vẫn ở nguyên chỗ cũ.

windows.ui.pageaddresses = địa chỉ trang web

windows.ui.pageaddressesedgeandchrome = địa chỉ trang web (Edge và Chrome)

windows.ui.pairagain = ghép nối lại

windows.ui.pairedwith = đã ghép nối với { $value }

windows.ui.pairing = ghép nối

windows.ui.pairingcancellednothingthispchaskept = đã dừng ghép nối. dán liên kết mới từ nhật ký của bạn khi bạn sẵn sàng.

windows.ui.pairingdidntgothroughgeta = không ghép nối được. lấy liên kết ghép nối mới từ nhật ký của bạn rồi thử lại.

windows.ui.pairinglinkfromyourjournal = liên kết ghép nối từ nhật ký của bạn

windows.ui.pairthispctoyourjournalto = ghép nối PC này với nhật ký của bạn để mở

windows.ui.pairtodelivertoyourjournal = ghép nối để gửi vào nhật ký của bạn

windows.ui.pairwithyourjournalfirst = ghép nối với nhật ký của bạn trước

windows.ui.partvaultcantberead = một phần của vault này không đọc được. kiểm tra quyền của các thư mục bên trong vault. phần còn lại của vault vẫn tiếp tục đi vào nhật ký của bạn.

windows.ui.pausedhoursleft = { $count ->
   *[other] đã tạm dừng, còn { $count } giờ
}

windows.ui.pausedhoursminutesleft = đã tạm dừng, còn { $hours } { $minutes }

windows.ui.pausedlessthanaminuteleft = đã tạm dừng, còn chưa tới một phút

windows.ui.pausedminutesleft = { $count ->
   *[other] đã tạm dừng, còn { $count } phút
}

windows.ui.pauseduntilyouresume = đã tạm dừng cho đến khi bạn tiếp tục

windows.ui.pausedwiththerestofthesolstone = đã tạm dừng cùng phần còn lại của ứng dụng solstone. tạm dừng không ngăn những gì đã nhận đi vào nhật ký.

windows.ui.pausedword = đã tạm dừng

windows.ui.pausedxa7a9dc5b = đã tạm dừng

windows.ui.pauseresume = tạm dừng / tiếp tục

windows.ui.pausesallsources = tạm dừng mọi nguồn.

windows.ui.pendingcount = { $count ->
   *[other] đang chờ { $count }
}

windows.ui.placeholder = dán liên kết ghép nối từ nhật ký của bạn

windows.ui.placeholder2 = một từ khóa, ví dụ: ngân hàng

windows.ui.pressyourshortcut = nhấn phím tắt của bạn…

windows.ui.previewpaused = đã tạm dừng xem trước

windows.ui.privacy = quyền riêng tư

windows.ui.privatewindows = cửa sổ riêng tư

windows.ui.progresstext = bước { $stepnum }/{ $totalsteps }

windows.ui.quitsolstone = thoát solstone

windows.ui.readytosetupword = sẵn sàng để thiết lập

windows.ui.recent = gần đây

windows.ui.relaunchtoinstall = mở lại để cài

windows.ui.remove = gỡ { $value }

windows.ui.removearg0 = gỡ { $arg0 }?

windows.ui.removex7e5608ab = gỡ

windows.ui.restartintake = khởi động lại tiếp nhận

windows.ui.retrying = đang thử lại { $value }

windows.ui.saveacopyofrecentlogs = lưu bản sao của log gần đây

windows.ui.savedonthisdevicearg0 = đã lưu trên thiết bị này: { $arg0 }

windows.ui.savingonthisdevicearg0ofarg1 = đang lưu trên thiết bị này: { $arg0 }/{ $arg1 }

windows.ui.screen = màn hình

windows.ui.screenalsoaddstheappsyouuse = nguồn màn hình cũng thêm các ứng dụng bạn dùng, kèm tiêu đề cửa sổ và địa chỉ trang web, vào nhật ký của bạn. bạn có thể tắt mục này trong cài đặt.

windows.ui.screenarg0computersoundarg1micarg2desktopactivit = màn hình: { $arg0 } · âm thanh máy tính: { $arg1 } · micrô: { $arg2 } · hoạt động trên máy tính: { $arg3 }

windows.ui.screenpreview = xem trước màn hình

windows.ui.screenshots = ảnh chụp màn hình

windows.ui.screenshotsalreadyinyourjournalarentbroughtinaga = ảnh chụp màn hình đã có trong nhật ký của bạn không được đưa vào lại.

windows.ui.screenshotsinjournal = { $count ->
   *[other] { $done }/{ $total } ảnh chụp màn hình trong nhật ký của bạn
}

windows.ui.screenshotsyoutakewhileitspauseddontcomein = ảnh chụp màn hình bạn chụp khi đang tạm dừng không vào nhật ký.

windows.ui.segmentsthathavenotreachedyourjournal = các đoạn chưa vào được nhật ký của bạn vẫn ở trên PC này cho đến khi nhật ký xác nhận đã nhận, hoặc cho đến khi bạn chọn xóa mục đang giữ trong chi tiết kỹ thuật.

windows.ui.selecteddevice = thiết bị đã chọn

windows.ui.sendingtoyourjournal = đang gửi tới nhật ký của bạn.

windows.ui.sendingword = đang gửi

windows.ui.september = tháng 9

windows.ui.set = đặt

windows.ui.settingupword = đang thiết lập

windows.ui.setupconnectionchanged = kết nối đã thay đổi trong lúc thiết lập. bắt đầu lại từ nhật ký của bạn.

windows.ui.setupisbusytryagainina = trình thiết lập đang bận. thử lại sau một lát.

windows.ui.setupprogresscouldnotbesaved = không lưu được tiến độ thiết lập trên PC này. kiểm tra dung lượng trống rồi thử lại.

windows.ui.setupsequenceisunavailableinthisbuild = quy trình thiết lập có hướng dẫn không có trong phiên bản ứng dụng solstone này. thay vào đó, kết nối từ nhật ký của bạn.

windows.ui.setupunavailable = hiện chưa thiết lập được. khởi động lại ứng dụng solstone rồi thử lại.

windows.ui.sharesoundfromthiscomputer = chia sẻ âm thanh từ PC này

windows.ui.shareyourscreen = chia sẻ màn hình của bạn

windows.ui.shortcut = phím tắt

windows.ui.shortcutsetbutturnedoff = đã đặt phím tắt nhưng đang tắt

windows.ui.skip = bỏ qua

windows.ui.sofar = đến hiện tại

windows.ui.solstoneappcantreadvault = ứng dụng solstone không đọc được vault này. kiểm tra xem thư mục vault có còn ở đó không và ổ đĩa chứa vault có đang kết nối không. không có gì thay đổi trong nhật ký của bạn khi chưa truy cập được vault.

windows.ui.solstoneappcouldntsaveits = ứng dụng solstone không lưu được vị trí đọc của vault này. kiểm tra xem máy tính này còn dung lượng trống không.

windows.ui.solstoneappdidntfindvault = ứng dụng solstone không tìm thấy vault nào trên máy tính này. chọn thư mục của vault.

windows.ui.solstoneapptakesnotesonevault = ứng dụng solstone nhận các ghi chú trong một vault trên máy tính này. tất cả đi vào nhật ký của bạn, rồi từng ghi chú đi vào khi thay đổi. vault của bạn vẫn giữ nguyên.

windows.ui.solstonearg0installsthenexttimethesolstoneappsta = solstone { $arg0 } sẽ cài vào lần tới ứng dụng solstone khởi động, kể cả khi bạn đăng nhập vào windows

windows.ui.solstoneisavailable = đã có solstone { $v }

windows.ui.solstoneisreadytoinstall = solstone { $v } đã sẵn sàng cài

windows.ui.solstonereadyinstall = solstone đã sẵn sàng cài

windows.ui.somenotescouldntgointo = một số ghi chú không vào được nhật ký của bạn. ứng dụng solstone sẽ thử lại vào lần khởi động tiếp theo.

windows.ui.somethingansweredpcatisnt = có nơi khác phản hồi PC này tại { $value }, và không phải nhật ký mà PC này đã ghép nối. đây có thể là thiết bị khác đang dùng địa chỉ đó, hoặc là nhật ký của bạn nếu danh tính của nhật ký đã được đặt lại. nếu dấu nhận biết dưới "nơi đã phản hồi" khớp với dấu nhận biết mà nhật ký đang hiện, hãy ghép nối lại PC này.

windows.ui.somethingansweredpcthroughrelayisn = có nơi khác phản hồi PC này qua máy chủ chuyển tiếp, và không phải nhật ký mà PC này đã ghép nối. điều này kém chắc chắn hơn kết nối trực tiếp. nếu dấu nhận biết dưới "nơi đã phản hồi" khớp với dấu nhận biết mà nhật ký đang hiện, hãy ghép nối lại PC này; nếu không, đừng ghép nối.

windows.ui.somethingotherthanyourjournalansweredcompare = một nơi khác đã phản hồi thay vì nhật ký của bạn

windows.ui.somethingyouwereaddingdidntfinishsavingadditagai = việc lưu mục bạn đang thêm không hoàn tất. thêm lại mục đó.

windows.ui.sourcesetupisunfinished = hoàn tất thiết lập các nguồn của bạn, rồi thử lại.

windows.ui.startfromtoday = bắt đầu từ hôm nay

windows.ui.state = trạng thái

windows.ui.status = trạng thái

windows.ui.storage = dung lượng lưu trữ

windows.ui.storagelocation = nơi lưu trữ

windows.ui.storeappsallappsfromthemicrosoft = ứng dụng cửa hàng (tất cả). các ứng dụng từ Microsoft Store dùng chung một mục, nên bỏ qua mục này là bỏ qua tất cả

windows.ui.storedlocally = { $value } được lưu trên máy

windows.ui.storedonthispc = lưu trên PC này

windows.ui.sync = đồng bộ

windows.ui.syncingtoyourjournal = đang đồng bộ tới nhật ký của bạn…

windows.ui.takeoutphotos.action.addmissingparts = thêm phần còn thiếu…

windows.ui.takeoutphotos.action.addmoreparts = thêm phần khác…

windows.ui.takeoutphotos.action.cancel = hủy

windows.ui.takeoutphotos.action.cancelimport = hủy nhập

windows.ui.takeoutphotos.action.cancelscan = hủy quét

windows.ui.takeoutphotos.action.chooseanotherfolder = chọn thư mục khác…

windows.ui.takeoutphotos.action.choosearchives = chọn phần tệp nén…

windows.ui.takeoutphotos.action.chooseexporttoresume = chọn bản xuất để tiếp tục…

windows.ui.takeoutphotos.action.choosefolder = chọn thư mục đã giải nén…

windows.ui.takeoutphotos.action.close = đóng

windows.ui.takeoutphotos.action.dismiss = bỏ qua

windows.ui.takeoutphotos.action.done = xong

windows.ui.takeoutphotos.action.locateexport = tìm bản xuất…

windows.ui.takeoutphotos.action.openreview = xem lại trong nhật ký của bạn

windows.ui.takeoutphotos.action.remove = gỡ

windows.ui.takeoutphotos.action.removea11y = gỡ { $name } khỏi lựa chọn

windows.ui.takeoutphotos.action.rescantoresume = quét lại để tiếp tục

windows.ui.takeoutphotos.action.scanagain = quét lại

windows.ui.takeoutphotos.action.scanexport = quét bản xuất

windows.ui.takeoutphotos.action.startfreshscan = quét lại từ đầu

windows.ui.takeoutphotos.action.stophere = dừng tại đây

windows.ui.takeoutphotos.action.tryagain = thử lại

windows.ui.takeoutphotos.action.viewinjournal = xem trong nhật ký của bạn

windows.ui.takeoutphotos.availability.featuredisabled = tính năng quét ảnh Google Takeout chưa sẵn sàng trong bản dựng này. bản xuất của bạn vẫn ở nguyên chỗ cũ và không bị sao chép.

windows.ui.takeoutphotos.availability.markunconfirmed = xác nhận dấu nhận biết của nhật ký trước khi quét bản xuất Google Takeout. chưa có gì đi vào nhật ký của bạn cho đến khi bạn xác nhận.

windows.ui.takeoutphotos.availability.offline = hiện không kết nối được tới nhật ký của bạn. ứng dụng solstone cần nhật ký để chọn những ảnh đáng nhớ sẽ đưa vào. thử lại khi đã kết nối.

windows.ui.takeoutphotos.availability.serviceunavailable = hiện không dùng được tính năng quét ảnh Google Takeout. bản xuất của bạn vẫn ở nguyên chỗ cũ và không bị sao chép.

windows.ui.takeoutphotos.availability.unpaired = kết nối nhật ký để nhập ảnh Google Takeout. nhật ký của bạn sẽ chọn những ảnh đáng nhớ để đưa vào.

windows.ui.takeoutphotos.cancelconfirm.heading = dừng đưa ảnh vào?

windows.ui.takeoutphotos.cancelconfirm.keepgoing = tiếp tục

windows.ui.takeoutphotos.cancelconfirm.matched = { $count ->
   *[other] { $display } ảnh đã khớp với ảnh có sẵn trong nhật ký của bạn và vẫn giữ liên kết.
}

windows.ui.takeoutphotos.cancelconfirm.received = { $count ->
   *[other] { $display } ảnh đã đến nhật ký của bạn và vẫn ở đó; bạn có thể xem lại bản nhập này hoặc xóa từng ảnh trong nhật ký.
}

windows.ui.takeoutphotos.cancelconfirm.remaining = { $count ->
   *[other] { $display } ảnh còn lại sẽ không được đưa vào.
}

windows.ui.takeoutphotos.cancelconfirm.stop = dừng đưa ảnh vào

windows.ui.takeoutphotos.cancelconfirm.untouched = bản xuất của bạn vẫn nguyên vẹn.

windows.ui.takeoutphotos.cancelled.bodynone = chưa có gì được thêm vào nhật ký của bạn. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.cancelled.heading = đã hủy nhập

windows.ui.takeoutphotos.cancelled.nomore = sẽ không đưa thêm ảnh nào vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.cancelled.received = { $count ->
   *[other] { $display } ảnh đã đến vẫn ở trong nhật ký của bạn.
}

windows.ui.takeoutphotos.cancelled.stoppedheading = đã dừng nhập

windows.ui.takeoutphotos.completed.availability = { $count ->
   *[other] ảnh mà nhật ký giữ sẽ hiện vào đúng ngày sau khi nhật ký mô tả xong.
}

windows.ui.takeoutphotos.completed.localdups = { $count ->
   *[other] đã gộp { $display } bản trùng bên trong bản xuất này ngay trên máy.
}

windows.ui.takeoutphotos.completed.maincopyplain = bản xuất của bạn vẫn ở nguyên chỗ cũ làm bản chính.

windows.ui.takeoutphotos.completed.maincopyreceived = bản xuất của bạn vẫn ở nguyên chỗ cũ làm bản chính. bạn có thể xem lại bản nhập này hoặc xóa từng ảnh trong nhật ký của bạn.

windows.ui.takeoutphotos.completed.matched.allbody = { $count ->
   *[other] { $display } ảnh đã chọn khớp với ảnh có sẵn trong nhật ký của bạn và đã liên kết mà không thêm bản sao khác.
}

windows.ui.takeoutphotos.completed.matched.heading = đã khớp ảnh Google Takeout

windows.ui.takeoutphotos.completed.matched.partialbody = { $count ->
   *[other] { $display } ảnh đã chọn khớp với ảnh có sẵn trong nhật ký của bạn và đã liên kết mà không thêm bản sao khác.
}

windows.ui.takeoutphotos.completed.otherleftout = { $count ->
   *[other] { $display } ảnh đã chọn khác trước đây đã không đưa vào nhật ký của bạn và vẫn giữ ở ngoài.
}

windows.ui.takeoutphotos.completed.othermatched = { $count ->
   *[other] { $display } ảnh đã chọn khác khớp với ảnh có sẵn trong nhật ký của bạn và đã liên kết mà không thêm bản sao khác.
}

windows.ui.takeoutphotos.completed.othersuppressed = { $count ->
   *[other] { $display } ảnh đã chọn khác trước đây đã gỡ khỏi nhật ký của bạn và vẫn giữ ở ngoài.
}

windows.ui.takeoutphotos.completed.received.heading = đã nhận ảnh Google Takeout

windows.ui.takeoutphotos.completed.received.plain = { $count ->
   *[other] { $display } ảnh đã đến nhật ký của bạn.
}

windows.ui.takeoutphotos.completed.received.single = { $count ->
   *[other] { $display } ảnh đã đến nhật ký của bạn ({ $date }).
}

windows.ui.takeoutphotos.completed.received.span = { $display } ảnh đã đến nhật ký của bạn ({ $earliest } đến { $latest }).

windows.ui.takeoutphotos.completed.stayedout.allleftout = { $count ->
   *[other] { $display } ảnh đã chọn trước đây đã không đưa vào nhật ký của bạn nên vẫn ở ngoài.
}

windows.ui.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
   *[other] { $display } ảnh đã chọn trước đây đã gỡ khỏi nhật ký của bạn nên vẫn ở ngoài.
}

windows.ui.takeoutphotos.completed.stayedout.heading = không có ảnh mới nào được thêm

windows.ui.takeoutphotos.destination = đích

windows.ui.takeoutphotos.details.leftoutreceipt = { $count ->
   *[other] { $display } mục trước đây đã không đưa vào nhật ký của bạn (vẫn giữ ở ngoài)
}

windows.ui.takeoutphotos.details.linked = { $count ->
   *[other] { $display } mục khớp với mục đã có trong nhật ký của bạn (đã liên kết)
}

windows.ui.takeoutphotos.details.localdups = { $count ->
   *[other] đã gộp { $display } bản trùng trong bản xuất này ngay trên máy
}

windows.ui.takeoutphotos.details.otherleftout = { $count ->
   *[other] { $display } mục khác không đưa vào
}

windows.ui.takeoutphotos.details.summary = chi tiết nhập

windows.ui.takeoutphotos.details.suppressed = { $count ->
   *[other] { $display } mục trước đây đã gỡ khỏi nhật ký của bạn (vẫn ở ngoài)
}

windows.ui.takeoutphotos.details.unreadable = { $count ->
   *[other] đã bỏ qua { $display } mục không đọc được
}

windows.ui.takeoutphotos.details.unsupported = { $count ->
   *[other] đã bỏ qua { $display } ảnh có định dạng không được hỗ trợ
}

windows.ui.takeoutphotos.discovery.a11y.scanphotos = xem lại và quét ảnh từ { $name }

windows.ui.takeoutphotos.discovery.action.scanphotos = quét ảnh…

windows.ui.takeoutphotos.discovery.guarantee = quét tại chỗ. không sao chép toàn bộ tệp nén, chỉ ảnh đáng nhớ đi vào, và bản xuất của bạn vẫn là bản chính.

windows.ui.takeoutphotos.discovery.kindphotos = có thể là bản xuất Google Photos

windows.ui.takeoutphotos.discovery.kindphotosmixedexport = có thể là bản xuất Google Photos · bản xuất hỗn hợp

windows.ui.takeoutphotos.discovery.kindphotosmixedzip = có thể là bản xuất Google Photos · ZIP hỗn hợp

windows.ui.takeoutphotos.discovery.mixedcaveat = các sản phẩm Google Takeout khác trong bản xuất này không được nhập tại đây. để đưa sản phẩm Google Takeout được hỗ trợ khác vào, yêu cầu bản xuất riêng không gồm Google Photos.

windows.ui.takeoutphotos.discovery.reasonphotos = danh sách ZIP khớp với Google Photos.

windows.ui.takeoutphotos.discovery.reasonphotosgroup = { $count ->
   *[other] danh sách ZIP khớp với Google Photos trong { $display } phần.
}

windows.ui.takeoutphotos.empty.noeligible.body = ứng dụng solstone không tìm thấy ảnh JPEG hoặc PNG phù hợp nào để kiểm tra trong bản xuất này. bản xuất của bạn vẫn nguyên vẹn.

windows.ui.takeoutphotos.empty.noeligible.heading = không có ảnh phù hợp để kiểm tra

windows.ui.takeoutphotos.empty.nomemorable.body = { $count ->
   *[other] không có ảnh đáng nhớ nào trong { $display } ảnh đã kiểm tra. bản xuất của bạn vẫn nguyên vẹn.
}

windows.ui.takeoutphotos.empty.nomemorable.heading = không có ảnh đáng nhớ để đưa vào

windows.ui.takeoutphotos.empty.nophotos.body = ứng dụng solstone không tìm thấy tệp ảnh nào để kiểm tra trong bản xuất này. bản xuất của bạn vẫn nguyên vẹn.

windows.ui.takeoutphotos.empty.nophotos.heading = không tìm thấy ảnh để kiểm tra

windows.ui.takeoutphotos.failed.archive.body = một hoặc nhiều phần tệp nén có vẻ bị hỏng hoặc chưa đầy đủ. tải lại phần đó hoặc yêu cầu bản xuất mới từ Google Takeout, rồi thử lại. chưa sao chép gì.

windows.ui.takeoutphotos.failed.archive.bodypartial = một hoặc nhiều phần tệp nén có vẻ bị hỏng hoặc chưa đầy đủ. tải lại phần đó hoặc yêu cầu bản xuất mới từ Google Takeout, rồi quét lại để đưa nốt ảnh còn lại vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.failed.archive.heading = không đọc được tệp nén này

windows.ui.takeoutphotos.failed.encrypted.body = ứng dụng solstone không quét được tệp nén có mật khẩu. giải nén trước rồi chọn thư mục đó. chưa sao chép gì.

windows.ui.takeoutphotos.failed.encrypted.heading = không đọc được tệp nén bị mã hóa

windows.ui.takeoutphotos.failed.folder.body = ứng dụng solstone không đọc xong được thư mục này. kiểm tra xem thư mục có chứa tệp đọc được trên máy, không có lối tắt, bí danh hay tệp giữ chỗ chỉ có trên đám mây, rồi thử lại. chưa sao chép gì.

windows.ui.takeoutphotos.failed.folder.bodypartial = ứng dụng solstone không đọc xong được thư mục này. kiểm tra xem thư mục có chứa tệp đọc được trên máy, không có lối tắt, bí danh hay tệp giữ chỗ chỉ có trên đám mây, rồi quét lại để đưa nốt ảnh còn lại vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.failed.folder.heading = không đọc được thư mục bản xuất này

windows.ui.takeoutphotos.failed.generic.body = đã xảy ra sự cố trước khi nhập xong. bản xuất của bạn vẫn ở nguyên chỗ cũ và không bị sao chép.

windows.ui.takeoutphotos.failed.generic.bodypartial = đã xảy ra sự cố trước khi nhập xong. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.failed.generic.heading = không hoàn tất được việc nhập ảnh Google Takeout

windows.ui.takeoutphotos.failed.limit.body = bản xuất này có nhiều tệp hoặc dữ liệu hơn mức một lần nhập tại chỗ có thể chứa. yêu cầu bản xuất đầy đủ nhỏ hơn từ Google Takeout thay vì bỏ bớt phần đã đánh số. chưa sao chép gì.

windows.ui.takeoutphotos.failed.limit.bodypartial = bản xuất này vượt quá giới hạn cho một lần nhập tại chỗ. yêu cầu bản xuất đầy đủ nhỏ hơn từ Google Takeout thay vì bỏ bớt phần đã đánh số. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.failed.limit.heading = bản xuất quá lớn để nhập một lần

windows.ui.takeoutphotos.failed.limittgz.body = bản xuất TGZ này vượt quá giới hạn cho một lần nhập TGZ. giải nén trước rồi chọn thư mục, hoặc yêu cầu tệp ZIP hay bản xuất đầy đủ nhỏ hơn từ Google Takeout. chưa sao chép gì.

windows.ui.takeoutphotos.failed.limittgz.bodypartial = bản xuất TGZ này vượt quá giới hạn cho một lần nhập TGZ. giải nén trước rồi chọn thư mục, hoặc yêu cầu bản xuất ZIP hoặc bản xuất đầy đủ nhỏ hơn từ Google Takeout để đưa nốt ảnh còn lại vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.failed.limittgz.heading = bản xuất quá lớn để nhập dạng TGZ

windows.ui.takeoutphotos.failed.space.body = giải phóng dung lượng nơi đặt nhật ký của bạn, rồi bắt đầu lại. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.failed.space.bodypartial = giải phóng dung lượng nơi đặt nhật ký của bạn, rồi quét lại bản xuất chưa thay đổi để đưa nốt ảnh còn lại vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.failed.space.heading = không đủ dung lượng cho nhật ký của bạn

windows.ui.takeoutphotos.heading = ảnh Google Takeout

windows.ui.takeoutphotos.how.b1 = ứng dụng solstone đọc ngay trên máy ngày chụp, vị trí, mục yêu thích và việc mục đó là ảnh chụp màn hình, ảnh được chia sẻ hay đang nằm trong thùng rác từ các phần ZIP, TGZ hoặc thư mục bản xuất đã giải nén.

windows.ui.takeoutphotos.how.b2 = nhật ký của bạn chọn những ảnh đáng nhớ thuộc về các ngày của bạn chỉ từ các thông tin đó; đường dẫn tệp, tên tệp, tên album và danh sách người vẫn ở trên PC này.

windows.ui.takeoutphotos.how.b3 = chưa có hình ảnh nào đi vào nhật ký cho đến khi bạn xác nhận, và sau đó chỉ bản sao nhỏ của ảnh được chọn mới đi vào.

windows.ui.takeoutphotos.how.b4 = ảnh được chia sẻ vẫn giữ ở ngoài trừ khi bạn đã đánh dấu yêu thích.

windows.ui.takeoutphotos.how.b5 = phiên bản này đọc ảnh JPEG và PNG; video được bỏ qua, các định dạng ảnh khác như HEIC được bỏ qua và được đếm.

windows.ui.takeoutphotos.how.b6 = tệp nén TGZ cần đọc qua lần thứ hai trên máy cho các ảnh đã chọn sau khi bạn xác nhận.

windows.ui.takeoutphotos.how.b7 = tệp giữ chỗ chỉ có trên đám mây sẽ không tải xuống, và thao tác này không bao giờ đăng nhập Google hay tự kiểm tra lại bản xuất của bạn.

windows.ui.takeoutphotos.how.trigger = cách quét hoạt động

windows.ui.takeoutphotos.interrupted.changedheading = đã tạm dừng · bản xuất đã thay đổi

windows.ui.takeoutphotos.interrupted.changedscanbody = vì bản xuất đã thay đổi trong lúc quét nên bắt đầu quét lại từ đầu. chưa có gì đi vào nhật ký của bạn.

windows.ui.takeoutphotos.interrupted.changedtransferbody = vì bản xuất đã thay đổi kể từ lúc quét nên bắt đầu quét lại từ đầu để đưa nốt ảnh còn lại vào.

windows.ui.takeoutphotos.interrupted.errorbodyinplace = có sự cố làm gián đoạn lần nhập này trước khi xong. quét lại bản xuất chưa thay đổi và xác nhận lại để đưa nốt ảnh còn lại vào.

windows.ui.takeoutphotos.interrupted.errorbodyrechoose = có sự cố làm gián đoạn lần nhập này trước khi xong. chọn lại bản xuất chưa thay đổi để quét lại và xác nhận đưa nốt ảnh còn lại vào.

windows.ui.takeoutphotos.interrupted.journalerror.title = bản nhập cần bạn xem

windows.ui.takeoutphotos.interrupted.missingbody = kết nối lại ổ đĩa hoặc tìm bản xuất chưa thay đổi để quét lại và đưa nốt phần còn lại vào.

windows.ui.takeoutphotos.interrupted.missingheading = không tiếp tục được · không tìm thấy bản xuất

windows.ui.takeoutphotos.interrupted.offlineautobody = sẽ tự động tiếp tục nếu nhật ký kết nối lại trước khi lượt này hết hạn; nếu không, bạn có thể quét lại bản xuất chưa thay đổi để hoàn tất.

windows.ui.takeoutphotos.interrupted.offlineautoheading = đã tạm dừng · đang chờ nhật ký của bạn

windows.ui.takeoutphotos.interrupted.offlinemanualheading = đã tạm dừng · không kết nối được tới nhật ký

windows.ui.takeoutphotos.interrupted.offlinemanualinplacebody = nhật ký của bạn không kết nối được. khi kết nối lại, quét lại bản xuất chưa thay đổi và xác nhận lại để đưa nốt ảnh còn lại vào.

windows.ui.takeoutphotos.interrupted.offlinemanualrechoosebody = nhật ký của bạn không kết nối được. khi kết nối lại, chọn lại bản xuất chưa thay đổi để quét lại và xác nhận đưa nốt ảnh còn lại vào.

windows.ui.takeoutphotos.interrupted.restartbodyinplace = { $count ->
   *[other] còn { $display } ảnh chưa đưa vào. quét lại bản xuất chưa thay đổi và xác nhận lại để đưa phần còn lại vào.
}

windows.ui.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
   *[other] còn { $display } ảnh chưa đưa vào. chọn lại bản xuất chưa thay đổi để quét lại và xác nhận đưa phần còn lại vào.
}

windows.ui.takeoutphotos.interrupted.restartbodyunknown = lần nhập trước không hoàn tất. chọn lại bản xuất chưa thay đổi để quét lại và xác nhận đưa nốt ảnh còn lại vào.

windows.ui.takeoutphotos.interrupted.restartheadingcounts = { $count ->
   *[other] đã tạm dừng nhập ở { $doneDisplay }/{ $totalDisplay } ảnh đã chọn
}

windows.ui.takeoutphotos.interrupted.restartheadingplain = đã tạm dừng nhập

windows.ui.takeoutphotos.interrupted.scanbody = chưa có gì đi vào nhật ký của bạn. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.interrupted.scanheading = quét không hoàn tất

windows.ui.takeoutphotos.issue.cloud.body = ứng dụng solstone không mở tệp giữ chỗ chỉ có trên đám mây để không tự tải xuống. tải toàn bộ bản xuất về máy trước rồi chọn lại.

windows.ui.takeoutphotos.issue.cloud.heading = { $count ->
   *[other] { $display } tệp chưa tải xuống PC này
}

windows.ui.takeoutphotos.issue.gap.bodyplural = Google Takeout có thể đặt ảnh trong một phần và tệp ngày của ảnh trong phần khác. thêm phần { $missing } trước khi quét để ảnh khớp với tệp ngày qua các phần.

windows.ui.takeoutphotos.issue.gap.bodysingular = Google Takeout có thể đặt ảnh trong một phần và tệp ngày của ảnh trong phần khác. thêm phần { $missing } trước khi quét để ảnh khớp với tệp ngày qua các phần.

windows.ui.takeoutphotos.issue.gap.headingplural = thiếu phần { $missing }

windows.ui.takeoutphotos.issue.gap.headingsingular = thiếu phần { $missing }

windows.ui.takeoutphotos.issue.location.body = chọn tệp hoặc thư mục trên ổ đĩa của máy, không chọn lối tắt, bí danh hay thư mục mạng. chưa sao chép gì.

windows.ui.takeoutphotos.issue.location.heading = vị trí bản xuất không được hỗ trợ

windows.ui.takeoutphotos.issue.mixed.body = chọn các phần ZIP hoặc TGZ khác nhau, có đánh số, từ cùng một bản xuất Google Takeout.

windows.ui.takeoutphotos.issue.mixed.heading = không thể quét chung các phần này

windows.ui.takeoutphotos.issue.notphotos.body = ứng dụng solstone không tìm thấy bản xuất Google Photos nào trong mục bạn đã chọn. tệp của bạn vẫn nguyên vẹn.

windows.ui.takeoutphotos.issue.notphotos.bodysuggested = mục này trông giống { $kind } hơn là Google Photos. chọn mục đó bằng "chọn tệp…".

windows.ui.takeoutphotos.issue.notphotos.heading = không tìm thấy Google Photos ở đây

windows.ui.takeoutphotos.issue.pickerlimit.body = bạn có thể chọn tối đa 128 phần tệp nén mỗi lần nên lựa chọn này đã bị xóa, kể cả các phần đã chọn trước đó. chọn lại tất cả phần theo từng lô tối đa 128 phần bằng "thêm phần khác…" trước khi bắt đầu một lần quét duy nhất. giới hạn này không có nghĩa là bạn cần bản xuất mới, và các bản nhập trước cùng bản nhập đang tạm dừng vẫn nguyên vẹn.

windows.ui.takeoutphotos.issue.pickerlimit.heading = chọn quá nhiều phần tệp nén cùng lúc

windows.ui.takeoutphotos.issue.unreadable.body = ứng dụng solstone không mở được bản xuất trên máy này. kiểm tra xem các tệp trên ổ đĩa của máy có đọc được không rồi thử lại. chưa sao chép gì.

windows.ui.takeoutphotos.issue.unreadable.heading = không đọc được mục bạn chọn

windows.ui.takeoutphotos.picker.helper = chọn tất cả phần ZIP hoặc TGZ từ cùng một bản xuất, hoặc chọn thư mục Google Takeout đã giải nén.

windows.ui.takeoutphotos.preparing.archives = { $count ->
   *[other] đã chọn { $display } phần tệp nén ({ $size })
}

windows.ui.takeoutphotos.preparing.folder = thư mục bản xuất đã giải nén: { $folder }

windows.ui.takeoutphotos.preparing.tgznote = các phần TGZ được đọc thẳng từ đầu đến cuối, nên bước quét và bước đưa ảnh đã chọn vào đều đọc tệp nén một lần trên máy.

windows.ui.takeoutphotos.preparing.unknowntotal = { $count ->
   *[other] đã chọn phần { $parts }. Google Takeout không cho biết bản xuất có bao nhiêu phần nên thêm các phần còn lại trước khi quét.
}

windows.ui.takeoutphotos.prescan.disclosure = bản xuất của bạn vẫn ở nguyên chỗ cũ và là bản chính. ứng dụng solstone không bao giờ sao chép toàn bộ tệp nén, và chỉ ảnh đáng nhớ đi vào dưới dạng bản sao nhỏ. bản xuất lớn có thể mất một lúc để đọc trên máy.

windows.ui.takeoutphotos.recap.leftout = { $count ->
   *[other] { $display } ảnh đã chọn trước đây đã không đưa vào nhật ký của bạn và vẫn giữ ở ngoài.
}

windows.ui.takeoutphotos.recap.matched = { $count ->
   *[other] { $display } ảnh đã chọn khớp với ảnh có sẵn trong nhật ký của bạn và vẫn giữ liên kết.
}

windows.ui.takeoutphotos.recap.none = chưa có ảnh mới nào đến.

windows.ui.takeoutphotos.recap.received = { $count ->
   *[other] { $display } ảnh đã đến nhật ký của bạn và vẫn ở đó.
}

windows.ui.takeoutphotos.recap.suppressed = { $count ->
   *[other] { $display } ảnh đã chọn trước đây đã gỡ khỏi nhật ký của bạn và vẫn giữ ở ngoài.
}

windows.ui.takeoutphotos.review.body = đã quét xong. xem lại ảnh đã chọn, khoảng ngày và chi tiết trong nhật ký của bạn trước khi đưa gì vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.review.bodyresuming = đã quét lại xong bản xuất chưa thay đổi của bạn. xác nhận trong nhật ký của bạn để đưa nốt ảnh còn lại vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

windows.ui.takeoutphotos.review.heading = sẵn sàng để xem lại trong nhật ký của bạn

windows.ui.takeoutphotos.review.headingresuming = sẵn sàng để xác nhận trong nhật ký của bạn

windows.ui.takeoutphotos.scan.localdetail = đang đọc thông tin chi tiết ảnh và khớp ngày trên máy. chưa đưa ảnh nào vào.

windows.ui.takeoutphotos.scan.localheading = đang quét bản xuất của bạn tại chỗ…

windows.ui.takeoutphotos.scan.partcounter = phần { $done }/{ $total }

windows.ui.takeoutphotos.scan.photoschecked = { $count ->
   *[other] đã kiểm tra { $display } ảnh
}

windows.ui.takeoutphotos.scan.photosfound = { $count ->
   *[other] tìm thấy { $display } ảnh
}

windows.ui.takeoutphotos.scan.selectingdetail = nhật ký của bạn đang chọn ảnh thuộc về từng ngày từ các thông tin chi tiết đó. chưa đưa ảnh nào vào.

windows.ui.takeoutphotos.scan.selectingheading = đang chọn ảnh đáng nhớ cùng nhật ký của bạn…

windows.ui.takeoutphotos.scan.unreadableskipped = { $count ->
   *[other] đã bỏ qua { $display } mục không đọc được
}

windows.ui.takeoutphotos.scan.unsupportedskipped = { $count ->
   *[other] đã bỏ qua { $display } ảnh có định dạng không được hỗ trợ
}

windows.ui.takeoutphotos.tile.attention = ảnh Google Takeout · mở mục nhập để xem lý do

windows.ui.takeoutphotos.tile.paused = ảnh Google Takeout

windows.ui.takeoutphotos.tile.review = xem lại ảnh Google Takeout

windows.ui.takeoutphotos.tile.scanning = ảnh Google Takeout

windows.ui.takeoutphotos.tile.scanningword = đang quét

windows.ui.takeoutphotos.tile.sending = { $count ->
   *[other] { $doneDisplay }/{ $totalDisplay } ảnh Google Takeout
}

windows.ui.takeoutphotos.transfer.arrived = { $count ->
   *[other] { $display } ảnh đã đến nhật ký của bạn.
}

windows.ui.takeoutphotos.transfer.availability = ảnh mà nhật ký giữ sẽ hiện vào đúng ngày sau khi nhật ký mô tả xong.

windows.ui.takeoutphotos.transfer.heading = đang đưa ảnh đã chọn vào…

windows.ui.takeoutphotos.transfer.linked = { $count ->
   *[other] { $display } ảnh khớp với ảnh có sẵn trong nhật ký của bạn và đã liên kết mà không thêm bản sao khác.
}

windows.ui.takeoutphotos.transfer.progressarrived = { $count ->
   *[other] { $doneDisplay }/{ $totalDisplay } ảnh đã đến nhật ký của bạn
}

windows.ui.takeoutphotos.transfer.progressfinished = { $count ->
   *[other] xong { $doneDisplay }/{ $totalDisplay } ảnh đã chọn
}

windows.ui.takeoutphotos.transfer.tgznote = đang đọc ảnh đã chọn từ tệp nén TGZ trên máy.

windows.ui.takeoutphotos.transfer.unreadableskipped = { $count ->
   *[other] đã bỏ qua { $display } mục không đọc được trong lúc quét.
}

windows.ui.takeoutphotos.transfer.unsupportedskipped = { $count ->
   *[other] đã bỏ qua { $display } ảnh có định dạng không được hỗ trợ trong lúc quét.
}

windows.ui.takeoutphotos.unsupported.body = nhật ký của bạn cần cập nhật để chọn ảnh từ lần quét Google Takeout tại chỗ. bản xuất của bạn vẫn ở nguyên chỗ cũ và không bị sao chép.

windows.ui.takeoutphotos.unsupported.heading = cập nhật nhật ký để nhập ảnh Google Takeout

windows.ui.text = { $name }. { $value2 }

windows.ui.text3 = { $name }, { $name2 } · { $value3 } { $value4 }

windows.ui.text6 = { $status }: { $reason }

windows.ui.textcontent = có liên kết ghép nối khác gửi đến: dùng hoặc bỏ qua liên kết đó.

windows.ui.textcontent2 = đang ghép nối…

windows.ui.textcontent4 = xóa phím tắt

windows.ui.textcontent5 = { $level }×

windows.ui.textfilestxt = tệp văn bản (*.txt)

windows.ui.thatcomboisinusebyanother = tổ hợp phím đó đang được ứng dụng khác dùng. chọn tổ hợp khác.

windows.ui.thatdidnotfinish = việc đó không hoàn tất

windows.ui.thatfolderisntobsidianvault = thư mục đó không phải vault Obsidian nên chưa gửi gì.

windows.ui.thatfoldersnamecant = tên thư mục đó không dùng làm tên vault trong nhật ký của bạn được. đổi tên thư mục rồi thử lại.

windows.ui.thatpairinglinkisntonethe = ứng dụng solstone không đọc được liên kết ghép nối đó. lấy liên kết ghép nối mới từ nhật ký của bạn rồi thử lại.

windows.ui.thearg0folderisntonthispcanymore = thư mục { $arg0 } không còn trên PC này nữa.

windows.ui.thecopyisalreadygonesothisonlyclearsitfromhere = bản sao không còn nên thao tác này chỉ gỡ khỏi đây.

windows.ui.thecopyonthisdeviceismissing = bản sao trên thiết bị này không còn

windows.ui.thedownloaddidnotfinish = { $leading }· việc tải xuống không hoàn tất

windows.ui.thelast30days = 30 ngày qua

windows.ui.thelast6months = 6 tháng qua

windows.ui.thelastcheckforupdatesfailed = { $leading }· lần kiểm tra cập nhật gần nhất không thành công

windows.ui.thelastyear = năm qua

windows.ui.thepairingwindowclosedgetanew = hiện không có mã ghép nối nào còn hiệu lực. lấy liên kết ghép nối mới từ nhật ký của bạn rồi thử lại.

windows.ui.thereisntenoughroomonthisdevice = không đủ dung lượng trên thiết bị này

windows.ui.theserulesareactivenowbutcouldn = các quy tắc này đang hoạt động nhưng không lưu được, nên có thể không giữ được sau khi khởi động lại.

windows.ui.thesolstoneappusesonemicrophoneat = ứng dụng solstone dùng một micrô mỗi lần. chọn micrô nào và tăng âm lượng bao nhiêu.

windows.ui.thetopenabledmicrophoneisuseduse = micrô đang bật ở trên cùng sẽ được dùng. dùng ↑ ↓ để sắp xếp thứ tự; ứng dụng solstone chuyển sang micrô tiếp theo nếu một micrô không có sẵn.

windows.ui.theupdatecouldntbeinstalled = { $leading }· không cài được bản cập nhật

windows.ui.thisbuildcantupdateitself = bản dựng này không tự cập nhật được

windows.ui.thisconnectioncouldnotbesavedtry = không lưu được kết nối này. thử lại, hoặc dán liên kết ghép nối từ nhật ký của bạn.

windows.ui.thisconnectioncouldnotfinishtryagain = không hoàn tất được kết nối này. thử lại, hoặc dán liên kết ghép nối mới từ nhật ký của bạn.

windows.ui.thisconnectioncouldnotfinishtryagain2 = không hoàn tất được kết nối này. thử lại.

windows.ui.thiscouldntbereadadditagain = không đọc được mục này. thêm lại

windows.ui.thisdevicecantconvertthisphoto = thiết bị này không chuyển đổi được ảnh này

windows.ui.thisdevicecouldntopenitssaved = PC này không mở được kết nối đã lưu tới nhật ký của bạn. mọi thứ đang chờ gửi vẫn ở đây. ghép nối lại để kết nối lại.

windows.ui.thisdeviceisnotpairedwithyourjournalimportswaith = thiết bị này chưa ghép nối với nhật ký của bạn. bản nhập chờ ở đây cho đến khi bạn kết nối nhật ký.

windows.ui.thisdeviceisntonanetwork = PC này chưa kết nối mạng. việc ghép nối cần kết nối trực tiếp tới nhật ký của bạn, nên hãy vào cùng Wi-Fi với nhật ký rồi thử lại. mọi thứ ứng dụng solstone đã nhận đều ở trên PC này và sẽ đồng bộ khi bạn kết nối lại.

windows.ui.thisjournallinkisntvalid = liên kết nhật ký này không hợp lệ.

windows.ui.thislinkcouldnotbedismissedtry = không bỏ qua được liên kết này. thử lại.

windows.ui.thislinkcouldnotbeusedtry = không dùng được liên kết này. thử lại.

windows.ui.thislistappliestoactivitytoo = danh sách này cũng áp dụng cho hoạt động

windows.ui.thisonlytakesamoment = việc này chỉ mất giây lát

windows.ui.thispc = PC này

windows.ui.thispccantconnecttoyour = PC này không kết nối được tới nhật ký của bạn bằng thông tin ghép nối đã lưu. lấy liên kết ghép nối mới từ nhật ký của bạn rồi ghép nối lại.

windows.ui.thispccouldntworkoutyour = PC này không tính ra được dấu nhận biết của nhật ký nên chưa có gì để đối chiếu. chỉ tiếp tục nếu bạn chắc chắn liên kết đến từ nhật ký của bạn.

windows.ui.thisreadsthewindowtitleandmatches = tính năng này đọc tiêu đề cửa sổ để khớp cửa sổ riêng tư trong Edge và Firefox. điều này đã được kiểm tra trên Edge 153 và Firefox 156 khi cả hai đặt ngôn ngữ tiếng Anh; bản cập nhật trình duyệt hoặc ngôn ngữ khác có thể làm đổi tiêu đề, khi đó cửa sổ riêng tư vẫn có thể vào nhật ký của bạn. Chrome 153 và Brave 153 không hiện chế độ riêng tư trong tiêu đề, và các trình duyệt khác không được khớp nên cửa sổ riêng tư ở đó sẽ vào nhật ký của bạn. để không đưa bất kỳ cửa sổ nào của một trình duyệt vào nhật ký, hãy thêm trình duyệt đó vào mục ứng dụng không đưa vào bên dưới.

windows.ui.thisremovesthecopyonthisdevicesoitwontreachyourj = thao tác này gỡ bản sao trên thiết bị này nên bản sao sẽ không đến nhật ký của bạn.

windows.ui.thisremovesthecopyonthisdeviceyourjournalmaystil = thao tác này gỡ bản sao trên thiết bị này. nhật ký của bạn vẫn có thể đưa vào bản sao đã có.

windows.ui.thissetuplinkcouldnotbeused = không dùng được liên kết thiết lập này. quay lại nhật ký của bạn để lấy liên kết mới, hoặc dán liên kết ghép nối tại đây.

windows.ui.thisstepcouldnotfinishtryagain = không hoàn tất được bước này. thử lại.

windows.ui.thisstepcouldntfinishtryagain = bước này không hoàn tất được. thử lại.

windows.ui.titlekeywords = từ khóa tiêu đề

windows.ui.titlekeywordtoexclude = từ khóa tiêu đề để không đưa vào

windows.ui.toolargebring = quá lớn để đưa vào

windows.ui.trynow = thử ngay

windows.ui.trynowarg0 = thử ngay, { $arg0 }

windows.ui.tryopeningthelinkagain = thử mở lại liên kết.

windows.ui.turningoffstopsbringingchangeswhat = tắt mục này sẽ ngừng đưa các thay đổi vào nhật ký. những gì đã có trong nhật ký của bạn vẫn ở đó, và phần đang chờ vẫn ở trên máy tính này cho đến khi bạn bật lại.

windows.ui.turnitonanytime = bật lúc nào cũng được.

windows.ui.turnoff = tắt

windows.ui.turnon = bật { $accessiblename }

windows.ui.unavailable = không có sẵn

windows.ui.unavailableword = không có sẵn

windows.ui.unknown = không rõ

windows.ui.unknownjournals = nhật ký không rõ

windows.ui.untiliresume = cho đến khi tôi tiếp tục

windows.ui.usethislink = dùng liên kết này

windows.ui.usevault = dùng vault này

windows.ui.value15minutes = 15 phút

windows.ui.value1hour = 1 giờ

windows.ui.value30minutes = 30 phút

windows.ui.vaults = vault

windows.ui.vaultscomputer = vault trên máy tính này

windows.ui.vaultwithnamealreadyjournal = đã có một vault cùng tên trong nhật ký của bạn

windows.ui.viewdetails = xem chi tiết

windows.ui.waiting = đang chờ

windows.ui.waitingforajournalupdateyourscreenshotswaitonthi = đang chờ cập nhật nhật ký. ảnh chụp màn hình của bạn đang chờ trên PC này.

windows.ui.waitingforyouranswer = đang chờ bạn trả lời

windows.ui.waitingforyoutoconfirmyourjournalsmark = đang chờ bạn xác nhận dấu nhận biết của nhật ký

windows.ui.waitingjournalupdate = đang chờ cập nhật nhật ký

windows.ui.waitingreachjournal = đang chờ kết nối tới nhật ký của bạn

windows.ui.waitingsynccount = { $count ->
   *[other] { $count } mục đang chờ đồng bộ
}

windows.ui.waitingtogotoyourjournal = đang chờ vào nhật ký của bạn

windows.ui.waitingtogotoyourjournalx5d789db5 = đang chờ đi vào nhật ký của bạn.

windows.ui.waitingtosync = đang chờ đồng bộ

windows.ui.waitingword = đang chờ

windows.ui.whatanswered = nơi đã phản hồi

windows.ui.whatiswaiting = những gì đang chờ

windows.ui.whatsalreadyinyourjournalstayswhenyoupauseorturn = những gì đã có trong nhật ký của bạn vẫn ở đó khi bạn tạm dừng hoặc tắt mục này.

windows.ui.whatyousharestaysonthispc = những gì bạn chia sẻ ở lại trên PC này cho đến khi đi vào nhật ký của bạn trên các thiết bị của riêng bạn. nhật ký của bạn luôn riêng tư, chỉ là của bạn.

windows.ui.whatyouturnongoesintoyour = những gì bạn bật sẽ đi vào nhật ký của bạn.

windows.ui.whilethisisonthesolstoneapptakesinsoundandallofi = khi mục này đang bật, ứng dụng solstone nhận âm thanh, và tất cả đi vào nhật ký của bạn.

windows.ui.whilethisisonthesolstoneapptakesinthescreenshots = khi mục này đang bật, ứng dụng solstone nhận ảnh chụp màn hình bạn chụp trên PC này, và nhật ký của bạn giữ mỗi ảnh theo đúng phút bạn chụp.

windows.ui.whilethisisonthesolstoneapptakesinwhatsonyourscr = khi mục này đang bật, ứng dụng solstone nhận những gì trên màn hình của bạn, và tất cả đi vào nhật ký của bạn.

windows.ui.windowsfromtheseappsneverreachyour = cửa sổ từ các ứng dụng này không bao giờ vào nhật ký của bạn.

windows.ui.windowswhosetitlecontainsawordyou = cửa sổ có tiêu đề chứa từ bạn chọn không bao giờ vào nhật ký của bạn.

windows.ui.withactivity = có hoạt động

windows.ui.withcomputersound = kèm âm thanh máy tính

windows.ui.yesterday = hôm qua

windows.ui.youcanturneachsourceonor = bạn có thể bật hoặc tắt từng nguồn trong mục nguồn.

windows.ui.youchoosewhichsourcesareon = bạn chọn nguồn nào đang bật.

windows.ui.youllseehowmanyscreenshotstherearebeforeanycomei = bạn sẽ thấy có bao nhiêu ảnh chụp màn hình trước khi có ảnh nào vào nhật ký.

windows.ui.yourjournal = nhật ký · của bạn

windows.ui.yourjournalcanttakethiskindoffile = nhật ký của bạn không nhận loại tệp này

windows.ui.yourjournalcouldntacceptthis = nhật ký của bạn không nhận được mục này. kiểm tra nhật ký của bạn, hoặc gỡ mục này rồi thử nhập lại.

windows.ui.yourjournaldoesntsupportthismove = nhật ký của bạn chưa hỗ trợ thao tác này. mọi thứ đang chờ gửi vẫn ở trên PC này. cập nhật nhật ký của bạn, rồi thử lại.

windows.ui.yourjournalneedsanewlink = nhật ký của bạn cần liên kết mới

windows.ui.yourjournalnotsetupyet = nhật ký của bạn, chưa thiết lập

windows.ui.yourjournalopenedbutsetupprogresscould = nhật ký của bạn đã mở, nhưng không lưu được tiến độ thiết lập. thử lại.

windows.ui.yourjournalshowsthissamemarkbeside = nhật ký của bạn hiển thị đúng dấu nhận biết này cạnh liên kết ghép nối. dấu phải khớp chính xác.

windows.ui.yourjournalsmarkunavailablerightnow = dấu nhận biết của nhật ký, hiện không có sẵn

windows.ui.yourjournalstoppedacceptingthisdeviceimportswait = nhật ký của bạn ngừng chấp nhận thiết bị này. mọi thứ đang chờ gửi vẫn ở đây cho đến khi bạn ghép nối lại.

windows.ui.yourshortcut = phím tắt của bạn

windows.ui.yousaidthismarkdoesntmatch = bạn báo dấu nhận biết này không khớp với dấu mà nhật ký của bạn hiển thị, nên PC này chưa được ghép nối. có thể bạn đã dán nhầm liên kết, hoặc có điều gì đó chưa đúng. dán liên kết mới từ nhật ký của bạn, hoặc gửi email tới support@solstone.app để sol pbc hỗ trợ.

windows.updates.lastcheckedunknown = không rõ thời điểm kiểm tra gần nhất

windows.window.exitfullscreen = thoát toàn màn hình

windows.local.home = cho ký ức của bạn một mái nhà

windows.local.homeconnected = nhật ký của bạn đã kết nối

windows.local.homefilling = ký ức của bạn đang vào nhật ký

windows.local.homeinvite = bật một nguồn lúc nào cũng được. những gì đi vào sẽ chờ trên thiết bị này cho đến khi bạn kết nối nhật ký.

windows.local.homeleft = { $count ->
   *[other] còn { $display } mục chưa vào nhật ký
}

windows.local.homewaiting = { $count ->
   *[other] { $display } ký ức đang chờ nhật ký của bạn
}

windows.local.homewaitingline = khi nhật ký của bạn đã kết nối, những gì đang chờ sẽ đi vào.

windows.reopen.again = thử lại để mở lại trang này.

windows.reopen.check = kiểm tra xem nhật ký của bạn có đang chạy không. nếu nhật ký ở trên máy tính khác, kiểm tra xem cả hai máy tính có trực tuyến không.

windows.reopen.closed = trang đã đóng lại trước khi mở lại được.

windows.reopen.hide = ẩn chi tiết

windows.reopen.page = không mở được trang này

windows.reopen.preview = windows không hiện được bản xem trước mới của trang.

windows.reopen.timeout = trang không phản hồi kịp.

windows.reopen.unverified = trang không xác nhận được là đã sẵn sàng hiển thị.

windows.ui.nothingwaitingtosync = chưa có gì chờ đồng bộ

windows.glow.guide.desktop.body.micdenied = quyền truy cập micrô đang tắt nên glow mở ở chế độ gõ. những gì bạn gõ đi trực tiếp vào nhật ký của bạn.
