windows.about.app = aplikasi windows

windows.about.dayago = { $count ->
   *[other] { $count } hari yang lalu
}

windows.about.hourago = { $count ->
   *[other] { $count } jam yang lalu
}

windows.about.journal = jurnal

windows.about.justnow = baru saja

windows.about.lastseen = { $line } · terakhir terlihat { $age }

windows.about.line0 = { $label } { $version }

windows.about.line1 = { $label } { $version } ({ $build })

windows.about.line2 = { $label } { $version } · { $platform }

windows.about.line3 = { $label } { $version } ({ $build }) · { $platform }

windows.about.line4 = { $label } { $version } · { $arch }

windows.about.line5 = { $label } { $version } ({ $build }) · { $arch }

windows.about.line6 = { $label } { $version } · { $platform } · { $arch }

windows.about.line7 = { $label } { $version } ({ $build }) · { $platform } · { $arch }

windows.about.minuteago = { $count ->
   *[other] { $count } menit yang lalu
}

windows.about.unknown = versi jurnal tidak diketahui

windows.addmore.browseall = jelajahi semua pengimpor di jurnal Anda

windows.addmore.browsealldesc = aplikasi catatan harian, blog, obrolan AI, catatan, dan data tubuh

windows.addmore.choosefiles = pilih file di PC ini

windows.addmore.choosefilesdesc = PDF, audio, gambar, atau ekspor aplikasi

windows.addmore.devicesunavailable = tidak dapat memuat perangkat Anda lainnya yang menggunakan sumber ini saat ini.

windows.addmore.empty = tidak ada yang cocok dengan "{ $query }".

windows.addmore.guide = panduan

windows.addmore.includesfamily = mencakup { $member }

windows.addmore.loadingnote = memeriksa jurnal Anda…

windows.addmore.localaudiodesc = mikrofon dan suara komputer

windows.addmore.localbrowsersdesc = halaman di situs yang Anda izinkan di browser Anda

windows.addmore.localclaudecodedesc = apa yang Anda ketik di Claude Code, balasan sebelumnya, dan balasan terakhir setiap sesi

windows.addmore.localcodexdesc = apa yang Anda ketik di Codex, balasan sebelumnya, dan balasan terakhir setiap sesi

windows.addmore.localfoldersdesc = catatan, dokumen, dan gambar dari folder yang dipilih

windows.addmore.localobsidiandesc = catatan Markdown dari vault lokal

windows.addmore.localscreendesc = aktivitas layar dan aplikasi

windows.addmore.localscreenshotsdesc = tangkapan layar yang disimpan di PC ini

windows.addmore.needsjournal = perlu jurnal

windows.addmore.offlinenote = tidak dapat terhubung ke jurnal Anda saat ini. sumber di PC ini dan impor file tetap berfungsi.

windows.addmore.openfailed = tidak dapat membuka jurnal Anda saat ini. coba lagi.

windows.addmore.openimports = buka impor di jurnal Anda

windows.addmore.opensources = buka sumber di jurnal Anda

windows.addmore.refusednote = jurnal Anda tidak lagi menerima PC ini. pasangkan PC ini lagi untuk melihat sumber yang terhubung ke jurnal itu, pengimpor aplikasi, dan sumber di perangkat Anda yang lain.

windows.addmore.searcharia = cari sumber, aplikasi, dan impor

windows.addmore.searchclear = bersihkan pencarian

windows.addmore.searchplaceholder = cari sumber, aplikasi, atau ekspor

windows.addmore.sectionimports = impor dari aplikasi lain

windows.addmore.sectionlocal = di PC ini

windows.addmore.sectionlocalactive = sudah di PC ini

windows.addmore.sectionotherdevices = tersedia di perangkat Anda yang lain

windows.addmore.sectionsyncs = hubungkan ke jurnal Anda

windows.addmore.setup = siapkan

windows.addmore.unpairednote = hubungkan jurnal untuk melihat sumber yang terhubung ke jurnal itu, pengimpor aplikasi, dan sumber di perangkat Anda yang lain.

windows.addmore.unsupportednote = perbarui jurnal Anda untuk menjelajahi sumber dan pengimpor jurnal di sini.

windows.addmore.usedon = digunakan di { $devices }

windows.agents.automationwarning = gunakan ini hanya untuk sesi tempat Anda mengetik sendiri. hindari jika alat lain mengendalikan atau membungkus { $agent } di sini, karena input otomatis terlihat sama seperti input Anda.

windows.agents.checking = memeriksa sesi…

windows.agents.checkingdetail = memeriksa sesi { $agent } Anda…

windows.agents.choicehelper = dengan "biarkan aktif", riwayat yang sudah ada masuk ke jurnal Anda dan sumber tetap aktif untuk sesi baru. dengan "impor sekali", Anda memasukkan riwayat yang sudah ada sekali dan sumber tetap nonaktif.

windows.agents.claudecodebreath = aplikasi solstone menerima apa yang Anda ketik di Claude Code beserta balasan sebelumnya, dan balasan terakhir setiap sesi setelah tidak ada aktivitas di sesi itu selama 30 menit. semuanya masuk ke jurnal Anda. output alat serta sesi non-interaktif atau SDK tidak disertakan. prompt yang lebih lama daripada transkrip yang disimpan Claude Code masuk tanpa balasan.

windows.agents.codexbreath = aplikasi solstone menerima apa yang Anda ketik di Codex beserta balasan sebelumnya, dan balasan terakhir setiap sesi setelah tidak ada aktivitas di sesi itu selama 30 menit. semuanya masuk ke jurnal Anda. output alat serta sesi non-interaktif atau SDK tidak disertakan.

windows.agents.importing = mengimpor riwayat…

windows.agents.importingdetail = mengimpor riwayat { $agent } Anda…

windows.agents.importonce = impor sekali

windows.agents.keepon = biarkan aktif

windows.agents.paused = dijeda selama aplikasi solstone dijeda.

windows.agents.staysinjournal = yang sudah ada di jurnal Anda tetap ada jika Anda menonaktifkan ini.

windows.agents.trouble = ada masalah dengan sesi { $agent } Anda. pastikan log sesi { $agent } Anda dapat dibaca serta jurnal Anda dapat dijangkau dan terkini, lalu coba lagi.

windows.agents.troublesub = tidak dapat selesai

windows.agents.turnoff = nonaktifkan

windows.agents.waiting = { $count ->
   *[other] { $display } menunggu sinkronisasi
}

windows.audio.enablemics = aktifkan kembali mikrofon

windows.audio.micfaultdetail = penerimaan mikrofon berhenti setelah percobaan ulang. periksa koneksi mikrofon, lalu mulai ulang penerimaan.

windows.audio.micfaulttile = penerimaan mikrofon berhenti.

windows.audio.micsdisabled = semua mikrofon dinonaktifkan.

windows.audio.soundfaultdetail = penerimaan suara komputer berhenti setelah percobaan ulang. periksa keluaran suara, lalu mulai ulang penerimaan.

windows.audio.soundfaulttile = penerimaan suara komputer berhenti.

windows.browser.discarded = dibuang

windows.browser.storagefailed = tidak dapat membaca halaman browser di PC ini. tidak ada yang dihapus.

windows.dashboardlock.heading = kunci dasbor

windows.dashboardlock.locked = dasbor jurnal Anda terkunci

windows.dashboardlock.on = aktif untuk jendela jurnal di aplikasi solstone di PC ini. halaman yang dibuka di browser hanya terkunci jika Anda juga mengatur PIN jurnal.

windows.dashboardlock.options = buka pengaturan perangkat

windows.dashboardlock.paused = kunci dasbor aktif, tetapi Windows Hello belum disiapkan saat ini, sehingga aplikasi ini tidak dapat mengunci dasbor Anda. PIN jurnal Anda tetap menguncinya jika Anda mengaturnya. siapkan Windows Hello di Pengaturan, di bagian Opsi masuk, atau nonaktifkan kunci dasbor di sini.

windows.dashboardlock.pausedunavailable = kunci dasbor aktif, tetapi buka kunci perangkat tidak tersedia di PC ini saat ini, sehingga aplikasi ini tidak dapat mengunci dasbor Anda. PIN jurnal tetap menguncinya. atur PIN di pengaturan jurnal Anda jika belum, atau nonaktifkan kunci dasbor di sini.

windows.dashboardlock.pin = gunakan PIN jurnal saja

windows.dashboardlock.reason = buka kunci dasbor jurnal Anda

windows.dashboardlock.retry = pembukaan kunci tidak selesai. coba lagi.

windows.dashboardlock.setup = siapkan Windows Hello di Opsi masuk Windows untuk menggunakan buka kunci perangkat di sini. Anda juga dapat mengatur PIN jurnal di pengaturan jurnal Anda.

windows.dashboardlock.toggle = buka kunci dengan Windows Hello

windows.dashboardlock.turnoff = nonaktifkan kunci dasbor

windows.dashboardlock.unavailable = Windows Hello tidak tersedia di PC ini. untuk mengunci dasbor Anda, atur PIN jurnal di pengaturan jurnal Anda.

windows.desktop.shared.about.journalunknown = versi jurnal tidak diketahui

windows.desktop.shared.about.opensourcelocalfirst = sumber terbuka, mengutamakan lokal.

windows.desktop.shared.about.pendingsettingstab = jurnal

windows.desktop.shared.about.setupwelcomebody1 = aplikasi solstone menerima apa yang Anda bagikan dengannya, dan semuanya masuk ke jurnal Anda.

windows.desktop.shared.about.textcontent = salin

windows.desktop.shared.about.textcontent2 = tidak dapat menyalin. pilih teks lalu salin.

windows.desktop.shared.app.aboutsolstone = tentang solstone

windows.desktop.shared.app.emptytext = belum ada

windows.desktop.shared.app.frontendorigin = pengaturan

windows.desktop.shared.app.justnow = baru saja

windows.desktop.shared.app.microphonemodeoff = nonaktif

windows.desktop.shared.app.notpaired = belum dipasangkan

windows.desktop.shared.app.offlinetitle = tidak dapat terhubung ke jurnal Anda

windows.desktop.shared.app.settingsdiagnosticson = aktif

windows.desktop.shared.app.sourcestitle = sumber

windows.desktop.shared.copy.audiosourcesystem = suara sistem

windows.desktop.shared.copy.checkagain = periksa lagi

windows.desktop.shared.copy.choosedevice = pilih perangkat

windows.desktop.shared.copy.decidingtitle = menyimpan pilihan Anda

windows.desktop.shared.copy.decisionrefusedbody = jurnal Anda tidak dapat menerapkan pilihan ini. koneksi Anda saat ini tetap berfungsi.

windows.desktop.shared.copy.decisionrefusedtitle = pilihan perlu perhatian

windows.desktop.shared.copy.decisionunknownbody = jurnal Anda belum mengonfirmasi hasilnya.

windows.desktop.shared.copy.decisionunknowntitle = memeriksa pilihan Anda

windows.desktop.shared.copy.deferchoice = jangan sekarang

windows.desktop.shared.copy.journalmarkconfirmbutton = ya, ini jurnal saya

windows.desktop.shared.copy.journalmarkconfirmquestion = cocok dengan jurnal Anda?

windows.desktop.shared.copy.journalmarkmismatchbutton = itu tidak cocok

windows.desktop.shared.copy.journalmarkunverifiedcancelbutton = batalkan pemasangan

windows.desktop.shared.copy.journalmarkunverifiedcontinuebutton = tetap lanjutkan

windows.desktop.shared.copy.journalmarkunverifiedtitle = tidak dapat memverifikasi

windows.desktop.shared.copy.keepboth = pertahankan keduanya

windows.desktop.shared.copy.listunavailablebody = tidak dapat memuat perangkat di jurnal Anda. coba lagi saat jurnal Anda dapat dijangkau.

windows.desktop.shared.copy.listunavailabletitle = perangkat tidak tersedia

windows.desktop.shared.copy.offlinebody = apa pun yang menunggu dikirim tetap ada di PC ini. coba lagi saat jurnal Anda dapat dijangkau.

windows.desktop.shared.copy.pickerempty = tidak ada perangkat lain yang dipasangkan

windows.desktop.shared.copy.replaceconfirmbody = PC ini mengambil alih nama dan riwayat perangkat yang dipilih di jurnal Anda. perangkat yang dipilih akan kehilangan akses ke jurnal Anda.

windows.desktop.shared.copy.replaceconfirmtitle = ganti "{ $selecteddevicelabel }"?

windows.desktop.shared.copy.replaceconfirmtitlefallback = ganti perangkat yang dipilih?

windows.desktop.shared.copy.replacedevice = ganti perangkat

windows.desktop.shared.copy.replaceofferbody = Anda dapat mempertahankan keduanya, atau memilih perangkat yang akan digantikan oleh perangkat ini.

windows.desktop.shared.copy.replaceoffertitle = apakah ini menggantikan salah satu perangkat Anda?

windows.desktop.shared.copy.settingsjournalopen = buka jurnal

windows.desktop.shared.copy.settingslogexportsave = simpan salinan…

windows.desktop.shared.copy.settingslogexporttitle = log terbaru

windows.desktop.shared.copy.settingstabattentiona11y = perlu perhatian

windows.desktop.shared.copy.settingstabupdatesdonea11y = solstone sudah versi terbaru

windows.desktop.shared.copy.setupapplabel = aplikasi solstone

windows.desktop.shared.copy.setupback = kembali

windows.desktop.shared.copy.setupconnectedtoyourjournal = terhubung ke jurnal Anda

windows.desktop.shared.copy.setupcontinue = lanjutkan

windows.desktop.shared.copy.setupjournalcardheading = jurnal Anda

windows.desktop.shared.copy.setupmicrophoneheadline = bagikan percakapan Anda

windows.desktop.shared.copy.setupopenyourjournal = buka jurnal Anda

windows.desktop.shared.copy.setupscreenframecaption = layar Anda, sesaat lalu

windows.desktop.shared.copy.setupwelcomebody2 = jurnal Anda selalu pribadi, hanya milik Anda.

windows.desktop.shared.copy.setupwindowtitle = siapkan solstone

windows.desktop.shared.copy.sourcesbrowserconnectednow = aktif

windows.desktop.shared.copy.sourcesbrowserdiscard = buang halaman yang tidak dapat masuk ke jurnal

windows.desktop.shared.copy.sourcesbrowserdiscardcommit = buang halaman

windows.desktop.shared.copy.sourcesbrowserdiscardconfirm = halaman browser yang tidak dapat masuk ke jurnal Anda, bahkan saat jurnal terhubung, akan dihapus dari PC ini.

windows.desktop.shared.copy.sourcesbrowserheld = saat ini halaman browser baru tidak diterima.

windows.desktop.shared.copy.sourcesbrowserpages = halaman browser

windows.desktop.shared.copy.storageunavailablebody = PC ini tidak dapat membaca koneksi yang tersimpan. apa pun yang menunggu dikirim tidak dihapus.

windows.desktop.shared.copy.storageunavailabletitle = koneksi tersimpan tidak tersedia

windows.desktop.shared.copy.targetmissingbody = perangkat itu tidak lagi tercantum di jurnal Anda. pilih perangkat lain, atau pertahankan keduanya.

windows.desktop.shared.copy.targetmissingtitle = perangkat tidak lagi tersedia

windows.desktop.shared.copy.technicaldetails = detail teknis

windows.desktop.shared.copy.text = { $value } · { $value2 }

windows.desktop.shared.copy.tryagain = coba lagi

windows.desktop.shared.settings.add = tambahkan

windows.desktop.shared.settings.excludedapps = aplikasi yang dikecualikan

windows.desktop.shared.settings.gethelp = dapatkan bantuan

windows.desktop.shared.settings.help = bantuan

windows.desktop.shared.settings.reportaproblem = laporkan masalah

windows.desktop.shared.settings.textcontent = coba lagi

windows.desktop.shared.settings.updates = pembaruan

windows.desktop.shared.settings.windowtitles = judul jendela

windows.desktop.shared.setup.cancel = batal

windows.desktop.shared.setup.pair = pasangkan

windows.desktop.shared.setup.startatlogin = buka saat masuk

windows.desktop.shared.setup.wizardpausefailure = jeda

windows.desktop.shared.setup.wizardpausefailure2 = lanjutkan

windows.desktop.shared.updates.automaticupdates = pembaruan otomatis

windows.desktop.shared.updates.checkforupdatesautomatically = periksa pembaruan secara otomatis

windows.desktop.shared.updates.checknow = periksa sekarang

windows.desktop.shared.updates.dismiss = tutup

windows.desktop.shared.updates.download = unduh

windows.desktop.shared.updates.downloadupdatesinthebackground = unduh pembaruan di latar belakang

windows.desktop.shared.updates.everyday = setiap hari

windows.desktop.shared.updates.everymonth = setiap bulan

windows.desktop.shared.updates.everyweek = setiap minggu

windows.desktop.shared.updates.howoften = seberapa sering

windows.desktop.shared.updates.nevercheckedforupdates = belum pernah memeriksa pembaruan

windows.desktop.shared.updates.textcontent = baca catatan lengkap secara online

windows.desktop.shared.updates.whatsnew = yang baru

windows.exclusions.activity = { $count ->
   *[other] { $display } gambar layar tidak dimasukkan ke jurnal Anda pada sesi ini
}

windows.exclusions.redactedcount = { $count ->
   *[other] { $display } lainnya masuk ke jurnal Anda dengan jendela yang dikecualikan dihitamkan
}

windows.export.savingfromjournal = menyimpan salinan dari jurnal Anda.

windows.folders.addfolder = tambahkan folder

windows.folders.addfolderplus = + tambahkan folder

windows.folders.allfolders = semua folder

windows.folders.alreadyadded = { $folder } sudah ditambahkan.

windows.folders.back = folder

windows.folders.backfillstatus = hari-hari sebelumnya diproses setelah hari-hari terakhir. ikuti progresnya di status pada jurnal Anda.

windows.folders.bringinmany = masukkan { $count } item

windows.folders.bringinolder = masukkan file lama

windows.folders.bringinone = masukkan 1 item

windows.folders.cantreadmany = tidak dapat membaca { $count } file.

windows.folders.cantreadone = tidak dapat membaca 1 file.

windows.folders.checkingfolder = memeriksa folder ini…

windows.folders.chooseatleastone = pilih setidaknya satu jenis untuk dimasukkan.

windows.folders.cloud.confirmaction = unduh file khusus online

windows.folders.cloud.confirmbody = mengaktifkan ini mengunduh file yang isinya dapat masuk agar dapat dimasukkan ke jurnal Anda. setelah file masuk ke jurnal Anda, aplikasi solstone meminta windows mengosongkan ruang dari salinan yang diunduh jika tidak berubah. file yang sudah Anda miliki atau pilih untuk disimpan di PC ini tetap berada di tempatnya, dan unduhan dijeda pada koneksi terukur dan saat penghemat baterai aktif.

windows.folders.cloud.confirmsize = sekitar { $size } untuk diunduh.

windows.folders.cloud.confirmtitle = unduh file khusus online?

windows.folders.cloud.downloadingmany = { $count } file khusus online menunggu diunduh.

windows.folders.cloud.downloadingone = 1 file khusus online menunggu diunduh.

windows.folders.cloud.heading = file khusus online

windows.folders.cloud.offnote = file khusus online tetap berada di cloud sampai Anda membukanya di PC ini atau mengaktifkan ini. file yang masuk hanya sebagai detail berdasarkan jenis atau ukuran tetap masuk tanpa diunduh.

windows.folders.cloud.onnote = hanya file yang isinya dapat masuk yang diunduh. setelah file masuk ke jurnal Anda, aplikasi solstone meminta windows mengosongkan ruang dari salinan yang diunduh jika tidak berubah. unduhan dijeda pada koneksi terukur dan saat penghemat baterai aktif.

windows.folders.cloud.pausedbatterymany = { $count } file khusus online menunggu. unduhan dijeda saat penghemat baterai aktif.

windows.folders.cloud.pausedbatteryone = 1 file khusus online menunggu. unduhan dijeda saat penghemat baterai aktif.

windows.folders.cloud.pausedmeteredmany = { $count } file khusus online menunggu. unduhan dijeda pada koneksi terukur.

windows.folders.cloud.pausedmeteredone = 1 file khusus online menunggu. unduhan dijeda pada koneksi terukur.

windows.folders.cloud.pausedofflinemany = { $count } file khusus online menunggu sampai PC ini online dan terhubung ke jurnal Anda.

windows.folders.cloud.pausedofflineone = 1 file khusus online menunggu sampai PC ini online dan terhubung ke jurnal Anda.

windows.folders.cloud.previewoffmany = { $count } file lain berstatus khusus online ({ $size }) dan tidak akan masuk kecuali Anda membukanya di PC ini atau mengizinkan unduhan.

windows.folders.cloud.previewoffone = 1 file lain berstatus khusus online ({ $size }) dan tidak akan masuk kecuali Anda membukanya di PC ini atau mengizinkan unduhan.

windows.folders.cloud.previewonmany = { $count } di antaranya diunduh ke PC ini dulu ({ $size }).

windows.folders.cloud.previewonone = 1 di antaranya diunduh ke PC ini dulu ({ $size }).

windows.folders.cloud.toggle = unduh file khusus online

windows.folders.cloud.waitingoffmany = { $count } file berstatus khusus online, jadi belum dapat masuk.

windows.folders.cloud.waitingoffone = 1 file berstatus khusus online, jadi belum dapat masuk.

windows.folders.estdaysmany = { $count } hari

windows.folders.estdaysone = 1 hari

windows.folders.estgloss = file yang diubah dalam rentang 5 menit berbagi satu segmen. file yang masuk hanya sebagai detail tidak memerlukan pemikiran.

windows.folders.estheading = perkiraan pekerjaan di jurnal Anda

windows.folders.estoffline = perkiraan jurnal tidak tersedia saat jurnal Anda offline. Anda tetap dapat mengonfirmasi dan file akan menunggu di PC ini.

windows.folders.estsegmentsmany = ~{ $count } segmen

windows.folders.estsegmentsone = ~1 segmen

windows.folders.estthoughtsmany = ~{ $count } pemikiran

windows.folders.estthoughtsone = ~1 pemikiran

windows.folders.estunpaired = hubungkan jurnal untuk melihat perkiraan. Anda tetap dapat mengonfirmasi dan file akan menunggu di PC ini.

windows.folders.estvalues = { $segments } · { $days } · { $thoughts }

windows.folders.facetheading = faset (opsional)

windows.folders.facethelpactive = segmen baru dari folder ini masuk ke { $facet }.

windows.folders.facethelpnone = pilih faset untuk menambahkannya ke segmen dari folder ini ke depannya.

windows.folders.facethelpsetup = segmen yang dimasukkan dari folder ini masuk ke { $facet }.

windows.folders.facetjournalupdate = perbarui jurnal Anda untuk memilih faset.

windows.folders.facetnone = tidak ada

windows.folders.facetoffline = tidak dapat memuat faset dari jurnal Anda.

windows.folders.facetunpaired = hubungkan jurnal untuk memilih faset.

windows.folders.fallbackmany = isi { $count } file tidak dapat ditambahkan, jadi hanya detailnya yang masuk.

windows.folders.fallbackone = isi 1 file tidak dapat ditambahkan, jadi hanya detailnya yang masuk.

windows.folders.finishsetup = selesaikan penyiapan { $folder }.

windows.folders.folderlabel = folder

windows.folders.frombefore = dari sebelum hari ini

windows.folders.intro = selama sumber ini aktif, aplikasi solstone menerima perubahan dari folder yang Anda pilih dan menambahkannya ke jurnal Anda dalam segmen lima menit.

windows.folders.journalupdate = menunggu pembaruan jurnal. perubahan menunggu di PC ini.

windows.folders.kind.documents = dokumen

windows.folders.kind.documents.desc = file seperti PDF dan dokumen teks yang lebih panjang. revisi masuk setelah satu jam tanpa perubahan pada isi dokumen.

windows.folders.kind.notes = catatan

windows.folders.kind.notes.desc = catatan Markdown dan teks. perubahan masuk saat Anda mengeditnya.

windows.folders.kind.other = file lain (hanya nama dan detail)

windows.folders.kind.other.desc = penginstal, audio, video, dan file lainnya. hanya nama, ukuran, dan detail file yang masuk, tidak pernah isi file.

windows.folders.kind.photos = foto

windows.folders.kind.photos.desc = foto dan gambar lainnya.

windows.folders.kind.screenshots = tangkapan layar

windows.folders.kind.screenshots.desc = tangkapan layar yang disimpan di folder ini.

windows.folders.kind.transcripts = transkrip

windows.folders.kind.transcripts.desc = subtitel dan transkrip yang disimpan.

windows.folders.kindsgoingforward = perubahan pada jenis ini berlaku ke depannya. yang sudah ada di jurnal Anda tetap ada.

windows.folders.many = { $count } folder

windows.folders.missing = { $folder } sudah tidak ada di PC ini.

windows.folders.needattentionmany = { $count } folder perlu perhatian

windows.folders.norepeat = item yang sudah ada di jurnal Anda tidak dimasukkan lagi.

windows.folders.nothinguntilconfirm = tidak ada dari folder ini yang masuk sampai Anda mengonfirmasi.

windows.folders.off = folder ini nonaktif. yang sudah ada di jurnal Anda tetap ada.

windows.folders.oncount = { $count ->
   *[other] { $count } aktif
}

windows.folders.oneintro = selama sumber ini aktif, aplikasi solstone menerima perubahan dari { $folder } dan menambahkannya ke jurnal Anda dalam segmen lima menit.

windows.folders.openfolder = buka { $folder }

windows.folders.otheroff = hanya jenis yang Anda pilih yang masuk. jika jurnal Anda tidak dapat membaca salah satu file itu, jurnal tetap menerima detail file tersebut.

windows.folders.otheron = dengan file lain aktif, jenis yang Anda nonaktifkan dan file di atas 64 MB masuk hanya sebagai nama dan detail.

windows.folders.overlapbody = file di kedua tempat mungkin masuk ke jurnal Anda dua kali. Anda dapat memilih folder lain atau tetap menggunakan folder ini.

windows.folders.overlapchoose = pilih folder lain

windows.folders.overlapfact.folder = tumpang tindih dengan folder { $name } Anda.

windows.folders.overlapfact.obsidian = tumpang tindih dengan vault Obsidian Anda ({ $name }).

windows.folders.overlapfact.screenshots = tumpang tindih dengan folder tangkapan layar Anda ({ $name }).

windows.folders.overlapheading.folder = folder ini tumpang tindih dengan folder { $name } Anda.

windows.folders.overlapheading.obsidian = folder ini tumpang tindih dengan vault Obsidian Anda ({ $name }).

windows.folders.overlapheading.screenshots = folder ini tumpang tindih dengan folder tangkapan layar Anda ({ $name }).

windows.folders.overlapoverride = tetap gunakan folder ini

windows.folders.pageprogresscount = { $count ->
   *[other] { $done } dari { $total } item di jurnal Anda
}

windows.folders.pausedcomputer = perubahan menunggu di PC ini.

windows.folders.pausedcount = { $count ->
   *[other] { $count } dijeda
}

windows.folders.pausedfolder = Anda menjeda sinkronisasi untuk folder ini. perubahan menunggu di PC ini sampai Anda melanjutkannya.

windows.folders.pauselabel = jeda sinkronisasi

windows.folders.photos.chooseinjournal = pilih apa yang masuk

windows.folders.photos.chooseolderinjournal = pilih foto lama di jurnal Anda

windows.folders.photos.exportgeneric = ini terlihat seperti ekspor foto. buka jurnal Anda untuk detailnya.

windows.folders.photos.exporttakeout = ini terlihat seperti ekspor Google Takeout. buka jurnal Anda untuk detailnya.

windows.folders.photos.futureonlynote = berlaku untuk foto baru yang ditambahkan ke depannya. foto lama tetap seperti semula kecuali Anda memindainya untuk dipilih di jurnal Anda.

windows.folders.photos.heading = foto di folder ini

windows.folders.photos.interpretation = jenis folder ini

windows.folders.photos.interpretationnote = koleksi foto pribadi memungkinkan jurnal Anda memilih dari foto bertanggal di folder ini. folder campuran tidak menyertakan foto kecuali foto itu bertanggal dan memiliki peringkat positif, keterangan, atau kata kunci, atau Anda menyertakannya di jurnal Anda.

windows.folders.photos.keeporiginals = simpan file foto asli

windows.folders.photos.keeporiginalsnote = salinan kecil dari foto yang dipilih masuk secara default. mengaktifkan opsi ini menyimpan file asli (maksimal 64 MB dalam format yang didukung) ke depannya untuk foto yang baru dipilih. foto yang sudah ada di jurnal Anda tetap seperti semula.

windows.folders.photos.mixed = folder campuran

windows.folders.photos.openjournal = buka di jurnal Anda

windows.folders.photos.personal = koleksi foto pribadi

windows.folders.photos.scanolder = pindai foto lama

windows.folders.photos.setupintro = aplikasi solstone memindai detail foto terlebih dahulu agar jurnal Anda dapat menghitung apa yang ada di sini. foto baru yang cocok masuk ke depannya, dan foto lama tetap seperti adanya sampai Anda memilih seberapa jauh ke belakang di jurnal Anda.

windows.folders.photos.spanactivityonly = rentang ini mencakup semua hal lain di folder ini. foto lama tetap seperti semula.

windows.folders.photos.status = { $count ->
   *[other] { $inJournal } dari { $selected } foto yang dipilih di jurnal Anda
}

windows.folders.photos.statuschoose = pemindaian selesai. buka jurnal Anda untuk melihat jumlah dan memilih apa yang masuk.

windows.folders.photos.statusinjournal = { $count ->
   *[other] { $display } foto di jurnal Anda
}

windows.folders.photos.statusnewonlyolder = menunggu foto baru. buka jurnal Anda untuk melihat jumlah dan memilih foto lama.

windows.folders.photos.statusnone = belum ada foto yang dipilih.

windows.folders.photos.statusolderscanned = foto lama sudah dipindai. buka jurnal Anda untuk melihat jumlah dan memilih seberapa jauh ke belakang.

windows.folders.photos.statusoriginals = { $count ->
   *[other] { $display } file asli dipilih
}

windows.folders.photos.statuspaused = pemilihan foto dijeda. tidak ada foto yang masuk.

windows.folders.photos.statusscanning = memindai detail foto… tidak ada foto yang masuk selama pemindaian.

windows.folders.photos.statusscanpaused = pemindaian foto dijeda. lanjutkan untuk menyelesaikan pemindaian detail.

windows.folders.photos.statusundated = { $count ->
   *[other] { $display } foto tanpa tanggal pengambilan. tinjau di jurnal Anda.
}

windows.folders.photos.statuswaitingnew = menunggu foto baru.

windows.folders.photos.unavailablecount = { $count ->
   *[other] { $display } foto tidak tersedia
}

windows.folders.photos.useselection = pilih foto bersama jurnal Anda

windows.folders.photos.useselectionoff = foto yang sudah ada tetap seperti semula. mengaktifkan ini hanya berlaku untuk foto baru yang ditambahkan ke depannya.

windows.folders.photos.useselectionon = aplikasi solstone membaca detail foto agar jurnal Anda dapat memilih foto mana yang akan dimasukkan sebelum aplikasi membaca file lengkapnya.

windows.folders.photos.waitingdevice = { $count ->
   *[other] { $display } foto menunggu di PC ini
}

windows.folders.pickertitle = pilih folder

windows.folders.preview = pratinjau

windows.folders.previewboth = { $content } · { $meta }

windows.folders.previewcontentone = 1 file dengan isi ({ $size })

windows.folders.previewcontentonly = { $content } file dengan isi ({ $size })

windows.folders.previewcount = { $count } item

windows.folders.previewcountone = 1 item

windows.folders.previewfailed = tidak dapat membaca folder ini untuk menghitung isinya.

windows.folders.previewfrom = mulai { $date }

windows.folders.previewmetaone = 1 file lain (hanya detail)

windows.folders.previewmetaonly = { $meta } file lain (hanya detail)

windows.folders.previewspan = { $count } item · { $start } hingga { $end }

windows.folders.previewspanone = 1 item · { $start } hingga { $end }

windows.folders.previewzero = 0 item yang sudah ada dipilih

windows.folders.refused = aplikasi solstone tidak dapat membuka folder ini. pilih folder lain.

windows.folders.remove = keluarkan folder

windows.folders.removebody = tidak ada lagi dari folder ini yang akan masuk ke jurnal Anda. yang sudah ada di jurnal Anda tetap ada, dan tidak ada yang berubah di { $folder }.

windows.folders.removeheading = keluarkan { $folder } dari aplikasi solstone?

windows.folders.resumelabel = lanjutkan sinkronisasi

windows.folders.scopenote = termasuk subfolder. unduhan yang belum selesai menunggu sampai selesai; file tersembunyi dilewati.

windows.folders.spanall = semuanya

windows.folders.spannothing = tidak ada dari sebelum hari ini

windows.folders.spansixmonths = 6 bulan terakhir

windows.folders.spanthirty = 30 hari terakhir

windows.folders.spanyear = setahun terakhir

windows.folders.startfromtoday = mulai dari hari ini

windows.folders.stays = yang sudah ada di jurnal Anda tetap ada jika Anda menghapus file dari folder, menjeda, atau menonaktifkan ini.

windows.folders.tileprogresscount = { $count ->
   *[other] { $folder } · { $done } dari { $total } di jurnal Anda
}

windows.folders.tiletitle = folder

windows.folders.two = { $first }, { $second }

windows.folders.unpaired = perubahan menunggu di PC ini sampai Anda menghubungkan jurnal.

windows.folders.unreadable = tidak dapat membaca { $folder }.

windows.folders.waitingcount = { $count ->
   *[other] { $display } menunggu sinkronisasi
}

windows.folders.whatcomesin = yang masuk

windows.glow.close.a11y = tutup glow

windows.glow.editor.placeholder.a11y = pikiran yang diketik

windows.glow.guide.desktop.body = dalam mode suara, mikrofon Anda aktif, dan apa yang Anda bagikan langsung masuk ke jurnal Anda. glow juga mengajarkan jurnal Anda mengenali suara Anda sendiri.

windows.glow.guide.desktop.cta = mengerti

windows.glow.guide.desktop.title = cara kerja glow

windows.glow.guide.footer.desktop = mengetik membisukan mikrofon. beralih ke aplikasi lain, meminimalkan jendela, atau mengunci layar juga mengakhiri glow.

windows.glow.guide.footer.shortcuts.desktop = Anda juga dapat mengatur pintasan keyboard di pengaturan glow untuk membuka glow dari mana saja.

windows.glow.guide.motion.pause.a11y = jeda animasi

windows.glow.guide.motion.play.a11y = putar animasi

windows.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W, atau arahkan kursor ke × kanan atas

windows.glow.guide.tile.finish.title = selesai

windows.glow.guide.tile.open.caption.windows = Ctrl+G di aplikasi · area notifikasi

windows.glow.guide.tile.open.title = buka glow

windows.glow.guide.tile.type.caption.desktop = klik bagian tengah atau mulai mengetik

windows.glow.guide.tile.type.title = ketik saja

windows.glow.guide.tile.voice.caption.winlinux = klik tepi atau Ctrl+Shift+M

windows.glow.guide.tile.voice.title = kembali ke suara

windows.glow.menu.item = buka glow

windows.glow.mode.type.a11y = beralih ke mengetik

windows.glow.mode.voice.a11y = beralih ke suara

windows.glow.name = glow

windows.glow.settings.guide.button = tampilkan cara kerja glow

windows.glow.settings.inputs.heading = input

windows.glow.settings.mic.default = default sistem

windows.glow.settings.mic.denied = akses mikrofon nonaktif

windows.glow.settings.mic.label = mikrofon

windows.glow.settings.mic.listfailed = tidak dapat menampilkan daftar mikrofon

windows.glow.settings.mic.none = tidak ada mikrofon ditemukan

windows.glow.settings.mic.selectedmissing = { $name } tidak terhubung

windows.glow.settings.openossettings = buka pengaturan

windows.glow.settings.savefailed = tidak dapat menyimpan pengaturan glow Anda. coba lagi sebentar lagi.

windows.glow.settings.scene.garden = taman

windows.glow.settings.scene.heading = latar

windows.glow.settings.scene.stars = bintang

windows.glow.settings.sensitivity.heading = sensitivitas suara

windows.glow.settings.sensitivity.help = seberapa kuat latar merespons suara pelan.

windows.glow.settings.sensitivity.reset = atur ulang ke 3x

windows.glow.settings.shortcut.heading = pintasan keyboard

windows.glow.settings.shortcut.help = buka glow dari mana saja di komputer ini.

windows.glow.settings.title = glow

windows.glow.state.micdenied.desktop = mikrofon nonaktif · hanya mengetik

windows.glow.state.miclost = mikrofon terputus · beralih ke mengetik

windows.glow.state.micmissing = tidak ada mikrofon ditemukan · hanya mengetik

windows.glow.state.micselectedmissing = mikrofon yang dipilih tidak terhubung · hanya mengetik

windows.glow.state.micunavailable = mikrofon tidak tersedia · hanya mengetik

windows.glow.state.notready = glow belum siap di perangkat ini. glow masih perlu menyelesaikan penyiapan dari jurnal Anda.

windows.glow.state.notready.retry = coba lagi

windows.glow.state.openfailed = glow tidak dapat dibuka saat ini. coba lagi sebentar lagi.

windows.glow.state.savefailed.generic = glow tidak dapat disimpan di perangkat ini. coba lagi sebentar lagi.

windows.glow.state.savefailed.storagefull = glow tidak dapat disimpan karena penyimpanan penuh. kosongkan ruang di perangkat ini lalu coba lagi.

windows.glow.state.sendconflict = glow tidak dapat ditambahkan ke jurnal Anda dan tetap di perangkat ini.

windows.home.addmoresub = PC ini, jurnal, impor

windows.home.allpausedcount = { $count ->
   *[other] dijeda ({ $display })
}

windows.home.allrunningcount = { $count ->
   *[other] berjalan di latar belakang ({ $display })
}

windows.home.discoverynotnow = jangan sekarang

windows.home.discoveryobsidianheading = ditemukan di PC ini: Obsidian

windows.home.discoveryobsidianmany = { $count ->
   *[other] ditemukan { $display } vault Obsidian di PC ini.
}

windows.home.discoveryobsidianone = aktifkan Obsidian untuk memasukkan catatan dari { $vault } ke jurnal Anda.

windows.home.discoveryturnon = aktifkan

windows.home.pausedcount = { $count ->
   *[other] { $display } dijeda
}

windows.home.runningcount = { $count ->
   *[other] { $display } berjalan di latar belakang
}

windows.home.runningpausedpair = { $running }, { $paused }

windows.home.tile.a11y.hint = membuka petak ini

windows.home.tile.a11y.kind = petak

windows.home.tile.a11y.moved = dipindahkan ke posisi { $position } dari { $count }

windows.home.tile.menu.earlier = pindahkan ke depan

windows.home.tile.menu.later = pindahkan ke belakang

windows.home.tile.menu.unpin = keluarkan dari beranda

windows.home.tile.offline = terbuka saat terhubung

windows.home.tile.origin.agent = dibuat oleh { $agent }

windows.home.tile.origin.file = ditambahkan dari file

windows.home.tile.origin.record = dari @{ $handle }

windows.home.tile.origin.record.nohandle = petak publik

windows.import.allhistory = semua riwayat impor di jurnal Anda

windows.import.cancelaction = batal

windows.import.cancelactiona11y = batalkan { $name }

windows.import.discovery.a11ydismiss = tutup { $name }

windows.import.discovery.a11yimport = impor { $name }

windows.import.discovery.a11yimportblogger = impor Blogger dari { $name }

windows.import.discovery.a11yimportkeep = impor Google Keep dari { $name }

windows.import.discovery.a11yimportkeepblogger = impor Google Keep dan Blogger dari { $name }

windows.import.discovery.a11yrecover = tampilkan { $name } lagi

windows.import.discovery.a11yreveal = tampilkan { $name } di File Explorer

windows.import.discovery.actioncancel = batal

windows.import.discovery.actioncheckagain = periksa lagi

windows.import.discovery.actioncheckanother = periksa folder lain…

windows.import.discovery.actioncheckdefault = periksa { $folder }

windows.import.discovery.actionchecknow = periksa sekarang

windows.import.discovery.actionchooseanother = pilih folder lain…

windows.import.discovery.actionchoosefolder = pilih folder…

windows.import.discovery.actionchooselocal = pilih folder lokal…

windows.import.discovery.actionclose = tutup hasil

windows.import.discovery.actiondismiss = tutup

windows.import.discovery.actionimport = impor…

windows.import.discovery.actionimportblogger = impor Blogger…

windows.import.discovery.actionimportkeep = impor Google Keep…

windows.import.discovery.actionimportkeepblogger = impor Google Keep dan Blogger…

windows.import.discovery.actionreveal = tampilkan di File Explorer

windows.import.discovery.actionshowagain = tampilkan lagi

windows.import.discovery.actionswitchrepeat = alihkan pemeriksaan berulang ke { $folder }

windows.import.discovery.actiontryagain = coba lagi

windows.import.discovery.actionturnoff = nonaktifkan

windows.import.discovery.alldismissed = semua saran dari pemeriksaan ini sudah ditutup.

windows.import.discovery.cancelled = pemeriksaan dibatalkan.

windows.import.discovery.checkedheader = { $folder } diperiksa · { $when }

windows.import.discovery.checkingdetail = membaca nama file dan daftar file ZIP lokal.

windows.import.discovery.checkingfolder = memeriksa { $folder }…

windows.import.discovery.confirmbtnentire = impor seluruh file

windows.import.discovery.confirmbtnfile = impor file

windows.import.discovery.confirmbtnleave = biarkan di sini

windows.import.discovery.confirmbtnsendentire = kirim seluruh file

windows.import.discovery.confirmdestination = tujuan

windows.import.discovery.confirmhealthsized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda menyimpannya selama satu jam agar Anda dapat melihat pratinjau dan mengonfirmasi sebelum menambahkan apa pun, lalu menghapus salinan yang diunggah secara otomatis setelah proses selesai.

windows.import.discovery.confirmhealthunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda menyimpannya selama satu jam agar Anda dapat melihat pratinjau dan mengonfirmasi sebelum menambahkan apa pun, lalu menghapus salinan yang diunggah secara otomatis setelah proses selesai.

windows.import.discovery.confirmmixedbloggersized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Blogger. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmmixedbloggerunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Blogger. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmmixedgeminisized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan aktivitas Gemini. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai, kecuali opsi simpan file asli diaktifkan untuk Gemini di jurnal Anda.

windows.import.discovery.confirmmixedgeminiunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan aktivitas Gemini. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai, kecuali opsi simpan file asli diaktifkan untuk Gemini di jurnal Anda.

windows.import.discovery.confirmmixedkeepbloggersized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Google Keep dan Blogger. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmmixedkeepbloggerunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Google Keep dan Blogger. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmmixedkeepsized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Google Keep. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmmixedkeepunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Google Keep. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmregularautoremovesized = file { $size } ini masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmregularautoremoveunsized = file ini masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmregularkeepablesized = file { $size } ini masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai, kecuali opsi simpan file asli diaktifkan untuk format ini di jurnal Anda.

windows.import.discovery.confirmregularkeepableunsized = file ini masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai, kecuali opsi simpan file asli diaktifkan untuk format ini di jurnal Anda.

windows.import.discovery.confirmwithphotosbloggersized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Blogger, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmwithphotosbloggerunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Blogger, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmwithphotoskeepbloggersized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep dan Blogger, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmwithphotoskeepbloggerunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep dan Blogger, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmwithphotoskeepsized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.confirmwithphotoskeepunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

windows.import.discovery.defermark = konfirmasi tanda jurnal Anda sebelum memeriksa ekspor. Anda tetap dapat memilih file secara manual.

windows.import.discovery.deferoffline = jurnal Anda tidak dapat dijangkau saat ini, jadi aplikasi ini tidak dapat memastikan format ekspor mana yang didukung. pilih file secara manual, atau coba lagi setelah terhubung.

windows.import.discovery.deferunpaired = hubungkan jurnal untuk menemukan ekspor di sini. jurnal Anda memberi tahu aplikasi ini format mana yang didukung. Anda tetap dapat memilih file secara manual.

windows.import.discovery.deferunsupported = perbarui jurnal Anda untuk menemukan ekspor yang didukung di sini. Anda tetap dapat memilih file secara manual.

windows.import.discovery.detailsb1 = hanya memeriksa file yang langsung ada di dalam folder yang Anda pilih dan daftar file di dalam file ZIP lokal di sana.

windows.import.discovery.detailsb2 = tidak pernah membaca isi entri, mengekstrak arsip, atau mengirim nama file, jalur, atau kecocokan ke luar komputer ini.

windows.import.discovery.detailsb3 = melewati placeholder khusus cloud, unduhan aktif, file tersembunyi, tautan, serta arsip terenkripsi atau tidak dapat dibaca.

windows.import.discovery.detailsb4 = tetap terpisah dari folder sinkronisasi Anda; menonaktifkan pemeriksaan membiarkannya tidak tersentuh.

windows.import.discovery.detailstoggle = apa yang diperiksa

windows.import.discovery.dismissedtoggle = ditutup ({ $count })

windows.import.discovery.emptyclean = tidak ada ekspor yang didukung ditemukan di { $folder }.

windows.import.discovery.emptypartial = tidak ada ekspor yang didukung ditemukan di { $folder }, meskipun beberapa item tidak dapat diperiksa.

windows.import.discovery.heading = temukan ekspor

windows.import.discovery.issueaccess = aplikasi solstone tidak dapat membuka item ini. periksa izin folder atau pilih folder lain.

windows.import.discovery.issuechanged = item ini berubah sejak pemeriksaan terakhir. tinjau detail yang diperbarui lalu pilih lagi.

windows.import.discovery.issuefailed = tidak dapat menyiapkan item ini untuk diimpor. periksa lagi lalu coba sekali lagi.

windows.import.discovery.issuegone = item itu sudah tidak ada di { $folder }. periksa lagi untuk menyegarkan daftar.

windows.import.discovery.issueunavailable = jurnal Anda tidak dapat dikonfirmasi untuk impor ini. periksa koneksi jurnal Anda lalu coba lagi.

windows.import.discovery.kindblogger = kemungkinan ekspor Blogger

windows.import.discovery.kindchat = kemungkinan ekspor obrolan

windows.import.discovery.kindenex = kemungkinan ekspor Evernote

windows.import.discovery.kindgemini = kemungkinan ekspor aktivitas Gemini

windows.import.discovery.kindhealth = kemungkinan ekspor Apple Health

windows.import.discovery.kindjournal = kemungkinan ekspor Jurnal (Apple)

windows.import.discovery.kindkeep = kemungkinan ekspor Google Keep

windows.import.discovery.kindkeepblogger = kemungkinan ekspor Google Keep dan Blogger

windows.import.discovery.metasized = { $folder } · { $size } · { $date }

windows.import.discovery.metaunsized = { $folder } · { $date }

windows.import.discovery.mixedcaveatgemini = ZIP campuran · memilih ini memasukkan seluruh file ke jurnal Anda untuk pemrosesan impor; jurnal Anda menghapus salinan yang diunggah setelah selesai kecuali opsi simpan file asli diaktifkan untuk Gemini.

windows.import.discovery.mixedcaveatphotosdualblogger = pemindaian foto bekerja di tempatnya tanpa menyalin seluruh file, dan hanya foto berkesan yang masuk. untuk mengimpor Blogger, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto, dan hanya Blogger yang masuk.

windows.import.discovery.mixedcaveatphotosdualkeep = pemindaian foto bekerja di tempatnya tanpa menyalin seluruh file, dan hanya foto berkesan yang masuk. untuk mengimpor Google Keep, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto, dan hanya Google Keep yang masuk.

windows.import.discovery.mixedcaveatphotosdualkeepblogger = pemindaian foto bekerja di tempatnya tanpa menyalin seluruh file, dan hanya foto berkesan yang masuk. untuk mengimpor Google Keep dan Blogger, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto, dan hanya Google Keep dan Blogger yang masuk.

windows.import.discovery.mixedcaveatphotosnotesblogger = ZIP campuran · jika Anda memilih ini, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Blogger, tidak pernah memasukkan Google Foto, dan jurnal Anda menghapus salinan yang diunggah setelah selesai.

windows.import.discovery.mixedcaveatphotosnoteskeep = ZIP campuran · jika Anda memilih ini, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep, tidak pernah memasukkan Google Foto, dan jurnal Anda menghapus salinan yang diunggah setelah selesai.

windows.import.discovery.mixedcaveatphotosnoteskeepblogger = ZIP campuran · jika Anda memilih ini, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep dan Blogger, tidak pernah memasukkan Google Foto, dan jurnal Anda menghapus salinan yang diunggah setelah selesai.

windows.import.discovery.mixedcaveattakeout = ZIP campuran · memilih ini memasukkan seluruh file ke jurnal Anda untuk pemrosesan impor; jurnal Anda menghapus salinan yang diunggah setelah selesai.

windows.import.discovery.onetimeaccess = aplikasi solstone tidak dapat membuka { $folder }. periksa izin folder, atau pilih folder lain.

windows.import.discovery.onetimecloudbody = coba folder lain di komputer ini, atau pilih sendiri file ekspornya.

windows.import.discovery.onetimecloudheadline = aplikasi solstone tidak dapat memeriksa { $folder }

windows.import.discovery.otherheader = pemeriksaan satu kali · { $folder }

windows.import.discovery.othersubnote = pemeriksaan berulang tetap di { $repeatfolder }.

windows.import.discovery.overlaponetime = { $folder } juga sedang disinkronkan di folder. pemeriksaan ekspor di sini terpisah dan tidak mengubah sinkronisasi di folder.

windows.import.discovery.overlaprepeat = { $folder } juga sedang disinkronkan di folder. pemeriksaan ekspor di sini terpisah; jika ini dinonaktifkan, sinkronisasinya di folder tetap berjalan.

windows.import.discovery.oversizechip = terlalu besar

windows.import.discovery.oversizedetailsized = { $size } · file ini melebihi batas impor { $limit }. jika layanan menyediakan ekspor yang lebih kecil, minta ekspor tersebut.

windows.import.discovery.oversizedetailunsized = file ini melebihi batas impor { $limit }. jika layanan menyediakan ekspor yang lebih kecil, minta ekspor tersebut.

windows.import.discovery.pausedaccessbody = saran sebelumnya disembunyikan. pulihkan akses atau pilih folder lain untuk melanjutkan pemeriksaan.

windows.import.discovery.pausedaccessheadline = pemeriksaan dijeda · aplikasi solstone tidak dapat mengakses { $folder }

windows.import.discovery.pausedcloudbody = coba folder lain di komputer ini, atau pilih sendiri file ekspor dari { $folder }.

windows.import.discovery.pausedcloudheadline = pemeriksaan dijeda · aplikasi solstone tidak dapat memeriksa { $folder }

windows.import.discovery.reasonblogger = daftar ZIP cocok dengan ekspor Blogger.

windows.import.discovery.reasonchat = daftar ZIP berisi conversations.json. jurnal Anda menentukan apakah itu ChatGPT atau Claude.

windows.import.discovery.reasonenex = file .enex.

windows.import.discovery.reasongemini = daftar ZIP cocok dengan ekspor aktivitas Gemini.

windows.import.discovery.reasonhealth = daftar ZIP cocok dengan ekspor Apple Health.

windows.import.discovery.reasonjournalfolder = folder cocok dengan tata letak ekspor Jurnal (Apple).

windows.import.discovery.reasonjournalzip = daftar ZIP cocok dengan ekspor Jurnal (Apple).

windows.import.discovery.reasonkeep = daftar ZIP cocok dengan ekspor Google Keep.

windows.import.discovery.reasonkeepblogger = daftar ZIP cocok dengan Google Keep dan Blogger.

windows.import.discovery.reasonmixedblogger = daftar ZIP cocok dengan Blogger bersama file lain.

windows.import.discovery.reasonmixedgemini = daftar ZIP cocok dengan aktivitas Gemini bersama file lain.

windows.import.discovery.reasonmixedkeep = daftar ZIP cocok dengan Google Keep bersama file lain.

windows.import.discovery.reasonmixedkeepblogger = daftar ZIP cocok dengan Google Keep dan Blogger bersama file lain.

windows.import.discovery.reasonphotosblogger = daftar ZIP cocok dengan Google Foto dan Blogger.

windows.import.discovery.reasonphotoskeep = daftar ZIP cocok dengan Google Foto dan Google Keep.

windows.import.discovery.reasonphotoskeepblogger = daftar ZIP cocok dengan Google Foto, Google Keep, dan Blogger.

windows.import.discovery.repeatactiveidle = memeriksa { $folder } secara otomatis

windows.import.discovery.repeatmeta = terakhir diperiksa { $when }

windows.import.discovery.repeatmetapartial = terakhir diperiksa { $when } · beberapa item dilewati

windows.import.discovery.repeatoptinempty = jika Anda meminta ekspor yang belum tiba, aplikasi solstone dapat memeriksa { $folder } lagi saat dimulai, saat komputer ini bangun, saat Anda membuka impor, dan sekitar setiap 15 menit selama aplikasi berjalan. pemeriksaan berulang juga memeriksa daftar file di dalam file ZIP lokal di sini, dan menampilkan jumlah pada impor saat ekspor baru tiba.

windows.import.discovery.repeatoptinenable = terus periksa { $folder }

windows.import.discovery.repeatoptinheading = terus periksa { $folder }?

windows.import.discovery.repeatoptinmatches = aplikasi solstone dapat memeriksa { $folder } lagi saat dimulai, saat komputer ini bangun, saat Anda membuka impor, dan sekitar setiap 15 menit selama aplikasi berjalan. pemeriksaan berulang juga memeriksa daftar file di dalam file ZIP lokal di sini. hasil dari pemeriksaan ini tetap seperti semula; hanya ekspor baru yang tiba nanti yang menampilkan jumlah pada impor.

windows.import.discovery.repeatoptinnotnow = jangan sekarang

windows.import.discovery.scopedefault = periksa { $folder } untuk mencari ekspor yang dapat diimpor jurnal Anda. pemeriksaan membaca nama file dan daftar file di dalam file ZIP lokal di sana, termasuk file ZIP yang tidak terkait; isi entri tetap tertutup, dan tidak ada yang masuk ke jurnal Anda sampai Anda memilih item.

windows.import.discovery.scopemanual = pilih folder lokal untuk mencari ekspor yang dapat diimpor jurnal Anda. pemeriksaan membaca nama file dan daftar file di dalam file ZIP lokal di sana, termasuk file ZIP yang tidak terkait; isi entri tetap tertutup, dan tidak ada yang masuk ke jurnal Anda sampai Anda memilih item.

windows.import.discovery.skippedbody = aplikasi solstone melewati placeholder cloud agar tidak ada yang diunduh dengan sendirinya, serta melewati unduhan aktif, tautan, item tersembunyi, file ZIP terenkripsi atau tidak dapat dibaca, arsip di atas batas daftar, dan item tersisa jika folder yang sangat besar mencapai batas pemeriksaan.

windows.import.discovery.skippedcounted = { $count ->
   *[other] { $count } item di { $folder } yang tidak dapat diperiksa telah dilewati.
}

windows.import.discovery.skippedlimit = beberapa item di { $folder } tidak dapat diperiksa.

windows.import.discovery.skippedtoggle = alasan beberapa item dilewati

windows.import.discovery.splitgap = { $count ->
   *[other] bagian { $missing } tidak ada di sini, dan jumlah total bagian tidak diketahui. aplikasi solstone tidak menggabungkan bagian secara otomatis.
}

windows.import.discovery.splitguidance = agar impor berjalan lancar, minta ekspor Google Takeout yang lebih kecil dengan hanya produk yang Anda inginkan.

windows.import.discovery.splitheading = { $count ->
   *[other] kemungkinan ekspor terbagi · { $count } bagian ditemukan
}

windows.import.discovery.splitunknown = { $count ->
   *[other] hanya bagian { $parts } yang ada di sini, dan jumlah total bagian tidak diketahui. aplikasi solstone tidak menggabungkan bagian secara otomatis.
}

windows.import.discovery.stopped = pemeriksaan { $folder } dihentikan, dan saran serta penutupan saran yang tersimpan sudah dibersihkan. impor yang sudah Anda pilih tidak terpengaruh.

windows.import.discovery.switchbody = pemeriksaan { $oldfolder } akan berhenti, dan penutupan saran yang tersimpan akan dibersihkan. impor yang sudah Anda pilih tidak terpengaruh.

windows.import.discovery.switchconfirm = ganti folder

windows.import.discovery.switchheading = alihkan pemeriksaan berulang ke { $newfolder }?

windows.import.discovery.switchkeep = pertahankan { $oldfolder }

windows.import.discovery.xdghome = tidak ada folder Unduhan terpisah yang diatur di komputer ini. aplikasi solstone tidak akan memeriksa seluruh folder home Anda; pilih folder tertentu.

windows.import.errorchecksum = file tidak sampai dalam keadaan utuh. coba kirim lagi.

windows.import.errorexpired = impor yang belum selesai ini sudah tidak terbuka di jurnal Anda. coba lagi untuk memulai dari awal.

windows.import.errornospace = ruang di tempat jurnal Anda berada tidak cukup untuk file ini, atau terlalu banyak impor yang belum selesai sedang menunggu di sana. kosongkan ruang atau selesaikan impor lain, lalu coba lagi.

windows.import.errorunreadable = salinan yang menunggu di PC ini sudah tidak dapat dibaca. keluarkan lalu pilih file lagi.

windows.import.expiredword = kedaluwarsa

windows.import.holdoffline = menunggu jurnal Anda terhubung kembali.

windows.import.intro = aplikasi menambahkan file apa pun yang Anda pilih di sini atau lepaskan di jendela ini. jurnal Anda menentukan jenisnya.

windows.import.morehelper = panduan, opsi, dan riwayat impor di jurnal Anda

windows.import.readytoreviewword = siap ditinjau

windows.import.recenta11y = { $name }, sampai di jurnal Anda, { $relative }. buka di jurnal Anda.

windows.import.recentarrivedplaina11y = { $name }, sampai di jurnal Anda, { $relative }.

windows.import.recentcomplete = impor selesai · { $relative }

windows.import.recentcompletea11y = { $name }, impor selesai, { $relative }. buka di jurnal Anda.

windows.import.recentcompleteplaina11y = { $name }, impor selesai, { $relative }.

windows.import.recentfailed = impor gagal · { $relative }

windows.import.recentfaileda11y = { $name }, impor gagal, { $relative }. buka di jurnal Anda.

windows.import.recentfailedplaina11y = { $name }, impor gagal, { $relative }.

windows.import.recentmeta = sampai di jurnal Anda · { $relative }

windows.import.removereadybody = ini menghapus salinan di perangkat ini. salinan yang menunggu di jurnal Anda tetap di sana sampai Anda membuangnya atau salinan itu kedaluwarsa.

windows.import.reviewaction = tinjau di jurnal Anda

windows.import.reviewactiona11y = tinjau { $name } di jurnal Anda

windows.import.reviewdetail = disimpan di jurnal Anda. pratinjau dan konfirmasi untuk memulai.

windows.import.reviewdetailbody = disimpan di jurnal Anda. tinjau dalam satu jam sebelum jurnal Anda menghapus salinan yang menunggu.

windows.import.reviewexpired = salinan yang menunggu di jurnal Anda sudah kedaluwarsa. perangkat ini masih menyimpan file tersebut.

windows.import.rowchecking = memeriksa file lengkap

windows.import.rowpaused = dijeda pada { $sent } dari { $total }. akan dilanjutkan dari sini begitu memungkinkan.

windows.import.rowprogress = { $sent } dari { $total } ({ $percent }%)

windows.import.rowsending = mengirim ke jurnal Anda…

windows.import.sectionreview = menunggu tinjauan Anda

windows.import.sendagainaction = kirim ulang untuk ditinjau

windows.import.sendagainactiona11y = kirim ulang { $name } untuk ditinjau

windows.import.stageddays = { $count ->
   *[other] { $display } hari siap ditinjau di jurnal Anda.
}

windows.import.stagedfile = { $file } siap ditinjau di jurnal Anda.

windows.import.stagedthoughts = { $count ->
   *[other] { $display } pemikiran siap ditinjau di jurnal Anda.
}

windows.import.stagedthoughtsdays = { $thoughts ->
   *[other] { $thoughtsDisplay } pemikiran dalam { $days ->
       *[other] { $daysDisplay } hari
    } siap ditinjau di jurnal Anda.
}

windows.import.statusattentionheadline = impor perlu perhatian Anda

windows.import.statusattentionsub = buka impor untuk melihat alasannya.

windows.import.statusreviewheadline = { $count ->
   *[other] { $display } impor siap ditinjau
}

windows.import.statusreviewsub = buka impor untuk meninjau dan memulai.

windows.import.tilea11y = impor, { $state }. { $sub }.

windows.import.tilechecking = memeriksa file

windows.import.tilediscovery = { $count ->
   *[other] { $count } kemungkinan ekspor
}

windows.import.tilediscoverya11y = { $count ->
   *[other] impor, { $count } kemungkinan ekspor
}

windows.import.tilereadycount = { $display } siap di jurnal Anda

windows.import.tilesendingbytes = { $sent } dari { $total }

windows.import.tilesendingcount = { $count ->
   *[other] { $display } file
}

windows.import.tilesendingqueued = { $count ->
   *[other] { $sent } dari { $total } · { $count } lainnya menunggu
}

windows.import.tilewaitingjournal = menunggu jurnal Anda

windows.import.waitingcount = { $count ->
   *[other] { $count } menunggu
}

windows.local.confirm = saat Anda mengonfirmasi, kenangan Anda yang menunggu akan masuk ke jurnal ini.

windows.local.connectsubmit = hubungkan

windows.local.create = buat jurnal Anda

windows.local.demodevices = perangkat

windows.local.demonetwork = jaringan

windows.local.demopair = pasangkan perangkat

windows.local.demowhere = tunjukkan di mana

windows.local.dependency = hubungkan jurnal Anda untuk menyiapkan ini. Anda dapat tetap mengumpulkan kenangan di perangkat ini sementara itu.

windows.local.doorcreate = siapkan jurnal

windows.local.doorhaveone = saya sudah punya

windows.local.doorhaveonesub = tempel tautan pemasangan dari jurnal Anda

windows.local.existing = saya sudah punya jurnal

windows.local.failed = komputer ini tidak dapat membuka halaman penyiapan. Anda dapat menyalin tautan di bawah.

windows.local.help = buka dasbor jurnal Anda di komputer tempat jurnal itu berjalan atau di perangkat mana pun yang sudah dipasangkan dengannya. pada layar sempit, mulai dari "lainnya". di tampilan jaringan, gulir ke perangkat lalu pilih pasangkan perangkat.

windows.local.history = hubungkan jurnal Anda terlebih dahulu agar Anda hanya perlu memilih seberapa jauh ke belakang satu kali.

windows.local.incomplete = kenangan audio dan layar mungkin belum ada dalam jumlah ini sampai Anda menghubungkan jurnal.

windows.local.intro = Anda dapat mulai sekarang. kenangan Anda menunggu di perangkat ini sampai Anda menghubungkan jurnal Anda.

windows.local.legendbook = di jurnal Anda

windows.local.legenddevice = di perangkat ini

windows.local.legendplay = putar ulang animasi

windows.local.link = hubungkan jurnal Anda untuk membuka tautan ini.

windows.local.pairinglink = tautan pemasangan

windows.local.pasteplaceholder = tempel tautan pemasangan

windows.local.save = perangkat ini tidak dapat menyimpan pilihan Anda. coba lagi.

windows.local.start = mari mulai mengingat

windows.local.wait = kenangan Anda menunggu di perangkat ini sampai Anda menghubungkan jurnal Anda.

windows.local.waiting = { $count ->
   *[other] { $display } kenangan menunggu
}

windows.local.welcome = selamat datang di solstone.

windows.logs.availablelogsareshownbelowcheckthe = log yang tersedia ditampilkan di bawah. periksa catatan untuk melihat bagian yang kosong sebelum menyimpan salinan.

windows.logs.copysaved = salinan disimpan.

windows.logs.couldntreadthelogfilestry = tidak dapat membaca file log. coba lagi.

windows.logs.nologfilesareavailableyettry = belum ada file log yang tersedia. coba lagi setelah menggunakan aplikasi.

windows.logs.norecentlogsareavailableyettry = belum ada log terbaru yang tersedia. coba lagi setelah menggunakan aplikasi.

windows.logs.readthelogsbelowthenchoosewhether = baca log di bawah, lalu pilih apakah akan menyimpan salinan.

windows.logs.textcontent = baca log terbaru aplikasi solstone sebelum menyimpan salinan untuk laporan dukungan. tidak ada yang dikirim dari sini.

windows.logs.textcontent2 = baca log terbaru

windows.logs.textcontent3 = membaca log…

windows.logs.textcontent4 = tidak dapat membaca log. coba lagi.

windows.logs.textcontent5 = tidak dapat menyimpan salinan. coba simpan ke folder lain.

windows.notice.everythingsavedonthispcisgoing = semua yang disimpan di PC ini sekarang masuk ke jurnal Anda.

windows.notice.everythingyouturnedonisgoinginto = semua yang Anda aktifkan masuk ke jurnal Anda lagi.

windows.notice.intakeisrunningagain = penerimaan berjalan lagi

windows.notice.intakeranintoaproblem = penerimaan mengalami masalah

windows.notice.itsgoingintoyourjournalagain = sekarang masuk ke jurnal Anda lagi.

windows.notice.solstoneisstilloneverythingissaved = solstone masih aktif. semuanya disimpan di PC ini dan masuk ke jurnal Anda setelah dapat dijangkau kembali.

windows.notice.theisback = { $value } sudah kembali

windows.notice.theneedsyourpermission = { $value } memerlukan izin Anda

windows.notice.thesolstoneiconinthetaskbarsays = ikon solstone di taskbar menunjukkan masalahnya.

windows.notice.windowsprivacysettingsareblockingitturn = pengaturan privasi windows memblokirnya. aktifkan akses { $value } untuk aplikasi desktop agar masuk ke jurnal Anda lagi.

windows.notice.yourjournalisbackinreach = jurnal Anda dapat dijangkau kembali

windows.notice.yourjournalisoutofreach = jurnal Anda tidak dapat dijangkau

windows.notices.apionly = riwayat notifikasi belum siap di jurnal Anda. perbarui jurnal Anda untuk membukanya di sini.

windows.notices.body = buka notifikasi di jurnal Anda.

windows.notices.denied = notifikasi windows dinonaktifkan untuk solstone. buka Pengaturan > Sistem > Pemberitahuan untuk mengaktifkannya.

windows.notices.deniedcta = buka pengaturan windows

windows.notices.device.offline.body = semua yang disimpan tetap ada di PC ini saat jurnal Anda tidak dapat dijangkau.

windows.notices.device.offline.recovered = PC ini terhubung kembali setelah jurnal Anda dapat dijangkau kembali.

windows.notices.device.offline.title = PC ini tidak dapat menjangkau jurnal Anda

windows.notices.device.permission.body = windows memblokir akses ke sumber. periksa sumber Anda dan pengaturan privasi windows.

windows.notices.device.permission.recovered = peringatan izin sudah hilang. periksa sumber Anda untuk melihat apa yang aktif.

windows.notices.device.permission.title = sumber di PC ini memerlukan izin

windows.notices.device.resolved = terselesaikan

windows.notices.device.stopped.body = penerimaan mengalami masalah. periksa ikon solstone di taskbar jika belum hilang.

windows.notices.device.stopped.recovered = masalah sudah hilang dan penerimaan dilanjutkan.

windows.notices.device.stopped.title = penerimaan mengalami masalah di PC ini

windows.notices.history = riwayat notifikasi

windows.notices.locked = jurnal Anda terkunci. buka untuk membuka kunci dan membaca notifikasi.

windows.notices.off = nonaktif. Anda tetap dapat membuka riwayat notifikasi kapan saja.

windows.notices.offline = jurnal Anda tidak dapat dijangkau saat ini.

windows.notices.older = perbarui jurnal Anda untuk membaca riwayat notifikasi.

windows.notices.on = aktif. notifikasi baru muncul di windows dan hilang pada sinkronisasi berikutnya setelah Anda membacanya di tempat lain.

windows.notices.open = buka riwayat notifikasi

windows.notices.recovery = tidak dapat membuka notifikasi itu. buka riwayat notifikasi untuk melihatnya.

windows.notices.section = notifikasi

windows.notices.toggle = notifikasi di PC ini

windows.notices.unpaired = pasangkan jurnal terlebih dahulu untuk membaca riwayat notifikasi.

windows.obsidian.chooseobsidianvault = pilih vault Obsidian Anda

windows.obsidian.vault = vault

windows.obsidian.warning = jurnal Anda sudah memiliki vault bernama { $vault } dari perangkat lain. jika Anda melanjutkan, perubahan dari kedua perangkat masuk ke jurnal Anda.

windows.obsidian.warningdate = jurnal Anda sudah memiliki vault bernama { $vault } dari perangkat lain, terakhir diperbarui { $date }. jika Anda melanjutkan, perubahan dari kedua perangkat masuk ke jurnal Anda.

windows.obsidian.warningdevice = jurnal Anda sudah memiliki vault bernama { $vault } dari { $device }. jika Anda melanjutkan, perubahan dari kedua perangkat masuk ke jurnal Anda.

windows.obsidian.warningdevicedate = jurnal Anda sudah memiliki vault bernama { $vault } dari { $device }, terakhir diperbarui { $date }. jika Anda melanjutkan, perubahan dari kedua perangkat masuk ke jurnal Anda.

windows.pair.abandon = mulai ulang pemasangan?

windows.pair.abandonbody = memulai ulang akan menghapus pemasangan yang belum selesai ini di sini. Anda perlu tautan baru dari jurnal Anda.

windows.pair.alreadypaired = PC ini sudah dipasangkan. pemasangan saat ini tidak berubah.

windows.pair.checking = memeriksa koneksi…

windows.pair.compare = bandingkan kedua gambar, warna dan sudutnya, serta kedua kata dengan tanda di tampilan jaringan jurnal Anda.

windows.pair.details = tanda lengkap

windows.pair.disconnect = putuskan koneksi PC ini

windows.pair.disconnectbody = apa yang sudah sampai di jurnal Anda tetap tersimpan di sana. tidak ada lagi dari PC ini yang masuk ke jurnal Anda, dan apa pun yang masih menunggu akan masuk ke jurnal yang Anda pasangkan berikutnya. jurnal Anda mungkin masih mencantumkan PC ini sampai Anda mengeluarkannya di sana.

windows.pair.disconnectconfirm = putuskan koneksi PC ini?

windows.pair.disconnectfailed = tidak dapat menyelesaikan pemutusan koneksi PC ini. coba lagi.

windows.pair.disconnectfirst = PC ini sudah dipasangkan. putuskan koneksi PC ini terlebih dulu untuk memasangkan jurnal baru. pemasangan saat ini tidak berubah.

windows.pair.ended = pemasangan ini sudah berakhir

windows.pair.endedbody = perangkat ini memerlukan pemasangan baru untuk terhubung ke jurnal Anda.

windows.pair.full = { $color1 } { $picture1 } { $angle1 }° · { $color2 } { $picture2 } { $angle2 }° · { $word1 } · { $word2 }

windows.pair.insecure = tautan ini menggunakan alamat relai tanpa HTTPS. dapatkan tautan pemasangan baru dari jurnal Anda.

windows.pair.interrupted = pemasangan berhenti sebelum Anda dapat memeriksa tanda. buka tautan baru dari jurnal Anda.

windows.pair.invalid = tautan pemasangan ini tidak akan berfungsi. dapatkan tautan baru dari jurnal Anda.

windows.pair.keep = pertahankan upaya ini

windows.pair.keeppaired = tetap dipasangkan

windows.pair.link = gunakan tautan baru

windows.pair.local = pasangkan dengan jurnal di komputer ini?

windows.pair.localcheck = periksa tanda di tampilan jaringan jurnal Anda sebelum memasangkan.

windows.pair.localfail = tidak dapat memverifikasi jurnal di komputer ini. buka jurnal Anda dengan akun komputer yang sama lalu coba lagi.

windows.pair.localmismatch = jurnal di komputer ini tidak cocok dengan tautan pemasangan. mulai lagi dari jurnal Anda.

windows.pair.mismatch = tanda tidak cocok. dapatkan tautan pemasangan baru dari jurnal Anda.

windows.pair.pending = progres Anda ada di perangkat ini. coba lagi untuk menyelesaikan pemasangan.

windows.pair.restart = mulai ulang pemasangan

windows.pair.retained = pemasangan Anda masih ada di perangkat ini. pastikan jurnal Anda berjalan, lalu coba lagi.

windows.pair.storagebody = tidak dapat membaca atau menyimpan detail pemasangan di PC ini.

windows.pair.unfinished = pemasangan belum dikonfirmasi

windows.pair.unknown = tidak dapat memverifikasi koneksi

windows.pair.unreadable = tidak dapat menampilkan tanda jurnal Anda. coba lagi sebelum memasangkan.

windows.pill.held = konfirmasi tanda

windows.pill.heldwaitingcount = { $count ->
   *[other] konfirmasi tanda · { $count } menunggu
}

windows.pill.offline = offline

windows.pill.offlinewaitingcount = { $count ->
   *[other] offline · { $count } menunggu
}

windows.pill.readytoreviewcount = { $count ->
   *[other] { $count } siap ditinjau
}

windows.pill.refused = pasangkan lagi

windows.pill.refusedwaitingcount = { $count ->
   *[other] pasangkan lagi · { $count } menunggu
}

windows.pill.syncingcount = { $count ->
   *[other] { $count } sedang disinkronkan
}

windows.pill.syncinglinger = menyinkronkan

windows.pill.syncpaused = sinkronisasi dijeda

windows.pill.syncpausedwaitingcount = { $count ->
   *[other] sinkronisasi dijeda · { $count } menunggu
}

windows.pill.waitingcount = { $count ->
   *[other] { $count } menunggu
}

windows.quantity.hours = { $count ->
   *[other] { $display } jam
}

windows.quantity.items = { $count ->
   *[other] { $display } item
}

windows.quantity.minutes = { $count ->
   *[other] { $display } menit
}

windows.quantity.notes = { $count ->
   *[other] { $display } catatan
}

windows.quantity.pages = { $count ->
   *[other] { $display } halaman
}

windows.quantity.screenshots = { $count ->
   *[other] { $display } tangkapan layar
}

windows.screen.activitydegradeddetail = penerimaan aktivitas layar berhenti di PC ini. nonaktifkan aktivitas layar jika tidak diperlukan saat ini.

windows.screen.activityfaultdetail = penerimaan aktivitas layar berhenti setelah percobaan ulang. mulai ulang penerimaan untuk mencoba lagi.

windows.screen.activityfaulttile = penerimaan aktivitas layar berhenti.

windows.screen.faultdetail = penerimaan layar berhenti setelah percobaan ulang. mulai ulang penerimaan untuk mencoba lagi.

windows.screen.faulttile = penerimaan layar berhenti.

windows.screen.policyfaultdetail = penerimaan layar serta detail aplikasi, jendela, dan halaman berhenti selama daftar pengecualian tidak dapat dibaca. atur ulang ke daftar default.

windows.screen.policyfaulttile = tidak dapat membaca daftar pengecualian.

windows.screen.resetexclusions = atur ulang daftar pengecualian

windows.screen.resetexclusionsfailed = tidak dapat menyimpan daftar pengecualian. periksa ruang kosong di PC ini, lalu coba lagi.

windows.screen.turnoffactivity = nonaktifkan aktivitas layar

windows.screenshots.bringcount = { $count ->
   *[other] masukkan { $display } tangkapan layar
}

windows.screenshots.cantcount = { $count ->
   *[other] { $display } tangkapan layar tidak dapat masuk, jadi tetap di folder.
}

windows.screenshots.unreadable = tidak dapat membaca { $folder }.

windows.screenshots.unreadablecount = { $count ->
   *[other] tidak dapat membaca { $display } tangkapan layar.
}

windows.share.close = tutup

windows.share.image = gambar yang dibagikan

windows.share.many = masukkan item ini ke jurnal Anda?

windows.share.one = masukkan ini ke jurnal Anda?

windows.share.text = teks yang dibagikan

windows.share.uncertain = periksa impor di aplikasi solstone untuk melihat apa yang disimpan sebelum berbagi lagi.

windows.share.unsupported = bagikan teks, gambar, atau file.

windows.sharedsources.also = juga di

windows.sharedsources.labelage = { $label } · { $relative }

windows.sharedsources.labelstate = { $label } · { $state }

windows.sharedsources.labelstateage = { $label } · { $state } · { $relative }

windows.sharedsources.many = dari { $count } perangkat lain

windows.sharedsources.one = dari perangkat lain

windows.sharedsources.stateage = { $state } · { $relative }

windows.socialjoin.checking = memeriksa…

windows.socialjoin.discardinvite = buang undangan

windows.socialjoin.needsupdatebody = undangan ini memerlukan versi jurnal Anda yang lebih baru yang mendukung berbagi. undangan tetap tersimpan di perangkat ini, sehingga Anda tidak perlu meminta dikirim ulang. setelah jurnal Anda diperbarui, coba lagi.

windows.socialjoin.needsupdatetitle = jurnal Anda belum dapat membuka undangan ini

windows.socialjoin.notreadybody = jurnal Anda masih disiapkan atau dipulihkan. undangan tetap tersimpan di perangkat ini, sehingga Anda tidak perlu meminta dikirim ulang. selesaikan prosesnya di jurnal Anda, lalu coba lagi.

windows.socialjoin.notreadytitle = jurnal Anda belum siap

windows.socialjoin.openyourjournal = buka jurnal Anda

windows.socialjoin.stillneedsupdate = baru saja diperiksa. jurnal Anda masih belum dapat membuka undangan ini.

windows.socialjoin.stillnotready = baru saja diperiksa. jurnal Anda masih disiapkan atau dipulihkan.

windows.socialjoin.unreachable = tidak dapat memeriksa jurnal Anda saat ini. undangan tetap tersimpan di perangkat ini. coba lagi sebentar lagi.

windows.technical.listfailed = tidak dapat membaca item yang ditahan saat ini.

windows.technical.onthisdevice = di PC ini

windows.technical.quarantinenote = item yang tidak dapat selesai disimpan atau masuk ke jurnal Anda. item tersebut tetap di sini kecuali Anda menghapusnya.

windows.technical.refusedcount = { $count ->
   *[other] { $count } menunggu lebih lama sebelum mencoba lagi.
}

windows.technical.remove = hapus

windows.technical.removeconfirm = hapus dari PC ini?

windows.technical.removefailed = tidak dapat menghapus item ini saat ini.

windows.tile.menu.manage = kelola di petak

windows.tile.menu.moreoptions = opsi lainnya

windows.tile.menu.reload = muat ulang

windows.tile.menu.reloadtile = muat ulang petak

windows.tile.notice.busy = terlalu banyak petak yang terbuka di jurnal Anda. tutup salah satu yang tidak Anda gunakan, atau coba lagi nanti.

windows.tile.notice.caption = petak

windows.tile.notice.closed = petak ini ditutup. buka lagi dari beranda jika masih ada.

windows.tile.notice.gate = petak memerlukan versi Microsoft Edge WebView2 yang lebih baru untuk dibuka.

windows.tile.notice.offline = jurnal Anda tidak dapat dijangkau saat ini. hubungkan kembali untuk membuka petak ini.

windows.tile.notice.unpaired = hubungkan jurnal Anda untuk membuka petak ini.

windows.tile.window.title = { $name } · { $origin }

windows.time.checkedday = { $count ->
   *[other] diperiksa { $display } hari yang lalu
}

windows.time.checkedhour = { $count ->
   *[other] diperiksa { $display } jam yang lalu
}

windows.time.checkedminute = { $count ->
   *[other] diperiksa { $display } menit yang lalu
}

windows.time.nextsave = dalam { $minutes }:{ $seconds }

windows.time.takenhours = { $count ->
   *[other] { $display } jam yang lalu
}

windows.tray.checkforupdates = periksa pembaruan…

windows.tray.connectedallcaughtup = terhubung · semua sudah terkini

windows.tray.connectedwaitingcount = { $count ->
   *[other] terhubung · { $count } menunggu
}

windows.tray.lessthanaminute = kurang dari satu menit

windows.tray.needsarestart = perlu dimulai ulang

windows.tray.onbut = aktif, tetapi { $needs }

windows.tray.onconnectedtoyourjournal = aktif, terhubung ke jurnal Anda

windows.tray.onnotconnectedtoajournal = aktif, tidak terhubung ke jurnal

windows.tray.onsavedonthispc = aktif, disimpan di PC ini

windows.tray.solstonewaitingforyoutoconfirmyour = solstone · menunggu Anda mengonfirmasi tanda jurnal Anda

windows.tray.starting = memulai…

windows.tray.storagefaultforowner = tidak dapat menyimpan di PC ini

windows.tray.text = { $tooltip } { $notice }

windows.tray.theneedspermissioninwindowssettings = { $value } memerlukan izin di Pengaturan windows

windows.tray.thestoppedgoingintoyourjournal = { $value } berhenti masuk ke jurnal Anda

windows.tray.unknownjournalseenat = jurnal tidak dikenal terlihat di { $name }

windows.tray.unknownjournalseenthroughtherelay = jurnal tidak dikenal terlihat melalui relai

windows.tray.updateavailable = pembaruan tersedia

windows.tray.updatecheckfailed = pemeriksaan pembaruan gagal

windows.tray.updateready = pembaruan siap · diinstal saat keluar dan dibuka ulang

windows.ui.accesswasdenied = akses ditolak.

windows.ui.accesswasdeniedcheckwindowspermissionsfor = akses ditolak. periksa izin windows untuk sumber ini, lalu coba lagi.

windows.ui.activex474d1b75 = aktif:

windows.ui.activex68f50a9b = { $leading }· aktif

windows.ui.activex96879611 = aktif

windows.ui.activity = aktivitas layar

windows.ui.activityisstillon = aktivitas layar masih aktif.

windows.ui.addappnameswindowtitlesandpage = tambahkan nama aplikasi, judul jendela, dan alamat halaman, serta apakah Anda aktif atau tidak ada aktivitas, atau PC ini terkunci, ke jurnal Anda. ini aktif selama layar aktif, dan ikut dijeda bersamanya. alamat halaman mencakup situs dan jalur, tanpa apa pun setelah ? atau #.

windows.ui.addmore = tambahkan lagi

windows.ui.addspdfsaudioimagesandtextyouchoosehereordropont = pilih file untuk dimasukkan ke jurnal Anda, atau lepaskan di jendela ini.

windows.ui.addthesolstoneextension = tambahkan ekstensi solstone.

windows.ui.addto = tambahkan ke { $value }

windows.ui.aglobalshortcuttopauseandresume = pintasan global untuk menjeda dan melanjutkan penerimaan dari mana saja.

windows.ui.allcaughtup = semua sudah terkini

windows.ui.allofit = semuanya

windows.ui.allsourceson = semua sumber aktif

windows.ui.alouderinputforquietmicrophoneschanges = input lebih keras untuk mikrofon yang suaranya pelan. perubahan langsung berlaku. penguatan yang lebih besar dapat membuat lebih banyak kebisingan latar belakang ikut masuk di ruangan yang tenang.

windows.ui.alreadyonhome = sudah di beranda

windows.ui.amountsince = { $total }, sejak { $date }

windows.ui.anewlinkfromyourjournalcanbepastedhere = tautan baru dari jurnal Anda dapat ditempel di sini.

windows.ui.anotherpairinglinkcouldnotbeadded = tautan pemasangan lain tidak dapat ditambahkan.

windows.ui.april = April

windows.ui.arg0 = { $leading }· { $arg0 }

windows.ui.arg0arg1 = { $arg0 }
    { $arg1 }

windows.ui.arg0arg1arg2 = { $arg0 } { $arg1 }, { $arg2 }

windows.ui.arg0bytes = { $arg0 } byte

windows.ui.arg0gb = { $arg0 } GB

windows.ui.arg0kb = { $arg0 } KB

windows.ui.arg0kbx75b11ba1 = { $arg0 } KB

windows.ui.arg0mb = { $arg0 } MB

windows.ui.arg0mbxff882f00 = { $arg0 } MB

windows.ui.arg0minago = { $arg0 } mnt lalu

windows.ui.arg0needsattention = { $arg0 } perlu perhatian

windows.ui.arg0ofarg1inyourjournal = { $arg0 } dari { $arg1 } di jurnal Anda

windows.ui.arg0tb = { $arg0 } TB

windows.ui.arg0x211b8ba1 = { $arg0 }%

windows.ui.ascreenshotalreadyinyourjournalstaysthereifyoude = tangkapan layar yang sudah ada di jurnal Anda tetap di sana jika Anda menghapusnya dari folder.

windows.ui.ascreenshotthatsonlycopiedtotheclipboardisntsave = tangkapan layar yang hanya disalin ke papan klip tidak disimpan, jadi tidak ikut masuk.

windows.ui.asegmentisa5minutelocal = segmen adalah paket lokal 5 menit yang tetap ada di sini sampai jurnal Anda menerimanya.

windows.ui.attentionneeded = perlu perhatian

windows.ui.audio = audio

windows.ui.august = Agustus

windows.ui.automaticchecksareoff = pemeriksaan otomatis nonaktif

windows.ui.automaticchecksareon = pemeriksaan otomatis aktif

windows.ui.awindowthatclosesormovescan = jendela yang ditutup atau dipindahkan dapat muncul maksimal satu frame sebelum pengecualian berlaku.

windows.ui.backgrounddatauserestricted = penggunaan data latar belakang dibatasi

windows.ui.browsers = browser

windows.ui.browserstateunavailable = status browser tidak tersedia saat ini. coba lagi sebentar lagi.

windows.ui.change = ubah

windows.ui.checkedjustnow = baru saja diperiksa

windows.ui.checkforupdates = periksa pembaruan

windows.ui.checking = memeriksa…

windows.ui.checkingforupdates = memeriksa pembaruan…

windows.ui.checkingword = memeriksa…

windows.ui.checkingyourjournal = memeriksa jurnal Anda.

windows.ui.chooseafolder = pilih folder.

windows.ui.chooseafolderxdbec742d = pilih folder…

windows.ui.chooseanapptoexclude = pilih aplikasi untuk dikecualikan

windows.ui.choosearunningapp = pilih aplikasi yang sedang berjalan…

windows.ui.choosefiles = pilih file…

windows.ui.choosefolder = pilih folder

windows.ui.choosehowfarbacktostartthenbringthemin = pilih seberapa jauh ke belakang untuk memulai, lalu masukkan tangkapan layarnya.

windows.ui.choosethefolderyourscreenshotssaveto = pilih folder tempat tangkapan layar Anda disimpan

windows.ui.choosewhatstaysoutofyourjournal = pilih apa yang tidak dimasukkan ke jurnal Anda. perubahan langsung berlaku.

windows.ui.claimednotverified = diklaim, belum diverifikasi

windows.ui.clickthenpressyourshortcut = klik, lalu tekan pintasan Anda

windows.ui.closenavigation = tutup navigasi

windows.ui.computersound = suara komputer

windows.ui.computersoundlevel = level suara komputer

windows.ui.confirmthemark = konfirmasi tanda

windows.ui.confirmyourjournalsmarktoopen = konfirmasi tanda jurnal Anda untuk membukanya

windows.ui.connectajournal = hubungkan jurnal

windows.ui.connected = terhubung

windows.ui.connectedto = terhubung ke { $value }

windows.ui.connecting = menghubungkan…

windows.ui.connectingx3d6df245 = menghubungkan

windows.ui.connection = koneksi

windows.ui.connecttoyourjournal = hubungkan ke jurnal Anda

windows.ui.connectyourjournal = hubungkan jurnal Anda

windows.ui.continuethisconnection = lanjutkan koneksi ini

windows.ui.copied = disalin

windows.ui.copythefulllinkfromyourchatandopenitagain = salin tautan lengkap dari obrolan Anda dan buka lagi.

windows.ui.couldnotpausetryagain = tidak dapat menjeda. coba lagi.

windows.ui.couldnotresumetryagain = tidak dapat melanjutkan. coba lagi.

windows.ui.couldnotsavethischoiceitmay = tidak dapat menyimpan pilihan ini. pilihan mungkin berubah setelah mulai ulang. coba lagi.

windows.ui.couldnotsavethisdismissaltryagain = tidak dapat menyimpan penutupan ini. coba lagi.

windows.ui.couldnotsaveturningthisoffitisoffnowbutmayturnon = tidak dapat menyimpan penonaktifan ini. saat ini nonaktif, tetapi mungkin aktif lagi setelah mulai ulang. coba lagi.

windows.ui.couldnotsaveturningthisonitstaysofftryagain = tidak dapat menyimpan pengaktifan ini. tetap nonaktif. coba lagi.

windows.ui.couldnotsaveyoursetupprogresstry = tidak dapat menyimpan progres penyiapan Anda. coba lagi.

windows.ui.couldnotupdatestartatlogin = tidak dapat memperbarui pengaturan buka saat masuk

windows.ui.couldntcheckforupdates = tidak dapat memeriksa pembaruan

windows.ui.couldntcheckforupdatessolstonewas = tidak dapat memeriksa pembaruan. solstone { $v } ditemukan sebelumnya

windows.ui.couldntcountyourscreenshots = tidak dapat menghitung tangkapan layar Anda.

windows.ui.couldntdownloadsolstone = tidak dapat mengunduh solstone { $value }

windows.ui.couldntdownloadupdate = tidak dapat mengunduh pembaruan

windows.ui.couldntfindascreenshotsfolderonthispcchoosethefo = tidak dapat menemukan folder tangkapan layar di PC ini. pilih folder tempat tangkapan layar disimpan.

windows.ui.couldntfinishdiscardingwhatsleft = tidak dapat menyelesaikan pembuangan. sisanya masih di PC ini.

windows.ui.couldntinstallupdate = tidak dapat menginstal pembaruan

windows.ui.couldntloadthesolstoneapps = tidak dapat memuat status aplikasi solstone saat ini.

windows.ui.couldntopenthestorepagein = tidak dapat membuka halaman toko di { $value }. coba lagi sebentar lagi.

windows.ui.couldntopenyourjournal = tidak dapat membuka jurnal Anda.

windows.ui.couldntopenyourjournaltryagain = tidak dapat membuka jurnal Anda. coba lagi.

windows.ui.couldntreachyourjournaloveryour = tidak dapat terhubung ke jurnal Anda melalui jaringan pribadi Anda. gabung ke Wi-Fi yang sama dengan jurnal Anda, lalu coba lagi dengan tautan pemasangan baru dari jurnal Anda.

windows.ui.couldntreadimportsonthisdevicenothinghasbeenremo = tidak dapat membaca impor di PC ini. tidak ada yang dihapus.

windows.ui.couldntreadyoursavedsourcechoices = tidak dapat membaca pilihan sumber yang tersimpan. sumber nonaktif. pilih ulang sumber Anda di pengaturan.

windows.ui.couldntregisterthatshortcut = tidak dapat mendaftarkan pintasan itu

windows.ui.couldntremovethistryagain = tidak dapat mengeluarkan ini. coba lagi.

windows.ui.couldntturntryagain = tidak dapat mengaktifkan ini. coba lagi.

windows.ui.couldntverifyjournalsonothing = tidak dapat memverifikasi jurnal Anda, jadi tidak ada yang terhubung. coba lagi, atau tempel tautan pemasangan.

windows.ui.dayago = { $count ->
   *[other] { $count } hari yang lalu
}

windows.ui.december = Desember

windows.ui.deliveredcount = { $count ->
   *[other] { $count } terkirim
}

windows.ui.desktopactivity = aktivitas desktop

windows.ui.devicechoice = pilihan perangkat

windows.ui.devicepriority = prioritas perangkat

windows.ui.disable = nonaktifkan

windows.ui.dontstartatlogin = jangan buka saat masuk

windows.ui.downloaddeferredconnectionstatusunknown = unduhan ditunda: status koneksi tidak diketahui

windows.ui.downloaddeferredmeteredconnection = unduhan ditunda pada koneksi terukur

windows.ui.downloaddeferredwhileroaming = unduhan ditunda saat roaming

windows.ui.downloadingsolstone = mengunduh solstone { $v }

windows.ui.downloadthelatestfromsolstoneappdownloadwindows = unduh yang terbaru dari solstone.app/download/windows

windows.ui.edgeandfirefoxsettoenglish = Edge dan Firefox yang diatur ke bahasa Inggris

windows.ui.enable = aktifkan

windows.ui.enablethepauseresumeshortcut = aktifkan pintasan jeda / lanjutkan

windows.ui.errorword = kesalahan

windows.ui.esctocancel = esc untuk membatalkan

windows.ui.everypicturesavedinarg0comesinnotonlyyourscreens = setiap gambar yang disimpan di { $arg0 } ikut masuk, bukan hanya tangkapan layar Anda.

windows.ui.everythingisinyourjournal = semuanya ada di jurnal Anda

windows.ui.exclude = kecualikan

windows.ui.exclusionactivity = aktivitas pengecualian

windows.ui.failedtoacquiresetuplock = penyiapan tidak tersedia saat ini. mulai ulang aplikasi solstone lalu coba lagi.

windows.ui.february = Februari

windows.ui.file = file

windows.ui.files = file

windows.ui.finishconnecting = selesaikan koneksi

windows.ui.finishconnectingtoyourjournal = selesaikan koneksi ke jurnal Anda

windows.ui.finishthecurrentconnectionthentryagain = selesaikan koneksi saat ini, lalu coba lagi.

windows.ui.folder = folder

windows.ui.foundjournalpc = jurnal Anda ditemukan di PC ini

windows.ui.from = dari { $value }

windows.ui.frombeforetoday = dari sebelum hari ini

windows.ui.gettingready = menyiapkan…

windows.ui.gettingreadyconnectingtoyourjournal = menyiapkan. menghubungkan ke jurnal Anda.

windows.ui.gettingthisdeviceready = menyiapkan PC ini

windows.ui.globalshortcut = pintasan global

windows.ui.goesalongwithit = yang menyertainya

windows.ui.goodafternoon = selamat siang

windows.ui.goodevening = selamat malam

windows.ui.goodmorning = selamat pagi

windows.ui.holdoneormoreofctrlalt = tahan satu atau beberapa tombol Ctrl, Alt, Shift, atau Win lalu tekan satu tombol.

windows.ui.home = beranda

windows.ui.homex4e7a5cec = ‹ beranda

windows.ui.hourago = { $count ->
   *[other] { $count } jam yang lalu
}

windows.ui.hourscount = { $count ->
   *[other] { $count } j
}

windows.ui.howoftentocheckforupdates = seberapa sering memeriksa pembaruan

windows.ui.idle = tidak ada aktivitas

windows.ui.ifyouhaventyetaddthe = jika Anda belum melakukannya, tambahkan ekstensi solstone ke browser di PC ini. apa yang Anda bagikan masuk ke jurnal Anda.

windows.ui.import = impor

windows.ui.importswaitonthisdeviceuntilyouconnectajournal = impor menunggu di perangkat ini sampai Anda menghubungkan jurnal.

windows.ui.importswaituntilyouconfirmyourjournalsmark = impor menunggu sampai Anda mengonfirmasi tanda jurnal Anda.

windows.ui.importswaituntilyourjournalisupdated = impor menunggu sampai jurnal Anda diperbarui.

windows.ui.inputgain = penguatan input

windows.ui.installing = menginstal…

windows.ui.installingsolstone = menginstal solstone { $v }…

windows.ui.inyourjournal = sampai di jurnal Anda.

windows.ui.inyourjournalchoosepairadeviceandpastethelinkher = di jurnal Anda, pilih "pasangkan perangkat" lalu tempel tautannya di sini.

windows.ui.itinstallsthenexttimethesolstoneappstartsincludi = diinstal saat aplikasi solstone dimulai berikutnya, termasuk saat Anda masuk ke windows

windows.ui.itslargerthanyourjournaltakes = ukurannya lebih besar daripada yang diterima jurnal Anda

windows.ui.january = Januari

windows.ui.journaldetails = detail jurnal

windows.ui.journallastreached = jurnal terakhir dijangkau

windows.ui.journalneedsupdatebeforecantake = jurnal Anda perlu diperbarui sebelum dapat menerima catatan ini. catatan ini menunggu di komputer ini.

windows.ui.journalsync = sinkronisasi jurnal

windows.ui.journalupdateneeded = jurnal perlu diperbarui

windows.ui.journalversion = versi jurnal

windows.ui.july = Juli

windows.ui.june = Juni

windows.ui.keeponwhilepausedorscreenis = tetap aktif saat dijeda atau layar mati

windows.ui.keepprivatewindowsoutofyourjournal = jangan masukkan jendela pribadi ke jurnal Anda: Edge dan Firefox yang diatur ke bahasa Inggris

windows.ui.keptonthispc = disimpan di PC ini

windows.ui.keptonthispcnotreachingyour = disimpan di PC ini, tidak sampai ke jurnal Anda saat ini

windows.ui.key.alt = Alt

windows.ui.key.ctrl = Ctrl

windows.ui.key.shift = Shift

windows.ui.key.space = Spasi

windows.ui.key.win = Win

windows.ui.label = belum dipasangkan. pasangkan untuk menyinkronkan jurnal Anda

windows.ui.lastchecked = terakhir diperiksa

windows.ui.lastreached = terakhir dijangkau

windows.ui.lasttakenin = terakhir diterima

windows.ui.leftout = dikecualikan

windows.ui.madebysolpbc = dibuat oleh sol pbc.

windows.ui.march = Maret

windows.ui.mark = tanda

windows.ui.markunavailable = tanda·tidak tersedia

windows.ui.markunavailablex5acbd11e = tanda · tidak tersedia

windows.ui.may = Mei

windows.ui.microphone = mikrofon

windows.ui.microphonelevel = level mikrofon

windows.ui.microphones = mikrofon

windows.ui.minuteago = { $count ->
   *[other] { $count } menit yang lalu
}

windows.ui.minutescount = { $count ->
   *[other] { $count } mnt
}

windows.ui.moreaboutthis = selengkapnya tentang ini

windows.ui.moreimports = impor lainnya

windows.ui.movedown = pindahkan { $name } ke bawah

windows.ui.moveup = pindahkan { $name } ke atas

windows.ui.n1passwordbitwardenandtheotherpasswordmanager = 1Password, Bitwarden, dan aplikasi pengelola kata sandi lain yang tercantum di pengaturan dikecualikan, tetapi pengelola kata sandi di dalam browser Anda tidak dikecualikan. Anda dapat menjeda kapan saja.

windows.ui.needsattentionword = perlu perhatian

windows.ui.needspermission = perlu izin

windows.ui.next = berikutnya

windows.ui.nextsave = penyimpanan berikutnya

windows.ui.nobrowserconnectednow = tidak ada browser yang terhubung saat ini

windows.ui.nocredentialaccess = PC ini tidak dapat membaca koneksi yang tersimpan. mulai ulang aplikasi solstone lalu coba lagi.

windows.ui.noexclusionsactive = tidak ada pengecualian yang aktif

windows.ui.noidentitypresented = tidak ada identitas yang diberikan

windows.ui.noinputdevice = tidak ada perangkat input

windows.ui.nokeywordsyet = belum ada kata kunci

windows.ui.nolocaljournaltoconnectto = tidak ada jurnal yang ditemukan di PC ini. buka jurnal Anda atau tempel tautan pemasangan.

windows.ui.nomicrophonefound = tidak ada mikrofon yang ditemukan.

windows.ui.nomicrophoneinputdevices = tidak ada perangkat input mikrofon

windows.ui.nomicrophoneisavailableconnectorenableoneinwindo = tidak ada mikrofon yang tersedia. hubungkan atau aktifkan mikrofon di pengaturan suara windows. aplikasi solstone akan mulai menggunakannya dengan sendirinya.

windows.ui.nonedisplay = tidak ada

windows.ui.nootherappsrunning = tidak ada aplikasi lain yang berjalan

windows.ui.noroommorerightnownew = ruang tidak cukup saat ini. halaman baru akan diterima lagi setelah ada ruang.

windows.ui.noshortcutset = belum ada pintasan

windows.ui.nosoundoutputfound = tidak ada keluaran suara yang ditemukan.

windows.ui.nosoundoutputisavailableconnectorenableoneinwind = tidak ada keluaran suara yang tersedia. hubungkan atau aktifkan keluaran suara di pengaturan suara windows. aplikasi solstone akan mulai menggunakannya dengan sendirinya.

windows.ui.notpresented = tidak · diberikan

windows.ui.notanswered = belum dijawab

windows.ui.notavailable = tidak tersedia

windows.ui.notavailablerightnow = tidak tersedia saat ini.

windows.ui.notcheckedforupdatesyet = pembaruan belum pernah diperiksa

windows.ui.notesinjournal = { $count ->
   *[other] { $sent } dari { $found } catatan di jurnal Anda
}

windows.ui.notgoingtoyourjournalrightnoweachonesayswhy = tidak masuk ke jurnal Anda saat ini. masing-masing menyebutkan alasannya.

windows.ui.nothingexcludedyet = belum ada yang dikecualikan

windows.ui.nothingfrombeforetoday = tidak ada dari sebelum hari ini

windows.ui.nothingwassavedonthisdevice = tidak ada yang disimpan di perangkat ini.

windows.ui.nothingyet = belum ada

windows.ui.nothingyetxec5a8da6 = belum ada.

windows.ui.notonthiscomputer = tidak ada di komputer ini

windows.ui.notreachingyourjournalrightnow = tidak dapat terhubung ke jurnal Anda saat ini

windows.ui.notreported = tidak dilaporkan

windows.ui.notyet = belum

windows.ui.nousagedataiseversentupdate = pemeriksaan pembaruan mengambil file pembaruan bertanda tangan dari updates.solstone.app dan meninggalkan log server biasa, seperti saat mengunjungi situs web mana pun. tidak ada data penggunaan yang dikirim.

windows.ui.november = November

windows.ui.october = Oktober

windows.ui.offline = offline

windows.ui.onlywhatthesolstoneappcantellisascreenshotcomesi = hanya yang dapat dikenali aplikasi solstone sebagai tangkapan layar yang masuk.

windows.ui.onthesitesyouallowthesolstoneextensiontakesinthe = di situs yang Anda izinkan, ekstensi solstone menerima teks dan tata letak kasar halaman, dan semuanya masuk ke jurnal Anda.

windows.ui.onthisdevice = di perangkat ini

windows.ui.openfolder = buka folder

windows.ui.opennavigation = buka navigasi

windows.ui.opensettings = buka pengaturan

windows.ui.opensoundsettings = buka pengaturan suara

windows.ui.openwindowssettings = buka pengaturan windows

windows.ui.otherfilesinarg0staywheretheyare = file lain di { $arg0 } tetap berada di tempatnya.

windows.ui.pageaddresses = alamat halaman

windows.ui.pageaddressesedgeandchrome = alamat halaman (Edge dan Chrome)

windows.ui.pairagain = pasangkan lagi

windows.ui.pairedwith = dipasangkan dengan { $value }

windows.ui.pairing = pemasangan

windows.ui.pairingcancellednothingthispchaskept = pemasangan dibatalkan. tempel tautan baru dari jurnal Anda saat Anda siap.

windows.ui.pairingdidntgothroughgeta = pemasangan tidak berhasil. dapatkan tautan pemasangan baru dari jurnal Anda dan coba lagi.

windows.ui.pairinglinkfromyourjournal = tautan pemasangan dari jurnal Anda

windows.ui.pairthispctoyourjournalto = pasangkan PC ini ke jurnal Anda untuk membukanya

windows.ui.pairtodelivertoyourjournal = pasangkan untuk memasukkan ke jurnal Anda

windows.ui.pairwithyourjournalfirst = pasangkan dengan jurnal Anda terlebih dulu

windows.ui.partvaultcantberead = sebagian vault ini tidak dapat dibaca. periksa izin pada folder di dalamnya. bagian lain dari vault terus masuk ke jurnal Anda.

windows.ui.pausedhoursleft = { $count ->
   *[other] dijeda, tersisa { $count } j
}

windows.ui.pausedhoursminutesleft = dijeda, tersisa { $hours } { $minutes }

windows.ui.pausedlessthanaminuteleft = dijeda, tersisa kurang dari satu menit

windows.ui.pausedminutesleft = { $count ->
   *[other] dijeda, tersisa { $count } mnt
}

windows.ui.pauseduntilyouresume = dijeda sampai Anda melanjutkan

windows.ui.pausedwiththerestofthesolstone = dijeda bersama bagian lain dari aplikasi solstone. menjeda tidak menahan apa yang sudah diterima.

windows.ui.pausedword = dijeda

windows.ui.pausedxa7a9dc5b = dijeda

windows.ui.pauseresume = jeda / lanjutkan

windows.ui.pausesallsources = tombol ini menjeda semua sumber.

windows.ui.pendingcount = { $count ->
   *[other] { $count } menunggu
}

windows.ui.placeholder = tempel tautan pemasangan

windows.ui.placeholder2 = kata kunci, mis. perbankan

windows.ui.pressyourshortcut = tekan pintasan Anda…

windows.ui.previewpaused = pratinjau dijeda

windows.ui.privacy = privasi

windows.ui.privatewindows = jendela pribadi

windows.ui.progresstext = langkah { $stepnum } dari { $totalsteps }

windows.ui.quitsolstone = keluar dari solstone

windows.ui.readytosetupword = siap diatur

windows.ui.recent = terbaru

windows.ui.relaunchtoinstall = mulai ulang untuk menginstal

windows.ui.remove = keluarkan { $value }

windows.ui.removearg0 = keluarkan { $arg0 }?

windows.ui.removex7e5608ab = keluarkan

windows.ui.restartintake = mulai ulang penerimaan

windows.ui.retrying = { $value } mencoba lagi

windows.ui.saveacopyofrecentlogs = simpan salinan log terbaru

windows.ui.savedonthisdevicearg0 = disimpan di perangkat ini: { $arg0 }

windows.ui.savingonthisdevicearg0ofarg1 = menyimpan di perangkat ini: { $arg0 } dari { $arg1 }

windows.ui.screen = layar

windows.ui.screenalsoaddstheappsyouuse = layar juga menambahkan aplikasi yang Anda gunakan, beserta judul jendela dan alamat halaman, ke jurnal Anda. Anda dapat menonaktifkannya di pengaturan.

windows.ui.screenarg0computersoundarg1micarg2desktopactivit = layar: { $arg0 } · suara komputer: { $arg1 } · mikrofon: { $arg2 } · aktivitas desktop: { $arg3 }

windows.ui.screenpreview = pratinjau layar

windows.ui.screenshots = tangkapan layar

windows.ui.screenshotsalreadyinyourjournalarentbroughtinaga = tangkapan layar yang sudah ada di jurnal Anda tidak dimasukkan lagi.

windows.ui.screenshotsinjournal = { $count ->
   *[other] { $done } dari { $total } tangkapan layar di jurnal Anda
}

windows.ui.screenshotsyoutakewhileitspauseddontcomein = tangkapan layar yang Anda ambil saat dijeda tidak masuk.

windows.ui.segmentsthathavenotreachedyourjournal = segmen yang belum sampai ke jurnal Anda tetap berada di PC ini sampai jurnal Anda mengonfirmasi penerimaan, atau sampai Anda memilih untuk menghapus item yang ditahan di detail teknis.

windows.ui.selecteddevice = perangkat yang dipilih

windows.ui.sendingtoyourjournal = mengirim ke jurnal Anda.

windows.ui.sendingword = mengirim

windows.ui.september = September

windows.ui.set = atur

windows.ui.settingupword = menyiapkan

windows.ui.setupconnectionchanged = koneksi berubah saat menyiapkan. mulai lagi dari jurnal Anda.

windows.ui.setupisbusytryagainina = penyiapan sedang sibuk. coba lagi sebentar lagi.

windows.ui.setupprogresscouldnotbesaved = progres penyiapan tidak dapat disimpan di PC ini. periksa ruang kosong lalu coba lagi.

windows.ui.setupsequenceisunavailableinthisbuild = penyiapan terpandu tidak tersedia di versi aplikasi solstone ini. hubungkan dari jurnal Anda saja.

windows.ui.setupunavailable = penyiapan tidak tersedia saat ini. mulai ulang aplikasi solstone lalu coba lagi.

windows.ui.sharesoundfromthiscomputer = bagikan suara dari PC ini

windows.ui.shareyourscreen = bagikan layar Anda

windows.ui.shortcut = pintasan

windows.ui.shortcutsetbutturnedoff = pintasan diatur tetapi nonaktif

windows.ui.skip = lewati

windows.ui.sofar = sejauh ini

windows.ui.solstoneappcantreadvault = aplikasi solstone tidak dapat membaca vault ini. periksa apakah foldernya ada dan drive tempatnya berada terhubung. tidak ada yang berubah di jurnal Anda selama vault tidak dapat dijangkau.

windows.ui.solstoneappcouldntsaveits = aplikasi solstone tidak dapat menyimpan posisinya untuk vault ini. periksa apakah komputer ini memiliki ruang kosong.

windows.ui.solstoneappdidntfindvault = aplikasi solstone tidak menemukan vault di komputer ini. pilih foldernya saja.

windows.ui.solstoneapptakesnotesonevault = aplikasi solstone menerima catatan dari satu vault di komputer ini. semuanya masuk ke jurnal Anda, lalu setiap catatan saat berubah. vault Anda tetap seperti semula.

windows.ui.solstonearg0installsthenexttimethesolstoneappsta = solstone { $arg0 } diinstal saat aplikasi solstone dimulai berikutnya, termasuk saat Anda masuk ke windows

windows.ui.solstoneisavailable = solstone { $v } tersedia

windows.ui.solstoneisreadytoinstall = solstone { $v } siap diinstal

windows.ui.solstonereadyinstall = solstone siap diinstal

windows.ui.somenotescouldntgointo = beberapa catatan tidak dapat masuk ke jurnal Anda. aplikasi solstone mencobanya lagi saat dimulai berikutnya.

windows.ui.somethingansweredpcatisnt = sesuatu menjawab PC ini di { $value }, dan itu bukan jurnal yang dipasangkan dengan PC ini. ini mungkin perangkat lain yang sekarang menggunakan alamat itu, atau jurnal Anda jika identitasnya diatur ulang. jika tanda di bawah "yang menjawab" cocok dengan yang ditampilkan jurnal Anda sekarang, pasangkan PC ini lagi.

windows.ui.somethingansweredpcthroughrelayisn = sesuatu menjawab PC ini melalui relai, dan itu bukan jurnal yang dipasangkan dengan PC ini. ini kurang pasti dibandingkan koneksi langsung. jika tanda di bawah "yang menjawab" cocok dengan yang ditampilkan jurnal Anda sekarang, pasangkan PC ini lagi; jika tidak, jangan pasangkan dengannya.

windows.ui.somethingotherthanyourjournalansweredcompare = sesuatu selain jurnal Anda yang menjawab

windows.ui.somethingyouwereaddingdidntfinishsavingadditagai = sesuatu yang sedang Anda tambahkan tidak selesai disimpan. tambahkan lagi.

windows.ui.sourcesetupisunfinished = selesaikan penyiapan sumber Anda, lalu coba lagi.

windows.ui.startfromtoday = mulai dari hari ini

windows.ui.state = status

windows.ui.status = status

windows.ui.storage = penyimpanan

windows.ui.storagelocation = lokasi penyimpanan

windows.ui.storeappsallappsfromthemicrosoft = aplikasi Store (semua). aplikasi dari Microsoft Store berbagi satu entri, jadi mengecualikan entri itu berarti mengecualikan semuanya

windows.ui.storedlocally = { $value } disimpan secara lokal

windows.ui.storedonthispc = disimpan di PC ini

windows.ui.sync = sinkronisasi

windows.ui.syncingtoyourjournal = menyinkronkan ke jurnal Anda…

windows.ui.takeoutphotos.action.addmissingparts = tambahkan bagian yang hilang…

windows.ui.takeoutphotos.action.addmoreparts = tambahkan bagian lagi…

windows.ui.takeoutphotos.action.cancel = batal

windows.ui.takeoutphotos.action.cancelimport = batalkan impor

windows.ui.takeoutphotos.action.cancelscan = batalkan pemindaian

windows.ui.takeoutphotos.action.chooseanotherfolder = pilih folder lain…

windows.ui.takeoutphotos.action.choosearchives = pilih bagian arsip…

windows.ui.takeoutphotos.action.chooseexporttoresume = pilih ekspor untuk dilanjutkan…

windows.ui.takeoutphotos.action.choosefolder = pilih folder yang sudah diekstrak…

windows.ui.takeoutphotos.action.close = tutup

windows.ui.takeoutphotos.action.dismiss = tutup

windows.ui.takeoutphotos.action.done = selesai

windows.ui.takeoutphotos.action.locateexport = cari ekspor…

windows.ui.takeoutphotos.action.openreview = tinjau di jurnal Anda

windows.ui.takeoutphotos.action.remove = keluarkan

windows.ui.takeoutphotos.action.removea11y = keluarkan { $name } dari pilihan

windows.ui.takeoutphotos.action.rescantoresume = pindai ulang untuk melanjutkan

windows.ui.takeoutphotos.action.scanagain = pindai lagi

windows.ui.takeoutphotos.action.scanexport = pindai ekspor

windows.ui.takeoutphotos.action.startfreshscan = mulai pemindaian baru

windows.ui.takeoutphotos.action.stophere = berhenti di sini

windows.ui.takeoutphotos.action.tryagain = coba lagi

windows.ui.takeoutphotos.action.viewinjournal = lihat di jurnal Anda

windows.ui.takeoutphotos.availability.featuredisabled = pemindaian foto Google Takeout belum siap di build ini. ekspor Anda tetap di tempatnya dan tidak disalin.

windows.ui.takeoutphotos.availability.markunconfirmed = konfirmasi tanda jurnal Anda sebelum memindai ekspor Google Takeout. tidak ada yang masuk ke jurnal Anda sampai Anda melakukannya.

windows.ui.takeoutphotos.availability.offline = jurnal Anda tidak dapat dijangkau saat ini. aplikasi solstone memerlukan jurnal Anda untuk memilih foto berkesan mana yang akan dimasukkan. coba lagi setelah terhubung.

windows.ui.takeoutphotos.availability.serviceunavailable = pemindaian foto Google Takeout tidak tersedia saat ini. ekspor Anda tetap di tempatnya dan tidak disalin.

windows.ui.takeoutphotos.availability.unpaired = hubungkan jurnal untuk mengimpor foto Google Takeout. jurnal Anda memilih foto berkesan mana yang akan dimasukkan.

windows.ui.takeoutphotos.cancelconfirm.heading = berhenti memasukkan foto?

windows.ui.takeoutphotos.cancelconfirm.keepgoing = lanjutkan

windows.ui.takeoutphotos.cancelconfirm.matched = { $count ->
   *[other] { $display } foto sudah cocok dengan foto di jurnal Anda dan tetap terkait.
}

windows.ui.takeoutphotos.cancelconfirm.received = { $count ->
   *[other] { $display } foto sudah sampai di jurnal Anda dan tetap di sana; Anda dapat meninjau impor ini atau menghapus foto satu per satu di jurnal Anda.
}

windows.ui.takeoutphotos.cancelconfirm.remaining = { $count ->
   *[other] { $display } foto tersisa tidak akan dimasukkan.
}

windows.ui.takeoutphotos.cancelconfirm.stop = berhenti memasukkan foto

windows.ui.takeoutphotos.cancelconfirm.untouched = ekspor Anda tetap tidak tersentuh.

windows.ui.takeoutphotos.cancelled.bodynone = tidak ada yang ditambahkan ke jurnal Anda. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.cancelled.heading = impor dibatalkan

windows.ui.takeoutphotos.cancelled.nomore = tidak ada lagi foto yang akan masuk. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.cancelled.received = { $count ->
   *[other] { $display } foto yang sudah sampai tetap di jurnal Anda.
}

windows.ui.takeoutphotos.cancelled.stoppedheading = impor dihentikan

windows.ui.takeoutphotos.completed.availability = { $count ->
   *[other] foto yang disimpan jurnal Anda muncul pada hari masing-masing setelah jurnal Anda mendeskripsikannya.
}

windows.ui.takeoutphotos.completed.localdups = { $count ->
   *[other] { $display } salinan duplikat di dalam ekspor ini digabung secara lokal.
}

windows.ui.takeoutphotos.completed.maincopyplain = ekspor Anda tetap di tempatnya sebagai salinan utama Anda.

windows.ui.takeoutphotos.completed.maincopyreceived = ekspor Anda tetap di tempatnya sebagai salinan utama Anda. Anda dapat meninjau impor ini atau menghapus foto satu per satu di jurnal Anda.

windows.ui.takeoutphotos.completed.matched.allbody = { $count ->
   *[other] semua { $display } foto yang dipilih cocok dengan foto yang sudah ada di jurnal Anda dan dikaitkan tanpa menambahkan salinan lain.
}

windows.ui.takeoutphotos.completed.matched.heading = foto Google Takeout cocok

windows.ui.takeoutphotos.completed.matched.partialbody = { $count ->
   *[other] { $display } foto yang dipilih cocok dengan foto yang sudah ada di jurnal Anda dan dikaitkan tanpa menambahkan salinan lain.
}

windows.ui.takeoutphotos.completed.otherleftout = { $count ->
    *[other] { $display } foto lain yang dipilih sebelumnya tidak disertakan di jurnal Anda dan tetap tidak disertakan.
}

windows.ui.takeoutphotos.completed.othermatched = { $count ->
    *[other] { $display } foto lain yang dipilih cocok dengan foto yang sudah ada di jurnal Anda dan dikaitkan tanpa menambahkan salinan lain.
}

windows.ui.takeoutphotos.completed.othersuppressed = { $count ->
    *[other] { $display } foto lain yang dipilih sebelumnya dikeluarkan dari jurnal Anda dan tetap tidak disertakan.
}

windows.ui.takeoutphotos.completed.received.heading = foto Google Takeout diterima

windows.ui.takeoutphotos.completed.received.plain = { $count ->
   *[other] { $display } foto sampai di jurnal Anda.
}

windows.ui.takeoutphotos.completed.received.single = { $count ->
   *[other] { $display } foto sampai di jurnal Anda ({ $date }).
}

windows.ui.takeoutphotos.completed.received.span = { $display } foto sampai di jurnal Anda ({ $earliest } hingga { $latest }).

windows.ui.takeoutphotos.completed.stayedout.allleftout = { $count ->
   *[other] semua { $display } foto yang dipilih sebelumnya tidak disertakan di jurnal Anda dan tetap tidak disertakan.
}

windows.ui.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
    *[other] semua { $display } foto yang dipilih sebelumnya dikeluarkan dari jurnal Anda dan tetap tidak disertakan.
}

windows.ui.takeoutphotos.completed.stayedout.heading = tidak ada foto baru yang ditambahkan

windows.ui.takeoutphotos.destination = tujuan

windows.ui.takeoutphotos.details.leftoutreceipt = { $count ->
   *[other] { $display } sebelumnya tidak disertakan di jurnal Anda (tetap tidak disertakan)
}

windows.ui.takeoutphotos.details.linked = { $count ->
   *[other] { $display } cocok dengan yang sudah ada di jurnal Anda (dikaitkan)
}

windows.ui.takeoutphotos.details.localdups = { $count ->
    *[other] { $display } salinan duplikat digabung dalam ekspor
}

windows.ui.takeoutphotos.details.otherleftout = { $count ->
   *[other] { $display } item lain tidak disertakan
}

windows.ui.takeoutphotos.details.summary = detail impor

windows.ui.takeoutphotos.details.suppressed = { $count ->
    *[other] { $display } sebelumnya dikeluarkan dari jurnal Anda (tetap tidak disertakan)
}

windows.ui.takeoutphotos.details.unreadable = { $count ->
   *[other] { $display } item yang tidak dapat dibaca dilewati
}

windows.ui.takeoutphotos.details.unsupported = { $count ->
   *[other] { $display } foto dalam format yang tidak didukung dilewati
}

windows.ui.takeoutphotos.discovery.a11y.scanphotos = tinjau dan pindai foto dari { $name }

windows.ui.takeoutphotos.discovery.action.scanphotos = pindai foto…

windows.ui.takeoutphotos.discovery.guarantee = dipindai di tempatnya. seluruh arsip tidak disalin, hanya foto berkesan yang masuk, dan ekspor Anda tetap menjadi salinan utama.

windows.ui.takeoutphotos.discovery.kindphotos = kemungkinan ekspor Google Foto

windows.ui.takeoutphotos.discovery.kindphotosmixedexport = kemungkinan ekspor Google Foto · ekspor campuran

windows.ui.takeoutphotos.discovery.kindphotosmixedzip = kemungkinan ekspor Google Foto · ZIP campuran

windows.ui.takeoutphotos.discovery.mixedcaveat = produk Google Takeout lain dalam ekspor ini tidak diimpor di sini. untuk memasukkan produk Google Takeout lain yang didukung, minta ekspor terpisah tanpa Google Foto.

windows.ui.takeoutphotos.discovery.reasonphotos = daftar ZIP cocok dengan Google Foto.

windows.ui.takeoutphotos.discovery.reasonphotosgroup = { $count ->
   *[other] daftar ZIP cocok dengan Google Foto di { $display } bagian.
}

windows.ui.takeoutphotos.empty.noeligible.body = aplikasi solstone tidak menemukan foto JPEG atau PNG yang memenuhi syarat untuk diperiksa di ekspor ini. ekspor Anda tetap tidak tersentuh.

windows.ui.takeoutphotos.empty.noeligible.heading = tidak ada foto yang memenuhi syarat untuk diperiksa

windows.ui.takeoutphotos.empty.nomemorable.body = { $count ->
   *[other] tidak ada foto berkesan yang ditemukan dari { $display } foto yang diperiksa. ekspor Anda tetap tidak tersentuh.
}

windows.ui.takeoutphotos.empty.nomemorable.heading = tidak ada foto berkesan untuk dimasukkan

windows.ui.takeoutphotos.empty.nophotos.body = aplikasi solstone tidak menemukan file foto untuk diperiksa di ekspor ini. ekspor Anda tetap tidak tersentuh.

windows.ui.takeoutphotos.empty.nophotos.heading = tidak ada foto ditemukan untuk diperiksa

windows.ui.takeoutphotos.failed.archive.body = satu atau beberapa bagian arsip tampak rusak atau tidak lengkap. unduh ulang bagian yang terdampak atau minta ekspor baru dari Google Takeout, lalu coba lagi. tidak ada yang disalin.

windows.ui.takeoutphotos.failed.archive.bodypartial = satu atau beberapa bagian arsip tampak rusak atau tidak lengkap. unduh ulang bagian yang terdampak atau minta ekspor baru dari Google Takeout, lalu pindai ulang untuk memasukkan foto yang tersisa. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.failed.archive.heading = tidak dapat membaca arsip ini

windows.ui.takeoutphotos.failed.encrypted.body = aplikasi solstone tidak dapat memindai arsip yang dilindungi kata sandi. ekstrak terlebih dulu lalu pilih foldernya. tidak ada yang disalin.

windows.ui.takeoutphotos.failed.encrypted.heading = tidak dapat membaca arsip terenkripsi

windows.ui.takeoutphotos.failed.folder.body = aplikasi solstone tidak dapat menyelesaikan pembacaan folder ini. pastikan folder berisi file lokal yang dapat dibaca tanpa pintasan, alias, atau placeholder khusus cloud, lalu coba lagi. tidak ada yang disalin.

windows.ui.takeoutphotos.failed.folder.bodypartial = aplikasi solstone tidak dapat menyelesaikan pembacaan folder ini. pastikan folder berisi file lokal yang dapat dibaca tanpa pintasan, alias, atau placeholder khusus cloud, lalu pindai ulang untuk memasukkan foto yang tersisa. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.failed.folder.heading = tidak dapat membaca folder ekspor ini

windows.ui.takeoutphotos.failed.generic.body = terjadi kesalahan sebelum impor selesai. ekspor Anda tetap di tempatnya dan tidak disalin.

windows.ui.takeoutphotos.failed.generic.bodypartial = terjadi kesalahan sebelum impor selesai. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.failed.generic.heading = tidak dapat menyelesaikan impor foto Google Takeout

windows.ui.takeoutphotos.failed.limit.body = ekspor ini memiliki lebih banyak file atau data daripada yang dapat ditangani satu impor di tempatnya. minta ekspor lengkap dari Google Takeout yang cakupannya lebih sempit, jangan menghilangkan bagian bernomor. tidak ada yang disalin.

windows.ui.takeoutphotos.failed.limit.bodypartial = ekspor ini melampaui batas untuk satu impor di tempatnya. minta ekspor lengkap dari Google Takeout yang cakupannya lebih sempit, jangan menghilangkan bagian bernomor. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.failed.limit.heading = ekspor terlalu besar untuk diimpor sekaligus

windows.ui.takeoutphotos.failed.limittgz.body = ekspor TGZ ini melampaui batas untuk impor TGZ. ekstrak terlebih dahulu dan pilih foldernya, atau minta ekspor ZIP atau ekspor lengkap dari Google Takeout yang cakupannya lebih sempit. tidak ada yang disalin.

windows.ui.takeoutphotos.failed.limittgz.bodypartial = ekspor TGZ ini melampaui batas untuk impor TGZ. ekstrak terlebih dahulu dan pilih foldernya, atau minta ekspor ZIP atau ekspor lengkap dari Google Takeout yang cakupannya lebih sempit untuk memasukkan foto yang tersisa. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.failed.limittgz.heading = ekspor terlalu besar untuk impor TGZ

windows.ui.takeoutphotos.failed.space.body = kosongkan ruang di tempat jurnal Anda berada, lalu mulai lagi. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.failed.space.bodypartial = kosongkan ruang di tempat jurnal Anda berada, lalu pindai ulang ekspor yang tidak berubah untuk memasukkan sisanya. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.failed.space.heading = ruang tidak cukup untuk jurnal Anda

windows.ui.takeoutphotos.heading = foto Google Takeout

windows.ui.takeoutphotos.how.b1 = dari bagian ZIP atau TGZ Anda atau folder ekspor yang sudah diekstrak, aplikasi solstone membaca secara lokal tanggal foto, lokasi, favorit, serta apakah item merupakan tangkapan layar, dibagikan, atau berada di tong sampah.

windows.ui.takeoutphotos.how.b2 = jurnal Anda memilih foto berkesan mana yang termasuk dalam hari-hari Anda hanya dari detail tersebut; jalur file, nama file, nama album, dan daftar orang tetap berada di PC ini.

windows.ui.takeoutphotos.how.b3 = tidak ada gambar foto yang masuk ke jurnal Anda sampai Anda mengonfirmasi, dan setelah itu hanya salinan kecil dari foto yang dipilih yang masuk.

windows.ui.takeoutphotos.how.b4 = foto yang dibagikan tidak disertakan kecuali Anda menandainya sebagai favorit.

windows.ui.takeoutphotos.how.b5 = versi ini membaca foto JPEG dan PNG; video dilewati, dan format foto lain seperti HEIC dilewati serta dihitung.

windows.ui.takeoutphotos.how.b6 = arsip TGZ memerlukan pembacaan lokal kedua untuk foto yang dipilih setelah Anda mengonfirmasi.

windows.ui.takeoutphotos.how.b7 = placeholder khusus cloud tidak diunduh, dan ini tidak pernah masuk ke Google atau terus memeriksa ekspor Anda dengan sendirinya.

windows.ui.takeoutphotos.how.trigger = cara kerja pemindaian

windows.ui.takeoutphotos.interrupted.changedheading = dijeda · ekspor berubah

windows.ui.takeoutphotos.interrupted.changedscanbody = karena ekspor berubah selama pemindaian, mulai pemindaian baru. tidak ada yang masuk ke jurnal Anda.

windows.ui.takeoutphotos.interrupted.changedtransferbody = karena ekspor berubah sejak pemindaian, mulai pemindaian baru untuk memasukkan foto yang tersisa.

windows.ui.takeoutphotos.interrupted.errorbodyinplace = sesuatu memutus impor ini sebelum selesai. pindai ulang ekspor yang tidak berubah dan konfirmasi lagi untuk memasukkan foto yang tersisa.

windows.ui.takeoutphotos.interrupted.errorbodyrechoose = sesuatu memutus impor ini sebelum selesai. pilih lagi ekspor yang tidak berubah untuk memindai ulang dan mengonfirmasi untuk memasukkan foto yang tersisa.

windows.ui.takeoutphotos.interrupted.journalerror.title = impor perlu perhatian

windows.ui.takeoutphotos.interrupted.missingbody = hubungkan kembali drive atau cari ekspor yang tidak berubah untuk memindai ulang dan menyelesaikan pemasukan sisanya.

windows.ui.takeoutphotos.interrupted.missingheading = tidak dapat melanjutkan · ekspor tidak ditemukan

windows.ui.takeoutphotos.interrupted.offlineautobody = dilanjutkan otomatis jika jurnal Anda terhubung kembali sebelum proses ini kedaluwarsa; jika tidak, Anda dapat memindai ulang ekspor yang tidak berubah untuk menyelesaikannya.

windows.ui.takeoutphotos.interrupted.offlineautoheading = dijeda · menunggu jurnal Anda

windows.ui.takeoutphotos.interrupted.offlinemanualheading = dijeda · jurnal tidak dapat dijangkau

windows.ui.takeoutphotos.interrupted.offlinemanualinplacebody = jurnal Anda tidak dapat dijangkau. setelah terhubung kembali, pindai ulang ekspor yang tidak berubah dan konfirmasi lagi untuk memasukkan foto yang tersisa.

windows.ui.takeoutphotos.interrupted.offlinemanualrechoosebody = jurnal Anda tidak dapat dijangkau. setelah terhubung kembali, pilih lagi ekspor yang tidak berubah untuk memindai ulang dan mengonfirmasi untuk memasukkan foto yang tersisa.

windows.ui.takeoutphotos.interrupted.restartbodyinplace = { $count ->
    *[other] { $display } foto tersisa untuk dimasukkan. pindai ulang ekspor yang tidak berubah dan konfirmasi lagi untuk memasukkan sisanya.
}

windows.ui.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
    *[other] { $display } foto tersisa untuk dimasukkan. pilih lagi ekspor yang tidak berubah untuk memindai ulang dan mengonfirmasi untuk memasukkan sisanya.
}

windows.ui.takeoutphotos.interrupted.restartbodyunknown = impor Anda sebelumnya tidak selesai. pilih lagi ekspor yang tidak berubah untuk memindai ulang dan mengonfirmasi untuk memasukkan foto yang tersisa.

windows.ui.takeoutphotos.interrupted.restartheadingcounts = { $count ->
   *[other] impor dijeda pada { $doneDisplay } dari { $totalDisplay } foto yang dipilih
}

windows.ui.takeoutphotos.interrupted.restartheadingplain = impor dijeda

windows.ui.takeoutphotos.interrupted.scanbody = tidak ada yang masuk ke jurnal Anda. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.interrupted.scanheading = pemindaian tidak selesai

windows.ui.takeoutphotos.issue.cloud.body = aplikasi solstone tidak akan membuka placeholder khusus cloud agar tidak memicu unduhan. unduh seluruh ekspor secara lokal terlebih dahulu, lalu pilih lagi.

windows.ui.takeoutphotos.issue.cloud.heading = { $count ->
   *[other] { $display } file belum diunduh ke PC ini
}

windows.ui.takeoutphotos.issue.gap.bodyplural = Google Takeout dapat menaruh foto di satu bagian dan file tanggalnya di bagian lain. tambahkan bagian { $missing } sebelum memindai agar foto cocok dengan file tanggalnya di seluruh bagian.

windows.ui.takeoutphotos.issue.gap.bodysingular = Google Takeout dapat menaruh foto di satu bagian dan file tanggalnya di bagian lain. tambahkan bagian { $missing } sebelum memindai agar foto cocok dengan file tanggalnya di seluruh bagian.

windows.ui.takeoutphotos.issue.gap.headingplural = bagian { $missing } tidak ada

windows.ui.takeoutphotos.issue.gap.headingsingular = bagian { $missing } tidak ada

windows.ui.takeoutphotos.issue.location.body = pilih file atau folder di drive lokal, bukan pintasan, alias, atau folder jaringan. tidak ada yang disalin.

windows.ui.takeoutphotos.issue.location.heading = lokasi ekspor tidak didukung

windows.ui.takeoutphotos.issue.mixed.body = dari satu ekspor Google Takeout, pilih bagian ZIP atau TGZ bernomor yang berbeda-beda.

windows.ui.takeoutphotos.issue.mixed.heading = bagian ini tidak dapat dipindai bersama

windows.ui.takeoutphotos.issue.notphotos.body = aplikasi solstone tidak menemukan ekspor Google Foto di pilihan Anda. file Anda tetap tidak tersentuh.

windows.ui.takeoutphotos.issue.notphotos.bodysuggested = ini tampak seperti { $kind }, bukan Google Foto. pilih dengan "pilih file…" sebagai gantinya.

windows.ui.takeoutphotos.issue.notphotos.heading = tidak ada Google Foto ditemukan di sini

windows.ui.takeoutphotos.issue.pickerlimit.body = Anda dapat memilih hingga 128 bagian arsip sekaligus, jadi pilihan ini dibersihkan, termasuk bagian yang dipilih sebelumnya. pilih lagi semua bagian dalam batch hingga 128 dengan "tambahkan bagian lagi…" sebelum memulai satu pemindaian. batas ini tidak berarti Anda memerlukan ekspor baru, dan impor sebelumnya maupun impor yang dijeda tetap tidak tersentuh.

windows.ui.takeoutphotos.issue.pickerlimit.heading = terlalu banyak bagian arsip dipilih sekaligus

windows.ui.takeoutphotos.issue.unreadable.body = aplikasi solstone tidak dapat membuka ekspor lokal ini. periksa apakah file dapat dibaca di drive lokal lalu coba lagi. tidak ada yang disalin.

windows.ui.takeoutphotos.issue.unreadable.heading = tidak dapat membaca pilihan Anda

windows.ui.takeoutphotos.picker.helper = pilih semua bagian ZIP atau TGZ dari satu ekspor, atau pilih folder Google Takeout yang sudah diekstrak.

windows.ui.takeoutphotos.preparing.archives = { $count ->
   *[other] { $display } bagian arsip dipilih ({ $size })
}

windows.ui.takeoutphotos.preparing.folder = folder ekspor yang sudah diekstrak: { $folder }

windows.ui.takeoutphotos.preparing.tgznote = bagian TGZ dibaca dari awal sampai akhir, jadi pemindaian dan pemasukan foto yang dipilih masing-masing membaca arsip satu kali secara lokal.

windows.ui.takeoutphotos.preparing.unknowntotal = { $count ->
   *[other] bagian { $parts } dipilih. Google Takeout tidak menyebutkan jumlah total bagian dalam satu ekspor, jadi tambahkan bagian yang tersisa sebelum memindai.
}

windows.ui.takeoutphotos.prescan.disclosure = ekspor Anda tetap di tempatnya dan tetap menjadi salinan utama Anda. aplikasi solstone tidak pernah menyalin seluruh arsip, dan hanya foto berkesan yang masuk sebagai salinan kecil. ekspor besar dapat memerlukan waktu cukup lama untuk dibaca secara lokal.

windows.ui.takeoutphotos.recap.leftout = { $count ->
   *[other] { $display } foto yang dipilih sebelumnya tidak disertakan di jurnal Anda dan tetap tidak disertakan.
}

windows.ui.takeoutphotos.recap.matched = { $count ->
   *[other] { $display } foto yang dipilih cocok dengan foto yang sudah ada di jurnal Anda dan tetap terkait.
}

windows.ui.takeoutphotos.recap.none = belum ada foto baru yang sampai.

windows.ui.takeoutphotos.recap.received = { $count ->
   *[other] { $display } foto sudah sampai di jurnal Anda dan tetap di sana.
}

windows.ui.takeoutphotos.recap.suppressed = { $count ->
    *[other] { $display } foto yang dipilih sebelumnya dikeluarkan dari jurnal Anda dan tetap tidak disertakan.
}

windows.ui.takeoutphotos.review.body = pemindaian selesai. tinjau foto yang dipilih, rentang tanggal, dan detail di jurnal Anda sebelum ada yang masuk. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.review.bodyresuming = pemindaian ulang ekspor Anda yang tidak berubah selesai. konfirmasi di jurnal Anda untuk memasukkan foto yang tersisa. ekspor Anda tetap di tempatnya.

windows.ui.takeoutphotos.review.heading = siap ditinjau di jurnal Anda

windows.ui.takeoutphotos.review.headingresuming = siap dikonfirmasi di jurnal Anda

windows.ui.takeoutphotos.scan.localdetail = membaca detail foto dan mencocokkan tanggal secara lokal. belum ada foto yang dimasukkan.

windows.ui.takeoutphotos.scan.localheading = memindai ekspor Anda di tempatnya…

windows.ui.takeoutphotos.scan.partcounter = bagian { $done } dari { $total }

windows.ui.takeoutphotos.scan.photoschecked = { $count ->
   *[other] { $display } foto diperiksa
}

windows.ui.takeoutphotos.scan.photosfound = { $count ->
   *[other] { $display } foto ditemukan
}

windows.ui.takeoutphotos.scan.selectingdetail = jurnal Anda sedang memilih foto mana yang termasuk dalam hari-hari Anda dari detail tersebut. belum ada foto yang dimasukkan.

windows.ui.takeoutphotos.scan.selectingheading = memilih foto berkesan bersama jurnal Anda…

windows.ui.takeoutphotos.scan.unreadableskipped = { $count ->
   *[other] { $display } item yang tidak dapat dibaca dilewati
}

windows.ui.takeoutphotos.scan.unsupportedskipped = { $count ->
   *[other] { $display } foto dalam format yang tidak didukung dilewati
}

windows.ui.takeoutphotos.tile.attention = foto Google Takeout · buka impor untuk melihat alasannya

windows.ui.takeoutphotos.tile.paused = foto Google Takeout

windows.ui.takeoutphotos.tile.review = tinjau foto Google Takeout

windows.ui.takeoutphotos.tile.scanning = foto Google Takeout

windows.ui.takeoutphotos.tile.scanningword = memindai

windows.ui.takeoutphotos.tile.sending = { $count ->
   *[other] { $doneDisplay } dari { $totalDisplay } foto Google Takeout
}

windows.ui.takeoutphotos.transfer.arrived = { $count ->
   *[other] { $display } foto sampai di jurnal Anda.
}

windows.ui.takeoutphotos.transfer.availability = foto yang disimpan jurnal Anda muncul pada hari masing-masing setelah jurnal Anda mendeskripsikannya.

windows.ui.takeoutphotos.transfer.heading = memasukkan foto yang dipilih…

windows.ui.takeoutphotos.transfer.linked = { $count ->
   *[other] { $display } foto cocok dengan foto yang sudah ada di jurnal Anda dan dikaitkan tanpa menambahkan salinan lain.
}

windows.ui.takeoutphotos.transfer.progressarrived = { $count ->
   *[other] { $doneDisplay } dari { $totalDisplay } foto sampai di jurnal Anda
}

windows.ui.takeoutphotos.transfer.progressfinished = { $count ->
   *[other] { $doneDisplay } dari { $totalDisplay } foto yang dipilih selesai
}

windows.ui.takeoutphotos.transfer.tgznote = membaca foto yang dipilih dari arsip TGZ Anda secara lokal.

windows.ui.takeoutphotos.transfer.unreadableskipped = { $count ->
   *[other] { $display } item yang tidak dapat dibaca dilewati selama pemindaian.
}

windows.ui.takeoutphotos.transfer.unsupportedskipped = { $count ->
   *[other] { $display } foto dalam format yang tidak didukung dilewati selama pemindaian.
}

windows.ui.takeoutphotos.unsupported.body = jurnal Anda perlu diperbarui untuk memilih foto dari pemindaian Google Takeout di tempat. ekspor Anda tetap di tempatnya dan tidak disalin.

windows.ui.takeoutphotos.unsupported.heading = perbarui jurnal Anda untuk mengimpor foto Google Takeout

windows.ui.text = { $name }. { $value2 }

windows.ui.text3 = { $name }, { $name2 } · { $value3 } { $value4 }

windows.ui.text6 = { $status }: { $reason }

windows.ui.textcontent = tautan pemasangan lain tiba: gunakan atau tutup.

windows.ui.textcontent2 = memasangkan…

windows.ui.textcontent4 = bersihkan pintasan

windows.ui.textcontent5 = { $level }×

windows.ui.textfilestxt = file teks (*.txt)

windows.ui.thatcomboisinusebyanother = kombinasi itu digunakan oleh aplikasi lain. pilih yang lain.

windows.ui.thatdidnotfinish = itu tidak selesai

windows.ui.thatfolderisntobsidianvault = folder itu bukan vault Obsidian, jadi tidak ada yang dikirim.

windows.ui.thatfoldersnamecant = nama folder itu tidak dapat menjadi nama vault di jurnal Anda. ganti nama folder lalu coba lagi.

windows.ui.thatpairinglinkisntonethe = tautan pemasangan itu tidak dapat dibaca aplikasi solstone. dapatkan tautan pemasangan baru dari jurnal Anda dan coba lagi.

windows.ui.thearg0folderisntonthispcanymore = folder { $arg0 } sudah tidak ada di PC ini.

windows.ui.thecopyisalreadygonesothisonlyclearsitfromhere = salinan sudah tidak ada, jadi ini hanya membersihkannya dari sini.

windows.ui.thecopyonthisdeviceismissing = salinan di perangkat ini tidak ada

windows.ui.thedownloaddidnotfinish = { $leading }· unduhan tidak selesai

windows.ui.thelast30days = 30 hari terakhir

windows.ui.thelast6months = 6 bulan terakhir

windows.ui.thelastcheckforupdatesfailed = { $leading }· pemeriksaan pembaruan terakhir gagal

windows.ui.thelastyear = setahun terakhir

windows.ui.thepairingwindowclosedgetanew = waktu pemasangan sudah habis. dapatkan tautan pemasangan baru dari jurnal Anda, lalu coba lagi.

windows.ui.thereisntenoughroomonthisdevice = ruang di perangkat ini tidak cukup

windows.ui.theserulesareactivenowbutcouldn = aturan ini aktif sekarang tetapi tidak dapat disimpan, jadi mungkin tidak bertahan setelah mulai ulang.

windows.ui.thesolstoneappusesonemicrophoneat = aplikasi solstone menggunakan satu mikrofon dalam satu waktu. atur mikrofon mana dan seberapa besar penguatannya.

windows.ui.thetopenabledmicrophoneisuseduse = mikrofon aktif teratas yang digunakan. gunakan ↑ ↓ untuk mengatur urutan; aplikasi solstone beralih ke mikrofon berikutnya jika salah satunya tidak tersedia.

windows.ui.theupdatecouldntbeinstalled = { $leading }· pembaruan tidak dapat diinstal

windows.ui.thisbuildcantupdateitself = versi ini tidak dapat memperbarui dirinya sendiri

windows.ui.thisconnectioncouldnotbesavedtry = koneksi ini tidak dapat disimpan. coba lagi, atau tempel tautan pemasangan dari jurnal Anda.

windows.ui.thisconnectioncouldnotfinishtryagain = koneksi ini tidak dapat selesai. coba lagi, atau tempel tautan pemasangan baru dari jurnal Anda.

windows.ui.thisconnectioncouldnotfinishtryagain2 = koneksi ini tidak dapat selesai. coba lagi.

windows.ui.thiscouldntbereadadditagain = ini tidak dapat dibaca. tambahkan lagi

windows.ui.thisdevicecantconvertthisphoto = perangkat ini tidak dapat mengonversi foto ini

windows.ui.thisdevicecouldntopenitssaved = PC ini tidak dapat membuka koneksi tersimpan ke jurnal Anda. apa pun yang menunggu dikirim masih ada di sini. pasangkan PC ini lagi untuk terhubung kembali.

windows.ui.thisdeviceisnotpairedwithyourjournalimportswaith = perangkat ini belum dipasangkan dengan jurnal Anda. impor menunggu di sini sampai Anda menghubungkan jurnal.

windows.ui.thisdeviceisntonanetwork = PC ini tidak terhubung ke jaringan. pemasangan perlu menjangkau jurnal Anda secara langsung, jadi gabung ke Wi-Fi yang sama dengan jurnal Anda lalu coba lagi. semua yang sudah diterima aplikasi solstone ada di PC ini dan disinkronkan setelah Anda terhubung kembali.

windows.ui.thisjournallinkisntvalid = tautan jurnal ini tidak valid.

windows.ui.thislinkcouldnotbedismissedtry = tautan ini tidak dapat ditutup. coba lagi.

windows.ui.thislinkcouldnotbeusedtry = tautan ini tidak dapat digunakan. coba lagi.

windows.ui.thislistappliestoactivitytoo = daftar ini juga berlaku untuk aktivitas layar

windows.ui.thisonlytakesamoment = ini hanya sebentar

windows.ui.thispc = PC ini

windows.ui.thispccantconnecttoyour = PC ini tidak dapat terhubung ke jurnal Anda dengan pemasangan yang tersimpan. dapatkan tautan pemasangan baru dari jurnal Anda lalu pasangkan PC ini lagi.

windows.ui.thispccouldntworkoutyour = PC ini tidak dapat menentukan tanda jurnal Anda, jadi tidak ada yang dapat dibandingkan. lanjutkan hanya jika Anda yakin tautan itu berasal dari jurnal Anda.

windows.ui.thisreadsthewindowtitleandmatches = ini membaca judul jendela dan mencocokkan jendela pribadi di Edge dan Firefox. hal itu diperiksa pada Edge 153 dan Firefox 156, masing-masing diatur ke bahasa Inggris; pembaruan browser atau bahasa lain dapat mengubah judul, sehingga jendela pribadi di sana mungkin sampai ke jurnal Anda. Chrome 153 dan Brave 153 tidak menampilkan mode pribadi di judulnya, dan browser lain tidak dicocokkan, jadi jendela pribadinya sampai ke jurnal Anda. untuk mencegah semua jendela browser masuk ke jurnal Anda, tambahkan browser itu ke aplikasi yang dikecualikan di bawah.

windows.ui.thisremovesthecopyonthisdevicesoitwontreachyourj = ini menghapus salinan di perangkat ini, jadi tidak akan sampai ke jurnal Anda.

windows.ui.thisremovesthecopyonthisdeviceyourjournalmaystil = ini menghapus salinan di perangkat ini. jurnal Anda mungkin masih memasukkan salinan yang sudah dimilikinya.

windows.ui.thissetuplinkcouldnotbeused = tautan penyiapan ini tidak dapat digunakan. kembali ke jurnal Anda untuk mendapatkan tautan baru, atau tempel tautan pemasangan di sini.

windows.ui.thisstepcouldnotfinishtryagain = langkah ini tidak dapat selesai. coba lagi.

windows.ui.thisstepcouldntfinishtryagain = langkah ini tidak dapat diselesaikan. coba lagi.

windows.ui.titlekeywords = kata kunci judul

windows.ui.titlekeywordtoexclude = kata kunci judul untuk dikecualikan

windows.ui.toolargebring = terlalu besar untuk dimasukkan

windows.ui.trynow = coba sekarang

windows.ui.trynowarg0 = coba sekarang, { $arg0 }

windows.ui.tryopeningthelinkagain = coba buka tautan lagi.

windows.ui.turningoffstopsbringingchangeswhat = menonaktifkan ini menghentikan pemasukan perubahan. apa yang sudah ada di jurnal Anda tetap di sana, dan apa yang menunggu tetap berada di komputer ini sampai Anda mengaktifkannya lagi.

windows.ui.turnitonanytime = Anda dapat mengaktifkannya kapan saja.

windows.ui.turnoff = nonaktifkan

windows.ui.turnon = aktifkan { $accessiblename }

windows.ui.unavailable = tidak tersedia

windows.ui.unavailableword = tidak tersedia

windows.ui.unknown = tidak diketahui

windows.ui.unknownjournals = jurnal tidak dikenal

windows.ui.untiliresume = sampai dilanjutkan

windows.ui.usethislink = gunakan tautan ini

windows.ui.usevault = gunakan vault ini

windows.ui.value15minutes = 15 menit

windows.ui.value1hour = 1 jam

windows.ui.value30minutes = 30 menit

windows.ui.vaults = vault

windows.ui.vaultscomputer = vault di komputer ini

windows.ui.vaultwithnamealreadyjournal = vault dengan nama ini sudah ada di jurnal Anda

windows.ui.viewdetails = lihat detail

windows.ui.waiting = menunggu

windows.ui.waitingforajournalupdateyourscreenshotswaitonthi = menunggu pembaruan jurnal. tangkapan layar Anda menunggu di PC ini.

windows.ui.waitingforyouranswer = menunggu jawaban Anda

windows.ui.waitingforyoutoconfirmyourjournalsmark = menunggu Anda mengonfirmasi tanda jurnal Anda

windows.ui.waitingjournalupdate = menunggu pembaruan jurnal

windows.ui.waitingreachjournal = menunggu untuk sampai ke jurnal Anda

windows.ui.waitingsynccount = { $count ->
   *[other] { $count } menunggu sinkronisasi
}

windows.ui.waitingtogotoyourjournal = menunggu dikirim ke jurnal Anda

windows.ui.waitingtogotoyourjournalx5d789db5 = menunggu dikirim ke jurnal Anda.

windows.ui.waitingtosync = menunggu sinkronisasi

windows.ui.waitingword = menunggu

windows.ui.whatanswered = yang menjawab

windows.ui.whatiswaiting = yang menunggu

windows.ui.whatsalreadyinyourjournalstayswhenyoupauseorturn = yang sudah ada di jurnal Anda tetap ada saat Anda menjeda atau menonaktifkan ini.

windows.ui.whatyousharestaysonthispc = apa yang Anda bagikan tetap berada di PC ini sampai masuk ke jurnal Anda di perangkat Anda sendiri. jurnal Anda selalu pribadi, hanya milik Anda.

windows.ui.whatyouturnongoesintoyour = apa yang Anda aktifkan masuk ke jurnal Anda.

windows.ui.whilethisisonthesolstoneapptakesinsoundandallofi = selama sumber ini aktif, aplikasi solstone menerima suara, dan semuanya masuk ke jurnal Anda.

windows.ui.whilethisisonthesolstoneapptakesinthescreenshots = selama sumber ini aktif, aplikasi solstone menerima tangkapan layar yang Anda ambil di PC ini, dan jurnal Anda menyimpan setiap tangkapan layar pada menit Anda mengambilnya.

windows.ui.whilethisisonthesolstoneapptakesinwhatsonyourscr = selama sumber ini aktif, aplikasi solstone menerima apa yang ada di layar Anda, dan semuanya masuk ke jurnal Anda.

windows.ui.windowsfromtheseappsneverreachyour = jendela dari aplikasi ini tidak pernah sampai ke jurnal Anda.

windows.ui.windowswhosetitlecontainsawordyou = jendela yang judulnya berisi kata yang Anda pilih tidak pernah sampai ke jurnal Anda.

windows.ui.withactivity = dengan aktivitas layar

windows.ui.withcomputersound = dengan suara komputer

windows.ui.yesterday = kemarin

windows.ui.youcanturneachsourceonor = Anda dapat mengaktifkan atau menonaktifkan setiap sumber di halaman sumber.

windows.ui.youchoosewhichsourcesareon = Anda memilih sumber mana yang aktif.

windows.ui.youllseehowmanyscreenshotstherearebeforeanycomei = Anda akan melihat jumlah tangkapan layar sebelum ada yang masuk.

windows.ui.yourjournal = jurnal · Anda

windows.ui.yourjournalcanttakethiskindoffile = jurnal Anda tidak dapat menerima jenis file ini

windows.ui.yourjournalcouldntacceptthis = jurnal Anda tidak dapat menerima item ini. periksa jurnal Anda, atau keluarkan item itu lalu coba mengimpornya lagi.

windows.ui.yourjournaldoesntsupportthismove = jurnal Anda belum mendukung pemindahan ini. apa pun yang menunggu dikirim tetap ada di PC ini. perbarui jurnal Anda, lalu coba lagi.

windows.ui.yourjournalneedsanewlink = jurnal Anda perlu tautan baru

windows.ui.yourjournalnotsetupyet = jurnal Anda, belum disiapkan

windows.ui.yourjournalopenedbutsetupprogresscould = jurnal Anda terbuka, tetapi progres penyiapan tidak dapat disimpan. coba lagi.

windows.ui.yourjournalshowsthissamemarkbeside = jurnal Anda menampilkan tanda yang sama di samping tautan pemasangan. tanda tersebut harus cocok persis.

windows.ui.yourjournalsmarkunavailablerightnow = tanda jurnal Anda, tidak tersedia saat ini

windows.ui.yourjournalstoppedacceptingthisdeviceimportswait = jurnal Anda berhenti menerima perangkat ini. apa pun yang menunggu dikirim tetap di sini sampai Anda memasangkan perangkat ini lagi.

windows.ui.yourshortcut = pintasan Anda

windows.ui.yousaidthismarkdoesntmatch = Anda menyatakan tanda ini tidak cocok dengan yang ditampilkan jurnal Anda, jadi PC ini belum dipasangkan. Anda mungkin menempel tautan yang salah, atau ada sesuatu yang tidak beres. tempel tautan baru dari jurnal Anda, atau kirim email ke support@solstone.app dan kami akan membantu.

windows.window.exitfullscreen = keluar dari layar penuh

windows.ui.goodlateafternoon = selamat sore

windows.browser.reopenfailed = sudah dicoba lagi, dan tetap tidak dapat membaca halaman browser di PC ini.

windows.local.saveretrying = perangkat ini belum dapat menyimpan pilihan Anda. pilihan Anda tetap berlaku di sini, dan aplikasi solstone terus mencoba menyimpannya.

windows.updates.lastcheckedunknown = waktu pemeriksaan terakhir tidak diketahui

windows.folders.software.confirmaction = masukkan paket tersebut

windows.folders.software.confirmbody = apa pun di dalamnya yang cocok dengan jenis dan rentang pilihan Anda akan masuk ke jurnal Anda. jumlahnya dapat mencapai ribuan file, dan file tersebut tetap ada di sana jika Anda menonaktifkan opsi ini nanti.

windows.folders.software.confirmtitle = masukkan paket perangkat lunak?

windows.folders.software.heading = paket perangkat lunak

windows.folders.software.leftout = paket perangkat lunak yang tidak disertakan

windows.folders.software.offnote = toolkit, pustaka kode, dan hasil build biasanya bukan hasil kerja Anda sendiri, jadi semuanya tidak disertakan kecuali Anda mengaktifkan opsi ini.

windows.folders.software.onnote = toolkit, pustaka kode, dan hasil build juga masuk, tetapi hanya yang cocok dengan jenis dan rentang pilihan Anda.

windows.folders.software.showall = tampilkan semua ({ $count })

windows.folders.software.staysnote = yang sudah ada di jurnal Anda tetap ada.

windows.folders.software.toggle = masukkan paket perangkat lunak

windows.local.home = beri tempat bagi kenangan Anda

windows.local.homeconnected = jurnal Anda sudah terhubung

windows.local.homefilling = kenangan Anda sedang masuk ke jurnal

windows.local.homeinvite = aktifkan sumber kapan saja. apa yang masuk akan menunggu di perangkat ini sampai Anda menghubungkan jurnal Anda.

windows.local.homeleft = { $count ->
       *[other] { $display } lagi yang belum masuk ke jurnal
    }

windows.local.homewaiting = { $count ->
       *[other] { $display } kenangan menunggu jurnal Anda
    }

windows.local.homewaitingline = setelah jurnal Anda terhubung, apa yang menunggu akan masuk ke jurnal.

windows.reopen.again = coba buka ulang halaman ini lagi.

windows.reopen.check = periksa apakah jurnal Anda berjalan. jika berada di komputer lain, periksa apakah kedua komputer sedang online.

windows.reopen.closed = halaman tertutup lagi sebelum dapat dibuka ulang.

windows.reopen.hide = sembunyikan detail

windows.reopen.page = tidak dapat membuka halaman ini

windows.reopen.preview = windows tidak dapat menampilkan pratinjau baru untuk halaman ini.

windows.reopen.timeout = halaman tidak merespons tepat waktu.

windows.reopen.unverified = halaman tidak dapat mengonfirmasi sudah siap ditampilkan.

windows.ui.nothingwaitingtosync = tidak ada yang menunggu sinkronisasi

windows.glow.guide.desktop.body.micdenied = akses mikrofon nonaktif, sehingga glow terbuka dalam mode mengetik. apa yang Anda ketik langsung masuk ke jurnal Anda.
