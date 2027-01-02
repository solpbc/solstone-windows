windows.about.app = แอปสำหรับ windows

windows.about.dayago = { $count ->
    *[other] { $count } วันก่อน
    }

windows.about.hourago = { $count ->
    *[other] { $count } ชั่วโมงก่อน
    }

windows.about.journal = journal

windows.about.justnow = เมื่อสักครู่

windows.about.lastseen = { $line } · พบล่าสุดเมื่อ { $age }

windows.about.line0 = { $label } { $version }

windows.about.line1 = { $label } { $version } ({ $build })

windows.about.line2 = { $label } { $version } · { $platform }

windows.about.line3 = { $label } { $version } ({ $build }) · { $platform }

windows.about.line4 = { $label } { $version } · { $arch }

windows.about.line5 = { $label } { $version } ({ $build }) · { $arch }

windows.about.line6 = { $label } { $version } · { $platform } · { $arch }

windows.about.line7 = { $label } { $version } ({ $build }) · { $platform } · { $arch }

windows.about.minuteago = { $count ->
    *[other] { $count } นาทีก่อน
    }

windows.about.unknown = ไม่ทราบเวอร์ชันของ journal

windows.addmore.browseall = เลือกดูตัวนำเข้าทั้งหมดใน journal ของคุณ

windows.addmore.browsealldesc = บันทึกประจำวัน บล็อก แชต AI บันทึกย่อ และข้อมูลร่างกาย

windows.addmore.choosefiles = เลือกไฟล์บนพีซีเครื่องนี้

windows.addmore.choosefilesdesc = PDF เสียง รูปภาพ หรือข้อมูลส่งออกจากแอป

windows.addmore.devicesunavailable = โหลดไม่ได้ว่าอุปกรณ์อื่นของคุณเครื่องใดใช้แหล่งข้อมูลเหล่านี้อยู่ในตอนนี้

windows.addmore.empty = ไม่พบรายการที่ตรงกับ "{ $query }"

windows.addmore.guide = คู่มือ

windows.addmore.includesfamily = รวมถึง { $member }

windows.addmore.loadingnote = กำลังตรวจสอบ journal ของคุณ…

windows.addmore.localaudiodesc = ไมโครโฟนและเสียงจากคอมพิวเตอร์

windows.addmore.localbrowsersdesc = หน้าเว็บในเว็บไซต์ที่คุณอนุญาตในเบราว์เซอร์

windows.addmore.localfoldersdesc = โน้ต เอกสาร และรูปภาพจากโฟลเดอร์ที่เลือก

windows.addmore.localobsidiandesc = โน้ต Markdown จาก vault บนเครื่องนี้

windows.addmore.localscreendesc = กิจกรรมหน้าจอและแอป

windows.addmore.localscreenshotsdesc = ภาพหน้าจอที่บันทึกไว้บนพีซีเครื่องนี้

windows.addmore.offlinenote = เชื่อมต่อกับ journal ของคุณไม่ได้ในตอนนี้ แหล่งข้อมูลบนพีซีเครื่องนี้และการนำเข้าไฟล์ยังทำงานได้

windows.addmore.openfailed = เปิด journal ของคุณไม่ได้ในตอนนี้ ลองอีกครั้ง

windows.addmore.openimports = เปิดรายการนำเข้าใน journal ของคุณ

windows.addmore.opensources = เปิดแหล่งข้อมูลใน journal ของคุณ

windows.addmore.refusednote = journal ของคุณหยุดรับพีซีเครื่องนี้แล้ว จับคู่อีกครั้งเพื่อดูแหล่งข้อมูลที่เชื่อมต่อกับ journal ตัวนำเข้าแอป และแหล่งข้อมูลบนอุปกรณ์อื่นของคุณ

windows.addmore.searcharia = ค้นหาแหล่งข้อมูล แอป และรายการนำเข้า

windows.addmore.searchclear = ล้างการค้นหา

windows.addmore.searchplaceholder = ค้นหาแหล่งข้อมูล แอป หรือข้อมูลส่งออก

windows.addmore.sectionimports = นำเข้าจากแอปอื่น

windows.addmore.sectionlocal = บนพีซีเครื่องนี้

windows.addmore.sectionlocalactive = ใช้งานอยู่แล้วบนพีซีเครื่องนี้

windows.addmore.sectionotherdevices = ใช้ได้บนอุปกรณ์อื่นของคุณ

windows.addmore.sectionsyncs = เชื่อมต่อกับ journal ของคุณ

windows.addmore.setup = ตั้งค่า

windows.addmore.unpairednote = เชื่อมต่อ journal เพื่อดูแหล่งข้อมูลที่เชื่อมต่อกับ journal ตัวนำเข้าแอป และแหล่งข้อมูลบนอุปกรณ์อื่นของคุณ

windows.addmore.unsupportednote = อัปเดต journal ของคุณเพื่อเลือกดูแหล่งข้อมูลของ journal และตัวนำเข้าที่นี่

windows.addmore.usedon = ใช้งานบน { $devices }

windows.browser.discarded = ละทิ้งแล้ว

windows.dashboardlock.heading = การล็อกแดชบอร์ด

windows.dashboardlock.locked = แดชบอร์ด journal ของคุณล็อกอยู่

windows.dashboardlock.on = เปิดใช้สำหรับหน้าต่าง journal ในแอป solstone บนพีซีเครื่องนี้ หน้าที่เปิดในเบราว์เซอร์จะล็อกก็ต่อเมื่อคุณตั้ง PIN ของ journal ไว้ด้วย

windows.dashboardlock.options = เปิดการตั้งค่าอุปกรณ์

windows.dashboardlock.paused = การล็อกแดชบอร์ดเปิดอยู่ แต่ตอนนี้ยังไม่ได้ตั้งค่า Windows Hello แอปนี้จึงล็อกแดชบอร์ดไม่ได้ ส่วน PIN ของ journal ยังล็อกอยู่ หากคุณตั้งไว้ ตั้งค่า Windows Hello ในการตั้งค่า › ตัวเลือกการลงชื่อเข้าใช้ หรือปิดการล็อกแดชบอร์ดที่นี่

windows.dashboardlock.pausedunavailable = การล็อกแดชบอร์ดเปิดอยู่ แต่ตอนนี้การปลดล็อกอุปกรณ์ใช้งานไม่ได้บนพีซีเครื่องนี้ แอปนี้จึงล็อกแดชบอร์ดไม่ได้ PIN ของ journal ยังล็อกอยู่ ตั้งค่า PIN ในการตั้งค่าของ journal หากยังไม่ได้ตั้ง หรือปิดการล็อกแดชบอร์ดที่นี่

windows.dashboardlock.pin = ใช้ PIN ของ journal แทน

windows.dashboardlock.reason = ปลดล็อกแดชบอร์ด journal ของคุณ

windows.dashboardlock.retry = การปลดล็อกไม่เสร็จ ลองอีกครั้ง

windows.dashboardlock.setup = ตั้งค่า Windows Hello ในตัวเลือกการลงชื่อเข้าใช้ของ windows เพื่อใช้การปลดล็อกอุปกรณ์ที่นี่ คุณยังตั้ง PIN ของ journal ในการตั้งค่าของ journal ได้ด้วย

windows.dashboardlock.toggle = ปลดล็อกด้วย Windows Hello

windows.dashboardlock.turnoff = ปิดการล็อกแดชบอร์ด

windows.dashboardlock.unavailable = Windows Hello ใช้งานไม่ได้บนพีซีเครื่องนี้ หากต้องการล็อกแดชบอร์ด ให้ตั้ง PIN ของ journal ในการตั้งค่าของ journal

windows.desktop.shared.about.journalunknown = ไม่ทราบเวอร์ชันของ journal

windows.desktop.shared.about.opensourcelocalfirst = โอเพนซอร์ส ทำงานบนเครื่องเป็นหลัก

windows.desktop.shared.about.pendingsettingstab = journal

windows.desktop.shared.about.setupwelcomebody1 = แอป solstone รับสิ่งที่คุณแชร์กับแอป และทุกอย่างจะเข้า journal ของคุณ

windows.desktop.shared.about.textcontent = คัดลอก

windows.desktop.shared.about.textcontent2 = คัดลอกไม่ได้ เลือกข้อความแล้วคัดลอก

windows.desktop.shared.app.aboutsolstone = เกี่ยวกับ solstone

windows.desktop.shared.app.emptytext = ยังไม่มี

windows.desktop.shared.app.frontendorigin = การตั้งค่า

windows.desktop.shared.app.justnow = เมื่อสักครู่

windows.desktop.shared.app.microphonemodeoff = ปิด

windows.desktop.shared.app.notpaired = ยังไม่ได้จับคู่

windows.desktop.shared.app.offlinetitle = เชื่อมต่อกับ journal ของคุณไม่ได้

windows.desktop.shared.app.settingsdiagnosticson = เปิด

windows.desktop.shared.app.sourcestitle = แหล่งข้อมูล

windows.desktop.shared.copy.audiosourcesystem = เสียงระบบ

windows.desktop.shared.copy.checkagain = ตรวจสอบอีกครั้ง

windows.desktop.shared.copy.choosedevice = เลือกอุปกรณ์

windows.desktop.shared.copy.decidingtitle = กำลังบันทึกตัวเลือกของคุณ

windows.desktop.shared.copy.decisionrefusedbody = journal ของคุณใช้ตัวเลือกนี้ไม่ได้ การเชื่อมต่อปัจจุบันยังใช้งานได้

windows.desktop.shared.copy.decisionrefusedtitle = ต้องตรวจสอบตัวเลือกนี้

windows.desktop.shared.copy.decisionunknownbody = journal ของคุณยังไม่ได้ยืนยันผล

windows.desktop.shared.copy.decisionunknowntitle = กำลังตรวจสอบตัวเลือกของคุณ

windows.desktop.shared.copy.deferchoice = ไว้ทีหลัง

windows.desktop.shared.copy.journalmarkconfirmbutton = ใช่ นี่คือ journal ของฉัน

windows.desktop.shared.copy.journalmarkconfirmquestion = ตรงกับ journal ของคุณไหม?

windows.desktop.shared.copy.journalmarkmismatchbutton = ไม่ตรงกัน

windows.desktop.shared.copy.journalmarkunverifiedcancelbutton = ยกเลิกการจับคู่

windows.desktop.shared.copy.journalmarkunverifiedcontinuebutton = จับคู่ต่อแม้ยังไม่ได้ยืนยัน

windows.desktop.shared.copy.journalmarkunverifiedtitle = ยืนยันไม่ได้

windows.desktop.shared.copy.keepboth = เก็บไว้ทั้งคู่

windows.desktop.shared.copy.listunavailablebody = โหลดรายการอุปกรณ์ใน journal ของคุณไม่ได้ ลองอีกครั้งเมื่อเชื่อมต่อกับ journal ได้

windows.desktop.shared.copy.listunavailabletitle = ดูอุปกรณ์ไม่ได้

windows.desktop.shared.copy.offlinebody = ข้อมูลที่รอส่งยังอยู่บนพีซีเครื่องนี้ ลองอีกครั้งเมื่อเชื่อมต่อกับ journal ของคุณได้

windows.desktop.shared.copy.pickerempty = ไม่มีอุปกรณ์อื่นที่จับคู่แล้ว

windows.desktop.shared.copy.replaceconfirmbody = พีซีเครื่องนี้จะรับช่วงชื่อและประวัติของอุปกรณ์ที่เลือกใน journal ของคุณ ส่วนอุปกรณ์ที่เลือกจะเข้าถึง journal ของคุณไม่ได้อีก

windows.desktop.shared.copy.replaceconfirmtitle = แทนที่ "{ $selecteddevicelabel }" ไหม?

windows.desktop.shared.copy.replaceconfirmtitlefallback = แทนที่อุปกรณ์ที่เลือกไหม?

windows.desktop.shared.copy.replacedevice = แทนที่อุปกรณ์

windows.desktop.shared.copy.replaceofferbody = คุณเก็บไว้ทั้งสองเครื่องได้ หรือเลือกอุปกรณ์ที่จะให้เครื่องนี้แทนที่

windows.desktop.shared.copy.replaceoffertitle = อุปกรณ์นี้จะมาแทนที่อุปกรณ์เครื่องหนึ่งของคุณไหม?

windows.desktop.shared.copy.settingsjournalopen = เปิด journal

windows.desktop.shared.copy.settingslogexportsave = บันทึกสำเนา…

windows.desktop.shared.copy.settingslogexporttitle = บันทึกระบบล่าสุด

windows.desktop.shared.copy.settingstabattentiona11y = ต้องตรวจสอบ

windows.desktop.shared.copy.settingstabupdatesdonea11y = solstone เป็นเวอร์ชันล่าสุด

windows.desktop.shared.copy.setupapplabel = แอป solstone

windows.desktop.shared.copy.setupback = ย้อนกลับ

windows.desktop.shared.copy.setupconnectedtoyourjournal = เชื่อมต่อกับ journal ของคุณแล้ว

windows.desktop.shared.copy.setupcontinue = ดำเนินการต่อ

windows.desktop.shared.copy.setupjournalcardheading = journal ของคุณ

windows.desktop.shared.copy.setupmicrophoneheadline = แชร์การสนทนาของคุณ

windows.desktop.shared.copy.setupopenyourjournal = เปิด journal ของคุณ

windows.desktop.shared.copy.setupscreenframecaption = หน้าจอของคุณเมื่อสักครู่

windows.desktop.shared.copy.setupwelcomebody2 = journal ของคุณเป็นส่วนตัวเสมอและเป็นของคุณคนเดียว

windows.desktop.shared.copy.setupwindowtitle = ตั้งค่า solstone

windows.desktop.shared.copy.sourcesbrowserconnectednow = เปิดอยู่

windows.desktop.shared.copy.sourcesbrowserdiscard = ละทิ้งหน้าเว็บที่เข้า journal ไม่ได้

windows.desktop.shared.copy.sourcesbrowserdiscardcommit = ละทิ้งหน้าเว็บ

windows.desktop.shared.copy.sourcesbrowserdiscardconfirm = หน้าจากเบราว์เซอร์ที่เข้า journal ของคุณไม่ได้ แม้เชื่อมต่ออยู่ จะถูกลบออกจากพีซีเครื่องนี้

windows.desktop.shared.copy.sourcesbrowserheld = ตอนนี้ไม่ได้รับหน้าเว็บใหม่

windows.desktop.shared.copy.sourcesbrowserpages = หน้าเว็บ

windows.desktop.shared.copy.storageunavailablebody = พีซีเครื่องนี้อ่านข้อมูลการเชื่อมต่อที่บันทึกไว้ไม่ได้ รายการที่รอส่งยังอยู่

windows.desktop.shared.copy.storageunavailabletitle = ใช้การเชื่อมต่อที่บันทึกไว้ไม่ได้

windows.desktop.shared.copy.targetmissingbody = อุปกรณ์นั้นไม่อยู่ในรายการของ journal ของคุณแล้ว เลือกอุปกรณ์อื่นหรือเก็บไว้ทั้งคู่

windows.desktop.shared.copy.targetmissingtitle = ใช้อุปกรณ์นี้ไม่ได้แล้ว

windows.desktop.shared.copy.technicaldetails = รายละเอียดทางเทคนิค

windows.desktop.shared.copy.text = { $value } · { $value2 }

windows.desktop.shared.copy.tryagain = ลองอีกครั้ง

windows.desktop.shared.settings.add = เพิ่ม

windows.desktop.shared.settings.excludedapps = แอปที่เว้นไว้

windows.desktop.shared.settings.gethelp = ขอความช่วยเหลือ

windows.desktop.shared.settings.help = ความช่วยเหลือ

windows.desktop.shared.settings.reportaproblem = รายงานปัญหา

windows.desktop.shared.settings.textcontent = ลองอีกครั้ง

windows.desktop.shared.settings.updates = การอัปเดต

windows.desktop.shared.settings.windowtitles = ชื่อหน้าต่าง

windows.desktop.shared.setup.cancel = ยกเลิก

windows.desktop.shared.setup.pair = จับคู่

windows.desktop.shared.setup.startatlogin = เริ่มเมื่อลงชื่อเข้าใช้

windows.desktop.shared.setup.wizardpausefailure = พัก

windows.desktop.shared.setup.wizardpausefailure2 = ทำต่อ

windows.desktop.shared.updates.automaticupdates = การอัปเดตอัตโนมัติ

windows.desktop.shared.updates.checkforupdatesautomatically = ตรวจสอบการอัปเดตอัตโนมัติ

windows.desktop.shared.updates.checknow = ตรวจสอบตอนนี้

windows.desktop.shared.updates.dismiss = ปิด

windows.desktop.shared.updates.download = ดาวน์โหลด

windows.desktop.shared.updates.downloadupdatesinthebackground = ดาวน์โหลดการอัปเดตในเบื้องหลัง

windows.desktop.shared.updates.everyday = ทุกวัน

windows.desktop.shared.updates.everymonth = ทุกเดือน

windows.desktop.shared.updates.everyweek = ทุกสัปดาห์

windows.desktop.shared.updates.howoften = บ่อยแค่ไหน

windows.desktop.shared.updates.nevercheckedforupdates = ยังไม่เคยตรวจสอบการอัปเดต

windows.desktop.shared.updates.textcontent = อ่านบันทึกฉบับเต็มออนไลน์

windows.desktop.shared.updates.whatsnew = มีอะไรใหม่

windows.exclusions.activity = { $count ->
   *[other] เว้นเฟรม { $display } เฟรมจาก journal ของคุณในเซสชันนี้
}

windows.export.savingfromjournal = กำลังบันทึกสำเนาจาก journal ของคุณ

windows.folders.addfolder = เพิ่มโฟลเดอร์

windows.folders.addfolderplus = + เพิ่มโฟลเดอร์

windows.folders.allfolders = โฟลเดอร์ทั้งหมด

windows.folders.alreadyadded = เพิ่ม { $folder } แล้ว

windows.folders.back = โฟลเดอร์

windows.folders.backfillstatus = ระบบจะประมวลผลวันเก่าหลังจากวันล่าสุด ดูความคืบหน้าได้ใน "สถานะ" ใน journal ของคุณ

windows.folders.bringinmany = นำเข้า { $count } รายการ

windows.folders.bringinolder = นำเข้าไฟล์ก่อนหน้านี้

windows.folders.bringinone = นำเข้า 1 รายการ

windows.folders.cantreadmany = อ่านไฟล์ { $count } ไฟล์ไม่ได้

windows.folders.cantreadone = อ่านไฟล์ 1 ไฟล์ไม่ได้

windows.folders.checkingfolder = กำลังตรวจสอบโฟลเดอร์นี้…

windows.folders.chooseatleastone = เลือกอย่างน้อย 1 ประเภทที่จะนำเข้า

windows.folders.cloud.confirmaction = ดาวน์โหลดไฟล์แบบออนไลน์เท่านั้น

windows.folders.cloud.confirmbody = เมื่อเปิดตัวเลือกนี้ ระบบจะดาวน์โหลดไฟล์ที่รับเนื้อหาได้เพื่อส่งไปยัง journal ของคุณ เมื่อ journal ได้รับไฟล์แล้ว แอป solstone จะขอให้ windows คืนพื้นที่ของสำเนาที่ดาวน์โหลดหากสำเนายังไม่เปลี่ยนแปลง ไฟล์ที่คุณมีอยู่แล้วหรือเลือกเก็บบนพีซีเครื่องนี้จะอยู่ที่เดิม การดาวน์โหลดจะพักเมื่อใช้การเชื่อมต่อแบบคิดค่าบริการตามปริมาณข้อมูลหรือเปิดโหมดประหยัดแบตเตอรี่

windows.folders.cloud.confirmsize = ขนาดดาวน์โหลดประมาณ { $size }

windows.folders.cloud.confirmtitle = ดาวน์โหลดไฟล์แบบออนไลน์เท่านั้นไหม?

windows.folders.cloud.downloadingmany = ไฟล์แบบออนไลน์เท่านั้น { $count } ไฟล์รอดาวน์โหลด

windows.folders.cloud.downloadingone = ไฟล์แบบออนไลน์เท่านั้น 1 ไฟล์รอดาวน์โหลด

windows.folders.cloud.heading = ไฟล์แบบออนไลน์เท่านั้น

windows.folders.cloud.offnote = ไฟล์แบบออนไลน์เท่านั้นจะอยู่ในคลาวด์จนกว่าคุณจะเปิดไฟล์บนพีซีเครื่องนี้หรือเปิดตัวเลือกนี้ ไฟล์ที่รับเฉพาะรายละเอียดตามชนิดหรือขนาดจะยังเข้ามาได้โดยไม่ต้องดาวน์โหลด

windows.folders.cloud.onnote = ระบบดาวน์โหลดเฉพาะไฟล์ที่รับเนื้อหาได้ เมื่อ journal ของคุณได้รับไฟล์แล้ว แอป solstone จะขอให้ windows คืนพื้นที่ของสำเนาที่ดาวน์โหลดหากสำเนายังไม่เปลี่ยนแปลง การดาวน์โหลดจะพักเมื่อใช้การเชื่อมต่อแบบคิดค่าบริการตามปริมาณข้อมูลหรือเปิดโหมดประหยัดแบตเตอรี่

windows.folders.cloud.pausedbatterymany = ไฟล์แบบออนไลน์เท่านั้น { $count } ไฟล์กำลังรอ การดาวน์โหลดจะพักขณะเปิดโหมดประหยัดแบตเตอรี่

windows.folders.cloud.pausedbatteryone = ไฟล์แบบออนไลน์เท่านั้น 1 ไฟล์กำลังรอ การดาวน์โหลดจะพักขณะเปิดโหมดประหยัดแบตเตอรี่

windows.folders.cloud.pausedmeteredmany = ไฟล์แบบออนไลน์เท่านั้น { $count } ไฟล์กำลังรอ การดาวน์โหลดจะพักเมื่อใช้การเชื่อมต่อแบบคิดค่าบริการตามปริมาณข้อมูล

windows.folders.cloud.pausedmeteredone = ไฟล์แบบออนไลน์เท่านั้น 1 ไฟล์กำลังรอ การดาวน์โหลดจะพักเมื่อใช้การเชื่อมต่อแบบคิดค่าบริการตามปริมาณข้อมูล

windows.folders.cloud.pausedofflinemany = ไฟล์แบบออนไลน์เท่านั้น { $count } ไฟล์กำลังรอจนกว่าพีซีเครื่องนี้จะออนไลน์และเชื่อมต่อกับ journal ของคุณ

windows.folders.cloud.pausedofflineone = ไฟล์แบบออนไลน์เท่านั้น 1 ไฟล์กำลังรอจนกว่าพีซีเครื่องนี้จะออนไลน์และเชื่อมต่อกับ journal ของคุณ

windows.folders.cloud.previewoffmany = อีก { $count } ไฟล์อยู่แบบออนไลน์เท่านั้น ({ $size }) และจะยังไม่เข้ามาจนกว่าคุณจะเปิดบนพีซีเครื่องนี้หรืออนุญาตให้ดาวน์โหลด

windows.folders.cloud.previewoffone = อีก 1 ไฟล์อยู่แบบออนไลน์เท่านั้น ({ $size }) และจะยังไม่เข้ามาจนกว่าคุณจะเปิดบนพีซีเครื่องนี้หรืออนุญาตให้ดาวน์โหลด

windows.folders.cloud.previewonmany = ในจำนวนนี้ { $count } ไฟล์จะดาวน์โหลดมายังพีซีเครื่องนี้ก่อน ({ $size })

windows.folders.cloud.previewonone = ในจำนวนนี้ 1 ไฟล์จะดาวน์โหลดมายังพีซีเครื่องนี้ก่อน ({ $size })

windows.folders.cloud.toggle = ดาวน์โหลดไฟล์แบบออนไลน์เท่านั้น

windows.folders.cloud.waitingoffmany = ไฟล์ { $count } ไฟล์อยู่แบบออนไลน์เท่านั้น จึงยังนำเข้ามาไม่ได้

windows.folders.cloud.waitingoffone = ไฟล์ 1 ไฟล์อยู่แบบออนไลน์เท่านั้น จึงยังนำเข้ามาไม่ได้

windows.folders.estdaysmany = { $count } วัน

windows.folders.estdaysone = 1 วัน

windows.folders.estgloss = ไฟล์ที่มีการเปลี่ยนแปลงภายใน 5 นาทีจะอยู่ในช่วงเดียวกัน ไฟล์ที่รับเฉพาะรายละเอียดไม่ใช้งานคิด

windows.folders.estheading = ปริมาณงานโดยประมาณใน journal ของคุณ

windows.folders.estoffline = ดูค่าประมาณไม่ได้ขณะที่ journal ของคุณออฟไลน์ คุณยังยืนยันได้ แล้วไฟล์จะรออยู่บนพีซีเครื่องนี้

windows.folders.estsegmentsmany = ~{ $count } ช่วง

windows.folders.estsegmentsone = ~1 ช่วง

windows.folders.estthoughtsmany = ~{ $count } งานคิด

windows.folders.estthoughtsone = ~1 งานคิด

windows.folders.estunpaired = เชื่อมต่อกับ journal เพื่อดูค่าประมาณ คุณยังยืนยันได้ แล้วไฟล์จะรออยู่บนพีซีเครื่องนี้

windows.folders.estvalues = { $segments } · { $days } · { $thoughts }

windows.folders.facetheading = facet (ไม่บังคับ)

windows.folders.facethelpactive = ช่วงใหม่จากโฟลเดอร์นี้จะเข้า { $facet }

windows.folders.facethelpnone = เลือก facet ที่จะเพิ่มลงในช่วงจากโฟลเดอร์นี้นับจากนี้

windows.folders.facethelpsetup = ช่วงที่นำเข้ามาจากโฟลเดอร์นี้จะไปอยู่ใน { $facet }

windows.folders.facetjournalupdate = อัปเดต journal ของคุณเพื่อเลือก facet

windows.folders.facetnone = ไม่มี

windows.folders.facetoffline = โหลด facet จาก journal ของคุณไม่ได้

windows.folders.facetunpaired = เชื่อมต่อกับ journal เพื่อเลือก facet

windows.folders.fallbackmany = เพิ่มเนื้อหาจากไฟล์ { $count } ไฟล์ไม่ได้ จึงรับเฉพาะรายละเอียด

windows.folders.fallbackone = เพิ่มเนื้อหาจากไฟล์ 1 ไฟล์ไม่ได้ จึงรับเฉพาะรายละเอียด

windows.folders.finishsetup = ตั้งค่า { $folder } ให้เสร็จ

windows.folders.folderlabel = โฟลเดอร์

windows.folders.frombefore = ก่อนวันนี้

windows.folders.intro = เมื่อเปิดใช้ แอป solstone จะรับการเปลี่ยนแปลงจากโฟลเดอร์ที่คุณเลือกและเพิ่มลงใน journal ของคุณเป็นช่วงละ 5 นาที

windows.folders.journalupdate = รอการอัปเดต journal ข้อมูลที่เปลี่ยนแปลงยังรออยู่บนพีซีเครื่องนี้

windows.folders.kind.documents.desc = ไฟล์อย่าง PDF และเอกสารข้อความขนาดยาว การแก้ไขจะเข้ามาหลังจากเนื้อหาเอกสารไม่เปลี่ยนเป็นเวลา 1 ชั่วโมง

windows.folders.kind.documents = เอกสาร

windows.folders.kind.notes.desc = โน้ต markdown และโน้ตข้อความ ระบบจะรับการเปลี่ยนแปลงเมื่อคุณแก้ไข

windows.folders.kind.notes = โน้ต

windows.folders.kind.other.desc = ตัวติดตั้ง ไฟล์เสียง วิดีโอ และไฟล์อื่น ๆ ระบบจะรับเฉพาะชื่อ ขนาด และรายละเอียดไฟล์ โดยไม่รับเนื้อหาไฟล์

windows.folders.kind.other = ไฟล์อื่น (เฉพาะชื่อและรายละเอียด)

windows.folders.kind.photos.desc = ภาพถ่ายและรูปภาพอื่น ๆ

windows.folders.kind.photos = รูปภาพ

windows.folders.kind.screenshots.desc = ภาพหน้าจอที่บันทึกไว้ในโฟลเดอร์นี้

windows.folders.kind.screenshots = ภาพหน้าจอ

windows.folders.kind.transcripts.desc = คำบรรยายและข้อความถอดเสียงที่บันทึกไว้

windows.folders.kind.transcripts = ข้อความถอดเสียง

windows.folders.kindsgoingforward = การเปลี่ยนประเภทไฟล์จะมีผลต่อจากนี้ สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่

windows.folders.many = { $count } โฟลเดอร์

windows.folders.missing = { $folder } ไม่อยู่บนพีซีเครื่องนี้แล้ว

windows.folders.needattentionmany = ต้องตรวจสอบ { $count } โฟลเดอร์

windows.folders.norepeat = รายการที่อยู่ใน journal ของคุณแล้วจะไม่ถูกนำเข้าซ้ำ

windows.folders.nothinguntilconfirm = แอปจะไม่รับข้อมูลจากโฟลเดอร์นี้จนกว่าคุณจะยืนยัน

windows.folders.off = โฟลเดอร์นี้ปิดอยู่ สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่

windows.folders.oneintro = เมื่อเปิดใช้ แอป solstone จะรับการเปลี่ยนแปลงจาก { $folder } และเพิ่มลงใน journal ของคุณเป็นช่วงละ 5 นาที

windows.folders.openfolder = เปิด { $folder }

windows.folders.otheroff = รับเฉพาะชนิดที่คุณเลือก หาก journal อ่านไฟล์ประเภทที่เลือกไม่ได้ ก็ยังได้รับรายละเอียดของไฟล์นั้น

windows.folders.otheron = เมื่อเปิด "ไฟล์อื่น" ระบบจะรับเฉพาะชื่อและรายละเอียดของไฟล์ชนิดที่คุณปิดไว้และไฟล์ที่ใหญ่กว่า 64 MB

windows.folders.overlapbody = ไฟล์ในทั้งสองตำแหน่งอาจเข้า journal ของคุณซ้ำ คุณเลือกโฟลเดอร์อื่นหรือใช้โฟลเดอร์นี้ต่อได้

windows.folders.overlapchoose = เลือกโฟลเดอร์อื่น

windows.folders.overlapoverride = ใช้โฟลเดอร์นี้ต่อ

windows.folders.pausedcomputer = ข้อมูลที่เปลี่ยนแปลงยังรออยู่บนพีซีเครื่องนี้

windows.folders.pausedfolder = คุณพักการซิงก์โฟลเดอร์นี้ไว้ ข้อมูลที่เปลี่ยนแปลงจะรออยู่บนพีซีเครื่องนี้จนกว่าคุณจะทำต่อ

windows.folders.pauselabel = พักการซิงก์

windows.folders.pickertitle = เลือกโฟลเดอร์

windows.folders.preview = ตัวอย่าง

windows.folders.previewboth = { $content } · { $meta }

windows.folders.previewcontentone = ไฟล์ที่มีเนื้อหา 1 ไฟล์ ({ $size })

windows.folders.previewcontentonly = ไฟล์ที่มีเนื้อหา { $content } ไฟล์ ({ $size })

windows.folders.previewcount = { $count } รายการ

windows.folders.previewcountone = 1 รายการ

windows.folders.previewfailed = อ่านโฟลเดอร์นี้เพื่อนับรายการข้างในไม่ได้

windows.folders.previewmetaone = ไฟล์อื่น 1 ไฟล์ (เฉพาะรายละเอียด)

windows.folders.previewmetaonly = ไฟล์อื่น { $meta } ไฟล์ (เฉพาะรายละเอียด)

windows.folders.previewspan = { $count } รายการ · { $start } ถึง { $end }

windows.folders.previewspanone = 1 รายการ · { $start } ถึง { $end }

windows.folders.previewzero = เลือกรายการที่มีอยู่ 0 รายการ

windows.folders.refused = แอป solstone เปิดโฟลเดอร์นี้ไม่ได้ เลือกโฟลเดอร์อื่น

windows.folders.remove = นำโฟลเดอร์ออก

windows.folders.removebody = จะไม่มีอะไรจากโฟลเดอร์นี้เข้า journal ของคุณอีก สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่ และจะไม่มีอะไรใน { $folder } เปลี่ยนแปลง

windows.folders.removeheading = นำ { $folder } ออกจากแอป solstone ไหม?

windows.folders.resumelabel = ซิงก์ต่อ

windows.folders.scopenote = รวมโฟลเดอร์ย่อย ไฟล์ที่ยังดาวน์โหลดไม่เสร็จจะรอจนกว่าจะดาวน์โหลดเสร็จ ระบบจะข้ามไฟล์ที่ซ่อนอยู่

windows.folders.spanall = ทั้งหมด

windows.folders.spannothing = ไม่รวมข้อมูลก่อนวันนี้

windows.folders.spansixmonths = 6 เดือนที่ผ่านมา

windows.folders.spanthirty = 30 วันที่ผ่านมา

windows.folders.spanyear = ปีที่ผ่านมา

windows.folders.startfromtoday = เริ่มตั้งแต่วันนี้

windows.folders.stays = สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่แม้คุณจะลบไฟล์จากโฟลเดอร์ พัก หรือปิดการตั้งค่านี้

windows.folders.tiletitle = โฟลเดอร์

windows.folders.two = { $first }, { $second }

windows.folders.unpaired = ข้อมูลที่เปลี่ยนแปลงจะรออยู่บนพีซีเครื่องนี้จนกว่าคุณจะเชื่อมต่อกับ journal

windows.folders.unreadable = อ่าน { $folder } ไม่ได้

windows.folders.whatcomesin = ข้อมูลที่จะรับ

windows.home.addmoresub = พีซีเครื่องนี้ journal รายการนำเข้า

windows.home.discoverynotnow = ไว้ทีหลัง

windows.home.discoveryobsidianheading = พบบนพีซีเครื่องนี้: Obsidian

windows.home.discoveryobsidianmany = {
    $count ->
   *[other] พบ Obsidian vault จำนวน { $display } แห่งบนพีซีเครื่องนี้
}

windows.home.discoveryobsidianone = เปิดใช้ Obsidian เพื่อนำโน้ตจาก { $vault } เข้า journal ของคุณ

windows.home.discoveryturnon = เปิดใช้

windows.import.allhistory = ประวัติการนำเข้าทั้งหมดใน journal ของคุณ

windows.import.cancelaction = ยกเลิก

windows.import.cancelactiona11y = ยกเลิก { $name }

windows.import.errorchecksum = ไฟล์ที่ได้รับไม่สมบูรณ์ ลองส่งอีกครั้ง

windows.import.errorexpired = รายการนำเข้าที่ยังไม่เสร็จนี้ไม่ได้เปิดอยู่ใน journal ของคุณแล้ว ลองอีกครั้งเพื่อเริ่มใหม่

windows.import.errornospace = พื้นที่ที่เก็บ journal ของคุณไม่พอสำหรับไฟล์นี้ หรือมีรายการนำเข้าที่ยังไม่เสร็จรออยู่มากเกินไป เพิ่มพื้นที่ว่างหรือนำเข้ารายการอื่นให้เสร็จ แล้วลองอีกครั้ง

windows.import.errorunreadable = อ่านสำเนาที่รออยู่บนพีซีเครื่องนี้ไม่ได้แล้ว นำรายการออกแล้วเลือกไฟล์อีกครั้ง

windows.import.expiredword = หมดอายุ

windows.import.holdoffline = กำลังรอให้ journal ของคุณเชื่อมต่ออีกครั้ง

windows.import.intro = เพิ่มไฟล์ที่คุณเลือกที่นี่หรือลากมาวางบนหน้าต่างนี้ journal ของคุณจะระบุชนิดไฟล์

windows.import.morehelper = คู่มือ ตัวเลือก และประวัติการนำเข้าใน journal ของคุณ

windows.import.readytoreviewword = พร้อมให้ตรวจทาน

windows.import.recenta11y = { $name } ส่งถึง journal ของคุณแล้ว { $relative } เปิดใน journal ของคุณ

windows.import.recentmeta = ส่งถึง journal ของคุณแล้ว · { $relative }

windows.import.removereadybody = การดำเนินการนี้จะนำสำเนาบนอุปกรณ์นี้ออก สำเนาที่รออยู่ใน journal ของคุณจะยังอยู่จนกว่าคุณจะละทิ้งหรือจนกว่าจะหมดอายุ

windows.import.reviewaction = ตรวจทานใน journal ของคุณ

windows.import.reviewactiona11y = ตรวจทาน { $name } ใน journal ของคุณ

windows.import.reviewdetail = เก็บไว้ใน journal ของคุณแล้ว ดูตัวอย่างและยืนยันเพื่อเริ่ม

windows.import.reviewdetailbody = เก็บไว้ใน journal ของคุณแล้ว ตรวจทานภายใน 1 ชั่วโมงก่อนที่ journal ของคุณจะนำสำเนาที่รออยู่ออก

windows.import.reviewexpired = สำเนาที่รออยู่ใน journal ของคุณหมดอายุแล้ว อุปกรณ์นี้ยังเก็บไฟล์ไว้

windows.import.rowchecking = กำลังตรวจสอบไฟล์ที่ส่งครบแล้ว

windows.import.rowpaused = พักที่ { $sent } จาก { $total } เมื่อทำต่อได้ ระบบจะเริ่มต่อจากจุดนี้

windows.import.rowprogress = { $sent } จาก { $total } ({ $percent }%)

windows.import.rowsending = กำลังส่งเข้า journal ของคุณ…

windows.import.sectionreview = รอให้คุณตรวจทาน

windows.import.sendagainaction = ส่งอีกครั้งเพื่อตรวจทาน

windows.import.sendagainactiona11y = ส่ง { $name } อีกครั้งเพื่อตรวจทาน

windows.import.stageddays = {
    $count ->
   *[other] { $display } วัน พร้อมให้ตรวจทานใน journal ของคุณ
}

windows.import.stagedfile = { $file } พร้อมให้ตรวจทานใน journal ของคุณ

windows.import.stagedthoughts = {
    $count ->
   *[other] { $display } งานคิด พร้อมให้ตรวจทานใน journal ของคุณ
}

windows.import.stagedthoughtsdays = {
    $thoughts ->
   *[other] { $thoughtsDisplay } งานคิด ครอบคลุม { $days ->
       *[other] { $daysDisplay } วัน
    } พร้อมให้ตรวจทานใน journal ของคุณ
}

windows.import.statusattentionheadline = ต้องตรวจสอบรายการนำเข้า

windows.import.statusattentionsub = เปิด "นำเข้า" เพื่อดูเหตุผล

windows.import.statusreviewheadline = { $count ->
   *[other] รายการนำเข้า { $display } รายการพร้อมให้ตรวจทาน
}

windows.import.statusreviewsub = เปิด "นำเข้า" เพื่อตรวจทานและเริ่ม

windows.import.tilea11y = นำเข้า { $state } { $sub }

windows.import.tilechecking = กำลังตรวจสอบไฟล์

windows.import.tilereadycount = พร้อมแล้วใน journal ของคุณ { $display }

windows.import.tilesendingbytes = { $sent } จาก { $total }

windows.import.tilesendingcount = { $count ->
   *[other] ไฟล์ { $display } ไฟล์
}

windows.import.tilewaitingjournal = กำลังรอ journal ของคุณ

windows.logs.availablelogsareshownbelowcheckthe = บันทึกระบบที่มีแสดงอยู่ด้านล่าง ตรวจดูหมายเหตุว่ามีช่วงที่ขาดหายหรือไม่ก่อนบันทึกสำเนา

windows.logs.copysaved = บันทึกสำเนาแล้ว

windows.logs.couldntreadthelogfilestry = อ่านไฟล์บันทึกระบบไม่ได้ ลองอีกครั้ง

windows.logs.nologfilesareavailableyettry = ยังไม่มีไฟล์บันทึกระบบ ลองอีกครั้งหลังใช้แอป

windows.logs.norecentlogsareavailableyettry = ยังไม่มีบันทึกระบบล่าสุด ลองอีกครั้งหลังใช้แอป

windows.logs.readthelogsbelowthenchoosewhether = อ่านบันทึกระบบด้านล่าง แล้วเลือกว่าจะบันทึกสำเนาหรือไม่

windows.logs.textcontent = อ่านบันทึกระบบล่าสุดของแอป solstone ก่อนบันทึกสำเนาเพื่อรายงานปัญหา จะไม่มีการส่งข้อมูลจากหน้านี้

windows.logs.textcontent2 = อ่านบันทึกระบบล่าสุด

windows.logs.textcontent3 = กำลังอ่านบันทึกระบบ…

windows.logs.textcontent4 = อ่านบันทึกระบบไม่ได้ ลองอีกครั้ง

windows.logs.textcontent5 = บันทึกสำเนาไม่ได้ ลองบันทึกในโฟลเดอร์อื่น

windows.notice.everythingsavedonthispcisgoing = ข้อมูลทั้งหมดที่บันทึกไว้บนพีซีเครื่องนี้กำลังส่งไปยัง journal ของคุณ

windows.notice.everythingyouturnedonisgoinginto = ข้อมูลจากทุกแหล่งที่คุณเปิดกำลังส่งไปยัง journal ของคุณอีกครั้ง

windows.notice.intakeisrunningagain = การรับข้อมูลกลับมาทำงานแล้ว

windows.notice.intakeranintoaproblem = การรับข้อมูลมีปัญหา

windows.notice.itsgoingintoyourjournalagain = ข้อมูลกำลังส่งไปยัง journal ของคุณอีกครั้ง

windows.notice.solstoneisstilloneverythingissaved = solstone ยังเปิดอยู่ ข้อมูลทั้งหมดเก็บไว้บนพีซีเครื่องนี้ และจะส่งไปยัง journal ของคุณเมื่อเชื่อมต่อได้อีกครั้ง

windows.notice.theisback = { $value } กลับมาแล้ว

windows.notice.theneedsyourpermission = { $value } ต้องได้รับสิทธิ์จากคุณ

windows.notice.thesolstoneiconinthetaskbarsays = ดูสาเหตุได้จากไอคอน solstone บนแถบงาน

windows.notice.windowsprivacysettingsareblockingitturn = การตั้งค่าความเป็นส่วนตัวของ windows กำลังปิดกั้น เปิดสิทธิ์เข้าถึง { $value } สำหรับแอปเดสก์ท็อป แล้วข้อมูลจะส่งไปยัง journal ของคุณอีกครั้ง

windows.notice.yourjournalisbackinreach = เชื่อมต่อกับ journal ของคุณได้อีกครั้ง

windows.notice.yourjournalisoutofreach = เชื่อมต่อกับ journal ของคุณไม่ได้

windows.obsidian.chooseobsidianvault = เลือก Obsidian vault ของคุณ

windows.obsidian.vault = vault

windows.obsidian.warning = journal ของคุณมี vault ชื่อ { $vault } จากอุปกรณ์อีกเครื่องอยู่แล้ว หากดำเนินการต่อ การเปลี่ยนแปลงจากทั้งสองอุปกรณ์จะไปยัง journal ของคุณ

windows.obsidian.warningdate = journal ของคุณมี vault ชื่อ { $vault } จากอุปกรณ์อีกเครื่องอยู่แล้ว อัปเดตล่าสุด { $date } หากดำเนินการต่อ การเปลี่ยนแปลงจากทั้งสองอุปกรณ์จะไปยัง journal ของคุณ

windows.obsidian.warningdevice = journal ของคุณมี vault ชื่อ { $vault } จาก { $device } อยู่แล้ว หากดำเนินการต่อ การเปลี่ยนแปลงจากทั้งสองอุปกรณ์จะไปยัง journal ของคุณ

windows.obsidian.warningdevicedate = journal ของคุณมี vault ชื่อ { $vault } จาก { $device } อยู่แล้ว อัปเดตล่าสุด { $date } หากดำเนินการต่อ การเปลี่ยนแปลงจากทั้งสองอุปกรณ์จะไปยัง journal ของคุณ

windows.pill.held = ยืนยันเครื่องหมาย

windows.pill.offline = ออฟไลน์

windows.pill.refused = จับคู่อีกครั้ง

windows.pill.syncpaused = พักการซิงก์แล้ว

windows.quantity.hours = { $count ->
   *[other] { $display } ชั่วโมง
}

windows.quantity.items = { $count ->
   *[other] { $display } รายการ
}

windows.quantity.minutes = { $count ->
   *[other] { $display } นาที
}

windows.quantity.notes = { $count ->
   *[other] { $display } โน้ต
}

windows.quantity.pages = { $count ->
   *[other] { $display } หน้า
}

windows.quantity.screenshots = { $count ->
   *[other] { $display } ภาพหน้าจอ
}

windows.screenshots.bringcount = { $count ->
   *[other] นำภาพหน้าจอ { $display } รูปเข้ามา
}

windows.screenshots.cantcount = { $count ->
   *[other] นำภาพหน้าจอ { $display } รูปเข้ามาไม่ได้ จึงเก็บไว้ในโฟลเดอร์เดิม
}

windows.screenshots.unreadablecount = { $count ->
   *[other] อ่านภาพหน้าจอ { $display } รูปไม่ได้
}

windows.share.close = ปิด

windows.share.image = รูปภาพที่แชร์

windows.share.many = นำรายการเหล่านี้เข้า journal ของคุณไหม?

windows.share.one = นำรายการนี้เข้า journal ของคุณไหม?

windows.share.text = ข้อความที่แชร์

windows.share.uncertain = ตรวจสอบรายการนำเข้าในแอป solstone เพื่อดูว่าบันทึกอะไรไว้แล้วก่อนแชร์อีกครั้ง

windows.share.unsupported = แชร์ข้อความ รูปภาพ หรือไฟล์

windows.sharedsources.also = มีบนอุปกรณ์อื่นด้วย

windows.sharedsources.labelage = { $label } · { $relative }

windows.sharedsources.labelstate = { $label } · { $state }

windows.sharedsources.labelstateage = { $label } · { $state } · { $relative }

windows.sharedsources.many = จากอุปกรณ์อื่น { $count } เครื่อง

windows.sharedsources.one = จากอุปกรณ์อีกเครื่อง

windows.sharedsources.stateage = { $state } · { $relative }

windows.socialjoin.checking = กำลังตรวจสอบ…

windows.socialjoin.discardinvite = ละทิ้งคำเชิญ

windows.socialjoin.needsupdatebody = คำเชิญนี้ต้องใช้ journal เวอร์ชันใหม่กว่าที่รองรับการแชร์ คำเชิญจะยังบันทึกอยู่บนอุปกรณ์นี้ จึงไม่ต้องให้ส่งใหม่ เมื่ออัปเดต journal ของคุณแล้ว ลองอีกครั้ง

windows.socialjoin.needsupdatetitle = journal ของคุณยังเปิดคำเชิญนี้ไม่ได้

windows.socialjoin.notreadybody = journal ของคุณยังอยู่ระหว่างการตั้งค่าหรือกู้คืน คำเชิญจะยังบันทึกอยู่บนอุปกรณ์นี้ จึงไม่ต้องให้ส่งใหม่ ดำเนินการให้เสร็จใน journal แล้วลองอีกครั้ง

windows.socialjoin.notreadytitle = journal ของคุณยังไม่พร้อม

windows.socialjoin.openyourjournal = เปิด journal ของคุณ

windows.socialjoin.stillneedsupdate = ตรวจสอบเมื่อสักครู่ journal ของคุณยังเปิดคำเชิญนี้ไม่ได้

windows.socialjoin.stillnotready = ตรวจสอบเมื่อสักครู่ journal ของคุณยังอยู่ระหว่างการตั้งค่าหรือกู้คืน

windows.socialjoin.unreachable = ตรวจสอบ journal ของคุณไม่ได้ในตอนนี้ คำเชิญยังบันทึกอยู่บนอุปกรณ์นี้ ลองอีกครั้งในอีกสักครู่

windows.time.checkedday = { $count ->
   *[other] ตรวจสอบเมื่อ { $display } วันที่แล้ว
}

windows.time.checkedhour = { $count ->
   *[other] ตรวจสอบเมื่อ { $display } ชั่วโมงที่แล้ว
}

windows.time.checkedminute = { $count ->
   *[other] ตรวจสอบเมื่อ { $display } นาทีที่แล้ว
}

windows.time.nextsave = ในอีก { $minutes }:{ $seconds }

windows.time.takenhours = { $count ->
   *[other] { $display } ชั่วโมงที่แล้ว
}

windows.tray.checkforupdates = ตรวจสอบการอัปเดต…

windows.tray.lessthanaminute = ไม่ถึง 1 นาที

windows.tray.needsarestart = ต้องเริ่มใหม่

windows.tray.onbut = เปิดอยู่ แต่ { $needs }

windows.tray.onconnectedtoyourjournal = เปิดอยู่ เชื่อมต่อกับ journal ของคุณแล้ว

windows.tray.onnotconnectedtoajournal = เปิดอยู่ ยังไม่ได้เชื่อมต่อกับ journal

windows.tray.onsavedonthispc = เปิดอยู่ เก็บไว้บนพีซีเครื่องนี้

windows.tray.solstonewaitingforyoutoconfirmyour = solstone · รอให้คุณยืนยันเครื่องหมายของ journal ของคุณ

windows.tray.starting = กำลังเริ่ม…

windows.tray.storagefaultforowner = บันทึกบนพีซีเครื่องนี้ไม่ได้

windows.tray.text = { $tooltip } { $notice }

windows.tray.theneedspermissioninwindowssettings = { $value } ต้องได้รับสิทธิ์ในการตั้งค่า windows

windows.tray.thestoppedgoingintoyourjournal = { $value } หยุดส่งไปยัง journal ของคุณแล้ว

windows.tray.unknownjournalseenat = พบ journal ที่ไม่รู้จักที่ { $name }

windows.tray.unknownjournalseenthroughtherelay = พบ journal ที่ไม่รู้จักผ่านรีเลย์

windows.tray.updateavailable = มีการอัปเดต

windows.tray.updatecheckfailed = ตรวจสอบการอัปเดตไม่สำเร็จ

windows.tray.updateready = การอัปเดตพร้อมแล้ว · จะติดตั้งเมื่อปิดแล้วเปิดแอปอีกครั้ง

windows.ui.accesswasdenied = ถูกปฏิเสธการเข้าถึง

windows.ui.accesswasdeniedcheckwindowspermissionsfor = ถูกปฏิเสธการเข้าถึง ตรวจสอบสิทธิ์ของแหล่งข้อมูลนี้ใน windows แล้วลองอีกครั้ง

windows.ui.activex474d1b75 = ใช้งานอยู่:

windows.ui.activex68f50a9b = { $leading }· ใช้งานอยู่

windows.ui.activex96879611 = ใช้งานอยู่

windows.ui.activity = กิจกรรมบนหน้าจอ

windows.ui.activityisstillon = กิจกรรมบนหน้าจอยังเปิดอยู่

windows.ui.addappnameswindowtitlesandpage = เพิ่มชื่อแอป ชื่อหน้าต่าง ที่อยู่หน้าเว็บ และสถานะว่าคุณกำลังใช้งานหรือไม่ได้ใช้งาน หรือพีซีเครื่องนี้ล็อกอยู่ ลงใน journal ของคุณ แหล่งข้อมูลนี้เปิดและพักพร้อมกับหน้าจอ ที่อยู่หน้าเว็บรวมเว็บไซต์และพาธ โดยตัดส่วนหลัง ? หรือ #

windows.ui.addmore = เพิ่มอีก

windows.ui.addspdfsaudioimagesandtextyouchoosehereordropont = เลือกไฟล์ที่จะนำเข้า journal ของคุณ หรือลากไฟล์มาวางบนหน้าต่างนี้

windows.ui.addthesolstoneextension = เพิ่มส่วนขยาย solstone

windows.ui.addto = เพิ่มไปยัง { $value }

windows.ui.aglobalshortcuttopauseandresume = แป้นพิมพ์ลัดที่ใช้พักและรับข้อมูลต่อได้จากทุกที่

windows.ui.allcaughtup = ซิงก์ครบแล้ว

windows.ui.allofit = ทั้งหมด

windows.ui.allsourceson = เปิดทุกแหล่งข้อมูล

windows.ui.alouderinputforquietmicrophoneschanges = เพิ่มระดับเสียงเข้าของไมโครโฟนที่เสียงเบา การเปลี่ยนแปลงมีผลทันที การเพิ่มระดับมากขึ้นอาจรับเสียงรบกวนเบื้องหลังมากขึ้นแม้ในห้องเงียบ

windows.ui.alreadyonhome = อยู่หน้าหลักแล้ว

windows.ui.anewlinkfromyourjournalcanbepastedhere = วางลิงก์ใหม่จาก journal ของคุณที่นี่ได้

windows.ui.anotherpairinglinkcouldnotbeadded = เพิ่มลิงก์จับคู่อีกลิงก์ไม่ได้

windows.ui.april = เมษายน

windows.ui.arg0 = { $leading }· { $arg0 }

windows.ui.arg0arg1 = { $arg0 }
    { $arg1 }

windows.ui.arg0arg1arg2 = { $arg0 } { $arg1 }, { $arg2 }

windows.ui.arg0bytes = { $arg0 } ไบต์

windows.ui.arg0gb = { $arg0 } GB

windows.ui.arg0kb = { $arg0 } KB

windows.ui.arg0kbx75b11ba1 = { $arg0 } KB

windows.ui.arg0mb = { $arg0 } MB

windows.ui.arg0mbxff882f00 = { $arg0 } MB

windows.ui.arg0minago = { $arg0 } นาทีที่แล้ว

windows.ui.arg0needsattention = ต้องตรวจสอบ { $arg0 }

windows.ui.arg0ofarg1inyourjournal = { $arg0 } จาก { $arg1 } รายการอยู่ใน journal ของคุณ

windows.ui.arg0tb = { $arg0 } TB

windows.ui.arg0x211b8ba1 = { $arg0 }%

windows.ui.ascreenshotalreadyinyourjournalstaysthereifyoude = ภาพหน้าจอที่อยู่ใน journal ของคุณแล้วจะยังอยู่แม้คุณจะลบจากโฟลเดอร์

windows.ui.ascreenshotthatsonlycopiedtotheclipboardisntsave = ภาพหน้าจอที่คัดลอกไว้ในคลิปบอร์ดอย่างเดียวจะไม่ถูกบันทึก จึงไม่เข้ามา

windows.ui.asegmentisa5minutelocal = ช่วงคือชุดข้อมูล 5 นาทีที่เก็บไว้บนเครื่องนี้จนกว่า journal ของคุณจะได้รับ

windows.ui.attentionneeded = ต้องตรวจสอบ

windows.ui.audio = เสียง

windows.ui.august = สิงหาคม

windows.ui.automaticchecksareoff = ปิดการตรวจสอบอัตโนมัติอยู่

windows.ui.automaticchecksareon = เปิดการตรวจสอบอัตโนมัติอยู่

windows.ui.awindowthatclosesormovescan = หน้าต่างที่ปิดหรือย้ายอาจปรากฏได้ไม่เกิน 1 เฟรมก่อนใช้การเว้น

windows.ui.backgrounddatauserestricted = จำกัดการใช้ข้อมูลเบื้องหลัง

windows.ui.browsers = เบราว์เซอร์

windows.ui.browserstateunavailable = ตอนนี้ไม่มีข้อมูลสถานะของเบราว์เซอร์ ลองอีกครั้งในอีกสักครู่

windows.ui.change = เปลี่ยน

windows.ui.checkedjustnow = ตรวจสอบเมื่อสักครู่

windows.ui.checkforupdates = ตรวจสอบการอัปเดต

windows.ui.checking = กำลังตรวจสอบ…

windows.ui.checkingforupdates = กำลังตรวจสอบการอัปเดต…

windows.ui.checkingword = กำลังตรวจสอบ…

windows.ui.checkingyourjournal = กำลังตรวจสอบ journal ของคุณ

windows.ui.chooseafolder = เลือกโฟลเดอร์

windows.ui.chooseafolderxdbec742d = เลือกโฟลเดอร์…

windows.ui.chooseanapptoexclude = เลือกแอปที่จะเว้น

windows.ui.choosearunningapp = เลือกแอปที่กำลังทำงาน…

windows.ui.choosefiles = เลือกไฟล์…

windows.ui.choosefolder = เลือกโฟลเดอร์

windows.ui.choosehowfarbacktostartthenbringthemin = เลือกว่าจะเริ่มย้อนหลังไปเท่าไร แล้วนำเข้า

windows.ui.choosethefolderyourscreenshotssaveto = เลือกโฟลเดอร์ที่ใช้บันทึกภาพหน้าจอ

windows.ui.choosewhatstaysoutofyourjournal = เลือกสิ่งที่จะเว้นจาก journal ของคุณ การเปลี่ยนแปลงมีผลทันที

windows.ui.claimednotverified = อีกฝั่งระบุมา แต่ยังไม่ได้ยืนยัน

windows.ui.clickthenpressyourshortcut = คลิก แล้วกดแป้นพิมพ์ลัดที่ต้องการ

windows.ui.closenavigation = ปิดการนำทาง

windows.ui.computersound = เสียงจากคอมพิวเตอร์

windows.ui.computersoundlevel = ระดับเสียงจากคอมพิวเตอร์

windows.ui.confirmthemark = ยืนยันเครื่องหมาย

windows.ui.confirmyourjournalsmarktoopen = ยืนยันเครื่องหมายของ journal ของคุณเพื่อเปิด

windows.ui.connectajournal = เชื่อมต่อกับ journal

windows.ui.connected = เชื่อมต่อแล้ว

windows.ui.connectedto = เชื่อมต่อกับ { $value } แล้ว

windows.ui.connecting = กำลังเชื่อมต่อ…

windows.ui.connectingx3d6df245 = กำลังเชื่อมต่อ

windows.ui.connection = การเชื่อมต่อ

windows.ui.connecttoyourjournal = เชื่อมต่อกับ journal ของคุณ

windows.ui.connectyourjournal = เชื่อมต่อกับ journal ของคุณ

windows.ui.continuethisconnection = ใช้การเชื่อมต่อนี้ต่อ

windows.ui.copied = คัดลอกแล้ว

windows.ui.copythefulllinkfromyourchatandopenitagain = คัดลอกลิงก์แบบเต็มจากแชตแล้วเปิดอีกครั้ง

windows.ui.couldnotpausetryagain = พักไม่ได้ ลองอีกครั้ง

windows.ui.couldnotresumetryagain = ทำต่อไม่ได้ ลองอีกครั้ง

windows.ui.couldnotsavethischoiceitmay = บันทึกตัวเลือกนี้ไม่ได้ ตัวเลือกอาจเปลี่ยนหลังเริ่มใหม่ ลองอีกครั้ง

windows.ui.couldnotsavethisdismissaltryagain = บันทึกการปิดนี้ไม่ได้ ลองอีกครั้ง

windows.ui.couldnotsaveturningthisoffitisoffnowbutmayturnon = บันทึกการปิดใช้งานไม่ได้ ตอนนี้ปิดอยู่ แต่อาจเปิดอีกครั้งหลังเริ่มใหม่ ลองอีกครั้ง

windows.ui.couldnotsaveturningthisonitstaysofftryagain = บันทึกการเปิดใช้งานไม่ได้ จึงยังปิดอยู่ ลองอีกครั้ง

windows.ui.couldnotsaveyoursetupprogresstry = บันทึกความคืบหน้าการตั้งค่าของคุณไม่ได้ ลองอีกครั้ง

windows.ui.couldnotupdatestartatlogin = เปลี่ยนการเริ่มเมื่อลงชื่อเข้าใช้ไม่ได้

windows.ui.couldntcheckforupdates = ตรวจสอบการอัปเดตไม่ได้

windows.ui.couldntcheckforupdatessolstonewas = ตรวจสอบการอัปเดตไม่ได้ พบ solstone { $v } จากการตรวจสอบก่อนหน้า

windows.ui.couldntcountyourscreenshots = นับภาพหน้าจอของคุณไม่ได้

windows.ui.couldntdownloadsolstone = ดาวน์โหลด solstone { $value } ไม่ได้

windows.ui.couldntdownloadupdate = ดาวน์โหลดการอัปเดตไม่ได้

windows.ui.couldntfindascreenshotsfolderonthispcchoosethefo = ไม่พบโฟลเดอร์ Screenshots บนพีซีเครื่องนี้ เลือกโฟลเดอร์ที่ใช้บันทึกภาพหน้าจอ

windows.ui.couldntfinishdiscardingwhatsleft = ละทิ้งได้ไม่ครบ ส่วนที่เหลือยังอยู่บนพีซีเครื่องนี้

windows.ui.couldntinstallupdate = ติดตั้งการอัปเดตไม่ได้

windows.ui.couldntloadthesolstoneapps = โหลดสถานะของแอป solstone เมื่อสักครู่ไม่ได้

windows.ui.couldntopenthestorepagein = เปิดหน้าร้านค้าใน { $value } ไม่ได้ ลองอีกครั้งในอีกสักครู่

windows.ui.couldntopenyourjournal = เปิด journal ของคุณไม่ได้

windows.ui.couldntopenyourjournaltryagain = เปิด journal ของคุณไม่ได้ ลองอีกครั้ง

windows.ui.couldntreachyourjournaloveryour = เชื่อมต่อกับ journal ของคุณผ่านเครือข่ายส่วนตัวไม่ได้ เชื่อมต่อ Wi-Fi เดียวกับ journal แล้วลองอีกครั้งด้วยลิงก์จับคู่ใหม่จาก journal ของคุณ

windows.ui.couldntreadimportsonthisdevicenothinghasbeenremo = อ่านรายการนำเข้าบนพีซีเครื่องนี้ไม่ได้ ยังไม่มีรายการใดถูกนำออก

windows.ui.couldntreadyoursavedsourcechoices = อ่านตัวเลือกแหล่งข้อมูลที่บันทึกไว้ไม่ได้ แหล่งข้อมูลปิดอยู่ เลือกแหล่งข้อมูลอีกครั้งในการตั้งค่า

windows.ui.couldntregisterthatshortcut = ลงทะเบียนแป้นพิมพ์ลัดนั้นไม่ได้

windows.ui.couldntremovethistryagain = นำรายการนี้ออกไม่ได้ ลองอีกครั้ง

windows.ui.couldntturntryagain = เปิดใช้งานไม่ได้ ลองอีกครั้ง

windows.ui.couldntverifyjournalsonothing = ยืนยัน journal ของคุณไม่ได้ จึงไม่ได้เชื่อมต่อ ลองอีกครั้งหรือวางลิงก์จับคู่

windows.ui.dayago = { $count ->
    *[other] { $count } วันก่อน
    }

windows.ui.december = ธันวาคม

windows.ui.desktopactivity = กิจกรรมบนเดสก์ท็อป

windows.ui.devicechoice = ตัวเลือกอุปกรณ์

windows.ui.devicepriority = ลำดับความสำคัญของอุปกรณ์

windows.ui.disable = ปิดใช้งาน

windows.ui.dontstartatlogin = ไม่เริ่มเมื่อลงชื่อเข้าใช้

windows.ui.downloaddeferredconnectionstatusunknown = เลื่อนการดาวน์โหลดไว้ เพราะไม่ทราบสถานะการเชื่อมต่อ

windows.ui.downloaddeferredmeteredconnection = เลื่อนการดาวน์โหลดไว้เมื่อใช้การเชื่อมต่อแบบคิดค่าบริการตามปริมาณข้อมูล

windows.ui.downloaddeferredwhileroaming = เลื่อนการดาวน์โหลดไว้ขณะโรมมิ่ง

windows.ui.downloadingsolstone = กำลังดาวน์โหลด solstone { $v }

windows.ui.downloadthelatestfromsolstoneappdownloadwindows = ดาวน์โหลดเวอร์ชันล่าสุดจาก solstone.app/download/windows

windows.ui.edgeandfirefoxsettoenglish = Edge และ Firefox ที่ตั้งเป็นภาษาอังกฤษ

windows.ui.enable = เปิดใช้งาน

windows.ui.enablethepauseresumeshortcut = เปิดใช้แป้นพิมพ์ลัดสำหรับพักและทำต่อ

windows.ui.errorword = ข้อผิดพลาด

windows.ui.esctocancel = กด esc เพื่อยกเลิก

windows.ui.everypicturesavedinarg0comesinnotonlyyourscreens = รับทุกรูปที่บันทึกไว้ใน { $arg0 } รวมถึงรูปที่ไม่ใช่ภาพหน้าจอ

windows.ui.everythingisinyourjournal = ทุกอย่างอยู่ใน journal ของคุณ

windows.ui.exclude = เว้นไว้

windows.ui.exclusionactivity = กิจกรรมการเว้น

windows.ui.failedtoacquiresetuplock = ตอนนี้ตั้งค่าครั้งแรกไม่ได้ รีสตาร์ตแอป solstone แล้วลองอีกครั้ง

windows.ui.february = กุมภาพันธ์

windows.ui.file = ไฟล์

windows.ui.files = ไฟล์

windows.ui.finishconnecting = เชื่อมต่อให้เสร็จ

windows.ui.finishconnectingtoyourjournal = เชื่อมต่อกับ journal ของคุณให้เสร็จ

windows.ui.finishthecurrentconnectionthentryagain = เชื่อมต่อรายการปัจจุบันให้เสร็จ แล้วลองอีกครั้ง

windows.ui.folder = โฟลเดอร์

windows.ui.foundjournalpc = พบ journal ของคุณบนพีซีเครื่องนี้

windows.ui.from = จาก { $value }

windows.ui.frombeforetoday = ก่อนวันนี้

windows.ui.gettingready = กำลังเตรียม…

windows.ui.gettingreadyconnectingtoyourjournal = กำลังเตรียม กำลังเชื่อมต่อกับ journal ของคุณ

windows.ui.gettingthisdeviceready = กำลังเตรียมพีซีเครื่องนี้

windows.ui.globalshortcut = แป้นพิมพ์ลัดส่วนกลาง

windows.ui.goesalongwithit = มาพร้อมกัน

windows.ui.goodafternoon = สวัสดีตอนบ่าย

windows.ui.goodevening = สวัสดีตอนเย็น

windows.ui.goodmorning = สวัสดีตอนเช้า

windows.ui.holdoneormoreofctrlalt = กด Ctrl, Alt, Shift หรือ Win ค้างไว้อย่างน้อยหนึ่งแป้น แล้วกดอีกแป้น

windows.ui.home = หน้าหลัก

windows.ui.homex4e7a5cec = ‹ หน้าหลัก

windows.ui.hourago = { $count ->
    *[other] { $count } ชั่วโมงก่อน
    }

windows.ui.howoftentocheckforupdates = ความถี่ในการตรวจสอบการอัปเดต

windows.ui.idle = ไม่ได้ใช้งาน

windows.ui.ifyouhaventyetaddthe = หากยังไม่ได้เพิ่มส่วนขยาย solstone ให้เพิ่มในเบราว์เซอร์บนพีซีเครื่องนี้ สิ่งที่คุณแชร์จะไปยัง journal ของคุณ

windows.ui.import = นำเข้า

windows.ui.importswaitonthisdeviceuntilyouconnectajournal = รายการนำเข้าจะรออยู่บนอุปกรณ์นี้จนกว่าคุณจะเชื่อมต่อกับ journal

windows.ui.importswaituntilyouconfirmyourjournalsmark = รายการนำเข้าจะรอจนกว่าคุณจะยืนยันเครื่องหมายของ journal ของคุณ

windows.ui.importswaituntilyourjournalisupdated = รายการนำเข้าจะรอจนกว่า journal ของคุณจะได้รับการอัปเดต

windows.ui.inputgain = ระดับขยายเสียงเข้า

windows.ui.installing = กำลังติดตั้ง…

windows.ui.installingsolstone = กำลังติดตั้ง solstone { $v }…

windows.ui.inyourjournal = ส่งถึง journal ของคุณแล้ว

windows.ui.inyourjournalchoosepairadeviceandpastethelinkher = ใน journal ของคุณ เลือก "จับคู่อุปกรณ์" แล้ววางลิงก์ที่นี่

windows.ui.itinstallsthenexttimethesolstoneappstartsincludi = การอัปเดตจะติดตั้งเมื่อแอป solstone เริ่มทำงานครั้งถัดไป รวมถึงตอนที่คุณลงชื่อเข้าใช้ windows

windows.ui.itslargerthanyourjournaltakes = ไฟล์ใหญ่เกินกว่าที่ journal ของคุณจะรับได้

windows.ui.january = มกราคม

windows.ui.journaldetails = รายละเอียด journal

windows.ui.journallastreached = เชื่อมต่อกับ journal ล่าสุด

windows.ui.journalneedsupdatebeforecantake = ต้องอัปเดต journal ของคุณก่อนจึงจะรับโน้ตเหล่านี้ได้ โน้ตจะรออยู่บนคอมพิวเตอร์นี้

windows.ui.journalsync = การซิงก์ journal

windows.ui.journalupdateneeded = ต้องอัปเดต journal

windows.ui.journalversion = เวอร์ชันของ journal

windows.ui.july = กรกฎาคม

windows.ui.june = มิถุนายน

windows.ui.keeponwhilepausedorscreenis = เปิดไว้ขณะพักหรือปิดหน้าจอ

windows.ui.keepprivatewindowsoutofyourjournal = เว้นหน้าต่างส่วนตัวจาก journal ของคุณ: ตั้ง Edge และ Firefox เป็นภาษาอังกฤษ

windows.ui.keptonthispc = เก็บไว้บนพีซีเครื่องนี้

windows.ui.keptonthispcnotreachingyour = เก็บไว้บนพีซีเครื่องนี้ ตอนนี้ข้อมูลส่งไม่ถึง journal ของคุณ

windows.ui.label = ยังไม่ได้จับคู่ จับคู่เพื่อซิงก์ journal ของคุณ

windows.ui.lastchecked = ตรวจสอบล่าสุด

windows.ui.lastreached = เชื่อมต่อได้ล่าสุด

windows.ui.lasttakenin = รับข้อมูลล่าสุด

windows.ui.leftout = เว้นไว้แล้ว

windows.ui.madebysolpbc = สร้างโดย sol pbc

windows.ui.march = มีนาคม

windows.ui.mark = เครื่องหมาย

windows.ui.markunavailable = เครื่องหมาย·ใช้งานไม่ได้

windows.ui.markunavailablex5acbd11e = เครื่องหมาย · ใช้งานไม่ได้

windows.ui.may = พฤษภาคม

windows.ui.microphone = ไมโครโฟน

windows.ui.microphonelevel = ระดับเสียงไมโครโฟน

windows.ui.microphones = ไมโครโฟน

windows.ui.minuteago = { $count ->
    *[other] { $count } นาทีก่อน
    }

windows.ui.moreaboutthis = ข้อมูลเพิ่มเติม

windows.ui.moreimports = นำเข้าเพิ่มเติม

windows.ui.movedown = เลื่อน { $name } ลง

windows.ui.moveup = เลื่อน { $name } ขึ้น

windows.ui.n1passwordbitwardenandtheotherpasswordmanager = เว้น 1Password, Bitwarden และแอปตัวจัดการรหัสผ่านอื่นที่แสดงในการตั้งค่า แต่ไม่เว้นตัวจัดการรหัสผ่านในเบราว์เซอร์ คุณพักได้ทุกเมื่อ

windows.ui.needsattentionword = ต้องตรวจสอบ

windows.ui.needspermission = ต้องให้สิทธิ์

windows.ui.next = ถัดไป

windows.ui.nextsave = บันทึกครั้งถัดไป

windows.ui.nobrowserconnectednow = ตอนนี้ไม่มีเบราว์เซอร์เชื่อมต่ออยู่

windows.ui.nocredentialaccess = พีซีเครื่องนี้อ่านการเชื่อมต่อที่บันทึกไว้ไม่ได้ รีสตาร์ตแอป solstone แล้วลองอีกครั้ง

windows.ui.noexclusionsactive = ไม่มีการเว้นที่ใช้งานอยู่

windows.ui.noidentitypresented = ไม่ได้แสดงข้อมูลระบุตัวตน

windows.ui.noinputdevice = ไม่มีอุปกรณ์รับข้อมูล

windows.ui.nokeywordsyet = ยังไม่มีคำสำคัญ

windows.ui.nolocaljournaltoconnectto = ไม่พบ journal บนพีซีเครื่องนี้ เปิด journal ของคุณหรือวางลิงก์จับคู่

windows.ui.nomicrophonefound = ไม่พบไมโครโฟน

windows.ui.nomicrophoneinputdevices = ไม่มีอุปกรณ์รับเสียงไมโครโฟน

windows.ui.nomicrophoneisavailableconnectorenableoneinwindo = ไม่มีไมโครโฟนที่ใช้งานได้ เชื่อมต่อหรือเปิดใช้งานไมโครโฟนในการตั้งค่าเสียงของ windows แอป solstone จะเริ่มใช้เอง

windows.ui.nonedisplay = ไม่มี

windows.ui.nootherappsrunning = ไม่มีแอปอื่นกำลังทำงาน

windows.ui.noroommorerightnownew = ตอนนี้ไม่มีพื้นที่เพิ่ม จะรับหน้าใหม่อีกครั้งเมื่อมีพื้นที่ว่าง

windows.ui.noshortcutset = ยังไม่ได้ตั้งแป้นพิมพ์ลัด

windows.ui.nosoundoutputfound = ไม่พบอุปกรณ์ส่งเสียง

windows.ui.nosoundoutputisavailableconnectorenableoneinwind = ไม่มีอุปกรณ์ส่งเสียงที่ใช้งานได้ เชื่อมต่อหรือเปิดใช้งานอุปกรณ์ในการตั้งค่าเสียงของ windows แอป solstone จะเริ่มใช้เอง

windows.ui.notpresented = ไม่ได้ · แสดง

windows.ui.notanswered = ยังไม่ได้ตอบ

windows.ui.notavailable = ใช้งานไม่ได้

windows.ui.notavailablerightnow = ตอนนี้ใช้งานไม่ได้

windows.ui.notcheckedforupdatesyet = ยังไม่ได้ตรวจสอบการอัปเดต

windows.ui.notgoingtoyourjournalrightnoweachonesayswhy = ตอนนี้ยังไม่ส่งเข้า journal ของคุณ ดูเหตุผลได้ในแต่ละรายการ

windows.ui.nothingexcludedyet = ยังไม่ได้เว้นอะไร

windows.ui.nothingfrombeforetoday = ไม่รวมข้อมูลก่อนวันนี้

windows.ui.nothingwassavedonthisdevice = ไม่ได้บันทึกอะไรบนอุปกรณ์นี้

windows.ui.nothingyet = ยังไม่มี

windows.ui.nothingyetxec5a8da6 = ยังไม่มีรายการ

windows.ui.notonthiscomputer = ไม่ได้อยู่บนเครื่องนี้

windows.ui.notreachingyourjournalrightnow = ตอนนี้ยังส่งไม่ถึง journal ของคุณ

windows.ui.notreported = ยังไม่มีรายงาน

windows.ui.notyet = ยังไม่มี

windows.ui.nousagedataiseversentupdate = การตรวจสอบการอัปเดตจะดึงไฟล์อัปเดตที่ลงนามแล้วจาก updates.solstone.app และทิ้งบันทึกระบบของเซิร์ฟเวอร์ตามปกติเหมือนการเข้าเว็บไซต์ทั่วไป โดยไม่มีการส่งข้อมูลการใช้งาน

windows.ui.november = พฤศจิกายน

windows.ui.october = ตุลาคม

windows.ui.offline = ออฟไลน์

windows.ui.onlywhatthesolstoneappcantellisascreenshotcomesi = แอป solstone จะรับเฉพาะไฟล์ที่ระบุได้ว่าเป็นภาพหน้าจอ

windows.ui.onthesitesyouallowthesolstoneextensiontakesinthe = บนเว็บไซต์ที่คุณอนุญาต ส่วนขยาย solstone จะรับข้อความและเค้าโครงคร่าว ๆ ของหน้าเว็บ แล้วทั้งหมดจะเข้าสู่ journal ของคุณ

windows.ui.onthisdevice = บนอุปกรณ์นี้

windows.ui.openfolder = เปิดโฟลเดอร์

windows.ui.opennavigation = เปิดการนำทาง

windows.ui.opensettings = เปิดการตั้งค่า

windows.ui.opensoundsettings = เปิดการตั้งค่าเสียง

windows.ui.openwindowssettings = เปิดการตั้งค่า windows

windows.ui.otherfilesinarg0staywheretheyare = ไฟล์อื่นใน { $arg0 } จะอยู่ที่เดิม

windows.ui.pageaddresses = ที่อยู่หน้าเว็บ

windows.ui.pageaddressesedgeandchrome = ที่อยู่หน้าเว็บ (Edge และ Chrome)

windows.ui.pairagain = จับคู่อีกครั้ง

windows.ui.pairedwith = จับคู่กับ { $value } แล้ว

windows.ui.pairing = การจับคู่

windows.ui.pairingcancellednothingthispchaskept = ยกเลิกการจับคู่แล้ว เมื่อพร้อม ให้วางลิงก์ใหม่จาก journal ของคุณ

windows.ui.pairingdidntgothroughgeta = จับคู่ไม่สำเร็จ รับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วลองอีกครั้ง

windows.ui.pairinglinkfromyourjournal = ลิงก์จับคู่จาก journal ของคุณ

windows.ui.pairthispctoyourjournalto = จับคู่พีซีเครื่องนี้กับ journal ของคุณเพื่อเปิด

windows.ui.pairtodelivertoyourjournal = จับคู่เพื่อส่งข้อมูลไปยัง journal ของคุณ

windows.ui.pairwithyourjournalfirst = จับคู่กับ journal ของคุณก่อน

windows.ui.partvaultcantberead = อ่าน vault นี้บางส่วนไม่ได้ ตรวจสอบสิทธิ์ของโฟลเดอร์ภายใน ส่วนที่เหลือจะยังส่งไปยัง journal ของคุณ

windows.ui.pausedlessthanaminuteleft = พักอยู่ เหลือไม่ถึง 1 นาที

windows.ui.pauseduntilyouresume = พักอยู่จนกว่าคุณจะทำต่อ

windows.ui.pausedwiththerestofthesolstone = พักพร้อมส่วนอื่นของแอป solstone การพักไม่ระงับการส่งข้อมูลที่รับมาแล้ว

windows.ui.pausedword = พักอยู่

windows.ui.pausedxa7a9dc5b = พักอยู่

windows.ui.pauseresume = พัก / ทำต่อ

windows.ui.pausesallsources = พักทุกแหล่งข้อมูล

windows.ui.placeholder = วางลิงก์จับคู่จาก journal ของคุณ

windows.ui.placeholder2 = คำสำคัญ เช่น ธนาคาร

windows.ui.pressyourshortcut = กดแป้นพิมพ์ลัดของคุณ…

windows.ui.previewpaused = พักการแสดงตัวอย่างอยู่

windows.ui.privacy = ความเป็นส่วนตัว

windows.ui.privatewindows = หน้าต่างส่วนตัว

windows.ui.progresstext = ขั้นตอน { $stepnum } จาก { $totalsteps }

windows.ui.quitsolstone = ออกจาก solstone

windows.ui.readytosetupword = พร้อมตั้งค่า

windows.ui.recent = ล่าสุด

windows.ui.relaunchtoinstall = เปิดแอปอีกครั้งเพื่อติดตั้ง

windows.ui.remove = นำ { $value } ออก

windows.ui.removearg0 = นำ { $arg0 } ออกไหม?

windows.ui.removex7e5608ab = นำออก

windows.ui.restartintake = เริ่มรับข้อมูลใหม่

windows.ui.retrying = กำลังลองอีกครั้ง { $value }

windows.ui.saveacopyofrecentlogs = บันทึกสำเนาบันทึกระบบล่าสุด

windows.ui.savedonthisdevicearg0 = บันทึกบนอุปกรณ์นี้แล้ว: { $arg0 }

windows.ui.savingonthisdevicearg0ofarg1 = กำลังบันทึกบนอุปกรณ์นี้: { $arg0 } จาก { $arg1 }

windows.ui.screen = หน้าจอ

windows.ui.screenalsoaddstheappsyouuse = แหล่งข้อมูลหน้าจอยังเพิ่มแอปที่คุณใช้ พร้อมชื่อหน้าต่างและที่อยู่หน้าเว็บ ลงใน journal ของคุณ คุณปิดส่วนนี้ได้ในการตั้งค่า

windows.ui.screenarg0computersoundarg1micarg2desktopactivit = หน้าจอ: { $arg0 } · เสียงจากคอมพิวเตอร์: { $arg1 } · ไมโครโฟน: { $arg2 } · กิจกรรมบนเดสก์ท็อป: { $arg3 }

windows.ui.screenpreview = ตัวอย่างหน้าจอ

windows.ui.screenshots = ภาพหน้าจอ

windows.ui.screenshotsalreadyinyourjournalarentbroughtinaga = ภาพหน้าจอที่อยู่ใน journal ของคุณแล้วจะไม่ถูกนำเข้าซ้ำ

windows.ui.screenshotsyoutakewhileitspauseddontcomein = ภาพหน้าจอที่คุณถ่ายขณะพักจะไม่ถูกนำเข้า

windows.ui.segmentsthathavenotreachedyourjournal = ช่วงที่ยังส่งไม่ถึง journal ของคุณจะยังอยู่บนพีซีเครื่องนี้จนกว่า journal จะยืนยันว่าได้รับแล้ว หรือจนกว่าคุณจะเลือกลบรายการที่พักไว้ในรายละเอียดทางเทคนิค

windows.ui.selecteddevice = อุปกรณ์ที่เลือก

windows.ui.sendingtoyourjournal = กำลังส่งไปยัง journal ของคุณ

windows.ui.sendingword = กำลังส่ง

windows.ui.september = กันยายน

windows.ui.set = ตั้งค่า

windows.ui.settingupword = กำลังตั้งค่า

windows.ui.setupconnectionchanged = การเชื่อมต่อเปลี่ยนไปขณะตั้งค่า เริ่มใหม่จาก journal ของคุณ

windows.ui.setupisbusytryagainina = กำลังตั้งค่าอยู่ ลองอีกครั้งในอีกสักครู่

windows.ui.setupprogresscouldnotbesaved = บันทึกความคืบหน้าการตั้งค่าบนพีซีเครื่องนี้ไม่ได้ ตรวจสอบพื้นที่ว่างแล้วลองอีกครั้ง

windows.ui.setupsequenceisunavailableinthisbuild = แอป solstone เวอร์ชันนี้ไม่มีขั้นตอนการตั้งค่าที่มีคำแนะนำ ให้เชื่อมต่อจาก journal ของคุณแทน

windows.ui.setupunavailable = ตอนนี้ตั้งค่าครั้งแรกไม่ได้ รีสตาร์ตแอป solstone แล้วลองอีกครั้ง

windows.ui.sharesoundfromthiscomputer = แชร์เสียงจากพีซีเครื่องนี้

windows.ui.shareyourscreen = แชร์หน้าจอของคุณ

windows.ui.shortcut = แป้นพิมพ์ลัด

windows.ui.shortcutsetbutturnedoff = ตั้งแป้นพิมพ์ลัดแล้ว แต่ยังปิดอยู่

windows.ui.skip = ข้าม

windows.ui.sofar = จนถึงตอนนี้

windows.ui.solstoneappcantreadvault = แอป solstone อ่าน vault นี้ไม่ได้ ตรวจสอบว่าโฟลเดอร์ยังอยู่และไดรฟ์ที่เก็บโฟลเดอร์ยังเชื่อมต่ออยู่ ระหว่างที่เข้าถึงไม่ได้ จะไม่มีอะไรเปลี่ยนใน journal ของคุณ

windows.ui.solstoneappcouldntsaveits = แอป solstone บันทึกตำแหน่งที่ทำค้างไว้สำหรับ vault นี้ไม่ได้ ตรวจสอบว่าเครื่องนี้มีพื้นที่ว่าง

windows.ui.solstoneappdidntfindvault = แอป solstone ไม่พบ vault บนเครื่องนี้ ให้เลือกโฟลเดอร์ของ vault แทน

windows.ui.solstoneapptakesnotesonevault = แอป solstone รับโน้ตจาก vault หนึ่งแห่งบนเครื่องนี้ โน้ตทั้งหมดจะเข้า journal ของคุณ จากนั้นจะส่งแต่ละโน้ตเมื่อมีการเปลี่ยนแปลง vault ของคุณจะคงเดิม

windows.ui.solstonearg0installsthenexttimethesolstoneappsta = solstone { $arg0 } จะติดตั้งเมื่อแอป solstone เริ่มทำงานครั้งถัดไป รวมถึงตอนที่คุณลงชื่อเข้าใช้ windows

windows.ui.solstoneisavailable = มี solstone { $v } ให้ใช้งาน

windows.ui.solstoneisreadytoinstall = solstone { $v } พร้อมติดตั้ง

windows.ui.solstonereadyinstall = solstone พร้อมติดตั้ง

windows.ui.somenotescouldntgointo = ส่งโน้ตบางรายการไปยัง journal ของคุณไม่ได้ แอป solstone จะลองส่งอีกครั้งเมื่อเริ่มทำงานครั้งถัดไป

windows.ui.somethingansweredpcatisnt = มีสิ่งหนึ่งตอบพีซีเครื่องนี้ที่ { $value } และสิ่งนั้นไม่ใช่ journal ที่จับคู่กับเครื่องนี้ อาจเป็นอุปกรณ์อื่นที่ใช้ที่อยู่นั้นอยู่ตอนนี้ หรือเป็น journal ของคุณหากมีการรีเซ็ตข้อมูลระบุตัว ถ้าเครื่องหมายใต้ "สิ่งที่ตอบกลับ" ตรงกับเครื่องหมายที่ journal ของคุณแสดงตอนนี้ ให้จับคู่พีซีเครื่องนี้อีกครั้ง

windows.ui.somethingansweredpcthroughrelayisn = มีบางอย่างตอบกลับพีซีเครื่องนี้ผ่านรีเลย์ และไม่ใช่ journal ที่พีซีเครื่องนี้จับคู่ไว้ ผลนี้มีความแน่นอนน้อยกว่าการเชื่อมต่อโดยตรง หากเครื่องหมายใต้ "สิ่งที่ตอบกลับ" ตรงกับที่ journal ของคุณแสดงอยู่ตอนนี้ ให้จับคู่พีซีเครื่องนี้อีกครั้ง มิฉะนั้นอย่าจับคู่

windows.ui.somethingotherthanyourjournalansweredcompare = มีบางอย่างตอบกลับแทน journal ของคุณ

windows.ui.somethingyouwereaddingdidntfinishsavingadditagai = เก็บบางรายการที่คุณกำลังเพิ่มไม่เสร็จ เพิ่มอีกครั้ง

windows.ui.sourcesetupisunfinished = ตั้งค่าแหล่งข้อมูลให้เสร็จก่อน แล้วลองอีกครั้ง

windows.ui.startfromtoday = เริ่มตั้งแต่วันนี้

windows.ui.state = สถานะ

windows.ui.status = สถานะ

windows.ui.storage = พื้นที่จัดเก็บ

windows.ui.storagelocation = ตำแหน่งที่จัดเก็บ

windows.ui.storeappsallappsfromthemicrosoft = แอปจาก Store (ทั้งหมด) แอปจาก Microsoft Store ใช้รายการเดียวกัน เมื่อเว้นรายการนี้จึงเว้นทุกแอปในกลุ่ม

windows.ui.storedlocally = เก็บไว้บนเครื่องแล้ว { $value }

windows.ui.storedonthispc = เก็บไว้บนพีซีเครื่องนี้แล้ว

windows.ui.sync = ซิงก์

windows.ui.text = { $name }. { $value2 }

windows.ui.text3 = { $name }, { $name2 } · { $value3 } { $value4 }

windows.ui.text6 = { $status }: { $reason }

windows.ui.textcontent = มีลิงก์จับคู่อีกลิงก์เข้ามา เลือกใช้หรือปิดได้

windows.ui.textcontent2 = กำลังจับคู่…

windows.ui.textcontent4 = ล้างแป้นพิมพ์ลัด

windows.ui.textcontent5 = { $level }×

windows.ui.textfilestxt = ไฟล์ข้อความ (*.txt)

windows.ui.thatcomboisinusebyanother = แอปอื่นใช้ชุดแป้นนี้อยู่ เลือกชุดอื่น

windows.ui.thatdidnotfinish = ขั้นตอนนั้นไม่เสร็จ

windows.ui.thatfolderisntobsidianvault = โฟลเดอร์นั้นไม่ใช่ vault ของ Obsidian จึงไม่มีการส่งข้อมูล

windows.ui.thatfoldersnamecant = ใช้ชื่อโฟลเดอร์นั้นเป็นชื่อ vault ใน journal ของคุณไม่ได้ เปลี่ยนชื่อโฟลเดอร์แล้วลองอีกครั้ง

windows.ui.thatpairinglinkisntonethe = แอป solstone อ่านลิงก์จับคู่นั้นไม่ได้ รับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วลองอีกครั้ง

windows.ui.thearg0folderisntonthispcanymore = โฟลเดอร์ { $arg0 } ไม่อยู่บนพีซีเครื่องนี้แล้ว

windows.ui.thecopyisalreadygonesothisonlyclearsitfromhere = สำเนาไม่มีอยู่แล้ว การดำเนินการนี้เพียงนำรายการออกจากที่นี่

windows.ui.thecopyonthisdeviceismissing = ไม่พบสำเนาบนอุปกรณ์นี้

windows.ui.thedownloaddidnotfinish = { $leading }· ดาวน์โหลดไม่เสร็จ

windows.ui.thelast30days = 30 วันที่ผ่านมา

windows.ui.thelast6months = 6 เดือนที่ผ่านมา

windows.ui.thelastcheckforupdatesfailed = { $leading }· ตรวจสอบการอัปเดตครั้งล่าสุดไม่สำเร็จ

windows.ui.thelastyear = ปีที่ผ่านมา

windows.ui.thepairingwindowclosedgetanew = ช่วงเวลาจับคู่สิ้นสุดแล้ว รับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วลองอีกครั้ง

windows.ui.thereisntenoughroomonthisdevice = พื้นที่บนอุปกรณ์นี้ไม่พอ

windows.ui.theserulesareactivenowbutcouldn = กฎเหล่านี้มีผลอยู่ตอนนี้ แต่บันทึกไม่ได้ จึงอาจไม่อยู่หลังเริ่มใหม่

windows.ui.thesolstoneappusesonemicrophoneat = แอป solstone ใช้ไมโครโฟนทีละตัว เลือกตัวที่จะใช้และระดับการขยายเสียง

windows.ui.thetopenabledmicrophoneisuseduse = ระบบจะใช้ไมโครโฟนตัวบนสุดที่เปิดใช้งาน ใช้ ↑ ↓ เพื่อจัดลำดับ หากใช้ตัวนั้นไม่ได้ แอป solstone จะใช้ตัวถัดไป

windows.ui.theupdatecouldntbeinstalled = { $leading }· ติดตั้งการอัปเดตไม่ได้

windows.ui.thisbuildcantupdateitself = บิลด์นี้อัปเดตเองไม่ได้

windows.ui.thisconnectioncouldnotbesavedtry = บันทึกการเชื่อมต่อนี้ไม่ได้ ลองอีกครั้งหรือวางลิงก์จับคู่จาก journal ของคุณ

windows.ui.thisconnectioncouldnotfinishtryagain = เชื่อมต่อไม่สำเร็จ ลองอีกครั้งหรือวางลิงก์จับคู่ใหม่จาก journal ของคุณ

windows.ui.thisconnectioncouldnotfinishtryagain2 = เชื่อมต่อไม่สำเร็จ ลองอีกครั้ง

windows.ui.thiscouldntbereadadditagain = อ่านรายการนี้ไม่ได้ เพิ่มอีกครั้ง

windows.ui.thisdevicecantconvertthisphoto = อุปกรณ์นี้แปลงรูปภาพนี้ไม่ได้

windows.ui.thisdevicecouldntopenitssaved = พีซีเครื่องนี้เปิดการเชื่อมต่อกับ journal ของคุณที่บันทึกไว้ไม่ได้ ข้อมูลที่รอส่งยังอยู่ที่นี่ จับคู่อีกครั้งเพื่อเชื่อมต่อใหม่

windows.ui.thisdeviceisnotpairedwithyourjournalimportswaith = อุปกรณ์นี้ยังไม่ได้จับคู่กับ journal ของคุณ รายการนำเข้าจะรออยู่ที่นี่จนกว่าคุณจะเชื่อมต่อกับ journal

windows.ui.thisdeviceisntonanetwork = พีซีเครื่องนี้ไม่ได้เชื่อมต่อเครือข่าย การจับคู่ต้องเชื่อมต่อกับ journal ของคุณโดยตรง ให้เชื่อมต่อ Wi-Fi เดียวกับ journal แล้วลองอีกครั้ง ข้อมูลทั้งหมดที่แอป solstone รับอยู่บนพีซีเครื่องนี้และจะซิงก์เมื่อคุณเชื่อมต่อใหม่

windows.ui.thisjournallinkisntvalid = ลิงก์ journal นี้ไม่ถูกต้อง

windows.ui.thislinkcouldnotbedismissedtry = ปิดลิงก์นี้ไม่ได้ ลองอีกครั้ง

windows.ui.thislinkcouldnotbeusedtry = ใช้ลิงก์นี้ไม่ได้ ลองอีกครั้ง

windows.ui.thislistappliestoactivitytoo = รายการนี้ใช้กับกิจกรรมบนหน้าจอด้วย

windows.ui.thisonlytakesamoment = ใช้เวลาเพียงครู่เดียว

windows.ui.thispc = พีซีเครื่องนี้

windows.ui.thispccantconnecttoyour = พีซีเครื่องนี้เชื่อมต่อกับ journal ของคุณด้วยการจับคู่ที่บันทึกไว้ไม่ได้ รับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วจับคู่อีกครั้ง

windows.ui.thispccouldntworkoutyour = พีซีเครื่องนี้หาเครื่องหมายของ journal ของคุณไม่ได้ จึงไม่มีเครื่องหมายให้เทียบ ดำเนินการต่อเมื่อคุณแน่ใจว่าลิงก์มาจาก journal ของคุณเท่านั้น

windows.ui.thisreadsthewindowtitleandmatches = ฟังก์ชันนี้อ่านชื่อหน้าต่างเพื่อจำแนกหน้าต่างส่วนตัวใน Edge และ Firefox ตรวจสอบกับ Edge 153 และ Firefox 156 ที่ตั้งเป็นภาษาอังกฤษทั้งคู่แล้ว การอัปเดตเบราว์เซอร์หรือการใช้ภาษาอื่นอาจเปลี่ยนชื่อหน้าต่าง และหน้าต่างส่วนตัวในเบราว์เซอร์นั้นอาจไปถึง journal ของคุณ Chrome 153 และ Brave 153 ไม่แสดงโหมดส่วนตัวในชื่อหน้าต่าง ส่วนเบราว์เซอร์อื่นไม่ได้อยู่ในการตรวจนี้ หน้าต่างส่วนตัวของเบราว์เซอร์เหล่านั้นจึงไปถึง journal ของคุณ หากต้องการเว้นทุกหน้าต่างของเบราว์เซอร์ใดจาก journal ให้เพิ่มเบราว์เซอร์นั้นในรายการแอปที่เว้นไว้ด้านล่าง

windows.ui.thisremovesthecopyonthisdevicesoitwontreachyourj = การดำเนินการนี้จะนำสำเนาบนอุปกรณ์นี้ออก รายการจึงจะส่งไม่ถึง journal ของคุณ

windows.ui.thisremovesthecopyonthisdeviceyourjournalmaystil = การดำเนินการนี้จะนำสำเนาบนอุปกรณ์นี้ออก journal ของคุณอาจยังนำเข้าสำเนาที่มีอยู่แล้ว

windows.ui.thissetuplinkcouldnotbeused = ใช้ลิงก์ตั้งค่านี้ไม่ได้ กลับไปที่ journal ของคุณเพื่อรับลิงก์ใหม่ หรือวางลิงก์จับคู่ที่นี่

windows.ui.thisstepcouldnotfinishtryagain = ทำขั้นตอนนี้ไม่สำเร็จ ลองอีกครั้ง

windows.ui.thisstepcouldntfinishtryagain = ทำขั้นตอนนี้ไม่สำเร็จ ลองอีกครั้ง

windows.ui.titlekeywords = คำสำคัญในชื่อหน้าต่าง

windows.ui.titlekeywordtoexclude = คำสำคัญในชื่อหน้าต่างที่จะเว้น

windows.ui.toolargebring = ใหญ่เกินกว่าจะนำเข้าได้

windows.ui.trynow = ลองตอนนี้

windows.ui.trynowarg0 = ลองตอนนี้ { $arg0 }

windows.ui.tryopeningthelinkagain = ลองเปิดลิงก์อีกครั้ง

windows.ui.turningoffstopsbringingchangeswhat = เมื่อปิดแล้ว ระบบจะหยุดรับการเปลี่ยนแปลง สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่ ส่วนที่รอส่งจะอยู่บนเครื่องนี้จนกว่าคุณจะเปิดอีกครั้ง

windows.ui.turnitonanytime = คุณเปิดใช้ได้ทุกเมื่อ

windows.ui.turnoff = ปิด

windows.ui.turnon = เปิด { $accessiblename }

windows.ui.unavailable = ใช้งานไม่ได้

windows.ui.unavailableword = ใช้งานไม่ได้

windows.ui.unknown = ไม่ทราบ

windows.ui.unknownjournals = journal ที่ไม่รู้จัก

windows.ui.untiliresume = จนกว่าฉันจะทำต่อ

windows.ui.usethislink = ใช้ลิงก์นี้

windows.ui.usevault = ใช้ vault นี้

windows.ui.value15minutes = 15 นาที

windows.ui.value1hour = 1 ชม.

windows.ui.value30minutes = 30 นาที

windows.ui.vaults = vault

windows.ui.vaultscomputer = vault บนเครื่องนี้

windows.ui.vaultwithnamealreadyjournal = มี vault ชื่อนี้อยู่ใน journal ของคุณแล้ว

windows.ui.viewdetails = ดูรายละเอียด

windows.ui.waiting = กำลังรอ

windows.ui.waitingforajournalupdateyourscreenshotswaitonthi = รอการอัปเดต journal ภาพหน้าจอของคุณยังรออยู่บนพีซีเครื่องนี้

windows.ui.waitingforyouranswer = รอคำตอบจากคุณ

windows.ui.waitingforyoutoconfirmyourjournalsmark = รอให้คุณยืนยันเครื่องหมายของ journal ของคุณ

windows.ui.waitingjournalupdate = กำลังรอการอัปเดต journal

windows.ui.waitingreachjournal = รอเชื่อมต่อกับ journal ของคุณ

windows.ui.waitingtogotoyourjournal = รอส่งเข้า journal ของคุณ

windows.ui.waitingtogotoyourjournalx5d789db5 = รอส่งไปยัง journal ของคุณ

windows.ui.waitingtosync = รอซิงก์

windows.ui.waitingword = กำลังรอ

windows.ui.whatanswered = สิ่งที่ตอบกลับ

windows.ui.whatsalreadyinyourjournalstayswhenyoupauseorturn = สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่เมื่อคุณพักหรือปิดตัวเลือกนี้

windows.ui.whatyousharestaysonthispc = สิ่งที่คุณแชร์จะอยู่บนพีซีเครื่องนี้จนกว่าจะไปยัง journal บนอุปกรณ์ของคุณเอง journal ของคุณเป็นส่วนตัวเสมอและเป็นของคุณคนเดียว

windows.ui.whatyouturnongoesintoyour = ข้อมูลจากแหล่งที่คุณเปิดจะไปยัง journal ของคุณ

windows.ui.whilethisisonthesolstoneapptakesinsoundandallofi = เมื่อเปิดไว้ แอป solstone จะรับเสียง และทั้งหมดจะไปยัง journal ของคุณ

windows.ui.whilethisisonthesolstoneapptakesinthescreenshots = เมื่อเปิดไว้ แอป solstone จะรับภาพหน้าจอที่คุณถ่ายบนพีซีเครื่องนี้ และ journal ของคุณจะเก็บแต่ละรูปไว้ตามนาทีที่ถ่าย

windows.ui.whilethisisonthesolstoneapptakesinwhatsonyourscr = เมื่อเปิดไว้ แอป solstone จะรับสิ่งที่อยู่บนหน้าจอของคุณ และทั้งหมดจะไปยัง journal ของคุณ

windows.ui.windowsfromtheseappsneverreachyour = หน้าต่างจากแอปเหล่านี้จะไม่ไปถึง journal ของคุณ

windows.ui.windowswhosetitlecontainsawordyou = หน้าต่างที่มีคำที่คุณเลือกอยู่ในชื่อจะไม่ไปถึง journal ของคุณ

windows.ui.withactivity = พร้อมกิจกรรม

windows.ui.withcomputersound = พร้อมเสียงจากคอมพิวเตอร์

windows.ui.yesterday = เมื่อวาน

windows.ui.youcanturneachsourceonor = คุณเปิดหรือปิดแต่ละแหล่งได้ใน "แหล่งข้อมูล"

windows.ui.youchoosewhichsourcesareon = คุณเลือกได้ว่าจะเปิดแหล่งข้อมูลใด

windows.ui.youllseehowmanyscreenshotstherearebeforeanycomei = คุณจะเห็นจำนวนภาพหน้าจอก่อนนำเข้า

windows.ui.yourjournal = journal · ของคุณ

windows.ui.yourjournalcanttakethiskindoffile = journal ของคุณรับไฟล์ประเภทนี้ไม่ได้

windows.ui.yourjournalcouldntacceptthis = journal ของคุณรับรายการนี้ไม่ได้ ตรวจสอบ journal ของคุณ หรือนำรายการนี้ออกแล้วลองนำเข้าอีกครั้ง

windows.ui.yourjournaldoesntsupportthismove = journal ของคุณยังไม่รองรับการย้ายนี้ ข้อมูลที่รอส่งจะยังอยู่บนพีซีเครื่องนี้ อัปเดต journal ของคุณแล้วลองอีกครั้ง

windows.ui.yourjournalneedsanewlink = journal ของคุณต้องใช้ลิงก์ใหม่

windows.ui.yourjournalnotsetupyet = journal ของคุณยังไม่ได้ตั้งค่า

windows.ui.yourjournalopenedbutsetupprogresscould = เปิด journal ของคุณแล้ว แต่บันทึกความคืบหน้าการตั้งค่าไม่ได้ ลองอีกครั้ง

windows.ui.yourjournalshowsthissamemarkbeside = journal ของคุณแสดงเครื่องหมายเดียวกันนี้ข้างลิงก์จับคู่ เครื่องหมายทั้งสองควรตรงกันทุกส่วน

windows.ui.yourjournalsmarkunavailablerightnow = ตอนนี้ยังแสดงเครื่องหมายของ journal ของคุณไม่ได้

windows.ui.yourjournalstoppedacceptingthisdeviceimportswait = journal ของคุณหยุดรับอุปกรณ์นี้แล้ว สิ่งที่รอส่งจะอยู่ที่นี่จนกว่าคุณจะจับคู่อีกครั้ง

windows.ui.yourshortcut = แป้นพิมพ์ลัดของคุณ

windows.ui.yousaidthismarkdoesntmatch = คุณระบุว่าเครื่องหมายนี้ไม่ตรงกับที่ journal ของคุณแสดง พีซีเครื่องนี้จึงไม่ได้จับคู่ คุณอาจวางลิงก์ผิดหรืออาจมีสิ่งผิดปกติ วางลิงก์ใหม่จาก journal ของคุณ หรือส่งอีเมลไปที่ support@solstone.app แล้วเราจะช่วย

windows.folders.photos.chooseinjournal = เลือกสิ่งที่จะนำเข้า

windows.folders.photos.chooseolderinjournal = เลือกรูปภาพเก่าใน journal ของคุณ

windows.folders.photos.exportgeneric = โฟลเดอร์นี้ดูเหมือนไฟล์ส่งออกรูปภาพ เปิด journal ของคุณเพื่อดูรายละเอียด

windows.folders.photos.exporttakeout = โฟลเดอร์นี้ดูเหมือนไฟล์ส่งออกจาก Google Takeout เปิด journal ของคุณเพื่อดูรายละเอียด

windows.folders.photos.futureonlynote = มีผลกับรูปภาพใหม่ที่เพิ่มต่อจากนี้ รูปภาพเก่าจะคงเดิม ยกเว้นคุณจะสแกนเพื่อเลือกใน journal ของคุณ

windows.folders.photos.heading = รูปภาพในโฟลเดอร์นี้

windows.folders.photos.interpretation = ชนิดของโฟลเดอร์นี้

windows.folders.photos.interpretationnote = คอลเลกชันรูปภาพส่วนตัวให้ journal ของคุณเลือกจากรูปภาพที่มีวันที่ในโฟลเดอร์นี้ ส่วนโฟลเดอร์รวมหลายประเภทจะเว้นรูปภาพไว้ ยกเว้นรูปที่มีวันที่พร้อมคะแนนบวก คำบรรยาย หรือคำสำคัญ หรือที่คุณรวมไว้ใน journal

windows.folders.photos.keeporiginals = เก็บไฟล์รูปภาพต้นฉบับ

windows.folders.photos.keeporiginalsnote = โดยค่าเริ่มต้นจะนำเข้าสำเนาขนาดเล็กของรูปภาพที่เลือก หากเปิดใช้จะเก็บไฟล์ต้นฉบับ (ไม่เกิน 64 MB ในรูปแบบที่รองรับ) สำหรับรูปภาพที่เลือกใหม่ต่อจากนี้ รูปภาพที่อยู่ใน journal ของคุณแล้วจะคงเดิม

windows.folders.photos.mixed = โฟลเดอร์รวมหลายประเภท

windows.folders.photos.openjournal = เปิดใน journal ของคุณ

windows.folders.photos.personal = คอลเลกชันรูปภาพส่วนตัว

windows.folders.photos.scanolder = สแกนรูปภาพเก่า

windows.folders.photos.setupintro = แอป solstone สแกนรายละเอียดรูปภาพก่อนเพื่อให้ journal ของคุณนับจำนวนที่มีอยู่ รูปภาพใหม่ที่ตรงเงื่อนไขจะเข้ามาต่อจากนี้ ส่วนรูปภาพเก่าจะคงเดิมจนกว่าคุณจะเลือกช่วงเวลาย้อนหลังใน journal

windows.folders.photos.spanactivityonly = ช่วงเวลานี้ครอบคลุมรายการอื่นทั้งหมดในโฟลเดอร์นี้ รูปภาพเก่าจะคงเดิม

windows.folders.photos.status =
    { $count ->
       *[other] รูปภาพที่เลือก { $inJournal } จาก { $selected } รูปอยู่ใน journal ของคุณ
    }

windows.folders.photos.statuschoose = สแกนเสร็จแล้ว เปิด journal ของคุณเพื่อดูจำนวนและเลือกสิ่งที่จะนำเข้า

windows.folders.photos.statusinjournal =
    { $count ->
       *[other] รูปภาพ { $display } รูปอยู่ใน journal ของคุณ
    }

windows.folders.photos.statusnewonlyolder = กำลังรอรูปภาพใหม่ เปิด journal ของคุณเพื่อดูจำนวนและเลือกรูปภาพเก่า

windows.folders.photos.statusnone = ยังไม่มีรูปภาพที่เลือก

windows.folders.photos.statusolderscanned = สแกนรูปภาพเก่าแล้ว เปิด journal ของคุณเพื่อดูจำนวนและเลือกช่วงเวลาย้อนหลัง

windows.folders.photos.statusoriginals =
    { $count ->
       *[other] ไฟล์ต้นฉบับที่เลือก { $display } ไฟล์
    }

windows.folders.photos.statuspaused = พักการเลือกรูปภาพอยู่ ไม่มีรูปภาพเข้ามา

windows.folders.photos.statusscanning = กำลังสแกนรายละเอียดรูปภาพ… ไม่มีรูปภาพเข้ามาระหว่างสแกน

windows.folders.photos.statusscanpaused = พักการสแกนรูปภาพอยู่ ทำต่อเพื่อสแกนรายละเอียดให้เสร็จ

windows.folders.photos.statusundated =
    { $count ->
       *[other] รูปภาพ { $display } รูปไม่มีวันที่ถ่าย ตรวจทานใน journal ของคุณ
    }

windows.folders.photos.statuswaitingnew = กำลังรอรูปภาพใหม่

windows.folders.photos.unavailablecount =
    { $count ->
       *[other] รูปภาพ { $display } รูปใช้งานไม่ได้
    }

windows.folders.photos.useselection = เลือกรูปภาพด้วย journal ของคุณ

windows.folders.photos.useselectionoff = รูปภาพที่มีอยู่แล้วจะคงเดิม การเปิดใช้จะมีผลกับรูปภาพใหม่ที่เพิ่มต่อจากนี้เท่านั้น

windows.folders.photos.useselectionon = แอป solstone อ่านรายละเอียดรูปภาพเพื่อให้ journal ของคุณเลือกได้ว่าจะนำเข้ารูปไหนก่อนที่แอปจะอ่านไฟล์ฉบับเต็ม

windows.folders.photos.waitingdevice =
    { $count ->
       *[other] รูปภาพ { $display } รูปรออยู่บนพีซีเครื่องนี้
    }

windows.import.discovery.a11ydismiss = ปิด { $name }

windows.import.discovery.a11yimport = นำเข้า { $name }

windows.import.discovery.a11yrecover = แสดง { $name } อีกครั้ง

windows.import.discovery.a11yreveal = แสดง { $name } ใน File Explorer

windows.import.discovery.actioncancel = ยกเลิก

windows.import.discovery.actioncheckagain = ตรวจสอบอีกครั้ง

windows.import.discovery.actioncheckanother = ตรวจสอบโฟลเดอร์อื่น…

windows.import.discovery.actioncheckdefault = ตรวจสอบ { $folder }

windows.import.discovery.actionchecknow = ตรวจสอบตอนนี้

windows.import.discovery.actionchooseanother = เลือกโฟลเดอร์อื่น…

windows.import.discovery.actionchoosefolder = เลือกโฟลเดอร์…

windows.import.discovery.actionchooselocal = เลือกโฟลเดอร์ในเครื่อง…

windows.import.discovery.actionclose = ปิดผลลัพธ์

windows.import.discovery.actiondismiss = ปิด

windows.import.discovery.actionimport = นำเข้า…

windows.import.discovery.actionreveal = แสดงใน File Explorer

windows.import.discovery.actionshowagain = แสดงอีกครั้ง

windows.import.discovery.actionswitchrepeat = เปลี่ยนการตรวจสอบซ้ำไปที่ { $folder }

windows.import.discovery.actiontryagain = ลองอีกครั้ง

windows.import.discovery.actionturnoff = ปิด

windows.import.discovery.alldismissed = ปิดคำแนะนำทั้งหมดจากการตรวจสอบนี้แล้ว

windows.import.discovery.cancelled = ยกเลิกการตรวจสอบแล้ว

windows.import.discovery.checkedheader = ตรวจสอบ { $folder } แล้ว · { $when }

windows.import.discovery.checkingdetail = กำลังอ่านชื่อไฟล์และรายชื่อไฟล์ใน ZIP ในเครื่อง

windows.import.discovery.checkingfolder = กำลังตรวจสอบ { $folder }…

windows.import.discovery.confirmbtnentire = นำเข้าทั้งไฟล์

windows.import.discovery.confirmbtnfile = นำเข้าไฟล์

windows.import.discovery.confirmbtnleave = ปล่อยไว้ที่นี่

windows.import.discovery.confirmdestination = ปลายทาง

windows.import.discovery.confirmhealthsized = ไฟล์ขนาด { $size } ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะเก็บไว้หนึ่งชั่วโมงเพื่อให้คุณดูตัวอย่างและยืนยันก่อนเพิ่มสิ่งใด และจะลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อกระบวนการสิ้นสุด

windows.import.discovery.confirmhealthunsized = ไฟล์ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะเก็บไว้หนึ่งชั่วโมงเพื่อให้คุณดูตัวอย่างและยืนยันก่อนเพิ่มสิ่งใด และจะลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อกระบวนการสิ้นสุด

windows.import.discovery.confirmmixedbloggersized = ไฟล์ขนาด { $size } ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Blogger ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

windows.import.discovery.confirmmixedbloggerunsized = ไฟล์ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Blogger ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

windows.import.discovery.confirmmixedgeminisized = ไฟล์ขนาด { $size } ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะกิจกรรม Gemini ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ เว้นแต่จะเปิดเก็บไฟล์ต้นฉบับสำหรับ Gemini ใน journal ของคุณ

windows.import.discovery.confirmmixedgeminiunsized = ไฟล์ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะกิจกรรม Gemini ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ เว้นแต่จะเปิดเก็บไฟล์ต้นฉบับสำหรับ Gemini ใน journal ของคุณ

windows.import.discovery.confirmmixedkeepbloggersized = ไฟล์ขนาด { $size } ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Google Keep และ Blogger ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

windows.import.discovery.confirmmixedkeepbloggerunsized = ไฟล์ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Google Keep และ Blogger ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

windows.import.discovery.confirmmixedkeepsized = ไฟล์ขนาด { $size } ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Google Keep ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

windows.import.discovery.confirmmixedkeepunsized = ไฟล์ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Google Keep ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

windows.import.discovery.confirmregularautoremovesized = ไฟล์ขนาด { $size } นี้จะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

windows.import.discovery.confirmregularautoremoveunsized = ไฟล์นี้จะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

windows.import.discovery.confirmregularkeepablesized = ไฟล์ขนาด { $size } นี้จะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ เว้นแต่จะเปิดเก็บไฟล์ต้นฉบับสำหรับรูปแบบนี้ใน journal ของคุณ

windows.import.discovery.confirmregularkeepableunsized = ไฟล์นี้จะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ เว้นแต่จะเปิดเก็บไฟล์ต้นฉบับสำหรับรูปแบบนี้ใน journal ของคุณ

windows.import.discovery.defermark = ยืนยันเครื่องหมายของ journal ของคุณก่อนตรวจสอบหาไฟล์ส่งออก คุณยังเลือกไฟล์ด้วยตนเองได้

windows.import.discovery.deferoffline = ไม่สามารถติดต่อ journal ของคุณได้ในขณะนี้ แอปนี้จึงยืนยันไม่ได้ว่ารองรับรูปแบบไฟล์ส่งออกใดบ้าง เลือกไฟล์ด้วยตนเอง หรือลองอีกครั้งเมื่อเชื่อมต่อแล้ว

windows.import.discovery.deferunpaired = เชื่อมต่อ journal เพื่อค้นหาไฟล์ส่งออกที่นี่ journal ของคุณจะบอกแอปนี้ว่ารองรับรูปแบบใดบ้าง คุณยังเลือกไฟล์ด้วยตนเองได้

windows.import.discovery.deferunsupported = อัปเดต journal ของคุณเพื่อค้นหาไฟล์ส่งออกที่รองรับที่นี่ คุณยังเลือกไฟล์ด้วยตนเองได้

windows.import.discovery.detailsb1 = ดูเฉพาะไฟล์ที่อยู่ภายในโฟลเดอร์ที่คุณเลือกโดยตรงและรายชื่อไฟล์ภายในไฟล์ ZIP ในเครื่องที่อยู่ที่นั่น

windows.import.discovery.detailsb2 = ไม่อ่านเนื้อหาของรายการ ไม่แตกไฟล์บีบอัด และไม่ส่งชื่อไฟล์ เส้นทาง หรือรายการที่พบออกจากคอมพิวเตอร์เครื่องนี้

windows.import.discovery.detailsb3 = ข้ามไฟล์ที่อยู่บนคลาวด์เท่านั้น ไฟล์ที่กำลังดาวน์โหลด ไฟล์ที่ซ่อนไว้ ลิงก์ และไฟล์บีบอัดที่เข้ารหัสหรืออ่านไม่ได้

windows.import.discovery.detailsb4 = แยกต่างหากจากโฟลเดอร์ที่กำลังซิงก์อยู่ การปิดการตรวจสอบจะไม่กระทบโฟลเดอร์เหล่านั้น

windows.import.discovery.detailstoggle = สิ่งที่การตรวจสอบดู

windows.import.discovery.dismissedtoggle = ปิดไว้ ({ $count })

windows.import.discovery.emptyclean = ไม่พบไฟล์ส่งออกที่รองรับใน { $folder }

windows.import.discovery.emptypartial = ไม่พบไฟล์ส่งออกที่รองรับใน { $folder } แม้ว่าบางรายการจะไม่สามารถตรวจสอบได้

windows.import.discovery.heading = ค้นหาไฟล์ส่งออก

windows.import.discovery.issueaccess = แอป solstone เปิดรายการนี้ไม่ได้ ตรวจสอบสิทธิ์โฟลเดอร์หรือเลือกโฟลเดอร์อื่น

windows.import.discovery.issuechanged = รายการนี้เปลี่ยนไปตั้งแต่การตรวจสอบครั้งล่าสุด ตรวจดูรายละเอียดที่อัปเดตแล้วเลือกอีกครั้ง

windows.import.discovery.issuefailed = เตรียมรายการนี้เพื่อนำเข้าไม่ได้ ตรวจสอบอีกครั้งแล้วลองอีกรอบ

windows.import.discovery.issuegone = รายการนั้นไม่ได้อยู่ใน { $folder } แล้ว ตรวจสอบอีกครั้งเพื่อรีเฟรชรายการ

windows.import.discovery.issueunavailable = ไม่สามารถยืนยัน journal ของคุณสำหรับการนำเข้านี้ได้ ตรวจสอบการเชื่อมต่อ journal แล้วลองอีกครั้ง

windows.import.discovery.kindblogger = ไฟล์ส่งออก Blogger ที่เป็นไปได้

windows.import.discovery.kindchat = ไฟล์ส่งออกแชทที่เป็นไปได้

windows.import.discovery.kindenex = ไฟล์ส่งออก Evernote ที่เป็นไปได้

windows.import.discovery.kindgemini = ไฟล์ส่งออกกิจกรรม Gemini ที่เป็นไปได้

windows.import.discovery.kindhealth = ไฟล์ส่งออก Apple Health ที่เป็นไปได้

windows.import.discovery.kindjournal = ไฟล์ส่งออก Apple Journal ที่เป็นไปได้

windows.import.discovery.kindkeep = ไฟล์ส่งออก Google Keep ที่เป็นไปได้

windows.import.discovery.kindkeepblogger = ไฟล์ส่งออก Google Keep และ Blogger ที่เป็นไปได้

windows.import.discovery.metasized = { $folder } · { $size } · { $date }

windows.import.discovery.metaunsized = { $folder } · { $date }

windows.import.discovery.mixedcaveatgemini = ZIP แบบผสม · การเลือกนี้จะนำไฟล์ทั้งหมดไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า และ journal ของคุณจะลบสำเนาที่อัปโหลดเมื่อเสร็จสิ้น เว้นแต่จะเปิดเก็บไฟล์ต้นฉบับไว้สำหรับ Gemini

windows.import.discovery.mixedcaveattakeout = ZIP แบบผสม · การเลือกนี้จะนำไฟล์ทั้งหมดไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า และ journal ของคุณจะลบสำเนาที่อัปโหลดเมื่อเสร็จสิ้น
windows.import.discovery.actionimportkeep = นำเข้า Google Keep…
windows.import.discovery.actionimportblogger = นำเข้า Blogger…
windows.import.discovery.actionimportkeepblogger = นำเข้า Google Keep และ Blogger…
windows.import.discovery.a11yimportkeep = นำเข้า Google Keep จาก { $name }
windows.import.discovery.a11yimportblogger = นำเข้า Blogger จาก { $name }
windows.import.discovery.a11yimportkeepblogger = นำเข้า Google Keep และ Blogger จาก { $name }
windows.import.discovery.reasonphotoskeep = รายชื่อใน ZIP ตรงกับ Google Photos และ Google Keep
windows.import.discovery.reasonphotosblogger = รายชื่อใน ZIP ตรงกับ Google Photos และ Blogger
windows.import.discovery.reasonphotoskeepblogger = รายชื่อใน ZIP ตรงกับ Google Photos, Google Keep และ Blogger
windows.import.discovery.mixedcaveatphotosdualkeep = การสแกนรูปภาพทำงานในตำแหน่งเดิมโดยไม่คัดลอกทั้งไฟล์ และนำเข้าเฉพาะรูปภาพที่น่าจดจำ หากต้องการนำเข้า Google Keep จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า และจะนำเข้าเฉพาะ Google Keep
windows.import.discovery.mixedcaveatphotosdualblogger = การสแกนรูปภาพทำงานในตำแหน่งเดิมโดยไม่คัดลอกทั้งไฟล์ และนำเข้าเฉพาะรูปภาพที่น่าจดจำ หากต้องการนำเข้า Blogger จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า และจะนำเข้าเฉพาะ Blogger
windows.import.discovery.mixedcaveatphotosdualkeepblogger = การสแกนรูปภาพทำงานในตำแหน่งเดิมโดยไม่คัดลอกทั้งไฟล์ และนำเข้าเฉพาะรูปภาพที่น่าจดจำ หากต้องการนำเข้า Google Keep และ Blogger จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า และจะนำเข้าเฉพาะ Google Keep และ Blogger
windows.import.discovery.mixedcaveatphotosnoteskeep = ZIP แบบผสม · หากคุณเลือกตัวเลือกนี้ จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep โดยไม่นำเข้า Google Photos เลย และ journal ของคุณจะนำสำเนาที่อัปโหลดออกเมื่อเสร็จสิ้น
windows.import.discovery.mixedcaveatphotosnotesblogger = ZIP แบบผสม · หากคุณเลือกตัวเลือกนี้ จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Blogger โดยไม่นำเข้า Google Photos เลย และ journal ของคุณจะนำสำเนาที่อัปโหลดออกเมื่อเสร็จสิ้น
windows.import.discovery.mixedcaveatphotosnoteskeepblogger = ZIP แบบผสม · หากคุณเลือกตัวเลือกนี้ จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep และ Blogger โดยไม่นำเข้า Google Photos เลย และ journal ของคุณจะนำสำเนาที่อัปโหลดออกเมื่อเสร็จสิ้น
windows.import.discovery.confirmwithphotoskeepsized = จะส่งไฟล์ขนาด { $size } ทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
windows.import.discovery.confirmwithphotoskeepunsized = จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
windows.import.discovery.confirmwithphotosbloggersized = จะส่งไฟล์ขนาด { $size } ทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Blogger โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
windows.import.discovery.confirmwithphotosbloggerunsized = จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Blogger โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
windows.import.discovery.confirmwithphotoskeepbloggersized = จะส่งไฟล์ขนาด { $size } ทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep และ Blogger โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
windows.import.discovery.confirmwithphotoskeepbloggerunsized = จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep และ Blogger โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
windows.import.discovery.confirmbtnsendentire = ส่งทั้งไฟล์

windows.import.discovery.onetimeaccess = แอป solstone เปิด { $folder } ไม่ได้ ตรวจสอบสิทธิ์โฟลเดอร์ หรือเลือกโฟลเดอร์อื่น

windows.import.discovery.onetimecloudbody = ลองใช้โฟลเดอร์อื่นในคอมพิวเตอร์เครื่องนี้ หรือเลือกไฟล์ที่ส่งออกด้วยตัวเอง

windows.import.discovery.onetimecloudheadline = แอป solstone ตรวจสอบ { $folder } ไม่ได้

windows.import.discovery.otherheader = การตรวจสอบครั้งเดียว · { $folder }

windows.import.discovery.othersubnote = การตรวจสอบซ้ำจะยังคงอยู่ที่ { $repeatfolder }

windows.import.discovery.overlaponetime = { $folder } กำลังซิงก์อยู่ในโฟลเดอร์ด้วย การตรวจสอบไฟล์ส่งออกที่นี่แยกต่างหากและไม่กระทบการซิงก์ในโฟลเดอร์

windows.import.discovery.overlaprepeat = { $folder } กำลังซิงก์อยู่ในโฟลเดอร์ด้วย การตรวจสอบไฟล์ส่งออกที่นี่แยกต่างหาก การปิดส่วนนี้จะปล่อยให้ซิงก์ในโฟลเดอร์ต่อไป

windows.import.discovery.oversizechip = ใหญ่เกินไป

windows.import.discovery.oversizedetailsized = { $size } · ไฟล์นี้เกินขีดจำกัดการนำเข้า { $limit } หากบริการมีไฟล์ส่งออกขนาดเล็กกว่า ให้ขอไฟล์ที่เล็กกว่าแทน

windows.import.discovery.oversizedetailunsized = ไฟล์นี้เกินขีดจำกัดการนำเข้า { $limit } หากบริการมีไฟล์ส่งออกขนาดเล็กกว่า ให้ขอไฟล์ที่เล็กกว่าแทน

windows.import.discovery.pausedaccessbody = ซ่อนคำแนะนำก่อนหน้าแล้ว กู้คืนสิทธิ์การเข้าถึงหรือเลือกโฟลเดอร์อื่นเพื่อตรวจสอบต่อ

windows.import.discovery.pausedaccessheadline = หยุดการตรวจสอบชั่วคราว · แอป solstone เข้าถึง { $folder } ไม่ได้

windows.import.discovery.pausedcloudbody = ลองใช้โฟลเดอร์อื่นในคอมพิวเตอร์เครื่องนี้ หรือเลือกไฟล์ที่ส่งออกจาก { $folder } ด้วยตัวเอง

windows.import.discovery.pausedcloudheadline = หยุดการตรวจสอบชั่วคราว · แอป solstone ตรวจสอบ { $folder } ไม่ได้

windows.import.discovery.reasonblogger = รายชื่อใน ZIP ตรงกับไฟล์ส่งออก Blogger

windows.import.discovery.reasonchat = รายชื่อใน ZIP มี conversations.json journal ของคุณจะระบุว่าเป็น ChatGPT หรือ Claude

windows.import.discovery.reasonenex = ไฟล์ .enex

windows.import.discovery.reasongemini = รายชื่อใน ZIP ตรงกับไฟล์ส่งออกกิจกรรม Gemini

windows.import.discovery.reasonhealth = รายชื่อใน ZIP ตรงกับไฟล์ส่งออก Apple Health

windows.import.discovery.reasonjournalfolder = โฟลเดอร์ตรงกับโครงสร้างไฟล์ส่งออก Apple Journal

windows.import.discovery.reasonjournalzip = รายชื่อใน ZIP ตรงกับไฟล์ส่งออก Apple Journal

windows.import.discovery.reasonkeep = รายชื่อใน ZIP ตรงกับไฟล์ส่งออก Google Keep

windows.import.discovery.reasonkeepblogger = รายชื่อใน ZIP ตรงกับ Google Keep และ Blogger

windows.import.discovery.reasonmixedblogger = รายชื่อใน ZIP ตรงกับ Blogger ร่วมกับไฟล์อื่น

windows.import.discovery.reasonmixedgemini = รายชื่อใน ZIP ตรงกับกิจกรรม Gemini ร่วมกับไฟล์อื่น

windows.import.discovery.reasonmixedkeep = รายชื่อใน ZIP ตรงกับ Google Keep ร่วมกับไฟล์อื่น

windows.import.discovery.reasonmixedkeepblogger = รายชื่อใน ZIP ตรงกับ Google Keep และ Blogger ร่วมกับไฟล์อื่น

windows.import.discovery.repeatactiveidle = กำลังตรวจสอบ { $folder } โดยอัตโนมัติ

windows.import.discovery.repeatmeta = ตรวจสอบล่าสุด { $when }

windows.import.discovery.repeatmetapartial = ตรวจสอบล่าสุด { $when } · ข้ามบางรายการ

windows.import.discovery.repeatoptinempty = หากคุณขอไฟล์ส่งออกที่ยังมาไม่ถึง แอป solstone สามารถตรวจสอบ { $folder } อีกครั้งได้เมื่อแอปเริ่มทำงาน เมื่อคอมพิวเตอร์เครื่องนี้ตื่นขึ้น เมื่อคุณเปิดนำเข้า และประมาณทุก 15 นาทีขณะแอปทำงานอยู่ การตรวจสอบซ้ำจะดูรายชื่อไฟล์ในไฟล์ ZIP ในเครื่องที่นี่ด้วย และแสดงจำนวนบนนำเข้าเมื่อมีไฟล์ส่งออกใหม่เข้ามา

windows.import.discovery.repeatoptinenable = ตรวจสอบ { $folder } ต่อเนื่อง

windows.import.discovery.repeatoptinheading = ตรวจสอบ { $folder } ต่อเนื่องไหม?

windows.import.discovery.repeatoptinmatches = แอป solstone สามารถตรวจสอบ { $folder } อีกครั้งได้เมื่อแอปเริ่มทำงาน เมื่อคอมพิวเตอร์เครื่องนี้ตื่นขึ้น เมื่อคุณเปิดนำเข้า และประมาณทุก 15 นาทีขณะแอปทำงานอยู่ การตรวจสอบซ้ำจะดูรายชื่อไฟล์ในไฟล์ ZIP ในเครื่องที่นี่ด้วย ผลลัพธ์จากการตรวจสอบนี้จะยังอยู่เหมือนเดิม เฉพาะไฟล์ส่งออกใหม่ที่มาถึงภายหลังเท่านั้นที่จะแสดงจำนวนบนนำเข้า

windows.import.discovery.repeatoptinnotnow = ยังไม่ใช่ตอนนี้

windows.import.discovery.scopedefault = ตรวจสอบ { $folder } เพื่อหาไฟล์ส่งออกที่ journal ของคุณนำเข้าได้ การตรวจสอบจะอ่านชื่อไฟล์และรายชื่อไฟล์ภายในไฟล์ ZIP ในเครื่องที่อยู่ที่นั่น รวมถึงไฟล์ ZIP ที่ไม่เกี่ยวข้องด้วย เนื้อหาของรายการจะยังคงปิดอยู่ และไม่มีอะไรส่งไปยัง journal ของคุณจนกว่าคุณจะเลือกรายการ

windows.import.discovery.scopemanual = เลือกโฟลเดอร์ในเครื่องเพื่อตรวจสอบหาไฟล์ส่งออกที่ journal ของคุณนำเข้าได้ การตรวจสอบจะอ่านชื่อไฟล์และรายชื่อไฟล์ภายในไฟล์ ZIP ในเครื่องที่อยู่ที่นั่น รวมถึงไฟล์ ZIP ที่ไม่เกี่ยวข้องด้วย เนื้อหาของรายการจะยังคงปิดอยู่ และไม่มีอะไรส่งไปยัง journal ของคุณจนกว่าคุณจะเลือกรายการ

windows.import.discovery.skippedbody = แอป solstone ข้ามไฟล์บนคลาวด์เพื่อไม่ให้ดาวน์โหลดเอง รวมถึงไฟล์ที่กำลังดาวน์โหลด ลิงก์ รายการที่ซ่อนไว้ ไฟล์ ZIP ที่เข้ารหัสหรืออ่านไม่ได้ ไฟล์บีบอัดที่เกินขีดจำกัดรายการ และรายการที่เหลือหากโฟลเดอร์ขนาดใหญ่มากถึงขีดจำกัดการตรวจสอบ

windows.import.discovery.skippedcounted = { $count ->
   *[other] ข้าม { $count } รายการใน { $folder } ที่ไม่สามารถตรวจสอบได้
}

windows.import.discovery.skippedlimit = บางรายการใน { $folder } ไม่สามารถตรวจสอบได้

windows.import.discovery.skippedtoggle = เหตุผลที่บางรายการถูกข้าม

windows.import.discovery.splitgap = { $count ->
   *[other] ไม่พบส่วนที่ { $missing } ที่นี่ และไม่ทราบจำนวนส่วนทั้งหมด แอป solstone ไม่รวมส่วนต่างๆ โดยอัตโนมัติ
}

windows.import.discovery.splitguidance = หากต้องการนำเข้าอย่างเรียบร้อย ให้ขอไฟล์ส่งออก Google Takeout ขนาดเล็กกว่าที่มีเฉพาะผลิตภัณฑ์ที่คุณต้องการ

windows.import.discovery.splitheading = { $count ->
   *[other] ไฟล์ส่งออกแบบแบ่งส่วนที่เป็นไปได้ · พบ { $count } ส่วน
}

windows.import.discovery.splitunknown = { $count ->
   *[other] มีเพียงส่วนที่ { $parts } ที่นี่ และไม่ทราบจำนวนส่วนทั้งหมด แอป solstone ไม่รวมส่วนต่างๆ โดยอัตโนมัติ
}

windows.import.discovery.stopped = หยุดตรวจสอบ { $folder } แล้ว และล้างคำแนะนำและรายการที่ปิดไว้ที่บันทึกไว้แล้ว การนำเข้าที่คุณเลือกไปแล้วจะไม่ได้รับผลกระทบ

windows.import.discovery.switchbody = การตรวจสอบ { $oldfolder } จะหยุดลง และรายการที่ปิดไว้ที่บันทึกไว้จะถูกล้าง การนำเข้าที่คุณเลือกไปแล้วจะไม่ได้รับผลกระทบ

windows.import.discovery.switchconfirm = เปลี่ยนโฟลเดอร์

windows.import.discovery.switchheading = เปลี่ยนการตรวจสอบซ้ำไปที่ { $newfolder } ไหม?

windows.import.discovery.switchkeep = ใช้ { $oldfolder } ต่อ

windows.import.discovery.xdghome = ไม่ได้ตั้งค่าโฟลเดอร์ Downloads แยกต่างหากบนคอมพิวเตอร์เครื่องนี้ แอป solstone จะไม่ตรวจสอบโฟลเดอร์หลักทั้งหมดของคุณ เลือกโฟลเดอร์ที่ต้องการแทน

windows.import.tilediscovery = { $count ->
   *[other] ไฟล์ส่งออกที่เป็นไปได้ { $count } รายการ
}

windows.import.tilediscoverya11y = { $count ->
   *[other] นำเข้า ไฟล์ส่งออกที่เป็นไปได้ { $count } รายการ
}

windows.ui.takeoutphotos.action.addmissingparts = เพิ่มส่วนที่ขาด…
windows.ui.takeoutphotos.action.addmoreparts = เพิ่มส่วนอื่น…
windows.ui.takeoutphotos.action.cancel = ยกเลิก
windows.ui.takeoutphotos.action.cancelimport = ยกเลิกการนำเข้า
windows.ui.takeoutphotos.action.cancelscan = ยกเลิกการสแกน
windows.ui.takeoutphotos.action.chooseanotherfolder = เลือกโฟลเดอร์อื่น…
windows.ui.takeoutphotos.action.choosearchives = เลือกส่วนของไฟล์เก็บถาวร…
windows.ui.takeoutphotos.action.chooseexporttoresume = เลือกไฟล์ส่งออกเพื่อทำต่อ…
windows.ui.takeoutphotos.action.choosefolder = เลือกโฟลเดอร์ที่แตกไฟล์แล้ว…
windows.ui.takeoutphotos.action.close = ปิด
windows.ui.takeoutphotos.action.dismiss = ปิด
windows.ui.takeoutphotos.action.done = เสร็จสิ้น
windows.ui.takeoutphotos.action.locateexport = ระบุตำแหน่งไฟล์ส่งออก…
windows.ui.takeoutphotos.action.openreview = ตรวจทานใน journal ของคุณ
windows.ui.takeoutphotos.action.remove = นำออก
windows.ui.takeoutphotos.action.removea11y = นำ { $name } ออกจากรายการที่เลือก
windows.ui.takeoutphotos.action.rescantoresume = สแกนอีกครั้งเพื่อทำต่อ
windows.ui.takeoutphotos.action.scanagain = สแกนอีกครั้ง
windows.ui.takeoutphotos.action.scanexport = สแกนไฟล์ส่งออก
windows.ui.takeoutphotos.action.startfreshscan = เริ่มสแกนใหม่
windows.ui.takeoutphotos.action.stophere = หยุดตรงนี้
windows.ui.takeoutphotos.action.tryagain = ลองอีกครั้ง
windows.ui.takeoutphotos.action.viewinjournal = ดูใน journal ของคุณ
windows.ui.takeoutphotos.availability.featuredisabled = การสแกนรูปภาพจาก Google Takeout ยังไม่พร้อมใช้งานในบิลด์นี้ ไฟล์ส่งออกของคุณยังอยู่ที่เดิมโดยไม่มีการคัดลอก
windows.ui.takeoutphotos.availability.markunconfirmed = ยืนยันเครื่องหมายของ journal ของคุณก่อนสแกนไฟล์ส่งออกจาก Google Takeout จะไม่มีข้อมูลใดส่งเข้า journal ของคุณจนกว่าคุณจะยืนยัน
windows.ui.takeoutphotos.availability.offline = ตอนนี้เชื่อมต่อกับ journal ของคุณไม่ได้ แอป solstone ต้องให้ journal เลือกว่าจะนำเข้ารูปภาพที่น่าจดจำรูปใด ลองอีกครั้งเมื่อเชื่อมต่อแล้ว
windows.ui.takeoutphotos.availability.serviceunavailable = ตอนนี้ใช้การสแกนรูปภาพจาก Google Takeout ไม่ได้ ไฟล์ส่งออกของคุณยังอยู่ที่เดิมโดยไม่มีการคัดลอก
windows.ui.takeoutphotos.availability.unpaired = เชื่อมต่อกับ journal เพื่อนำเข้ารูปภาพจาก Google Takeout โดย journal ของคุณจะเลือกว่าจะนำเข้ารูปภาพที่น่าจดจำรูปใด
windows.ui.takeoutphotos.cancelconfirm.heading = หยุดนำเข้ารูปภาพไหม?
windows.ui.takeoutphotos.cancelconfirm.keepgoing = นำเข้าต่อ
windows.ui.takeoutphotos.cancelconfirm.matched = { $count ->
   *[other] รูปภาพ { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว และยังคงเชื่อมโยงไว้
}
windows.ui.takeoutphotos.cancelconfirm.received = { $count ->
   *[other] รูปภาพ { $display } รูปมาถึง journal ของคุณแล้วและยังคงอยู่ที่นั่น คุณตรวจทานการนำเข้านี้หรือลบรูปภาพแต่ละรูปใน journal ได้
}
windows.ui.takeoutphotos.cancelconfirm.remaining = { $count ->
   *[other] จะไม่นำเข้ารูปภาพที่เหลืออีก { $display } รูป
}
windows.ui.takeoutphotos.cancelconfirm.stop = หยุดนำเข้ารูปภาพ
windows.ui.takeoutphotos.cancelconfirm.untouched = ไฟล์ส่งออกของคุณไม่มีการเปลี่ยนแปลง
windows.ui.takeoutphotos.cancelled.bodynone = ไม่ได้เพิ่มอะไรลงใน journal ของคุณ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.cancelled.heading = ยกเลิกการนำเข้าแล้ว
windows.ui.takeoutphotos.cancelled.nomore = จะไม่มีรูปภาพเข้ามาเพิ่มอีก ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.cancelled.received = { $count ->
   *[other] รูปภาพ { $display } รูปที่มาถึงแล้วจะยังคงอยู่ใน journal ของคุณ
}
windows.ui.takeoutphotos.cancelled.stoppedheading = หยุดการนำเข้าแล้ว
windows.ui.takeoutphotos.completed.availability = { $count ->
   *[other] รูปภาพที่ journal ของคุณเก็บไว้จะปรากฏตามวันที่ถ่ายเมื่อ journal สร้างคำอธิบายให้รูปนั้นแล้ว
}
windows.ui.takeoutphotos.completed.localdups = { $count ->
   *[other] ยุบรวมรายการที่เป็นสำเนาซ้ำในไฟล์ส่งออกนี้แล้ว { $display } รายการ โดยประมวลผลบนเครื่อง
}
windows.ui.takeoutphotos.completed.maincopyplain = ไฟล์ส่งออกของคุณยังอยู่ที่เดิมเป็นสำเนาหลัก
windows.ui.takeoutphotos.completed.maincopyreceived = ไฟล์ส่งออกของคุณยังอยู่ที่เดิมเป็นสำเนาหลัก คุณตรวจทานการนำเข้านี้หรือลบรูปภาพแต่ละรูปใน journal ของคุณได้
windows.ui.takeoutphotos.completed.matched.allbody = { $count ->
   *[other] รูปภาพที่เลือกทั้งหมด { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว จึงเชื่อมโยงไว้โดยไม่เพิ่มสำเนาซ้ำ
}
windows.ui.takeoutphotos.completed.matched.heading = รูปภาพจาก Google Takeout ตรงกับที่มีอยู่แล้ว
windows.ui.takeoutphotos.completed.matched.partialbody = { $count ->
   *[other] รูปภาพที่เลือก { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว จึงเชื่อมโยงไว้โดยไม่เพิ่มสำเนาซ้ำ
}
windows.ui.takeoutphotos.completed.otherleftout = { $count ->
   *[other] รูปภาพที่เลือกอีก { $display } รูปเคยเว้นไว้ใน journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
windows.ui.takeoutphotos.completed.othermatched = { $count ->
   *[other] รูปภาพที่เลือกอีก { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว จึงเชื่อมโยงไว้โดยไม่เพิ่มสำเนาซ้ำ
}
windows.ui.takeoutphotos.completed.othersuppressed = { $count ->
   *[other] รูปภาพที่เลือกอีก { $display } รูปเคยนำออกจาก journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
windows.ui.takeoutphotos.completed.received.heading = ได้รับรูปภาพจาก Google Takeout แล้ว
windows.ui.takeoutphotos.completed.received.plain = { $count ->
   *[other] รูปภาพ { $display } รูปมาถึง journal ของคุณแล้ว
}
windows.ui.takeoutphotos.completed.received.single = { $count ->
   *[other] รูปภาพ { $display } รูปมาถึง journal ของคุณแล้ว ({ $date })
}
windows.ui.takeoutphotos.completed.received.span = รูปภาพ { $display } รูปมาถึง journal ของคุณแล้ว ({ $earliest } ถึง { $latest })
windows.ui.takeoutphotos.completed.stayedout.allleftout = { $count ->
   *[other] รูปภาพที่เลือกทั้งหมด { $display } รูปเคยเว้นไว้ใน journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
windows.ui.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
   *[other] รูปภาพที่เลือกทั้งหมด { $display } รูปเคยนำออกจาก journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
windows.ui.takeoutphotos.completed.stayedout.heading = ไม่มีรูปภาพใหม่ที่เพิ่มเข้ามา
windows.ui.takeoutphotos.destination = ปลายทาง
windows.ui.takeoutphotos.details.leftoutreceipt = { $count ->
   *[other] เคยเว้นไว้ใน journal ของคุณก่อนหน้านี้ { $display } รูป (ยังคงเว้นไว้)
}
windows.ui.takeoutphotos.details.linked = { $count ->
   *[other] ตรงกับที่มีอยู่ใน journal ของคุณแล้ว { $display } รูป (เชื่อมโยงแล้ว)
}
windows.ui.takeoutphotos.details.localdups = { $count ->
   *[other] ยุบรวมรายการสำเนาซ้ำในไฟล์ส่งออกแล้ว { $display } รายการ
}
windows.ui.takeoutphotos.details.otherleftout = { $count ->
   *[other] เว้นรายการอื่นไว้ { $display } รายการ
}
windows.ui.takeoutphotos.details.summary = รายละเอียดการนำเข้า
windows.ui.takeoutphotos.details.suppressed = { $count ->
   *[other] เคยนำออกจาก journal ของคุณก่อนหน้านี้ { $display } รูป (ยังคงเว้นไว้)
}
windows.ui.takeoutphotos.details.unreadable = { $count ->
   *[other] ข้ามรายการที่อ่านไม่ได้ { $display } รายการ
}
windows.ui.takeoutphotos.details.unsupported = { $count ->
   *[other] ข้ามรูปภาพในรูปแบบที่ไม่รองรับ { $display } รูป
}
windows.ui.takeoutphotos.empty.noeligible.body = แอป solstone ไม่พบรูปภาพ JPEG หรือ PNG ที่เข้าเงื่อนไขให้ตรวจสอบในไฟล์ส่งออกนี้ ไฟล์ส่งออกของคุณไม่มีการเปลี่ยนแปลง
windows.ui.takeoutphotos.empty.noeligible.heading = ไม่มีรูปภาพที่เข้าเงื่อนไขให้ตรวจสอบ
windows.ui.takeoutphotos.empty.nomemorable.body = { $count ->
   *[other] ไม่พบรูปภาพที่น่าจดจำจากรูปภาพที่ตรวจสอบทั้งหมด { $display } รูป ไฟล์ส่งออกของคุณไม่มีการเปลี่ยนแปลง
}
windows.ui.takeoutphotos.empty.nomemorable.heading = ไม่มีรูปภาพที่น่าจดจำให้นำเข้า
windows.ui.takeoutphotos.empty.nophotos.body = แอป solstone ไม่พบไฟล์รูปภาพให้ตรวจสอบในไฟล์ส่งออกนี้ ไฟล์ส่งออกของคุณไม่มีการเปลี่ยนแปลง
windows.ui.takeoutphotos.empty.nophotos.heading = ไม่พบรูปภาพให้ตรวจสอบ
windows.ui.takeoutphotos.failed.archive.body = ส่วนของไฟล์เก็บถาวรอย่างน้อย 1 ส่วนดูเหมือนเสียหายหรือไม่สมบูรณ์ ดาวน์โหลดส่วนที่มีปัญหาใหม่หรือขอไฟล์ส่งออกใหม่จาก Google Takeout แล้วลองอีกครั้ง ไม่ได้คัดลอกข้อมูลใด ๆ
windows.ui.takeoutphotos.failed.archive.bodypartial = ส่วนของไฟล์เก็บถาวรอย่างน้อย 1 ส่วนดูเหมือนเสียหายหรือไม่สมบูรณ์ ดาวน์โหลดส่วนที่มีปัญหาใหม่หรือขอไฟล์ส่งออกใหม่จาก Google Takeout แล้วสแกนอีกครั้งเพื่อนำเข้ารูปภาพที่เหลือ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.failed.archive.heading = อ่านไฟล์เก็บถาวรนี้ไม่ได้
windows.ui.takeoutphotos.failed.encrypted.body = แอป solstone สแกนไฟล์เก็บถาวรที่ป้องกันด้วยรหัสผ่านไม่ได้ แตกไฟล์ออกก่อนแล้วเลือกโฟลเดอร์แทน ไม่ได้คัดลอกข้อมูลใด ๆ
windows.ui.takeoutphotos.failed.encrypted.heading = อ่านไฟล์เก็บถาวรที่เข้ารหัสไม่ได้
windows.ui.takeoutphotos.failed.folder.body = แอป solstone อ่านโฟลเดอร์นี้ไม่เสร็จ ตรวจสอบว่าในโฟลเดอร์มีไฟล์บนเครื่องที่อ่านได้ และไม่มีทางลัด ไฟล์ชื่อแทน หรือตัวยึดตำแหน่งของไฟล์บนคลาวด์แบบออนไลน์เท่านั้น แล้วลองอีกครั้ง ไม่ได้คัดลอกข้อมูลใด ๆ
windows.ui.takeoutphotos.failed.folder.bodypartial = แอป solstone อ่านโฟลเดอร์นี้ไม่เสร็จ ตรวจสอบว่าในโฟลเดอร์มีไฟล์บนเครื่องที่อ่านได้ และไม่มีทางลัด ไฟล์ชื่อแทน หรือตัวยึดตำแหน่งของไฟล์บนคลาวด์แบบออนไลน์เท่านั้น แล้วสแกนอีกครั้งเพื่อนำเข้ารูปภาพที่เหลือ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.failed.folder.heading = อ่านโฟลเดอร์ไฟล์ส่งออกนี้ไม่ได้
windows.ui.takeoutphotos.failed.generic.body = เกิดข้อผิดพลาดก่อนการนำเข้าจะเสร็จสิ้น ไฟล์ส่งออกของคุณยังอยู่ที่เดิมโดยไม่มีการคัดลอก
windows.ui.takeoutphotos.failed.generic.bodypartial = เกิดข้อผิดพลาดก่อนการนำเข้าจะเสร็จสิ้น ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.failed.generic.heading = นำเข้ารูปภาพจาก Google Takeout ไม่เสร็จ
windows.ui.takeoutphotos.failed.limit.body = ไฟล์ส่งออกนี้มีจำนวนไฟล์หรือปริมาณข้อมูลมากเกินกว่าจะนำเข้าจากตำแหน่งเดิมได้ในครั้งเดียว ขอไฟล์ส่งออกฉบับสมบูรณ์ที่มีขอบเขตแคบลงจาก Google Takeout แทนการเว้นส่วนที่มีหมายเลขกำกับไว้ ไม่ได้คัดลอกข้อมูลใด ๆ
windows.ui.takeoutphotos.failed.limit.bodypartial = ไฟล์ส่งออกนี้เกินขีดจำกัดสำหรับการนำเข้าครั้งเดียวจากตำแหน่งเดิม ขอไฟล์ส่งออกฉบับสมบูรณ์ที่มีขอบเขตแคบลงจาก Google Takeout แทนการเว้นส่วนที่มีหมายเลขกำกับไว้ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.failed.limit.heading = ไฟล์ส่งออกใหญ่เกินกว่าจะนำเข้าในครั้งเดียว
windows.ui.takeoutphotos.failed.limittgz.body = ไฟล์ส่งออก TGZ นี้เกินขีดจำกัดของการนำเข้าแบบ TGZ แตกไฟล์ออกก่อนแล้วเลือกโฟลเดอร์ หรือขอไฟล์ส่งออก ZIP หรือไฟล์ส่งออกฉบับสมบูรณ์ที่มีขอบเขตแคบลงจาก Google Takeout ไม่ได้คัดลอกข้อมูลใด ๆ
windows.ui.takeoutphotos.failed.limittgz.bodypartial = ไฟล์ส่งออก TGZ นี้เกินขีดจำกัดของการนำเข้าแบบ TGZ แตกไฟล์ออกก่อนแล้วเลือกโฟลเดอร์ หรือขอไฟล์ส่งออก ZIP หรือไฟล์ส่งออกฉบับสมบูรณ์ที่มีขอบเขตแคบลงจาก Google Takeout เพื่อนำเข้ารูปภาพที่เหลือ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.failed.limittgz.heading = ไฟล์ส่งออกใหญ่เกินกว่าจะนำเข้าแบบ TGZ
windows.ui.takeoutphotos.failed.space.body = เพิ่มพื้นที่ว่างในตำแหน่งที่เก็บ journal ของคุณ แล้วเริ่มใหม่อีกครั้ง ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.failed.space.bodypartial = เพิ่มพื้นที่ว่างในตำแหน่งที่เก็บ journal ของคุณ แล้วสแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งเพื่อนำเข้าส่วนที่เหลือ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.failed.space.heading = พื้นที่ไม่พอสำหรับ journal ของคุณ
windows.ui.takeoutphotos.heading = รูปภาพจาก Google Takeout
windows.ui.takeoutphotos.how.b1 = แอป solstone อ่านข้อมูลบนเครื่องจากส่วนต่าง ๆ ของไฟล์ ZIP หรือ TGZ ของคุณ หรือจากโฟลเดอร์ไฟล์ส่งออกที่แตกไฟล์แล้ว โดยอ่านวันที่และตำแหน่งของรูปภาพ สถานะรายการโปรด และข้อมูลที่ระบุว่าแต่ละรายการเป็นภาพหน้าจอ เป็นรูปภาพที่แชร์ หรืออยู่ในถังขยะหรือไม่
windows.ui.takeoutphotos.how.b2 = journal ของคุณใช้เฉพาะรายละเอียดเหล่านั้นในการเลือกรูปภาพที่น่าจดจำสำหรับแต่ละวัน พาธไฟล์ ชื่อไฟล์ ชื่ออัลบั้ม และรายชื่อผู้คนยังคงอยู่บนพีซีเครื่องนี้
windows.ui.takeoutphotos.how.b3 = จะไม่มีรูปภาพใดเข้าสู่ journal ของคุณจนกว่าคุณจะยืนยัน และหลังจากนั้นจะนำเข้าเฉพาะสำเนาขนาดเล็กของรูปภาพที่เลือกเท่านั้น
windows.ui.takeoutphotos.how.b4 = จะเว้นรูปภาพที่แชร์ไว้หากคุณไม่ได้ทำเครื่องหมายรูปนั้นเป็นรายการโปรด
windows.ui.takeoutphotos.how.b5 = เวอร์ชันนี้อ่านรูปภาพ JPEG และ PNG โดยจะข้ามวิดีโอ ส่วนรูปภาพในรูปแบบอื่น เช่น HEIC จะข้ามและนับจำนวนไว้
windows.ui.takeoutphotos.how.b6 = หลังจากที่คุณยืนยัน ระบบต้องอ่านไฟล์เก็บถาวร TGZ บนเครื่องอีกรอบเพื่อนำเข้ารูปภาพที่เลือก
windows.ui.takeoutphotos.how.b7 = ระบบไม่ดาวน์โหลดตัวยึดตำแหน่งของไฟล์บนคลาวด์แบบออนไลน์เท่านั้น ไม่ลงชื่อเข้าใช้ Google และไม่ตรวจสอบไฟล์ส่งออกของคุณซ้ำ ๆ เอง
windows.ui.takeoutphotos.how.trigger = การสแกนทำงานอย่างไร
windows.ui.takeoutphotos.interrupted.changedheading = พักอยู่ · ไฟล์ส่งออกเปลี่ยนไป
windows.ui.takeoutphotos.interrupted.changedscanbody = เนื่องจากไฟล์ส่งออกเปลี่ยนไประหว่างสแกน ให้เริ่มสแกนใหม่ ไม่มีข้อมูลใดเข้าสู่ journal ของคุณ
windows.ui.takeoutphotos.interrupted.changedtransferbody = เนื่องจากไฟล์ส่งออกเปลี่ยนไปหลังจากสแกน ให้เริ่มสแกนใหม่เพื่อนำเข้ารูปภาพที่เหลือ
windows.ui.takeoutphotos.interrupted.errorbodyinplace = มีบางอย่างขัดจังหวะการนำเข้านี้ก่อนเสร็จสิ้น สแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงของคุณอีกครั้งและยืนยันใหม่เพื่อนำเข้ารูปภาพที่เหลือ
windows.ui.takeoutphotos.interrupted.errorbodyrechoose = มีบางอย่างขัดจังหวะการนำเข้านี้ก่อนเสร็จสิ้น เลือกไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงของคุณอีกครั้งเพื่อสแกนซ้ำและยืนยันการนำเข้ารูปภาพที่เหลือ
windows.ui.takeoutphotos.interrupted.missingbody = เชื่อมต่อไดรฟ์อีกครั้งหรือระบุตำแหน่งไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงเพื่อสแกนซ้ำและนำเข้าส่วนที่เหลือให้เสร็จ
windows.ui.takeoutphotos.interrupted.missingheading = ทำต่อไม่ได้ · ไม่พบไฟล์ส่งออก
windows.ui.takeoutphotos.interrupted.offlineautobody = จะทำต่อโดยอัตโนมัติหาก journal ของคุณเชื่อมต่อใหม่ก่อนรอบนี้หมดอายุ มิฉะนั้นคุณสแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งเพื่อทำให้เสร็จได้
windows.ui.takeoutphotos.interrupted.offlineautoheading = พักอยู่ · กำลังรอ journal ของคุณ
windows.ui.takeoutphotos.interrupted.offlinemanualheading = พักอยู่ · เชื่อมต่อกับ journal ไม่ได้
windows.ui.takeoutphotos.interrupted.offlinemanualinplacebody = เชื่อมต่อกับ journal ของคุณไม่ได้ เมื่อเชื่อมต่อใหม่แล้ว ให้สแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งและยืนยันใหม่เพื่อนำเข้ารูปภาพที่เหลือ
windows.ui.takeoutphotos.interrupted.offlinemanualrechoosebody = เชื่อมต่อกับ journal ของคุณไม่ได้ เมื่อเชื่อมต่อใหม่แล้ว ให้เลือกไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งเพื่อสแกนซ้ำและยืนยันการนำเข้ารูปภาพที่เหลือ
windows.ui.takeoutphotos.interrupted.restartbodyinplace = { $count ->
   *[other] เหลือรูปภาพที่ต้องนำเข้าอีก { $display } รูป สแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงของคุณอีกครั้งและยืนยันใหม่เพื่อนำเข้าส่วนที่เหลือ
}
windows.ui.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
   *[other] เหลือรูปภาพที่ต้องนำเข้าอีก { $display } รูป เลือกไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงของคุณอีกครั้งเพื่อสแกนซ้ำและยืนยันการนำเข้าส่วนที่เหลือ
}
windows.ui.takeoutphotos.interrupted.restartbodyunknown = การนำเข้าครั้งก่อนของคุณยังไม่เสร็จ เลือกไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งเพื่อสแกนซ้ำและยืนยันการนำเข้ารูปภาพที่เหลือ
windows.ui.takeoutphotos.interrupted.restartheadingcounts = { $count ->
   *[other] พักการนำเข้าอยู่ที่ { $doneDisplay } จาก { $totalDisplay } รูปที่เลือก
}
windows.ui.takeoutphotos.interrupted.restartheadingplain = พักการนำเข้าแล้ว
windows.ui.takeoutphotos.interrupted.scanbody = ไม่มีข้อมูลใดเข้าสู่ journal ของคุณ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.interrupted.scanheading = สแกนไม่เสร็จ
windows.ui.takeoutphotos.issue.cloud.body = เพื่อไม่ให้เกิดการดาวน์โหลด แอป solstone จะไม่เปิดตัวยึดตำแหน่งของไฟล์บนคลาวด์แบบออนไลน์เท่านั้น ดาวน์โหลดไฟล์ส่งออกทั้งชุดลงเครื่องก่อน แล้วเลือกอีกครั้ง
windows.ui.takeoutphotos.issue.cloud.heading = { $count ->
   *[other] ไฟล์ { $display } ไฟล์ยังไม่ได้ดาวน์โหลดลงพีซีเครื่องนี้
}
windows.ui.takeoutphotos.issue.gap.bodyplural = Google Takeout อาจเก็บรูปภาพกับไฟล์ที่ระบุวันที่ถ่ายไว้คนละส่วน เพิ่มส่วน { $missing } ก่อนสแกนเพื่อให้จับคู่รูปภาพกับไฟล์นั้นได้แม้จะอยู่คนละส่วนกัน
windows.ui.takeoutphotos.issue.gap.bodysingular = Google Takeout อาจเก็บรูปภาพกับไฟล์ที่ระบุวันที่ถ่ายไว้คนละส่วน เพิ่มส่วน { $missing } ก่อนสแกนเพื่อให้จับคู่รูปภาพกับไฟล์นั้นได้แม้จะอยู่คนละส่วนกัน
windows.ui.takeoutphotos.issue.gap.headingplural = ขาดส่วน { $missing }
windows.ui.takeoutphotos.issue.gap.headingsingular = ขาดส่วน { $missing }
windows.ui.takeoutphotos.issue.location.body = เลือกไฟล์หรือโฟลเดอร์จากไดรฟ์บนเครื่อง ไม่ใช่ทางลัด ไฟล์ชื่อแทน หรือโฟลเดอร์บนเครือข่าย ไม่ได้คัดลอกข้อมูลใด ๆ
windows.ui.takeoutphotos.issue.location.heading = ไม่รองรับตำแหน่งที่จัดเก็บไฟล์ส่งออกนี้
windows.ui.takeoutphotos.issue.mixed.body = เลือกส่วน ZIP หรือ TGZ ที่มีหมายเลขกำกับไม่ซ้ำกันจากไฟล์ส่งออก Google Takeout ชุดเดียวกัน
windows.ui.takeoutphotos.issue.mixed.heading = สแกนส่วนเหล่านี้ร่วมกันไม่ได้
windows.ui.takeoutphotos.issue.notphotos.body = แอป solstone ไม่พบไฟล์ส่งออกของ Google Photos ในรายการที่คุณเลือก ไฟล์ของคุณไม่มีการเปลี่ยนแปลง
windows.ui.takeoutphotos.issue.notphotos.bodysuggested = ดูเหมือนนี่จะเป็น { $kind } ไม่ใช่ Google Photos ให้เลือกด้วย "เลือกไฟล์…" แทน
windows.ui.takeoutphotos.issue.notphotos.heading = ไม่พบ Google Photos ที่นี่
windows.ui.takeoutphotos.issue.pickerlimit.body = เลือกส่วนของไฟล์เก็บถาวรได้ครั้งละไม่เกิน 128 ส่วน ระบบจึงล้างรายการที่เลือกครั้งนี้แล้ว รวมถึงส่วนที่เลือกไว้ก่อนหน้านี้ด้วย เลือกใหม่ทีละชุด ชุดละไม่เกิน 128 ส่วน โดยใช้ "เพิ่มส่วนอื่น…" จนครบทุกส่วน แล้วจึงเริ่มสแกนทั้งหมดในครั้งเดียว ขีดจำกัดนี้ไม่ได้หมายความว่าคุณต้องขอไฟล์ส่งออกใหม่ การนำเข้าครั้งก่อน ๆ และการนำเข้าที่พักไว้จะยังคงอยู่เหมือนเดิม
windows.ui.takeoutphotos.issue.pickerlimit.heading = เลือกส่วนของไฟล์เก็บถาวรพร้อมกันมากเกินไป
windows.ui.takeoutphotos.issue.unreadable.body = แอป solstone เปิดไฟล์ส่งออกชุดนี้บนเครื่องไม่ได้ ตรวจสอบว่าอ่านไฟล์จากไดรฟ์บนเครื่องได้ แล้วลองอีกครั้ง ไม่ได้คัดลอกข้อมูลใด ๆ
windows.ui.takeoutphotos.issue.unreadable.heading = อ่านรายการที่คุณเลือกไม่ได้
windows.ui.takeoutphotos.picker.helper = เลือกส่วน ZIP หรือ TGZ ทั้งหมดจากไฟล์ส่งออกชุดเดียว หรือเลือกโฟลเดอร์ Google Takeout ที่แตกไฟล์แล้ว
windows.ui.takeoutphotos.preparing.archives = { $count ->
   *[other] เลือกไฟล์เก็บถาวรแล้ว { $display } ส่วน ({ $size })
}
windows.ui.takeoutphotos.preparing.folder = โฟลเดอร์ไฟล์ส่งออกที่แตกไฟล์แล้ว: { $folder }
windows.ui.takeoutphotos.preparing.tgznote = ระบบอ่านส่วน TGZ ตั้งแต่ต้นจนจบ จึงต้องอ่านไฟล์เก็บถาวรบนเครื่อง 1 รอบตอนสแกน และอีก 1 รอบตอนนำเข้ารูปภาพที่เลือก
windows.ui.takeoutphotos.preparing.unknowntotal = { $count ->
   *[other] เลือกส่วน { $parts } แล้ว Google Takeout ไม่ระบุว่าไฟล์ส่งออกมีทั้งหมดกี่ส่วน หากมีส่วนที่ยังไม่ได้เลือก ให้เพิ่มก่อนสแกน
}
windows.ui.takeoutphotos.prescan.disclosure = ไฟล์ส่งออกของคุณยังอยู่ที่เดิมและเป็นสำเนาหลักต่อไป แอป solstone จะไม่คัดลอกไฟล์เก็บถาวรทั้งชุด และจะนำเข้าเฉพาะสำเนาขนาดเล็กของรูปภาพที่น่าจดจำเท่านั้น การอ่านไฟล์ส่งออกขนาดใหญ่บนเครื่องอาจใช้เวลาสักพัก
windows.ui.takeoutphotos.recap.leftout = { $count ->
   *[other] รูปภาพที่เลือก { $display } รูปเคยเว้นไว้ใน journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
windows.ui.takeoutphotos.recap.matched = { $count ->
   *[other] รูปภาพที่เลือก { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว และยังคงเชื่อมโยงไว้
}
windows.ui.takeoutphotos.recap.none = ยังไม่มีรูปภาพใหม่มาถึง
windows.ui.takeoutphotos.recap.received = { $count ->
   *[other] รูปภาพ { $display } รูปมาถึง journal ของคุณแล้ว และยังคงอยู่ที่นั่น
}
windows.ui.takeoutphotos.recap.suppressed = { $count ->
   *[other] รูปภาพที่เลือก { $display } รูปเคยนำออกจาก journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
windows.ui.takeoutphotos.review.body = สแกนเสร็จแล้ว ตรวจทานรูปภาพที่เลือก ช่วงวันที่ และรายละเอียดใน journal ของคุณก่อนที่จะมีรายการใดเข้ามา ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.review.bodyresuming = สแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งเสร็จแล้ว ยืนยันใน journal ของคุณเพื่อนำเข้ารูปภาพที่เหลือ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
windows.ui.takeoutphotos.review.heading = พร้อมให้ตรวจทานใน journal ของคุณ
windows.ui.takeoutphotos.review.headingresuming = พร้อมให้ยืนยันใน journal ของคุณ
windows.ui.takeoutphotos.scan.localdetail = กำลังอ่านรายละเอียดรูปภาพและจับคู่วันที่กับแต่ละรูปบนเครื่อง ยังไม่ได้นำเข้ารูปภาพ
windows.ui.takeoutphotos.scan.localheading = กำลังสแกนไฟล์ส่งออกของคุณในตำแหน่งเดิม…
windows.ui.takeoutphotos.scan.partcounter = ส่วนที่ { $done } จาก { $total }
windows.ui.takeoutphotos.scan.photoschecked = { $count ->
   *[other] ตรวจสอบรูปภาพแล้ว { $display } รูป
}
windows.ui.takeoutphotos.scan.photosfound = { $count ->
   *[other] พบรูปภาพ { $display } รูป
}
windows.ui.takeoutphotos.scan.selectingdetail = journal ของคุณกำลังเลือกรูปภาพสำหรับแต่ละวันโดยใช้รายละเอียดเหล่านั้น ยังไม่ได้นำเข้ารูปภาพ
windows.ui.takeoutphotos.scan.selectingheading = กำลังเลือกรูปภาพที่น่าจดจำร่วมกับ journal ของคุณ…
windows.ui.takeoutphotos.scan.unreadableskipped = { $count ->
   *[other] ข้ามรายการที่อ่านไม่ได้ { $display } รายการ
}
windows.ui.takeoutphotos.scan.unsupportedskipped = { $count ->
   *[other] ข้ามรูปภาพในรูปแบบที่ไม่รองรับ { $display } รูป
}
windows.ui.takeoutphotos.tile.attention = รูปภาพจาก Google Takeout · เปิด "นำเข้า" เพื่อดูเหตุผล
windows.ui.takeoutphotos.tile.paused = รูปภาพจาก Google Takeout
windows.ui.takeoutphotos.tile.review = ตรวจทานรูปภาพจาก Google Takeout
windows.ui.takeoutphotos.tile.scanning = รูปภาพจาก Google Takeout
windows.ui.takeoutphotos.tile.scanningword = กำลังสแกน
windows.ui.takeoutphotos.tile.sending = { $count ->
   *[other] รูปภาพจาก Google Takeout { $doneDisplay } จาก { $totalDisplay } รูป
}
windows.ui.takeoutphotos.transfer.arrived = { $count ->
   *[other] รูปภาพ { $display } รูปมาถึง journal ของคุณแล้ว
}
windows.ui.takeoutphotos.transfer.availability = รูปภาพที่ journal ของคุณเก็บไว้จะปรากฏตามวันที่ถ่ายเมื่อ journal สร้างคำอธิบายให้รูปนั้นแล้ว
windows.ui.takeoutphotos.transfer.heading = กำลังนำเข้ารูปภาพที่เลือก…
windows.ui.takeoutphotos.transfer.linked = { $count ->
   *[other] รูปภาพ { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว จึงเชื่อมโยงไว้โดยไม่เพิ่มสำเนาซ้ำ
}
windows.ui.takeoutphotos.transfer.progressarrived = { $count ->
   *[other] รูปภาพ { $doneDisplay } จาก { $totalDisplay } รูปมาถึง journal ของคุณแล้ว
}
windows.ui.takeoutphotos.transfer.progressfinished = { $count ->
   *[other] เสร็จแล้ว { $doneDisplay } จาก { $totalDisplay } รูปที่เลือก
}
windows.ui.takeoutphotos.transfer.tgznote = กำลังอ่านรูปภาพที่เลือกจากไฟล์เก็บถาวร TGZ ของคุณบนเครื่อง
windows.ui.takeoutphotos.transfer.unreadableskipped = { $count ->
   *[other] ข้ามรายการที่อ่านไม่ได้ { $display } รายการระหว่างสแกน
}
windows.ui.takeoutphotos.transfer.unsupportedskipped = { $count ->
   *[other] ข้ามรูปภาพในรูปแบบที่ไม่รองรับ { $display } รูประหว่างสแกน
}
windows.ui.takeoutphotos.unsupported.body = journal ของคุณต้องอัปเดตก่อนจึงจะเลือกรูปภาพจากการสแกน Google Takeout ในตำแหน่งเดิมได้ ไฟล์ส่งออกของคุณยังอยู่ที่เดิมโดยไม่มีการคัดลอก
windows.ui.takeoutphotos.unsupported.heading = อัปเดต journal ของคุณเพื่อนำเข้ารูปภาพจาก Google Takeout
windows.ui.takeoutphotos.discovery.kindphotos = อาจเป็นไฟล์ส่งออกจาก Google Photos
windows.ui.takeoutphotos.discovery.kindphotosmixedzip = อาจเป็นไฟล์ส่งออกจาก Google Photos · ไฟล์ ZIP แบบผสม
windows.ui.takeoutphotos.discovery.kindphotosmixedexport = อาจเป็นไฟล์ส่งออกจาก Google Photos · ไฟล์ส่งออกแบบผสม
windows.ui.takeoutphotos.discovery.reasonphotos = รายการในไฟล์ ZIP ตรงกับ Google Photos
windows.ui.takeoutphotos.discovery.reasonphotosgroup = { $count ->
   *[other] รายการในไฟล์ ZIP { $display } ส่วนตรงกับ Google Photos
}
windows.ui.takeoutphotos.discovery.guarantee = สแกนในตำแหน่งเดิม ไม่คัดลอกไฟล์เก็บถาวรทั้งชุด นำเข้าเฉพาะรูปภาพที่น่าจดจำ และไฟล์ส่งออกของคุณยังคงเป็นสำเนาหลัก
windows.ui.takeoutphotos.discovery.mixedcaveat = ที่นี่จะไม่นำเข้าผลิตภัณฑ์อื่นของ Google Takeout ในไฟล์ส่งออกนี้ หากต้องการนำเข้าผลิตภัณฑ์อื่นของ Google Takeout ที่รองรับ ให้ขอไฟล์ส่งออกแยกต่างหากที่ไม่มี Google Photos
windows.ui.takeoutphotos.discovery.action.scanphotos = สแกนรูปภาพ…
windows.ui.takeoutphotos.discovery.a11y.scanphotos = ตรวจทานและสแกนรูปภาพจาก { $name }
windows.import.recentarrivedplaina11y = { $name } ส่งถึง journal ของคุณแล้ว { $relative }
windows.import.recentcomplete = นำเข้าเสร็จแล้ว · { $relative }
windows.import.recentcompletea11y = { $name } นำเข้าเสร็จแล้ว { $relative } เปิดใน journal ของคุณ
windows.import.recentcompleteplaina11y = { $name } นำเข้าเสร็จแล้ว { $relative }
windows.import.recentfailed = นำเข้าไม่สำเร็จ · { $relative }
windows.import.recentfaileda11y = { $name } นำเข้าไม่สำเร็จ { $relative } เปิดใน journal ของคุณ
windows.import.recentfailedplaina11y = { $name } นำเข้าไม่สำเร็จ { $relative }

windows.pair.abandon = เริ่มการจับคู่ใหม่ไหม?

windows.pair.abandonbody = การเริ่มใหม่จะล้างการจับคู่ที่ยังไม่เสร็จที่นี่ คุณจะต้องใช้ลิงก์ใหม่จาก journal ของคุณ

windows.pair.alreadypaired = พีซีเครื่องนี้จับคู่อยู่แล้ว การจับคู่ปัจจุบันของคุณไม่เปลี่ยนแปลง

windows.pair.checking = กำลังตรวจสอบการเชื่อมต่อ…

windows.pair.compare = เปรียบเทียบรูปภาพทั้งสองรูป สีและมุมของรูป และคำทั้งสองคำ กับเครื่องหมายในหน้าเครือข่ายของ journal ของคุณ

windows.pair.details = เครื่องหมายแบบเต็ม

windows.pair.disconnect = ยกเลิกการเชื่อมต่อพีซีเครื่องนี้

windows.pair.disconnectbody = สิ่งที่ส่งถึง journal ของคุณแล้วจะยังอยู่ที่นั่น จะไม่มีอะไรจากพีซีเครื่องนี้เข้าสู่ journal ของคุณอีก และสิ่งที่ยังรอจะส่งไปยัง journal ถัดไปที่คุณจับคู่ journal ของคุณอาจยังแสดงพีซีเครื่องนี้อยู่ในรายการจนกว่าคุณจะนำออกที่นั่น

windows.pair.disconnectconfirm = ยกเลิกการเชื่อมต่อพีซีเครื่องนี้ไหม?

windows.pair.disconnectfailed = ยกเลิกการเชื่อมต่อพีซีเครื่องนี้ให้เสร็จไม่ได้ ลองอีกครั้ง

windows.pair.disconnectfirst = พีซีเครื่องนี้จับคู่อยู่แล้ว ยกเลิกการเชื่อมต่อพีซีเครื่องนี้ก่อนเพื่อจับคู่กับ journal ใหม่ การจับคู่ปัจจุบันของคุณไม่เปลี่ยนแปลง

windows.pair.ended = การจับคู่นี้สิ้นสุดแล้ว

windows.pair.endedbody = อุปกรณ์นี้ต้องจับคู่ใหม่เพื่อเชื่อมต่อกับ journal ของคุณ

windows.pair.full = { $color1 } { $picture1 } { $angle1 }° · { $color2 } { $picture2 } { $angle2 }° · { $word1 } · { $word2 }

windows.pair.insecure = ลิงก์นี้ใช้ที่อยู่รีเลย์ที่ไม่มี HTTPS รับลิงก์จับคู่ใหม่จาก journal ของคุณ

windows.pair.interrupted = การจับคู่หยุดลงก่อนที่คุณจะได้ตรวจสอบเครื่องหมาย เปิดลิงก์ใหม่จาก journal ของคุณ

windows.pair.invalid = ลิงก์จับคู่นี้ใช้ไม่ได้ รับลิงก์ใหม่จาก journal ของคุณ

windows.pair.keep = เก็บความพยายามนี้ไว้

windows.pair.keeppaired = คงการจับคู่ไว้

windows.pair.link = ใช้ลิงก์ใหม่

windows.pair.local = จับคู่กับ journal บนคอมพิวเตอร์เครื่องนี้ไหม?

windows.pair.localcheck = ตรวจสอบเครื่องหมายในหน้าเครือข่ายของ journal ของคุณก่อนจับคู่

windows.pair.localfail = ยืนยัน journal บนคอมพิวเตอร์เครื่องนี้ไม่ได้ เปิด journal ของคุณภายใต้บัญชีเข้าสู่ระบบคอมพิวเตอร์เดียวกัน แล้วลองอีกครั้ง

windows.pair.localmismatch = journal บนคอมพิวเตอร์เครื่องนี้ไม่ตรงกับลิงก์จับคู่ เริ่มใหม่จาก journal ของคุณ

windows.pair.mismatch = เครื่องหมายไม่ตรงกัน รับลิงก์จับคู่ใหม่จาก journal ของคุณ

windows.pair.pending = ความคืบหน้าของคุณอยู่บนอุปกรณ์นี้ ลองอีกครั้งเพื่อจับคู่ให้เสร็จ

windows.pair.restart = เริ่มการจับคู่ใหม่

windows.pair.retained = การจับคู่ของคุณยังอยู่บนอุปกรณ์นี้ ตรวจสอบว่า journal ของคุณกำลังทำงานอยู่แล้วลองอีกครั้ง

windows.pair.storagebody = อ่านหรือบันทึกรายละเอียดการจับคู่บนพีซีเครื่องนี้ไม่ได้

windows.pair.unfinished = ยังไม่ได้ยืนยันการจับคู่

windows.pair.unknown = ยืนยันการเชื่อมต่อไม่ได้

windows.pair.unreadable = แสดงเครื่องหมายของ journal ของคุณไม่ได้ ลองอีกครั้งก่อนจับคู่
windows.addmore.localclaudecodedesc = สิ่งที่คุณพิมพ์ใน Claude Code คำตอบก่อนหน้า และคำตอบสุดท้ายของแต่ละเซสชัน
windows.addmore.localcodexdesc = สิ่งที่คุณพิมพ์ใน Codex คำตอบก่อนหน้า และคำตอบสุดท้ายของแต่ละเซสชัน
windows.agents.automationwarning = ใช้เฉพาะกับเซสชันที่คุณพิมพ์ด้วยตัวเองเท่านั้น หลีกเลี่ยงการใช้หากมีเครื่องมืออื่นควบคุมหรือครอบ { $agent } อยู่ตรงนี้ เพราะข้อมูลป้อนเข้าอัตโนมัติมีลักษณะเหมือนที่คุณพิมพ์
windows.agents.checking = กำลังตรวจสอบเซสชัน…
windows.agents.checkingdetail = กำลังตรวจสอบเซสชัน { $agent } ของคุณ…
windows.agents.choicehelper = เมื่อเลือก "เปิดไว้ต่อ" ประวัติที่มีอยู่จะเข้า journal ของคุณและแหล่งข้อมูลจะยังเปิดไว้สำหรับเซสชันใหม่ เมื่อเลือก "นำเข้าครั้งเดียว" คุณจะนำเข้าประวัติที่มีอยู่ครั้งเดียวแล้วแหล่งข้อมูลจะยังปิดอยู่
windows.agents.claudecodebreath = แอป solstone รับสิ่งที่คุณพิมพ์ใน Claude Code พร้อมคำตอบก่อนหน้า และคำตอบสุดท้ายของแต่ละเซสชันเมื่อเซสชันเงียบครบ 30 นาที ทั้งหมดจะเข้า journal ของคุณ ผลลัพธ์จากเครื่องมือและเซสชันที่ไม่โต้ตอบหรือ SDK จะเว้นไว้ พรอมต์ที่เก่ากว่าข้อความถอดเสียงที่ Claude Code เก็บไว้จะเข้ามาโดยไม่มีคำตอบ
windows.agents.codexbreath = แอป solstone รับสิ่งที่คุณพิมพ์ใน Codex พร้อมคำตอบก่อนหน้า และคำตอบสุดท้ายของแต่ละเซสชันเมื่อเซสชันเงียบครบ 30 นาที ทั้งหมดจะเข้า journal ของคุณ ผลลัพธ์จากเครื่องมือและเซสชันที่ไม่โต้ตอบหรือ SDK จะเว้นไว้
windows.agents.importing = กำลังนำเข้าประวัติ…
windows.agents.importingdetail = กำลังนำเข้าประวัติ { $agent } ของคุณ…
windows.agents.importonce = นำเข้าครั้งเดียว
windows.agents.keepon = เปิดไว้ต่อ
windows.agents.paused = พักอยู่ขณะที่แอป solstone พักอยู่
windows.agents.staysinjournal = สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่หากคุณปิดตัวเลือกนี้
windows.agents.trouble = เกิดปัญหากับเซสชัน { $agent } ของคุณ ตรวจสอบว่าอ่านบันทึกระบบของเซสชัน { $agent } ได้ และเชื่อมต่อกับ journal ของคุณได้และเป็นปัจจุบัน แล้วลองอีกครั้ง
windows.agents.troublesub = ทำไม่เสร็จ
windows.agents.turnoff = ปิด
windows.agents.waiting = { $count ->
   *[other] รอซิงก์ { $display } รายการ
}
windows.audio.enablemics = เปิดไมโครโฟนอีกครั้ง
windows.audio.micfaultdetail = การรับข้อมูลจากไมโครโฟนหยุดลงหลังลองอีกครั้งแล้ว ตรวจสอบการเชื่อมต่อไมโครโฟน แล้วเริ่มการรับข้อมูลใหม่
windows.audio.micfaulttile = การรับข้อมูลจากไมโครโฟนหยุดลง
windows.audio.micsdisabled = ปิดไมโครโฟนทั้งหมดอยู่
windows.audio.soundfaultdetail = การรับเสียงจากคอมพิวเตอร์หยุดลงหลังลองอีกครั้งแล้ว ตรวจสอบเอาต์พุตเสียง แล้วเริ่มการรับข้อมูลใหม่
windows.audio.soundfaulttile = การรับเสียงจากคอมพิวเตอร์หยุดลง
windows.browser.storagefailed = อ่านหน้าเบราว์เซอร์บนพีซีเครื่องนี้ไม่ได้ ยังไม่มีรายการใดถูกนำออก
windows.glow.close.a11y = ปิด glow
windows.glow.editor.placeholder.a11y = ข้อความที่พิมพ์
windows.glow.guide.desktop.body = ในโหมดเสียง ไมโครโฟนจะเปิดอยู่ และสิ่งที่คุณแชร์จะเข้า journal ของคุณโดยตรง glow ยังช่วยสอนให้ journal รู้จักเสียงของคุณด้วย
windows.glow.guide.desktop.cta = เข้าใจแล้ว
windows.glow.guide.desktop.title = วิธีทำงานของ glow
windows.glow.guide.footer.desktop = การพิมพ์จะปิดเสียงไมโครโฟน การสลับไปแอปอื่น ย่อหน้าต่าง หรือล็อกหน้าจอจะสิ้นสุด glow ด้วย
windows.glow.guide.footer.shortcuts.desktop = คุณยังตั้งแป้นพิมพ์ลัดในการตั้งค่า glow เพื่อเปิด glow จากที่ใดก็ได้ด้วย
windows.glow.guide.motion.pause.a11y = พักแอนิเมชัน
windows.glow.guide.motion.play.a11y = เล่นแอนิเมชัน
windows.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W หรือวางเมาส์มุมขวาบน ×
windows.glow.guide.tile.finish.title = เสร็จสิ้น
windows.glow.guide.tile.open.caption.windows = Ctrl+G ในแอป · ถาดระบบ
windows.glow.guide.tile.open.title = เปิด glow
windows.glow.guide.tile.type.caption.desktop = คลิกตรงกลางหรือเริ่มพิมพ์
windows.glow.guide.tile.type.title = พิมพ์แทน
windows.glow.guide.tile.voice.caption.winlinux = คลิกขอบหรือ Ctrl+Shift+M
windows.glow.guide.tile.voice.title = กลับไปใช้เสียง
windows.glow.menu.item = เปิด glow
windows.glow.mode.type.a11y = สลับเป็นโหมดพิมพ์
windows.glow.mode.voice.a11y = สลับเป็นโหมดเสียง
windows.glow.name = glow
windows.glow.settings.guide.button = ดูวิธีทำงานของ glow
windows.glow.settings.inputs.heading = อุปกรณ์รับเข้า
windows.glow.settings.mic.default = ค่าเริ่มต้นของระบบ
windows.glow.settings.mic.denied = ปิดสิทธิ์เข้าถึงไมโครโฟนอยู่
windows.glow.settings.mic.label = ไมโครโฟน
windows.glow.settings.mic.listfailed = แสดงรายการไมโครโฟนไม่ได้
windows.glow.settings.mic.none = ไม่พบไมโครโฟน
windows.glow.settings.mic.selectedmissing = ไม่ได้เชื่อมต่อ { $name }
windows.glow.settings.openossettings = เปิดการตั้งค่า
windows.glow.settings.savefailed = บันทึกการตั้งค่า glow ของคุณไม่ได้ ลองอีกครั้งในอีกสักครู่
windows.glow.settings.scene.garden = สวน
windows.glow.settings.scene.heading = ฉาก
windows.glow.settings.scene.stars = ดวงดาว
windows.glow.settings.sensitivity.heading = ความไวต่อเสียง
windows.glow.settings.sensitivity.help = ระดับที่ฉากตอบสนองต่อเสียงเบา
windows.glow.settings.sensitivity.reset = รีเซ็ตเป็น 3x
windows.glow.settings.shortcut.heading = แป้นพิมพ์ลัด
windows.glow.settings.shortcut.help = เปิด glow จากที่ใดก็ได้บนคอมพิวเตอร์เครื่องนี้
windows.glow.settings.title = glow
windows.glow.state.micdenied.desktop = ปิดไมโครโฟนอยู่ · พิมพ์เท่านั้น
windows.glow.state.miclost = ตัดการเชื่อมต่อไมโครโฟนแล้ว · สลับเป็นพิมพ์
windows.glow.state.micmissing = ไม่พบไมโครโฟน · พิมพ์เท่านั้น
windows.glow.state.micselectedmissing = ไม่ได้เชื่อมต่อไมโครโฟนที่เลือก · พิมพ์เท่านั้น
windows.glow.state.micunavailable = ใช้ไมโครโฟนไม่ได้ · พิมพ์เท่านั้น
windows.glow.state.notready = glow ยังไม่พร้อมบนอุปกรณ์นี้ ต้องตั้งค่าให้เสร็จจาก journal ของคุณก่อน
windows.glow.state.notready.retry = ลองอีกครั้ง
windows.glow.state.openfailed = ตอนนี้เปิด glow ไม่ได้ ลองอีกครั้งในอีกสักครู่
windows.glow.state.savefailed.generic = บันทึก glow บนอุปกรณ์นี้ไม่ได้ ลองอีกครั้งในอีกสักครู่
windows.glow.state.savefailed.storagefull = บันทึก glow ไม่ได้เพราะพื้นที่จัดเก็บเต็ม เพิ่มพื้นที่ว่างบนอุปกรณ์นี้แล้วลองอีกครั้ง
windows.glow.state.sendconflict = เพิ่ม glow ลงใน journal ของคุณไม่ได้ และเก็บไว้บนอุปกรณ์นี้แล้ว
windows.home.tile.a11y.hint = เปิดไทล์นี้
windows.home.tile.a11y.kind = ไทล์
windows.home.tile.a11y.moved = ย้ายไปตำแหน่งที่ { $position } จาก { $count }
windows.home.tile.menu.earlier = เลื่อนขึ้นก่อนหน้า
windows.home.tile.menu.later = เลื่อนไปถัดไป
windows.home.tile.menu.unpin = นำออกจากหน้าหลัก
windows.home.tile.offline = เปิดได้เมื่อเชื่อมต่อแล้ว
windows.home.tile.origin.agent = สร้างโดย { $agent }
windows.home.tile.origin.file = เพิ่มจากไฟล์
windows.home.tile.origin.record = จาก @{ $handle }
windows.home.tile.origin.record.nohandle = ไทล์สาธารณะ
windows.local.confirm = เมื่อคุณยืนยัน ความทรงจำที่รออยู่จะส่งไปยัง journal นี้
windows.local.create = สร้าง journal ของคุณ
windows.local.demodevices = อุปกรณ์
windows.local.demonetwork = เครือข่าย
windows.local.demopair = จับคู่อุปกรณ์
windows.local.demowhere = แสดงให้ดูว่าอยู่ที่ไหน
windows.local.dependency = เชื่อมต่อกับ journal ของคุณเพื่อตั้งค่านี้ ระหว่างนี้คุณยังเก็บความทรงจำไว้บนอุปกรณ์นี้ต่อไปได้
windows.local.existing = ฉันมี journal อยู่แล้ว
windows.local.failed = คอมพิวเตอร์เครื่องนี้เปิดหน้าตั้งค่าไม่ได้ คุณคัดลอกลิงก์ด้านล่างได้
windows.local.help = เปิดแดชบอร์ดของ journal บนคอมพิวเตอร์ที่รันอยู่ หรือบนอุปกรณ์ที่จับคู่ไว้แล้ว บนหน้าจอแคบ ให้เริ่มจาก "เพิ่มเติม" ในหน้าเครือข่าย เลื่อนไปที่อุปกรณ์ แล้วเลือก "จับคู่อุปกรณ์"
windows.local.history = เชื่อมต่อกับ journal ของคุณก่อน เพื่อจะได้เลือกเพียงครั้งเดียวว่าจะย้อนกลับไปนานแค่ไหน
windows.local.incomplete = ความทรงจำเสียงและหน้าจออาจขาดหายจากจำนวนนี้จนกว่าคุณจะเชื่อมต่อ
windows.local.intro = คุณเริ่มได้เลย ความทรงจำของคุณจะรออยู่บนอุปกรณ์นี้จนกว่าจะเชื่อมต่อกับ journal
windows.local.legendbook = ใน journal ของคุณ
windows.local.legenddevice = บนอุปกรณ์นี้
windows.local.legendplay = เล่นแอนิเมชันอีกครั้ง
windows.local.link = เชื่อมต่อกับ journal ของคุณเพื่อเปิดลิงก์นี้
windows.local.save = อุปกรณ์นี้บันทึกตัวเลือกของคุณไม่ได้ ลองอีกครั้ง
windows.local.start = มาเริ่มจดจำกัน
windows.local.wait = ความทรงจำของคุณจะรออยู่บนอุปกรณ์นี้จนกว่าจะเชื่อมต่อกับ journal
windows.local.waiting = { $count ->
   *[other] มีความทรงจำรออยู่ { $display } รายการ
}
windows.local.welcome = ยินดีต้อนรับสู่ solstone
windows.notices.apionly = ประวัติการแจ้งเตือนยังไม่พร้อมใน journal ของคุณ อัปเดต journal เพื่อเปิดที่นี่
windows.notices.body = เปิดการแจ้งเตือนใน journal ของคุณ
windows.notices.denied = ปิดการแจ้งเตือนบน windows สำหรับ solstone อยู่ เปิดการตั้งค่า > ระบบ > การแจ้งเตือน เพื่อเปิดใช้
windows.notices.deniedcta = เปิดการตั้งค่า windows
windows.notices.device.offline.body = ทุกอย่างที่บันทึกไว้จะอยู่บนพีซีเครื่องนี้ระหว่างที่เชื่อมต่อกับ journal ของคุณไม่ได้
windows.notices.device.offline.recovered = พีซีเครื่องนี้เชื่อมต่อใหม่แล้วเมื่อกลับมาเชื่อมต่อกับ journal ของคุณได้
windows.notices.device.offline.title = พีซีเครื่องนี้เชื่อมต่อกับ journal ของคุณไม่ได้
windows.notices.device.permission.body = windows บล็อกสิทธิ์เข้าถึงแหล่งข้อมูล ตรวจสอบแหล่งข้อมูลและการตั้งค่าความเป็นส่วนตัวของ windows
windows.notices.device.permission.recovered = คำเตือนด้านสิทธิ์หายไปแล้ว ตรวจสอบแหล่งข้อมูลของคุณเพื่อดูว่าอะไรเปิดอยู่
windows.notices.device.permission.title = แหล่งข้อมูลบนพีซีเครื่องนี้ต้องได้รับสิทธิ์
windows.notices.device.resolved = แก้ไขแล้ว
windows.notices.device.stopped.body = การรับข้อมูลพบปัญหา ตรวจสอบไอคอน solstone ในแถบงานหากปัญหายังไม่หายไป
windows.notices.device.stopped.recovered = ปัญหาหายไปแล้วและการรับข้อมูลกลับมาทำงานต่อ
windows.notices.device.stopped.title = การรับข้อมูลพบปัญหาบนพีซีเครื่องนี้
windows.notices.history = ประวัติการแจ้งเตือน
windows.notices.locked = journal ของคุณล็อกอยู่ เปิดเพื่อปลดล็อกและอ่านการแจ้งเตือน
windows.notices.off = ปิดอยู่ คุณยังเปิดประวัติการแจ้งเตือนได้ทุกเมื่อ
windows.notices.offline = ตอนนี้เชื่อมต่อกับ journal ของคุณไม่ได้
windows.notices.older = อัปเดต journal ของคุณเพื่ออ่านประวัติการแจ้งเตือน
windows.notices.on = เปิดอยู่ การแจ้งเตือนใหม่จะแสดงบน windows และจะล้างออกในการซิงก์ครั้งถัดไปหลังจากคุณอ่านจากที่อื่นแล้ว
windows.notices.open = เปิดประวัติการแจ้งเตือน
windows.notices.recovery = เปิดการแจ้งเตือนนั้นไม่ได้ เปิดประวัติการแจ้งเตือนเพื่อดู
windows.notices.section = การแจ้งเตือน
windows.notices.toggle = การแจ้งเตือนบนพีซีเครื่องนี้
windows.notices.unpaired = จับคู่กับ journal ก่อนเพื่ออ่านประวัติการแจ้งเตือน
windows.pill.syncinglinger = กำลังซิงก์
windows.screen.activitydegradeddetail = การรับข้อมูลกิจกรรมบนหน้าจอหยุดลงบนพีซีเครื่องนี้ ปิดกิจกรรมบนหน้าจอหากตอนนี้ยังไม่ต้องใช้
windows.screen.activityfaultdetail = การรับข้อมูลกิจกรรมบนหน้าจอหยุดลงหลังลองอีกครั้งแล้ว เริ่มการรับข้อมูลใหม่เพื่อลองอีกครั้ง
windows.screen.activityfaulttile = การรับข้อมูลกิจกรรมบนหน้าจอหยุดลง
windows.screen.faultdetail = การรับข้อมูลหน้าจอหยุดลงหลังลองอีกครั้งแล้ว เริ่มการรับข้อมูลใหม่เพื่อลองอีกครั้ง
windows.screen.faulttile = การรับข้อมูลหน้าจอหยุดลง
windows.screen.policyfaultdetail = การรับข้อมูลหน้าจอรวมถึงรายละเอียดแอป หน้าต่าง และหน้าเว็บจะหยุดลงขณะที่อ่านรายการที่เว้นไว้ไม่ได้ ให้รีเซ็ตเป็นรายการเริ่มต้น
windows.screen.policyfaulttile = อ่านรายการที่เว้นไว้ไม่ได้
windows.screen.resetexclusions = รีเซ็ตรายการที่เว้นไว้
windows.screen.resetexclusionsfailed = บันทึกรายการที่เว้นไว้ไม่ได้ ตรวจสอบพื้นที่ว่างบนพีซีเครื่องนี้ แล้วลองอีกครั้ง
windows.screen.turnoffactivity = ปิดกิจกรรมบนหน้าจอ
windows.screenshots.unreadable = อ่าน { $folder } ไม่ได้
windows.technical.listfailed = ตอนนี้อ่านรายการที่พักไว้ไม่ได้
windows.technical.onthisdevice = บนพีซีเครื่องนี้
windows.technical.quarantinenote = รายการที่บันทึกให้เสร็จหรือส่งเข้า journal ของคุณไม่ได้ รายการจะอยู่ที่นี่เว้นแต่คุณจะลบ
windows.technical.remove = ลบ
windows.technical.removeconfirm = ลบออกจากพีซีเครื่องนี้ไหม?
windows.technical.removefailed = ตอนนี้ลบรายการนี้ไม่ได้
windows.tile.menu.manage = จัดการในไทล์
windows.tile.menu.moreoptions = ตัวเลือกเพิ่มเติม
windows.tile.menu.reload = โหลดใหม่
windows.tile.menu.reloadtile = โหลดไทล์ใหม่
windows.tile.notice.busy = เปิดไทล์ไว้ใน journal ของคุณมากเกินไป ปิดไทล์ที่ไม่ได้ใช้ หรือลองอีกครั้งภายหลัง
windows.tile.notice.caption = ไทล์
windows.tile.notice.closed = ไทล์นี้ปิดลง เปิดอีกครั้งจากหน้าหลักหากยังอยู่
windows.tile.notice.gate = ไทล์ต้องใช้ Microsoft Edge WebView2 เวอร์ชันใหม่กว่าเพื่อเปิด
windows.tile.notice.offline = ตอนนี้เชื่อมต่อกับ journal ของคุณไม่ได้ เชื่อมต่อใหม่เพื่อเปิดไทล์นี้
windows.tile.notice.unpaired = เชื่อมต่อกับ journal ของคุณเพื่อเปิดไทล์นี้
windows.tile.window.title = { $name } · { $origin }
windows.tray.connectedallcaughtup = เชื่อมต่อแล้ว · ตามทันทั้งหมดแล้ว
windows.ui.syncingtoyourjournal = กำลังซิงก์ไปยัง journal ของคุณ…
windows.ui.takeoutphotos.interrupted.journalerror.title = การนำเข้าต้องตรวจสอบ
windows.ui.whatiswaiting = รายการที่รออยู่

windows.addmore.needsjournal = ต้องมี journal
windows.local.connectsubmit = เชื่อมต่อ
windows.local.doorcreate = ตั้งค่า journal
windows.local.doorhaveone = มีอยู่แล้ว
windows.local.doorhaveonesub = วางลิงก์จับคู่จาก journal ของคุณ
windows.local.pairinglink = ลิงก์จับคู่
windows.local.pasteplaceholder = วางลิงก์จับคู่
windows.ui.amountsince = { $total } ตั้งแต่ { $date }

windows.exclusions.redactedcount = { $count ->
   *[other] อีก { $display } เฟรมส่งถึง journal ของคุณโดยปิดทับหน้าต่างที่เว้นไว้เป็นสีดำ
    }

windows.folders.oncount = { $count ->
   *[other] เปิดอยู่ { $count } โฟลเดอร์
    }

windows.folders.pageprogresscount = { $count ->
   *[other] { $done } จาก { $total } รายการอยู่ใน journal ของคุณ
    }

windows.folders.pausedcount = { $count ->
   *[other] พักอยู่ { $count } โฟลเดอร์
    }

windows.folders.tileprogresscount = { $count ->
   *[other] { $folder } · { $done } จาก { $total } รายการอยู่ใน journal ของคุณ
    }

windows.folders.waitingcount = { $count ->
   *[other] รอซิงก์ { $display } รายการ
    }

windows.home.allpausedcount = { $count ->
   *[other] พักอยู่ ({ $display })
    }

windows.home.allrunningcount = { $count ->
   *[other] ทำงานเงียบ ๆ ({ $display })
    }

windows.home.pausedcount = { $count ->
   *[other] พักอยู่ { $display } แหล่ง
    }

windows.home.runningcount = { $count ->
   *[other] ทำงานเงียบ ๆ { $display } แหล่ง
    }

windows.home.runningpausedpair = { $running } · { $paused }

windows.import.tilesendingqueued = { $count ->
   *[other] { $sent } จาก { $total } · รออีก { $count } ไฟล์
    }

windows.import.waitingcount = { $count ->
   *[other] รอส่ง { $count } ไฟล์
    }

windows.pill.heldwaitingcount = { $count ->
   *[other] ยืนยันเครื่องหมาย · รอส่ง { $count } รายการ
    }

windows.pill.offlinewaitingcount = { $count ->
   *[other] ออฟไลน์ · รอส่ง { $count } รายการ
    }

windows.pill.readytoreviewcount = { $count ->
   *[other] พร้อมให้ตรวจทาน { $count } รายการ
    }

windows.pill.refusedwaitingcount = { $count ->
   *[other] จับคู่อีกครั้ง · รอส่ง { $count } รายการ
    }

windows.pill.syncingcount = { $count ->
   *[other] กำลังซิงก์ { $count } รายการ
    }

windows.pill.syncpausedwaitingcount = { $count ->
   *[other] พักการซิงก์อยู่ · รอส่ง { $count } รายการ
    }

windows.pill.waitingcount = { $count ->
   *[other] รอส่ง { $count } รายการ
    }

windows.technical.refusedcount = { $count ->
   *[other] มี { $count } รายการกำลังรอนานขึ้นก่อนลองอีกครั้ง
    }

windows.tray.connectedwaitingcount = { $count ->
   *[other] เชื่อมต่อแล้ว · รอส่ง { $count } รายการ
    }

windows.ui.deliveredcount = { $count ->
   *[other] ส่งถึงแล้ว { $count } ช่วง
    }

windows.ui.hourscount = { $count ->
   *[other] { $count } ชม.
    }

windows.ui.minutescount = { $count ->
   *[other] { $count } นาที
    }

windows.ui.notesinjournal = { $count ->
   *[other] โน้ต { $sent } จาก { $found } รายการอยู่ใน journal ของคุณ
    }

windows.ui.pausedhoursleft = { $count ->
   *[other] พักอยู่ เหลือ { $count } ชม.
    }

windows.ui.pausedhoursminutesleft = พักอยู่ เหลือ { $hours } { $minutes }

windows.ui.pausedminutesleft = { $count ->
   *[other] พักอยู่ เหลือ { $count } นาที
    }

windows.ui.pendingcount = { $count ->
   *[other] รอส่ง { $count } ช่วง
    }

windows.ui.screenshotsinjournal = { $count ->
   *[other] ภาพหน้าจอ { $done } จาก { $total } ภาพอยู่ใน journal ของคุณ
    }

windows.ui.waitingsynccount = { $count ->
   *[other] รอซิงก์ { $count } รายการ
    }

windows.folders.overlapfact.folder = ทับซ้อนกับโฟลเดอร์ { $name } ของคุณ

windows.folders.overlapfact.obsidian = ทับซ้อนกับ Obsidian vault ({ $name }) ของคุณ

windows.folders.overlapfact.screenshots = ทับซ้อนกับโฟลเดอร์ภาพหน้าจอ ({ $name }) ของคุณ

windows.folders.overlapheading.folder = โฟลเดอร์นี้ทับซ้อนกับโฟลเดอร์ { $name } ของคุณ

windows.folders.overlapheading.obsidian = โฟลเดอร์นี้ทับซ้อนกับ Obsidian vault ({ $name }) ของคุณ

windows.folders.overlapheading.screenshots = โฟลเดอร์นี้ทับซ้อนกับโฟลเดอร์ภาพหน้าจอ ({ $name }) ของคุณ

windows.folders.previewfrom = ตั้งแต่ { $date }

windows.ui.key.alt = Alt

windows.ui.key.ctrl = Ctrl

windows.ui.key.shift = Shift

windows.ui.key.space = Space

windows.ui.key.win = Win

windows.window.exitfullscreen = ออกจากโหมดเต็มหน้าจอ

windows.ui.goodlateafternoon = สวัสดีตอนบ่าย

windows.browser.reopenfailed = ลองอีกครั้งแล้ว แต่ยังอ่านหน้าเบราว์เซอร์บนพีซีเครื่องนี้ไม่ได้

windows.local.saveretrying = อุปกรณ์นี้ยังบันทึกตัวเลือกของคุณไม่ได้ ตัวเลือกนี้ยังมีผลที่นี่ และแอป solstone กำลังลองบันทึกต่อ

windows.updates.lastcheckedunknown = ไม่ทราบเวลาตรวจสอบล่าสุด

windows.folders.software.confirmaction = นำเข้าแพ็กเกจเหล่านี้

windows.folders.software.confirmbody = ไฟล์ใดก็ตามข้างในที่ตรงกับประเภทไฟล์และช่วงเวลาที่คุณเลือกจะเข้า journal ของคุณ ซึ่งอาจมีหลายพันไฟล์ และไฟล์เหล่านั้นจะยังอยู่หากคุณปิดตัวเลือกนี้ภายหลัง

windows.folders.software.confirmtitle = นำเข้าแพ็กเกจซอฟต์แวร์ไหม?

windows.folders.software.heading = แพ็กเกจซอฟต์แวร์

windows.folders.software.leftout = แพ็กเกจซอฟต์แวร์ที่เว้นไว้

windows.folders.software.offnote = ชุดเครื่องมือ ไลบรารีโค้ด และผลลัพธ์จากการบิลด์มักไม่ใช่งานของคุณเอง จึงจะเว้นไว้หากคุณไม่เปิดตัวเลือกนี้

windows.folders.software.onnote = ชุดเครื่องมือ ไลบรารีโค้ด และผลลัพธ์จากการบิลด์จะเข้ามาด้วย แต่เฉพาะที่ตรงกับประเภทไฟล์และช่วงเวลาที่คุณเลือก

windows.folders.software.showall = แสดงทั้งหมด { $count } รายการ

windows.folders.software.staysnote = สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่

windows.folders.software.toggle = นำเข้าแพ็กเกจซอฟต์แวร์

windows.local.home = มอบบ้านให้ความทรงจำของคุณ

windows.local.homeconnected = เชื่อมต่อ journal ของคุณแล้ว

windows.local.homefilling = ความทรงจำของคุณกำลังเข้าสู่ journal

windows.local.homeinvite = เปิดแหล่งข้อมูลได้ทุกเมื่อ ข้อมูลที่เข้ามาจะรออยู่บนอุปกรณ์นี้จนกว่าคุณจะเชื่อมต่อกับ journal ของคุณ

windows.local.homeleft = { $count ->
       *[other] ยังรอเข้า journal อีก { $display } รายการ
    }

windows.local.homewaiting = { $count ->
       *[other] ความทรงจำ { $display } รายการกำลังรอ journal ของคุณ
    }

windows.local.homewaitingline = เมื่อเชื่อมต่อกับ journal ของคุณแล้ว ข้อมูลที่รออยู่จะเข้าสู่ journal

windows.reopen.again = ลองเปิดหน้านี้อีกครั้ง

windows.reopen.check = ตรวจสอบว่า journal ของคุณทำงานอยู่ หากอยู่บนคอมพิวเตอร์เครื่องอื่น ให้ตรวจสอบว่าคอมพิวเตอร์ทั้งสองเครื่องออนไลน์อยู่

windows.reopen.closed = หน้านี้ปิดอีกครั้งก่อนที่จะเปิดขึ้นมาใหม่ได้

windows.reopen.hide = ซ่อนรายละเอียด

windows.reopen.page = เปิดหน้านี้ไม่ได้

windows.reopen.preview = windows แสดงตัวอย่างใหม่ของหน้านี้ไม่ได้

windows.reopen.timeout = หน้านี้ไม่ตอบสนองทันเวลา

windows.reopen.unverified = หน้านี้ยืนยันความพร้อมในการแสดงผลไม่ได้

windows.ui.nothingwaitingtosync = ไม่มีรายการรอซิงก์

windows.glow.guide.desktop.body.micdenied = ปิดสิทธิ์เข้าถึงไมโครโฟนอยู่ glow จึงเปิดในโหมดพิมพ์ สิ่งที่คุณพิมพ์จะเข้า journal ของคุณโดยตรง
