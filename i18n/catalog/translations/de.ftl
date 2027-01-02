windows.about.app = Windows-App

windows.about.dayago = { $count ->
        [one] vor { $count } Tag
       *[other] vor { $count } Tagen
    }

windows.about.hourago = { $count ->
        [one] vor { $count } Stunde
       *[other] vor { $count } Stunden
    }

windows.about.journal = Journal

windows.about.justnow = gerade eben

windows.about.lastseen = { $line } · zuletzt gesehen { $age }

windows.about.line0 = { $label } { $version }

windows.about.line1 = { $label } { $version } ({ $build })

windows.about.line2 = { $label } { $version } · { $platform }

windows.about.line3 = { $label } { $version } ({ $build }) · { $platform }

windows.about.line4 = { $label } { $version } · { $arch }

windows.about.line5 = { $label } { $version } ({ $build }) · { $arch }

windows.about.line6 = { $label } { $version } · { $platform } · { $arch }

windows.about.line7 = { $label } { $version } ({ $build }) · { $platform } · { $arch }

windows.about.minuteago = { $count ->
        [one] vor { $count } Minute
       *[other] vor { $count } Minuten
    }

windows.about.unknown = Journalversion unbekannt

windows.addmore.browseall = alle Importer in deinem Journal durchsuchen

windows.addmore.browsealldesc = Journale, Blogs, KI-Chats, Notizen und Körper

windows.addmore.choosefiles = Dateien auf diesem PC wählen

windows.addmore.choosefilesdesc = PDFs, Audio, Bilder oder ein App-Export

windows.addmore.devicesunavailable = es konnte gerade nicht geladen werden, welche deiner anderen Geräte diese Quellen nutzen.

windows.addmore.empty = keine Treffer für "{ $query }".

windows.addmore.guide = Anleitung

windows.addmore.includesfamily = umfasst { $member }

windows.addmore.loadingnote = dein Journal wird geprüft…

windows.addmore.localaudiodesc = Mikrofon und Computerton

windows.addmore.localbrowsersdesc = Seiten auf Websites, die du in deinen Browsern erlaubst

windows.addmore.localfoldersdesc = Notizen, Dokumente und Bilder aus ausgewählten Ordnern

windows.addmore.localobsidiandesc = Markdown-Notizen aus einem lokalen Vault

windows.addmore.localscreendesc = Bildschirm- und App-Aktivität

windows.addmore.localscreenshotsdesc = Bildschirmfotos, die auf diesem PC gespeichert sind

windows.addmore.offlinenote = dein Journal war gerade nicht erreichbar. Quellen auf diesem PC und Dateiimporte funktionieren weiterhin.

windows.addmore.openfailed = dein Journal konnte gerade nicht geöffnet werden. versuch es noch einmal.

windows.addmore.openimports = Importe in deinem Journal öffnen

windows.addmore.opensources = Quellen in deinem Journal öffnen

windows.addmore.refusednote = dein Journal akzeptiert diesen PC nicht mehr. kopple erneut, um verbundene Quellen, App-Importer und Quellen auf deinen anderen Geräten zu sehen.

windows.addmore.searcharia = Quellen, Apps und Importe suchen

windows.addmore.searchclear = Suche leeren

windows.addmore.searchplaceholder = Quellen, Apps oder Exporte suchen

windows.addmore.sectionimports = aus einer anderen App importieren

windows.addmore.sectionlocal = auf diesem PC

windows.addmore.sectionlocalactive = schon auf diesem PC

windows.addmore.sectionotherdevices = auf deinen anderen Geräten verfügbar

windows.addmore.sectionsyncs = mit deinem Journal verbinden

windows.addmore.setup = einrichten

windows.addmore.unpairednote = verbinde ein Journal, um verbundene Quellen, App-Importer und Quellen auf deinen anderen Geräten zu sehen.

windows.addmore.unsupportednote = aktualisiere dein Journal, um hier Journal-Quellen und Importer zu durchsuchen.

windows.addmore.usedon = genutzt auf { $devices }

windows.browser.discarded = verworfen

windows.dashboardlock.heading = Dashboard-Sperre

windows.dashboardlock.locked = dein Journal-Dashboard ist gesperrt

windows.dashboardlock.on = für das Journal-Fenster in der solstone-App auf diesem PC an. im Browser geöffnete Seiten sind nur gesperrt, wenn du auch eine Journal-PIN festlegst.

windows.dashboardlock.options = Geräteeinstellungen öffnen

windows.dashboardlock.paused = Dashboard-Sperre ist an, aber Windows Hello ist gerade nicht eingerichtet, sodass diese App dein Dashboard nicht sperren kann. deine Journal-PIN sperrt dein Dashboard immer noch, falls du eine festgelegt hast. richte Windows Hello in den Einstellungen unter Anmeldeoptionen ein, oder schalte die Dashboard-Sperre hier aus.

windows.dashboardlock.pausedunavailable = Dashboard-Sperre ist an, aber die Geräteentsperrung ist auf diesem PC gerade nicht verfügbar, sodass diese App dein Dashboard nicht sperren kann. eine Journal-PIN sperrt dein Dashboard immer noch. leg eine in den Einstellungen deines Journals fest, falls noch keine gesetzt ist, oder schalte die Dashboard-Sperre hier aus.

windows.dashboardlock.pin = stattdessen Journal-PIN verwenden

windows.dashboardlock.reason = dein Journal-Dashboard entsperren

windows.dashboardlock.retry = Entsperrung nicht abgeschlossen. versuch es noch einmal.

windows.dashboardlock.setup = richte Windows Hello in den Anmeldeoptionen von Windows ein, um hier die Geräteentsperrung zu nutzen. du kannst auch eine Journal-PIN in den Einstellungen deines Journals festlegen.

windows.dashboardlock.toggle = mit Windows Hello entsperren

windows.dashboardlock.turnoff = Dashboard-Sperre ausschalten

windows.dashboardlock.unavailable = Windows Hello ist auf diesem PC nicht verfügbar. um dein Dashboard zu sperren, leg eine Journal-PIN in den Einstellungen deines Journals fest.

windows.desktop.shared.about.journalunknown = Journalversion unbekannt

windows.desktop.shared.about.opensourcelocalfirst = quelloffen, lokal zuerst.

windows.desktop.shared.about.pendingsettingstab = Journal

windows.desktop.shared.about.setupwelcomebody1 = die solstone-App nimmt entgegen, was du mit ihr teilst, und all das geht in dein Journal.

windows.desktop.shared.about.textcontent = kopieren

windows.desktop.shared.about.textcontent2 = das Kopieren ist nicht gelungen. wähle den Text aus und kopiere ihn.

windows.desktop.shared.app.aboutsolstone = über solstone

windows.desktop.shared.app.emptytext = noch nichts

windows.desktop.shared.app.frontendorigin = Einstellungen

windows.desktop.shared.app.justnow = gerade eben

windows.desktop.shared.app.microphonemodeoff = aus

windows.desktop.shared.app.notpaired = nicht gekoppelt

windows.desktop.shared.app.offlinetitle = dein Journal ist nicht erreichbar

windows.desktop.shared.app.settingsdiagnosticson = an

windows.desktop.shared.app.sourcestitle = Quellen

windows.desktop.shared.copy.audiosourcesystem = Systemaudio

windows.desktop.shared.copy.checkagain = erneut prüfen

windows.desktop.shared.copy.choosedevice = Gerät wählen

windows.desktop.shared.copy.decidingtitle = deine Auswahl wird gespeichert

windows.desktop.shared.copy.decisionrefusedbody = dein Journal konnte das nicht übernehmen. die Verbindung bleibt.

windows.desktop.shared.copy.decisionrefusedtitle = Auswahl braucht Aufmerksamkeit

windows.desktop.shared.copy.decisionunknownbody = dein Journal hat das Ergebnis noch nicht bestätigt.

windows.desktop.shared.copy.decisionunknowntitle = deine Auswahl wird geprüft

windows.desktop.shared.copy.deferchoice = nicht jetzt

windows.desktop.shared.copy.journalmarkconfirmbutton = ja, das ist mein Journal

windows.desktop.shared.copy.journalmarkconfirmquestion = stimmt das mit deinem Journal überein?

windows.desktop.shared.copy.journalmarkmismatchbutton = das stimmt nicht überein

windows.desktop.shared.copy.journalmarkunverifiedcancelbutton = Kopplung abbrechen

windows.desktop.shared.copy.journalmarkunverifiedcontinuebutton = trotzdem fortfahren

windows.desktop.shared.copy.journalmarkunverifiedtitle = Überprüfung nicht möglich

windows.desktop.shared.copy.keepboth = beide behalten

windows.desktop.shared.copy.listunavailablebody = die Geräte in deinem Journal konnten nicht geladen werden. versuch es noch einmal, wenn dein Journal erreichbar ist.

windows.desktop.shared.copy.listunavailabletitle = Geräte nicht verfügbar

windows.desktop.shared.copy.offlinebody = alles, was noch gesendet werden muss, bleibt auf diesem PC. versuch es erneut, wenn dein Journal erreichbar ist.

windows.desktop.shared.copy.pickerempty = keine anderen gekoppelten Geräte

windows.desktop.shared.copy.replaceconfirmbody = dieser PC übernimmt den Namen und Verlauf des gewählten Geräts in deinem Journal. das gewählte Gerät verliert den Zugriff auf dein Journal.

windows.desktop.shared.copy.replaceconfirmtitle = "{ $selecteddevicelabel }" ersetzen?

windows.desktop.shared.copy.replaceconfirmtitlefallback = das gewählte Gerät ersetzen?

windows.desktop.shared.copy.replacedevice = Gerät ersetzen

windows.desktop.shared.copy.replaceofferbody = beide behalten oder das zu ersetzende Gerät wählen

windows.desktop.shared.copy.replaceoffertitle = ersetzt das eines deiner Geräte?

windows.desktop.shared.copy.settingsjournalopen = Journal öffnen

windows.desktop.shared.copy.settingslogexportsave = Kopie speichern…

windows.desktop.shared.copy.settingslogexporttitle = letzte Protokolle

windows.desktop.shared.copy.settingstabattentiona11y = braucht Aufmerksamkeit

windows.desktop.shared.copy.settingstabupdatesdonea11y = solstone ist auf dem neuesten Stand

windows.desktop.shared.copy.setupapplabel = die solstone-App

windows.desktop.shared.copy.setupback = zurück

windows.desktop.shared.copy.setupconnectedtoyourjournal = verbunden mit deinem Journal

windows.desktop.shared.copy.setupcontinue = fortfahren

windows.desktop.shared.copy.setupjournalcardheading = dein Journal

windows.desktop.shared.copy.setupmicrophoneheadline = deine Gespräche teilen

windows.desktop.shared.copy.setupopenyourjournal = dein Journal öffnen

windows.desktop.shared.copy.setupscreenframecaption = dein Bildschirm von eben

windows.desktop.shared.copy.setupwelcomebody2 = dein Journal ist immer privat, nur deins.

windows.desktop.shared.copy.setupwindowtitle = solstone einrichten

windows.desktop.shared.copy.sourcesbrowserconnectednow = an

windows.desktop.shared.copy.sourcesbrowserdiscard = Seiten verwerfen, die nicht ins Journal gehen

windows.desktop.shared.copy.sourcesbrowserdiscardcommit = Seiten verwerfen

windows.desktop.shared.copy.sourcesbrowserdiscardconfirm = Browserseiten, die nicht in dein Journal gehen, auch wenn es verbunden ist, werden von diesem PC gelöscht.

windows.desktop.shared.copy.sourcesbrowserheld = neue Browserseiten werden gerade nicht entgegengenommen.

windows.desktop.shared.copy.sourcesbrowserpages = Browserseiten

windows.desktop.shared.copy.storageunavailablebody = dieser PC konnte seine gespeicherte Verbindung nicht lesen. nichts, was aufs Senden wartet, wurde entfernt.

windows.desktop.shared.copy.storageunavailabletitle = gespeicherte Verbindung nicht verfügbar

windows.desktop.shared.copy.targetmissingbody = das Gerät steht nicht mehr in deinem Journal. wähle ein anderes Gerät, oder behalte beide.

windows.desktop.shared.copy.targetmissingtitle = Gerät nicht mehr verfügbar

windows.desktop.shared.copy.technicaldetails = technische Details

windows.desktop.shared.copy.text = { $value } · { $value2 }

windows.desktop.shared.copy.tryagain = erneut versuchen

windows.desktop.shared.settings.add = hinzufügen

windows.desktop.shared.settings.excludedapps = ausgeschlossene Apps

windows.desktop.shared.settings.gethelp = Hilfe holen

windows.desktop.shared.settings.help = Hilfe

windows.desktop.shared.settings.reportaproblem = Problem melden

windows.desktop.shared.settings.textcontent = erneut versuchen

windows.desktop.shared.settings.updates = Aktualisierungen

windows.desktop.shared.settings.windowtitles = Fenstertitel

windows.desktop.shared.setup.cancel = abbrechen

windows.desktop.shared.setup.pair = koppeln

windows.desktop.shared.setup.startatlogin = beim Anmelden starten

windows.desktop.shared.setup.wizardpausefailure = pausieren

windows.desktop.shared.setup.wizardpausefailure2 = fortsetzen

windows.desktop.shared.updates.automaticupdates = automatische Aktualisierungen

windows.desktop.shared.updates.checkforupdatesautomatically = automatisch nach Aktualisierungen suchen

windows.desktop.shared.updates.checknow = jetzt prüfen

windows.desktop.shared.updates.dismiss = schließen

windows.desktop.shared.updates.download = herunterladen

windows.desktop.shared.updates.downloadupdatesinthebackground = Aktualisierungen im Hintergrund herunterladen

windows.desktop.shared.updates.everyday = jeden Tag

windows.desktop.shared.updates.everymonth = jeden Monat

windows.desktop.shared.updates.everyweek = jede Woche

windows.desktop.shared.updates.howoften = wie oft

windows.desktop.shared.updates.nevercheckedforupdates = noch nie nach Aktualisierungen gesucht

windows.desktop.shared.updates.textcontent = alle Versionshinweise online lesen

windows.desktop.shared.updates.whatsnew = was ist neu

windows.exclusions.activity = { $count ->
        [one] { $display } Bildschirmbild in dieser Sitzung aus deinem Journal herausgehalten
       *[other] { $display } Bildschirmbilder in dieser Sitzung aus deinem Journal herausgehalten
    }

windows.export.savingfromjournal = Kopie aus deinem Journal wird gespeichert.

windows.folders.addfolder = Ordner hinzufügen

windows.folders.addfolderplus = + Ordner hinzufügen

windows.folders.allfolders = alle Ordner

windows.folders.alreadyadded = { $folder } wurde bereits hinzugefügt.

windows.folders.back = Ordner

windows.folders.backfillstatus = ältere Tage werden nach den neueren verarbeitet. den Fortschritt siehst du unter Status in deinem Journal.

windows.folders.bringinmany = { $count } Elemente übernehmen

windows.folders.bringinolder = ältere Dateien übernehmen

windows.folders.bringinone = 1 Element übernehmen

windows.folders.cantreadmany = { $count } Dateien konnten nicht gelesen werden.

windows.folders.cantreadone = 1 Datei konnte nicht gelesen werden.

windows.folders.checkingfolder = dieser Ordner wird geprüft …

windows.folders.chooseatleastone = wähle mindestens einen Typ zur Übernahme aus.

windows.folders.cloud.confirmaction = nur online verfügbare Dateien herunterladen

windows.folders.cloud.confirmbody = wenn du das einschaltest, werden Dateien heruntergeladen, deren Inhalte übernommen und deinem Journal hinzugefügt werden können. sobald dein Journal eine Datei hat, bittet die solstone-App Windows, die heruntergeladene Kopie freizugeben, sofern sie unverändert ist. Dateien, die du bereits auf diesem PC hattest oder dort behalten wolltest, bleiben erhalten. Downloads pausieren bei getakteten Verbindungen und im Energiesparmodus.

windows.folders.cloud.confirmsize = Download von etwa { $size }.

windows.folders.cloud.confirmtitle = nur online verfügbare Dateien herunterladen?

windows.folders.cloud.downloadingmany = { $count } nur online verfügbare Dateien warten auf den Download.

windows.folders.cloud.downloadingone = 1 nur online verfügbare Datei wartet auf den Download.

windows.folders.cloud.heading = nur online verfügbare Dateien

windows.folders.cloud.offnote = nur online verfügbare Dateien bleiben in der Cloud, bis du sie auf diesem PC öffnest oder diese Option einschaltest. werden aufgrund von Typ oder Größe nur die Details übernommen, geht das weiterhin ohne Download.

windows.folders.cloud.onnote = es werden nur Dateien heruntergeladen, deren Inhalte übernommen werden können. sobald dein Journal eine Datei hat, bittet die solstone-App Windows, die heruntergeladene Kopie freizugeben, sofern sie unverändert ist. Downloads pausieren bei getakteten Verbindungen und im Energiesparmodus.

windows.folders.cloud.pausedbatterymany = { $count } nur online verfügbare Dateien warten. Downloads pausieren, solange der Energiesparmodus eingeschaltet ist.

windows.folders.cloud.pausedbatteryone = 1 nur online verfügbare Datei wartet. Downloads pausieren, solange der Energiesparmodus eingeschaltet ist.

windows.folders.cloud.pausedmeteredmany = { $count } nur online verfügbare Dateien warten. bei einer getakteten Verbindung pausieren Downloads.

windows.folders.cloud.pausedmeteredone = 1 nur online verfügbare Datei wartet. bei einer getakteten Verbindung pausieren Downloads.

windows.folders.cloud.pausedofflinemany = { $count } nur online verfügbare Dateien warten, bis dieser PC online und mit deinem Journal verbunden ist.

windows.folders.cloud.pausedofflineone = 1 nur online verfügbare Datei wartet, bis dieser PC online und mit deinem Journal verbunden ist.

windows.folders.cloud.previewoffmany = { $count } weitere Dateien sind nur online verfügbar ({ $size }). sie werden erst übernommen, wenn du sie auf diesem PC öffnest oder Downloads erlaubst.

windows.folders.cloud.previewoffone = 1 weitere Datei ist nur online verfügbar ({ $size }). sie wird erst übernommen, wenn du sie auf diesem PC öffnest oder Downloads erlaubst.

windows.folders.cloud.previewonmany = { $count } davon werden zuerst auf diesen PC heruntergeladen ({ $size }).

windows.folders.cloud.previewonone = 1 davon wird zuerst auf diesen PC heruntergeladen ({ $size }).

windows.folders.cloud.toggle = nur online verfügbare Dateien herunterladen

windows.folders.cloud.waitingoffmany = { $count } Dateien sind nur online verfügbar und können deshalb noch nicht übernommen werden.

windows.folders.cloud.waitingoffone = 1 Datei ist nur online verfügbar und kann deshalb noch nicht übernommen werden.

windows.folders.estdaysmany = { $count } Tage

windows.folders.estdaysone = 1 Tag

windows.folders.estgloss = Dateien, die innerhalb von 5 Minuten bearbeitet wurden, teilen sich ein Segment. Dateien, von denen nur Details übernommen werden, brauchen keine Gedanken.

windows.folders.estheading = geschätzter Aufwand in deinem Journal

windows.folders.estoffline = Schätzung nicht verfügbar, solange dein Journal offline ist. du kannst trotzdem bestätigen. die Dateien warten dann auf diesem PC.

windows.folders.estsegmentsmany = ~{ $count } Segmente

windows.folders.estsegmentsone = ~1 Segment

windows.folders.estthoughtsmany = ~{ $count } Gedanken

windows.folders.estthoughtsone = ~1 Gedanke

windows.folders.estunpaired = verbinde ein Journal, um eine Schätzung zu sehen. du kannst trotzdem bestätigen. die Dateien warten dann auf diesem PC.

windows.folders.estvalues = { $segments } · { $days } · { $thoughts }

windows.folders.facetheading = Facette (optional)

windows.folders.facethelpactive = neue Segmente aus diesem Ordner werden { $facet } zugeordnet.

windows.folders.facethelpnone = wähle eine Facette, die künftig den Segmenten aus diesem Ordner zugeordnet wird.

windows.folders.facethelpsetup = übernommene Segmente aus diesem Ordner werden { $facet } zugeordnet.

windows.folders.facetjournalupdate = aktualisiere dein Journal, um eine Facette zu wählen.

windows.folders.facetnone = keine

windows.folders.facetoffline = Facetten aus deinem Journal konnten nicht geladen werden.

windows.folders.facetunpaired = verbinde ein Journal, um eine Facette zu wählen.

windows.folders.fallbackmany = die Inhalte von { $count } Dateien konnten nicht hinzugefügt werden. deshalb wurden nur ihre Details übernommen.

windows.folders.fallbackone = der Inhalt von 1 Datei konnte nicht hinzugefügt werden. deshalb wurden nur ihre Details übernommen.

windows.folders.finishsetup = schließe die Einrichtung von { $folder } ab.

windows.folders.folderlabel = Ordner

windows.folders.frombefore = von vor heute

windows.folders.intro = wenn die Quelle eingeschaltet ist, nimmt die solstone-App Änderungen aus den gewählten Ordnern entgegen und fügt sie deinem Journal in Fünf-Minuten-Segmenten hinzu.

windows.folders.journalupdate = wartet auf eine Aktualisierung des Journals. Änderungen warten auf diesem PC.

windows.folders.kind.documents = Dokumente

windows.folders.kind.documents.desc = Dateien wie PDFs und längere Textdokumente. Änderungen werden übernommen, wenn sich der Inhalt des Dokuments eine Stunde lang nicht geändert hat.

windows.folders.kind.notes = Notizen

windows.folders.kind.notes.desc = Markdown- und Textnotizen. Änderungen werden übernommen, während du sie bearbeitest.

windows.folders.kind.other = andere Dateien (nur Namen und Details)

windows.folders.kind.other.desc = Installationsprogramme, Audio- und Videodateien und andere Dateien. übernommen werden nur Namen, Größen und Dateidetails, niemals die Dateiinhalte.

windows.folders.kind.photos = Fotos

windows.folders.kind.photos.desc = Fotos und andere Bilder.

windows.folders.kind.screenshots = Bildschirmfotos

windows.folders.kind.screenshots.desc = Bildschirmfotos in diesem Ordner.

windows.folders.kind.transcripts = Transkripte

windows.folders.kind.transcripts.desc = Untertitel und gespeicherte Transkripte.

windows.folders.kindsgoingforward = Änderungen an dieser Auswahl gelten ab jetzt. was schon in deinem Journal ist, bleibt dort.

windows.folders.many = { $count } Ordner

windows.folders.missing = { $folder } ist nicht mehr auf diesem PC.

windows.folders.needattentionmany = { $count } Ordner brauchen Aufmerksamkeit

windows.folders.norepeat = Elemente, die schon in deinem Journal sind, werden nicht erneut übernommen.

windows.folders.nothinguntilconfirm = aus diesem Ordner wird erst etwas übernommen, wenn du bestätigst.

windows.folders.off = dieser Ordner ist ausgeschaltet. was schon in deinem Journal ist, bleibt dort.

windows.folders.oneintro = wenn die Quelle eingeschaltet ist, nimmt die solstone-App Änderungen aus { $folder } entgegen und fügt sie deinem Journal in Fünf-Minuten-Segmenten hinzu.

windows.folders.openfolder = { $folder } öffnen

windows.folders.otheroff = nur die gewählten Typen werden übernommen. wenn dein Journal eine dieser Dateien nicht lesen kann, erhält es trotzdem ihre Details.

windows.folders.otheron = wenn die Option "andere Dateien" eingeschaltet ist, werden Dateien der ausgeschalteten Typen und Dateien über 64 MB nur mit Namen und Details übernommen.

windows.folders.overlapbody = Dateien, die sich an beiden Orten befinden, können doppelt in dein Journal gelangen. du kannst einen anderen Ordner wählen oder diesen trotzdem verwenden.

windows.folders.overlapchoose = anderen Ordner wählen

windows.folders.overlapoverride = diesen Ordner trotzdem verwenden

windows.folders.pausedcomputer = Änderungen warten auf diesem PC.

windows.folders.pausedfolder = du hast den Abgleich für diesen Ordner pausiert. Änderungen warten auf diesem PC, bis du den Abgleich fortsetzt.

windows.folders.pauselabel = Abgleich pausieren

windows.folders.pickertitle = Ordner wählen

windows.folders.preview = Vorschau

windows.folders.previewboth = { $content } · { $meta }

windows.folders.previewcontentone = 1 Datei mit Inhalt ({ $size })

windows.folders.previewcontentonly = { $content } Dateien mit Inhalt ({ $size })

windows.folders.previewcount = { $count } Elemente

windows.folders.previewcountone = 1 Element

windows.folders.previewfailed = dieser Ordner konnte nicht gelesen werden, um seinen Inhalt zu zählen.

windows.folders.previewmetaone = 1 andere Datei (nur Details)

windows.folders.previewmetaonly = { $meta } andere Dateien (nur Details)

windows.folders.previewspan = { $count } Elemente · { $start } bis { $end }

windows.folders.previewspanone = 1 Element · { $start } bis { $end }

windows.folders.previewzero = 0 vorhandene Elemente ausgewählt

windows.folders.refused = die solstone-App kann diesen Ordner nicht öffnen. wähle einen anderen Ordner.

windows.folders.remove = Ordner entfernen

windows.folders.removebody = aus diesem Ordner gelangt nichts mehr in dein Journal. was schon in deinem Journal ist, bleibt dort, und in { $folder } ändert sich nichts.

windows.folders.removeheading = { $folder } aus der solstone-App entfernen?

windows.folders.resumelabel = Abgleich fortsetzen

windows.folders.scopenote = Unterordner sind inbegriffen. Downloads werden erst nach Abschluss berücksichtigt. versteckte Dateien werden übersprungen.

windows.folders.spanall = alles

windows.folders.spannothing = nichts von vor heute

windows.folders.spansixmonths = die letzten 6 Monate

windows.folders.spanthirty = die letzten 30 Tage

windows.folders.spanyear = das letzte Jahr

windows.folders.startfromtoday = ab heute beginnen

windows.folders.stays = was schon in deinem Journal ist, bleibt dort, wenn du eine Datei aus dem Ordner löschst, pausierst oder die Quelle ausschaltest.

windows.folders.tiletitle = Ordner

windows.folders.two = { $first }, { $second }

windows.folders.unpaired = Änderungen warten auf diesem PC, bis du ein Journal verbindest.

windows.folders.unreadable = { $folder } kann nicht gelesen werden.

windows.folders.whatcomesin = was übernommen wird

windows.home.addmoresub = dieser PC, Journal, Importe

windows.home.discoverynotnow = nicht jetzt

windows.home.discoveryobsidianheading = auf diesem PC gefunden: Obsidian

windows.home.discoveryobsidianmany = { $count ->
    [one] { $display } Obsidian-Vault auf diesem PC gefunden.
   *[other] { $display } Obsidian-Vaults auf diesem PC gefunden.
}

windows.home.discoveryobsidianone = schalte Obsidian ein, um Notizen aus { $vault } in dein Journal zu bringen.

windows.home.discoveryturnon = einschalten

windows.import.allhistory = der gesamte Importverlauf in deinem Journal

windows.import.cancelaction = abbrechen

windows.import.cancelactiona11y = { $name } abbrechen

windows.import.errorchecksum = die Datei ist nicht unversehrt angekommen. versuche, sie erneut zu senden.

windows.import.errorexpired = dieser unvollständige Import ist in deinem Journal nicht mehr offen. versuche es erneut, um von vorn zu beginnen.

windows.import.errornospace = am Speicherort deines Journals ist für diese Datei zu wenig Platz oder es warten dort zu viele unvollständige Importe. gib Speicherplatz frei oder schließe andere Importe ab. versuche es dann erneut.

windows.import.errorunreadable = die wartende Kopie auf diesem PC konnte nicht mehr gelesen werden. entferne sie und wähle die Datei erneut aus.

windows.import.expiredword = abgelaufen

windows.import.holdoffline = wartet, bis dein Journal wieder verbunden ist.

windows.import.intro = fügt jede Datei hinzu, die du hier wählst oder ins Fenster ziehst. dein Journal erkennt den Dateityp.

windows.import.morehelper = Anleitungen, Optionen und der Importverlauf in deinem Journal

windows.import.readytoreviewword = bereit zum Prüfen

windows.import.recenta11y = { $name }, hat dein Journal erreicht, { $relative }. in deinem Journal öffnen.

windows.import.recentmeta = hat dein Journal erreicht · { $relative }

windows.import.removereadybody = das entfernt die Kopie auf diesem Gerät. die wartende Kopie in deinem Journal bleibt dort, bis du sie verwirfst oder sie abläuft.

windows.import.reviewaction = in deinem Journal prüfen

windows.import.reviewactiona11y = { $name } in deinem Journal prüfen

windows.import.reviewdetail = in deinem Journal gespeichert. Vorschau anzeigen und bestätigen, um zu starten.

windows.import.reviewdetailbody = in deinem Journal gespeichert. prüfe innerhalb einer Stunde, bevor dein Journal die wartende Kopie entfernt.

windows.import.reviewexpired = die wartende Kopie in deinem Journal ist abgelaufen. die Datei ist noch auf diesem Gerät.

windows.import.rowchecking = die vollständige Datei wird geprüft

windows.import.rowpaused = bei { $sent } von { $total } pausiert. sobald es möglich ist, geht es hier weiter.

windows.import.rowprogress = { $sent } von { $total } ({ $percent } %)

windows.import.rowsending = wird an dein Journal gesendet…

windows.import.sectionreview = wartet auf deine Prüfung

windows.import.sendagainaction = erneut zum Prüfen senden

windows.import.sendagainactiona11y = { $name } erneut zum Prüfen senden

windows.import.stageddays = { $count ->
    [one] { $display } Tag steht in deinem Journal zur Prüfung bereit.
   *[other] { $display } Tage stehen in deinem Journal zur Prüfung bereit.
}

windows.import.stagedfile = { $file } steht in deinem Journal zur Prüfung bereit.

windows.import.stagedthoughts = { $count ->
    [one] { $display } Gedanke steht in deinem Journal zur Prüfung bereit.
   *[other] { $display } Gedanken stehen in deinem Journal zur Prüfung bereit.
}

windows.import.stagedthoughtsdays = { $thoughts ->
    [one] { $thoughtsDisplay } Gedanke aus { $days ->
        [one] { $daysDisplay } Tag
       *[other] { $daysDisplay } Tagen
    } steht in deinem Journal zur Prüfung bereit.
   *[other] { $thoughtsDisplay } Gedanken aus { $days ->
        [one] { $daysDisplay } Tag
       *[other] { $daysDisplay } Tagen
    } stehen in deinem Journal zur Prüfung bereit.
}

windows.import.statusattentionheadline = Importe brauchen deine Aufmerksamkeit

windows.import.statusattentionsub = öffne den Import, um zu sehen, warum.

windows.import.statusreviewheadline = { $count ->
        [one] { $display } Import bereit zum Prüfen
       *[other] { $display } Importe bereit zum Prüfen
    }

windows.import.statusreviewsub = öffne den Import, um zu prüfen und zu starten.

windows.import.tilea11y = Import, { $state }. { $sub }.

windows.import.tilechecking = Datei wird geprüft

windows.import.tilereadycount = { $display } bereit in deinem Journal

windows.import.tilesendingbytes = { $sent } von { $total }

windows.import.tilesendingcount = { $count ->
        [one] { $display } Datei
       *[other] { $display } Dateien
    }

windows.import.tilewaitingjournal = wartet auf dein Journal

windows.logs.availablelogsareshownbelowcheckthe = verfügbare Protokolle werden unten angezeigt. prüfe die Notizen auf Lücken, bevor du eine Kopie speicherst.

windows.logs.copysaved = Kopie gespeichert.

windows.logs.couldntreadthelogfilestry = die Protokolldateien konnten nicht gelesen werden. versuch es noch einmal.

windows.logs.nologfilesareavailableyettry = es sind noch keine Protokolldateien verfügbar. versuch es noch einmal, nachdem du die App benutzt hast.

windows.logs.norecentlogsareavailableyettry = es sind noch keine aktuellen Protokolle verfügbar. versuch es noch einmal, nachdem du die App benutzt hast.

windows.logs.readthelogsbelowthenchoosewhether = lies die Protokolle unten, und wähle dann, ob du eine Kopie speicherst.

windows.logs.textcontent = lies die aktuellen Protokolle der solstone-App, bevor du eine Kopie für einen Supportbericht speicherst. von hier wird nichts gesendet.

windows.logs.textcontent2 = aktuelle Protokolle lesen

windows.logs.textcontent3 = Protokolle werden gelesen…

windows.logs.textcontent4 = die Protokolle konnten nicht gelesen werden. versuch es noch einmal.

windows.logs.textcontent5 = die Kopie konnte nicht gespeichert werden. versuch, in einem anderen Ordner zu speichern.

windows.notice.everythingsavedonthispcisgoing = alles, was auf diesem PC gespeichert ist, geht jetzt in dein Journal.

windows.notice.everythingyouturnedonisgoinginto = alles, was du eingeschaltet hast, geht wieder in dein Journal.

windows.notice.intakeisrunningagain = Annahme läuft wieder

windows.notice.intakeranintoaproblem = bei der Annahme gab es ein Problem

windows.notice.itsgoingintoyourjournalagain = es geht wieder in dein Journal.

windows.notice.solstoneisstilloneverythingissaved = solstone ist noch an. alles ist auf diesem PC gespeichert und geht in dein Journal, sobald es wieder erreichbar ist.

windows.notice.theisback = { $value } ist wieder da

windows.notice.theneedsyourpermission = { $value } braucht deine Berechtigung

windows.notice.thesolstoneiconinthetaskbarsays = das solstone-Symbol in der Taskleiste sagt, was nicht stimmt.

windows.notice.windowsprivacysettingsareblockingitturn = die Windows-Datenschutzeinstellungen blockieren den Zugriff. erlaube Desktop-Apps den Zugriff auf { $value }, dann geht es wieder in dein Journal.

windows.notice.yourjournalisbackinreach = dein Journal ist wieder erreichbar

windows.notice.yourjournalisoutofreach = dein Journal ist nicht erreichbar

windows.obsidian.chooseobsidianvault = deinen Obsidian-Vault wählen

windows.obsidian.vault = Vault

windows.obsidian.warning = dein Journal hat bereits einen Vault namens { $vault } von einem anderen Gerät. wenn du fortfährst, gehen Änderungen von beiden Geräten in dein Journal.

windows.obsidian.warningdate = dein Journal hat bereits einen Vault namens { $vault } von einem anderen Gerät, zuletzt aktualisiert am { $date }. wenn du fortfährst, gehen Änderungen von beiden Geräten in dein Journal.

windows.obsidian.warningdevice = dein Journal hat bereits einen Vault namens { $vault } von { $device }. wenn du fortfährst, gehen Änderungen von beiden Geräten in dein Journal.

windows.obsidian.warningdevicedate = dein Journal hat bereits einen Vault namens { $vault } von { $device }, zuletzt aktualisiert am { $date }. wenn du fortfährst, gehen Änderungen von beiden Geräten in dein Journal.

windows.pill.held = die mark bestätigen

windows.pill.offline = offline

windows.pill.refused = erneut koppeln

windows.pill.syncpaused = Abgleich pausiert

windows.quantity.hours = { $count ->
        [one] { $display } Stunde
       *[other] { $display } Stunden
    }

windows.quantity.items = { $count ->
        [one] { $display } Element
       *[other] { $display } Elemente
    }

windows.quantity.minutes = { $count ->
        [one] { $display } Minute
       *[other] { $display } Minuten
    }

windows.quantity.notes = { $count ->
        [one] { $display } Notiz
       *[other] { $display } Notizen
    }

windows.quantity.pages = { $count ->
        [one] { $display } Seite
       *[other] { $display } Seiten
    }

windows.quantity.screenshots = { $count ->
        [one] { $display } Bildschirmfoto
       *[other] { $display } Bildschirmfotos
    }

windows.screenshots.bringcount = { $count ->
    [one] { $display } Bildschirmfoto übernehmen
   *[other] { $display } Bildschirmfotos übernehmen
}

windows.screenshots.cantcount = { $count ->
    [one] { $display } Bildschirmfoto kann nicht übernommen werden und bleibt im Ordner.
   *[other] { $display } Bildschirmfotos können nicht übernommen werden und bleiben im Ordner.
}

windows.screenshots.unreadablecount = { $count ->
        [one] { $display } Bildschirmfoto konnte nicht gelesen werden.
       *[other] { $display } Bildschirmfotos konnten nicht gelesen werden.
    }

windows.share.close = schließen

windows.share.image = geteiltes Bild

windows.share.many = diese in dein Journal bringen?

windows.share.one = dieses in dein Journal bringen?

windows.share.text = geteilter Text

windows.share.uncertain = prüfe den Import in der solstone-App, um zu sehen, was gespeichert wurde, bevor du erneut teilst.

windows.share.unsupported = teile Text, ein Bild oder eine Datei.

windows.sharedsources.also = auch auf

windows.sharedsources.labelage = { $label } · { $relative }

windows.sharedsources.labelstate = { $label } · { $state }

windows.sharedsources.labelstateage = { $label } · { $state } · { $relative }

windows.sharedsources.many = von { $count } anderen Geräten

windows.sharedsources.one = von einem anderen Gerät

windows.sharedsources.stateage = { $state } · { $relative }

windows.socialjoin.checking = wird geprüft…

windows.socialjoin.discardinvite = Einladung verwerfen

windows.socialjoin.needsupdatebody = diese Einladung braucht eine neuere Version deines Journals, die Teilen unterstützt. die Einladung bleibt auf diesem Gerät gespeichert, damit sie nicht erneut gesendet werden muss. sobald dein Journal aktualisiert ist, versuch es noch einmal.

windows.socialjoin.needsupdatetitle = dein Journal kann diese Einladung noch nicht öffnen

windows.socialjoin.notreadybody = dein Journal wird gerade noch eingerichtet oder wiederhergestellt. die Einladung bleibt auf diesem Gerät gespeichert, damit sie nicht erneut gesendet werden muss. schließ das in deinem Journal ab und versuch es dann noch einmal.

windows.socialjoin.notreadytitle = dein Journal ist noch nicht bereit

windows.socialjoin.openyourjournal = dein Journal öffnen

windows.socialjoin.stillneedsupdate = gerade eben geprüft. dein Journal kann diese Einladung immer noch nicht öffnen.

windows.socialjoin.stillnotready = gerade eben geprüft. dein Journal wird immer noch eingerichtet oder wiederhergestellt.

windows.socialjoin.unreachable = dein Journal konnte gerade nicht geprüft werden. die Einladung bleibt auf diesem Gerät gespeichert. versuch es in einem Moment noch einmal.

windows.time.checkedday = { $count ->
        [one] vor { $display } Tag geprüft
       *[other] vor { $display } Tagen geprüft
    }

windows.time.checkedhour = { $count ->
        [one] vor { $display } Stunde geprüft
       *[other] vor { $display } Stunden geprüft
    }

windows.time.checkedminute = { $count ->
        [one] vor { $display } Minute geprüft
       *[other] vor { $display } Minuten geprüft
    }

windows.time.nextsave = in { $minutes }:{ $seconds }

windows.time.takenhours = { $count ->
        [one] vor { $display } Stunde
       *[other] vor { $display } Stunden
    }

windows.tray.checkforupdates = nach Aktualisierungen suchen…

windows.tray.lessthanaminute = weniger als eine Minute

windows.tray.needsarestart = braucht einen Neustart

windows.tray.onbut = an, aber { $needs }

windows.tray.onconnectedtoyourjournal = an, verbunden mit deinem Journal

windows.tray.onnotconnectedtoajournal = an, nicht verbunden mit einem Journal

windows.tray.onsavedonthispc = an, auf diesem PC gespeichert

windows.tray.solstonewaitingforyoutoconfirmyour = solstone · wartet darauf, dass du die mark deines Journals bestätigst

windows.tray.starting = wird gestartet…

windows.tray.storagefaultforowner = auf diesem PC kann nicht gespeichert werden

windows.tray.text = { $tooltip } { $notice }

windows.tray.theneedspermissioninwindowssettings = in den Windows-Einstellungen fehlt eine Berechtigung: { $value }

windows.tray.thestoppedgoingintoyourjournal = { $value } hat aufgehört, in dein Journal zu gehen

windows.tray.unknownjournalseenat = unbekanntes Journal bei { $name } gesehen

windows.tray.unknownjournalseenthroughtherelay = unbekanntes Journal über das Relay erkannt

windows.tray.updateavailable = Aktualisierung verfügbar

windows.tray.updatecheckfailed = die Suche nach Aktualisierungen ist fehlgeschlagen

windows.tray.updateready = Aktualisierung bereit · wird beim Beenden und Öffnen installiert

windows.ui.accesswasdenied = Zugriff wurde abgelehnt.

windows.ui.accesswasdeniedcheckwindowspermissionsfor = Zugriff wurde abgelehnt. prüfe die Windows-Berechtigungen für diese Quelle, dann versuch es noch einmal.

windows.ui.activex474d1b75 = aktiv:

windows.ui.activex68f50a9b = { $leading }· aktiv

windows.ui.activex96879611 = aktiv

windows.ui.activity = Desktop-Aktivität

windows.ui.activityisstillon = Desktop-Aktivität ist noch an.

windows.ui.addappnameswindowtitlesandpage = füge deinem Journal App-Namen, Fenstertitel und Seitenadressen hinzu. auch ob du aktiv oder im Leerlauf bist oder dieser PC gesperrt ist, kommt in dein Journal. die Option ist an, solange die Bildschirmquelle an ist, und pausiert mit ihr. Seitenadressen enthalten die Website und den Pfad, ohne den Teil nach ? oder #.

windows.ui.addmore = mehr hinzufügen

windows.ui.addspdfsaudioimagesandtextyouchoosehereordropont = wähle Dateien, um sie in dein Journal zu bringen, oder lege sie auf dieses Fenster ab.

windows.ui.addthesolstoneextension = füge die solstone-Erweiterung hinzu.

windows.ui.addto = zu { $value } hinzufügen

windows.ui.aglobalshortcuttopauseandresume = ein globales Tastaturkürzel, um die Annahme von überall zu pausieren und fortzusetzen.

windows.ui.allcaughtup = alles auf dem neuesten Stand

windows.ui.allofit = alles davon

windows.ui.allsourceson = alle Quellen an

windows.ui.alouderinputforquietmicrophoneschanges = mehr Eingangslautstärke für leise Mikrofone. Änderungen gelten sofort. eine höhere Verstärkung kann in einem ruhigen Raum mehr Hintergrundgeräusche aufnehmen.

windows.ui.alreadyonhome = schon auf Start

windows.ui.anewlinkfromyourjournalcanbepastedhere = hier kannst du einen neuen Link aus deinem Journal einfügen.

windows.ui.anotherpairinglinkcouldnotbeadded = ein weiterer Kopplungslink konnte nicht hinzugefügt werden.

windows.ui.april = April

windows.ui.arg0 = { $leading }· { $arg0 }

windows.ui.arg0arg1 = { $arg0 }
    { $arg1 }

windows.ui.arg0arg1arg2 = { $arg0 } { $arg1 }, { $arg2 }

windows.ui.arg0bytes = { $arg0 } Byte

windows.ui.arg0gb = { $arg0 } GB

windows.ui.arg0kb = { $arg0 } KB

windows.ui.arg0kbx75b11ba1 = { $arg0 } KB

windows.ui.arg0mb = { $arg0 } MB

windows.ui.arg0mbxff882f00 = { $arg0 } MB

windows.ui.arg0minago = vor { $arg0 } min

windows.ui.arg0needsattention = { $arg0 } braucht Aufmerksamkeit

windows.ui.arg0ofarg1inyourjournal = { $arg0 } von { $arg1 } in deinem Journal

windows.ui.arg0tb = { $arg0 } TB

windows.ui.arg0x211b8ba1 = { $arg0 } %

windows.ui.ascreenshotalreadyinyourjournalstaysthereifyoude = ein Bildschirmfoto, das schon in deinem Journal ist, bleibt dort, wenn du es aus dem Ordner löschst.

windows.ui.ascreenshotthatsonlycopiedtotheclipboardisntsave = ein Bildschirmfoto, das du nur in die Zwischenablage kopierst, wird nicht gespeichert und daher nicht übernommen.

windows.ui.asegmentisa5minutelocal = ein Segment ist ein lokales 5-Minuten-Bündel, das hier bleibt, bis dein Journal es empfängt.

windows.ui.attentionneeded = Aufmerksamkeit nötig

windows.ui.audio = Audio

windows.ui.august = August

windows.ui.automaticchecksareoff = automatische Prüfungen sind aus

windows.ui.automaticchecksareon = automatische Prüfungen sind an

windows.ui.awindowthatclosesormovescan = ein Fenster, das sich schließt oder bewegt, kann bis zu einem Bildschirmbild lang erscheinen, bevor der Ausschluss gilt.

windows.ui.backgrounddatauserestricted = Datennutzung im Hintergrund ist eingeschränkt

windows.ui.browsers = Browser

windows.ui.browserstateunavailable = der Browserstatus ist gerade nicht verfügbar. versuch es gleich noch einmal.

windows.ui.change = ändern

windows.ui.checkedjustnow = gerade eben geprüft

windows.ui.checkforupdates = nach Aktualisierungen suchen

windows.ui.checking = wird geprüft…

windows.ui.checkingforupdates = wird nach Aktualisierungen gesucht…

windows.ui.checkingword = wird geprüft…

windows.ui.checkingyourjournal = dein Journal wird geprüft.

windows.ui.chooseafolder = wähle einen Ordner.

windows.ui.chooseafolderxdbec742d = Ordner wählen…

windows.ui.chooseanapptoexclude = App zum Ausschließen wählen

windows.ui.choosearunningapp = laufende App wählen…

windows.ui.choosefiles = Dateien wählen…

windows.ui.choosefolder = Ordner wählen

windows.ui.choosehowfarbacktostartthenbringthemin = wähle, wie weit du zurückgehen willst, und übernimm dann die Bildschirmfotos.

windows.ui.choosethefolderyourscreenshotssaveto = den Ordner wählen, in dem deine Bildschirmfotos gespeichert werden

windows.ui.choosewhatstaysoutofyourjournal = wähle, was außerhalb deines Journals bleibt. Änderungen gelten sofort.

windows.ui.claimednotverified = angegeben, nicht überprüft

windows.ui.clickthenpressyourshortcut = klicke, dann drücke dein Tastaturkürzel

windows.ui.closenavigation = Navigation schließen

windows.ui.computersound = Computerton

windows.ui.computersoundlevel = Lautstärke des Computertons

windows.ui.confirmthemark = die mark bestätigen

windows.ui.confirmyourjournalsmarktoopen = die mark deines Journals bestätigen, um es zu öffnen

windows.ui.connectajournal = Journal verbinden

windows.ui.connected = verbunden

windows.ui.connectedto = verbunden mit { $value }

windows.ui.connecting = wird verbunden…

windows.ui.connectingx3d6df245 = wird verbunden

windows.ui.connection = Verbindung

windows.ui.connecttoyourjournal = mit deinem Journal verbinden

windows.ui.connectyourjournal = dein Journal verbinden

windows.ui.continuethisconnection = mit dieser Verbindung fortfahren

windows.ui.copied = kopiert

windows.ui.copythefulllinkfromyourchatandopenitagain = kopiere den vollständigen Link aus deinem Chat und öffne ihn erneut.

windows.ui.couldnotpausetryagain = das Pausieren ist nicht gelungen. versuch es noch einmal.

windows.ui.couldnotresumetryagain = das Fortsetzen ist nicht gelungen. versuch es noch einmal.

windows.ui.couldnotsavethischoiceitmay = diese Auswahl konnte nicht gespeichert werden. sie kann sich nach einem Neustart ändern. versuch es noch einmal.

windows.ui.couldnotsavethisdismissaltryagain = dieses Verwerfen konnte nicht gespeichert werden. versuch es noch einmal.

windows.ui.couldnotsaveturningthisoffitisoffnowbutmayturnon = das Ausschalten ließ sich nicht speichern. es ist jetzt aus, kann aber nach einem Neustart wieder an sein. versuch es erneut.

windows.ui.couldnotsaveturningthisonitstaysofftryagain = das Einschalten ließ sich nicht speichern. es bleibt aus. versuch es erneut.

windows.ui.couldnotsaveyoursetupprogresstry = der Fortschritt der Ersteinrichtung ließ sich nicht speichern. versuch es erneut.

windows.ui.couldnotupdatestartatlogin = Start beim Anmelden ließ sich nicht ändern

windows.ui.couldntcheckforupdates = nach Aktualisierungen konnte nicht gesucht werden

windows.ui.couldntcheckforupdatessolstonewas = nach Aktualisierungen konnte nicht gesucht werden. solstone { $v } wurde früher gefunden

windows.ui.couldntcountyourscreenshots = deine Bildschirmfotos konnten nicht gezählt werden.

windows.ui.couldntdownloadsolstone = solstone { $value } konnte nicht heruntergeladen werden

windows.ui.couldntdownloadupdate = Download der Aktualisierung fehlgeschlagen

windows.ui.couldntfindascreenshotsfolderonthispcchoosethefo = ein Screenshots-Ordner auf diesem PC wurde nicht gefunden. wähle den Ordner, in dem deine Bildschirmfotos gespeichert werden.

windows.ui.couldntfinishdiscardingwhatsleft = das Verwerfen ließ sich nicht abschließen. was übrig ist, bleibt auf diesem PC.

windows.ui.couldntinstallupdate = Installation der Aktualisierung fehlgeschlagen

windows.ui.couldntloadthesolstoneapps = der Status der solstone-App ließ sich gerade eben nicht laden.

windows.ui.couldntopenthestorepagein = die Store-Seite in { $value } konnte nicht geöffnet werden. versuch es gleich noch einmal.

windows.ui.couldntopenyourjournal = dein Journal ließ sich nicht öffnen.

windows.ui.couldntopenyourjournaltryagain = dein Journal ließ sich nicht öffnen. versuch es noch einmal.

windows.ui.couldntreachyourjournaloveryour = dein Journal war über dein privates Netzwerk nicht erreichbar. verbinde dich mit demselben WLAN wie dein Journal und versuch es erneut mit einem neuen Kopplungslink aus deinem Journal.

windows.ui.couldntreadimportsonthisdevicenothinghasbeenremo = die Importe auf diesem PC konnten nicht gelesen werden. nichts wurde entfernt.

windows.ui.couldntreadyoursavedsourcechoices = deine gespeicherte Auswahl der Quellen ließ sich nicht lesen. die Quellen sind aus. wähle sie in den Einstellungen erneut aus.

windows.ui.couldntregisterthatshortcut = dieses Tastaturkürzel konnte nicht registriert werden

windows.ui.couldntremovethistryagain = dies konnte nicht entfernt werden. versuch es noch einmal.

windows.ui.couldntturntryagain = dies konnte nicht eingeschaltet werden. versuch es noch einmal.

windows.ui.couldntverifyjournalsonothing = dein Journal konnte nicht überprüft werden, deshalb ist nichts verbunden. versuch es noch einmal, oder füge einen Kopplungslink ein.

windows.ui.dayago = { $count ->
    [one] vor { $count } Tag
   *[other] vor { $count } Tagen
}

windows.ui.december = Dezember

windows.ui.desktopactivity = Desktop-Aktivität

windows.ui.devicechoice = Geräteauswahl

windows.ui.devicepriority = Gerätepriorität

windows.ui.disable = deaktivieren

windows.ui.dontstartatlogin = bei der Anmeldung nicht starten

windows.ui.downloaddeferredconnectionstatusunknown = Download zurückgestellt: Verbindungsstatus unbekannt

windows.ui.downloaddeferredmeteredconnection = Download bei getakteter Verbindung zurückgestellt

windows.ui.downloaddeferredwhileroaming = Download beim Roaming zurückgestellt

windows.ui.downloadingsolstone = solstone { $v } wird heruntergeladen

windows.ui.downloadthelatestfromsolstoneappdownloadwindows = lade die neueste Version von solstone.app/download/windows herunter

windows.ui.edgeandfirefoxsettoenglish = Edge und Firefox mit Englisch als Anzeigesprache

windows.ui.enable = aktivieren

windows.ui.enablethepauseresumeshortcut = das Tastaturkürzel für Pausieren / Fortsetzen aktivieren

windows.ui.errorword = Fehler

windows.ui.esctocancel = esc zum Abbrechen

windows.ui.everypicturesavedinarg0comesinnotonlyyourscreens = jedes in { $arg0 } gespeicherte Bild kommt in dein Journal, nicht nur deine Bildschirmfotos.

windows.ui.everythingisinyourjournal = alles ist in deinem Journal

windows.ui.exclude = ausschließen

windows.ui.exclusionactivity = Ausschlussaktivität

windows.ui.failedtoacquiresetuplock = die Ersteinrichtung ist gerade nicht verfügbar. starte die solstone-App neu und versuch es noch einmal.

windows.ui.february = Februar

windows.ui.file = Datei

windows.ui.files = Dateien

windows.ui.finishconnecting = Verbindung abschließen

windows.ui.finishconnectingtoyourjournal = Verbindung zu deinem Journal abschließen

windows.ui.finishthecurrentconnectionthentryagain = schließe die aktuelle Verbindung ab, dann versuch es noch einmal.

windows.ui.folder = Ordner

windows.ui.foundjournalpc = dein Journal auf diesem PC gefunden

windows.ui.from = von { $value }

windows.ui.frombeforetoday = vor heute

windows.ui.gettingready = wird vorbereitet…

windows.ui.gettingreadyconnectingtoyourjournal = wird vorbereitet. wird mit deinem Journal verbunden.

windows.ui.gettingthisdeviceready = dieser PC wird vorbereitet

windows.ui.globalshortcut = globales Tastaturkürzel

windows.ui.goesalongwithit = gehört dazu

windows.ui.goodafternoon = guten Tag

windows.ui.goodevening = guten Abend

windows.ui.goodmorning = guten Morgen

windows.ui.holdoneormoreofctrlalt = halte mindestens eine der Tasten Strg, Alt, Umschalt oder Win gedrückt und drücke eine weitere Taste.

windows.ui.home = Start

windows.ui.homex4e7a5cec = ‹ Start

windows.ui.hourago = { $count ->
    [one] vor { $count } Stunde
   *[other] vor { $count } Stunden
}

windows.ui.howoftentocheckforupdates = wie oft nach Aktualisierungen suchen

windows.ui.idle = im Leerlauf

windows.ui.ifyouhaventyetaddthe = wenn du es noch nicht getan hast, füge die solstone-Erweiterung einem Browser auf diesem PC hinzu. was du teilst, geht in dein Journal.

windows.ui.import = Import

windows.ui.importswaitonthisdeviceuntilyouconnectajournal = Importe warten auf diesem Gerät, bis du ein Journal verbindest.

windows.ui.importswaituntilyouconfirmyourjournalsmark = Importe warten, bis du die mark deines Journals bestätigst.

windows.ui.importswaituntilyourjournalisupdated = Importe warten, bis dein Journal aktualisiert ist.

windows.ui.inputgain = Eingangsverstärkung

windows.ui.installing = wird installiert…

windows.ui.installingsolstone = solstone { $v } wird installiert…

windows.ui.inyourjournal = hat dein Journal erreicht.

windows.ui.inyourjournalchoosepairadeviceandpastethelinkher = wähle in deinem Journal "Gerät koppeln" und füge den Link hier ein.

windows.ui.itinstallsthenexttimethesolstoneappstartsincludi = es installiert sich das nächste Mal, wenn die solstone-App startet, auch wenn du dich bei Windows anmeldest

windows.ui.itslargerthanyourjournaltakes = zu groß für dein Journal

windows.ui.january = Januar

windows.ui.journaldetails = Details des Journals

windows.ui.journallastreached = Journal zuletzt erreicht

windows.ui.journalneedsupdatebeforecantake = dein Journal braucht eine Aktualisierung, bevor es diese Notizen entgegennehmen kann. sie warten auf diesem Computer.

windows.ui.journalsync = Journalabgleich

windows.ui.journalupdateneeded = Journalaktualisierung nötig

windows.ui.journalversion = Journalversion

windows.ui.july = Juli

windows.ui.june = Juni

windows.ui.keeponwhilepausedorscreenis = bei Pause oder ausgeschalteter Bildschirmquelle anlassen

windows.ui.keepprivatewindowsoutofyourjournal = private Fenster aus dem Journal heraushalten: Edge und Firefox mit Englisch als Anzeigesprache

windows.ui.keptonthispc = bleibt auf diesem PC

windows.ui.keptonthispcnotreachingyour = bleibt auf diesem PC und kommt gerade nicht in deinem Journal an

windows.ui.label = nicht gekoppelt. koppeln, um dein Journal abzugleichen

windows.ui.lastchecked = zuletzt geprüft

windows.ui.lastreached = zuletzt erreicht

windows.ui.lasttakenin = zuletzt entgegengenommen

windows.ui.leftout = ausgelassen

windows.ui.madebysolpbc = von sol pbc gemacht.

windows.ui.march = März

windows.ui.mark = mark

windows.ui.markunavailable = mark·nicht verfügbar

windows.ui.markunavailablex5acbd11e = mark · nicht verfügbar

windows.ui.may = Mai

windows.ui.microphone = Mikrofon

windows.ui.microphonelevel = Mikrofonlautstärke

windows.ui.microphones = Mikrofone

windows.ui.minuteago = { $count ->
    [one] vor { $count } Minute
   *[other] vor { $count } Minuten
}

windows.ui.moreaboutthis = mehr dazu

windows.ui.moreimports = weitere Importe

windows.ui.movedown = { $name } nach unten verschieben

windows.ui.moveup = { $name } nach oben verschieben

windows.ui.n1passwordbitwardenandtheotherpasswordmanager = 1Password, Bitwarden und die anderen in den Einstellungen aufgeführten Passwortmanager-Apps werden ausgelassen. für Passwortmanager im Browser gilt der Ausschluss nicht. du kannst jederzeit pausieren.

windows.ui.needsattentionword = braucht Aufmerksamkeit

windows.ui.needspermission = braucht Berechtigung

windows.ui.next = weiter

windows.ui.nextsave = nächstes Speichern

windows.ui.nobrowserconnectednow = jetzt kein Browser verbunden

windows.ui.nocredentialaccess = dieser PC konnte seine gespeicherte Verbindung nicht lesen. starte die solstone-App neu und versuch es noch einmal.

windows.ui.noexclusionsactive = keine Ausschlüsse aktiv

windows.ui.noidentitypresented = keine Identität angegeben

windows.ui.noinputdevice = kein Eingabegerät

windows.ui.nokeywordsyet = noch keine Schlüsselwörter

windows.ui.nolocaljournaltoconnectto = auf diesem PC wurde kein Journal gefunden. öffne dein Journal oder füge einen Kopplungslink ein.

windows.ui.nomicrophonefound = kein Mikrofon gefunden.

windows.ui.nomicrophoneinputdevices = keine Mikrofoneingabegeräte

windows.ui.nomicrophoneisavailableconnectorenableoneinwindo = kein Mikrofon verfügbar. schließe eines an oder aktiviere es in den Windows-Soundeinstellungen. die solstone-App verwendet es dann automatisch.

windows.ui.nonedisplay = nichts

windows.ui.nootherappsrunning = keine anderen Apps laufen

windows.ui.noroommorerightnownew = gerade kein Platz für mehr. neue Seiten werden wieder entgegengenommen, sobald Platz ist.

windows.ui.noshortcutset = kein Tastaturkürzel gesetzt

windows.ui.nosoundoutputfound = keine Tonausgabe gefunden.

windows.ui.nosoundoutputisavailableconnectorenableoneinwind = keine Audioausgabe verfügbar. schließe ein Ausgabegerät an oder aktiviere es in den Windows-Soundeinstellungen. die solstone-App verwendet es dann automatisch.

windows.ui.notpresented = nicht · vorgelegt

windows.ui.notanswered = nicht beantwortet

windows.ui.notavailable = nicht verfügbar

windows.ui.notavailablerightnow = gerade nicht verfügbar.

windows.ui.notcheckedforupdatesyet = noch nicht nach Aktualisierungen gesucht

windows.ui.notgoingtoyourjournalrightnoweachonesayswhy = geht gerade nicht ins Journal. der Grund steht dabei.

windows.ui.nothingexcludedyet = noch nichts ausgeschlossen

windows.ui.nothingfrombeforetoday = nichts von vor heute

windows.ui.nothingwassavedonthisdevice = nichts wurde auf diesem Gerät gespeichert.

windows.ui.nothingyet = noch nichts

windows.ui.nothingyetxec5a8da6 = noch nichts.

windows.ui.notonthiscomputer = nicht auf diesem Computer

windows.ui.notreachingyourjournalrightnow = dein Journal gerade nicht erreichbar

windows.ui.notreported = nicht gemeldet

windows.ui.notyet = noch nicht

windows.ui.nousagedataiseversentupdate = bei der Suche nach Aktualisierungen werden signierte Aktualisierungsdateien von updates.solstone.app abgerufen, und es entstehen gewöhnliche Serverprotokolle, wie beim Besuch jeder Website. es werden keine Nutzungsdaten gesendet.

windows.ui.november = November

windows.ui.october = Oktober

windows.ui.offline = offline

windows.ui.onlywhatthesolstoneappcantellisascreenshotcomesi = es kommt nur herein, was die solstone-App als Bildschirmfoto erkennt.

windows.ui.onthesitesyouallowthesolstoneextensiontakesinthe = auf den Websites, die du erlaubst, nimmt die solstone-Erweiterung den Text und das grobe Layout der Seite entgegen, und alles davon geht in dein Journal.

windows.ui.onthisdevice = auf diesem Gerät

windows.ui.openfolder = Ordner öffnen

windows.ui.opennavigation = Navigation öffnen

windows.ui.opensettings = Einstellungen öffnen

windows.ui.opensoundsettings = Toneinstellungen öffnen

windows.ui.openwindowssettings = Windows-Einstellungen öffnen

windows.ui.otherfilesinarg0staywheretheyare = andere Dateien in { $arg0 } bleiben, wo sie sind.

windows.ui.pageaddresses = Seitenadressen

windows.ui.pageaddressesedgeandchrome = Seitenadressen (Edge und Chrome)

windows.ui.pairagain = erneut koppeln

windows.ui.pairedwith = gekoppelt mit { $value }

windows.ui.pairing = Kopplung

windows.ui.pairingcancellednothingthispchaskept = Kopplung abgebrochen. füge einen neuen Link aus deinem Journal ein, wenn du bereit bist.

windows.ui.pairingdidntgothroughgeta = die Kopplung ist nicht gelungen. hol einen neuen Kopplungs-Link aus deinem Journal und versuch es noch einmal.

windows.ui.pairinglinkfromyourjournal = Kopplungs-Link aus deinem Journal

windows.ui.pairthispctoyourjournalto = diesen PC mit deinem Journal koppeln, um es zu öffnen

windows.ui.pairtodelivertoyourjournal = koppeln, um an dein Journal zu senden

windows.ui.pairwithyourjournalfirst = zuerst mit deinem Journal koppeln

windows.ui.partvaultcantberead = ein Teil des Vaults ist nicht lesbar. prüfe die Berechtigungen der Unterordner. der Rest geht weiter in dein Journal.

windows.ui.pausedlessthanaminuteleft = pausiert, weniger als eine Minute übrig

windows.ui.pauseduntilyouresume = pausiert bis zum Fortsetzen

windows.ui.pausedwiththerestofthesolstone = pausiert zusammen mit der übrigen solstone-App. was schon entgegengenommen wurde, wird durch die Pause nicht aufgehalten.

windows.ui.pausedword = pausiert

windows.ui.pausedxa7a9dc5b = pausiert

windows.ui.pauseresume = pausieren / fortsetzen

windows.ui.pausesallsources = pausiert alle Quellen.

windows.ui.placeholder = füge einen Kopplungs-Link aus deinem Journal ein

windows.ui.placeholder2 = ein Schlüsselwort, z. B. Banking

windows.ui.pressyourshortcut = drücke dein Tastaturkürzel…

windows.ui.previewpaused = Vorschau pausiert

windows.ui.privacy = Datenschutz

windows.ui.privatewindows = private Fenster

windows.ui.progresstext = Schritt { $stepnum } von { $totalsteps }

windows.ui.quitsolstone = solstone beenden

windows.ui.readytosetupword = bereit zum Einrichten

windows.ui.recent = zuletzt

windows.ui.relaunchtoinstall = zum Installieren neu starten

windows.ui.remove = { $value } entfernen

windows.ui.removearg0 = { $arg0 } entfernen?

windows.ui.removex7e5608ab = entfernen

windows.ui.restartintake = Annahme neu starten

windows.ui.retrying = { $value } wird erneut versucht

windows.ui.saveacopyofrecentlogs = Kopie der letzten Protokolle speichern

windows.ui.savedonthisdevicearg0 = auf diesem Gerät gespeichert: { $arg0 }

windows.ui.savingonthisdevicearg0ofarg1 = wird auf diesem Gerät gespeichert: { $arg0 } von { $arg1 }

windows.ui.screen = Bildschirm

windows.ui.screenalsoaddstheappsyouuse = die Bildschirmquelle fügt deinem Journal auch die Namen der Apps hinzu, die du nutzt, dazu Fenstertitel und Seitenadressen. das kannst du in den Einstellungen ausschalten.

windows.ui.screenarg0computersoundarg1micarg2desktopactivit = Bildschirm: { $arg0 } · Computerton: { $arg1 } · Mikrofon: { $arg2 } · Desktop-Aktivität: { $arg3 }

windows.ui.screenpreview = Bildschirmvorschau

windows.ui.screenshots = Bildschirmfotos

windows.ui.screenshotsalreadyinyourjournalarentbroughtinaga = Bildschirmfotos im Journal werden nicht erneut übernommen.

windows.ui.screenshotsyoutakewhileitspauseddontcomein = Bildschirmfotos aus der Pause kommen nicht ins Journal.

windows.ui.segmentsthathavenotreachedyourjournal = Segmente, die dein Journal noch nicht erreicht haben, bleiben auf diesem PC, bis dein Journal den Erhalt bestätigt oder du ein zurückgehaltenes Element in den technischen Details löschst.

windows.ui.selecteddevice = ausgewähltes Gerät

windows.ui.sendingtoyourjournal = wird an dein Journal gesendet.

windows.ui.sendingword = wird gesendet

windows.ui.september = September

windows.ui.set = festlegen

windows.ui.settingupword = wird eingerichtet

windows.ui.setupconnectionchanged = die Verbindung hat sich während der Ersteinrichtung geändert. beginne erneut von deinem Journal aus.

windows.ui.setupisbusytryagainina = die Einrichtung läuft gerade. versuch es gleich noch einmal.

windows.ui.setupprogresscouldnotbesaved = der Fortschritt der Ersteinrichtung konnte auf diesem PC nicht gespeichert werden. prüfe den freien Speicherplatz und versuch es noch einmal.

windows.ui.setupsequenceisunavailableinthisbuild = die geführte Ersteinrichtung ist in dieser Version der solstone-App nicht verfügbar. verbinde dich stattdessen über dein Journal.

windows.ui.setupunavailable = die Ersteinrichtung ist gerade nicht verfügbar. starte die solstone-App neu und versuch es noch einmal.

windows.ui.sharesoundfromthiscomputer = Ton von diesem PC teilen

windows.ui.shareyourscreen = deinen Bildschirm teilen

windows.ui.shortcut = Tastaturkürzel

windows.ui.shortcutsetbutturnedoff = Tastaturkürzel festgelegt, aber ausgeschaltet

windows.ui.skip = überspringen

windows.ui.sofar = bisher

windows.ui.solstoneappcantreadvault = die solstone-App kann diesen Vault nicht lesen. prüfe, ob sein Ordner da ist und ob das Laufwerk, auf dem er liegt, verbunden ist. in deinem Journal ändert sich nichts, solange er außer Reichweite ist.

windows.ui.solstoneappcouldntsaveits = die solstone-App konnte den Fortschritt für diesen Vault nicht speichern. prüfe, ob auf diesem Computer noch Speicherplatz frei ist.

windows.ui.solstoneappdidntfindvault = die solstone-App hat auf diesem Computer keinen Vault gefunden. wähl stattdessen seinen Ordner.

windows.ui.solstoneapptakesnotesonevault = die solstone-App nimmt die Notizen in einem Vault auf diesem Computer entgegen. alle gehen in dein Journal, danach jede, sobald sie sich ändert. dein Vault bleibt, wie er ist.

windows.ui.solstonearg0installsthenexttimethesolstoneappsta = solstone { $arg0 } wird installiert, wenn die solstone-App das nächste Mal startet, auch dann, wenn du dich bei Windows anmeldest

windows.ui.solstoneisavailable = solstone { $v } ist verfügbar

windows.ui.solstoneisreadytoinstall = solstone { $v } ist bereit zum Installieren

windows.ui.solstonereadyinstall = solstone ist bereit zum Installieren

windows.ui.somenotescouldntgointo = einige Notizen konnten nicht in dein Journal übernommen werden. die solstone-App versucht es beim nächsten Start erneut.

windows.ui.somethingansweredpcatisnt = etwas hat diesem PC unter { $value } geantwortet, und es ist nicht das Journal, mit dem dieser PC gekoppelt ist. das kann ein anderes Gerät sein, das diese Adresse jetzt nutzt, oder dein Journal, falls seine Identität zurückgesetzt wurde. wenn die mark unter "was geantwortet hat" mit der übereinstimmt, die dein Journal jetzt zeigt, kopple diesen PC erneut.

windows.ui.somethingansweredpcthroughrelayisn = etwas hat diesem PC über das Relay geantwortet, und es ist nicht das Journal, mit dem dieser PC gekoppelt ist. das ist weniger sicher als eine direkte Verbindung. wenn die mark unter "was geantwortet hat" mit der übereinstimmt, die dein Journal jetzt zeigt, kopple diesen PC erneut; kopple ihn sonst nicht damit.

windows.ui.somethingotherthanyourjournalansweredcompare = etwas hat statt deines Journals geantwortet

windows.ui.somethingyouwereaddingdidntfinishsavingadditagai = etwas wurde nicht ganz gespeichert. füge es erneut hinzu.

windows.ui.sourcesetupisunfinished = schließe die Ersteinrichtung deiner Quellen ab und versuch es dann noch einmal.

windows.ui.startfromtoday = ab heute starten

windows.ui.state = Zustand

windows.ui.status = Status

windows.ui.storage = Speicher

windows.ui.storagelocation = Speicherort

windows.ui.storeappsallappsfromthemicrosoft = Store-Apps (alle). Apps aus dem Microsoft Store haben einen gemeinsamen Eintrag. wenn du ihn ausschließt, sind alle diese Apps ausgeschlossen

windows.ui.storedlocally = { $value } lokal gespeichert

windows.ui.storedonthispc = auf diesem PC gespeichert

windows.ui.sync = Abgleich

windows.ui.text = { $name }. { $value2 }

windows.ui.text3 = { $name }, { $name2 } · { $value3 } { $value4 }

windows.ui.text6 = { $status }: { $reason }

windows.ui.textcontent = ein weiterer Kopplungs-Link ist angekommen: verwende ihn oder verwirf ihn.

windows.ui.textcontent2 = wird gekoppelt…

windows.ui.textcontent4 = Tastaturkürzel entfernen

windows.ui.textcontent5 = { $level }×

windows.ui.textfilestxt = Textdateien (*.txt)

windows.ui.thatcomboisinusebyanother = dieses Tastaturkürzel wird von einer anderen App genutzt. wähl ein anderes.

windows.ui.thatdidnotfinish = das konnte nicht abgeschlossen werden

windows.ui.thatfolderisntobsidianvault = dieser Ordner ist kein Obsidian-Vault, also wurde nichts gesendet.

windows.ui.thatfoldersnamecant = der Name dieses Ordners kann in deinem Journal nicht der Name eines Vaults sein. benenne den Ordner um und versuch es noch einmal.

windows.ui.thatpairinglinkisntonethe = dieser Kopplungs-Link ist keiner, den die solstone-App lesen kann. hol einen neuen Kopplungs-Link aus deinem Journal und versuch es noch einmal.

windows.ui.thearg0folderisntonthispcanymore = der Ordner { $arg0 } ist nicht mehr auf diesem PC.

windows.ui.thecopyisalreadygonesothisonlyclearsitfromhere = die Kopie ist schon weg, also wird sie nur von hier entfernt.

windows.ui.thecopyonthisdeviceismissing = die Kopie auf diesem Gerät fehlt

windows.ui.thedownloaddidnotfinish = { $leading }· der Download wurde nicht abgeschlossen

windows.ui.thelast30days = die letzten 30 Tage

windows.ui.thelast6months = die letzten 6 Monate

windows.ui.thelastcheckforupdatesfailed = { $leading }· die letzte Prüfung auf Aktualisierungen ist nicht gelungen

windows.ui.thelastyear = das letzte Jahr

windows.ui.thepairingwindowclosedgetanew = das Kopplungsfenster wurde geschlossen. hol einen neuen Kopplungs-Link aus deinem Journal und versuch es dann noch einmal.

windows.ui.thereisntenoughroomonthisdevice = auf diesem Gerät ist nicht genug Platz

windows.ui.theserulesareactivenowbutcouldn = diese Regeln sind jetzt aktiv, konnten aber nicht gespeichert werden und überstehen einen Neustart daher vielleicht nicht.

windows.ui.thesolstoneappusesonemicrophoneat = die solstone-App nutzt jeweils nur ein Mikrofon. leg fest, welches, und wie stark du es verstärkst.

windows.ui.thetopenabledmicrophoneisuseduse = es wird das erste eingeschaltete Mikrofon in der Liste genutzt. ändere die Reihenfolge mit ↑ ↓. ist eines nicht verfügbar, nutzt die solstone-App das nächste.

windows.ui.theupdatecouldntbeinstalled = { $leading }· die Aktualisierung konnte nicht installiert werden

windows.ui.thisbuildcantupdateitself = dieser Build kann sich nicht selbst aktualisieren

windows.ui.thisconnectioncouldnotbesavedtry = diese Verbindung konnte nicht gespeichert werden. versuch es noch einmal, oder füge einen Kopplungs-Link aus deinem Journal ein.

windows.ui.thisconnectioncouldnotfinishtryagain = die Verbindung konnte nicht hergestellt werden. versuch es noch einmal oder füge einen neuen Kopplungs-Link aus deinem Journal ein.

windows.ui.thisconnectioncouldnotfinishtryagain2 = die Verbindung konnte nicht hergestellt werden. versuch es noch einmal.

windows.ui.thiscouldntbereadadditagain = das konnte nicht gelesen werden. füge es erneut hinzu

windows.ui.thisdevicecantconvertthisphoto = dieses Gerät kann dieses Foto nicht umwandeln

windows.ui.thisdevicecouldntopenitssaved = dieser PC konnte die gespeicherte Verbindung zu deinem Journal nicht öffnen. alles, was noch gesendet werden muss, ist weiter hier. kopple den PC erneut, um die Verbindung wiederherzustellen.

windows.ui.thisdeviceisnotpairedwithyourjournalimportswaith = dieses Gerät ist nicht mit deinem Journal gekoppelt. Importe warten hier, bis du dich mit einem Journal verbindest.

windows.ui.thisdeviceisntonanetwork = dieser PC ist nicht in einem Netzwerk. die Kopplung muss dein Journal direkt erreichen, also tritt demselben WLAN bei wie dein Journal und versuch es noch einmal. alles, was die solstone-App entgegengenommen hat, ist auf diesem PC und wird abgeglichen, sobald du wieder verbunden bist.

windows.ui.thisjournallinkisntvalid = dieser Journal-Link ist nicht gültig.

windows.ui.thislinkcouldnotbedismissedtry = dieser Link konnte nicht verworfen werden. versuch es noch einmal.

windows.ui.thislinkcouldnotbeusedtry = dieser Link konnte nicht verwendet werden. versuch es noch einmal.

windows.ui.thislistappliestoactivitytoo = diese Liste gilt auch für die Bildschirmaktivität

windows.ui.thisonlytakesamoment = das dauert nur einen Moment

windows.ui.thispc = dieser PC

windows.ui.thispccantconnecttoyour = dieser PC kann mit der gespeicherten Kopplung keine Verbindung zu deinem Journal herstellen. hol einen neuen Kopplungs-Link aus deinem Journal und kopple erneut.

windows.ui.thispccouldntworkoutyour = dieser PC konnte die mark deines Journals nicht ermitteln, also gibt es nichts zu vergleichen. fahr nur fort, wenn du sicher bist, dass der Link aus deinem Journal kommt.

windows.ui.thisreadsthewindowtitleandmatches = diese Option liest den Fenstertitel und erkennt so private Fenster in Edge und Firefox. geprüft wurde das mit Edge 153 und Firefox 156, jeweils mit Englisch als Anzeigesprache. eine Browser-Aktualisierung oder eine andere Sprache kann den Titel ändern. dann kann ein privates Fenster in dein Journal gelangen. Chrome 153 und Brave 153 zeigen den privaten Modus nicht im Fenstertitel. andere Browser werden nicht erkannt. private Fenster von Chrome, Brave und den anderen Browsern gelangen deshalb in dein Journal. soll kein Fenster eines Browsers in dein Journal gelangen, füge den Browser unten zu den ausgeschlossenen Apps hinzu.

windows.ui.thisremovesthecopyonthisdevicesoitwontreachyourj = das entfernt die Kopie auf diesem Gerät, also erreicht sie dein Journal nicht.

windows.ui.thisremovesthecopyonthisdeviceyourjournalmaystil = damit entfernst du die Kopie auf diesem Gerät. dein Journal kann seine vorhandene Kopie noch übernehmen.

windows.ui.thissetuplinkcouldnotbeused = dieser Link zur Ersteinrichtung konnte nicht verwendet werden. kehr für einen neuen Link zu deinem Journal zurück, oder füge hier einen Kopplungs-Link ein.

windows.ui.thisstepcouldnotfinishtryagain = dieser Schritt konnte nicht abgeschlossen werden. versuch es noch einmal.

windows.ui.thisstepcouldntfinishtryagain = dieser Schritt konnte nicht abgeschlossen werden. versuch es noch einmal.

windows.ui.titlekeywords = Titel-Schlüsselwörter

windows.ui.titlekeywordtoexclude = Titel-Schlüsselwort zum Ausschließen

windows.ui.toolargebring = zu groß zum Hereinholen

windows.ui.trynow = jetzt versuchen

windows.ui.trynowarg0 = jetzt versuchen, { $arg0 }

windows.ui.tryopeningthelinkagain = versuch, den Link erneut zu öffnen.

windows.ui.turningoffstopsbringingchangeswhat = das Ausschalten stoppt das Hereinholen von Änderungen. was schon in deinem Journal ist, bleibt dort, und was wartet, bleibt auf diesem Computer, bis du es wieder einschaltest.

windows.ui.turnitonanytime = schalte es jederzeit ein.

windows.ui.turnoff = ausschalten

windows.ui.turnon = { $accessiblename } einschalten

windows.ui.unavailable = nicht verfügbar

windows.ui.unavailableword = nicht verfügbar

windows.ui.unknown = unbekannt

windows.ui.unknownjournals = unbekannte Journale

windows.ui.untiliresume = bis zum Fortsetzen

windows.ui.usethislink = diesen Link verwenden

windows.ui.usevault = diesen Vault verwenden

windows.ui.value15minutes = 15 Minuten

windows.ui.value1hour = 1 Stunde

windows.ui.value30minutes = 30 Minuten

windows.ui.vaults = Vaults

windows.ui.vaultscomputer = Vaults auf diesem Computer

windows.ui.vaultwithnamealreadyjournal = ein Vault mit diesem Namen ist schon in deinem Journal

windows.ui.viewdetails = Details anzeigen

windows.ui.waiting = wartet

windows.ui.waitingforajournalupdateyourscreenshotswaitonthi = wartet auf eine Aktualisierung des Journals. deine Bildschirmfotos warten auf diesem PC.

windows.ui.waitingforyouranswer = wartet auf deine Antwort

windows.ui.waitingforyoutoconfirmyourjournalsmark = wartet darauf, dass du die mark deines Journals bestätigst

windows.ui.waitingjournalupdate = wartet auf eine Aktualisierung des Journals

windows.ui.waitingreachjournal = wartet darauf, dein Journal zu erreichen

windows.ui.waitingtogotoyourjournal = wartet auf dein Journal

windows.ui.waitingtogotoyourjournalx5d789db5 = wartet auf dein Journal.

windows.ui.waitingtosync = wartet auf den Abgleich

windows.ui.waitingword = wartet

windows.ui.whatanswered = was geantwortet hat

windows.ui.whatsalreadyinyourjournalstayswhenyoupauseorturn = was schon in deinem Journal ist, bleibt, wenn du pausierst oder das ausschaltest.

windows.ui.whatyousharestaysonthispc = was du teilst, bleibt auf diesem PC, bis es in deinem Journal auf deinen eigenen Geräten ankommt. dein Journal ist immer privat, nur deins.

windows.ui.whatyouturnongoesintoyour = was du einschaltest, geht in dein Journal.

windows.ui.whilethisisonthesolstoneapptakesinsoundandallofi = solange das an ist, nimmt die solstone-App Ton entgegen, und alles davon geht in dein Journal.

windows.ui.whilethisisonthesolstoneapptakesinthescreenshots = solange das an ist, nimmt die solstone-App die Bildschirmfotos entgegen, die du auf diesem PC machst. in deinem Journal bleibt jedes Bild der Minute zugeordnet, in der du es gemacht hast.

windows.ui.whilethisisonthesolstoneapptakesinwhatsonyourscr = solange das an ist, nimmt die solstone-App entgegen, was auf deinem Bildschirm ist, und alles davon geht in dein Journal.

windows.ui.windowsfromtheseappsneverreachyour = Fenster dieser Apps erreichen dein Journal nie.

windows.ui.windowswhosetitlecontainsawordyou = Fenster, deren Titel ein Wort enthält, das du wählst, erreichen dein Journal nie.

windows.ui.withactivity = mit Bildschirmaktivität

windows.ui.withcomputersound = mit Ton des Computers

windows.ui.yesterday = gestern

windows.ui.youcanturneachsourceonor = du kannst jede Quelle in den Quellen ein- oder ausschalten.

windows.ui.youchoosewhichsourcesareon = du wählst, welche Quellen an sind.

windows.ui.youllseehowmanyscreenshotstherearebeforeanycomei = du siehst vor dem Übernehmen, wie viele Bildschirmfotos es gibt.

windows.ui.yourjournal = dein · Journal

windows.ui.yourjournalcanttakethiskindoffile = dein Journal kann diese Art von Datei nicht entgegennehmen

windows.ui.yourjournalcouldntacceptthis = dein Journal konnte dieses Element nicht annehmen. prüfe dein Journal, oder entferne es und versuche, es erneut zu importieren.

windows.ui.yourjournaldoesntsupportthismove = dein Journal unterstützt diesen Wechsel noch nicht. alles, was noch gesendet werden muss, bleibt auf diesem PC. aktualisiere dein Journal und versuch es dann noch einmal.

windows.ui.yourjournalneedsanewlink = dein Journal braucht einen neuen Link

windows.ui.yourjournalnotsetupyet = dein Journal, noch nicht eingerichtet

windows.ui.yourjournalopenedbutsetupprogresscould = dein Journal wurde geöffnet, aber der Fortschritt der Ersteinrichtung konnte nicht gespeichert werden. versuch es noch einmal.

windows.ui.yourjournalshowsthissamemarkbeside = dein Journal zeigt dieselbe mark neben dem Kopplungs-Link. sie sollte genau übereinstimmen.

windows.ui.yourjournalsmarkunavailablerightnow = die mark deines Journals, gerade nicht verfügbar

windows.ui.yourjournalstoppedacceptingthisdeviceimportswait = dein Journal akzeptiert dieses Gerät nicht mehr. alles, was auf das Senden wartet, bleibt hier, bis du erneut koppelst.

windows.ui.yourshortcut = dein Tastaturkürzel

windows.ui.yousaidthismarkdoesntmatch = du hast angegeben, dass diese mark nicht mit der in deinem Journal übereinstimmt. deshalb wurde dieser PC nicht gekoppelt. vielleicht hast du den falschen Link eingefügt oder etwas stimmt nicht. füge einen neuen Link aus deinem Journal ein oder schreib an support@solstone.app. wir helfen dir.

windows.folders.photos.chooseinjournal = wählen, was hereinkommt

windows.folders.photos.chooseolderinjournal = ältere Fotos in deinem Journal wählen

windows.folders.photos.exportgeneric = das sieht nach einem Fotoexport aus. öffne dein Journal für Details.

windows.folders.photos.exporttakeout = das sieht nach einem Google Takeout-Export aus. öffne dein Journal für Details.

windows.folders.photos.futureonlynote = gilt für neue Fotos ab jetzt. ältere Fotos bleiben, wie sie sind, außer du prüfst sie, um sie in deinem Journal auszuwählen.

windows.folders.photos.heading = Fotos in diesem Ordner

windows.folders.photos.interpretation = was für ein Ordner das ist

windows.folders.photos.interpretationnote = bei persönlichen Fotosammlungen wählt dein Journal aus datierten Fotos in diesem Ordner. bei gemischten Ordnern werden Fotos ausgelassen, außer sie haben ein Datum und eine positive Bewertung, Bildunterschrift oder Stichwörter, oder du beziehst sie in deinem Journal ein.

windows.folders.photos.keeporiginals = Original-Fotodateien behalten

windows.folders.photos.keeporiginalsnote = standardmäßig kommen kleine Kopien ausgewählter Fotos herein. wenn du das einschaltest, bleiben ab jetzt bei neu ausgewählten Fotos die Originaldateien erhalten (bis 64 MB in unterstützten Formaten). Fotos, die schon in deinem Journal sind, bleiben, wie sie sind.

windows.folders.photos.mixed = gemischter Ordner

windows.folders.photos.openjournal = in deinem Journal öffnen

windows.folders.photos.personal = persönliche Fotosammlung

windows.folders.photos.scanolder = ältere Fotos prüfen

windows.folders.photos.setupintro = die solstone-App prüft zuerst Fotodetails, damit dein Journal zählen kann, was hier liegt. neue passende Fotos kommen ab jetzt herein, und ältere Fotos bleiben, wie sie sind, bis du in deinem Journal wählst, wie weit zurück.

windows.folders.photos.spanactivityonly = dieser Zeitraum gilt für alles andere in diesem Ordner. ältere Fotos bleiben, wie sie sind.

windows.folders.photos.status =
    { $count ->
        [one] { $inJournal } von { $selected } ausgewähltem Foto in deinem Journal
       *[other] { $inJournal } von { $selected } ausgewählten Fotos in deinem Journal
    }

windows.folders.photos.statuschoose = Prüfung fertig. öffne dein Journal, um die Anzahl zu sehen und zu wählen, was hereinkommt.

windows.folders.photos.statusinjournal =
    { $count ->
        [one] { $display } Foto in deinem Journal
       *[other] { $display } Fotos in deinem Journal
    }

windows.folders.photos.statusnewonlyolder = wartet auf neue Fotos. öffne dein Journal, um die Anzahl zu sehen und ältere Fotos zu wählen.

windows.folders.photos.statusnone = noch keine Fotos ausgewählt.

windows.folders.photos.statusolderscanned = ältere Fotos geprüft. öffne dein Journal, um die Anzahl zu sehen und zu wählen, wie weit zurück.

windows.folders.photos.statusoriginals =
    { $count ->
        [one] { $display } Originaldatei ausgewählt
       *[other] { $display } Originaldateien ausgewählt
    }

windows.folders.photos.statuspaused = Fotoauswahl ist pausiert. es kommen keine Fotos herein.

windows.folders.photos.statusscanning = Fotodetails werden geprüft… während der Prüfung kommen keine Fotos herein.

windows.folders.photos.statusscanpaused = Fotoprüfung pausiert. setze sie fort, um die Prüfung der Details abzuschließen.

windows.folders.photos.statusundated =
    { $count ->
        [one] { $display } Foto ohne Aufnahmedatum. in deinem Journal prüfen.
       *[other] { $display } Fotos ohne Aufnahmedatum. in deinem Journal prüfen.
    }

windows.folders.photos.statuswaitingnew = wartet auf neue Fotos.

windows.folders.photos.unavailablecount =
    { $count ->
        [one] { $display } Foto nicht verfügbar
       *[other] { $display } Fotos nicht verfügbar
    }

windows.folders.photos.useselection = Fotos mit deinem Journal wählen

windows.folders.photos.useselectionoff = vorhandene Fotos bleiben, wie sie sind. das Einschalten gilt nur für neue Fotos ab jetzt.

windows.folders.photos.useselectionon = die solstone-App liest Fotodetails, damit dein Journal wählen kann, welche Fotos hereinkommen, bevor die App ganze Dateien liest.

windows.folders.photos.waitingdevice =
    { $count ->
        [one] { $display } Foto wartet auf diesem PC
       *[other] { $display } Fotos warten auf diesem PC
    }

windows.import.discovery.a11ydismiss = { $name } verwerfen

windows.import.discovery.a11yimport = { $name } importieren

windows.import.discovery.a11yrecover = { $name } wieder anzeigen

windows.import.discovery.a11yreveal = { $name } im Datei-Explorer zeigen

windows.import.discovery.actioncancel = abbrechen

windows.import.discovery.actioncheckagain = erneut prüfen

windows.import.discovery.actioncheckanother = anderen Ordner prüfen…

windows.import.discovery.actioncheckdefault = { $folder } prüfen

windows.import.discovery.actionchecknow = jetzt prüfen

windows.import.discovery.actionchooseanother = anderen Ordner wählen…

windows.import.discovery.actionchoosefolder = Ordner wählen…

windows.import.discovery.actionchooselocal = lokalen Ordner wählen…

windows.import.discovery.actionclose = Ergebnisse schließen

windows.import.discovery.actiondismiss = verwerfen

windows.import.discovery.actionimport = importieren…

windows.import.discovery.actionreveal = im Datei-Explorer zeigen

windows.import.discovery.actionshowagain = wieder anzeigen

windows.import.discovery.actionswitchrepeat = wiederholte Prüfungen auf { $folder } umstellen

windows.import.discovery.actiontryagain = erneut versuchen

windows.import.discovery.actionturnoff = ausschalten

windows.import.discovery.alldismissed = alle Vorschläge aus dieser Prüfung wurden verworfen.

windows.import.discovery.cancelled = Prüfung abgebrochen.

windows.import.discovery.checkedheader = { $folder } geprüft · { $when }

windows.import.discovery.checkingdetail = Dateinamen und lokale ZIP-Dateilisten werden gelesen.

windows.import.discovery.checkingfolder = { $folder } wird geprüft…

windows.import.discovery.confirmbtnentire = gesamte Datei importieren

windows.import.discovery.confirmbtnfile = Datei importieren

windows.import.discovery.confirmbtnleave = hier lassen

windows.import.discovery.confirmdestination = Ziel

windows.import.discovery.confirmhealthsized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal. dein Journal hält sie eine Stunde lang bereit, damit du sie vor dem Hinzufügen prüfen und bestätigen kannst, und entfernt die hochgeladene Kopie automatisch, sobald der Vorgang endet.

windows.import.discovery.confirmhealthunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal. dein Journal hält sie eine Stunde lang bereit, damit du sie vor dem Hinzufügen prüfen und bestätigen kannst, und entfernt die hochgeladene Kopie automatisch, sobald der Vorgang endet.

windows.import.discovery.confirmmixedbloggersized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Blogger übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

windows.import.discovery.confirmmixedbloggerunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Blogger übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

windows.import.discovery.confirmmixedgeminisized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Gemini-Aktivitäten übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch, außer Originale behalten ist für Gemini in deinem Journal eingeschaltet.

windows.import.discovery.confirmmixedgeminiunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Gemini-Aktivitäten übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch, außer Originale behalten ist für Gemini in deinem Journal eingeschaltet.

windows.import.discovery.confirmmixedkeepbloggersized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Google Keep und Blogger übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

windows.import.discovery.confirmmixedkeepbloggerunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Google Keep und Blogger übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

windows.import.discovery.confirmmixedkeepsized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Google Keep übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

windows.import.discovery.confirmmixedkeepunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Google Keep übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

windows.import.discovery.confirmregularautoremovesized = diese Datei ({ $size }) geht zur Importverarbeitung an dein Journal. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

windows.import.discovery.confirmregularautoremoveunsized = diese Datei geht zur Importverarbeitung an dein Journal. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

windows.import.discovery.confirmregularkeepablesized = diese Datei ({ $size }) geht zur Importverarbeitung an dein Journal. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch, außer Originale behalten ist für dieses Format in deinem Journal eingeschaltet.

windows.import.discovery.confirmregularkeepableunsized = diese Datei geht zur Importverarbeitung an dein Journal. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch, außer Originale behalten ist für dieses Format in deinem Journal eingeschaltet.

windows.import.discovery.defermark = bestätige die mark deines Journals, bevor du nach Exporten suchst. du kannst Dateien weiterhin manuell wählen.

windows.import.discovery.deferoffline = dein Journal ist gerade nicht erreichbar, daher kann diese App nicht prüfen, welche Exportformate es unterstützt. wähle Dateien manuell oder versuche es erneut, sobald eine Verbindung besteht.

windows.import.discovery.deferunpaired = verbinde ein Journal, um hier Exporte zu finden. dein Journal teilt dieser App mit, welche Formate es unterstützt. du kannst Dateien weiterhin manuell wählen.

windows.import.discovery.deferunsupported = aktualisiere dein Journal, um hier unterstützte Exporte zu finden. du kannst Dateien weiterhin manuell wählen.

windows.import.discovery.detailsb1 = sieht sich nur Dateien direkt im gewählten Ordner und die Dateilisten in lokalen ZIP-Dateien dort an.

windows.import.discovery.detailsb2 = liest niemals Inhalte von Einträgen, entpackt keine Archive und sendet keine Dateinamen, Pfade oder Treffer von diesem Computer weg.

windows.import.discovery.detailsb3 = überspringt reine Cloud-Platzhalter, laufende Downloads, versteckte Dateien, Links sowie verschlüsselte oder unlesbare Archive.

windows.import.discovery.detailsb4 = bleibt getrennt von deinen synchronisierten Ordnern; das Ausschalten der Prüfung lässt sie unverändert.

windows.import.discovery.detailstoggle = was die Prüfung ansieht

windows.import.discovery.dismissedtoggle = verworfen ({ $count })

windows.import.discovery.emptyclean = keine unterstützten Exporte in { $folder } gefunden.

windows.import.discovery.emptypartial = keine unterstützten Exporte in { $folder } gefunden, einige Elemente konnten jedoch nicht geprüft werden.

windows.import.discovery.heading = Exporte finden

windows.import.discovery.issueaccess = die solstone-App konnte dieses Element nicht öffnen. prüfe die Ordnerberechtigungen oder wähle einen anderen Ordner.

windows.import.discovery.issuechanged = dieses Element hat sich seit der letzten Prüfung geändert. prüfe die aktualisierten Angaben und wähle es erneut.

windows.import.discovery.issuefailed = dieses Element konnte nicht für den Import vorbereitet werden. prüfe erneut und versuche es noch einmal.

windows.import.discovery.issuegone = dieses Element ist nicht mehr in { $folder }. prüfe erneut, um die Liste zu aktualisieren.

windows.import.discovery.issueunavailable = dein Journal konnte für diesen Import nicht bestätigt werden. prüfe die Verbindung zu deinem Journal und versuche es erneut.

windows.import.discovery.kindblogger = möglicher Blogger-Export

windows.import.discovery.kindchat = möglicher Chat-Export

windows.import.discovery.kindenex = möglicher Evernote-Export

windows.import.discovery.kindgemini = möglicher Gemini-Aktivitäten-Export

windows.import.discovery.kindhealth = möglicher Apple Health-Export

windows.import.discovery.kindjournal = möglicher Apple Journal-Export

windows.import.discovery.kindkeep = möglicher Google Keep-Export

windows.import.discovery.kindkeepblogger = möglicher Google Keep- und Blogger-Export

windows.import.discovery.metasized = { $folder } · { $size } · { $date }

windows.import.discovery.metaunsized = { $folder } · { $date }

windows.import.discovery.mixedcaveatgemini = gemischte ZIP-Datei · wenn du diese wählst, wird die gesamte Datei zur Importverarbeitung an dein Journal übertragen; dein Journal entfernt die hochgeladene Kopie danach wieder, außer Originale behalten ist für Gemini eingeschaltet.

windows.import.discovery.mixedcaveattakeout = gemischte ZIP-Datei · wenn du diese wählst, wird die gesamte Datei zur Importverarbeitung an dein Journal übertragen; dein Journal entfernt die hochgeladene Kopie danach wieder.
windows.import.discovery.actionimportkeep = Google Keep importieren…
windows.import.discovery.actionimportblogger = Blogger importieren…
windows.import.discovery.actionimportkeepblogger = Google Keep und Blogger importieren…
windows.import.discovery.a11yimportkeep = Google Keep aus { $name } importieren
windows.import.discovery.a11yimportblogger = Blogger aus { $name } importieren
windows.import.discovery.a11yimportkeepblogger = Google Keep und Blogger aus { $name } importieren
windows.import.discovery.reasonphotoskeep = ZIP-Liste passt zu Google Fotos und Google Keep.
windows.import.discovery.reasonphotosblogger = ZIP-Liste passt zu Google Fotos und Blogger.
windows.import.discovery.reasonphotoskeepblogger = ZIP-Liste passt zu Google Fotos, Google Keep und Blogger.
windows.import.discovery.mixedcaveatphotosdualkeep = das Scannen von Fotos läuft direkt am Speicherort, ohne die gesamte Datei zu kopieren, und nur erinnerungswürdige Fotos werden übernommen. wenn du Google Keep importierst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos, und nur Google Keep wird übernommen.
windows.import.discovery.mixedcaveatphotosdualblogger = das Scannen von Fotos läuft direkt am Speicherort, ohne die gesamte Datei zu kopieren, und nur erinnerungswürdige Fotos werden übernommen. wenn du Blogger importierst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos, und nur Blogger wird übernommen.
windows.import.discovery.mixedcaveatphotosdualkeepblogger = das Scannen von Fotos läuft direkt am Speicherort, ohne die gesamte Datei zu kopieren, und nur erinnerungswürdige Fotos werden übernommen. wenn du Google Keep und Blogger importierst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos, und nur Google Keep und Blogger werden übernommen.
windows.import.discovery.mixedcaveatphotosnoteskeep = gemischte ZIP-Datei · wenn du diese wählst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep, niemals Google Fotos, und dein Journal entfernt die hochgeladene Kopie danach wieder.
windows.import.discovery.mixedcaveatphotosnotesblogger = gemischte ZIP-Datei · wenn du diese wählst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Blogger, niemals Google Fotos, und dein Journal entfernt die hochgeladene Kopie danach wieder.
windows.import.discovery.mixedcaveatphotosnoteskeepblogger = gemischte ZIP-Datei · wenn du diese wählst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep und Blogger, niemals Google Fotos, und dein Journal entfernt die hochgeladene Kopie danach wieder.
windows.import.discovery.confirmwithphotoskeepsized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
windows.import.discovery.confirmwithphotoskeepunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
windows.import.discovery.confirmwithphotosbloggersized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Blogger, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
windows.import.discovery.confirmwithphotosbloggerunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Blogger, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
windows.import.discovery.confirmwithphotoskeepbloggersized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep und Blogger, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
windows.import.discovery.confirmwithphotoskeepbloggerunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep und Blogger, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
windows.import.discovery.confirmbtnsendentire = gesamte Datei senden

windows.import.discovery.onetimeaccess = die solstone-App konnte { $folder } nicht öffnen. prüfe die Ordnerberechtigungen oder wähle einen anderen Ordner.

windows.import.discovery.onetimecloudbody = versuch es mit einem anderen Ordner auf diesem Computer oder wähle die Exportdatei selbst aus.

windows.import.discovery.onetimecloudheadline = die solstone-App kann { $folder } nicht prüfen

windows.import.discovery.otherheader = einmalige Prüfung · { $folder }

windows.import.discovery.othersubnote = wiederholte Prüfungen bleiben auf { $repeatfolder }.

windows.import.discovery.overlaponetime = { $folder } wird auch unter Ordner synchronisiert. die Exportprüfung hier ist davon getrennt und lässt die Synchronisierung unter Ordner unverändert.

windows.import.discovery.overlaprepeat = { $folder } wird auch unter Ordner synchronisiert. die Exportprüfung hier ist davon getrennt; das Ausschalten hier lässt die Synchronisierung unter Ordner weiterlaufen.

windows.import.discovery.oversizechip = zu groß

windows.import.discovery.oversizedetailsized = { $size } · diese Datei überschreitet das Importlimit von { $limit }. wenn der Dienst kleinere Exporte anbietet, fordere stattdessen einen kleineren an.

windows.import.discovery.oversizedetailunsized = diese Datei überschreitet das Importlimit von { $limit }. wenn der Dienst kleinere Exporte anbietet, fordere stattdessen einen kleineren an.

windows.import.discovery.pausedaccessbody = frühere Vorschläge wurden ausgeblendet. stelle den Zugriff wieder her oder wähle einen anderen Ordner, um weiterzuprüfen.

windows.import.discovery.pausedaccessheadline = Prüfung pausiert · die solstone-App kann nicht auf { $folder } zugreifen

windows.import.discovery.pausedcloudbody = versuch es mit einem anderen Ordner auf diesem Computer oder wähle die Exportdatei aus { $folder } selbst aus.

windows.import.discovery.pausedcloudheadline = Prüfung pausiert · die solstone-App kann { $folder } nicht prüfen

windows.import.discovery.reasonblogger = ZIP-Liste passt zu einem Blogger-Export.

windows.import.discovery.reasonchat = ZIP-Liste enthält conversations.json. dein Journal erkennt, ob es sich um ChatGPT oder Claude handelt.

windows.import.discovery.reasonenex = .enex-Datei.

windows.import.discovery.reasongemini = ZIP-Liste passt zu einem Gemini-Aktivitäten-Export.

windows.import.discovery.reasonhealth = ZIP-Liste passt zu einem Apple Health-Export.

windows.import.discovery.reasonjournalfolder = Ordner passt zum Aufbau eines Apple Journal-Exports.

windows.import.discovery.reasonjournalzip = ZIP-Liste passt zu einem Apple Journal-Export.

windows.import.discovery.reasonkeep = ZIP-Liste passt zu einem Google Keep-Export.

windows.import.discovery.reasonkeepblogger = ZIP-Liste passt zu Google Keep und Blogger.

windows.import.discovery.reasonmixedblogger = ZIP-Liste passt zu Blogger zusammen mit weiteren Dateien.

windows.import.discovery.reasonmixedgemini = ZIP-Liste passt zu Gemini-Aktivitäten zusammen mit weiteren Dateien.

windows.import.discovery.reasonmixedkeep = ZIP-Liste passt zu Google Keep zusammen mit weiteren Dateien.

windows.import.discovery.reasonmixedkeepblogger = ZIP-Liste passt zu Google Keep und Blogger zusammen mit weiteren Dateien.

windows.import.discovery.repeatactiveidle = { $folder } wird automatisch geprüft

windows.import.discovery.repeatmeta = zuletzt geprüft { $when }

windows.import.discovery.repeatmetapartial = zuletzt geprüft { $when } · einige Elemente übersprungen

windows.import.discovery.repeatoptinempty = falls du einen Export angefordert hast, der noch nicht da ist, kann die solstone-App { $folder } erneut prüfen: bei ihrem Start, nach dem Aufwachen dieses Computers, beim Öffnen von Import und etwa alle 15 Minuten, während die App läuft. wiederholte Prüfungen lesen auch hier Dateilisten in lokalen ZIP-Dateien und zeigen unter Import eine Zahl, sobald ein neuer Export eintrifft.

windows.import.discovery.repeatoptinenable = { $folder } weiter prüfen

windows.import.discovery.repeatoptinheading = { $folder } weiter prüfen?

windows.import.discovery.repeatoptinmatches = die solstone-App kann { $folder } erneut prüfen: bei ihrem Start, nach dem Aufwachen dieses Computers, beim Öffnen von Import und etwa alle 15 Minuten, während die App läuft. wiederholte Prüfungen lesen auch hier Dateilisten in lokalen ZIP-Dateien. die Ergebnisse dieser Prüfung bleiben unverändert; nur später neu eintreffende Exporte zeigen eine Zahl unter Import.

windows.import.discovery.repeatoptinnotnow = jetzt nicht

windows.import.discovery.scopedefault = prüfe { $folder } auf Exporte, die dein Journal importieren kann. die Prüfung liest Dateinamen und Dateilisten in lokalen ZIP-Dateien dort, auch in nicht zugehörigen ZIP-Dateien; Inhalte bleiben geschlossen, und nichts gelangt in dein Journal, bis du ein Element wählst.

windows.import.discovery.scopemanual = wähle einen lokalen Ordner, um ihn auf Exporte zu prüfen, die dein Journal importieren kann. die Prüfung liest Dateinamen und Dateilisten in lokalen ZIP-Dateien dort, auch in nicht zugehörigen ZIP-Dateien; Inhalte bleiben geschlossen, und nichts gelangt in dein Journal, bis du ein Element wählst.

windows.import.discovery.skippedbody = die solstone-App überspringt Cloud-Platzhalter, damit nichts von selbst heruntergeladen wird, ebenso laufende Downloads, Links, versteckte Elemente, verschlüsselte oder unlesbare ZIP-Dateien, Archive über dem Listenlimit und verbleibende Elemente, wenn ein sehr großer Ordner das Prüflimit erreicht.

windows.import.discovery.skippedcounted = { $count ->
    [one] { $count } Element in { $folder } übersprungen, das nicht geprüft werden konnte.
   *[other] { $count } Elemente in { $folder } übersprungen, die nicht geprüft werden konnten.
}

windows.import.discovery.skippedlimit = einige Elemente in { $folder } konnten nicht geprüft werden.

windows.import.discovery.skippedtoggle = warum einige Elemente übersprungen wurden

windows.import.discovery.splitgap = { $count ->
    [one] Teil { $missing } fehlt hier, und die Gesamtzahl der Teile ist nicht bekannt. die solstone-App setzt Teile nicht automatisch zusammen.
   *[other] die Teile { $missing } fehlen hier, und die Gesamtzahl der Teile ist nicht bekannt. die solstone-App setzt Teile nicht automatisch zusammen.
}

windows.import.discovery.splitguidance = für einen sauberen Import fordere einen kleineren Google Takeout-Export nur mit dem gewünschten Produkt an.

windows.import.discovery.splitheading = { $count ->
    [one] möglicher geteilter Export · { $count } Teil gefunden
   *[other] möglicher geteilter Export · { $count } Teile gefunden
}

windows.import.discovery.splitunknown = { $count ->
    [one] nur Teil { $parts } ist hier, und die Gesamtzahl der Teile ist nicht bekannt. die solstone-App setzt Teile nicht automatisch zusammen.
   *[other] nur die Teile { $parts } sind hier, und die Gesamtzahl der Teile ist nicht bekannt. die solstone-App setzt Teile nicht automatisch zusammen.
}

windows.import.discovery.stopped = Prüfung von { $folder } beendet und gespeicherte und verworfene Vorschläge gelöscht. bereits gewählte Importe bleiben unberührt.

windows.import.discovery.switchbody = die Prüfung von { $oldfolder } wird beendet und die gespeicherten verworfenen Vorschläge werden gelöscht. bereits gewählte Importe bleiben unberührt.

windows.import.discovery.switchconfirm = Ordner wechseln

windows.import.discovery.switchheading = wiederholte Prüfungen auf { $newfolder } umstellen?

windows.import.discovery.switchkeep = { $oldfolder } behalten

windows.import.discovery.xdghome = auf diesem Computer ist kein eigener Ordner Downloads eingerichtet. die solstone-App prüft nicht deinen gesamten persönlichen Ordner; wähle stattdessen einen bestimmten Ordner.

windows.import.tilediscovery = { $count ->
    [one] { $count } möglicher Export
   *[other] { $count } mögliche Exporte
}

windows.import.tilediscoverya11y = { $count ->
    [one] Import, { $count } möglicher Export
   *[other] Import, { $count } mögliche Exporte
}

windows.ui.takeoutphotos.action.addmissingparts = fehlende Teile hinzufügen…
windows.ui.takeoutphotos.action.addmoreparts = weitere Teile hinzufügen…
windows.ui.takeoutphotos.action.cancel = abbrechen
windows.ui.takeoutphotos.action.cancelimport = Import abbrechen
windows.ui.takeoutphotos.action.cancelscan = Scan abbrechen
windows.ui.takeoutphotos.action.chooseanotherfolder = anderen Ordner wählen…
windows.ui.takeoutphotos.action.choosearchives = Archivteile wählen…
windows.ui.takeoutphotos.action.chooseexporttoresume = Export zum Fortsetzen wählen…
windows.ui.takeoutphotos.action.choosefolder = entpackten Ordner wählen…
windows.ui.takeoutphotos.action.close = schließen
windows.ui.takeoutphotos.action.dismiss = schließen
windows.ui.takeoutphotos.action.done = fertig
windows.ui.takeoutphotos.action.locateexport = Export suchen…
windows.ui.takeoutphotos.action.openreview = in deinem Journal prüfen
windows.ui.takeoutphotos.action.remove = entfernen
windows.ui.takeoutphotos.action.removea11y = { $name } aus der Auswahl entfernen
windows.ui.takeoutphotos.action.rescantoresume = zum Fortsetzen erneut scannen
windows.ui.takeoutphotos.action.scanagain = erneut scannen
windows.ui.takeoutphotos.action.scanexport = Export scannen
windows.ui.takeoutphotos.action.startfreshscan = neuen Scan starten
windows.ui.takeoutphotos.action.stophere = hier stoppen
windows.ui.takeoutphotos.action.tryagain = erneut versuchen
windows.ui.takeoutphotos.action.viewinjournal = in deinem Journal anzeigen
windows.ui.takeoutphotos.availability.featuredisabled = das Scannen von Google Takeout-Fotos ist in dieser Version noch nicht bereit. dein Export bleibt, wo er ist, und wird nicht kopiert.
windows.ui.takeoutphotos.availability.markunconfirmed = bestätige die mark deines Journals, bevor du einen Google Takeout-Export scannst. vorher gelangt nichts in dein Journal.
windows.ui.takeoutphotos.availability.offline = dein Journal ist gerade nicht erreichbar. die solstone-App braucht dein Journal, damit es auswählt, welche erinnerungswürdigen Fotos übernommen werden. versuch es noch einmal, sobald die Verbindung wieder steht.
windows.ui.takeoutphotos.availability.serviceunavailable = das Scannen von Google Takeout-Fotos ist gerade nicht verfügbar. dein Export bleibt, wo er ist, und wird nicht kopiert.
windows.ui.takeoutphotos.availability.unpaired = verbinde ein Journal, um Google Takeout-Fotos zu importieren. dein Journal wählt aus, welche erinnerungswürdigen Fotos übernommen werden.
windows.ui.takeoutphotos.cancelconfirm.heading = Übernehmen von Fotos stoppen?
windows.ui.takeoutphotos.cancelconfirm.keepgoing = weitermachen
windows.ui.takeoutphotos.cancelconfirm.matched = { $count ->
    [one] 1 Foto stimmte bereits mit einem Foto in deinem Journal überein und bleibt verknüpft.
   *[other] { $display } Fotos stimmten bereits mit Fotos in deinem Journal überein und bleiben verknüpft.
}
windows.ui.takeoutphotos.cancelconfirm.received = { $count ->
    [one] 1 Foto ist bereits in deinem Journal angekommen und bleibt dort; du kannst diesen Import prüfen oder einzelne Fotos in deinem Journal löschen.
   *[other] { $display } Fotos sind bereits in deinem Journal angekommen und bleiben dort; du kannst diesen Import prüfen oder einzelne Fotos in deinem Journal löschen.
}
windows.ui.takeoutphotos.cancelconfirm.remaining = { $count ->
    [one] 1 verbleibendes Foto wird nicht übernommen.
   *[other] { $display } verbleibende Fotos werden nicht übernommen.
}
windows.ui.takeoutphotos.cancelconfirm.stop = Übernehmen von Fotos stoppen
windows.ui.takeoutphotos.cancelconfirm.untouched = dein Export bleibt unverändert.
windows.ui.takeoutphotos.cancelled.bodynone = deinem Journal wurde nichts hinzugefügt. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.cancelled.heading = Import abgebrochen
windows.ui.takeoutphotos.cancelled.nomore = es werden keine weiteren Fotos übernommen. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.cancelled.received = { $count ->
    [one] 1 Foto, das bereits angekommen ist, bleibt in deinem Journal.
   *[other] { $display } Fotos, die bereits angekommen sind, bleiben in deinem Journal.
}
windows.ui.takeoutphotos.cancelled.stoppedheading = Import gestoppt
windows.ui.takeoutphotos.completed.availability = { $count ->
    [one] wenn dein Journal es behält, erscheint es an seinem Tag, sobald dein Journal es beschrieben hat.
   *[other] Fotos, die dein Journal behält, erscheinen an ihren Tagen, sobald dein Journal sie beschrieben hat.
}
windows.ui.takeoutphotos.completed.localdups = { $count ->
    [one] 1 doppelte Kopie in diesem Export wurde lokal zusammengefasst.
   *[other] { $display } doppelte Kopien in diesem Export wurden lokal zusammengefasst.
}
windows.ui.takeoutphotos.completed.maincopyplain = dein Export bleibt als deine Hauptkopie, wo er ist.
windows.ui.takeoutphotos.completed.maincopyreceived = dein Export bleibt als deine Hauptkopie, wo er ist. du kannst diesen Import prüfen oder einzelne Fotos in deinem Journal löschen.
windows.ui.takeoutphotos.completed.matched.allbody = { $count ->
    [one] das eine gewählte Foto stimmte mit einem Foto überein, das schon in deinem Journal ist, und wurde verknüpft, ohne eine weitere Kopie hinzuzufügen.
   *[other] alle { $display } gewählten Fotos stimmten mit Fotos überein, die schon in deinem Journal sind, und wurden verknüpft, ohne eine weitere Kopie hinzuzufügen.
}
windows.ui.takeoutphotos.completed.matched.heading = Google Takeout-Fotos zugeordnet
windows.ui.takeoutphotos.completed.matched.partialbody = { $count ->
    [one] 1 gewähltes Foto stimmte mit einem Foto überein, das schon in deinem Journal ist, und wurde verknüpft, ohne eine weitere Kopie hinzuzufügen.
   *[other] { $display } gewählte Fotos stimmten mit Fotos überein, die schon in deinem Journal sind, und wurden verknüpft, ohne eine weitere Kopie hinzuzufügen.
}
windows.ui.takeoutphotos.completed.otherleftout = { $count ->
    [one] 1 weiteres gewähltes Foto wurde zuvor in deinem Journal ausgelassen und blieb draußen.
   *[other] { $display } weitere gewählte Fotos wurden zuvor in deinem Journal ausgelassen und blieben draußen.
}
windows.ui.takeoutphotos.completed.othermatched = { $count ->
    [one] 1 weiteres gewähltes Foto stimmte mit einem Foto überein, das schon in deinem Journal ist, und wurde verknüpft, ohne eine weitere Kopie hinzuzufügen.
   *[other] { $display } weitere gewählte Fotos stimmten mit Fotos überein, die schon in deinem Journal sind, und wurden verknüpft, ohne eine weitere Kopie hinzuzufügen.
}
windows.ui.takeoutphotos.completed.othersuppressed = { $count ->
    [one] 1 weiteres gewähltes Foto wurde zuvor aus deinem Journal entfernt und blieb draußen.
   *[other] { $display } weitere gewählte Fotos wurden zuvor aus deinem Journal entfernt und blieben draußen.
}
windows.ui.takeoutphotos.completed.received.heading = Google Takeout-Fotos empfangen
windows.ui.takeoutphotos.completed.received.plain = { $count ->
    [one] 1 Foto ist in deinem Journal angekommen.
   *[other] { $display } Fotos sind in deinem Journal angekommen.
}
windows.ui.takeoutphotos.completed.received.single = { $count ->
    [one] 1 Foto ist in deinem Journal angekommen ({ $date }).
   *[other] { $display } Fotos sind in deinem Journal angekommen ({ $date }).
}
windows.ui.takeoutphotos.completed.received.span = { $display } Fotos sind in deinem Journal angekommen ({ $earliest } bis { $latest }).
windows.ui.takeoutphotos.completed.stayedout.allleftout = { $count ->
    [one] das eine gewählte Foto wurde zuvor in deinem Journal ausgelassen und nicht wieder hinzugefügt.
   *[other] alle { $display } gewählten Fotos wurden zuvor in deinem Journal ausgelassen und nicht wieder hinzugefügt.
}
windows.ui.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
    [one] das eine gewählte Foto wurde zuvor aus deinem Journal entfernt und nicht wieder hinzugefügt.
   *[other] alle { $display } gewählten Fotos wurden zuvor aus deinem Journal entfernt und nicht wieder hinzugefügt.
}
windows.ui.takeoutphotos.completed.stayedout.heading = keine neuen Fotos hinzugefügt
windows.ui.takeoutphotos.destination = Ziel
windows.ui.takeoutphotos.details.leftoutreceipt = { $count ->
    [one] 1 zuvor in deinem Journal ausgelassen (blieb draußen)
   *[other] { $display } zuvor in deinem Journal ausgelassen (blieben draußen)
}
windows.ui.takeoutphotos.details.linked = { $count ->
    [one] 1 Übereinstimmung bereits in deinem Journal (verknüpft)
   *[other] { $display } Übereinstimmungen bereits in deinem Journal (verknüpft)
}
windows.ui.takeoutphotos.details.localdups = { $count ->
    [one] 1 doppelte Kopie im Export zusammengefasst
   *[other] { $display } doppelte Kopien im Export zusammengefasst
}
windows.ui.takeoutphotos.details.otherleftout = { $count ->
    [one] 1 weiteres Element ausgelassen
   *[other] { $display } weitere Elemente ausgelassen
}
windows.ui.takeoutphotos.details.summary = Importdetails
windows.ui.takeoutphotos.details.suppressed = { $count ->
    [one] 1 zuvor aus deinem Journal entfernt (blieb draußen)
   *[other] { $display } zuvor aus deinem Journal entfernt (blieben draußen)
}
windows.ui.takeoutphotos.details.unreadable = { $count ->
    [one] 1 unlesbares Element übersprungen
   *[other] { $display } unlesbare Elemente übersprungen
}
windows.ui.takeoutphotos.details.unsupported = { $count ->
    [one] 1 Foto in einem nicht unterstützten Format übersprungen
   *[other] { $display } Fotos in nicht unterstützten Formaten übersprungen
}
windows.ui.takeoutphotos.empty.noeligible.body = die solstone-App hat in diesem Export keine geeigneten JPEG- oder PNG-Fotos zum Prüfen gefunden. dein Export bleibt unverändert.
windows.ui.takeoutphotos.empty.noeligible.heading = keine geeigneten Fotos zum Prüfen
windows.ui.takeoutphotos.empty.nomemorable.body = { $count ->
    [one] beim 1 geprüften Foto war kein erinnerungswürdiges Foto dabei. dein Export bleibt unverändert.
   *[other] unter den { $display } geprüften Fotos waren keine erinnerungswürdigen Fotos. dein Export bleibt unverändert.
}
windows.ui.takeoutphotos.empty.nomemorable.heading = keine erinnerungswürdigen Fotos zum Übernehmen
windows.ui.takeoutphotos.empty.nophotos.body = die solstone-App hat in diesem Export keine Fotodateien zum Prüfen gefunden. dein Export bleibt unverändert.
windows.ui.takeoutphotos.empty.nophotos.heading = keine Fotos zum Prüfen gefunden
windows.ui.takeoutphotos.failed.archive.body = ein oder mehrere Archivteile wirken beschädigt oder unvollständig. lade den betroffenen Teil erneut herunter oder fordere einen neuen Export bei Google Takeout an, und versuch es dann noch einmal. nichts wurde kopiert.
windows.ui.takeoutphotos.failed.archive.bodypartial = ein oder mehrere Archivteile wirken beschädigt oder unvollständig. lade den betroffenen Teil erneut herunter oder fordere einen neuen Export bei Google Takeout an, und scanne dann erneut, um verbleibende Fotos zu übernehmen. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.failed.archive.heading = dieses Archiv konnte nicht gelesen werden
windows.ui.takeoutphotos.failed.encrypted.body = die solstone-App kann kein passwortgeschütztes Archiv scannen. entpacke es zuerst und wähle stattdessen den Ordner. nichts wurde kopiert.
windows.ui.takeoutphotos.failed.encrypted.heading = verschlüsseltes Archiv konnte nicht gelesen werden
windows.ui.takeoutphotos.failed.folder.body = die solstone-App konnte das Lesen dieses Ordners nicht abschließen. prüfe, ob er lesbare lokale Dateien ohne Verknüpfungen, Aliasse oder reine Cloud-Platzhalter enthält, und versuch es dann noch einmal. nichts wurde kopiert.
windows.ui.takeoutphotos.failed.folder.bodypartial = die solstone-App konnte das Lesen dieses Ordners nicht abschließen. prüfe, ob er lesbare lokale Dateien ohne Verknüpfungen, Aliasse oder reine Cloud-Platzhalter enthält, und scanne dann erneut, um verbleibende Fotos zu übernehmen. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.failed.folder.heading = dieser Exportordner konnte nicht gelesen werden
windows.ui.takeoutphotos.failed.generic.body = da ist etwas schiefgelaufen, bevor der Import abgeschlossen war. dein Export bleibt, wo er ist, und wird nicht kopiert.
windows.ui.takeoutphotos.failed.generic.bodypartial = da ist etwas schiefgelaufen, bevor der Import abgeschlossen war. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.failed.generic.heading = Import von Google Takeout-Fotos konnte nicht abgeschlossen werden
windows.ui.takeoutphotos.failed.limit.body = dieser Export enthält mehr Dateien oder Daten, als ein einzelner Import direkt am Speicherort fassen kann. fordere bei Google Takeout einen enger eingegrenzten vollständigen Export an, statt nummerierte Teile auszulassen. nichts wurde kopiert.
windows.ui.takeoutphotos.failed.limit.bodypartial = dieser Export hat das Limit für einen einzelnen Import direkt am Speicherort überschritten. fordere bei Google Takeout einen enger eingegrenzten vollständigen Export an, statt nummerierte Teile auszulassen. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.failed.limit.heading = Export ist zu groß, um ihn auf einmal zu importieren
windows.ui.takeoutphotos.failed.limittgz.body = dieser TGZ-Export hat das Limit für einen TGZ-Import überschritten. entpacke ihn zuerst und wähle den Ordner, oder fordere bei Google Takeout einen ZIP-Export oder einen enger eingegrenzten vollständigen Export an. nichts wurde kopiert.
windows.ui.takeoutphotos.failed.limittgz.bodypartial = dieser TGZ-Export hat das Limit für einen TGZ-Import überschritten. entpacke ihn zuerst und wähle den Ordner, oder fordere bei Google Takeout einen ZIP-Export oder einen enger eingegrenzten vollständigen Export an, um verbleibende Fotos zu übernehmen. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.failed.limittgz.heading = Export ist zu groß für einen TGZ-Import
windows.ui.takeoutphotos.failed.space.body = gib am Speicherort deines Journals Speicherplatz frei und starte dann erneut. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.failed.space.bodypartial = gib am Speicherort deines Journals Speicherplatz frei und scanne dann deinen unveränderten Export erneut, um den Rest zu übernehmen. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.failed.space.heading = nicht genug Speicherplatz für dein Journal
windows.ui.takeoutphotos.heading = Google Takeout-Fotos
windows.ui.takeoutphotos.how.b1 = die solstone-App liest aus deinen ZIP- oder TGZ-Teilen oder einem entpackten Exportordner lokal Datums- und Ortsangaben von Fotos, Favoriten sowie, ob ein Element ein Bildschirmfoto, geteilt oder im Papierkorb ist.
windows.ui.takeoutphotos.how.b2 = dein Journal wählt allein anhand dieser Angaben aus, welche erinnerungswürdigen Fotos zu deinen Tagen gehören; Dateipfade, Dateinamen, Albumnamen und Personenlisten bleiben auf diesem PC.
windows.ui.takeoutphotos.how.b3 = es gelangen keine Bilddateien in dein Journal, bevor du bestätigst, und danach werden nur kleine Kopien der gewählten Fotos übernommen.
windows.ui.takeoutphotos.how.b4 = geteilte Fotos bleiben draußen, außer du hast sie als Favoriten markiert.
windows.ui.takeoutphotos.how.b5 = diese Version liest JPEG- und PNG-Fotos; Videos werden übersprungen, und andere Fotoformate wie HEIC werden übersprungen und gezählt.
windows.ui.takeoutphotos.how.b6 = TGZ-Archive brauchen nach deiner Bestätigung einen zweiten lokalen Lesedurchlauf für die gewählten Fotos.
windows.ui.takeoutphotos.how.b7 = reine Cloud-Platzhalter werden nicht heruntergeladen; eine Anmeldung bei Google findet nie statt, und dein Export wird nie von selbst weiter geprüft.
windows.ui.takeoutphotos.how.trigger = so funktioniert das Scannen
windows.ui.takeoutphotos.interrupted.changedheading = pausiert · Export geändert
windows.ui.takeoutphotos.interrupted.changedscanbody = da sich der Export während des Scans geändert hat, starte einen neuen Scan. es ist nichts in dein Journal gelangt.
windows.ui.takeoutphotos.interrupted.changedtransferbody = da sich der Export seit dem Scannen geändert hat, starte einen neuen Scan, um verbleibende Fotos zu übernehmen.
windows.ui.takeoutphotos.interrupted.errorbodyinplace = etwas hat diesen Import unterbrochen, bevor er abgeschlossen war. scanne deinen unveränderten Export erneut und bestätige noch einmal, um verbleibende Fotos zu übernehmen.
windows.ui.takeoutphotos.interrupted.errorbodyrechoose = etwas hat diesen Import unterbrochen, bevor er abgeschlossen war. wähle deinen unveränderten Export noch einmal, um ihn erneut zu scannen und das Übernehmen verbleibender Fotos zu bestätigen.
windows.ui.takeoutphotos.interrupted.missingbody = verbinde das Laufwerk erneut oder suche den unveränderten Export, um erneut zu scannen und den Rest zu übernehmen.
windows.ui.takeoutphotos.interrupted.missingheading = Fortsetzen nicht möglich · Export nicht gefunden
windows.ui.takeoutphotos.interrupted.offlineautobody = wird automatisch fortgesetzt, wenn sich dein Journal wieder verbindet, bevor dieser Durchlauf abläuft; sonst kannst du deinen unveränderten Export zum Abschließen erneut scannen.
windows.ui.takeoutphotos.interrupted.offlineautoheading = pausiert · wartet auf dein Journal
windows.ui.takeoutphotos.interrupted.offlinemanualheading = pausiert · Journal nicht erreichbar
windows.ui.takeoutphotos.interrupted.offlinemanualinplacebody = dein Journal war nicht erreichbar. sobald es sich wieder verbindet, scanne deinen unveränderten Export erneut und bestätige noch einmal, um verbleibende Fotos zu übernehmen.
windows.ui.takeoutphotos.interrupted.offlinemanualrechoosebody = dein Journal war nicht erreichbar. sobald es sich wieder verbindet, wähle deinen unveränderten Export noch einmal, um ihn erneut zu scannen und das Übernehmen verbleibender Fotos zu bestätigen.
windows.ui.takeoutphotos.interrupted.restartbodyinplace = { $count ->
    [one] 1 Foto ist noch zu übernehmen. scanne deinen unveränderten Export erneut und bestätige noch einmal, um es zu übernehmen.
   *[other] { $display } Fotos sind noch zu übernehmen. scanne deinen unveränderten Export erneut und bestätige noch einmal, um den Rest zu übernehmen.
}
windows.ui.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
    [one] 1 Foto ist noch zu übernehmen. wähle deinen unveränderten Export noch einmal, um ihn erneut zu scannen und das Übernehmen zu bestätigen.
   *[other] { $display } Fotos sind noch zu übernehmen. wähle deinen unveränderten Export noch einmal, um ihn erneut zu scannen und das Übernehmen des Rests zu bestätigen.
}
windows.ui.takeoutphotos.interrupted.restartbodyunknown = dein vorheriger Import wurde nicht abgeschlossen. wähle deinen unveränderten Export noch einmal, um ihn erneut zu scannen und das Übernehmen verbleibender Fotos zu bestätigen.
windows.ui.takeoutphotos.interrupted.restartheadingcounts = { $count ->
    [one] Import pausiert bei { $doneDisplay } von 1 gewähltem Foto
   *[other] Import pausiert bei { $doneDisplay } von { $totalDisplay } gewählten Fotos
}
windows.ui.takeoutphotos.interrupted.restartheadingplain = Import pausiert
windows.ui.takeoutphotos.interrupted.scanbody = es ist nichts in dein Journal gelangt. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.interrupted.scanheading = Scan wurde nicht abgeschlossen
windows.ui.takeoutphotos.issue.cloud.body = die solstone-App öffnet keine reinen Cloud-Platzhalter, um keine Downloads auszulösen. lade zuerst den vollständigen Export lokal herunter und wähle ihn dann erneut.
windows.ui.takeoutphotos.issue.cloud.heading = { $count ->
    [one] 1 Datei ist nicht auf diesen PC heruntergeladen
   *[other] { $display } Dateien sind nicht auf diesen PC heruntergeladen
}
windows.ui.takeoutphotos.issue.gap.bodyplural = Google Takeout kann ein Foto in einen Teil und die zugehörige Datumsdatei in einen anderen legen. füge vor dem Scannen die Teile { $missing } hinzu, damit Fotos über Teile hinweg ihren Datumsdateien zugeordnet werden.
windows.ui.takeoutphotos.issue.gap.bodysingular = Google Takeout kann ein Foto in einen Teil und die zugehörige Datumsdatei in einen anderen legen. füge vor dem Scannen Teil { $missing } hinzu, damit Fotos über Teile hinweg ihren Datumsdateien zugeordnet werden.
windows.ui.takeoutphotos.issue.gap.headingplural = Teile { $missing } fehlen
windows.ui.takeoutphotos.issue.gap.headingsingular = Teil { $missing } fehlt
windows.ui.takeoutphotos.issue.location.body = wähle Dateien oder einen Ordner auf einem lokalen Laufwerk, keine Verknüpfung, keinen Alias und keinen Netzwerkordner. nichts wurde kopiert.
windows.ui.takeoutphotos.issue.location.heading = nicht unterstützter Exportspeicherort
windows.ui.takeoutphotos.issue.mixed.body = wähle verschiedene, nummerierte ZIP- oder TGZ-Teile aus einem einzigen Google Takeout-Export.
windows.ui.takeoutphotos.issue.mixed.heading = diese Teile können nicht zusammen gescannt werden
windows.ui.takeoutphotos.issue.notphotos.body = die solstone-App hat in deiner Auswahl keinen Google Fotos-Export gefunden. deine Dateien bleiben unverändert.
windows.ui.takeoutphotos.issue.notphotos.bodysuggested = das sieht eher nach { $kind } als nach Google Fotos aus. wähle es stattdessen über "Dateien wählen…".
windows.ui.takeoutphotos.issue.notphotos.heading = hier keine Google Fotos gefunden
windows.ui.takeoutphotos.issue.pickerlimit.body = du kannst bis zu 128 Archivteile auf einmal wählen, daher wurde diese Auswahl geleert, einschließlich aller zuvor gewählten Teile. wähle alle Teile erneut in Gruppen von bis zu 128 und nutze "weitere Teile hinzufügen…", bevor du einen einzelnen Scan startest. diese Grenze bedeutet nicht, dass du einen neuen Export brauchst, und frühere Importe sowie jeder pausierte Import bleiben unberührt.
windows.ui.takeoutphotos.issue.pickerlimit.heading = zu viele Archivteile auf einmal gewählt
windows.ui.takeoutphotos.issue.unreadable.body = die solstone-App konnte diesen lokalen Export nicht öffnen. prüfe, ob die Dateien auf einem lokalen Laufwerk lesbar sind, und versuch es noch einmal. nichts wurde kopiert.
windows.ui.takeoutphotos.issue.unreadable.heading = deine Auswahl konnte nicht gelesen werden
windows.ui.takeoutphotos.picker.helper = wähle alle ZIP- oder TGZ-Teile eines Exports aus oder wähle einen entpackten Google Takeout-Ordner.
windows.ui.takeoutphotos.preparing.archives = { $count ->
    [one] 1 Archivteil ausgewählt ({ $size })
   *[other] { $display } Archivteile ausgewählt ({ $size })
}
windows.ui.takeoutphotos.preparing.folder = entpackter Exportordner: { $folder }
windows.ui.takeoutphotos.preparing.tgznote = TGZ-Teile werden der Reihe nach vollständig gelesen, daher lesen das Scannen und das Übernehmen der gewählten Fotos das Archiv jeweils einmal lokal.
windows.ui.takeoutphotos.preparing.unknowntotal = { $count ->
    [one] Teil { $parts } ist ausgewählt. Google Takeout gibt nicht an, wie viele Teile ein Export hat, also füge vor dem Scannen alle übrigen Teile hinzu.
   *[other] Teile { $parts } sind ausgewählt. Google Takeout gibt nicht an, wie viele Teile ein Export hat, also füge vor dem Scannen alle übrigen Teile hinzu.
}
windows.ui.takeoutphotos.prescan.disclosure = dein Export bleibt genau dort, wo er ist, und bleibt deine Hauptkopie. die solstone-App kopiert nie das gesamte Archiv, und nur erinnerungswürdige Fotos werden als kleine Kopien übernommen. bei einem großen Export kann das lokale Lesen eine Weile dauern.
windows.ui.takeoutphotos.recap.leftout = { $count ->
    [one] 1 gewähltes Foto wurde zuvor in deinem Journal ausgelassen und blieb draußen.
   *[other] { $display } gewählte Fotos wurden zuvor in deinem Journal ausgelassen und blieben draußen.
}
windows.ui.takeoutphotos.recap.matched = { $count ->
    [one] 1 gewähltes Foto stimmte mit einem Foto überein, das schon in deinem Journal ist, und bleibt verknüpft.
   *[other] { $display } gewählte Fotos stimmten mit Fotos überein, die schon in deinem Journal sind, und bleiben verknüpft.
}
windows.ui.takeoutphotos.recap.none = es sind noch keine neuen Fotos angekommen.
windows.ui.takeoutphotos.recap.received = { $count ->
    [one] 1 Foto ist bereits in deinem Journal angekommen und bleibt dort.
   *[other] { $display } Fotos sind bereits in deinem Journal angekommen und bleiben dort.
}
windows.ui.takeoutphotos.recap.suppressed = { $count ->
    [one] 1 gewähltes Foto wurde zuvor aus deinem Journal entfernt und blieb draußen.
   *[other] { $display } gewählte Fotos wurden zuvor aus deinem Journal entfernt und blieben draußen.
}
windows.ui.takeoutphotos.review.body = dein Scan ist abgeschlossen. prüfe die gewählten Fotos, den Zeitraum und die Details in deinem Journal, bevor etwas hereinkommt. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.review.bodyresuming = der erneute Scan deines unveränderten Exports ist abgeschlossen. bestätige in deinem Journal, um verbleibende Fotos zu übernehmen. dein Export bleibt, wo er ist.
windows.ui.takeoutphotos.review.heading = bereit zum Prüfen in deinem Journal
windows.ui.takeoutphotos.review.headingresuming = bereit zum Bestätigen in deinem Journal
windows.ui.takeoutphotos.scan.localdetail = Fotodetails und Datumsangaben werden lokal gelesen und zugeordnet. noch keine Fotos übernommen.
windows.ui.takeoutphotos.scan.localheading = dein Export wird direkt am Speicherort gescannt…
windows.ui.takeoutphotos.scan.partcounter = Teil { $done } von { $total }
windows.ui.takeoutphotos.scan.photoschecked = { $count ->
    [one] 1 Foto geprüft
   *[other] { $display } Fotos geprüft
}
windows.ui.takeoutphotos.scan.photosfound = { $count ->
    [one] 1 Foto gefunden
   *[other] { $display } Fotos gefunden
}
windows.ui.takeoutphotos.scan.selectingdetail = dein Journal wählt anhand dieser Angaben aus, welche Fotos zu deinen Tagen gehören. noch keine Fotos übernommen.
windows.ui.takeoutphotos.scan.selectingheading = erinnerungswürdige Fotos werden mit deinem Journal ausgewählt…
windows.ui.takeoutphotos.scan.unreadableskipped = { $count ->
    [one] 1 unlesbares Element übersprungen
   *[other] { $display } unlesbare Elemente übersprungen
}
windows.ui.takeoutphotos.scan.unsupportedskipped = { $count ->
    [one] 1 Foto in einem nicht unterstützten Format übersprungen
   *[other] { $display } Fotos in nicht unterstützten Formaten übersprungen
}
windows.ui.takeoutphotos.tile.attention = Google Takeout-Fotos · öffne den Import, um zu sehen, warum
windows.ui.takeoutphotos.tile.paused = Google Takeout-Fotos
windows.ui.takeoutphotos.tile.review = Google Takeout-Fotos prüfen
windows.ui.takeoutphotos.tile.scanning = Google Takeout-Fotos
windows.ui.takeoutphotos.tile.scanningword = wird gescannt
windows.ui.takeoutphotos.tile.sending = { $count ->
    [one] { $doneDisplay } von 1 Google Takeout-Foto
   *[other] { $doneDisplay } von { $totalDisplay } Google Takeout-Fotos
}
windows.ui.takeoutphotos.transfer.arrived = { $count ->
    [one] 1 Foto ist in deinem Journal angekommen.
   *[other] { $display } Fotos sind in deinem Journal angekommen.
}
windows.ui.takeoutphotos.transfer.availability = Fotos, die dein Journal behält, erscheinen an ihren Tagen, sobald dein Journal sie beschrieben hat.
windows.ui.takeoutphotos.transfer.heading = gewählte Fotos werden übernommen…
windows.ui.takeoutphotos.transfer.linked = { $count ->
    [one] 1 Foto stimmte mit einem Foto überein, das schon in deinem Journal ist, und wurde verknüpft, ohne eine weitere Kopie hinzuzufügen.
   *[other] { $display } Fotos stimmten mit Fotos überein, die schon in deinem Journal sind, und wurden verknüpft, ohne eine weitere Kopie hinzuzufügen.
}
windows.ui.takeoutphotos.transfer.progressarrived = { $count ->
    [one] { $doneDisplay } von 1 Foto in deinem Journal angekommen
   *[other] { $doneDisplay } von { $totalDisplay } Fotos in deinem Journal angekommen
}
windows.ui.takeoutphotos.transfer.progressfinished = { $count ->
    [one] { $doneDisplay } von 1 gewähltem Foto abgeschlossen
   *[other] { $doneDisplay } von { $totalDisplay } gewählten Fotos abgeschlossen
}
windows.ui.takeoutphotos.transfer.tgznote = gewählte Fotos werden lokal aus deinem TGZ-Archiv gelesen.
windows.ui.takeoutphotos.transfer.unreadableskipped = { $count ->
    [one] 1 unlesbares Element wurde während des Scans übersprungen.
   *[other] { $display } unlesbare Elemente wurden während des Scans übersprungen.
}
windows.ui.takeoutphotos.transfer.unsupportedskipped = { $count ->
    [one] 1 Foto in einem nicht unterstützten Format wurde während des Scans übersprungen.
   *[other] { $display } Fotos in nicht unterstützten Formaten wurden während des Scans übersprungen.
}
windows.ui.takeoutphotos.unsupported.body = dein Journal braucht eine Aktualisierung, um Fotos aus einem Google Takeout-Scan direkt am Speicherort auszuwählen. dein Export bleibt, wo er ist, und wird nicht kopiert.
windows.ui.takeoutphotos.unsupported.heading = aktualisiere dein Journal, um Google Takeout-Fotos zu importieren
windows.ui.takeoutphotos.discovery.kindphotos = möglicher Export aus Google Fotos
windows.ui.takeoutphotos.discovery.kindphotosmixedzip = möglicher Export aus Google Fotos · gemischte ZIP-Datei
windows.ui.takeoutphotos.discovery.kindphotosmixedexport = möglicher Export aus Google Fotos · gemischter Export
windows.ui.takeoutphotos.discovery.reasonphotos = ZIP-Liste passt zu Google Fotos.
windows.ui.takeoutphotos.discovery.reasonphotosgroup = { $count ->
    [one] ZIP-Liste passt in 1 Teil zu Google Fotos.
   *[other] ZIP-Listen passen in { $display } Teilen zu Google Fotos.
}
windows.ui.takeoutphotos.discovery.guarantee = gescannt wird direkt am Speicherort. es wird nicht das gesamte Archiv kopiert, nur erinnerungswürdige Fotos werden importiert, und dein Export bleibt die Hauptkopie.
windows.ui.takeoutphotos.discovery.mixedcaveat = andere Google-Takeout-Produkte in diesem Export werden hier nicht importiert. fordere einen separaten Export ohne Google Fotos an, um ein anderes unterstütztes Google-Takeout-Produkt zu importieren.
windows.ui.takeoutphotos.discovery.action.scanphotos = Fotos scannen…
windows.ui.takeoutphotos.discovery.a11y.scanphotos = Fotos aus { $name } prüfen und scannen
windows.import.recentarrivedplaina11y = { $name }, hat dein Journal erreicht, { $relative }.
windows.import.recentcomplete = Import abgeschlossen · { $relative }
windows.import.recentcompletea11y = { $name }, Import abgeschlossen, { $relative }. in deinem Journal öffnen.
windows.import.recentcompleteplaina11y = { $name }, Import abgeschlossen, { $relative }.
windows.import.recentfailed = Import fehlgeschlagen · { $relative }
windows.import.recentfaileda11y = { $name }, Import fehlgeschlagen, { $relative }. in deinem Journal öffnen.
windows.import.recentfailedplaina11y = { $name }, Import fehlgeschlagen, { $relative }.

windows.pair.abandon = Kopplung von vorn beginnen?

windows.pair.abandonbody = wenn du von vorn beginnst, wird diese nicht abgeschlossene Kopplung hier entfernt. du brauchst einen neuen Link aus deinem Journal.

windows.pair.alreadypaired = dieser PC ist schon gekoppelt. deine aktuelle Kopplung hat sich nicht geändert.

windows.pair.checking = Verbindung wird geprüft…

windows.pair.compare = vergleiche beide Bilder, ihre Farben und Winkel sowie beide Wörter mit der mark in der Ansicht Netzwerk deines Journals.

windows.pair.details = vollständige mark

windows.pair.disconnect = diesen PC trennen

windows.pair.disconnectbody = was schon in deinem Journal angekommen ist, bleibt dort. von diesem PC geht nichts mehr in dein Journal, und was noch wartet, geht an das nächste Journal, das du koppelst. dein Journal kann diesen PC noch aufführen, bis du ihn dort entfernst.

windows.pair.disconnectconfirm = diesen PC trennen?

windows.pair.disconnectfailed = das Trennen dieses PCs konnte nicht abgeschlossen werden. versuch es noch einmal.

windows.pair.disconnectfirst = dieser PC ist schon gekoppelt. trenne diesen PC zuerst, um ein neues Journal zu koppeln. deine aktuelle Kopplung hat sich nicht geändert.

windows.pair.ended = diese Kopplung ist beendet

windows.pair.endedbody = dieses Gerät braucht eine neue Kopplung, um sich mit deinem Journal zu verbinden.

windows.pair.full = { $color1 } { $picture1 } { $angle1 }° · { $color2 } { $picture2 } { $angle2 }° · { $word1 } · { $word2 }

windows.pair.insecure = dieser Link verwendet eine Relay-Adresse ohne HTTPS. rufe in deinem Journal einen neuen Kopplungslink ab.

windows.pair.interrupted = die Kopplung wurde gestoppt, bevor du die mark prüfen konntest. öffne einen neuen Link aus deinem Journal.

windows.pair.invalid = dieser Kopplungslink funktioniert nicht. hol dir einen neuen aus deinem Journal.

windows.pair.keep = diesen Versuch behalten

windows.pair.keeppaired = gekoppelt lassen

windows.pair.link = neuen Link verwenden

windows.pair.local = mit dem Journal auf diesem Computer koppeln?

windows.pair.localcheck = prüfe die mark in der Ansicht Netzwerk deines Journals, bevor du koppelst.

windows.pair.localfail = das Journal auf diesem Computer konnte nicht überprüft werden. öffne dein Journal unter demselben Benutzerkonto und versuch es noch einmal.

windows.pair.localmismatch = das Journal auf diesem Computer stimmt nicht mit dem Kopplungslink überein. beginne in deinem Journal erneut.

windows.pair.mismatch = die marks stimmen nicht überein. hol dir einen neuen Kopplungslink aus deinem Journal.

windows.pair.pending = dein Fortschritt ist auf diesem Gerät. versuch es noch einmal, um die Kopplung abzuschließen.

windows.pair.restart = Kopplung von vorn beginnen

windows.pair.retained = deine Kopplung ist noch auf diesem Gerät. prüfe, ob dein Journal läuft, und versuch es noch einmal.

windows.pair.storagebody = die Kopplungsdetails auf diesem PC konnten nicht gelesen oder gespeichert werden.

windows.pair.unfinished = die Kopplung ist nicht bestätigt

windows.pair.unknown = die Verbindung konnte nicht überprüft werden

windows.pair.unreadable = die mark deines Journals konnte nicht angezeigt werden. versuch es noch einmal, bevor du koppelst.
windows.addmore.localclaudecodedesc = was du in Claude Code getippt hast, die Antwort davor und die letzte Antwort jeder Sitzung
windows.addmore.localcodexdesc = was du in Codex getippt hast, die Antwort davor und die letzte Antwort jeder Sitzung
windows.agents.automationwarning = nutze das nur für Sitzungen, in die du selbst tippst. vermeide es, wenn ein anderes Tool { $agent } hier steuert oder umhüllt, da automatisierte Eingaben genauso aussehen wie deine.
windows.agents.checking = Sitzungen werden geprüft…
windows.agents.checkingdetail = deine { $agent }-Sitzungen werden geprüft…
windows.agents.choicehelper = mit "eingeschaltet lassen" geht dein vorhandener Verlauf in dein Journal, und die Quelle bleibt für neue Sitzungen an. mit "einmal importieren" holst du deinen vorhandenen Verlauf einmal herein, und sie bleibt aus.
windows.agents.claudecodebreath = die solstone-App nimmt entgegen, was du in Claude Code getippt hast, zusammen mit der Antwort davor. die letzte Antwort jeder Sitzung nimmt sie entgegen, sobald die Sitzung 30 Minuten lang ruhig war. all das geht in dein Journal. Tool-Ausgaben sowie nicht interaktive oder SDK-Sitzungen bleiben draußen. Prompts, die älter sind als die aufbewahrten Transkripte von Claude Code, kommen ohne Antworten an.
windows.agents.codexbreath = die solstone-App nimmt entgegen, was du in Codex getippt hast, zusammen mit der Antwort davor. die letzte Antwort jeder Sitzung nimmt sie entgegen, sobald die Sitzung 30 Minuten lang ruhig war. all das geht in dein Journal. Tool-Ausgaben sowie nicht interaktive oder SDK-Sitzungen bleiben draußen.
windows.agents.importing = Verlauf wird importiert…
windows.agents.importingdetail = dein { $agent }-Verlauf wird importiert…
windows.agents.importonce = einmal importieren
windows.agents.keepon = eingeschaltet lassen
windows.agents.paused = pausiert, solange die solstone-App pausiert ist.
windows.agents.staysinjournal = was bereits in deinem Journal ist, bleibt dort, wenn du das ausschaltest.
windows.agents.trouble = Probleme mit deinen { $agent }-Sitzungen. prüfe, ob deine { $agent }-Sitzungsprotokolle lesbar sind und dein Journal erreichbar sowie auf dem neuesten Stand ist, und versuch es dann noch einmal.
windows.agents.troublesub = konnte nicht abgeschlossen werden
windows.agents.turnoff = ausschalten
windows.agents.waiting = { $count ->
    [one] 1 wartet auf den Abgleich
   *[other] { $display } warten auf den Abgleich
}
windows.audio.enablemics = Mikrofone wieder einschalten
windows.audio.micfaultdetail = die Mikrofon-Annahme wurde nach erneuten Versuchen gestoppt. prüfe deine Mikrofonverbindung und starte die Annahme neu.
windows.audio.micfaulttile = Mikrofon-Annahme gestoppt.
windows.audio.micsdisabled = alle Mikrofone sind ausgeschaltet.
windows.audio.soundfaultdetail = die Computerton-Annahme wurde nach erneuten Versuchen gestoppt. prüfe deine Tonausgabe und starte die Annahme neu.
windows.audio.soundfaulttile = Computerton-Annahme gestoppt.
windows.browser.storagefailed = die Browserseiten auf diesem PC konnten nicht gelesen werden. nichts wurde entfernt.
windows.glow.close.a11y = Glow schließen
windows.glow.editor.placeholder.a11y = getippter Gedanke
windows.glow.guide.desktop.body = im Sprachmodus ist dein Mikrofon an, und was du teilst, geht direkt in dein Journal. Glows bringen deinem Journal außerdem deine eigene Stimme bei.
windows.glow.guide.desktop.cta = verstanden
windows.glow.guide.desktop.title = so funktioniert Glow
windows.glow.guide.footer.desktop = Tippen schaltet das Mikrofon stumm. Wegwechseln, Minimieren oder Sperren des Bildschirms beendet den Glow ebenfalls.
windows.glow.guide.footer.shortcuts.desktop = du kannst in den Glow-Einstellungen auch ein Tastenkürzel festlegen, um einen Glow von überall zu öffnen.
windows.glow.guide.motion.pause.a11y = Animationen pausieren
windows.glow.guide.motion.play.a11y = Animationen abspielen
windows.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W oder oben rechts auf × zeigen
windows.glow.guide.tile.finish.title = beenden
windows.glow.guide.tile.open.caption.windows = Ctrl+G in der App · Infobereich
windows.glow.guide.tile.open.title = Glow öffnen
windows.glow.guide.tile.type.caption.desktop = in die Mitte klicken oder lostippen
windows.glow.guide.tile.type.title = stattdessen tippen
windows.glow.guide.tile.voice.caption.winlinux = auf den Rand klicken oder Ctrl+Shift+M
windows.glow.guide.tile.voice.title = zurück zum Sprechen
windows.glow.menu.item = Glow öffnen
windows.glow.mode.type.a11y = zum Tippen wechseln
windows.glow.mode.voice.a11y = zum Sprechen wechseln
windows.glow.name = Glow
windows.glow.settings.guide.button = zeigen, wie Glow funktioniert
windows.glow.settings.inputs.heading = Eingänge
windows.glow.settings.mic.default = Systemstandard
windows.glow.settings.mic.denied = Mikrofonzugriff ist aus
windows.glow.settings.mic.label = Mikrofon
windows.glow.settings.mic.listfailed = Mikrofone konnten nicht aufgelistet werden
windows.glow.settings.mic.none = kein Mikrofon gefunden
windows.glow.settings.mic.selectedmissing = { $name } ist nicht verbunden
windows.glow.settings.openossettings = Einstellungen öffnen
windows.glow.settings.savefailed = deine Glow-Einstellungen konnten nicht gespeichert werden. versuch es in einem Moment noch einmal.
windows.glow.settings.scene.garden = Garten
windows.glow.settings.scene.heading = Szene
windows.glow.settings.scene.stars = Sterne
windows.glow.settings.sensitivity.heading = Stimmempfindlichkeit
windows.glow.settings.sensitivity.help = wie stark die Szene auf eine leise Stimme reagiert.
windows.glow.settings.sensitivity.reset = auf 3x zurücksetzen
windows.glow.settings.shortcut.heading = Tastenkürzel
windows.glow.settings.shortcut.help = öffne einen Glow von überall auf diesem Computer.
windows.glow.settings.title = Glow
windows.glow.state.micdenied.desktop = Mikrofon ist aus · nur Tippen
windows.glow.state.miclost = Mikrofon getrennt · zum Tippen gewechselt
windows.glow.state.micmissing = kein Mikrofon gefunden · nur Tippen
windows.glow.state.micselectedmissing = gewähltes Mikrofon nicht verbunden · nur Tippen
windows.glow.state.micunavailable = Mikrofon nicht verfügbar · nur Tippen
windows.glow.state.notready = Glow ist auf diesem Gerät noch nicht bereit. er muss noch die Einrichtung aus deinem Journal abschließen.
windows.glow.state.notready.retry = erneut versuchen
windows.glow.state.openfailed = Glow konnte gerade nicht geöffnet werden. versuch es in einem Moment noch einmal.
windows.glow.state.savefailed.generic = ein Glow konnte auf diesem Gerät nicht gespeichert werden. versuch es in einem Moment noch einmal.
windows.glow.state.savefailed.storagefull = ein Glow konnte nicht gespeichert werden, weil der Speicher voll ist. gib auf diesem Gerät Speicherplatz frei und versuch es noch einmal.
windows.glow.state.sendconflict = ein Glow konnte nicht zu deinem Journal hinzugefügt werden und blieb auf diesem Gerät.
windows.home.tile.a11y.hint = öffnet diese Kachel
windows.home.tile.a11y.kind = Kachel
windows.home.tile.a11y.moved = auf Platz { $position } von { $count } verschoben
windows.home.tile.menu.earlier = nach vorne verschieben
windows.home.tile.menu.later = nach hinten verschieben
windows.home.tile.menu.unpin = von Start entfernen
windows.home.tile.offline = öffnet sich bei Verbindung
windows.home.tile.origin.agent = erstellt von { $agent }
windows.home.tile.origin.file = aus einer Datei hinzugefügt
windows.home.tile.origin.record = von @{ $handle }
windows.home.tile.origin.record.nohandle = eine öffentliche Kachel
windows.local.confirm = wenn du bestätigst, gehen deine wartenden Erinnerungen in dieses Journal.
windows.local.create = dein Journal erstellen
windows.local.demodevices = Geräte
windows.local.demonetwork = Netzwerk
windows.local.demopair = Gerät koppeln
windows.local.demowhere = zeig mir, wo
windows.local.dependency = verbinde dein Journal, um das einzurichten. in der Zwischenzeit kannst du weiter Erinnerungen auf diesem Gerät sammeln.
windows.local.existing = ich habe schon ein Journal
windows.local.failed = die Einrichtungsseite konnte auf diesem Computer nicht geöffnet werden. du kannst den Link unten kopieren.
windows.local.help = öffne das Dashboard deines Journals auf dem Computer, auf dem es läuft, oder auf einem bereits damit gekoppelten Gerät. auf einem schmalen Bildschirm starte über "mehr". scrolle in der Ansicht Netzwerk zu Geräte und wähle "Gerät koppeln".
windows.local.history = verbinde zuerst dein Journal, damit du nur einmal wählen musst, wie weit es zurückgehen soll.
windows.local.incomplete = Audio- und Bildschirmerinnerungen fehlen in dieser Anzahl möglicherweise, bis du dich verbindest.
windows.local.intro = du kannst jetzt starten. deine Erinnerungen warten auf diesem Gerät, bis du dein Journal verbindest.
windows.local.legendbook = in deinem Journal
windows.local.legenddevice = auf diesem Gerät
windows.local.legendplay = Animation erneut abspielen
windows.local.link = verbinde dein Journal, um diesen Link zu öffnen.
windows.local.save = deine Auswahl konnte auf diesem Gerät nicht gespeichert werden. versuch es noch einmal.
windows.local.start = lass uns mit dem Erinnern beginnen
windows.local.wait = deine Erinnerungen warten auf diesem Gerät, bis du dein Journal verbindest.
windows.local.waiting = { $count ->
        [one] { $display } Erinnerung wartet
       *[other] { $display } Erinnerungen warten
}
windows.local.welcome = willkommen bei solstone.
windows.notices.apionly = der Benachrichtigungsverlauf ist in deinem Journal noch nicht bereit. aktualisiere dein Journal, um ihn hier zu öffnen.
windows.notices.body = öffne die Benachrichtigungen in deinem Journal.
windows.notices.denied = Windows-Benachrichtigungen sind für solstone aus. öffne Einstellungen > System > Benachrichtigungen, um sie einzuschalten.
windows.notices.deniedcta = Windows-Einstellungen öffnen
windows.notices.device.offline.body = alles Gespeicherte bleibt auf diesem PC, solange dein Journal nicht erreichbar ist.
windows.notices.device.offline.recovered = dieser PC hat sich wieder verbunden, sobald dein Journal wieder erreichbar war.
windows.notices.device.offline.title = dieser PC konnte dein Journal nicht erreichen
windows.notices.device.permission.body = Windows hat den Zugriff auf eine Quelle blockiert. prüfe deine Quellen und die Windows-Datenschutzeinstellungen.
windows.notices.device.permission.recovered = die Berechtigungswarnung ist verschwunden. prüfe deine Quellen, um zu sehen, was an ist.
windows.notices.device.permission.title = eine Quelle auf diesem PC brauchte eine Berechtigung
windows.notices.device.resolved = gelöst
windows.notices.device.stopped.body = bei der Annahme gab es ein Problem. prüfe das solstone-Symbol in der Taskleiste, falls es sich nicht von selbst geklärt hat.
windows.notices.device.stopped.recovered = das Problem hat sich geklärt und die Annahme wurde fortgesetzt.
windows.notices.device.stopped.title = bei der Annahme auf diesem PC gab es ein Problem
windows.notices.history = Benachrichtigungsverlauf
windows.notices.locked = dein Journal ist gesperrt. öffne es, um es zu entsperren und Benachrichtigungen zu lesen.
windows.notices.off = aus. du kannst den Benachrichtigungsverlauf trotzdem jederzeit öffnen.
windows.notices.offline = dein Journal ist gerade nicht erreichbar.
windows.notices.older = aktualisiere dein Journal, um den Benachrichtigungsverlauf zu lesen.
windows.notices.on = an. neue Benachrichtigungen erscheinen unter Windows und verschwinden beim nächsten Abgleich, nachdem du sie anderswo gelesen hast.
windows.notices.open = Benachrichtigungsverlauf öffnen
windows.notices.recovery = diese Benachrichtigung konnte nicht geöffnet werden. öffne den Benachrichtigungsverlauf, um sie zu sehen.
windows.notices.section = Benachrichtigungen
windows.notices.toggle = Benachrichtigungen auf diesem PC
windows.notices.unpaired = kopple zuerst ein Journal, um den Benachrichtigungsverlauf zu lesen.
windows.pill.syncinglinger = wird abgeglichen
windows.screen.activitydegradeddetail = die Desktop-Aktivitäts-Annahme wurde auf diesem PC gestoppt. schalte Desktop-Aktivität aus, wenn du sie gerade nicht brauchst.
windows.screen.activityfaultdetail = die Desktop-Aktivitäts-Annahme wurde nach erneuten Versuchen gestoppt. starte die Annahme neu, um es noch einmal zu versuchen.
windows.screen.activityfaulttile = Desktop-Aktivitäts-Annahme gestoppt.
windows.screen.faultdetail = die Bildschirm-Annahme wurde nach erneuten Versuchen gestoppt. starte die Annahme neu, um es noch einmal zu versuchen.
windows.screen.faulttile = Bildschirm-Annahme gestoppt.
windows.screen.policyfaultdetail = die Bildschirm-Annahme sowie App-, Fenster- und Seitendetails stoppen, solange deine Liste ausgelassener Elemente nicht gelesen werden kann. setze sie auf die Standardliste zurück.
windows.screen.policyfaulttile = deine Liste ausgelassener Elemente konnte nicht gelesen werden.
windows.screen.resetexclusions = Liste ausgelassener Elemente zurücksetzen
windows.screen.resetexclusionsfailed = deine Liste ausgelassener Elemente konnte nicht gespeichert werden. prüfe den freien Speicherplatz auf diesem PC und versuch es noch einmal.
windows.screen.turnoffactivity = Desktop-Aktivität ausschalten
windows.screenshots.unreadable = { $folder } kann nicht gelesen werden.
windows.technical.listfailed = zurückgehaltene Elemente konnten gerade nicht gelesen werden.
windows.technical.onthisdevice = auf diesem PC
windows.technical.quarantinenote = Elemente, die nicht fertig gespeichert werden oder nicht in dein Journal gehen konnten. sie bleiben hier, solange du sie nicht löschst.
windows.technical.remove = löschen
windows.technical.removeconfirm = von diesem PC löschen?
windows.technical.removefailed = dieses Element konnte gerade nicht gelöscht werden.
windows.tile.menu.manage = in Kacheln verwalten
windows.tile.menu.moreoptions = weitere Optionen
windows.tile.menu.reload = neu laden
windows.tile.menu.reloadtile = Kachel neu laden
windows.tile.notice.busy = zu viele Kacheln sind in deinem Journal offen. schließe eine, die du nicht nutzt, oder versuch es später noch einmal.
windows.tile.notice.caption = Kacheln
windows.tile.notice.closed = diese Kachel wurde geschlossen. öffne sie erneut auf Start, wenn sie noch dort ist.
windows.tile.notice.gate = Kacheln benötigen eine neuere Version von Microsoft Edge WebView2 zum Öffnen.
windows.tile.notice.offline = dein Journal ist gerade nicht erreichbar. verbinde dich erneut, um diese Kachel zu öffnen.
windows.tile.notice.unpaired = verbinde dein Journal, um diese Kachel zu öffnen.
windows.tile.window.title = { $name } · { $origin }
windows.tray.connectedallcaughtup = verbunden · alles auf dem neuesten Stand
windows.ui.syncingtoyourjournal = wird mit deinem Journal abgeglichen…
windows.ui.takeoutphotos.interrupted.journalerror.title = Import braucht Aufmerksamkeit
windows.ui.whatiswaiting = was wartet

windows.addmore.needsjournal = braucht ein Journal
windows.local.connectsubmit = verbinden
windows.local.doorcreate = Journal einrichten
windows.local.doorhaveone = ich habe schon eins
windows.local.doorhaveonesub = Kopplungslink aus deinem Journal einfügen
windows.local.pairinglink = Kopplungslink
windows.local.pasteplaceholder = Kopplungslink einfügen
windows.ui.amountsince = { $total }, seit { $date }

windows.exclusions.redactedcount = { $count ->
    [one] { $display } weiteres hat dein Journal mit geschwärztem ausgeschlossenem Fenster erreicht
   *[other] { $display } weitere haben dein Journal mit geschwärztem ausgeschlossenem Fenster erreicht
    }

windows.folders.oncount = { $count ->
    [one] { $count } an
   *[other] { $count } an
    }

windows.folders.pageprogresscount = { $count ->
    [one] { $done } von { $total } Element in deinem Journal
   *[other] { $done } von { $total } Elementen in deinem Journal
    }

windows.folders.pausedcount = { $count ->
    [one] { $count } pausiert
   *[other] { $count } pausiert
    }

windows.folders.tileprogresscount = { $count ->
    [one] { $folder } · { $done } von { $total } in deinem Journal
   *[other] { $folder } · { $done } von { $total } in deinem Journal
    }

windows.folders.waitingcount = { $count ->
    [one] { $display } wartet auf den Abgleich
   *[other] { $display } warten auf den Abgleich
    }

windows.home.allpausedcount = { $count ->
    [one] pausiert ({ $display })
   *[other] pausiert ({ $display })
    }

windows.home.allrunningcount = { $count ->
    [one] läuft ruhig ({ $display })
   *[other] laufen ruhig ({ $display })
    }

windows.home.pausedcount = { $count ->
    [one] { $display } pausiert
   *[other] { $display } pausiert
    }

windows.home.runningcount = { $count ->
    [one] { $display } läuft ruhig
   *[other] { $display } laufen ruhig
    }

windows.home.runningpausedpair = { $running }, { $paused }

windows.import.tilesendingqueued = { $count ->
    [one] { $sent } von { $total } · { $count } weitere wartet
   *[other] { $sent } von { $total } · { $count } weitere warten
    }

windows.import.waitingcount = { $count ->
    [one] { $count } wartet
   *[other] { $count } warten
    }

windows.pill.heldwaitingcount = { $count ->
    [one] die mark bestätigen · { $count } wartet
   *[other] die mark bestätigen · { $count } warten
    }

windows.pill.offlinewaitingcount = { $count ->
    [one] offline · { $count } wartet
   *[other] offline · { $count } warten
    }

windows.pill.readytoreviewcount = { $count ->
    [one] { $count } bereit zum Prüfen
   *[other] { $count } bereit zum Prüfen
    }

windows.pill.refusedwaitingcount = { $count ->
    [one] erneut koppeln · { $count } wartet
   *[other] erneut koppeln · { $count } warten
    }

windows.pill.syncingcount = { $count ->
    [one] { $count } wird abgeglichen
   *[other] { $count } werden abgeglichen
    }

windows.pill.syncpausedwaitingcount = { $count ->
    [one] Abgleich pausiert · { $count } wartet
   *[other] Abgleich pausiert · { $count } warten
    }

windows.pill.waitingcount = { $count ->
    [one] { $count } wartet
   *[other] { $count } warten
    }

windows.technical.refusedcount = { $count ->
    [one] { $count } wartet länger vor dem nächsten Versuch.
   *[other] { $count } warten länger vor dem nächsten Versuch.
    }

windows.tray.connectedwaitingcount = { $count ->
    [one] verbunden · { $count } wartet
   *[other] verbunden · { $count } warten
    }

windows.ui.deliveredcount = { $count ->
    [one] { $count } zugestellt
   *[other] { $count } zugestellt
    }

windows.ui.hourscount = { $count ->
    [one] { $count } h
   *[other] { $count } h
    }

windows.ui.minutescount = { $count ->
    [one] { $count } min
   *[other] { $count } min
    }

windows.ui.notesinjournal = { $count ->
    [one] { $sent } von { $found } Notiz in deinem Journal
   *[other] { $sent } von { $found } Notizen in deinem Journal
    }

windows.ui.pausedhoursleft = { $count ->
    [one] pausiert, noch { $count } h
   *[other] pausiert, noch { $count } h
    }

windows.ui.pausedhoursminutesleft = pausiert, noch { $hours } { $minutes }

windows.ui.pausedminutesleft = { $count ->
    [one] pausiert, noch { $count } min
   *[other] pausiert, noch { $count } min
    }

windows.ui.pendingcount = { $count ->
    [one] { $count } ausstehend
   *[other] { $count } ausstehend
    }

windows.ui.screenshotsinjournal = { $count ->
    [one] { $done } von { $total } Bildschirmfoto in deinem Journal
   *[other] { $done } von { $total } Bildschirmfotos in deinem Journal
    }

windows.ui.waitingsynccount = { $count ->
    [one] { $count } wartet auf den Abgleich
   *[other] { $count } warten auf den Abgleich
    }

windows.folders.overlapfact.folder = überschneidet sich mit deinem Ordner "{ $name }".

windows.folders.overlapfact.obsidian = überschneidet sich mit deinem Obsidian-Vault ({ $name }).

windows.folders.overlapfact.screenshots = überschneidet sich mit deinem Ordner für Bildschirmfotos ({ $name }).

windows.folders.overlapheading.folder = dieser Ordner überschneidet sich mit deinem Ordner "{ $name }".

windows.folders.overlapheading.obsidian = dieser Ordner überschneidet sich mit deinem Obsidian-Vault ({ $name }).

windows.folders.overlapheading.screenshots = dieser Ordner überschneidet sich mit deinem Ordner für Bildschirmfotos ({ $name }).

windows.folders.previewfrom = ab { $date }

windows.ui.key.alt = Alt

windows.ui.key.ctrl = Strg

windows.ui.key.shift = Umschalt

windows.ui.key.space = Leertaste

windows.ui.key.win = Win

windows.window.exitfullscreen = Vollbildmodus beenden

windows.ui.goodlateafternoon = guten Tag

windows.browser.reopenfailed = erneut versucht, und die Browserseiten auf diesem PC konnten immer noch nicht gelesen werden.

windows.local.saveretrying = dieses Gerät konnte deine Auswahl noch nicht speichern. deine Auswahl gilt hier weiter, und die solstone-App versucht weiter, sie zu speichern.

windows.updates.lastcheckedunknown = Zeitpunkt der letzten Prüfung unbekannt

windows.folders.software.confirmaction = übernehmen

windows.folders.software.confirmbody = alles darin, was den gewählten Typen und dem Zeitraum entspricht, wird in dein Journal übernommen. das können tausende Dateien sein, und sie bleiben dort, wenn du das später ausschaltest.

windows.folders.software.confirmtitle = Softwarepakete übernehmen?

windows.folders.software.heading = Softwarepakete

windows.folders.software.leftout = ausgelassene Softwarepakete

windows.folders.software.offnote = Toolkits, Code-Bibliotheken und Build-Ausgaben sind meist nicht deine eigene Arbeit und bleiben daher ausgelassen, sofern du das nicht einschaltest.

windows.folders.software.onnote = Toolkits, Code-Bibliotheken und Build-Ausgaben werden ebenfalls übernommen, aber nur, was den gewählten Typen und dem Zeitraum entspricht.

windows.folders.software.showall = alle { $count } anzeigen

windows.folders.software.staysnote = was schon in deinem Journal ist, bleibt dort.

windows.folders.software.toggle = Softwarepakete übernehmen

windows.local.home = gib deinen Erinnerungen ein Zuhause

windows.local.homeconnected = dein Journal ist verbunden

windows.local.homefilling = deine Erinnerungen gehen ins Journal

windows.local.homeinvite = schalte jederzeit eine Quelle ein. was hereinkommt, wartet auf diesem Gerät, bis du dein Journal verbindest.

windows.local.homeleft = { $count ->
    [one] { $display } geht noch ins Journal
   *[other] { $display } gehen noch ins Journal
}

windows.local.homewaiting = { $count ->
    [one] { $display } Erinnerung wartet auf dein Journal
   *[other] { $display } Erinnerungen warten auf dein Journal
}

windows.local.homewaitingline = sobald dein Journal verbunden ist, geht alles, was wartet, hinein.

windows.reopen.again = versuch es noch einmal, diese Seite neu zu öffnen.

windows.reopen.check = prüfe, ob dein Journal läuft. falls es auf einem anderen Computer liegt, prüfe, ob beide Computer online sind.

windows.reopen.closed = die Seite hat sich wieder geschlossen, bevor sie sich erneut öffnen konnte.

windows.reopen.hide = Details ausblenden

windows.reopen.page = diese Seite lässt sich nicht öffnen

windows.reopen.preview = Windows konnte keine neue Vorschau der Seite anzeigen.

windows.reopen.timeout = die Seite hat nicht rechtzeitig geantwortet.

windows.reopen.unverified = die Seite konnte nicht bestätigen, dass sie bereit zur Anzeige ist.

windows.ui.nothingwaitingtosync = nichts wartet auf den Abgleich

windows.glow.guide.desktop.body.micdenied = Mikrofonzugriff ist aus, daher öffnet sich ein Glow im Tippmodus. was du tippst, geht direkt in dein Journal.
