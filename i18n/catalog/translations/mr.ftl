windows.about.app = windows ॲप

windows.about.dayago = { $count ->
    [one] { $count } दिवसापूर्वी
   *[other] { $count } दिवसांपूर्वी
}

windows.about.hourago = { $count ->
    [one] { $count } तासापूर्वी
   *[other] { $count } तासांपूर्वी
}

windows.about.journal = जर्नल

windows.about.justnow = आत्ताच

windows.about.lastseen = { $line } · शेवटचे दिसले { $age }

windows.about.line0 = { $label } { $version }

windows.about.line1 = { $label } { $version } ({ $build })

windows.about.line2 = { $label } { $version } · { $platform }

windows.about.line3 = { $label } { $version } ({ $build }) · { $platform }

windows.about.line4 = { $label } { $version } · { $arch }

windows.about.line5 = { $label } { $version } ({ $build }) · { $arch }

windows.about.line6 = { $label } { $version } · { $platform } · { $arch }

windows.about.line7 = { $label } { $version } ({ $build }) · { $platform } · { $arch }

windows.about.minuteago = { $count ->
    [one] { $count } मिनिटापूर्वी
   *[other] { $count } मिनिटांपूर्वी
}

windows.about.unknown = जर्नलची आवृत्ती अज्ञात

windows.addmore.browseall = तुमच्या जर्नलमधील सर्व इंपोर्टर पहा

windows.addmore.browsealldesc = डायरी ॲप्स, ब्लॉग, AI चॅट, नोट्स आणि शरीर

windows.addmore.choosefiles = या PC वरील फाइल निवडा

windows.addmore.choosefilesdesc = PDF, ऑडिओ, इमेज किंवा ॲप एक्सपोर्ट

windows.addmore.devicesunavailable = तुमची इतर कोणती डिव्हाइस हे स्रोत वापरतात ते आत्ता लोड करता आले नाही.

windows.addmore.empty = "{ $query }" शी काहीही जुळले नाही.

windows.addmore.guide = मार्गदर्शक

windows.addmore.includesfamily = { $member } समाविष्ट आहे

windows.addmore.loadingnote = तुमचे जर्नल तपासत आहे…

windows.addmore.localaudiodesc = मायक्रोफोन आणि कॉम्प्युटरचा आवाज

windows.addmore.localbrowsersdesc = तुमच्या ब्राउझरमध्ये तुम्ही अनुमती दिलेल्या साइटवरील पेज

windows.addmore.localclaudecodedesc = तुम्ही Claude Code मध्ये जे टाइप केले ते, त्याआधीचे उत्तर आणि प्रत्येक सेशनचे शेवटचे उत्तर

windows.addmore.localcodexdesc = तुम्ही Codex मध्ये जे टाइप केले ते, त्याआधीचे उत्तर आणि प्रत्येक सेशनचे शेवटचे उत्तर

windows.addmore.localfoldersdesc = निवडलेल्या फोल्डरमधील नोट्स, दस्तऐवज आणि फोटो

windows.addmore.localobsidiandesc = लोकल vault मधील Markdown नोट्स

windows.addmore.localscreendesc = स्क्रीन आणि ॲपवरील ॲक्टिव्हिटी

windows.addmore.localscreenshotsdesc = या PC वर सेव्ह केलेले स्क्रीनशॉट

windows.addmore.needsjournal = जर्नल आवश्यक आहे

windows.addmore.offlinenote = आत्ता तुमच्या जर्नलशी संपर्क होत नाही. या PC वरील स्रोत आणि फाइल इंपोर्ट अजूनही चालतात.

windows.addmore.openfailed = आत्ता तुमचे जर्नल उघडता आले नाही. पुन्हा प्रयत्न करा.

windows.addmore.openimports = तुमच्या जर्नलमधील इंपोर्ट उघडा

windows.addmore.opensources = तुमच्या जर्नलमधील स्रोत उघडा

windows.addmore.refusednote = तुमच्या जर्नलने हा PC स्वीकारणे थांबवले आहे. त्याच्याशी कनेक्ट असलेले स्रोत, ॲप इंपोर्टर आणि तुमच्या इतर डिव्हाइसवरील स्रोत पाहण्यासाठी पुन्हा पेअर करा.

windows.addmore.searcharia = स्रोत, ॲप्स आणि इंपोर्ट शोधा

windows.addmore.searchclear = शोध साफ करा

windows.addmore.searchplaceholder = स्रोत, ॲप्स किंवा एक्सपोर्ट शोधा

windows.addmore.sectionimports = दुसऱ्या ॲपमधून इंपोर्ट

windows.addmore.sectionlocal = या PC वर

windows.addmore.sectionlocalactive = या PC वर आधीच आहे

windows.addmore.sectionotherdevices = तुमच्या इतर डिव्हाइसवर उपलब्ध

windows.addmore.sectionsyncs = तुमच्या जर्नलशी कनेक्शन

windows.addmore.setup = सेट अप करा

windows.addmore.unpairednote = तुमच्या जर्नलशी कनेक्ट असलेले स्रोत, ॲप इंपोर्टर आणि तुमच्या इतर डिव्हाइसवरील स्रोत पाहण्यासाठी जर्नल कनेक्ट करा.

windows.addmore.unsupportednote = येथे जर्नलचे स्रोत आणि इंपोर्टर पाहण्यासाठी तुमचे जर्नल अपडेट करा.

windows.addmore.usedon = { $devices } वर वापरले जाते

windows.agents.automationwarning = हे फक्त तुम्ही स्वतः टाइप करता त्या सेशनसाठी वापरा. येथे दुसरे टूल { $agent } चालवत असेल किंवा त्याच्याभोवती रॅपर म्हणून काम करत असेल तर हे टाळा, कारण ऑटोमॅटिक इनपुट तुमच्या इनपुटसारखेच दिसते.

windows.agents.checking = सेशन तपासत आहे…

windows.agents.checkingdetail = तुमची { $agent } सेशन तपासत आहे…

windows.agents.choicehelper = "चालू ठेवा" निवडल्यास तुमचा आधीचा इतिहास जर्नलमध्ये जातो आणि नवीन सेशनसाठी हा स्रोत चालू राहतो. "एकदा इंपोर्ट करा" निवडल्यास तुमचा आधीचा इतिहास एकदा जर्नलमध्ये येतो आणि हा स्रोत बंद राहतो.

windows.agents.claudecodebreath = तुम्ही Claude Code मध्ये जे टाइप केले ते आणि त्याआधीचे उत्तर, तसेच सेशन 30 मिनिटे शांत राहिल्यावर त्याचे शेवटचे उत्तर solstone ॲप घेते. हे सर्व तुमच्या जर्नलमध्ये जाते. टूल आउटपुट आणि इंटरॅक्टिव्ह नसलेली किंवा SDK सेशन यात येत नाहीत. Claude Code ने ठेवलेल्या ट्रान्सक्रिप्टपेक्षा जुने प्रॉम्प्ट उत्तराशिवाय येतात.

windows.agents.codexbreath = तुम्ही Codex मध्ये जे टाइप केले ते आणि त्याआधीचे उत्तर, तसेच सेशन 30 मिनिटे शांत राहिल्यावर त्याचे शेवटचे उत्तर solstone ॲप घेते. हे सर्व तुमच्या जर्नलमध्ये जाते. टूल आउटपुट आणि इंटरॅक्टिव्ह नसलेली किंवा SDK सेशन यात येत नाहीत.

windows.agents.importing = इतिहास इंपोर्ट होत आहे…

windows.agents.importingdetail = तुमचा { $agent } इतिहास इंपोर्ट होत आहे…

windows.agents.importonce = एकदा इंपोर्ट करा

windows.agents.keepon = चालू ठेवा

windows.agents.paused = solstone ॲप पॉज केले असताना हे पॉज राहते.

windows.agents.staysinjournal = तुम्ही हे बंद केले तरी तुमच्या जर्नलमध्ये आधीच असलेले तसेच राहते.

windows.agents.trouble = तुमच्या { $agent } सेशनमध्ये समस्या आहे. तुमचे { $agent } सेशन लॉग वाचता येतात का, तुमच्या जर्नलशी संपर्क होतो का आणि ते अद्ययावत आहे का ते तपासा, मग पुन्हा प्रयत्न करा.

windows.agents.troublesub = पूर्ण करता आले नाही

windows.agents.turnoff = बंद करा

windows.agents.waiting = { $count ->
    [one] 1 सिंक होण्याच्या प्रतीक्षेत
   *[other] { $display } सिंक होण्याच्या प्रतीक्षेत
}

windows.audio.enablemics = मायक्रोफोन पुन्हा चालू करा

windows.audio.micfaultdetail = पुन्हा प्रयत्न करूनही मायक्रोफोनमधून डेटा घेणे थांबले. तुमच्या मायक्रोफोनचे कनेक्शन तपासा, मग डेटा घेणे पुन्हा सुरू करा.

windows.audio.micfaulttile = मायक्रोफोनमधून डेटा घेणे थांबले.

windows.audio.micsdisabled = सर्व मायक्रोफोन बंद आहेत.

windows.audio.soundfaultdetail = पुन्हा प्रयत्न करूनही कॉम्प्युटरच्या आवाजाचा डेटा घेणे थांबले. तुमचे साउंड आउटपुट तपासा, मग डेटा घेणे पुन्हा सुरू करा.

windows.audio.soundfaulttile = कॉम्प्युटरच्या आवाजाचा डेटा घेणे थांबले.

windows.browser.discarded = टाकून दिले

windows.browser.reopenfailed = पुन्हा प्रयत्न केला, पण तरीही या PC वरील ब्राउझर पेज वाचता आली नाहीत.

windows.browser.storagefailed = या PC वरील ब्राउझर पेज वाचता आली नाहीत. काहीही काढून टाकलेले नाही.

windows.dashboardlock.heading = डॅशबोर्ड लॉक

windows.dashboardlock.locked = तुमच्या जर्नलचा डॅशबोर्ड लॉक केलेला आहे

windows.dashboardlock.on = या PC वरील solstone ॲपमधील जर्नल विंडोसाठी चालू. ब्राउझरमध्ये उघडलेली पेज तुम्ही जर्नल PIN देखील सेट केला तरच लॉक होतात.

windows.dashboardlock.options = डिव्हाइस सेटिंग्ज उघडा

windows.dashboardlock.paused = डॅशबोर्ड लॉक चालू आहे, पण Windows Hello आत्ता सेट केलेले नाही, त्यामुळे हे ॲप तुमचा डॅशबोर्ड लॉक करू शकत नाही. तुम्ही जर्नल PIN सेट केला असल्यास, तो अजूनही लॉक करतो. सेटिंग्जमधील Sign-in options मध्ये Windows Hello सेट अप करा किंवा येथे डॅशबोर्ड लॉक बंद करा.

windows.dashboardlock.pausedunavailable = डॅशबोर्ड लॉक चालू आहे, पण या PC वर डिव्हाइस अनलॉक करणे आत्ता उपलब्ध नाही, त्यामुळे हे ॲप तुमचा डॅशबोर्ड लॉक करू शकत नाही. जर्नल PIN अजूनही लॉक करतो. तुम्ही सेट केला नसेल तर तुमच्या जर्नलच्या सेटिंग्जमध्ये तो सेट करा, किंवा येथे डॅशबोर्ड लॉक बंद करा.

windows.dashboardlock.pin = त्याऐवजी जर्नल PIN वापरा

windows.dashboardlock.reason = तुमच्या जर्नलचा डॅशबोर्ड अनलॉक करा

windows.dashboardlock.retry = अनलॉक पूर्ण झाले नाही. पुन्हा प्रयत्न करा.

windows.dashboardlock.setup = येथे डिव्हाइस अनलॉक करण्याचा पर्याय वापरण्यासाठी windows sign-in options मध्ये Windows Hello सेट अप करा. तुम्ही तुमच्या जर्नलच्या सेटिंग्जमध्ये जर्नल PIN देखील सेट करू शकता.

windows.dashboardlock.toggle = Windows Hello ने अनलॉक करा

windows.dashboardlock.turnoff = डॅशबोर्ड लॉक बंद करा

windows.dashboardlock.unavailable = या PC वर Windows Hello उपलब्ध नाही. तुमचा डॅशबोर्ड लॉक करण्यासाठी तुमच्या जर्नलच्या सेटिंग्जमध्ये जर्नल PIN सेट करा.

windows.desktop.shared.about.journalunknown = जर्नलची आवृत्ती अज्ञात

windows.desktop.shared.about.opensourcelocalfirst = ओपन सोर्स, लोकल-फर्स्ट.

windows.desktop.shared.about.pendingsettingstab = जर्नल

windows.desktop.shared.about.setupwelcomebody1 = तुम्ही solstone ॲपसोबत जे शेअर करता ते हे ॲप घेते, आणि ते सर्व तुमच्या जर्नलमध्ये जाते.

windows.desktop.shared.about.textcontent = कॉपी करा

windows.desktop.shared.about.textcontent2 = कॉपी करता आले नाही. मजकूर निवडा आणि कॉपी करा.

windows.desktop.shared.app.aboutsolstone = solstone विषयी

windows.desktop.shared.app.emptytext = अजून एकही नाही

windows.desktop.shared.app.frontendorigin = सेटिंग्ज

windows.desktop.shared.app.justnow = आत्ताच

windows.desktop.shared.app.microphonemodeoff = बंद

windows.desktop.shared.app.notpaired = पेअर केलेले नाही

windows.desktop.shared.app.offlinetitle = तुमच्या जर्नलशी संपर्क होत नाही

windows.desktop.shared.app.settingsdiagnosticson = चालू

windows.desktop.shared.app.sourcestitle = स्रोत

windows.desktop.shared.copy.audiosourcesystem = सिस्टम ऑडिओ

windows.desktop.shared.copy.checkagain = पुन्हा तपासा

windows.desktop.shared.copy.choosedevice = डिव्हाइस निवडा

windows.desktop.shared.copy.decidingtitle = तुमची निवड सेव्ह होत आहे

windows.desktop.shared.copy.decisionrefusedbody = तुमच्या जर्नलला ही निवड लागू करता आली नाही. तुमचे सध्याचे कनेक्शन अजूनही सुरू आहे.

windows.desktop.shared.copy.decisionrefusedtitle = निवडीकडे लक्ष देण्याची गरज आहे

windows.desktop.shared.copy.decisionunknownbody = तुमच्या जर्नलने निकालाची अजून पुष्टी केलेली नाही.

windows.desktop.shared.copy.decisionunknowntitle = तुमची निवड तपासत आहे

windows.desktop.shared.copy.deferchoice = आत्ता नको

windows.desktop.shared.copy.journalmarkconfirmbutton = होय, हे माझे जर्नल आहे

windows.desktop.shared.copy.journalmarkconfirmquestion = हे तुमच्या जर्नलशी जुळते का?

windows.desktop.shared.copy.journalmarkmismatchbutton = जुळत नाही

windows.desktop.shared.copy.journalmarkunverifiedcancelbutton = पेअरिंग रद्द करा

windows.desktop.shared.copy.journalmarkunverifiedcontinuebutton = तरीही पुढे सुरू ठेवा

windows.desktop.shared.copy.journalmarkunverifiedtitle = पडताळता आले नाही

windows.desktop.shared.copy.keepboth = दोन्ही ठेवा

windows.desktop.shared.copy.listunavailablebody = तुमच्या जर्नलमधील डिव्हाइस लोड करता आली नाहीत. तुमच्या जर्नलशी संपर्क झाल्यावर पुन्हा प्रयत्न करा.

windows.desktop.shared.copy.listunavailabletitle = डिव्हाइस उपलब्ध नाहीत

windows.desktop.shared.copy.offlinebody = पाठवण्याच्या प्रतीक्षेत असलेले सर्व या PC वर राहते. तुमच्या जर्नलशी संपर्क झाल्यावर पुन्हा प्रयत्न करा.

windows.desktop.shared.copy.pickerempty = इतर कोणतीही पेअर केलेली डिव्हाइस नाहीत

windows.desktop.shared.copy.replaceconfirmbody = हा PC निवडलेल्या डिव्हाइसचे तुमच्या जर्नलमधील नाव आणि इतिहास स्वतःकडे घेईल. निवडलेल्या डिव्हाइसचा तुमच्या जर्नलमधील ॲक्सेस काढून घेतला जाईल.

windows.desktop.shared.copy.replaceconfirmtitle = "{ $selecteddevicelabel }" च्या जागी ठेवायचे का?

windows.desktop.shared.copy.replaceconfirmtitlefallback = निवडलेल्या डिव्हाइसच्या जागी ठेवायचे का?

windows.desktop.shared.copy.replacedevice = डिव्हाइस बदला

windows.desktop.shared.copy.replaceofferbody = तुम्ही दोन्ही ठेवू शकता, किंवा हा PC ज्याच्या जागी ठेवायचा ते डिव्हाइस निवडू शकता.

windows.desktop.shared.copy.replaceoffertitle = हे तुमच्या एका डिव्हाइसच्या जागी येत आहे का?

windows.desktop.shared.copy.settingsjournalopen = जर्नल उघडा

windows.desktop.shared.copy.settingslogexportsave = कॉपी सेव्ह करा…

windows.desktop.shared.copy.settingslogexporttitle = अलीकडचे लॉग

windows.desktop.shared.copy.settingstabattentiona11y = लक्ष देण्याची गरज आहे

windows.desktop.shared.copy.settingstabupdatesdonea11y = solstone अद्ययावत आहे

windows.desktop.shared.copy.setupapplabel = solstone ॲप

windows.desktop.shared.copy.setupback = मागे

windows.desktop.shared.copy.setupconnectedtoyourjournal = तुमच्या जर्नलशी कनेक्ट झाले

windows.desktop.shared.copy.setupcontinue = पुढे सुरू ठेवा

windows.desktop.shared.copy.setupjournalcardheading = तुमचे जर्नल

windows.desktop.shared.copy.setupmicrophoneheadline = तुमची संभाषणे शेअर करा

windows.desktop.shared.copy.setupopenyourjournal = तुमचे जर्नल उघडा

windows.desktop.shared.copy.setupscreenframecaption = काही क्षणांपूर्वीची तुमची स्क्रीन

windows.desktop.shared.copy.setupwelcomebody2 = तुमचे जर्नल नेहमी खाजगी असते, फक्त तुमचे.

windows.desktop.shared.copy.setupwindowtitle = solstone सेट अप करा

windows.desktop.shared.copy.sourcesbrowserconnectednow = चालू

windows.desktop.shared.copy.sourcesbrowserdiscard = तुमच्या जर्नलमध्ये न जाणारी पेज टाकून द्या

windows.desktop.shared.copy.sourcesbrowserdiscardcommit = पेज टाकून द्या

windows.desktop.shared.copy.sourcesbrowserdiscardconfirm = तुमचे जर्नल कनेक्ट असले तरीही त्यात न जाणारी ब्राउझर पेज या PC वरून हटवली जातील.

windows.desktop.shared.copy.sourcesbrowserheld = नवीन ब्राउझर पेज आत्ता घेतली जात नाहीत.

windows.desktop.shared.copy.sourcesbrowserpages = ब्राउझर पेज

windows.desktop.shared.copy.storageunavailablebody = या PC ला त्याचे सेव्ह केलेले कनेक्शन वाचता आले नाही. पाठवण्याच्या प्रतीक्षेत असलेले काहीही काढून टाकलेले नाही.

windows.desktop.shared.copy.storageunavailabletitle = सेव्ह केलेले कनेक्शन उपलब्ध नाही

windows.desktop.shared.copy.targetmissingbody = ते डिव्हाइस आता तुमच्या जर्नलमधील सूचीमध्ये नाही. दुसरे डिव्हाइस निवडा, किंवा दोन्ही ठेवा.

windows.desktop.shared.copy.targetmissingtitle = डिव्हाइस आता उपलब्ध नाही

windows.desktop.shared.copy.technicaldetails = तांत्रिक तपशील

windows.desktop.shared.copy.text = { $value } · { $value2 }

windows.desktop.shared.copy.tryagain = पुन्हा प्रयत्न करा

windows.desktop.shared.settings.add = जोडा

windows.desktop.shared.settings.excludedapps = वगळलेली ॲप्स

windows.desktop.shared.settings.gethelp = मदत घ्या

windows.desktop.shared.settings.help = मदत

windows.desktop.shared.settings.reportaproblem = समस्या कळवा

windows.desktop.shared.settings.textcontent = पुन्हा प्रयत्न करा

windows.desktop.shared.settings.updates = अपडेट

windows.desktop.shared.settings.windowtitles = विंडोची शीर्षके

windows.desktop.shared.setup.cancel = रद्द करा

windows.desktop.shared.setup.pair = पेअर करा

windows.desktop.shared.setup.startatlogin = लॉग इन केल्यावर सुरू करा

windows.desktop.shared.setup.wizardpausefailure = पॉज करा

windows.desktop.shared.setup.wizardpausefailure2 = पुन्हा सुरू करा

windows.desktop.shared.updates.automaticupdates = आपोआप अपडेट

windows.desktop.shared.updates.checkforupdatesautomatically = आपोआप अपडेट तपासा

windows.desktop.shared.updates.checknow = आता तपासा

windows.desktop.shared.updates.dismiss = डिसमिस करा

windows.desktop.shared.updates.download = डाउनलोड करा

windows.desktop.shared.updates.downloadupdatesinthebackground = बॅकग्राउंडमध्ये अपडेट डाउनलोड करा

windows.desktop.shared.updates.everyday = दररोज

windows.desktop.shared.updates.everymonth = दरमहा

windows.desktop.shared.updates.everyweek = दर आठवड्याला

windows.desktop.shared.updates.howoften = किती वेळाने

windows.desktop.shared.updates.nevercheckedforupdates = अपडेट कधीही तपासली नाहीत

windows.desktop.shared.updates.textcontent = संपूर्ण नोट्स ऑनलाइन वाचा

windows.desktop.shared.updates.whatsnew = नवीन काय आहे

windows.exclusions.activity = { $count ->
    [one] या सेशनमध्ये { $display } फ्रेम तुमच्या जर्नलमधून वगळली
   *[other] या सेशनमध्ये { $display } फ्रेम तुमच्या जर्नलमधून वगळल्या
}

windows.exclusions.redactedcount = { $count ->
    [one] आणखी { $display } फ्रेम वगळलेली विंडो झाकून तुमच्या जर्नलमध्ये पोहोचली
   *[other] आणखी { $display } फ्रेम वगळलेली विंडो झाकून तुमच्या जर्नलमध्ये पोहोचल्या
}

windows.export.savingfromjournal = तुमच्या जर्नलमधून कॉपी सेव्ह करत आहे.

windows.folders.addfolder = फोल्डर जोडा

windows.folders.addfolderplus = + फोल्डर जोडा

windows.folders.allfolders = सर्व फोल्डर

windows.folders.alreadyadded = { $folder } आधीच जोडलेले आहे.

windows.folders.back = फोल्डर

windows.folders.backfillstatus = जुने दिवस अलीकडच्या दिवसांनंतर प्रोसेस होतात. तुमच्या जर्नलमधील स्थिती पेजवर प्रगती पहा.

windows.folders.bringinmany = { $count } आयटम जर्नलमध्ये आणा

windows.folders.bringinolder = जुन्या फाइल आणा

windows.folders.bringinone = 1 आयटम जर्नलमध्ये आणा

windows.folders.cantreadmany = { $count } फाइल वाचता आल्या नाहीत.

windows.folders.cantreadone = 1 फाइल वाचता आली नाही.

windows.folders.checkingfolder = हे फोल्डर तपासत आहे…

windows.folders.chooseatleastone = जर्नलमध्ये आणण्यासाठी किमान एक प्रकार निवडा.

windows.folders.cloud.confirmaction = फक्त ऑनलाइन असलेल्या फाइल डाउनलोड करा

windows.folders.cloud.confirmbody = हे चालू केल्यावर ज्या फाइलचा कंटेंट येऊ शकतो त्या डाउनलोड होतात, म्हणजे त्या तुमच्या जर्नलमध्ये जाऊ शकतील. फाइल तुमच्या जर्नलमध्ये आल्यावर आणि ती बदललेली नसल्यास, solstone ॲप windows ला डाउनलोड केलेली कॉपी काढून जागा मोकळी करायला सांगते. तुमच्याकडे आधीपासून असलेल्या किंवा तुम्ही या PC वर ठेवायचे ठरवलेल्या फाइल तशाच राहतात. मीटर केलेल्या कनेक्शनवर आणि बॅटरी सेव्हर चालू असताना डाउनलोड पॉज होतात.

windows.folders.cloud.confirmsize = डाउनलोड करण्यासाठी सुमारे { $size }.

windows.folders.cloud.confirmtitle = फक्त ऑनलाइन असलेल्या फाइल डाउनलोड करायच्या का?

windows.folders.cloud.downloadingmany = फक्त ऑनलाइन असलेल्या { $count } फाइल डाउनलोड होण्याच्या प्रतीक्षेत आहेत.

windows.folders.cloud.downloadingone = फक्त ऑनलाइन असलेली 1 फाइल डाउनलोड होण्याच्या प्रतीक्षेत आहे.

windows.folders.cloud.heading = फक्त ऑनलाइन असलेल्या फाइल

windows.folders.cloud.offnote = तुम्ही या PC वर त्या उघडेपर्यंत किंवा हे चालू करेपर्यंत फक्त ऑनलाइन असलेल्या फाइल क्लाउडवरच राहतात. प्रकार किंवा आकारामुळे फक्त तपशील म्हणून येणाऱ्या फाइल डाउनलोड न करताही येतात.

windows.folders.cloud.onnote = ज्या फाइलचा कंटेंट येऊ शकतो फक्त त्याच डाउनलोड होतात. फाइल तुमच्या जर्नलमध्ये आल्यावर आणि ती बदललेली नसल्यास, solstone ॲप windows ला डाउनलोड केलेली कॉपी काढून जागा मोकळी करायला सांगते. मीटर केलेल्या कनेक्शनवर आणि बॅटरी सेव्हर चालू असताना डाउनलोड पॉज होतात.

windows.folders.cloud.pausedbatterymany = फक्त ऑनलाइन असलेल्या { $count } फाइल प्रतीक्षेत आहेत. बॅटरी सेव्हर चालू असताना डाउनलोड पॉज होतात.

windows.folders.cloud.pausedbatteryone = फक्त ऑनलाइन असलेली 1 फाइल प्रतीक्षेत आहे. बॅटरी सेव्हर चालू असताना डाउनलोड पॉज होतात.

windows.folders.cloud.pausedmeteredmany = फक्त ऑनलाइन असलेल्या { $count } फाइल प्रतीक्षेत आहेत. मीटर केलेल्या कनेक्शनवर डाउनलोड पॉज होतात.

windows.folders.cloud.pausedmeteredone = फक्त ऑनलाइन असलेली 1 फाइल प्रतीक्षेत आहे. मीटर केलेल्या कनेक्शनवर डाउनलोड पॉज होतात.

windows.folders.cloud.pausedofflinemany = हा PC ऑनलाइन होऊन तुमच्या जर्नलशी कनेक्ट होईपर्यंत फक्त ऑनलाइन असलेल्या { $count } फाइल प्रतीक्षेत आहेत.

windows.folders.cloud.pausedofflineone = हा PC ऑनलाइन होऊन तुमच्या जर्नलशी कनेक्ट होईपर्यंत फक्त ऑनलाइन असलेली 1 फाइल प्रतीक्षेत आहे.

windows.folders.cloud.previewoffmany = आणखी { $count } फाइल फक्त ऑनलाइन आहेत ({ $size }). तुम्ही त्या या PC वर उघडल्या किंवा डाउनलोडला अनुमती दिली तरच त्या येतील.

windows.folders.cloud.previewoffone = आणखी 1 फाइल फक्त ऑनलाइन आहे ({ $size }). तुम्ही ती या PC वर उघडली किंवा डाउनलोडला अनुमती दिली तरच ती येईल.

windows.folders.cloud.previewonmany = यापैकी { $count } फाइल आधी या PC वर डाउनलोड होतात ({ $size }).

windows.folders.cloud.previewonone = यापैकी 1 फाइल आधी या PC वर डाउनलोड होते ({ $size }).

windows.folders.cloud.toggle = फक्त ऑनलाइन असलेल्या फाइल डाउनलोड करा

windows.folders.cloud.waitingoffmany = { $count } फाइल फक्त ऑनलाइन आहेत, त्यामुळे त्या अजून येऊ शकत नाहीत.

windows.folders.cloud.waitingoffone = 1 फाइल फक्त ऑनलाइन आहे, त्यामुळे ती अजून येऊ शकत नाही.

windows.folders.estdaysmany = { $count } दिवस

windows.folders.estdaysone = 1 दिवस

windows.folders.estgloss = 5 मिनिटांच्या आत बदललेल्या फाइल एकाच भागात येतात. फक्त तपशील येणाऱ्या फाइलसाठी विचार खर्च होत नाहीत.

windows.folders.estheading = तुमच्या जर्नलमधील अंदाजित काम

windows.folders.estoffline = तुमचे जर्नल ऑफलाइन असताना अंदाज उपलब्ध नाही. तुम्ही तरीही पुष्टी करू शकता आणि फाइल या PC वर प्रतीक्षेत राहतील.

windows.folders.estsegmentsmany = ~{ $count } भाग

windows.folders.estsegmentsone = ~1 भाग

windows.folders.estthoughtsmany = ~{ $count } विचार

windows.folders.estthoughtsone = ~1 विचार

windows.folders.estunpaired = अंदाज पाहण्यासाठी जर्नल कनेक्ट करा. तुम्ही तरीही पुष्टी करू शकता आणि फाइल या PC वर प्रतीक्षेत राहतील.

windows.folders.estvalues = { $segments } · { $days } · { $thoughts }

windows.folders.facetheading = पैलू (ऐच्छिक)

windows.folders.facethelpactive = या फोल्डरमधील नवीन भाग { $facet } मध्ये जातात.

windows.folders.facethelpnone = यापुढे या फोल्डरमधील भागांना जोडण्यासाठी एक पैलू निवडा.

windows.folders.facethelpsetup = या फोल्डरमधून आणलेले भाग { $facet } या पैलूमध्ये जातात.

windows.folders.facetjournalupdate = पैलू निवडण्यासाठी तुमचे जर्नल अपडेट करा.

windows.folders.facetnone = काहीही नाही

windows.folders.facetoffline = तुमच्या जर्नलमधून पैलू लोड करता आले नाहीत.

windows.folders.facetunpaired = पैलू निवडण्यासाठी जर्नल कनेक्ट करा.

windows.folders.fallbackmany = { $count } फाइलचा कंटेंट जोडता आला नाही, त्यामुळे फक्त त्यांचा तपशील जर्नलमध्ये आला.

windows.folders.fallbackone = 1 फाइलचा कंटेंट जोडता आला नाही, त्यामुळे फक्त तिचा तपशील जर्नलमध्ये आला.

windows.folders.finishsetup = { $folder } चा सेटअप पूर्ण करा.

windows.folders.folderlabel = फोल्डर

windows.folders.frombefore = आजच्या आधीचे

windows.folders.intro = हे चालू असताना, solstone ॲप तुम्ही निवडलेल्या फोल्डरमधील बदल घेते आणि 5 मिनिटांच्या भागांमध्ये तुमच्या जर्नलमध्ये जोडते.

windows.folders.journalupdate = जर्नल अपडेटची प्रतीक्षा आहे. बदल या PC वर प्रतीक्षेत राहतात.

windows.folders.kind.documents = दस्तऐवज

windows.folders.kind.documents.desc = PDF आणि मोठे मजकूर दस्तऐवज यांसारख्या फाइल. दस्तऐवजाच्या मजकुरात तासभर काहीही बदल न झाल्यावर सुधारित आवृत्त्या जर्नलमध्ये येतात.

windows.folders.kind.notes = नोट्स

windows.folders.kind.notes.desc = Markdown आणि मजकूर नोट्स. तुम्ही बदल करता तसे बदल जर्नलमध्ये येतात.

windows.folders.kind.other = इतर फाइल (फक्त नावे आणि तपशील)

windows.folders.kind.other.desc = इंस्टॉलर, ऑडिओ, व्हिडिओ आणि इतर फाइल. फक्त नावे, आकार आणि फाइलचे तपशील येतात, फाइलमधील कंटेंट कधीही येत नाही.

windows.folders.kind.photos = फोटो

windows.folders.kind.photos.desc = फोटो आणि इतर इमेज.

windows.folders.kind.screenshots = स्क्रीनशॉट

windows.folders.kind.screenshots.desc = या फोल्डरमध्ये सेव्ह केलेले स्क्रीनशॉट.

windows.folders.kind.transcripts = ट्रान्सक्रिप्ट

windows.folders.kind.transcripts.desc = सबटायटल आणि सेव्ह केलेले ट्रान्सक्रिप्ट.

windows.folders.kindsgoingforward = या प्रकारांमधील बदल यापुढे लागू होतात. तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते.

windows.folders.many = { $count } फोल्डर

windows.folders.missing = { $folder } आता या PC वर नाही.

windows.folders.needattentionmany = { $count } फोल्डरकडे लक्ष देण्याची गरज आहे

windows.folders.norepeat = तुमच्या जर्नलमध्ये आधीच असलेले आयटम पुन्हा आणले जात नाहीत.

windows.folders.nothinguntilconfirm = तुम्ही पुष्टी करेपर्यंत या फोल्डरमधून काहीही जर्नलमध्ये येत नाही.

windows.folders.off = हे फोल्डर बंद आहे. तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते.

windows.folders.oncount = { $count ->
    [one] { $count } चालू
   *[other] { $count } चालू
}

windows.folders.oneintro = हे चालू असताना, { $folder } मधील बदल solstone ॲप घेते आणि 5 मिनिटांच्या भागांमध्ये तुमच्या जर्नलमध्ये जोडते.

windows.folders.openfolder = { $folder } उघडा

windows.folders.otheroff = फक्त तुम्ही निवडलेले प्रकारच येतात. तुमच्या जर्नलला त्यापैकी एखादी फाइल वाचता आली नाही, तरीही त्याला फाइलचा तपशील मिळतो.

windows.folders.otheron = इतर फाइल चालू असताना, तुम्ही बंद केलेले प्रकार आणि 64 MB पेक्षा मोठ्या फाइल फक्त नावे आणि तपशील म्हणून येतात.

windows.folders.overlapbody = दोन्ही ठिकाणी असलेल्या फाइल तुमच्या जर्नलमध्ये दोनदा येऊ शकतात. तुम्ही दुसरे फोल्डर निवडू शकता किंवा तरीही हेच वापरू शकता.

windows.folders.overlapchoose = दुसरे फोल्डर निवडा

windows.folders.overlapfact.folder = तुमच्या { $name } फोल्डरशी ओव्हरलॅप होते.

windows.folders.overlapfact.obsidian = तुमच्या Obsidian vault शी ({ $name }) ओव्हरलॅप होते.

windows.folders.overlapfact.screenshots = तुमच्या स्क्रीनशॉट फोल्डर ({ $name }) शी ओव्हरलॅप होते.

windows.folders.overlapheading.folder = हे फोल्डर तुमच्या { $name } फोल्डरशी ओव्हरलॅप होते.

windows.folders.overlapheading.obsidian = हे फोल्डर तुमच्या Obsidian vault शी ({ $name }) ओव्हरलॅप होते.

windows.folders.overlapheading.screenshots = हे फोल्डर तुमच्या स्क्रीनशॉट फोल्डर ({ $name }) शी ओव्हरलॅप होते.

windows.folders.overlapoverride = तरीही हे फोल्डर वापरा

windows.folders.pageprogresscount = { $count ->
    [one] { $total } पैकी { $done } आयटम तुमच्या जर्नलमध्ये
   *[other] { $total } पैकी { $done } आयटम तुमच्या जर्नलमध्ये
}

windows.folders.pausedcomputer = बदल या PC वर प्रतीक्षेत राहतात.

windows.folders.pausedcount = { $count ->
    [one] { $count } पॉज केले
   *[other] { $count } पॉज केली
}

windows.folders.pausedfolder = तुम्ही या फोल्डरचे सिंक पॉज केले आहे. तुम्ही पुन्हा सुरू करेपर्यंत बदल या PC वर प्रतीक्षेत राहतात.

windows.folders.pauselabel = सिंक पॉज करा

windows.folders.photos.chooseinjournal = काय यावे ते निवडा

windows.folders.photos.chooseolderinjournal = तुमच्या जर्नलमध्ये जुने फोटो निवडा

windows.folders.photos.exportgeneric = हे फोटो एक्सपोर्टसारखे दिसते. तपशिलासाठी तुमचे जर्नल उघडा.

windows.folders.photos.exporttakeout = हे Google Takeout एक्सपोर्टसारखे दिसते. तपशिलासाठी तुमचे जर्नल उघडा.

windows.folders.photos.futureonlynote = यापुढे जोडल्या जाणाऱ्या नवीन फोटोंना लागू होते. तुमच्या जर्नलमध्ये निवडण्यासाठी तुम्ही जुने फोटो स्कॅन केले नाहीत, तर ते जसे आहेत तसेच राहतात.

windows.folders.photos.heading = या फोल्डरमधील फोटो

windows.folders.photos.interpretation = हे कोणत्या प्रकारचे फोल्डर आहे

windows.folders.photos.interpretationnote = वैयक्तिक फोटो संग्रह असेल, तर तुमचे जर्नल या फोल्डरमधील तारीख असलेल्या फोटोंमधून निवड करू शकते. मिश्र फोल्डरमधील फोटो वगळले जातात. त्यांना तारीख असून सकारात्मक रेटिंग, कॅप्शन किंवा कीवर्ड असतील, किंवा तुम्ही ते तुमच्या जर्नलमध्ये समाविष्ट केले, तरच ते येतात.

windows.folders.photos.keeporiginals = मूळ फोटो फाइल ठेवा

windows.folders.photos.keeporiginalsnote = डीफॉल्टनुसार निवडलेल्या फोटोंच्या लहान कॉपी येतात. हे चालू केल्यावर यापुढे नव्याने निवडलेल्या फोटोंच्या मूळ फाइल (सपोर्ट असलेल्या फॉरमॅटमध्ये जास्तीत जास्त 64 MB) ठेवल्या जातात. तुमच्या जर्नलमध्ये आधीच असलेले फोटो जसे आहेत तसेच राहतात.

windows.folders.photos.mixed = मिश्र फोल्डर

windows.folders.photos.openjournal = तुमच्या जर्नलमध्ये उघडा

windows.folders.photos.personal = वैयक्तिक फोटो संग्रह

windows.folders.photos.scanolder = जुने फोटो स्कॅन करा

windows.folders.photos.setupintro = येथे काय आहे हे तुमचे जर्नल मोजू शकेल म्हणून solstone ॲप आधी फोटोचा तपशील स्कॅन करते. नवीन जुळणारे फोटो यापुढे येत राहतात आणि किती मागच्या दिवसांपर्यंत घ्यायचे ते तुम्ही तुमच्या जर्नलमध्ये निवडेपर्यंत जुने फोटो जसे आहेत तसेच राहतात.

windows.folders.photos.spanactivityonly = हा कालावधी या फोल्डरमधील इतर सर्व गोष्टींसाठी आहे. जुने फोटो जसे आहेत तसेच राहतात.

windows.folders.photos.status = { $count ->
    [one] { $selected } पैकी { $inJournal } निवडलेला फोटो तुमच्या जर्नलमध्ये
   *[other] { $selected } पैकी { $inJournal } निवडलेले फोटो तुमच्या जर्नलमध्ये
}

windows.folders.photos.statuschoose = स्कॅन पूर्ण झाले. संख्या पाहण्यासाठी आणि काय यावे ते निवडण्यासाठी तुमचे जर्नल उघडा.

windows.folders.photos.statusinjournal = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये
}

windows.folders.photos.statusnewonlyolder = नवीन फोटोंची प्रतीक्षा आहे. संख्या पाहण्यासाठी आणि जुने फोटो निवडण्यासाठी तुमचे जर्नल उघडा.

windows.folders.photos.statusnone = अजून एकही फोटो निवडलेला नाही.

windows.folders.photos.statusolderscanned = जुने फोटो स्कॅन झाले. संख्या पाहण्यासाठी आणि किती मागच्या दिवसांपर्यंत जायचे ते निवडण्यासाठी तुमचे जर्नल उघडा.

windows.folders.photos.statusoriginals = { $count ->
    [one] 1 मूळ फाइल निवडली
   *[other] { $display } मूळ फाइल निवडल्या
}

windows.folders.photos.statuspaused = फोटो निवड पॉज केली आहे. कोणतेही फोटो येत नाहीत.

windows.folders.photos.statusscanning = फोटोचा तपशील स्कॅन होत आहे… स्कॅन सुरू असताना कोणतेही फोटो येत नाहीत.

windows.folders.photos.statusscanpaused = फोटो स्कॅन पॉज केले आहे. तपशील स्कॅन करणे पूर्ण करण्यासाठी पुन्हा सुरू करा.

windows.folders.photos.statusundated = { $count ->
    [one] काढल्याची तारीख नसलेला 1 फोटो. तुमच्या जर्नलमध्ये तपासा.
   *[other] काढल्याची तारीख नसलेले { $display } फोटो. तुमच्या जर्नलमध्ये तपासा.
}

windows.folders.photos.statuswaitingnew = नवीन फोटोंची प्रतीक्षा आहे.

windows.folders.photos.unavailablecount = { $count ->
    [one] 1 फोटो उपलब्ध नाही
   *[other] { $display } फोटो उपलब्ध नाहीत
}

windows.folders.photos.useselection = तुमच्या जर्नलसह फोटो निवडा

windows.folders.photos.useselectionoff = आधीचे फोटो जसे आहेत तसेच राहतात. हे चालू केल्यावर ते फक्त यापुढे जोडल्या जाणाऱ्या नवीन फोटोंना लागू होते.

windows.folders.photos.useselectionon = पूर्ण फाइल वाचण्याआधी कोणते फोटो आणायचे हे तुमचे जर्नल निवडू शकेल, म्हणून solstone ॲप फोटोचा तपशील वाचते.

windows.folders.photos.waitingdevice = { $count ->
    [one] 1 फोटो या PC वर प्रतीक्षेत
   *[other] { $display } फोटो या PC वर प्रतीक्षेत
}

windows.folders.pickertitle = फोल्डर निवडा

windows.folders.preview = प्रीव्ह्यू

windows.folders.previewboth = { $content } · { $meta }

windows.folders.previewcontentone = कंटेंटसह 1 फाइल ({ $size })

windows.folders.previewcontentonly = कंटेंटसह { $content } फाइल ({ $size })

windows.folders.previewcount = { $count } आयटम

windows.folders.previewcountone = 1 आयटम

windows.folders.previewfailed = आत काय आहे ते मोजण्यासाठी हे फोल्डर वाचता आले नाही.

windows.folders.previewfrom = { $date } या तारखेपासून

windows.folders.previewmetaone = आणखी 1 फाइल (फक्त तपशील)

windows.folders.previewmetaonly = आणखी { $meta } फाइल (फक्त तपशील)

windows.folders.previewspan = { $count } आयटम · { $start } ते { $end }

windows.folders.previewspanone = 1 आयटम · { $start } ते { $end }

windows.folders.previewzero = 0 आधीचे आयटम निवडले

windows.folders.refused = solstone ॲप हे फोल्डर उघडू शकत नाही. दुसरे फोल्डर निवडा.

windows.folders.remove = फोल्डर काढून टाका

windows.folders.removebody = या फोल्डरमधून आणखी काहीही तुमच्या जर्नलमध्ये जाणार नाही. तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते आणि { $folder } मध्ये काहीही बदलत नाही.

windows.folders.removeheading = solstone ॲपमधून { $folder } काढून टाकायचे का?

windows.folders.resumelabel = सिंक पुन्हा सुरू करा

windows.folders.scopenote = सबफोल्डर समाविष्ट आहेत. अपूर्ण डाउनलोड पूर्ण होईपर्यंत थांबतात; लपवलेल्या फाइल वगळल्या जातात.

windows.folders.software.confirmaction = ती आणा

windows.folders.software.confirmbody = त्यांमधील जे काही तुम्ही निवडलेले प्रकार आणि कालावधी यांच्याशी जुळेल ते तुमच्या जर्नलमध्ये जाईल. त्या हजारो फाइल असू शकतात आणि तुम्ही नंतर हे बंद केले तरी त्या तिथेच राहतात.

windows.folders.software.confirmtitle = सॉफ्टवेअर पॅकेज आणायची का?

windows.folders.software.heading = सॉफ्टवेअर पॅकेज

windows.folders.software.leftout = वगळलेली सॉफ्टवेअर पॅकेज

windows.folders.software.offnote = टूलकिट, कोड लायब्ररी आणि बिल्ड आउटपुट हे सहसा तुमचे स्वतःचे काम नसते, त्यामुळे तुम्ही हे चालू करेपर्यंत ते बाहेर राहतात.

windows.folders.software.onnote = टूलकिट, कोड लायब्ररी आणि बिल्ड आउटपुटही येतात, पण फक्त तुम्ही निवडलेले प्रकार आणि कालावधी यांच्याशी जुळणारेच.

windows.folders.software.showall = सर्व { $count } दाखवा

windows.folders.software.staysnote = तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते.

windows.folders.software.toggle = सॉफ्टवेअर पॅकेज आणा

windows.folders.spanall = सर्व काही

windows.folders.spannothing = आजच्या आधीचे काहीही नाही

windows.folders.spansixmonths = मागील 6 महिने

windows.folders.spanthirty = मागील 30 दिवस

windows.folders.spanyear = मागील वर्ष

windows.folders.startfromtoday = आजपासून सुरू करा

windows.folders.stays = तुम्ही फोल्डरमधून फाइल हटवली, पॉज केले किंवा हे बंद केले तरी तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते.

windows.folders.tileprogresscount = { $count ->
    [one] { $folder } · { $total } पैकी { $done } तुमच्या जर्नलमध्ये
   *[other] { $folder } · { $total } पैकी { $done } तुमच्या जर्नलमध्ये
}

windows.folders.tiletitle = फोल्डर

windows.folders.two = { $first }, { $second }

windows.folders.unpaired = तुम्ही जर्नल कनेक्ट करेपर्यंत बदल या PC वर प्रतीक्षेत राहतात.

windows.folders.unreadable = { $folder } वाचता येत नाही.

windows.folders.waitingcount = { $count ->
    [one] { $display } सिंक होण्याच्या प्रतीक्षेत
   *[other] { $display } सिंक होण्याच्या प्रतीक्षेत
}

windows.folders.whatcomesin = काय येते

windows.glow.close.a11y = ग्लो बंद करा

windows.glow.editor.placeholder.a11y = टाइप केलेला विचार

windows.glow.guide.desktop.body = व्हॉइस मोडमध्ये तुमचा मायक्रोफोन चालू असतो आणि तुम्ही जे शेअर करता ते थेट तुमच्या जर्नलमध्ये जाते. ग्लो तुमच्या जर्नलला तुमचा स्वतःचा आवाजही शिकवतात.

windows.glow.guide.desktop.cta = समजले

windows.glow.guide.desktop.title = ग्लो कसा काम करतो

windows.glow.guide.footer.desktop = टाइप करताना मायक्रोफोन म्यूट होतो. दुसऱ्या विंडोवर गेल्याने, मिनिमाइझ केल्याने किंवा स्क्रीन लॉक केल्यानेही ग्लो संपतो.

windows.glow.guide.footer.shortcuts.desktop = तुम्ही कुठूनही ग्लो उघडण्यासाठी ग्लो सेटिंग्जमध्ये कीबोर्ड शॉर्टकटही सेट करू शकता.

windows.glow.guide.motion.pause.a11y = ॲनिमेशन पॉज करा

windows.glow.guide.motion.play.a11y = ॲनिमेशन सुरू करा

windows.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W किंवा वर-उजवीकडे × वर माउस न्या

windows.glow.guide.tile.finish.title = पूर्ण करा

windows.glow.guide.tile.open.caption.windows = ॲपमध्ये Ctrl+G · सिस्टम ट्रे

windows.glow.guide.tile.open.title = ग्लो उघडा

windows.glow.guide.tile.type.caption.desktop = मधोमध क्लिक करा किंवा टाइप करायला सुरुवात करा

windows.glow.guide.tile.type.title = त्याऐवजी टाइप करा

windows.glow.guide.tile.voice.caption.winlinux = कडेला क्लिक करा किंवा Ctrl+Shift+M

windows.glow.guide.tile.voice.title = व्हॉइसवर परत जा

windows.glow.menu.item = ग्लो उघडा

windows.glow.mode.type.a11y = टाइपिंगवर स्विच करा

windows.glow.mode.voice.a11y = व्हॉइसवर स्विच करा

windows.glow.name = ग्लो

windows.glow.settings.guide.button = ग्लो कसा काम करतो ते दाखवा

windows.glow.settings.inputs.heading = इनपुट

windows.glow.settings.mic.default = सिस्टम डीफॉल्ट

windows.glow.settings.mic.denied = मायक्रोफोनचा ॲक्सेस बंद आहे

windows.glow.settings.mic.label = मायक्रोफोन

windows.glow.settings.mic.listfailed = मायक्रोफोनची सूची मिळवता आली नाही

windows.glow.settings.mic.none = कोणताही मायक्रोफोन आढळला नाही

windows.glow.settings.mic.selectedmissing = { $name } कनेक्ट केलेले नाही

windows.glow.settings.openossettings = सेटिंग्ज उघडा

windows.glow.settings.savefailed = तुमच्या ग्लो सेटिंग्ज सेव्ह करता आल्या नाहीत. थोड्या वेळाने पुन्हा प्रयत्न करा.

windows.glow.settings.scene.garden = बाग

windows.glow.settings.scene.heading = दृश्य

windows.glow.settings.scene.stars = तारे

windows.glow.settings.sensitivity.heading = आवाजाची संवेदनशीलता

windows.glow.settings.sensitivity.help = हळू आवाजाला दृश्य किती तीव्रतेने प्रतिसाद देते.

windows.glow.settings.sensitivity.reset = 3x वर रीसेट करा

windows.glow.settings.shortcut.heading = कीबोर्ड शॉर्टकट

windows.glow.settings.shortcut.help = या कॉम्प्युटरवर कुठूनही ग्लो उघडा.

windows.glow.settings.title = ग्लो

windows.glow.state.micdenied.desktop = मायक्रोफोन बंद आहे · फक्त टाइपिंग

windows.glow.state.miclost = मायक्रोफोन डिस्कनेक्ट झाला · टाइपिंगवर स्विच झाले

windows.glow.state.micmissing = कोणताही मायक्रोफोन आढळला नाही · फक्त टाइपिंग

windows.glow.state.micselectedmissing = निवडलेला मायक्रोफोन कनेक्ट केलेला नाही · फक्त टाइपिंग

windows.glow.state.micunavailable = मायक्रोफोन उपलब्ध नाही · फक्त टाइपिंग

windows.glow.state.notready = ग्लो या डिव्हाइसवर अजून तयार नाही. तुमच्या जर्नलमधून त्याचा सेटअप पूर्ण होणे अजून बाकी आहे.

windows.glow.state.notready.retry = पुन्हा प्रयत्न करा

windows.glow.state.openfailed = ग्लो आत्ता उघडता आला नाही. थोड्या वेळाने पुन्हा प्रयत्न करा.

windows.glow.state.savefailed.generic = ग्लो या डिव्हाइसवर सेव्ह करता आला नाही. थोड्या वेळाने पुन्हा प्रयत्न करा.

windows.glow.state.savefailed.storagefull = स्टोरेज भरल्यामुळे ग्लो सेव्ह करता आला नाही. या डिव्हाइसवर जागा मोकळी करा आणि पुन्हा प्रयत्न करा.

windows.glow.state.sendconflict = ग्लो तुमच्या जर्नलमध्ये जोडता आला नाही आणि या डिव्हाइसवरच राहिला.

windows.home.addmoresub = हा PC, जर्नल, इंपोर्ट

windows.home.allpausedcount = { $count ->
    [one] पॉज केला ({ $display })
   *[other] पॉज केले ({ $display })
}

windows.home.allrunningcount = { $count ->
    [one] पार्श्वभूमीत सुरू ({ $display })
   *[other] पार्श्वभूमीत सुरू ({ $display })
}

windows.home.discoverynotnow = आत्ता नको

windows.home.discoveryobsidianheading = या PC वर आढळले: Obsidian

windows.home.discoveryobsidianmany = { $count ->
    [one] या PC वर { $display } Obsidian vault आढळला.
   *[other] या PC वर { $display } Obsidian vault आढळले.
}

windows.home.discoveryobsidianone = { $vault } मधून नोट्स तुमच्या जर्नलमध्ये आणण्यासाठी Obsidian चालू करा.

windows.home.discoveryturnon = चालू करा

windows.home.pausedcount = { $count ->
    [one] { $display } पॉज केला
   *[other] { $display } पॉज केले
}

windows.home.runningcount = { $count ->
    [one] { $display } पार्श्वभूमीत सुरू
   *[other] { $display } पार्श्वभूमीत सुरू
}

windows.home.runningpausedpair = { $running }, { $paused }

windows.home.tile.a11y.hint = ही टाइल उघडते

windows.home.tile.a11y.kind = टाइल

windows.home.tile.a11y.moved = { $count } पैकी { $position } क्रमांकावर हलवले

windows.home.tile.menu.earlier = आधी हलवा

windows.home.tile.menu.later = नंतर हलवा

windows.home.tile.menu.unpin = होमवरून काढून टाका

windows.home.tile.offline = कनेक्ट झाल्यावर उघडते

windows.home.tile.origin.agent = { $agent } ने तयार केलेली

windows.home.tile.origin.file = फाइलमधून जोडलेली

windows.home.tile.origin.record = @{ $handle } कडून

windows.home.tile.origin.record.nohandle = सार्वजनिक टाइल

windows.import.allhistory = तुमच्या जर्नलमधील सर्व इंपोर्ट इतिहास

windows.import.cancelaction = रद्द करा

windows.import.cancelactiona11y = { $name } रद्द करा

windows.import.discovery.a11ydismiss = { $name } डिसमिस करा

windows.import.discovery.a11yimport = { $name } इंपोर्ट करा

windows.import.discovery.a11yimportblogger = { $name } मधून Blogger इंपोर्ट करा

windows.import.discovery.a11yimportkeep = { $name } मधून Google Keep इंपोर्ट करा

windows.import.discovery.a11yimportkeepblogger = { $name } मधून Google Keep आणि Blogger इंपोर्ट करा

windows.import.discovery.a11yrecover = { $name } पुन्हा दाखवा

windows.import.discovery.a11yreveal = { $name } File Explorer मध्ये दाखवा

windows.import.discovery.actioncancel = रद्द करा

windows.import.discovery.actioncheckagain = पुन्हा तपासा

windows.import.discovery.actioncheckanother = दुसरे फोल्डर तपासा…

windows.import.discovery.actioncheckdefault = { $folder } तपासा

windows.import.discovery.actionchecknow = आता तपासा

windows.import.discovery.actionchooseanother = दुसरे फोल्डर निवडा…

windows.import.discovery.actionchoosefolder = फोल्डर निवडा…

windows.import.discovery.actionchooselocal = लोकल फोल्डर निवडा…

windows.import.discovery.actionclose = निकाल बंद करा

windows.import.discovery.actiondismiss = डिसमिस करा

windows.import.discovery.actionimport = इंपोर्ट करा…

windows.import.discovery.actionimportblogger = Blogger इंपोर्ट करा…

windows.import.discovery.actionimportkeep = Google Keep इंपोर्ट करा…

windows.import.discovery.actionimportkeepblogger = Google Keep आणि Blogger इंपोर्ट करा…

windows.import.discovery.actionreveal = File Explorer मध्ये दाखवा

windows.import.discovery.actionshowagain = पुन्हा दाखवा

windows.import.discovery.actionswitchrepeat = नियमित तपासणी { $folder } वर हलवा

windows.import.discovery.actiontryagain = पुन्हा प्रयत्न करा

windows.import.discovery.actionturnoff = बंद करा

windows.import.discovery.alldismissed = या तपासणीतील सर्व सुचवलेल्या गोष्टी डिसमिस केल्या आहेत.

windows.import.discovery.cancelled = तपासणी रद्द केली.

windows.import.discovery.checkedheader = { $folder } तपासले · { $when }

windows.import.discovery.checkingdetail = फाइलची नावे आणि लोकल ZIP फाइलमधील सूची वाचत आहे.

windows.import.discovery.checkingfolder = { $folder } तपासत आहे…

windows.import.discovery.confirmbtnentire = संपूर्ण फाइल इंपोर्ट करा

windows.import.discovery.confirmbtnfile = फाइल इंपोर्ट करा

windows.import.discovery.confirmbtnleave = येथेच राहू द्या

windows.import.discovery.confirmbtnsendentire = संपूर्ण फाइल पाठवा

windows.import.discovery.confirmdestination = ठिकाण

windows.import.discovery.confirmhealthsized = ही संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. काहीही जोडण्यापूर्वी तुम्हाला प्रीव्ह्यू पाहून पुष्टी करता यावी म्हणून तुमचे जर्नल ती एक तास ठेवते, आणि फेरी संपल्यावर अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmhealthunsized = ही संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. काहीही जोडण्यापूर्वी तुम्हाला प्रीव्ह्यू पाहून पुष्टी करता यावी म्हणून तुमचे जर्नल ती एक तास ठेवते, आणि फेरी संपल्यावर अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmmixedbloggersized = हा इंपोर्ट फक्त Blogger आणत असला तरी ही संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmmixedbloggerunsized = हा इंपोर्ट फक्त Blogger आणत असला तरी ही संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmmixedgeminisized = हा इंपोर्ट फक्त Gemini ॲक्टिव्हिटी आणत असला तरी ही संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते. तुमच्या जर्नलमध्ये Gemini साठी "मूळ फाइल ठेवा" चालू नसेल, तर इंपोर्ट पूर्ण होताच ते अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmmixedgeminiunsized = हा इंपोर्ट फक्त Gemini ॲक्टिव्हिटी आणत असला तरी ही संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते. तुमच्या जर्नलमध्ये Gemini साठी "मूळ फाइल ठेवा" चालू नसेल, तर इंपोर्ट पूर्ण होताच ते अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmmixedkeepbloggersized = हा इंपोर्ट फक्त Google Keep आणि Blogger आणत असला तरी ही संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmmixedkeepbloggerunsized = हा इंपोर्ट फक्त Google Keep आणि Blogger आणत असला तरी ही संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmmixedkeepsized = हा इंपोर्ट फक्त Google Keep आणत असला तरी ही संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmmixedkeepunsized = हा इंपोर्ट फक्त Google Keep आणत असला तरी ही संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmregularautoremovesized = ही { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmregularautoremoveunsized = ही फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmregularkeepablesized = ही { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते. तुमच्या जर्नलमध्ये या फॉरमॅटसाठी "मूळ फाइल ठेवा" चालू नसेल, तर इंपोर्ट पूर्ण होताच ते अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmregularkeepableunsized = ही फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते. तुमच्या जर्नलमध्ये या फॉरमॅटसाठी "मूळ फाइल ठेवा" चालू नसेल, तर इंपोर्ट पूर्ण होताच ते अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmwithphotosbloggersized = Google Photos सह संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Blogger आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmwithphotosbloggerunsized = Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Blogger आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmwithphotoskeepbloggersized = Google Photos सह संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणि Blogger आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmwithphotoskeepbloggerunsized = Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणि Blogger आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmwithphotoskeepsized = Google Photos सह संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.confirmwithphotoskeepunsized = Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

windows.import.discovery.defermark = एक्सपोर्ट शोधण्याआधी तुमच्या जर्नलच्या खुणेची पुष्टी करा. तुम्ही अजूनही फाइल स्वतः निवडू शकता.

windows.import.discovery.deferoffline = आत्ता तुमच्या जर्नलशी संपर्क होत नाही, त्यामुळे ते कोणत्या एक्सपोर्ट फॉरमॅटला सपोर्ट करते याची पुष्टी हे ॲप करू शकत नाही. फाइल स्वतः निवडा किंवा कनेक्ट झाल्यावर पुन्हा प्रयत्न करा.

windows.import.discovery.deferunpaired = येथे एक्सपोर्ट शोधण्यासाठी जर्नल कनेक्ट करा. तुमचे जर्नल कोणत्या फॉरमॅटला सपोर्ट करते ते या ॲपला सांगते. तुम्ही अजूनही फाइल स्वतः निवडू शकता.

windows.import.discovery.deferunsupported = येथे सपोर्ट असलेले एक्सपोर्ट शोधण्यासाठी तुमचे जर्नल अपडेट करा. तुम्ही अजूनही फाइल स्वतः निवडू शकता.

windows.import.discovery.detailsb1 = फक्त तुम्ही निवडलेल्या फोल्डरमध्ये थेट असलेल्या फाइल आणि तेथील लोकल ZIP फाइलमधील सूची पाहते.

windows.import.discovery.detailsb2 = आतील कंटेंट कधीही वाचत नाही, आर्काइव्ह कधीही अनपॅक करत नाही आणि फाइलची नावे, पाथ किंवा जुळण्या या कॉम्प्युटरच्या बाहेर कधीही पाठवत नाही.

windows.import.discovery.detailsb3 = फक्त क्लाउडवर असलेल्या फाइल, सुरू असलेले डाउनलोड, लपवलेल्या फाइल, लिंक आणि एन्क्रिप्टेड किंवा न वाचता येणारे आर्काइव्ह वगळते.

windows.import.discovery.detailsb4 = तुमच्या सिंक होणाऱ्या फोल्डरपेक्षा वेगळे राहते; तपासणी बंद केल्याने त्यांवर काहीही परिणाम होत नाही.

windows.import.discovery.detailstoggle = तपासणी काय पाहते

windows.import.discovery.dismissedtoggle = डिसमिस केलेले ({ $count })

windows.import.discovery.emptyclean = { $folder } मध्ये कोणतेही सपोर्ट असलेले एक्सपोर्ट आढळले नाहीत.

windows.import.discovery.emptypartial = { $folder } मध्ये कोणतेही सपोर्ट असलेले एक्सपोर्ट आढळले नाहीत, पण काही आयटम तपासता आले नाहीत.

windows.import.discovery.heading = एक्सपोर्ट शोधा

windows.import.discovery.issueaccess = solstone ॲपला हा आयटम उघडता आला नाही. फोल्डरच्या परवानग्या तपासा किंवा दुसरे फोल्डर निवडा.

windows.import.discovery.issuechanged = शेवटच्या तपासणीनंतर या आयटममध्ये बदल झाला आहे. अपडेट केलेला तपशील पहा आणि पुन्हा निवडा.

windows.import.discovery.issuefailed = हा आयटम इंपोर्टसाठी तयार करता आला नाही. पुन्हा तपासा आणि आणखी एकदा प्रयत्न करा.

windows.import.discovery.issuegone = तो आयटम आता { $folder } मध्ये नाही. सूची रिफ्रेश करण्यासाठी पुन्हा तपासा.

windows.import.discovery.issueunavailable = या इंपोर्टसाठी तुमच्या जर्नलची पुष्टी करता आली नाही. तुमच्या जर्नलचे कनेक्शन तपासा आणि पुन्हा प्रयत्न करा.

windows.import.discovery.kindblogger = संभाव्य Blogger एक्सपोर्ट

windows.import.discovery.kindchat = संभाव्य चॅट एक्सपोर्ट

windows.import.discovery.kindenex = संभाव्य Evernote एक्सपोर्ट

windows.import.discovery.kindgemini = संभाव्य Gemini ॲक्टिव्हिटी एक्सपोर्ट

windows.import.discovery.kindhealth = संभाव्य Apple Health एक्सपोर्ट

windows.import.discovery.kindjournal = संभाव्य Apple Journal एक्सपोर्ट

windows.import.discovery.kindkeep = संभाव्य Google Keep एक्सपोर्ट

windows.import.discovery.kindkeepblogger = संभाव्य Google Keep आणि Blogger एक्सपोर्ट

windows.import.discovery.metasized = { $folder } · { $size } · { $date }

windows.import.discovery.metaunsized = { $folder } · { $date }

windows.import.discovery.mixedcaveatgemini = मिश्र ZIP · हे निवडल्याने संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते; तुमच्या जर्नलमध्ये Gemini साठी "मूळ फाइल ठेवा" चालू नसेल, तर काम झाल्यावर तुमचे जर्नल अपलोड केलेली कॉपी काढून टाकते.

windows.import.discovery.mixedcaveatphotosdualblogger = फोटोंचे स्कॅनिंग संपूर्ण फाइल कॉपी न करता आहे तिथेच होते आणि फक्त संस्मरणीय फोटो जर्नलमध्ये येतात. Blogger इंपोर्ट करण्यासाठी Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते आणि फक्त Blogger येते.

windows.import.discovery.mixedcaveatphotosdualkeep = फोटोंचे स्कॅनिंग संपूर्ण फाइल कॉपी न करता आहे तिथेच होते आणि फक्त संस्मरणीय फोटो जर्नलमध्ये येतात. Google Keep इंपोर्ट करण्यासाठी Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते आणि फक्त Google Keep येते.

windows.import.discovery.mixedcaveatphotosdualkeepblogger = फोटोंचे स्कॅनिंग संपूर्ण फाइल कॉपी न करता आहे तिथेच होते आणि फक्त संस्मरणीय फोटो जर्नलमध्ये येतात. Google Keep आणि Blogger इंपोर्ट करण्यासाठी Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते आणि फक्त Google Keep आणि Blogger येतात.

windows.import.discovery.mixedcaveatphotosnotesblogger = मिश्र ZIP · तुम्ही हे निवडल्यास Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Blogger आणतो, Google Photos कधीच नाही, आणि काम झाल्यावर तुमचे जर्नल अपलोड केलेली कॉपी काढून टाकते.

windows.import.discovery.mixedcaveatphotosnoteskeep = मिश्र ZIP · तुम्ही हे निवडल्यास Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणतो, Google Photos कधीच नाही, आणि काम झाल्यावर तुमचे जर्नल अपलोड केलेली कॉपी काढून टाकते.

windows.import.discovery.mixedcaveatphotosnoteskeepblogger = मिश्र ZIP · तुम्ही हे निवडल्यास Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणि Blogger आणतो, Google Photos कधीच नाही, आणि काम झाल्यावर तुमचे जर्नल अपलोड केलेली कॉपी काढून टाकते.

windows.import.discovery.mixedcaveattakeout = मिश्र ZIP · हे निवडल्याने संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते; काम झाल्यावर तुमचे जर्नल अपलोड केलेली कॉपी काढून टाकते.

windows.import.discovery.onetimeaccess = solstone ॲपला { $folder } उघडता आले नाही. फोल्डरच्या परवानग्या तपासा किंवा दुसरे फोल्डर निवडा.

windows.import.discovery.onetimecloudbody = या कॉम्प्युटरवरील दुसरे फोल्डर वापरून पहा किंवा एक्सपोर्ट फाइल स्वतः निवडा.

windows.import.discovery.onetimecloudheadline = solstone ॲप { $folder } तपासू शकत नाही

windows.import.discovery.otherheader = एकदाच तपासणी · { $folder }

windows.import.discovery.othersubnote = नियमित तपासणी { $repeatfolder } वर सुरू राहते.

windows.import.discovery.overlaponetime = "फोल्डर" मध्येही { $folder } सिंक होत आहे. येथे एक्सपोर्ट तपासणे वेगळे आहे आणि "फोल्डर" मधील सिंकवर त्याचा परिणाम होत नाही.

windows.import.discovery.overlaprepeat = "फोल्डर" मध्येही { $folder } सिंक होत आहे. येथे एक्सपोर्ट तपासणे वेगळे आहे; हे बंद केले तरी ते "फोल्डर" मध्ये सिंक होत राहते.

windows.import.discovery.oversizechip = खूप मोठी

windows.import.discovery.oversizedetailsized = { $size } · ही फाइल { $limit } या इंपोर्ट मर्यादेपेक्षा मोठी आहे. ती सेवा लहान एक्सपोर्ट देत असल्यास त्याऐवजी लहान एक्सपोर्टची विनंती करा.

windows.import.discovery.oversizedetailunsized = ही फाइल { $limit } या इंपोर्ट मर्यादेपेक्षा मोठी आहे. ती सेवा लहान एक्सपोर्ट देत असल्यास त्याऐवजी लहान एक्सपोर्टची विनंती करा.

windows.import.discovery.pausedaccessbody = आधीच्या सुचवलेल्या गोष्टी लपवल्या आहेत. तपासणी पुन्हा सुरू करण्यासाठी ॲक्सेस परत द्या किंवा दुसरे फोल्डर निवडा.

windows.import.discovery.pausedaccessheadline = तपासणी पॉज केली · solstone ॲपला { $folder } चा ॲक्सेस नाही

windows.import.discovery.pausedcloudbody = या कॉम्प्युटरवरील दुसरे फोल्डर वापरून पहा किंवा { $folder } मधील एक्सपोर्ट फाइल स्वतः निवडा.

windows.import.discovery.pausedcloudheadline = तपासणी पॉज केली · solstone ॲप { $folder } तपासू शकत नाही

windows.import.discovery.reasonblogger = ZIP सूची Blogger एक्सपोर्टशी जुळते.

windows.import.discovery.reasonchat = ZIP सूचीमध्ये conversations.json आहे. ते ChatGPT चे आहे की Claude चे हे तुमचे जर्नल ओळखते.

windows.import.discovery.reasonenex = .enex फाइल.

windows.import.discovery.reasongemini = ZIP सूची Gemini ॲक्टिव्हिटी एक्सपोर्टशी जुळते.

windows.import.discovery.reasonhealth = ZIP सूची Apple Health एक्सपोर्टशी जुळते.

windows.import.discovery.reasonjournalfolder = फोल्डर Apple Journal एक्सपोर्टच्या मांडणीशी जुळते.

windows.import.discovery.reasonjournalzip = ZIP सूची Apple Journal एक्सपोर्टशी जुळते.

windows.import.discovery.reasonkeep = ZIP सूची Google Keep एक्सपोर्टशी जुळते.

windows.import.discovery.reasonkeepblogger = ZIP सूची Google Keep आणि Blogger शी जुळते.

windows.import.discovery.reasonmixedblogger = ZIP सूची Blogger शी जुळते; सोबत इतर फाइलही आहेत.

windows.import.discovery.reasonmixedgemini = ZIP सूची Gemini ॲक्टिव्हिटीशी जुळते; सोबत इतर फाइलही आहेत.

windows.import.discovery.reasonmixedkeep = ZIP सूची Google Keep शी जुळते; सोबत इतर फाइलही आहेत.

windows.import.discovery.reasonmixedkeepblogger = ZIP सूची Google Keep आणि Blogger शी जुळते; सोबत इतर फाइलही आहेत.

windows.import.discovery.reasonphotosblogger = ZIP सूची Google Photos आणि Blogger शी जुळते.

windows.import.discovery.reasonphotoskeep = ZIP सूची Google Photos आणि Google Keep शी जुळते.

windows.import.discovery.reasonphotoskeepblogger = ZIP सूची Google Photos, Google Keep आणि Blogger शी जुळते.

windows.import.discovery.repeatactiveidle = { $folder } आपोआप तपासत आहे

windows.import.discovery.repeatmeta = शेवटचे तपासले { $when }

windows.import.discovery.repeatmetapartial = शेवटचे तपासले { $when } · काही आयटम वगळले

windows.import.discovery.repeatoptinempty = तुम्ही मागवलेला एक्सपोर्ट अजून आला नसेल, तर solstone ॲप सुरू होताना, हा कॉम्प्युटर पुन्हा जागा झाल्यावर, तुम्ही इंपोर्ट उघडता तेव्हा आणि ॲप सुरू असताना सुमारे दर 15 मिनिटांनी { $folder } पुन्हा तपासू शकते. नियमित तपासणी येथेही लोकल ZIP फाइलमधील सूची तपासते आणि नवीन एक्सपोर्ट आल्यावर इंपोर्टवर संख्या दाखवते.

windows.import.discovery.repeatoptinenable = { $folder } तपासत राहा

windows.import.discovery.repeatoptinheading = { $folder } तपासत राहायचे का?

windows.import.discovery.repeatoptinmatches = solstone ॲप सुरू होताना, हा कॉम्प्युटर पुन्हा जागा झाल्यावर, तुम्ही इंपोर्ट उघडता तेव्हा आणि ॲप सुरू असताना सुमारे दर 15 मिनिटांनी { $folder } पुन्हा तपासू शकते. नियमित तपासणी येथेही लोकल ZIP फाइलमधील सूची तपासते. या तपासणीचे निकाल तसेच राहतात; फक्त नंतर येणाऱ्या नवीन एक्सपोर्टची संख्या इंपोर्टवर दिसते.

windows.import.discovery.repeatoptinnotnow = आत्ता नको

windows.import.discovery.scopedefault = तुमचे जर्नल इंपोर्ट करू शकेल अशा एक्सपोर्टसाठी { $folder } तपासा. तपासणी फाइलची नावे आणि तेथील लोकल ZIP फाइलमधील सूची वाचते (इतर ZIP फाइलसह); आतील कंटेंट बंदच राहतो आणि तुम्ही एखादा आयटम निवडल्याशिवाय काहीही तुमच्या जर्नलमध्ये जात नाही.

windows.import.discovery.scopemanual = तुमचे जर्नल इंपोर्ट करू शकेल असे एक्सपोर्ट शोधण्यासाठी लोकल फोल्डर निवडा. तपासणी फाइलची नावे आणि तेथील लोकल ZIP फाइलमधील सूची वाचते (इतर ZIP फाइलसह); आतील कंटेंट बंदच राहतो आणि तुम्ही एखादा आयटम निवडल्याशिवाय काहीही तुमच्या जर्नलमध्ये जात नाही.

windows.import.discovery.skippedbody = solstone ॲप फक्त क्लाउडवर असलेल्या फाइल वगळते, म्हणजे काहीही आपोआप डाउनलोड होत नाही. सुरू असलेले डाउनलोड, लिंक, लपवलेले आयटम, एन्क्रिप्टेड किंवा न वाचता येणाऱ्या ZIP फाइल, सूचीच्या मर्यादेपलीकडील आर्काइव्ह आणि खूप मोठ्या फोल्डरने तपासणी मर्यादा गाठल्यास उरलेले आयटमही वगळते.

windows.import.discovery.skippedcounted = { $count ->
    [one] { $folder } मधील न तपासता आलेला { $count } आयटम वगळला.
   *[other] { $folder } मधील न तपासता आलेले { $count } आयटम वगळले.
}

windows.import.discovery.skippedlimit = { $folder } मधील काही आयटम तपासता आले नाहीत.

windows.import.discovery.skippedtoggle = काही आयटम का वगळले

windows.import.discovery.splitgap = { $count ->
    [one] भाग { $missing } येथे नाही आणि एकूण भागांची संख्या माहीत नाही. solstone ॲप भाग आपोआप एकत्र करत नाही.
   *[other] भाग { $missing } येथे नाहीत आणि एकूण भागांची संख्या माहीत नाही. solstone ॲप भाग आपोआप एकत्र करत नाही.
}

windows.import.discovery.splitguidance = नीट इंपोर्ट करण्यासाठी, फक्त तुम्हाला हव्या असलेल्या उत्पादनाचा लहान Google Takeout एक्सपोर्ट मागवा.

windows.import.discovery.splitheading = { $count ->
    [one] संभाव्य विभागलेला एक्सपोर्ट · { $count } भाग आढळला
   *[other] संभाव्य विभागलेला एक्सपोर्ट · { $count } भाग आढळले
}

windows.import.discovery.splitunknown = { $count ->
    [one] फक्त भाग { $parts } येथे आहे आणि एकूण भागांची संख्या माहीत नाही. solstone ॲप भाग आपोआप एकत्र करत नाही.
   *[other] फक्त भाग { $parts } येथे आहेत आणि एकूण भागांची संख्या माहीत नाही. solstone ॲप भाग आपोआप एकत्र करत नाही.
}

windows.import.discovery.stopped = { $folder } तपासणे थांबवले आणि त्याच्या सेव्ह केलेल्या सुचवलेल्या गोष्टी आणि डिसमिस केलेल्या नोंदी साफ केल्या. तुम्ही आधी निवडलेल्या इंपोर्टवर त्याचा परिणाम होत नाही.

windows.import.discovery.switchbody = { $oldfolder } तपासणे थांबेल आणि त्याच्या डिसमिसच्या सेव्ह केलेल्या नोंदी साफ होतील. तुम्ही आधी निवडलेल्या इंपोर्टवर त्याचा परिणाम होत नाही.

windows.import.discovery.switchconfirm = फोल्डर बदला

windows.import.discovery.switchheading = नियमित तपासणी { $newfolder } वर हलवायची का?

windows.import.discovery.switchkeep = { $oldfolder } ठेवा

windows.import.discovery.xdghome = या कॉम्प्युटरवर वेगळे Downloads फोल्डर सेट केलेले नाही. solstone ॲप तुमचे संपूर्ण होम फोल्डर तपासणार नाही; त्याऐवजी एखादे विशिष्ट फोल्डर निवडा.

windows.import.errorchecksum = फाइल जशीच्या तशी पोहोचली नाही. ती पुन्हा पाठवून पहा.

windows.import.errorexpired = हा अपूर्ण इंपोर्ट आता तुमच्या जर्नलमध्ये उघडा नाही. सुरुवातीपासून सुरू करण्यासाठी पुन्हा प्रयत्न करा.

windows.import.errornospace = या फाइलसाठी तुमचे जर्नल जिथे आहे तिथे पुरेशी जागा नाही, किंवा तेथे खूप अपूर्ण इंपोर्ट प्रतीक्षेत आहेत. जागा मोकळी करा किंवा इतर इंपोर्ट पूर्ण करा, मग पुन्हा प्रयत्न करा.

windows.import.errorunreadable = या PC वरील प्रतीक्षेत असलेली कॉपी वाचता आली नाही. ती काढून टाका आणि फाइल पुन्हा निवडा.

windows.import.expiredword = मुदत संपली

windows.import.holdoffline = तुमचे जर्नल पुन्हा कनेक्ट होण्याच्या प्रतीक्षेत.

windows.import.intro = तुम्ही येथे निवडलेली किंवा या विंडोवर सोडलेली कोणतीही फाइल जोडते. ती काय आहे हे तुमचे जर्नल ओळखते.

windows.import.morehelper = तुमच्या जर्नलमधील मार्गदर्शक, पर्याय आणि इंपोर्ट इतिहास

windows.import.readytoreviewword = तपासण्यासाठी तयार

windows.import.recenta11y = { $name }, तुमच्या जर्नलमध्ये पोहोचले, { $relative }. तुमच्या जर्नलमध्ये उघडा.

windows.import.recentarrivedplaina11y = { $name }, तुमच्या जर्नलमध्ये पोहोचले, { $relative }.

windows.import.recentcomplete = इंपोर्ट पूर्ण झाला · { $relative }

windows.import.recentcompletea11y = { $name }, इंपोर्ट पूर्ण झाला, { $relative }. तुमच्या जर्नलमध्ये उघडा.

windows.import.recentcompleteplaina11y = { $name }, इंपोर्ट पूर्ण झाला, { $relative }.

windows.import.recentfailed = इंपोर्ट अयशस्वी · { $relative }

windows.import.recentfaileda11y = { $name }, इंपोर्ट अयशस्वी, { $relative }. तुमच्या जर्नलमध्ये उघडा.

windows.import.recentfailedplaina11y = { $name }, इंपोर्ट अयशस्वी, { $relative }.

windows.import.recentmeta = तुमच्या जर्नलमध्ये पोहोचले · { $relative }

windows.import.removereadybody = हे या डिव्हाइसवरील कॉपी काढून टाकते. तुम्ही टाकून देईपर्यंत किंवा मुदत संपेपर्यंत तुमच्या जर्नलमधील प्रतीक्षेतील कॉपी तिथेच राहते.

windows.import.reviewaction = तुमच्या जर्नलमध्ये तपासा

windows.import.reviewactiona11y = तुमच्या जर्नलमध्ये { $name } तपासा

windows.import.reviewdetail = तुमच्या जर्नलमध्ये सेव्ह केले. सुरू करण्यासाठी प्रीव्ह्यू पहा आणि पुष्टी करा.

windows.import.reviewdetailbody = तुमच्या जर्नलमध्ये सेव्ह केले आहे. तुमचे जर्नल प्रतीक्षेतील कॉपी काढून टाकण्यापूर्वी एका तासाच्या आत तपासा.

windows.import.reviewexpired = तुमच्या जर्नलमधील प्रतीक्षेत असलेल्या कॉपीची मुदत संपली. या डिव्हाइसवर फाइल अजून आहे.

windows.import.rowchecking = संपूर्ण फाइल तपासत आहे

windows.import.rowpaused = { $total } पैकी { $sent } वर पॉज केले आहे. पुढे सुरू ठेवता येईल तेव्हा ते येथूनच पुढे जाईल.

windows.import.rowprogress = { $total } पैकी { $sent } ({ $percent }%)

windows.import.rowsending = तुमच्या जर्नलमध्ये पाठवत आहे…

windows.import.sectionreview = तुमच्या तपासणीच्या प्रतीक्षेत

windows.import.sendagainaction = तपासण्यासाठी पुन्हा पाठवा

windows.import.sendagainactiona11y = { $name } तपासण्यासाठी पुन्हा पाठवा

windows.import.stageddays = { $count ->
    [one] { $display } दिवस तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
   *[other] { $display } दिवस तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
}

windows.import.stagedfile = { $file } तुमच्या जर्नलमध्ये तपासण्यासाठी तयार आहे.

windows.import.stagedthoughts = { $count ->
    [one] { $display } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
   *[other] { $display } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
}

windows.import.stagedthoughtsdays = { $thoughts ->
    [one] { $days ->
        [one] { $daysDisplay } दिवसातील { $thoughtsDisplay } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
       *[other] { $daysDisplay } दिवसांतील { $thoughtsDisplay } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
    }
   *[other] { $days ->
        [one] { $daysDisplay } दिवसातील { $thoughtsDisplay } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
       *[other] { $daysDisplay } दिवसांतील { $thoughtsDisplay } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
    }
}

windows.import.statusattentionheadline = इंपोर्टकडे लक्ष देण्याची गरज आहे

windows.import.statusattentionsub = कारण पाहण्यासाठी इंपोर्ट उघडा.

windows.import.statusreviewheadline = { $count ->
    [one] { $display } इंपोर्ट तपासण्यासाठी तयार
   *[other] { $display } इंपोर्ट तपासण्यासाठी तयार
}

windows.import.statusreviewsub = तपासण्यासाठी आणि सुरू करण्यासाठी इंपोर्ट उघडा.

windows.import.tilea11y = इंपोर्ट, { $state }. { $sub }.

windows.import.tilechecking = फाइल तपासत आहे

windows.import.tilediscovery = { $count ->
    [one] { $count } संभाव्य एक्सपोर्ट
   *[other] { $count } संभाव्य एक्सपोर्ट
}

windows.import.tilediscoverya11y = { $count ->
    [one] इंपोर्ट, { $count } संभाव्य एक्सपोर्ट
   *[other] इंपोर्ट, { $count } संभाव्य एक्सपोर्ट
}

windows.import.tilereadycount = { $display } तुमच्या जर्नलमध्ये तयार

windows.import.tilesendingbytes = { $total } पैकी { $sent }

windows.import.tilesendingcount = { $count ->
    [one] { $display } फाइल
   *[other] { $display } फाइल
}

windows.import.tilesendingqueued = { $count ->
    [one] { $total } पैकी { $sent } · आणखी { $count } प्रतीक्षेत
   *[other] { $total } पैकी { $sent } · आणखी { $count } प्रतीक्षेत
}

windows.import.tilewaitingjournal = तुमच्या जर्नलच्या प्रतीक्षेत

windows.import.waitingcount = { $count ->
    [one] { $count } प्रतीक्षेत
   *[other] { $count } प्रतीक्षेत
}

windows.local.confirm = तुम्ही पुष्टी केल्यावर तुमच्या प्रतीक्षेत असलेल्या आठवणी या जर्नलमध्ये जातील.

windows.local.connectsubmit = कनेक्ट करा

windows.local.create = तुमचे जर्नल तयार करा

windows.local.demodevices = डिव्हाइस

windows.local.demonetwork = नेटवर्क

windows.local.demopair = डिव्हाइस पेअर करा

windows.local.demowhere = कुठे ते दाखवा

windows.local.dependency = हे सेट अप करण्यासाठी तुमचे जर्नल कनेक्ट करा. तोपर्यंत तुम्ही या डिव्हाइसवर आठवणी ठेवत राहू शकता.

windows.local.doorcreate = जर्नल सेट अप करा

windows.local.doorhaveone = माझ्याकडे आधीच एक आहे

windows.local.doorhaveonesub = तुमच्या जर्नलमधील पेअरिंग लिंक पेस्ट करा

windows.local.existing = माझ्याकडे आधीच जर्नल आहे

windows.local.failed = या कॉम्प्युटरवर सेटअप पेज उघडता आले नाही. तुम्ही खालील लिंक कॉपी करू शकता.

windows.local.help = तुमचे जर्नल ज्या कॉम्प्युटरवर सुरू आहे तेथे किंवा त्याच्याशी आधीच पेअर केलेल्या कोणत्याही डिव्हाइसवर जर्नलचा डॅशबोर्ड उघडा. छोट्या स्क्रीनवर "अधिक" ने सुरू करा. नेटवर्क व्ह्यूमध्ये डिव्हाइसपर्यंत स्क्रोल करा आणि "डिव्हाइस पेअर करा" निवडा.

windows.local.history = आधी तुमचे जर्नल कनेक्ट करा, म्हणजे किती मागच्या दिवसांपर्यंत जायचे ते फक्त एकदाच निवडावे लागेल.

windows.local.incomplete = तुम्ही कनेक्ट करेपर्यंत या संख्येमध्ये ऑडिओ आणि स्क्रीनच्या आठवणी नसण्याची शक्यता आहे.

windows.local.intro = तुम्ही आत्ता सुरू करू शकता. तुम्ही तुमचे जर्नल कनेक्ट करेपर्यंत तुमच्या आठवणी या डिव्हाइसवर प्रतीक्षेत राहतात.

windows.local.legendbook = तुमच्या जर्नलमध्ये

windows.local.legenddevice = या डिव्हाइसवर

windows.local.legendplay = ॲनिमेशन पुन्हा प्ले करा

windows.local.link = ही लिंक उघडण्यासाठी तुमचे जर्नल कनेक्ट करा.

windows.local.pairinglink = पेअरिंग लिंक

windows.local.pasteplaceholder = पेअरिंग लिंक पेस्ट करा

windows.local.save = या डिव्हाइसवर तुमची निवड सेव्ह करता आली नाही. पुन्हा प्रयत्न करा.

windows.local.saveretrying = या डिव्हाइसवर तुमची निवड अजून सेव्ह करता आली नाही. तुमची निवड येथे लागूच आहे आणि solstone ॲप ती सेव्ह करण्याचा प्रयत्न करत राहील.

windows.local.start = चला आठवणी ठेवायला सुरुवात करूया

windows.local.wait = तुम्ही तुमचे जर्नल कनेक्ट करेपर्यंत तुमच्या आठवणी या डिव्हाइसवर प्रतीक्षेत राहतात.

windows.local.waiting = { $count ->
    [one] { $display } आठवण प्रतीक्षेत
   *[other] { $display } आठवणी प्रतीक्षेत
}

windows.local.welcome = solstone मध्ये तुमचे स्वागत आहे.

windows.logs.availablelogsareshownbelowcheckthe = उपलब्ध लॉग खाली दाखवले आहेत. कॉपी सेव्ह करण्याआधी खंड आहेत का ते तपासण्यासाठी नोंदी पहा.

windows.logs.copysaved = कॉपी सेव्ह केली.

windows.logs.couldntreadthelogfilestry = लॉग फाइल वाचता आल्या नाहीत. पुन्हा प्रयत्न करा.

windows.logs.nologfilesareavailableyettry = अजून लॉग फाइल उपलब्ध नाहीत. ॲप वापरल्यानंतर पुन्हा प्रयत्न करा.

windows.logs.norecentlogsareavailableyettry = अलीकडचे लॉग अजून उपलब्ध नाहीत. ॲप वापरल्यानंतर पुन्हा प्रयत्न करा.

windows.logs.readthelogsbelowthenchoosewhether = खालील लॉग वाचा, मग कॉपी सेव्ह करायची का ते निवडा.

windows.logs.textcontent = सपोर्ट अहवालासाठी कॉपी सेव्ह करण्याआधी solstone ॲपचे अलीकडचे लॉग वाचा. येथून काहीही पाठवले जात नाही.

windows.logs.textcontent2 = अलीकडचे लॉग वाचा

windows.logs.textcontent3 = लॉग वाचत आहे…

windows.logs.textcontent4 = लॉग वाचता आले नाहीत. पुन्हा प्रयत्न करा.

windows.logs.textcontent5 = कॉपी सेव्ह करता आली नाही. दुसऱ्या फोल्डरमध्ये सेव्ह करून पहा.

windows.notice.everythingsavedonthispcisgoing = या PC वर सेव्ह केलेले सर्व आत्ता तुमच्या जर्नलमध्ये जात आहे.

windows.notice.everythingyouturnedonisgoinginto = तुम्ही चालू केलेले सर्व पुन्हा तुमच्या जर्नलमध्ये जात आहे.

windows.notice.intakeisrunningagain = डेटा घेणे पुन्हा सुरू आहे

windows.notice.intakeranintoaproblem = डेटा घेताना समस्या आली

windows.notice.itsgoingintoyourjournalagain = ते पुन्हा तुमच्या जर्नलमध्ये जात आहे.

windows.notice.solstoneisstilloneverythingissaved = solstone अजून चालू आहे. सर्व काही या PC वर सेव्ह केले जाते आणि पुन्हा संपर्क होताच तुमच्या जर्नलमध्ये जाते.

windows.notice.theisback = { $value } पुन्हा सुरू आहे

windows.notice.theneedsyourpermission = { $value } वापरण्यासाठी तुमची परवानगी हवी आहे

windows.notice.thesolstoneiconinthetaskbarsays = टास्कबारमधील solstone आयकन काय चुकले ते सांगतो.

windows.notice.windowsprivacysettingsareblockingitturn = windows गोपनीयता सेटिंग्ज ते रोखत आहेत. डेस्कटॉप ॲप्ससाठी { $value } ॲक्सेस चालू करा, म्हणजे ते पुन्हा तुमच्या जर्नलमध्ये जाईल.

windows.notice.yourjournalisbackinreach = तुमच्या जर्नलशी पुन्हा संपर्क होत आहे

windows.notice.yourjournalisoutofreach = तुमच्या जर्नलशी संपर्क होत नाही

windows.notices.apionly = तुमच्या जर्नलमध्ये नोटिफिकेशनचा इतिहास अजून तयार नाही. तो येथे उघडण्यासाठी तुमचे जर्नल अपडेट करा.

windows.notices.body = तुमच्या जर्नलमध्ये नोटिफिकेशन उघडा.

windows.notices.denied = windows नोटिफिकेशन solstone साठी बंद आहेत. ती चालू करण्यासाठी Settings > System > Notifications उघडा.

windows.notices.deniedcta = windows सेटिंग्ज उघडा

windows.notices.device.offline.body = तुमच्या जर्नलशी संपर्क होत नसताना सेव्ह केलेले सर्व या PC वर राहते.

windows.notices.device.offline.recovered = तुमच्या जर्नलशी पुन्हा संपर्क होताच हा PC पुन्हा कनेक्ट झाला.

windows.notices.device.offline.title = या PC ला तुमच्या जर्नलशी संपर्क साधता आला नाही

windows.notices.device.permission.body = windows ने एका स्रोताचा ॲक्सेस रोखला. तुमचे स्रोत आणि windows गोपनीयता सेटिंग्ज तपासा.

windows.notices.device.permission.recovered = परवानगीची चेतावणी निघून गेली. काय चालू आहे ते पाहण्यासाठी तुमचे स्रोत तपासा.

windows.notices.device.permission.title = या PC वरील एका स्रोताला परवानगीची गरज होती

windows.notices.device.resolved = सुटली

windows.notices.device.stopped.body = डेटा घेताना समस्या आली. ती निघून गेली नसेल तर टास्कबारमधील solstone आयकन पहा.

windows.notices.device.stopped.recovered = समस्या सुटली आणि डेटा घेणे पुन्हा सुरू झाले.

windows.notices.device.stopped.title = या PC वर डेटा घेताना समस्या आली

windows.notices.history = नोटिफिकेशनचा इतिहास

windows.notices.locked = तुमचे जर्नल लॉक केलेले आहे. नोटिफिकेशन वाचण्यासाठी ते उघडून अनलॉक करा.

windows.notices.off = बंद. तुम्ही तरीही कधीही नोटिफिकेशनचा इतिहास उघडू शकता.

windows.notices.offline = आत्ता तुमच्या जर्नलशी संपर्क होत नाही.

windows.notices.older = नोटिफिकेशनचा इतिहास वाचण्यासाठी तुमचे जर्नल अपडेट करा.

windows.notices.on = चालू. नवीन नोटिफिकेशन windows वर दिसतात आणि तुम्ही ती इतरत्र वाचल्यानंतर तुमच्या पुढील सिंकमध्ये निघून जातात.

windows.notices.open = नोटिफिकेशनचा इतिहास उघडा

windows.notices.recovery = ते नोटिफिकेशन उघडता आले नाही. ते पाहण्यासाठी नोटिफिकेशनचा इतिहास उघडा.

windows.notices.section = नोटिफिकेशन

windows.notices.toggle = या PC वरील नोटिफिकेशन

windows.notices.unpaired = नोटिफिकेशनचा इतिहास वाचण्यासाठी आधी जर्नल पेअर करा.

windows.obsidian.chooseobsidianvault = तुमचा Obsidian vault निवडा

windows.obsidian.vault = vault

windows.obsidian.warning = तुमच्या जर्नलमध्ये दुसऱ्या डिव्हाइसवरून आलेला { $vault } नावाचा vault आधीच आहे. पुढे सुरू ठेवल्यास दोन्ही डिव्हाइसवरील बदल तुमच्या जर्नलमध्ये जातील.

windows.obsidian.warningdate = तुमच्या जर्नलमध्ये दुसऱ्या डिव्हाइसवरून आलेला { $vault } नावाचा vault आधीच आहे, शेवटचे अपडेट { $date }. पुढे सुरू ठेवल्यास दोन्ही डिव्हाइसवरील बदल तुमच्या जर्नलमध्ये जातील.

windows.obsidian.warningdevice = तुमच्या जर्नलमध्ये { $device } वरून आलेला { $vault } नावाचा vault आधीच आहे. पुढे सुरू ठेवल्यास दोन्ही डिव्हाइसवरील बदल तुमच्या जर्नलमध्ये जातील.

windows.obsidian.warningdevicedate = तुमच्या जर्नलमध्ये { $device } वरून आलेला { $vault } नावाचा vault आधीच आहे, शेवटचे अपडेट { $date }. पुढे सुरू ठेवल्यास दोन्ही डिव्हाइसवरील बदल तुमच्या जर्नलमध्ये जातील.

windows.pair.abandon = पेअरिंग सुरुवातीपासून सुरू करायचे का?

windows.pair.abandonbody = सुरुवातीपासून सुरू केल्यास येथील हे अपूर्ण पेअरिंग साफ होईल. तुम्हाला तुमच्या जर्नलमधून नवीन लिंक लागेल.

windows.pair.alreadypaired = हा PC आधीच पेअर केलेला आहे. तुमचे सध्याचे पेअरिंग बदललेले नाही.

windows.pair.checking = कनेक्शन तपासत आहे…

windows.pair.compare = दोन्ही चित्रे, त्यांचे रंग आणि कोन आणि दोन्ही शब्द तुमच्या जर्नलच्या नेटवर्क व्ह्यूमधील खुणेशी ताडून पहा.

windows.pair.details = पूर्ण खूण

windows.pair.disconnect = हा PC डिस्कनेक्ट करा

windows.pair.disconnectbody = जे तुमच्या जर्नलमध्ये आधीच पोहोचले आहे ते तिथे राहते. या PC वरून आणखी काहीही जर्नलमध्ये जात नाही आणि अजून प्रतीक्षेत असलेले सर्व तुम्ही पुढे पेअर कराल त्या जर्नलमध्ये जाते. तुम्ही तिथून हा PC काढून टाकेपर्यंत तुमचे जर्नल तो अजूनही सूचीत दाखवू शकते.

windows.pair.disconnectconfirm = हा PC डिस्कनेक्ट करायचा का?

windows.pair.disconnectfailed = हा PC डिस्कनेक्ट करणे पूर्ण करता आले नाही. पुन्हा प्रयत्न करा.

windows.pair.disconnectfirst = हा PC आधीच पेअर केलेला आहे. नवीन जर्नल पेअर करण्यासाठी आधी हा PC डिस्कनेक्ट करा. तुमचे सध्याचे पेअरिंग बदललेले नाही.

windows.pair.ended = हे पेअरिंग संपले आहे

windows.pair.endedbody = तुमच्या जर्नलशी कनेक्ट करण्यासाठी या डिव्हाइसला नवीन पेअरिंगची गरज आहे.

windows.pair.full = { $color1 } { $picture1 } { $angle1 }° · { $color2 } { $picture2 } { $angle2 }° · { $word1 } · { $word2 }

windows.pair.insecure = ही लिंक HTTPS शिवाय रिले पत्ता वापरते. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या.

windows.pair.interrupted = तुम्ही खूण तपासण्याआधीच पेअरिंग थांबले. तुमच्या जर्नलमधून नवीन लिंक उघडा.

windows.pair.invalid = ही पेअरिंग लिंक काम करणार नाही. तुमच्या जर्नलमधून नवीन लिंक घ्या.

windows.pair.keep = हा प्रयत्न ठेवा

windows.pair.keeppaired = पेअर केलेले ठेवा

windows.pair.link = नवीन लिंक वापरा

windows.pair.local = या कॉम्प्युटरवरील जर्नलशी पेअर करायचे का?

windows.pair.localcheck = पेअर करण्याआधी तुमच्या जर्नलच्या नेटवर्क व्ह्यूमधील खूण तपासा.

windows.pair.localfail = या कॉम्प्युटरवरील जर्नल पडताळता आले नाही. त्याच कॉम्प्युटर खात्यात तुमचे जर्नल उघडा आणि पुन्हा प्रयत्न करा.

windows.pair.localmismatch = या कॉम्प्युटरवरील जर्नल पेअरिंग लिंकशी जुळत नाही. तुमच्या जर्नलमधून पुन्हा सुरुवात करा.

windows.pair.mismatch = खुणा जुळत नाहीत. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या.

windows.pair.pending = तुमची प्रगती या डिव्हाइसवर आहे. पेअरिंग पूर्ण करण्यासाठी पुन्हा प्रयत्न करा.

windows.pair.restart = पेअरिंग सुरुवातीपासून सुरू करा

windows.pair.retained = तुमचे पेअरिंग अजूनही या डिव्हाइसवर आहे. तुमचे जर्नल सुरू आहे याची खात्री करा आणि पुन्हा प्रयत्न करा.

windows.pair.storagebody = या PC वरील पेअरिंगचा तपशील वाचता किंवा सेव्ह करता आला नाही.

windows.pair.unfinished = पेअरिंगची पुष्टी झालेली नाही

windows.pair.unknown = कनेक्शन पडताळता आले नाही

windows.pair.unreadable = तुमच्या जर्नलची खूण दाखवता आली नाही. पेअर करण्यापूर्वी पुन्हा प्रयत्न करा.

windows.pill.held = खुणेची पुष्टी करा

windows.pill.heldwaitingcount = { $count ->
    [one] खुणेची पुष्टी करा · { $count } प्रतीक्षेत
   *[other] खुणेची पुष्टी करा · { $count } प्रतीक्षेत
}

windows.pill.offline = ऑफलाइन

windows.pill.offlinewaitingcount = { $count ->
    [one] ऑफलाइन · { $count } प्रतीक्षेत
   *[other] ऑफलाइन · { $count } प्रतीक्षेत
}

windows.pill.readytoreviewcount = { $count ->
    [one] { $count } तपासण्यासाठी तयार
   *[other] { $count } तपासण्यासाठी तयार
}

windows.pill.refused = पुन्हा पेअर करा

windows.pill.refusedwaitingcount = { $count ->
    [one] पुन्हा पेअर करा · { $count } प्रतीक्षेत
   *[other] पुन्हा पेअर करा · { $count } प्रतीक्षेत
}

windows.pill.syncingcount = { $count ->
    [one] { $count } सिंक होत आहे
   *[other] { $count } सिंक होत आहेत
}

windows.pill.syncinglinger = सिंक होत आहे

windows.pill.syncpaused = सिंक पॉज केले

windows.pill.syncpausedwaitingcount = { $count ->
    [one] सिंक पॉज केले · { $count } प्रतीक्षेत
   *[other] सिंक पॉज केले · { $count } प्रतीक्षेत
}

windows.pill.waitingcount = { $count ->
    [one] { $count } प्रतीक्षेत
   *[other] { $count } प्रतीक्षेत
}

windows.quantity.hours = { $count ->
    [one] { $display } तास
   *[other] { $display } तास
}

windows.quantity.items = { $count ->
    [one] { $display } आयटम
   *[other] { $display } आयटम
}

windows.quantity.minutes = { $count ->
    [one] { $display } मिनिट
   *[other] { $display } मिनिटे
}

windows.quantity.notes = { $count ->
    [one] { $display } नोट
   *[other] { $display } नोट्स
}

windows.quantity.pages = { $count ->
    [one] { $display } पेज
   *[other] { $display } पेज
}

windows.quantity.screenshots = { $count ->
    [one] { $display } स्क्रीनशॉट
   *[other] { $display } स्क्रीनशॉट
}

windows.screen.activitydegradeddetail = या PC वर ॲक्टिव्हिटी घेणे थांबले. तुम्हाला आत्ता तिची गरज नसेल तर ॲक्टिव्हिटी बंद करा.

windows.screen.activityfaultdetail = पुन्हा प्रयत्न करूनही ॲक्टिव्हिटी घेणे थांबले. पुन्हा प्रयत्न करण्यासाठी डेटा घेणे रीस्टार्ट करा.

windows.screen.activityfaulttile = ॲक्टिव्हिटी घेणे थांबले.

windows.screen.faultdetail = पुन्हा प्रयत्न करूनही स्क्रीन डेटा घेणे थांबले. पुन्हा प्रयत्न करण्यासाठी डेटा घेणे रीस्टार्ट करा.

windows.screen.faulttile = स्क्रीन डेटा घेणे थांबले.

windows.screen.policyfaultdetail = तुमची वगळलेल्यांची सूची वाचता येत नसताना स्क्रीन डेटा घेणे, तसेच ॲप, विंडो आणि पेजचा तपशील घेणे थांबते. ती डीफॉल्ट सूचीवर रीसेट करा.

windows.screen.policyfaulttile = तुमची वगळलेल्यांची सूची वाचता आली नाही.

windows.screen.resetexclusions = वगळलेल्यांची सूची रीसेट करा

windows.screen.resetexclusionsfailed = तुमची वगळलेल्यांची सूची सेव्ह करता आली नाही. या PC वरील मोकळी जागा तपासा, मग पुन्हा प्रयत्न करा.

windows.screen.turnoffactivity = ॲक्टिव्हिटी बंद करा

windows.screenshots.bringcount = { $count ->
    [one] { $display } स्क्रीनशॉट जर्नलमध्ये आणा
   *[other] { $display } स्क्रीनशॉट जर्नलमध्ये आणा
}

windows.screenshots.cantcount = { $count ->
    [one] { $display } स्क्रीनशॉट जर्नलमध्ये येऊ शकत नाही, त्यामुळे तो फोल्डरमध्येच राहतो.
   *[other] { $display } स्क्रीनशॉट जर्नलमध्ये येऊ शकत नाहीत, त्यामुळे ते फोल्डरमध्येच राहतात.
}

windows.screenshots.unreadable = { $folder } वाचता येत नाही.

windows.screenshots.unreadablecount = { $count ->
    [one] { $display } स्क्रीनशॉट वाचता आला नाही.
   *[other] { $display } स्क्रीनशॉट वाचता आले नाहीत.
}

windows.share.close = बंद करा

windows.share.image = शेअर केलेली इमेज

windows.share.many = हे तुमच्या जर्नलमध्ये आणायचे का?

windows.share.one = हे तुमच्या जर्नलमध्ये आणायचे का?

windows.share.text = शेअर केलेला मजकूर

windows.share.uncertain = पुन्हा शेअर करण्याआधी काय सेव्ह झाले हे पाहण्यासाठी solstone ॲपमधील इंपोर्ट तपासा.

windows.share.unsupported = मजकूर, इमेज किंवा फाइल शेअर करा.

windows.sharedsources.also = इतरत्रही आहे

windows.sharedsources.labelage = { $label } · { $relative }

windows.sharedsources.labelstate = { $label } · { $state }

windows.sharedsources.labelstateage = { $label } · { $state } · { $relative }

windows.sharedsources.many = { $count } इतर डिव्हाइसवरून

windows.sharedsources.one = दुसऱ्या डिव्हाइसवरून

windows.sharedsources.stateage = { $state } · { $relative }

windows.socialjoin.checking = तपासत आहे…

windows.socialjoin.discardinvite = आमंत्रण टाकून द्या

windows.socialjoin.needsupdatebody = या आमंत्रणासाठी शेअरिंगला सपोर्ट करणारी तुमच्या जर्नलची नवीन आवृत्ती आवश्यक आहे. हे आमंत्रण या डिव्हाइसवर सेव्ह राहते, त्यामुळे ते पुन्हा पाठवून घ्यावे लागणार नाही. तुमचे जर्नल अपडेट झाल्यावर पुन्हा प्रयत्न करा.

windows.socialjoin.needsupdatetitle = तुमचे जर्नल हे आमंत्रण अजून उघडू शकत नाही

windows.socialjoin.notreadybody = तुमचे जर्नल अजून सेट अप किंवा रिस्टोअर होत आहे. हे आमंत्रण या डिव्हाइसवर सेव्ह राहते, त्यामुळे ते पुन्हा पाठवून घ्यावे लागणार नाही. तुमच्या जर्नलमध्ये पूर्ण करा, मग पुन्हा प्रयत्न करा.

windows.socialjoin.notreadytitle = तुमचे जर्नल अजून तयार नाही

windows.socialjoin.openyourjournal = तुमचे जर्नल उघडा

windows.socialjoin.stillneedsupdate = आत्ताच तपासले. तुमचे जर्नल अजूनही हे आमंत्रण उघडू शकत नाही.

windows.socialjoin.stillnotready = आत्ताच तपासले. तुमचे जर्नल अजूनही सेट अप किंवा रिस्टोअर होत आहे.

windows.socialjoin.unreachable = आत्ता तुमचे जर्नल तपासता आले नाही. आमंत्रण या डिव्हाइसवर अजूनही सेव्ह आहे. थोड्या वेळाने पुन्हा प्रयत्न करा.

windows.technical.listfailed = बाजूला ठेवलेले आयटम आत्ता वाचता आले नाहीत.

windows.technical.onthisdevice = या PC वर

windows.technical.quarantinenote = सेव्ह होऊ न शकलेले किंवा तुमच्या जर्नलमध्ये जाऊ न शकलेले आयटम. तुम्ही हटवेपर्यंत ते येथेच राहतात.

windows.technical.refusedcount = { $count ->
    [one] पुन्हा प्रयत्न करण्यापूर्वी { $count } कॉपी जास्त वेळ प्रतीक्षेत आहे.
   *[other] पुन्हा प्रयत्न करण्यापूर्वी { $count } कॉपी जास्त वेळ प्रतीक्षेत आहेत.
}

windows.technical.remove = हटवा

windows.technical.removeconfirm = या PC वरून हटवायचे का?

windows.technical.removefailed = हा आयटम आत्ता हटवता आला नाही.

windows.tile.menu.manage = "टाइल" मध्ये व्यवस्थापित करा

windows.tile.menu.moreoptions = अधिक पर्याय

windows.tile.menu.reload = पुन्हा लोड करा

windows.tile.menu.reloadtile = टाइल पुन्हा लोड करा

windows.tile.notice.busy = तुमच्या जर्नलवर खूप जास्त टाइल उघड्या आहेत. तुम्ही वापरत नसलेली एक टाइल बंद करा किंवा नंतर पुन्हा प्रयत्न करा.

windows.tile.notice.caption = टाइल

windows.tile.notice.closed = ही टाइल बंद झाली. ती अजूनही तेथे असल्यास होमवरून पुन्हा उघडा.

windows.tile.notice.gate = टाइल उघडण्यासाठी Microsoft Edge WebView2 ची नवीन आवृत्ती आवश्यक आहे.

windows.tile.notice.offline = आत्ता तुमच्या जर्नलशी संपर्क होत नाही. ही टाइल उघडण्यासाठी पुन्हा कनेक्ट करा.

windows.tile.notice.unpaired = ही टाइल उघडण्यासाठी तुमचे जर्नल कनेक्ट करा.

windows.tile.window.title = { $name } · { $origin }

windows.time.checkedday = { $count ->
    [one] { $display } दिवसापूर्वी तपासले
   *[other] { $display } दिवसांपूर्वी तपासले
}

windows.time.checkedhour = { $count ->
    [one] { $display } तासापूर्वी तपासले
   *[other] { $display } तासांपूर्वी तपासले
}

windows.time.checkedminute = { $count ->
    [one] { $display } मिनिटापूर्वी तपासले
   *[other] { $display } मिनिटांपूर्वी तपासले
}

windows.time.nextsave = { $minutes }:{ $seconds } नंतर

windows.time.takenhours = { $count ->
    [one] { $display } तासापूर्वी
   *[other] { $display } तासांपूर्वी
}

windows.tray.checkforupdates = अपडेट तपासा…

windows.tray.connectedallcaughtup = कनेक्ट झाले · सर्व अद्ययावत आहे

windows.tray.connectedwaitingcount = { $count ->
    [one] कनेक्ट झाले · { $count } प्रतीक्षेत
   *[other] कनेक्ट झाले · { $count } प्रतीक्षेत
}

windows.tray.lessthanaminute = एका मिनिटापेक्षा कमी

windows.tray.needsarestart = रीस्टार्ट आवश्यक

windows.tray.onbut = चालू, पण { $needs }

windows.tray.onconnectedtoyourjournal = चालू, तुमच्या जर्नलशी कनेक्ट झाले

windows.tray.onnotconnectedtoajournal = चालू, जर्नलशी कनेक्ट केलेले नाही

windows.tray.onsavedonthispc = चालू, या PC वर सेव्ह केले

windows.tray.solstonewaitingforyoutoconfirmyour = solstone · तुमच्या जर्नलच्या खुणेची पुष्टी होण्याच्या प्रतीक्षेत

windows.tray.starting = सुरू होत आहे…

windows.tray.storagefaultforowner = या PC वर सेव्ह करता येत नाही

windows.tray.text = { $tooltip } { $notice }

windows.tray.theneedspermissioninwindowssettings = { $value } वापरण्यासाठी windows सेटिंग्जमध्ये परवानगी आवश्यक आहे

windows.tray.thestoppedgoingintoyourjournal = { $value } तुमच्या जर्नलमध्ये जाणे थांबले

windows.tray.unknownjournalseenat = { $name } येथे अज्ञात जर्नल दिसले

windows.tray.unknownjournalseenthroughtherelay = रिलेमार्फत अज्ञात जर्नल दिसले

windows.tray.updateavailable = अपडेट उपलब्ध आहे

windows.tray.updatecheckfailed = अपडेट तपासता आले नाही

windows.tray.updateready = अपडेट तयार आहे · बंद करून पुन्हा उघडल्यावर इंस्टॉल होते

windows.ui.accesswasdenied = ॲक्सेस नाकारला गेला.

windows.ui.accesswasdeniedcheckwindowspermissionsfor = ॲक्सेस नाकारला गेला. या स्रोतासाठी windows परवानग्या तपासा, मग पुन्हा प्रयत्न करा.

windows.ui.activex474d1b75 = सक्रिय:

windows.ui.activex68f50a9b = { $leading }· सक्रिय

windows.ui.activex96879611 = सक्रिय

windows.ui.activity = ॲक्टिव्हिटी

windows.ui.activityisstillon = ॲक्टिव्हिटी अजूनही चालू आहे.

windows.ui.addappnameswindowtitlesandpage = ॲपची नावे, विंडोची शीर्षके आणि पेजचे पत्ते, तसेच तुम्ही सक्रिय आहात की निष्क्रिय किंवा हा PC लॉक आहे का हे तुमच्या जर्नलमध्ये जोडा. स्क्रीन चालू असताना हे चालू असते आणि त्यासोबतच पॉज होते. पेजच्या पत्त्यांमध्ये साइट आणि पाथ असतो, ? किंवा # नंतर काहीही नाही.

windows.ui.addmore = आणखी जोडा

windows.ui.addspdfsaudioimagesandtextyouchoosehereordropont = तुमच्या जर्नलमध्ये आणण्यासाठी फाइल निवडा किंवा त्या या विंडोवर सोडा.

windows.ui.addthesolstoneextension = solstone एक्सटेंशन जोडा.

windows.ui.addto = { $value } मध्ये जोडा

windows.ui.aglobalshortcuttopauseandresume = कुठूनही डेटा घेणे पॉज आणि पुन्हा सुरू करण्यासाठी ग्लोबल शॉर्टकट.

windows.ui.allcaughtup = सर्व अद्ययावत आहे

windows.ui.allofit = सर्व काही

windows.ui.allsourceson = सर्व स्रोत चालू

windows.ui.alouderinputforquietmicrophoneschanges = कमी आवाज येणाऱ्या मायक्रोफोनसाठी मोठा इनपुट आवाज. बदल लगेच लागू होतात. जास्त बूस्टमुळे शांत खोलीत पार्श्वभूमीचा जास्त आवाज येऊ शकतो.

windows.ui.alreadyonhome = आधीच होमवर आहे

windows.ui.amountsince = { $date } या तारखेपासून { $total }

windows.ui.anewlinkfromyourjournalcanbepastedhere = तुमच्या जर्नलमधील नवीन लिंक येथे पेस्ट करता येते.

windows.ui.anotherpairinglinkcouldnotbeadded = दुसरी पेअरिंग लिंक जोडता आली नाही.

windows.ui.april = एप्रिल

windows.ui.arg0 = { $leading }· { $arg0 }

windows.ui.arg0arg1 = { $arg0 }
{ $arg1 }

windows.ui.arg0arg1arg2 = { $arg0 } { $arg1 }, { $arg2 }

windows.ui.arg0bytes = { $arg0 } बाइट

windows.ui.arg0gb = { $arg0 } GB

windows.ui.arg0kb = { $arg0 } KB

windows.ui.arg0kbx75b11ba1 = { $arg0 } KB

windows.ui.arg0mb = { $arg0 } MB

windows.ui.arg0mbxff882f00 = { $arg0 } MB

windows.ui.arg0minago = { $arg0 } मि आधी

windows.ui.arg0needsattention = { $arg0 }: लक्ष देण्याची गरज आहे

windows.ui.arg0ofarg1inyourjournal = { $arg1 } पैकी { $arg0 } तुमच्या जर्नलमध्ये

windows.ui.arg0tb = { $arg0 } TB

windows.ui.arg0x211b8ba1 = { $arg0 }%

windows.ui.ascreenshotalreadyinyourjournalstaysthereifyoude = तुमच्या जर्नलमध्ये आधीच असलेला स्क्रीनशॉट तुम्ही फोल्डरमधून हटवला तरी तिथेच राहतो.

windows.ui.ascreenshotthatsonlycopiedtotheclipboardisntsave = फक्त क्लिपबोर्डवर कॉपी केलेला स्क्रीनशॉट सेव्ह होत नाही, त्यामुळे तो जर्नलमध्ये येत नाही.

windows.ui.asegmentisa5minutelocal = भाग म्हणजे 5 मिनिटांचे लोकल बंडल, जे तुमच्या जर्नलला मिळेपर्यंत येथेच राहते.

windows.ui.attentionneeded = लक्ष देण्याची गरज आहे

windows.ui.audio = ऑडिओ

windows.ui.august = ऑगस्ट

windows.ui.automaticchecksareoff = आपोआप तपासणी बंद आहे

windows.ui.automaticchecksareon = आपोआप तपासणी चालू आहे

windows.ui.awindowthatclosesormovescan = बंद होणारी किंवा हलणारी विंडो वगळणे लागू होण्याआधी जास्तीत जास्त एका फ्रेमपुरती दिसू शकते.

windows.ui.backgrounddatauserestricted = बॅकग्राउंड डेटा वापर मर्यादित आहे

windows.ui.browsers = ब्राउझर

windows.ui.browserstateunavailable = ब्राउझरची स्थिती आत्ता उपलब्ध नाही. थोड्या वेळाने पुन्हा प्रयत्न करा.

windows.ui.change = बदला

windows.ui.checkedjustnow = आत्ताच तपासले

windows.ui.checkforupdates = अपडेट तपासा

windows.ui.checking = तपासत आहे…

windows.ui.checkingforupdates = अपडेट तपासत आहे…

windows.ui.checkingword = तपासत आहे…

windows.ui.checkingyourjournal = तुमचे जर्नल तपासत आहे.

windows.ui.chooseafolder = फोल्डर निवडा.

windows.ui.chooseafolderxdbec742d = फोल्डर निवडा…

windows.ui.chooseanapptoexclude = वगळण्यासाठी ॲप निवडा

windows.ui.choosearunningapp = सुरू असलेले ॲप निवडा…

windows.ui.choosefiles = फाइल निवडा…

windows.ui.choosefolder = फोल्डर निवडा

windows.ui.choosehowfarbacktostartthenbringthemin = किती मागच्या दिवसांपासून सुरू करायचे ते निवडा, मग ते जर्नलमध्ये आणा.

windows.ui.choosethefolderyourscreenshotssaveto = तुमचे स्क्रीनशॉट ज्या फोल्डरमध्ये सेव्ह होतात ते निवडा

windows.ui.choosewhatstaysoutofyourjournal = तुमच्या जर्नलमधून काय वगळायचे ते निवडा. बदल लगेच लागू होतात.

windows.ui.claimednotverified = स्वतः सांगितलेली, पडताळलेली नाही

windows.ui.clickthenpressyourshortcut = क्लिक करा, मग तुमचा शॉर्टकट दाबा

windows.ui.closenavigation = नेव्हिगेशन बंद करा

windows.ui.computersound = कॉम्प्युटरचा आवाज

windows.ui.computersoundlevel = कॉम्प्युटरच्या आवाजाची पातळी

windows.ui.confirmthemark = खुणेची पुष्टी करा

windows.ui.confirmyourjournalsmarktoopen = ते उघडण्यासाठी तुमच्या जर्नलच्या खुणेची पुष्टी करा

windows.ui.connectajournal = जर्नल कनेक्ट करा

windows.ui.connected = कनेक्ट झाले

windows.ui.connectedto = कनेक्ट झाले: { $value }

windows.ui.connecting = कनेक्ट होत आहे…

windows.ui.connectingx3d6df245 = कनेक्ट होत आहे

windows.ui.connection = कनेक्शन

windows.ui.connecttoyourjournal = तुमच्या जर्नलशी कनेक्ट करा

windows.ui.connectyourjournal = तुमचे जर्नल कनेक्ट करा

windows.ui.continuethisconnection = हे कनेक्शन पुढे सुरू ठेवा

windows.ui.copied = कॉपी केले

windows.ui.copythefulllinkfromyourchatandopenitagain = तुमच्या चॅटमधून पूर्ण लिंक कॉपी करा आणि ती पुन्हा उघडा.

windows.ui.couldnotpausetryagain = पॉज करता आले नाही. पुन्हा प्रयत्न करा.

windows.ui.couldnotresumetryagain = पुन्हा सुरू करता आले नाही. पुन्हा प्रयत्न करा.

windows.ui.couldnotsavethischoiceitmay = ही निवड सेव्ह करता आली नाही. रीस्टार्टनंतर ती बदलू शकते. पुन्हा प्रयत्न करा.

windows.ui.couldnotsavethisdismissaltryagain = हे डिसमिस केल्याचा बदल सेव्ह करता आला नाही. पुन्हा प्रयत्न करा.

windows.ui.couldnotsaveturningthisoffitisoffnowbutmayturnon = हे बंद केल्याचा बदल सेव्ह करता आला नाही. ते आत्ता बंद आहे, पण रीस्टार्टनंतर पुन्हा चालू होऊ शकते. पुन्हा प्रयत्न करा.

windows.ui.couldnotsaveturningthisonitstaysofftryagain = हे चालू केल्याचा बदल सेव्ह करता आला नाही. ते बंदच राहते. पुन्हा प्रयत्न करा.

windows.ui.couldnotsaveyoursetupprogresstry = तुमची सेटअप प्रगती सेव्ह करता आली नाही. पुन्हा प्रयत्न करा.

windows.ui.couldnotupdatestartatlogin = लॉग इन केल्यावर उघडण्याचे सेटिंग अपडेट करता आले नाही

windows.ui.couldntcheckforupdates = अपडेट तपासता आली नाहीत

windows.ui.couldntcheckforupdatessolstonewas = अपडेट तपासता आली नाहीत. solstone { $v } आधी आढळले होते

windows.ui.couldntcountyourscreenshots = तुमचे स्क्रीनशॉट मोजता आले नाहीत.

windows.ui.couldntdownloadsolstone = solstone { $value } डाउनलोड करता आले नाही

windows.ui.couldntdownloadupdate = अपडेट डाउनलोड करता आले नाही

windows.ui.couldntfindascreenshotsfolderonthispcchoosethefo = या PC वर Screenshots फोल्डर आढळले नाही. तुमचे स्क्रीनशॉट ज्या फोल्डरमध्ये सेव्ह होतात ते निवडा.

windows.ui.couldntfinishdiscardingwhatsleft = टाकून देणे पूर्ण करता आले नाही. उरलेले अजूनही या PC वर आहे.

windows.ui.couldntinstallupdate = अपडेट इंस्टॉल करता आले नाही

windows.ui.couldntloadthesolstoneapps = आत्ता solstone ॲपची स्थिती लोड करता आली नाही.

windows.ui.couldntopenthestorepagein = { $value } मध्ये स्टोअर पेज उघडता आले नाही. थोड्या वेळाने पुन्हा प्रयत्न करा.

windows.ui.couldntopenyourjournal = तुमचे जर्नल उघडता आले नाही.

windows.ui.couldntopenyourjournaltryagain = तुमचे जर्नल उघडता आले नाही. पुन्हा प्रयत्न करा.

windows.ui.couldntreachyourjournaloveryour = तुमच्या खाजगी नेटवर्कवरून तुमच्या जर्नलशी संपर्क साधता आला नाही. तुमच्या जर्नलच्याच Wi-Fi शी जोडून घ्या, मग तुमच्या जर्नलमधील नवीन पेअरिंग लिंकने पुन्हा प्रयत्न करा.

windows.ui.couldntreadimportsonthisdevicenothinghasbeenremo = या PC वरील इंपोर्ट वाचता आले नाहीत. काहीही काढून टाकलेले नाही.

windows.ui.couldntreadyoursavedsourcechoices = तुमच्या सेव्ह केलेल्या स्रोतांच्या निवडी वाचता आल्या नाहीत. स्रोत बंद आहेत. सेटिंग्जमध्ये तुमचे स्रोत पुन्हा निवडा.

windows.ui.couldntregisterthatshortcut = तो शॉर्टकट रजिस्टर करता आला नाही

windows.ui.couldntremovethistryagain = हे काढून टाकता आले नाही. पुन्हा प्रयत्न करा.

windows.ui.couldntturntryagain = हे चालू करता आले नाही. पुन्हा प्रयत्न करा.

windows.ui.couldntverifyjournalsonothing = तुमच्या जर्नलची पडताळणी झाली नाही, त्यामुळे काहीही कनेक्ट झाले नाही. पुन्हा प्रयत्न करा किंवा पेअरिंग लिंक पेस्ट करा.

windows.ui.dayago = { $count ->
    [one] { $count } दिवसापूर्वी
   *[other] { $count } दिवसांपूर्वी
}

windows.ui.december = डिसेंबर

windows.ui.deliveredcount = { $count ->
    [one] { $count } पोहोचला
   *[other] { $count } पोहोचले
}

windows.ui.desktopactivity = डेस्कटॉपवरील ॲक्टिव्हिटी

windows.ui.devicechoice = डिव्हाइसची निवड

windows.ui.devicepriority = डिव्हाइसचा प्राधान्यक्रम

windows.ui.disable = बंद करा

windows.ui.dontstartatlogin = लॉग इन केल्यावर उघडू नका

windows.ui.downloaddeferredconnectionstatusunknown = डाउनलोड पुढे ढकलले: कनेक्शनची स्थिती अज्ञात

windows.ui.downloaddeferredmeteredconnection = मीटर केलेल्या कनेक्शनवर डाउनलोड पुढे ढकलले

windows.ui.downloaddeferredwhileroaming = रोमिंग सुरू असताना डाउनलोड पुढे ढकलले

windows.ui.downloadingsolstone = solstone { $v } डाउनलोड होत आहे

windows.ui.downloadthelatestfromsolstoneappdownloadwindows = solstone.app/download/windows वरून नवीनतम आवृत्ती डाउनलोड करा

windows.ui.edgeandfirefoxsettoenglish = Edge आणि Firefox इंग्रजीवर सेट

windows.ui.enable = चालू करा

windows.ui.enablethepauseresumeshortcut = पॉज / पुन्हा सुरू करण्याचा शॉर्टकट चालू करा

windows.ui.errorword = त्रुटी

windows.ui.esctocancel = रद्द करण्यासाठी esc

windows.ui.everypicturesavedinarg0comesinnotonlyyourscreens = { $arg0 } मध्ये सेव्ह केलेले फक्त तुमचे स्क्रीनशॉटच नाही, तर प्रत्येक चित्र जर्नलमध्ये येते.

windows.ui.everythingisinyourjournal = सर्व काही तुमच्या जर्नलमध्ये आहे

windows.ui.exclude = वगळा

windows.ui.exclusionactivity = वगळण्याची ॲक्टिव्हिटी

windows.ui.failedtoacquiresetuplock = सेटअप आत्ता उपलब्ध नाही. solstone ॲप रीस्टार्ट करा आणि पुन्हा प्रयत्न करा.

windows.ui.february = फेब्रुवारी

windows.ui.file = फाइल

windows.ui.files = फाइल

windows.ui.finishconnecting = कनेक्ट करणे पूर्ण करा

windows.ui.finishconnectingtoyourjournal = तुमच्या जर्नलशी कनेक्ट करणे पूर्ण करा

windows.ui.finishthecurrentconnectionthentryagain = आत्ताचे कनेक्शन पूर्ण करा, मग पुन्हा प्रयत्न करा.

windows.ui.folder = फोल्डर

windows.ui.foundjournalpc = या PC वर तुमचे जर्नल आढळले

windows.ui.from = { $value } मधून

windows.ui.frombeforetoday = आजच्या आधीचे

windows.ui.gettingready = तयार होत आहे…

windows.ui.gettingreadyconnectingtoyourjournal = तयार होत आहे. तुमच्या जर्नलशी कनेक्ट होत आहे.

windows.ui.gettingthisdeviceready = हा PC तयार होत आहे

windows.ui.globalshortcut = ग्लोबल शॉर्टकट

windows.ui.goesalongwithit = यासोबतच येते

windows.ui.goodafternoon = नमस्कार

windows.ui.goodevening = शुभ संध्याकाळ

windows.ui.goodlateafternoon = नमस्कार

windows.ui.goodmorning = सुप्रभात

windows.ui.holdoneormoreofctrlalt = Ctrl, Alt, Shift किंवा Win पैकी एक किंवा अधिक दाबून ठेवा आणि एक की दाबा.

windows.ui.home = होम

windows.ui.homex4e7a5cec = ‹ होम

windows.ui.hourago = { $count ->
    [one] { $count } तासापूर्वी
   *[other] { $count } तासांपूर्वी
}

windows.ui.hourscount = { $count ->
    [one] { $count } ता
   *[other] { $count } ता
}

windows.ui.howoftentocheckforupdates = अपडेट किती वेळा तपासायचे

windows.ui.idle = वापरात नाही

windows.ui.ifyouhaventyetaddthe = तुम्ही अजून जोडले नसेल, तर या PC वरील ब्राउझरमध्ये solstone एक्सटेंशन जोडा. तुम्ही जे शेअर करता ते तुमच्या जर्नलमध्ये जाते.

windows.ui.import = इंपोर्ट

windows.ui.importswaitonthisdeviceuntilyouconnectajournal = तुम्ही जर्नल कनेक्ट करेपर्यंत इंपोर्ट या डिव्हाइसवर प्रतीक्षेत राहतात.

windows.ui.importswaituntilyouconfirmyourjournalsmark = तुम्ही तुमच्या जर्नलच्या खुणेची पुष्टी करेपर्यंत इंपोर्ट प्रतीक्षेत राहतात.

windows.ui.importswaituntilyourjournalisupdated = तुमचे जर्नल अपडेट होईपर्यंत इंपोर्ट प्रतीक्षेत राहतात.

windows.ui.inputgain = इनपुट गेन

windows.ui.installing = इंस्टॉल होत आहे…

windows.ui.installingsolstone = solstone { $v } इंस्टॉल होत आहे…

windows.ui.inyourjournal = तुमच्या जर्नलमध्ये पोहोचले.

windows.ui.inyourjournalchoosepairadeviceandpastethelinkher = तुमच्या जर्नलमध्ये "डिव्हाइस पेअर करा" निवडा आणि लिंक येथे पेस्ट करा.

windows.ui.itinstallsthenexttimethesolstoneappstartsincludi = पुढच्या वेळी solstone ॲप सुरू झाल्यावर ते इंस्टॉल होते, windows मध्ये साइन इन करताना ॲप सुरू झाले तरीही

windows.ui.itslargerthanyourjournaltakes = ही तुमच्या जर्नलच्या मर्यादेपेक्षा मोठी आहे

windows.ui.january = जानेवारी

windows.ui.journaldetails = जर्नलचा तपशील

windows.ui.journallastreached = जर्नलशी शेवटचा संपर्क

windows.ui.journalneedsupdatebeforecantake = या नोट्स घेण्यासाठी तुमच्या जर्नलला अपडेट आवश्यक आहे. त्या या कॉम्प्युटरवर प्रतीक्षेत आहेत.

windows.ui.journalsync = जर्नल सिंक

windows.ui.journalupdateneeded = जर्नल अपडेट आवश्यक आहे

windows.ui.journalversion = जर्नलची आवृत्ती

windows.ui.july = जुलै

windows.ui.june = जून

windows.ui.keeponwhilepausedorscreenis = पॉज केलेले असताना किंवा स्क्रीन बंद असताना चालू ठेवा

windows.ui.keepprivatewindowsoutofyourjournal = खाजगी विंडो तुमच्या जर्नलमधून वगळा: Edge आणि Firefox इंग्रजीवर सेट

windows.ui.keptonthispc = या PC वर ठेवले

windows.ui.keptonthispcnotreachingyour = या PC वर ठेवले, आत्ता तुमच्या जर्नलपर्यंत पोहोचत नाही

windows.ui.key.alt = Alt

windows.ui.key.ctrl = Ctrl

windows.ui.key.shift = Shift

windows.ui.key.space = Space

windows.ui.key.win = Win

windows.ui.label = पेअर केलेले नाही. तुमचे जर्नल सिंक करण्यासाठी पेअर करा

windows.ui.lastchecked = शेवटचे तपासले

windows.ui.lastreached = शेवटचा संपर्क

windows.ui.lasttakenin = शेवटचे घेतले

windows.ui.leftout = वगळले

windows.ui.madebysolpbc = sol pbc ने बनवले.

windows.ui.march = मार्च

windows.ui.mark = खूण

windows.ui.markunavailable = खूण·उपलब्ध नाही

windows.ui.markunavailablex5acbd11e = खूण · उपलब्ध नाही

windows.ui.may = मे

windows.ui.microphone = मायक्रोफोन

windows.ui.microphonelevel = मायक्रोफोनची पातळी

windows.ui.microphones = मायक्रोफोन

windows.ui.minuteago = { $count ->
    [one] { $count } मिनिटापूर्वी
   *[other] { $count } मिनिटांपूर्वी
}

windows.ui.minutescount = { $count ->
    [one] { $count } मि
   *[other] { $count } मि
}

windows.ui.moreaboutthis = याविषयी अधिक माहिती

windows.ui.moreimports = आणखी इंपोर्ट

windows.ui.movedown = { $name } खालच्या बाजूला हलवा

windows.ui.moveup = { $name } वरच्या बाजूला हलवा

windows.ui.n1passwordbitwardenandtheotherpasswordmanager = 1Password, Bitwarden आणि सेटिंग्जमध्ये सूचीत असलेली इतर पासवर्ड मॅनेजर ॲप्स वगळली जातात, पण तुमच्या ब्राउझरमधील पासवर्ड मॅनेजर वगळला जात नाही. तुम्ही कधीही पॉज करू शकता.

windows.ui.needsattentionword = लक्ष देण्याची गरज आहे

windows.ui.needspermission = परवानगी आवश्यक आहे

windows.ui.next = पुढे

windows.ui.nextsave = पुढचे सेव्ह

windows.ui.nobrowserconnectednow = आत्ता कोणताही ब्राउझर कनेक्ट नाही

windows.ui.nocredentialaccess = या PC ला त्याचे सेव्ह केलेले कनेक्शन वाचता आले नाही. solstone ॲप रीस्टार्ट करा आणि पुन्हा प्रयत्न करा.

windows.ui.noexclusionsactive = कोणतीही वगळणी चालू नाही

windows.ui.noidentitypresented = ओळख दाखवली नाही

windows.ui.noinputdevice = कोणतेही इनपुट डिव्हाइस नाही

windows.ui.nokeywordsyet = अजून कोणतेही कीवर्ड नाहीत

windows.ui.nolocaljournaltoconnectto = या PC वर जर्नल आढळले नाही. तुमचे जर्नल उघडा किंवा पेअरिंग लिंक पेस्ट करा.

windows.ui.nomicrophonefound = कोणताही मायक्रोफोन आढळला नाही.

windows.ui.nomicrophoneinputdevices = कोणतीही मायक्रोफोन इनपुट डिव्हाइस नाहीत

windows.ui.nomicrophoneisavailableconnectorenableoneinwindo = कोणताही मायक्रोफोन उपलब्ध नाही. windows साउंड सेटिंग्जमध्ये एखादा कनेक्ट करा किंवा चालू करा. solstone ॲप तो आपोआप वापरायला सुरुवात करते.

windows.ui.nonedisplay = काहीही नाही

windows.ui.nootherappsrunning = इतर कोणतीही ॲप्स सुरू नाहीत

windows.ui.noroommorerightnownew = आत्ता आणखी जागा नाही. जागा झाल्यावर नवीन पेज पुन्हा घेतली जातील.

windows.ui.noshortcutset = शॉर्टकट सेट नाही

windows.ui.nosoundoutputfound = कोणतेही साउंड आउटपुट आढळले नाही.

windows.ui.nosoundoutputisavailableconnectorenableoneinwind = कोणतेही साउंड आउटपुट उपलब्ध नाही. windows साउंड सेटिंग्जमध्ये एखादे कनेक्ट करा किंवा चालू करा. solstone ॲप ते आपोआप वापरायला सुरुवात करते.

windows.ui.notpresented = न · दाखवलेली

windows.ui.notanswered = उत्तर दिलेले नाही

windows.ui.notavailable = उपलब्ध नाही

windows.ui.notavailablerightnow = आत्ता उपलब्ध नाही.

windows.ui.notcheckedforupdatesyet = अपडेट अजून तपासली नाहीत

windows.ui.notesinjournal = { $count ->
    [one] { $found } पैकी { $sent } नोट तुमच्या जर्नलमध्ये
   *[other] { $found } पैकी { $sent } नोट्स तुमच्या जर्नलमध्ये
}

windows.ui.notgoingtoyourjournalrightnoweachonesayswhy = आत्ता तुमच्या जर्नलमध्ये जात नाहीत. प्रत्येक ओळीवर कारण दिले आहे.

windows.ui.nothingexcludedyet = अजून काहीही वगळलेले नाही

windows.ui.nothingfrombeforetoday = आजच्या आधीचे काहीही नाही

windows.ui.nothingwassavedonthisdevice = या डिव्हाइसवर काहीही सेव्ह केले नाही.

windows.ui.nothingyet = अजून काही नाही

windows.ui.nothingyetxec5a8da6 = अजून काही नाही.

windows.ui.notonthiscomputer = या कॉम्प्युटरवर नाही

windows.ui.notreachingyourjournalrightnow = आत्ता तुमच्या जर्नलशी संपर्क होत नाही

windows.ui.notreported = कळवलेले नाही

windows.ui.notyet = अजून नाही

windows.ui.nousagedataiseversentupdate = अपडेट तपासणी updates.solstone.app वरून स्वाक्षरी केलेल्या अपडेट फाइल आणते आणि कोणत्याही वेबसाइटला भेट दिल्यासारखेच सामान्य सर्व्हर लॉग तयार करते. कोणताही वापर डेटा पाठवला जात नाही.

windows.ui.november = नोव्हेंबर

windows.ui.october = ऑक्टोबर

windows.ui.offline = ऑफलाइन

windows.ui.onlywhatthesolstoneappcantellisascreenshotcomesi = solstone ॲप जे स्क्रीनशॉट म्हणून ओळखू शकते फक्त तेच जर्नलमध्ये येते.

windows.ui.onthesitesyouallowthesolstoneextensiontakesinthe = तुम्ही अनुमती दिलेल्या साइटवर solstone एक्सटेंशन पेजचा मजकूर आणि त्याची ढोबळ मांडणी घेते आणि ते सर्व तुमच्या जर्नलमध्ये जाते.

windows.ui.onthisdevice = या डिव्हाइसवर

windows.ui.openfolder = फोल्डर उघडा

windows.ui.opennavigation = नेव्हिगेशन उघडा

windows.ui.opensettings = सेटिंग्ज उघडा

windows.ui.opensoundsettings = साउंड सेटिंग्ज उघडा

windows.ui.openwindowssettings = windows सेटिंग्ज उघडा

windows.ui.otherfilesinarg0staywheretheyare = { $arg0 } मधील इतर फाइल आहेत तिथेच राहतात.

windows.ui.pageaddresses = पेजचे पत्ते

windows.ui.pageaddressesedgeandchrome = पेजचे पत्ते (Edge आणि Chrome)

windows.ui.pairagain = पुन्हा पेअर करा

windows.ui.pairedwith = पेअर केले: { $value }

windows.ui.pairing = पेअरिंग

windows.ui.pairingcancellednothingthispchaskept = पेअरिंग रद्द केले. तयार झाल्यावर तुमच्या जर्नलमधून नवीन लिंक पेस्ट करा.

windows.ui.pairingdidntgothroughgeta = पेअरिंग पूर्ण झाले नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि पुन्हा प्रयत्न करा.

windows.ui.pairinglinkfromyourjournal = तुमच्या जर्नलमधील पेअरिंग लिंक

windows.ui.pairthispctoyourjournalto = हे उघडण्यासाठी हा PC तुमच्या जर्नलशी पेअर करा

windows.ui.pairtodelivertoyourjournal = तुमच्या जर्नलमध्ये पोहोचवण्यासाठी पेअर करा

windows.ui.pairwithyourjournalfirst = आधी तुमच्या जर्नलशी पेअर करा

windows.ui.partvaultcantberead = या vault चा काही भाग वाचता येत नाही. त्यातील फोल्डरच्या परवानग्या तपासा. उर्वरित vault तुमच्या जर्नलमध्ये जात राहतो.

windows.ui.pausedhoursleft = { $count ->
    [one] पॉज केले, { $count } ता बाकी
   *[other] पॉज केले, { $count } ता बाकी
}

windows.ui.pausedhoursminutesleft = पॉज केले, { $hours } { $minutes } बाकी

windows.ui.pausedlessthanaminuteleft = पॉज केले, एका मिनिटापेक्षा कमी वेळ बाकी

windows.ui.pausedminutesleft = { $count ->
    [one] पॉज केले, { $count } मि बाकी
   *[other] पॉज केले, { $count } मि बाकी
}

windows.ui.pauseduntilyouresume = तुम्ही पुन्हा सुरू करेपर्यंत पॉज केले

windows.ui.pausedwiththerestofthesolstone = उर्वरित solstone ॲपसोबत पॉज केले आहे. पॉज केल्याने आधीच घेतलेले काहीही रोखले जात नाही.

windows.ui.pausedword = पॉज केले

windows.ui.pausedxa7a9dc5b = पॉज केले

windows.ui.pauseresume = पॉज / पुन्हा सुरू करा

windows.ui.pausesallsources = सर्व स्रोत पॉज करते.

windows.ui.pendingcount = { $count ->
    [one] { $count } बाकी
   *[other] { $count } बाकी
}

windows.ui.placeholder = तुमच्या जर्नलमधील पेअरिंग लिंक पेस्ट करा

windows.ui.placeholder2 = कीवर्ड, उदा. banking

windows.ui.pressyourshortcut = तुमचा शॉर्टकट दाबा…

windows.ui.previewpaused = प्रीव्ह्यू पॉज केला

windows.ui.privacy = गोपनीयता

windows.ui.privatewindows = खाजगी विंडो

windows.ui.progresstext = पायरी { $stepnum } / { $totalsteps }

windows.ui.quitsolstone = solstone बंद करा

windows.ui.readytosetupword = सेट अप करण्यासाठी तयार

windows.ui.recent = अलीकडचे

windows.ui.relaunchtoinstall = इंस्टॉल करण्यासाठी पुन्हा उघडा

windows.ui.remove = { $value } काढून टाका

windows.ui.removearg0 = { $arg0 } काढून टाकायचे का?

windows.ui.removex7e5608ab = काढून टाका

windows.ui.restartintake = डेटा घेणे रीस्टार्ट करा

windows.ui.retrying = { $value } पुन्हा प्रयत्न करत आहे

windows.ui.saveacopyofrecentlogs = अलीकडच्या लॉगची कॉपी सेव्ह करा

windows.ui.savedonthisdevicearg0 = या डिव्हाइसवर सेव्ह केले: { $arg0 }

windows.ui.savingonthisdevicearg0ofarg1 = या डिव्हाइसवर सेव्ह करत आहे: { $arg1 } पैकी { $arg0 }

windows.ui.screen = स्क्रीन

windows.ui.screenalsoaddstheappsyouuse = स्क्रीन तुमच्या जर्नलमध्ये तुम्ही वापरत असलेली ॲप्स, विंडोची शीर्षके आणि पेजचे पत्तेही जोडते. तुम्ही हे सेटिंग्जमध्ये बंद करू शकता.

windows.ui.screenarg0computersoundarg1micarg2desktopactivit = स्क्रीन: { $arg0 } · कॉम्प्युटरचा आवाज: { $arg1 } · माइक: { $arg2 } · डेस्कटॉपवरील ॲक्टिव्हिटी: { $arg3 }

windows.ui.screenpreview = स्क्रीन प्रीव्ह्यू

windows.ui.screenshots = स्क्रीनशॉट

windows.ui.screenshotsalreadyinyourjournalarentbroughtinaga = तुमच्या जर्नलमध्ये आधीच असलेले स्क्रीनशॉट पुन्हा आणले जात नाहीत.

windows.ui.screenshotsinjournal = { $count ->
    [one] { $total } पैकी { $done } स्क्रीनशॉट तुमच्या जर्नलमध्ये
   *[other] { $total } पैकी { $done } स्क्रीनशॉट तुमच्या जर्नलमध्ये
}

windows.ui.screenshotsyoutakewhileitspauseddontcomein = पॉज केले असताना तुम्ही घेतलेले स्क्रीनशॉट जर्नलमध्ये येत नाहीत.

windows.ui.segmentsthathavenotreachedyourjournal = तुमच्या जर्नलपर्यंत न पोहोचलेले भाग या PC वर राहतात, जोपर्यंत तुमचे जर्नल ते मिळाल्याची पुष्टी करत नाही किंवा तुम्ही तांत्रिक तपशिलात जाऊन बाजूला ठेवलेला आयटम हटवायचे ठरवत नाही.

windows.ui.selecteddevice = निवडलेले डिव्हाइस

windows.ui.sendingtoyourjournal = तुमच्या जर्नलमध्ये पाठवत आहे.

windows.ui.sendingword = पाठवत आहे

windows.ui.september = सप्टेंबर

windows.ui.set = सेट

windows.ui.settingupword = सेट अप होत आहे

windows.ui.setupconnectionchanged = सेट अप सुरू असताना कनेक्शन बदलले. तुमच्या जर्नलमधून पुन्हा सुरुवात करा.

windows.ui.setupisbusytryagainina = सेटअप व्यस्त आहे. थोड्या वेळाने पुन्हा प्रयत्न करा.

windows.ui.setupprogresscouldnotbesaved = या PC वर सेटअप प्रगती सेव्ह करता आली नाही. मोकळी जागा तपासा आणि पुन्हा प्रयत्न करा.

windows.ui.setupsequenceisunavailableinthisbuild = solstone ॲपच्या या आवृत्तीत मार्गदर्शित सेटअप उपलब्ध नाही. त्याऐवजी तुमच्या जर्नलमधून कनेक्ट करा.

windows.ui.setupunavailable = सेटअप आत्ता उपलब्ध नाही. solstone ॲप रीस्टार्ट करा आणि पुन्हा प्रयत्न करा.

windows.ui.sharesoundfromthiscomputer = या PC चा आवाज शेअर करा

windows.ui.shareyourscreen = तुमची स्क्रीन शेअर करा

windows.ui.shortcut = शॉर्टकट

windows.ui.shortcutsetbutturnedoff = शॉर्टकट सेट आहे पण बंद आहे

windows.ui.skip = वगळा

windows.ui.sofar = आत्तापर्यंत

windows.ui.solstoneappcantreadvault = solstone ॲप हा vault वाचू शकत नाही. त्याचे फोल्डर आहे आणि ते ज्या ड्राइव्हवर आहे तो कनेक्ट केलेला आहे याची खात्री करा. तो संपर्काबाहेर असेपर्यंत तुमच्या जर्नलमध्ये काहीही बदलत नाही.

windows.ui.solstoneappcouldntsaveits = solstone ॲपला या vault मध्ये ते कुठपर्यंत आले आहे हे सेव्ह करता आले नाही. या कॉम्प्युटरवर मोकळी जागा आहे का ते तपासा.

windows.ui.solstoneappdidntfindvault = solstone ॲपला या कॉम्प्युटरवर कोणताही vault आढळला नाही. त्याऐवजी त्याचे फोल्डर निवडा.

windows.ui.solstoneapptakesnotesonevault = solstone ॲप या कॉम्प्युटरवरील एका vault मधील नोट्स घेते. त्या सर्व तुमच्या जर्नलमध्ये जातात आणि त्यानंतर प्रत्येक नोट बदलताच जाते. तुमचा vault जसा आहे तसाच राहतो.

windows.ui.solstonearg0installsthenexttimethesolstoneappsta = पुढच्या वेळी solstone ॲप सुरू झाल्यावर solstone { $arg0 } इंस्टॉल होते, windows मध्ये साइन इन करताना ॲप सुरू झाले तरीही

windows.ui.solstoneisavailable = solstone { $v } उपलब्ध आहे

windows.ui.solstoneisreadytoinstall = solstone { $v } इंस्टॉल करण्यासाठी तयार आहे

windows.ui.solstonereadyinstall = solstone इंस्टॉल करण्यासाठी तयार आहे

windows.ui.somenotescouldntgointo = काही नोट्स तुमच्या जर्नलमध्ये जाऊ शकल्या नाहीत. solstone ॲप पुढच्या वेळी सुरू झाल्यावर त्या पुन्हा पाठवण्याचा प्रयत्न करते.

windows.ui.somethingansweredpcatisnt = { $value } येथे या PC ला कशानेतरी उत्तर दिले आणि ते या PC शी पेअर केलेले जर्नल नाही. तो पत्ता आता वापरणारे हे दुसरे डिव्हाइस असू शकते, किंवा ओळख रीसेट झाली असल्यास तुमचेच जर्नल असू शकते. "ज्याने उत्तर दिले" खालील खूण तुमचे जर्नल आता दाखवत असलेल्या खुणेशी जुळत असल्यास, हा PC पुन्हा पेअर करा.

windows.ui.somethingansweredpcthroughrelayisn = रिलेमार्फत या PC ला कशानेतरी उत्तर दिले आणि ते या PC शी पेअर केलेले जर्नल नाही. हे थेट कनेक्शनपेक्षा कमी खात्रीशीर आहे. "ज्याने उत्तर दिले" खालील खूण तुमचे जर्नल आता दाखवत असलेल्या खुणेशी जुळत असल्यास, हा PC पुन्हा पेअर करा; नाहीतर पेअर करू नका.

windows.ui.somethingotherthanyourjournalansweredcompare = तुमच्या जर्नलऐवजी दुसऱ्या कशानेतरी उत्तर दिले

windows.ui.somethingyouwereaddingdidntfinishsavingadditagai = तुम्ही जोडत असलेली कोणतीतरी गोष्ट पूर्णपणे सेव्ह झाली नाही. ती पुन्हा जोडा.

windows.ui.sourcesetupisunfinished = तुमच्या स्रोतांचा सेटअप पूर्ण करा, मग पुन्हा प्रयत्न करा.

windows.ui.startfromtoday = आजपासून सुरू करा

windows.ui.state = स्थिती

windows.ui.status = स्थिती

windows.ui.storage = स्टोरेज

windows.ui.storagelocation = स्टोरेजचे ठिकाण

windows.ui.storeappsallappsfromthemicrosoft = स्टोअर ॲप्स (सर्व). Microsoft Store मधील ॲप्सची एकच नोंद असते, त्यामुळे ती नोंद वगळल्याने ती सर्व ॲप्स वगळली जातात

windows.ui.storedlocally = { $value } लोकल सेव्ह केले

windows.ui.storedonthispc = या PC वर साठवलेले

windows.ui.sync = सिंक

windows.ui.syncingtoyourjournal = तुमच्या जर्नलमध्ये सिंक होत आहे…

windows.ui.takeoutphotos.action.addmissingparts = राहिलेले भाग जोडा…

windows.ui.takeoutphotos.action.addmoreparts = आणखी भाग जोडा…

windows.ui.takeoutphotos.action.cancel = रद्द करा

windows.ui.takeoutphotos.action.cancelimport = इंपोर्ट रद्द करा

windows.ui.takeoutphotos.action.cancelscan = स्कॅन रद्द करा

windows.ui.takeoutphotos.action.chooseanotherfolder = दुसरे फोल्डर निवडा…

windows.ui.takeoutphotos.action.choosearchives = आर्काइव्हचे भाग निवडा…

windows.ui.takeoutphotos.action.chooseexporttoresume = पुन्हा सुरू करण्यासाठी एक्सपोर्ट निवडा…

windows.ui.takeoutphotos.action.choosefolder = अनपॅक केलेले फोल्डर निवडा…

windows.ui.takeoutphotos.action.close = बंद करा

windows.ui.takeoutphotos.action.dismiss = डिसमिस करा

windows.ui.takeoutphotos.action.done = पूर्ण झाले

windows.ui.takeoutphotos.action.locateexport = एक्सपोर्ट शोधा…

windows.ui.takeoutphotos.action.openreview = तुमच्या जर्नलमध्ये तपासा

windows.ui.takeoutphotos.action.remove = काढून टाका

windows.ui.takeoutphotos.action.removea11y = निवडीमधून { $name } काढून टाका

windows.ui.takeoutphotos.action.rescantoresume = पुन्हा सुरू करण्यासाठी पुन्हा स्कॅन करा

windows.ui.takeoutphotos.action.scanagain = पुन्हा स्कॅन करा

windows.ui.takeoutphotos.action.scanexport = एक्सपोर्ट स्कॅन करा

windows.ui.takeoutphotos.action.startfreshscan = नवीन स्कॅन सुरू करा

windows.ui.takeoutphotos.action.stophere = येथेच थांबवा

windows.ui.takeoutphotos.action.tryagain = पुन्हा प्रयत्न करा

windows.ui.takeoutphotos.action.viewinjournal = तुमच्या जर्नलमध्ये पहा

windows.ui.takeoutphotos.availability.featuredisabled = Google Takeout फोटो स्कॅनिंग या बिल्डमध्ये अजून तयार नाही. तुमचा एक्सपोर्ट आहे तिथेच राहतो आणि कॉपी केला जात नाही.

windows.ui.takeoutphotos.availability.markunconfirmed = Google Takeout एक्सपोर्ट स्कॅन करण्याआधी तुमच्या जर्नलच्या खुणेची पुष्टी करा. तुम्ही पुष्टी करेपर्यंत काहीही तुमच्या जर्नलमध्ये जात नाही.

windows.ui.takeoutphotos.availability.offline = आत्ता तुमच्या जर्नलशी संपर्क होत नाही. कोणते संस्मरणीय फोटो जर्नलमध्ये आणायचे हे निवडण्यासाठी solstone ॲपला तुमच्या जर्नलची गरज आहे. कनेक्ट झाल्यावर पुन्हा प्रयत्न करा.

windows.ui.takeoutphotos.availability.serviceunavailable = Google Takeout फोटो स्कॅनिंग आत्ता उपलब्ध नाही. तुमचा एक्सपोर्ट आहे तिथेच राहतो आणि कॉपी केला जात नाही.

windows.ui.takeoutphotos.availability.unpaired = Google Takeout मधील फोटो इंपोर्ट करण्यासाठी जर्नल कनेक्ट करा. कोणते संस्मरणीय फोटो जर्नलमध्ये आणायचे हे तुमचे जर्नल निवडते.

windows.ui.takeoutphotos.cancelconfirm.heading = फोटो आणणे थांबवायचे का?

windows.ui.takeoutphotos.cancelconfirm.keepgoing = पुढे सुरू ठेवा

windows.ui.takeoutphotos.cancelconfirm.matched = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमधील फोटोशी आधीच जुळला आहे आणि लिंक केलेला राहतो.
   *[other] { $display } फोटो तुमच्या जर्नलमधील फोटोंशी आधीच जुळले आहेत आणि लिंक केलेले राहतात.
}

windows.ui.takeoutphotos.cancelconfirm.received = { $count ->
    [one] 1 फोटो आधीच तुमच्या जर्नलमध्ये आला आहे आणि तिथेच राहतो; तुम्ही तुमच्या जर्नलमध्ये हा इंपोर्ट तपासू शकता किंवा एकेक फोटो हटवू शकता.
   *[other] { $display } फोटो आधीच तुमच्या जर्नलमध्ये आले आहेत आणि तिथेच राहतात; तुम्ही तुमच्या जर्नलमध्ये हा इंपोर्ट तपासू शकता किंवा एकेक फोटो हटवू शकता.
}

windows.ui.takeoutphotos.cancelconfirm.remaining = { $count ->
    [one] उरलेला 1 फोटो आणला जाणार नाही.
   *[other] उरलेले { $display } फोटो आणले जाणार नाहीत.
}

windows.ui.takeoutphotos.cancelconfirm.stop = फोटो आणणे थांबवा

windows.ui.takeoutphotos.cancelconfirm.untouched = तुमचा एक्सपोर्ट जसा आहे तसाच राहतो.

windows.ui.takeoutphotos.cancelled.bodynone = तुमच्या जर्नलमध्ये काहीही जोडले गेले नाही. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.cancelled.heading = इंपोर्ट रद्द झाला

windows.ui.takeoutphotos.cancelled.nomore = आणखी फोटो येणार नाहीत. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.cancelled.received = { $count ->
    [one] आधीच आलेला 1 फोटो तुमच्या जर्नलमध्ये राहतो.
   *[other] आधीच आलेले { $display } फोटो तुमच्या जर्नलमध्ये राहतात.
}

windows.ui.takeoutphotos.cancelled.stoppedheading = इंपोर्ट थांबला

windows.ui.takeoutphotos.completed.availability = { $count ->
    [one] तुमच्या जर्नलने तो फोटो ठेवल्यास, जर्नलने त्याचे वर्णन केल्यावर तो त्याच्या दिवशी दिसेल.
   *[other] तुमचे जर्नल जे फोटो ठेवते ते, जर्नलने त्यांचे वर्णन केल्यावर त्यांच्या दिवशी दिसतील.
}

windows.ui.takeoutphotos.completed.localdups = { $count ->
    [one] या एक्सपोर्टमधील 1 डुप्लिकेट कॉपी या कॉम्प्युटरवरच एकत्र केली.
   *[other] या एक्सपोर्टमधील { $display } डुप्लिकेट कॉपी या कॉम्प्युटरवरच एकत्र केल्या.
}

windows.ui.takeoutphotos.completed.maincopyplain = तुमचा एक्सपोर्ट तुमची मुख्य कॉपी म्हणून आहे तिथेच राहतो.

windows.ui.takeoutphotos.completed.maincopyreceived = तुमचा एक्सपोर्ट तुमची मुख्य कॉपी म्हणून आहे तिथेच राहतो. तुम्ही तुमच्या जर्नलमध्ये हा इंपोर्ट तपासू शकता किंवा एकेक फोटो हटवू शकता.

windows.ui.takeoutphotos.completed.matched.allbody = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोशी जुळला आणि दुसरी कॉपी न जोडता लिंक केला गेला.
   *[other] निवडलेले सर्व { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोंशी जुळले आणि दुसरी कॉपी न जोडता लिंक केले गेले.
}

windows.ui.takeoutphotos.completed.matched.heading = Google Takeout मधील फोटो जुळले

windows.ui.takeoutphotos.completed.matched.partialbody = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोशी जुळला आणि दुसरी कॉपी न जोडता लिंक केला गेला.
   *[other] निवडलेले { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोंशी जुळले आणि दुसरी कॉपी न जोडता लिंक केले गेले.
}

windows.ui.takeoutphotos.completed.otherleftout = { $count ->
    [one] निवडलेला इतर 1 फोटो तुमच्या जर्नलमध्ये आधी वगळला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले इतर { $display } फोटो तुमच्या जर्नलमध्ये आधी वगळले होते आणि ते बाहेरच राहिले.
}

windows.ui.takeoutphotos.completed.othermatched = { $count ->
    [one] निवडलेला इतर 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोशी जुळला आणि दुसरी कॉपी न जोडता लिंक केला गेला.
   *[other] निवडलेले इतर { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोंशी जुळले आणि दुसरी कॉपी न जोडता लिंक केले गेले.
}

windows.ui.takeoutphotos.completed.othersuppressed = { $count ->
    [one] निवडलेला इतर 1 फोटो तुमच्या जर्नलमधून आधी काढून टाकला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले इतर { $display } फोटो तुमच्या जर्नलमधून आधी काढून टाकले होते आणि ते बाहेरच राहिले.
}

windows.ui.takeoutphotos.completed.received.heading = Google Takeout मधील फोटो मिळाले

windows.ui.takeoutphotos.completed.received.plain = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये आला.
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये आले.
}

windows.ui.takeoutphotos.completed.received.single = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये आला ({ $date }).
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये आले ({ $date }).
}

windows.ui.takeoutphotos.completed.received.span = { $display } फोटो तुमच्या जर्नलमध्ये आले ({ $earliest } ते { $latest }).

windows.ui.takeoutphotos.completed.stayedout.allleftout = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमध्ये आधी वगळला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले सर्व { $display } फोटो तुमच्या जर्नलमध्ये आधी वगळले होते आणि ते बाहेरच राहिले.
}

windows.ui.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमधून आधी काढून टाकला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले सर्व { $display } फोटो तुमच्या जर्नलमधून आधी काढून टाकले होते आणि ते बाहेरच राहिले.
}

windows.ui.takeoutphotos.completed.stayedout.heading = कोणतेही नवीन फोटो जोडले नाहीत

windows.ui.takeoutphotos.destination = ठिकाण

windows.ui.takeoutphotos.details.leftoutreceipt = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये आधी वगळला होता (बाहेरच राहिला)
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये आधी वगळले होते (बाहेरच राहिले)
}

windows.ui.takeoutphotos.details.linked = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्याशी जुळला (लिंक केला)
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्यांशी जुळले (लिंक केले)
}

windows.ui.takeoutphotos.details.localdups = { $count ->
    [one] एक्सपोर्टमध्ये 1 डुप्लिकेट कॉपी एकत्र केली
   *[other] एक्सपोर्टमध्ये { $display } डुप्लिकेट कॉपी एकत्र केल्या
}

windows.ui.takeoutphotos.details.otherleftout = { $count ->
    [one] इतर 1 आयटम वगळला
   *[other] इतर { $display } आयटम वगळले
}

windows.ui.takeoutphotos.details.summary = इंपोर्ट तपशील

windows.ui.takeoutphotos.details.suppressed = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमधून आधी काढून टाकला होता (बाहेरच राहिला)
   *[other] { $display } फोटो तुमच्या जर्नलमधून आधी काढून टाकले होते (बाहेरच राहिले)
}

windows.ui.takeoutphotos.details.unreadable = { $count ->
    [one] न वाचता येणारा 1 आयटम वगळला
   *[other] न वाचता येणारे { $display } आयटम वगळले
}

windows.ui.takeoutphotos.details.unsupported = { $count ->
    [one] सपोर्ट नसलेल्या फॉरमॅटमधील 1 फोटो वगळला
   *[other] सपोर्ट नसलेल्या फॉरमॅटमधील { $display } फोटो वगळले
}

windows.ui.takeoutphotos.discovery.a11y.scanphotos = { $name } मधील फोटो तपासा आणि स्कॅन करा

windows.ui.takeoutphotos.discovery.action.scanphotos = फोटो स्कॅन करा…

windows.ui.takeoutphotos.discovery.guarantee = आहे तिथेच स्कॅन करते. संपूर्ण आर्काइव्ह कॉपी होत नाही, फक्त संस्मरणीय फोटो जर्नलमध्ये येतात आणि तुमचा एक्सपोर्ट मुख्य कॉपी म्हणून राहतो.

windows.ui.takeoutphotos.discovery.kindphotos = संभाव्य Google Photos एक्सपोर्ट

windows.ui.takeoutphotos.discovery.kindphotosmixedexport = संभाव्य Google Photos एक्सपोर्ट · मिश्र एक्सपोर्ट

windows.ui.takeoutphotos.discovery.kindphotosmixedzip = संभाव्य Google Photos एक्सपोर्ट · मिश्र ZIP

windows.ui.takeoutphotos.discovery.mixedcaveat = या एक्सपोर्टमधील इतर Google Takeout उत्पादने येथे इंपोर्ट होत नाहीत. दुसरे सपोर्ट असलेले Google Takeout उत्पादन आणण्यासाठी Google Photos शिवाय वेगळा एक्सपोर्ट मागवा.

windows.ui.takeoutphotos.discovery.reasonphotos = ZIP सूची Google Photos शी जुळते.

windows.ui.takeoutphotos.discovery.reasonphotosgroup = { $count ->
    [one] 1 भागातील ZIP सूची Google Photos शी जुळते.
   *[other] { $display } भागांमधील ZIP सूची Google Photos शी जुळतात.
}

windows.ui.takeoutphotos.empty.noeligible.body = solstone ॲपला या एक्सपोर्टमध्ये तपासण्यायोग्य कोणतेही JPEG किंवा PNG फोटो आढळले नाहीत. तुमचा एक्सपोर्ट जसा आहे तसाच राहतो.

windows.ui.takeoutphotos.empty.noeligible.heading = तपासण्यासाठी योग्य फोटो नाहीत

windows.ui.takeoutphotos.empty.nomemorable.body = { $count ->
    [one] तपासलेल्या 1 फोटोमधून कोणताही संस्मरणीय फोटो मिळाला नाही. तुमचा एक्सपोर्ट जसा आहे तसाच राहतो.
   *[other] तपासलेल्या { $display } फोटोंमधून कोणताही संस्मरणीय फोटो मिळाला नाही. तुमचा एक्सपोर्ट जसा आहे तसाच राहतो.
}

windows.ui.takeoutphotos.empty.nomemorable.heading = आणण्यासाठी कोणतेही संस्मरणीय फोटो नाहीत

windows.ui.takeoutphotos.empty.nophotos.body = solstone ॲपला या एक्सपोर्टमध्ये तपासण्यासाठी कोणत्याही फोटो फाइल आढळल्या नाहीत. तुमचा एक्सपोर्ट जसा आहे तसाच राहतो.

windows.ui.takeoutphotos.empty.nophotos.heading = तपासण्यासाठी कोणतेही फोटो आढळले नाहीत

windows.ui.takeoutphotos.failed.archive.body = आर्काइव्हचे एक किंवा अधिक भाग खराब किंवा अपूर्ण दिसतात. संबंधित भाग पुन्हा डाउनलोड करा किंवा Google Takeout कडून नवीन एक्सपोर्ट मागवा, मग पुन्हा प्रयत्न करा. काहीही कॉपी केलेले नाही.

windows.ui.takeoutphotos.failed.archive.bodypartial = आर्काइव्हचे एक किंवा अधिक भाग खराब किंवा अपूर्ण दिसतात. संबंधित भाग पुन्हा डाउनलोड करा किंवा Google Takeout कडून नवीन एक्सपोर्ट मागवा, मग उरलेले फोटो आणण्यासाठी पुन्हा स्कॅन करा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.failed.archive.heading = हा आर्काइव्ह वाचता आला नाही

windows.ui.takeoutphotos.failed.encrypted.body = solstone ॲप पासवर्डने संरक्षित केलेला आर्काइव्ह स्कॅन करू शकत नाही. आधी तो अनपॅक करा आणि त्याऐवजी फोल्डर निवडा. काहीही कॉपी केलेले नाही.

windows.ui.takeoutphotos.failed.encrypted.heading = एन्क्रिप्टेड आर्काइव्ह वाचता आला नाही

windows.ui.takeoutphotos.failed.folder.body = solstone ॲपला हे फोल्डर वाचणे पूर्ण करता आले नाही. त्यात वाचता येणाऱ्या लोकल फाइल आहेत आणि शॉर्टकट, alias किंवा फक्त क्लाउडवर असलेल्या फाइल नाहीत याची खात्री करा, मग पुन्हा प्रयत्न करा. काहीही कॉपी केलेले नाही.

windows.ui.takeoutphotos.failed.folder.bodypartial = solstone ॲपला हे फोल्डर वाचणे पूर्ण करता आले नाही. त्यात वाचता येणाऱ्या लोकल फाइल आहेत आणि शॉर्टकट, alias किंवा फक्त क्लाउडवर असलेल्या फाइल नाहीत याची खात्री करा, मग उरलेले फोटो आणण्यासाठी पुन्हा स्कॅन करा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.failed.folder.heading = हे एक्सपोर्ट फोल्डर वाचता आले नाही

windows.ui.takeoutphotos.failed.generic.body = इंपोर्ट पूर्ण होण्याआधी काहीतरी चुकले. तुमचा एक्सपोर्ट आहे तिथेच राहतो आणि कॉपी केला जात नाही.

windows.ui.takeoutphotos.failed.generic.bodypartial = इंपोर्ट पूर्ण होण्याआधी काहीतरी चुकले. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.failed.generic.heading = Google Takeout मधील फोटोंचा इंपोर्ट पूर्ण करता आला नाही

windows.ui.takeoutphotos.failed.limit.body = आहे तिथेच केलेल्या एका इंपोर्टमध्ये मावेल त्यापेक्षा जास्त फाइल किंवा डेटा या एक्सपोर्टमध्ये आहे. क्रमांक दिलेले भाग वगळण्याऐवजी Google Takeout कडून लहान पण पूर्ण एक्सपोर्ट मागवा. काहीही कॉपी केलेले नाही.

windows.ui.takeoutphotos.failed.limit.bodypartial = या एक्सपोर्टने आहे तिथेच केलेल्या एका इंपोर्टची मर्यादा ओलांडली आहे. क्रमांक दिलेले भाग वगळण्याऐवजी Google Takeout कडून लहान पण पूर्ण एक्सपोर्ट मागवा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.failed.limit.heading = एकाच वेळी इंपोर्ट करण्यासाठी एक्सपोर्ट खूप मोठा आहे

windows.ui.takeoutphotos.failed.limittgz.body = या TGZ एक्सपोर्टने TGZ इंपोर्टची मर्यादा ओलांडली आहे. आधी तो अनपॅक करा आणि फोल्डर निवडा, किंवा Google Takeout कडून ZIP किंवा लहान पण पूर्ण एक्सपोर्ट मागवा. काहीही कॉपी केलेले नाही.

windows.ui.takeoutphotos.failed.limittgz.bodypartial = या TGZ एक्सपोर्टने TGZ इंपोर्टची मर्यादा ओलांडली आहे. उरलेले फोटो आणण्यासाठी आधी तो अनपॅक करा आणि फोल्डर निवडा, किंवा Google Takeout कडून ZIP किंवा लहान पण पूर्ण एक्सपोर्ट मागवा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.failed.limittgz.heading = TGZ इंपोर्टसाठी एक्सपोर्ट खूप मोठा आहे

windows.ui.takeoutphotos.failed.space.body = तुमचे जर्नल जिथे आहे तिथे जागा मोकळी करा, मग पुन्हा सुरुवात करा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.failed.space.bodypartial = तुमचे जर्नल जिथे आहे तिथे जागा मोकळी करा, मग उरलेले फोटो आणण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.failed.space.heading = तुमच्या जर्नलसाठी पुरेशी जागा नाही

windows.ui.takeoutphotos.heading = Google Takeout मधील फोटो

windows.ui.takeoutphotos.how.b1 = solstone ॲप तुमच्या ZIP किंवा TGZ भागांमधून किंवा अनपॅक केलेल्या एक्सपोर्ट फोल्डरमधून फोटोंच्या तारखा, स्थाने, आवडते फोटो आणि आयटम स्क्रीनशॉट आहे, शेअर केलेला आहे की ट्रॅशमध्ये आहे ते या कॉम्प्युटरवरच वाचते.

windows.ui.takeoutphotos.how.b2 = या तपशिलावरूनच कोणते संस्मरणीय फोटो तुमच्या दिवसांचे आहेत ते तुमचे जर्नल निवडते; फाइलचे पाथ, फाइलची नावे, अल्बमची नावे आणि लोकांच्या सूची या PC वरच राहतात.

windows.ui.takeoutphotos.how.b3 = तुम्ही पुष्टी करेपर्यंत कोणतीही फोटो इमेज तुमच्या जर्नलमध्ये जात नाही आणि त्यानंतर फक्त निवडलेल्या फोटोंच्या लहान कॉपी येतात.

windows.ui.takeoutphotos.how.b4 = तुम्ही आवडते म्हणून खूण न केल्यास शेअर केलेले फोटो बाहेरच राहतात.

windows.ui.takeoutphotos.how.b5 = ही आवृत्ती JPEG आणि PNG फोटो वाचते; व्हिडिओ वगळले जातात आणि HEIC सारखे इतर फोटो फॉरमॅट वगळले जातात आणि मोजले जातात.

windows.ui.takeoutphotos.how.b6 = तुम्ही पुष्टी केल्यानंतर निवडलेल्या फोटोंसाठी TGZ आर्काइव्ह या कॉम्प्युटरवरच दुसऱ्यांदा वाचावा लागतो.

windows.ui.takeoutphotos.how.b7 = फक्त क्लाउडवर असलेल्या फाइल डाउनलोड केल्या जात नाहीत आणि हे कधीही Google मध्ये साइन इन करत नाही, तसेच तुमचा एक्सपोर्ट स्वतःहून तपासत राहत नाही.

windows.ui.takeoutphotos.how.trigger = स्कॅनिंग कसे काम करते

windows.ui.takeoutphotos.interrupted.changedheading = पॉज केले · एक्सपोर्ट बदलला

windows.ui.takeoutphotos.interrupted.changedscanbody = स्कॅन सुरू असताना एक्सपोर्ट बदलल्यामुळे नवीन स्कॅन सुरू करा. तुमच्या जर्नलमध्ये काहीही गेले नाही.

windows.ui.takeoutphotos.interrupted.changedtransferbody = स्कॅन केल्यानंतर एक्सपोर्ट बदलल्यामुळे उरलेले फोटो आणण्यासाठी नवीन स्कॅन सुरू करा.

windows.ui.takeoutphotos.interrupted.errorbodyinplace = हा इंपोर्ट पूर्ण होण्याआधी मध्येच थांबला. उरलेले फोटो आणण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करा आणि पुन्हा पुष्टी करा.

windows.ui.takeoutphotos.interrupted.errorbodyrechoose = हा इंपोर्ट पूर्ण होण्याआधी मध्येच थांबला. उरलेले फोटो पुन्हा स्कॅन करून आणण्याची पुष्टी करण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा निवडा.

windows.ui.takeoutphotos.interrupted.journalerror.title = इंपोर्टकडे लक्ष देण्याची गरज आहे

windows.ui.takeoutphotos.interrupted.missingbody = पुन्हा स्कॅन करून उरलेले फोटो आणणे पूर्ण करण्यासाठी ड्राइव्ह पुन्हा कनेक्ट करा किंवा न बदललेला एक्सपोर्ट शोधा.

windows.ui.takeoutphotos.interrupted.missingheading = पुन्हा सुरू करता आले नाही · एक्सपोर्ट आढळला नाही

windows.ui.takeoutphotos.interrupted.offlineautobody = या फेरीची मुदत संपण्याआधी तुमचे जर्नल पुन्हा कनेक्ट झाल्यास आपोआप पुन्हा सुरू होते; नाहीतर पूर्ण करण्यासाठी तुम्ही तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करू शकता.

windows.ui.takeoutphotos.interrupted.offlineautoheading = पॉज केले · तुमच्या जर्नलच्या प्रतीक्षेत

windows.ui.takeoutphotos.interrupted.offlinemanualheading = पॉज केले · जर्नलशी संपर्क होत नाही

windows.ui.takeoutphotos.interrupted.offlinemanualinplacebody = तुमच्या जर्नलशी संपर्क झाला नाही. ते पुन्हा कनेक्ट झाल्यावर उरलेले फोटो आणण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करा आणि पुन्हा पुष्टी करा.

windows.ui.takeoutphotos.interrupted.offlinemanualrechoosebody = तुमच्या जर्नलशी संपर्क झाला नाही. ते पुन्हा कनेक्ट झाल्यावर उरलेले फोटो पुन्हा स्कॅन करून आणण्याची पुष्टी करण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा निवडा.

windows.ui.takeoutphotos.interrupted.restartbodyinplace = { $count ->
    [one] 1 फोटो आणायचा बाकी आहे. तो आणण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करा आणि पुन्हा पुष्टी करा.
   *[other] { $display } फोटो आणायचे बाकी आहेत. उरलेले आणण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करा आणि पुन्हा पुष्टी करा.
}

windows.ui.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
    [one] 1 फोटो आणायचा बाकी आहे. तो पुन्हा स्कॅन करून आणण्याची पुष्टी करण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा निवडा.
   *[other] { $display } फोटो आणायचे बाकी आहेत. उरलेले पुन्हा स्कॅन करून आणण्याची पुष्टी करण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा निवडा.
}

windows.ui.takeoutphotos.interrupted.restartbodyunknown = तुमचा आधीचा इंपोर्ट पूर्ण झाला नाही. उरलेले फोटो पुन्हा स्कॅन करून आणण्याची पुष्टी करण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा निवडा.

windows.ui.takeoutphotos.interrupted.restartheadingcounts = { $count ->
    [one] निवडलेल्या 1 फोटोपैकी { $doneDisplay } वर इंपोर्ट पॉज केला
   *[other] निवडलेल्या { $totalDisplay } फोटोंपैकी { $doneDisplay } वर इंपोर्ट पॉज केला
}

windows.ui.takeoutphotos.interrupted.restartheadingplain = इंपोर्ट पॉज केला

windows.ui.takeoutphotos.interrupted.scanbody = तुमच्या जर्नलमध्ये काहीही गेले नाही. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.interrupted.scanheading = स्कॅन पूर्ण झाले नाही

windows.ui.takeoutphotos.issue.cloud.body = डाउनलोड सुरू होऊ नये म्हणून solstone ॲप फक्त क्लाउडवर असलेल्या फाइल उघडणार नाही. आधी पूर्ण एक्सपोर्ट या कॉम्प्युटरवर डाउनलोड करा, मग तो पुन्हा निवडा.

windows.ui.takeoutphotos.issue.cloud.heading = { $count ->
    [one] 1 फाइल या PC वर डाउनलोड केलेली नाही
   *[other] { $display } फाइल या PC वर डाउनलोड केलेल्या नाहीत
}

windows.ui.takeoutphotos.issue.gap.bodyplural = Google Takeout एखादा फोटो एका भागात आणि त्याची तारखेची फाइल दुसऱ्या भागात ठेवू शकते. सर्व भागांमधील फोटो त्यांच्या तारखेच्या फाइलशी जुळण्यासाठी स्कॅन करण्याआधी भाग { $missing } जोडा.

windows.ui.takeoutphotos.issue.gap.bodysingular = Google Takeout एखादा फोटो एका भागात आणि त्याची तारखेची फाइल दुसऱ्या भागात ठेवू शकते. सर्व भागांमधील फोटो त्यांच्या तारखेच्या फाइलशी जुळण्यासाठी स्कॅन करण्याआधी भाग { $missing } जोडा.

windows.ui.takeoutphotos.issue.gap.headingplural = भाग { $missing } गहाळ आहेत

windows.ui.takeoutphotos.issue.gap.headingsingular = भाग { $missing } गहाळ आहे

windows.ui.takeoutphotos.issue.location.body = शॉर्टकट, alias किंवा नेटवर्क फोल्डर नव्हे, तर लोकल ड्राइव्हवरील फाइल किंवा फोल्डर निवडा. काहीही कॉपी केलेले नाही.

windows.ui.takeoutphotos.issue.location.heading = सपोर्ट नसलेले एक्सपोर्ट ठिकाण

windows.ui.takeoutphotos.issue.mixed.body = एकाच Google Takeout एक्सपोर्टचे वेगवेगळे, क्रमांक दिलेले ZIP किंवा TGZ भाग निवडा.

windows.ui.takeoutphotos.issue.mixed.heading = हे भाग एकत्र स्कॅन करता येत नाहीत

windows.ui.takeoutphotos.issue.notphotos.body = तुम्ही निवडलेल्यामध्ये solstone ॲपला Google Photos एक्सपोर्ट आढळला नाही. तुमच्या फाइल जशा आहेत तशाच राहतात.

windows.ui.takeoutphotos.issue.notphotos.bodysuggested = हे Google Photos ऐवजी { $kind } सारखे दिसते. त्याऐवजी "फाइल निवडा…" वापरून ते निवडा.

windows.ui.takeoutphotos.issue.notphotos.heading = येथे Google Photos आढळले नाहीत

windows.ui.takeoutphotos.issue.pickerlimit.body = तुम्ही एका वेळी जास्तीत जास्त 128 आर्काइव्ह भाग निवडू शकता, त्यामुळे आधी निवडलेल्या भागांसह ही निवड साफ केली. एकच स्कॅन सुरू करण्याआधी "आणखी भाग जोडा…" वापरून सर्व भाग पुन्हा जास्तीत जास्त 128 च्या गटात निवडा. या मर्यादेचा अर्थ नवीन एक्सपोर्टची गरज आहे असा नाही आणि आधीचे इंपोर्ट आणि पॉज केलेला कोणताही इंपोर्ट तसेच राहतात.

windows.ui.takeoutphotos.issue.pickerlimit.heading = एकाच वेळी खूप जास्त आर्काइव्ह भाग निवडले

windows.ui.takeoutphotos.issue.unreadable.body = solstone ॲप हा लोकल एक्सपोर्ट उघडू शकले नाही. लोकल ड्राइव्हवरील फाइल वाचण्यायोग्य आहेत याची खात्री करा आणि पुन्हा प्रयत्न करा. काहीही कॉपी केलेले नाही.

windows.ui.takeoutphotos.issue.unreadable.heading = तुम्ही जे निवडले ते वाचता आले नाही

windows.ui.takeoutphotos.picker.helper = एका एक्सपोर्टमधील सर्व ZIP किंवा TGZ भाग निवडा, किंवा अनपॅक केलेले Google Takeout फोल्डर निवडा.

windows.ui.takeoutphotos.preparing.archives = { $count ->
    [one] 1 आर्काइव्ह भाग निवडला ({ $size })
   *[other] { $display } आर्काइव्ह भाग निवडले ({ $size })
}

windows.ui.takeoutphotos.preparing.folder = अनपॅक केलेले एक्सपोर्ट फोल्डर: { $folder }

windows.ui.takeoutphotos.preparing.tgznote = TGZ भाग सुरुवातीपासून शेवटपर्यंत सलग वाचले जातात, त्यामुळे स्कॅन करताना आणि निवडलेले फोटो आणताना प्रत्येक वेळी आर्काइव्ह या कॉम्प्युटरवरच एकदा वाचला जातो.

windows.ui.takeoutphotos.preparing.unknowntotal = { $count ->
    [one] भाग { $parts } निवडला आहे. एका एक्सपोर्टमध्ये किती भाग आहेत हे Google Takeout सांगत नाही, त्यामुळे स्कॅन करण्याआधी कोणतेही उरलेले भाग जोडा.
   *[other] भाग { $parts } निवडले आहेत. एका एक्सपोर्टमध्ये किती भाग आहेत हे Google Takeout सांगत नाही, त्यामुळे स्कॅन करण्याआधी कोणतेही उरलेले भाग जोडा.
}

windows.ui.takeoutphotos.prescan.disclosure = तुमचा एक्सपोर्ट आहे तिथेच राहतो आणि तुमची मुख्य कॉपी म्हणून राहतो. solstone ॲप संपूर्ण आर्काइव्ह कधीही कॉपी करत नाही आणि फक्त संस्मरणीय फोटो लहान कॉपी म्हणून येतात. मोठा एक्सपोर्ट या कॉम्प्युटरवर वाचायला थोडा वेळ लागू शकतो.

windows.ui.takeoutphotos.recap.leftout = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमध्ये आधी वगळला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले { $display } फोटो तुमच्या जर्नलमध्ये आधी वगळले होते आणि ते बाहेरच राहिले.
}

windows.ui.takeoutphotos.recap.matched = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोशी जुळला आणि लिंक केलेला राहतो.
   *[other] निवडलेले { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोंशी जुळले आणि लिंक केलेले राहतात.
}

windows.ui.takeoutphotos.recap.none = अजून कोणतेही नवीन फोटो आलेले नाहीत.

windows.ui.takeoutphotos.recap.received = { $count ->
    [one] 1 फोटो आधीच तुमच्या जर्नलमध्ये आला आहे आणि तिथेच राहतो.
   *[other] { $display } फोटो आधीच तुमच्या जर्नलमध्ये आले आहेत आणि तिथेच राहतात.
}

windows.ui.takeoutphotos.recap.suppressed = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमधून आधी काढून टाकला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले { $display } फोटो तुमच्या जर्नलमधून आधी काढून टाकले होते आणि ते बाहेरच राहिले.
}

windows.ui.takeoutphotos.review.body = तुमचे स्कॅन पूर्ण झाले. काहीही येण्याआधी निवडलेले फोटो, तारखांची श्रेणी आणि तपशील तुमच्या जर्नलमध्ये तपासा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.review.bodyresuming = तुमच्या न बदललेल्या एक्सपोर्टचे पुन्हा स्कॅन पूर्ण झाले. उरलेले फोटो आणण्यासाठी तुमच्या जर्नलमध्ये पुष्टी करा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

windows.ui.takeoutphotos.review.heading = तुमच्या जर्नलमध्ये तपासण्यासाठी तयार

windows.ui.takeoutphotos.review.headingresuming = तुमच्या जर्नलमध्ये पुष्टी करण्यासाठी तयार

windows.ui.takeoutphotos.scan.localdetail = या कॉम्प्युटरवरच फोटोंचा तपशील वाचत आहे आणि तारखा जुळवत आहे. अजून कोणतेही फोटो आणलेले नाहीत.

windows.ui.takeoutphotos.scan.localheading = तुमचा एक्सपोर्ट आहे तिथेच स्कॅन करत आहे…

windows.ui.takeoutphotos.scan.partcounter = { $total } पैकी भाग { $done }

windows.ui.takeoutphotos.scan.photoschecked = { $count ->
    [one] 1 फोटो तपासला
   *[other] { $display } फोटो तपासले
}

windows.ui.takeoutphotos.scan.photosfound = { $count ->
    [one] 1 फोटो आढळला
   *[other] { $display } फोटो आढळले
}

windows.ui.takeoutphotos.scan.selectingdetail = या तपशिलावरून कोणते फोटो तुमच्या दिवसांचे आहेत हे तुमचे जर्नल निवडत आहे. अजून कोणतेही फोटो आणलेले नाहीत.

windows.ui.takeoutphotos.scan.selectingheading = तुमच्या जर्नलसोबत संस्मरणीय फोटो निवडत आहे…

windows.ui.takeoutphotos.scan.unreadableskipped = { $count ->
    [one] न वाचता येणारा 1 आयटम वगळला
   *[other] न वाचता येणारे { $display } आयटम वगळले
}

windows.ui.takeoutphotos.scan.unsupportedskipped = { $count ->
    [one] सपोर्ट नसलेल्या फॉरमॅटमधील 1 फोटो वगळला
   *[other] सपोर्ट नसलेल्या फॉरमॅटमधील { $display } फोटो वगळले
}

windows.ui.takeoutphotos.tile.attention = Google Takeout मधील फोटो · कारण पाहण्यासाठी इंपोर्ट उघडा

windows.ui.takeoutphotos.tile.paused = Google Takeout मधील फोटो

windows.ui.takeoutphotos.tile.review = Google Takeout मधील फोटो तपासा

windows.ui.takeoutphotos.tile.scanning = Google Takeout मधील फोटो

windows.ui.takeoutphotos.tile.scanningword = स्कॅन होत आहे

windows.ui.takeoutphotos.tile.sending = { $count ->
    [one] 1 पैकी { $doneDisplay } Google Takeout फोटो
   *[other] { $totalDisplay } पैकी { $doneDisplay } Google Takeout फोटो
}

windows.ui.takeoutphotos.transfer.arrived = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये आला.
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये आले.
}

windows.ui.takeoutphotos.transfer.availability = तुमचे जर्नल जे फोटो ठेवते ते, जर्नलने त्यांचे वर्णन केल्यावर त्यांच्या दिवशी दिसतील.

windows.ui.takeoutphotos.transfer.heading = निवडलेले फोटो आणत आहे…

windows.ui.takeoutphotos.transfer.linked = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोशी जुळला आणि दुसरी कॉपी न जोडता लिंक केला गेला.
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोंशी जुळले आणि दुसरी कॉपी न जोडता लिंक केले गेले.
}

windows.ui.takeoutphotos.transfer.progressarrived = { $count ->
    [one] 1 पैकी { $doneDisplay } फोटो तुमच्या जर्नलमध्ये आला
   *[other] { $totalDisplay } पैकी { $doneDisplay } फोटो तुमच्या जर्नलमध्ये आले
}

windows.ui.takeoutphotos.transfer.progressfinished = { $count ->
    [one] निवडलेल्या 1 पैकी { $doneDisplay } फोटो पूर्ण झाला
   *[other] निवडलेल्या { $totalDisplay } पैकी { $doneDisplay } फोटो पूर्ण झाले
}

windows.ui.takeoutphotos.transfer.tgznote = तुमच्या TGZ आर्काइव्हमधून निवडलेले फोटो या कॉम्प्युटरवरच वाचत आहे.

windows.ui.takeoutphotos.transfer.unreadableskipped = { $count ->
    [one] स्कॅन करताना न वाचता येणारा 1 आयटम वगळला गेला.
   *[other] स्कॅन करताना न वाचता येणारे { $display } आयटम वगळले गेले.
}

windows.ui.takeoutphotos.transfer.unsupportedskipped = { $count ->
    [one] स्कॅन करताना सपोर्ट नसलेल्या फॉरमॅटमधील 1 फोटो वगळला गेला.
   *[other] स्कॅन करताना सपोर्ट नसलेल्या फॉरमॅटमधील { $display } फोटो वगळले गेले.
}

windows.ui.takeoutphotos.unsupported.body = आहे तिथेच केलेल्या Google Takeout स्कॅनमधून फोटो निवडण्यासाठी तुमच्या जर्नलला अपडेट आवश्यक आहे. तुमचा एक्सपोर्ट आहे तिथेच राहतो आणि कॉपी केला जात नाही.

windows.ui.takeoutphotos.unsupported.heading = Google Takeout मधील फोटो इंपोर्ट करण्यासाठी तुमचे जर्नल अपडेट करा

windows.ui.text = { $name }. { $value2 }

windows.ui.text3 = { $name }, { $name2 } · { $value3 } { $value4 }

windows.ui.text6 = { $status }: { $reason }

windows.ui.textcontent = दुसरी पेअरिंग लिंक आली: ती वापरा किंवा डिसमिस करा.

windows.ui.textcontent2 = पेअरिंग सुरू आहे…

windows.ui.textcontent4 = शॉर्टकट साफ करा

windows.ui.textcontent5 = { $level }×

windows.ui.textfilestxt = मजकूर फाइल (*.txt)

windows.ui.thatcomboisinusebyanother = तो शॉर्टकट दुसऱ्या ॲपमध्ये वापरात आहे. दुसरा निवडा.

windows.ui.thatdidnotfinish = ते पूर्ण झाले नाही

windows.ui.thatfolderisntobsidianvault = ते फोल्डर Obsidian vault नाही, त्यामुळे काहीही पाठवले गेले नाही.

windows.ui.thatfoldersnamecant = त्या फोल्डरचे नाव तुमच्या जर्नलमधील vault चे नाव असू शकत नाही. फोल्डरचे नाव बदला आणि पुन्हा प्रयत्न करा.

windows.ui.thatpairinglinkisntonethe = ती पेअरिंग लिंक solstone ॲप वाचू शकत नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि पुन्हा प्रयत्न करा.

windows.ui.thearg0folderisntonthispcanymore = { $arg0 } फोल्डर आता या PC वर नाही.

windows.ui.thecopyisalreadygonesothisonlyclearsitfromhere = कॉपी आधीच निघून गेली आहे, त्यामुळे हे फक्त येथून साफ करते.

windows.ui.thecopyonthisdeviceismissing = या डिव्हाइसवरील कॉपी गहाळ आहे

windows.ui.thedownloaddidnotfinish = { $leading }· डाउनलोड पूर्ण झाले नाही

windows.ui.thelast30days = मागील 30 दिवस

windows.ui.thelast6months = मागील 6 महिने

windows.ui.thelastcheckforupdatesfailed = { $leading }· अपडेटची शेवटची तपासणी अयशस्वी झाली

windows.ui.thelastyear = मागील वर्ष

windows.ui.thepairingwindowclosedgetanew = पेअरिंगची वेळ संपली. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या, मग पुन्हा प्रयत्न करा.

windows.ui.thereisntenoughroomonthisdevice = या डिव्हाइसवर पुरेशी जागा नाही

windows.ui.theserulesareactivenowbutcouldn = हे नियम आत्ता लागू आहेत पण सेव्ह करता आले नाहीत, त्यामुळे रीस्टार्टनंतर ते राहणार नाहीत अशी शक्यता आहे.

windows.ui.thesolstoneappusesonemicrophoneat = solstone ॲप एका वेळी एकच मायक्रोफोन वापरते. कोणता मायक्रोफोन वापरायचा आणि त्याचा आवाज किती बूस्ट करायचा ते सेट करा.

windows.ui.thetopenabledmicrophoneisuseduse = सर्वात वरचा चालू केलेला मायक्रोफोन वापरला जातो. क्रम ठरवण्यासाठी ↑ ↓ वापरा; एखादा उपलब्ध नसल्यास solstone ॲप पुढील मायक्रोफोन वापरते.

windows.ui.theupdatecouldntbeinstalled = { $leading }· अपडेट इंस्टॉल करता आले नाही

windows.ui.thisbuildcantupdateitself = हे बिल्ड स्वतः अपडेट होऊ शकत नाही

windows.ui.thisconnectioncouldnotbesavedtry = हे कनेक्शन सेव्ह करता आले नाही. पुन्हा प्रयत्न करा किंवा तुमच्या जर्नलमधून पेअरिंग लिंक पेस्ट करा.

windows.ui.thisconnectioncouldnotfinishtryagain = हे कनेक्शन पूर्ण करता आले नाही. पुन्हा प्रयत्न करा किंवा तुमच्या जर्नलमधून नवीन पेअरिंग लिंक पेस्ट करा.

windows.ui.thisconnectioncouldnotfinishtryagain2 = हे कनेक्शन पूर्ण करता आले नाही. पुन्हा प्रयत्न करा.

windows.ui.thiscouldntbereadadditagain = हे वाचता आले नाही. पुन्हा जोडा

windows.ui.thisdevicecantconvertthisphoto = हे डिव्हाइस या फोटोचे रूपांतर करू शकत नाही

windows.ui.thisdevicecouldntopenitssaved = या PC ला तुमच्या जर्नलचे सेव्ह केलेले कनेक्शन उघडता आले नाही. पाठवण्याच्या प्रतीक्षेत असलेले सर्व अजूनही येथे आहे. पुन्हा कनेक्ट करण्यासाठी पुन्हा पेअर करा.

windows.ui.thisdeviceisnotpairedwithyourjournalimportswaith = हे डिव्हाइस तुमच्या जर्नलशी पेअर केलेले नाही. तुम्ही जर्नल कनेक्ट करेपर्यंत इंपोर्ट इथेच प्रतीक्षेत राहतात.

windows.ui.thisdeviceisntonanetwork = हा PC कोणत्याही नेटवर्कवर नाही. पेअरिंगसाठी तुमच्या जर्नलपर्यंत थेट पोहोचणे आवश्यक आहे, त्यामुळे तुमचे जर्नल ज्या Wi-Fi वर आहे त्याच Wi-Fi शी कनेक्ट करा आणि पुन्हा प्रयत्न करा. solstone ॲपने घेतलेले सर्व या PC वर आहे आणि पुन्हा कनेक्ट होताच सिंक होते.

windows.ui.thisjournallinkisntvalid = ही जर्नल लिंक वैध नाही.

windows.ui.thislinkcouldnotbedismissedtry = ही लिंक डिसमिस करता आली नाही. पुन्हा प्रयत्न करा.

windows.ui.thislinkcouldnotbeusedtry = ही लिंक वापरता आली नाही. पुन्हा प्रयत्न करा.

windows.ui.thislistappliestoactivitytoo = ही सूची ॲक्टिव्हिटीलाही लागू होते

windows.ui.thisonlytakesamoment = याला थोडाच वेळ लागतो

windows.ui.thispc = हा PC

windows.ui.thispccantconnecttoyour = हा PC त्याच्या सेव्ह केलेल्या पेअरिंगने तुमच्या जर्नलशी कनेक्ट होऊ शकत नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि पुन्हा पेअर करा.

windows.ui.thispccouldntworkoutyour = या PC ला तुमच्या जर्नलची खूण ओळखता आली नाही, त्यामुळे ताडून पाहण्यासाठी काहीही नाही. ही लिंक तुमच्या जर्नलमधूनच आल्याची तुम्हाला खात्री असेल तरच पुढे सुरू ठेवा.

windows.ui.thisreadsthewindowtitleandmatches = हे विंडोचे शीर्षक वाचते आणि Edge आणि Firefox मधील खाजगी विंडो ओळखते. हे इंग्रजीवर सेट केलेल्या Edge 153 आणि Firefox 156 वर तपासले होते; ब्राउझर अपडेट किंवा इतर भाषेमुळे शीर्षक बदलू शकते आणि मग तेथील खाजगी विंडो तुमच्या जर्नलमध्ये पोहोचू शकते. Chrome 153 आणि Brave 153 त्यांच्या शीर्षकांमध्ये खाजगी मोड दाखवत नाहीत आणि इतर ब्राउझरमधील खाजगी विंडो ओळखल्या जात नाहीत, त्यामुळे त्यांच्या खाजगी विंडो तुमच्या जर्नलमध्ये पोहोचतात. एखाद्या ब्राउझरची कोणतीही विंडो तुमच्या जर्नलमध्ये जाऊ नये म्हणून तो ब्राउझर खालील वगळलेल्या ॲप्समध्ये जोडा.

windows.ui.thisremovesthecopyonthisdevicesoitwontreachyourj = हे या डिव्हाइसवरील कॉपी काढून टाकते, त्यामुळे ती तुमच्या जर्नलपर्यंत पोहोचणार नाही.

windows.ui.thisremovesthecopyonthisdeviceyourjournalmaystil = यामुळे या डिव्हाइसवरील कॉपी काढून टाकली जाते. तुमच्या जर्नलकडे आधीच असलेली कॉपी ते अजूनही इंपोर्ट करू शकते.

windows.ui.thissetuplinkcouldnotbeused = ही सेटअप लिंक वापरता आली नाही. नवीन लिंकसाठी तुमच्या जर्नलकडे परत जा किंवा येथे पेअरिंग लिंक पेस्ट करा.

windows.ui.thisstepcouldnotfinishtryagain = ही पायरी पूर्ण करता आली नाही. पुन्हा प्रयत्न करा.

windows.ui.thisstepcouldntfinishtryagain = ही पायरी पूर्ण करता आली नाही. पुन्हा प्रयत्न करा.

windows.ui.titlekeywords = शीर्षकातील कीवर्ड

windows.ui.titlekeywordtoexclude = वगळण्यासाठी शीर्षकातील कीवर्ड

windows.ui.toolargebring = जर्नलमध्ये आणण्यासाठी खूप मोठे

windows.ui.trynow = आता प्रयत्न करा

windows.ui.trynowarg0 = आता प्रयत्न करा, { $arg0 }

windows.ui.tryopeningthelinkagain = लिंक पुन्हा उघडून पहा.

windows.ui.turningoffstopsbringingchangeswhat = हे बंद केल्याने बदल जर्नलमध्ये येणे थांबते. तुमच्या जर्नलमध्ये जे आधीच आहे ते तिथेच राहते आणि तुम्ही हे पुन्हा चालू करेपर्यंत प्रतीक्षेतील सर्व या कॉम्प्युटरवरच राहते.

windows.ui.turnitonanytime = कधीही चालू करा.

windows.ui.turnoff = बंद करा

windows.ui.turnon = { $accessiblename } चालू करा

windows.ui.unavailable = उपलब्ध नाही

windows.ui.unavailableword = उपलब्ध नाही

windows.ui.unknown = अज्ञात

windows.ui.unknownjournals = अज्ञात जर्नल

windows.ui.untiliresume = मी पुन्हा सुरू करेपर्यंत

windows.ui.usethislink = ही लिंक वापरा

windows.ui.usevault = हा vault वापरा

windows.ui.value15minutes = 15 मिनिटे

windows.ui.value1hour = 1 तास

windows.ui.value30minutes = 30 मिनिटे

windows.ui.vaults = vault

windows.ui.vaultscomputer = या कॉम्प्युटरवरील vault

windows.ui.vaultwithnamealreadyjournal = या नावाचा vault तुमच्या जर्नलमध्ये आधीच आहे

windows.ui.viewdetails = तपशील पहा

windows.ui.waiting = प्रतीक्षेत

windows.ui.waitingforajournalupdateyourscreenshotswaitonthi = जर्नल अपडेटची प्रतीक्षा आहे. तुमचे स्क्रीनशॉट या PC वर प्रतीक्षेत राहतात.

windows.ui.waitingforyouranswer = तुमच्या उत्तराच्या प्रतीक्षेत

windows.ui.waitingforyoutoconfirmyourjournalsmark = तुम्ही तुमच्या जर्नलच्या खुणेची पुष्टी करण्याची प्रतीक्षा आहे

windows.ui.waitingjournalupdate = जर्नल अपडेटच्या प्रतीक्षेत

windows.ui.waitingreachjournal = तुमच्या जर्नलपर्यंत पोहोचण्याच्या प्रतीक्षेत

windows.ui.waitingsynccount = { $count ->
    [one] { $count } सिंक होण्याच्या प्रतीक्षेत
   *[other] { $count } सिंक होण्याच्या प्रतीक्षेत
}

windows.ui.waitingtogotoyourjournal = तुमच्या जर्नलमध्ये जाण्याच्या प्रतीक्षेत

windows.ui.waitingtogotoyourjournalx5d789db5 = तुमच्या जर्नलमध्ये जाण्याच्या प्रतीक्षेत.

windows.ui.waitingtosync = सिंक होण्याच्या प्रतीक्षेत

windows.ui.waitingword = प्रतीक्षेत

windows.ui.whatanswered = कशाने उत्तर दिले

windows.ui.whatiswaiting = काय प्रतीक्षेत आहे

windows.ui.whatsalreadyinyourjournalstayswhenyoupauseorturn = तुम्ही हे पॉज केले किंवा बंद केले तरी तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते.

windows.ui.whatyousharestaysonthispc = तुम्ही जे शेअर करता ते तुमच्या स्वतःच्या डिव्हाइसवरील जर्नलमध्ये जाईपर्यंत या PC वर राहते. तुमचे जर्नल नेहमी खाजगी असते, फक्त तुमचे.

windows.ui.whatyouturnongoesintoyour = तुम्ही जे चालू करता ते तुमच्या जर्नलमध्ये जाते.

windows.ui.whilethisisonthesolstoneapptakesinsoundandallofi = हे चालू असताना solstone ॲप आवाज घेते आणि ते सर्व तुमच्या जर्नलमध्ये जाते.

windows.ui.whilethisisonthesolstoneapptakesinthescreenshots = हे चालू असताना तुम्ही या PC वर घेतलेले स्क्रीनशॉट solstone ॲप घेते आणि तुम्ही ते ज्या मिनिटाला घेतले त्या मिनिटाला तुमचे जर्नल प्रत्येक स्क्रीनशॉट ठेवते.

windows.ui.whilethisisonthesolstoneapptakesinwhatsonyourscr = हे चालू असताना तुमच्या स्क्रीनवर जे असते ते solstone ॲप घेते आणि ते सर्व तुमच्या जर्नलमध्ये जाते.

windows.ui.windowsfromtheseappsneverreachyour = या ॲप्समधील विंडो कधीही तुमच्या जर्नलपर्यंत पोहोचत नाहीत.

windows.ui.windowswhosetitlecontainsawordyou = ज्या विंडोच्या शीर्षकात तुम्ही निवडलेला शब्द आहे त्या कधीही तुमच्या जर्नलपर्यंत पोहोचत नाहीत.

windows.ui.withactivity = ॲक्टिव्हिटीसह

windows.ui.withcomputersound = कॉम्प्युटरच्या आवाजासह

windows.ui.yesterday = काल

windows.ui.youcanturneachsourceonor = तुम्ही "स्रोत" मध्ये प्रत्येक स्रोत चालू किंवा बंद करू शकता.

windows.ui.youchoosewhichsourcesareon = कोणते स्रोत चालू ठेवायचे ते तुम्ही निवडता.

windows.ui.youllseehowmanyscreenshotstherearebeforeanycomei = कोणतेही स्क्रीनशॉट येण्याआधी ते किती आहेत ते तुम्हाला दिसेल.

windows.ui.yourjournal = तुमचे · जर्नल

windows.ui.yourjournalcanttakethiskindoffile = तुमचे जर्नल या प्रकारची फाइल घेऊ शकत नाही

windows.ui.yourjournalcouldntacceptthis = तुमच्या जर्नलला हा आयटम स्वीकारता आला नाही. तुमचे जर्नल तपासा किंवा तो काढून टाकून पुन्हा इंपोर्ट करण्याचा प्रयत्न करा.

windows.ui.yourjournaldoesntsupportthismove = तुमचे जर्नल अजून या कृतीला सपोर्ट करत नाही. पाठवण्याच्या प्रतीक्षेत असलेले सर्व या PC वर राहते. तुमचे जर्नल अपडेट करा, मग पुन्हा प्रयत्न करा.

windows.ui.yourjournalneedsanewlink = तुमच्या जर्नलला नवीन लिंकची गरज आहे

windows.ui.yourjournalnotsetupyet = तुमचे जर्नल, अजून सेट अप केलेले नाही

windows.ui.yourjournalopenedbutsetupprogresscould = तुमचे जर्नल उघडले, पण सेटअप प्रगती सेव्ह करता आली नाही. पुन्हा प्रयत्न करा.

windows.ui.yourjournalshowsthissamemarkbeside = तुमचे जर्नल पेअरिंग लिंकच्या बाजूला हीच खूण दाखवते. ती अगदी तंतोतंत जुळली पाहिजे.

windows.ui.yourjournalsmarkunavailablerightnow = तुमच्या जर्नलची खूण, आत्ता उपलब्ध नाही

windows.ui.yourjournalstoppedacceptingthisdeviceimportswait = तुमच्या जर्नलने हे डिव्हाइस स्वीकारणे थांबवले आहे. तुम्ही पुन्हा पेअर करेपर्यंत पाठवण्याच्या प्रतीक्षेत असलेले सर्व येथेच राहते.

windows.ui.yourshortcut = तुमचा शॉर्टकट

windows.ui.yousaidthismarkdoesntmatch = तुम्ही ही खूण तुमच्या जर्नलने दाखवलेल्या खुणेशी जुळत नाही असे सांगितले, त्यामुळे हा PC पेअर केलेला नाही. कदाचित तुम्ही चुकीची लिंक पेस्ट केली असेल किंवा काहीतरी बरोबर नसेल. तुमच्या जर्नलमधून नवीन लिंक पेस्ट करा किंवा support@solstone.app वर ईमेल करा, sol pbc मदत करेल.

windows.updates.lastcheckedunknown = शेवटच्या तपासणीची वेळ अज्ञात

windows.window.exitfullscreen = पूर्ण स्क्रीनमधून बाहेर पडा

windows.local.home = तुमच्या आठवणींना घर द्या

windows.local.homeconnected = तुमचे जर्नल कनेक्ट झाले आहे

windows.local.homefilling = तुमच्या आठवणी जर्नलमध्ये जात आहेत

windows.local.homeinvite = कोणताही स्रोत कधीही चालू करा. तुमचे जर्नल कनेक्ट होईपर्यंत जे येईल ते या डिव्हाइसवर प्रतीक्षेत राहते.

windows.local.homeleft = { $count ->
    [one] अजून जर्नलमध्ये जायचे बाकी: { $display }
   *[other] अजून जर्नलमध्ये जायचे बाकी: { $display }
}

windows.local.homewaiting = { $count ->
    [one] { $display } आठवण तुमच्या जर्नलच्या प्रतीक्षेत आहे
   *[other] { $display } आठवणी तुमच्या जर्नलच्या प्रतीक्षेत आहेत
}

windows.local.homewaitingline = तुमचे जर्नल कनेक्ट होताच, प्रतीक्षेत असलेले सर्व जर्नलमध्ये जाईल.

windows.reopen.again = हे पेज पुन्हा उघडण्याचा प्रयत्न करा.

windows.reopen.check = तुमचे जर्नल सुरू असल्याची खात्री करा. ते दुसऱ्या कॉम्प्युटरवर असल्यास, दोन्ही कॉम्प्युटर ऑनलाइन असल्याची खात्री करा.

windows.reopen.closed = पेज पुन्हा उघडण्याआधीच परत बंद झाले.

windows.reopen.hide = तपशील लपवा

windows.reopen.page = हे पेज उघडता येत नाही

windows.reopen.preview = windows ला या पेजचा नवीन प्रीव्ह्यू दाखवता आला नाही.

windows.reopen.timeout = पेजकडून वेळेत प्रतिसाद मिळाला नाही.

windows.reopen.unverified = पेज दाखवण्यासाठी तयार असल्याची पुष्टी होऊ शकली नाही.

windows.ui.nothingwaitingtosync = सिंक होण्याच्या प्रतीक्षेत काहीही नाही

windows.glow.guide.desktop.body.micdenied = मायक्रोफोनचा ॲक्सेस बंद आहे, त्यामुळे ग्लो टाइपिंग मोडमध्ये उघडतो. तुम्ही जे टाइप करता ते थेट तुमच्या जर्नलमध्ये जाते.
