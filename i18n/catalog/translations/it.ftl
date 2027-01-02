windows.about.app = app di windows

windows.about.dayago = { $count ->
        [one] { $count } giorno fa
        [many] { $count } di giorni fa
       *[other] { $count } giorni fa
    }

windows.about.hourago = { $count ->
        [one] { $count } ora fa
        [many] { $count } di ore fa
       *[other] { $count } ore fa
    }

windows.about.journal = diario

windows.about.justnow = proprio ora

windows.about.lastseen = { $line } · visto l'ultima volta { $age }

windows.about.line0 = { $label } { $version }

windows.about.line1 = { $label } { $version } ({ $build })

windows.about.line2 = { $label } { $version } · { $platform }

windows.about.line3 = { $label } { $version } ({ $build }) · { $platform }

windows.about.line4 = { $label } { $version } · { $arch }

windows.about.line5 = { $label } { $version } ({ $build }) · { $arch }

windows.about.line6 = { $label } { $version } · { $platform } · { $arch }

windows.about.line7 = { $label } { $version } ({ $build }) · { $platform } · { $arch }

windows.about.minuteago = { $count ->
        [one] { $count } minuto fa
        [many] { $count } di minuti fa
       *[other] { $count } minuti fa
    }

windows.about.unknown = versione del diario sconosciuta

windows.browser.discarded = scartato

windows.desktop.shared.about.journalunknown = versione del diario sconosciuta

windows.desktop.shared.about.opensourcelocalfirst = open source, local-first.

windows.desktop.shared.about.pendingsettingstab = diario

windows.desktop.shared.about.setupwelcomebody1 = l'app di solstone prende ciò che condividi con lei, e tutto va nel tuo diario.

windows.desktop.shared.about.textcontent = copia

windows.desktop.shared.about.textcontent2 = non è stato possibile copiare. seleziona il testo e copialo.

windows.desktop.shared.app.aboutsolstone = informazioni su solstone

windows.desktop.shared.app.emptytext = ancora niente

windows.desktop.shared.app.frontendorigin = impostazioni

windows.desktop.shared.app.justnow = proprio ora

windows.desktop.shared.app.microphonemodeoff = disattivato

windows.desktop.shared.app.notpaired = non abbinato

windows.desktop.shared.app.offlinetitle = non è stato possibile connettersi al tuo diario

windows.desktop.shared.app.settingsdiagnosticson = attivo

windows.desktop.shared.app.sourcestitle = fonti

windows.desktop.shared.copy.audiosourcesystem = audio di sistema

windows.desktop.shared.copy.checkagain = controlla di nuovo

windows.desktop.shared.copy.choosedevice = scegli un dispositivo

windows.desktop.shared.copy.decidingtitle = salvataggio della tua scelta in corso

windows.desktop.shared.copy.decisionrefusedbody = il tuo diario non ha potuto applicare questa scelta. la tua connessione attuale funziona ancora.

windows.desktop.shared.copy.decisionrefusedtitle = la scelta richiede attenzione

windows.desktop.shared.copy.decisionunknownbody = il tuo diario non ha ancora confermato il risultato.

windows.desktop.shared.copy.decisionunknowntitle = controllo della tua scelta in corso

windows.desktop.shared.copy.deferchoice = non ora

windows.desktop.shared.copy.journalmarkconfirmbutton = sì, questo è il mio diario

windows.desktop.shared.copy.journalmarkconfirmquestion = corrisponde al tuo diario?

windows.desktop.shared.copy.journalmarkmismatchbutton = non corrisponde

windows.desktop.shared.copy.journalmarkunverifiedcancelbutton = annulla l'abbinamento

windows.desktop.shared.copy.journalmarkunverifiedcontinuebutton = continua comunque

windows.desktop.shared.copy.journalmarkunverifiedtitle = non è stato possibile verificare

windows.desktop.shared.copy.keepboth = tieni entrambi

windows.desktop.shared.copy.listunavailablebody = non è stato possibile caricare i dispositivi nel tuo diario. riprova quando ci si può connettere al tuo diario.

windows.desktop.shared.copy.listunavailabletitle = dispositivi non disponibili

windows.desktop.shared.copy.offlinebody = tutto ciò che è in attesa di invio resta su questo PC. riprova quando il tuo diario è raggiungibile.

windows.desktop.shared.copy.pickerempty = nessun altro dispositivo abbinato

windows.desktop.shared.copy.replaceconfirmbody = questo PC assume il nome e la cronologia del dispositivo selezionato nel tuo diario. il dispositivo selezionato perderà l'accesso al tuo diario.

windows.desktop.shared.copy.replaceconfirmtitle = sostituisci "{ $selecteddevicelabel }"?

windows.desktop.shared.copy.replaceconfirmtitlefallback = sostituisci il dispositivo selezionato?

windows.desktop.shared.copy.replacedevice = sostituisci il dispositivo

windows.desktop.shared.copy.replaceofferbody = puoi tenere entrambi o scegliere quale dispositivo sostituire con questo.

windows.desktop.shared.copy.replaceoffertitle = questo sostituisce uno dei tuoi dispositivi?

windows.desktop.shared.copy.settingsjournalopen = apri il diario

windows.desktop.shared.copy.settingslogexportsave = salva una copia…

windows.desktop.shared.copy.settingslogexporttitle = registri recenti

windows.desktop.shared.copy.settingstabattentiona11y = richiede attenzione

windows.desktop.shared.copy.settingstabupdatesdonea11y = solstone è aggiornato

windows.desktop.shared.copy.setupapplabel = l'app di solstone

windows.desktop.shared.copy.setupback = indietro

windows.desktop.shared.copy.setupconnectedtoyourjournal = connesso al tuo diario

windows.desktop.shared.copy.setupcontinue = continua

windows.desktop.shared.copy.setupjournalcardheading = il tuo diario

windows.desktop.shared.copy.setupmicrophoneheadline = condividi le tue conversazioni

windows.desktop.shared.copy.setupopenyourjournal = apri il tuo diario

windows.desktop.shared.copy.setupscreenframecaption = il tuo schermo, un momento fa

windows.desktop.shared.copy.setupwelcomebody2 = il tuo diario è sempre privato, solo tuo.

windows.desktop.shared.copy.setupwindowtitle = configura solstone

windows.desktop.shared.copy.sourcesbrowserconnectednow = attivo

windows.desktop.shared.copy.sourcesbrowserdiscard = scarta pagine che non entrano nel tuo diario

windows.desktop.shared.copy.sourcesbrowserdiscardcommit = scarta le pagine

windows.desktop.shared.copy.sourcesbrowserdiscardconfirm = le pagine del browser che non entrano nel tuo diario, anche quando è connesso, saranno eliminate da questo PC.

windows.desktop.shared.copy.sourcesbrowserheld = non si stanno prendendo nuove pagine del browser ora.

windows.desktop.shared.copy.sourcesbrowserpages = pagine del browser

windows.desktop.shared.copy.storageunavailablebody = questo PC non ha potuto leggere la connessione salvata. niente di ciò che è in attesa di invio è stato rimosso.

windows.desktop.shared.copy.storageunavailabletitle = connessione salvata non disponibile

windows.desktop.shared.copy.targetmissingbody = quel dispositivo non è più elencato nel tuo diario. scegli un altro dispositivo, oppure tieni entrambi.

windows.desktop.shared.copy.targetmissingtitle = dispositivo non più disponibile

windows.desktop.shared.copy.technicaldetails = dettagli tecnici

windows.desktop.shared.copy.text = { $value } · { $value2 }

windows.desktop.shared.copy.tryagain = riprova

windows.desktop.shared.settings.add = aggiungi

windows.desktop.shared.settings.excludedapps = app escluse

windows.desktop.shared.settings.gethelp = ottieni aiuto

windows.desktop.shared.settings.help = aiuto

windows.desktop.shared.settings.reportaproblem = segnala un problema

windows.desktop.shared.settings.textcontent = riprova

windows.desktop.shared.settings.updates = aggiornamenti

windows.desktop.shared.settings.windowtitles = titoli delle finestre

windows.desktop.shared.setup.cancel = annulla

windows.desktop.shared.setup.pair = abbina

windows.desktop.shared.setup.startatlogin = avvia all'accesso

windows.desktop.shared.setup.wizardpausefailure = pausa

windows.desktop.shared.setup.wizardpausefailure2 = riprendi

windows.desktop.shared.updates.automaticupdates = aggiornamenti automatici

windows.desktop.shared.updates.checkforupdatesautomatically = cerca aggiornamenti automaticamente

windows.desktop.shared.updates.checknow = controlla ora

windows.desktop.shared.updates.dismiss = ignora

windows.desktop.shared.updates.download = scarica

windows.desktop.shared.updates.downloadupdatesinthebackground = scarica gli aggiornamenti in secondo piano

windows.desktop.shared.updates.everyday = ogni giorno

windows.desktop.shared.updates.everymonth = ogni mese

windows.desktop.shared.updates.everyweek = ogni settimana

windows.desktop.shared.updates.howoften = ogni quanto

windows.desktop.shared.updates.nevercheckedforupdates = aggiornamenti mai cercati

windows.desktop.shared.updates.textcontent = leggi le note complete online

windows.desktop.shared.updates.whatsnew = novità

windows.exclusions.activity = { $count ->
    [one] { $display } fotogramma tenuto fuori dal tuo diario in questa sessione
    [many] { $display } di fotogrammi tenuti fuori dal tuo diario in questa sessione
   *[other] { $display } fotogrammi tenuti fuori dal tuo diario in questa sessione
}

windows.import.allhistory = tutta la cronologia delle importazioni nel tuo diario

windows.import.expiredword = scaduta

windows.import.holdoffline = in attesa che il tuo diario si riconnetta.

windows.import.intro = aggiunge qualsiasi file che scegli qui o rilasci su questa finestra. il tuo diario capisce che cos'è.

windows.import.morehelper = guide, opzioni e cronologia delle importazioni nel tuo diario

windows.import.readytoreviewword = pronta da rivedere

windows.import.recenta11y = { $name }, arrivato nel tuo diario, { $relative }. apri nel tuo diario.

windows.import.recentmeta = arrivato nel tuo diario · { $relative }

windows.import.removereadybody = questo rimuove la copia su questo dispositivo. la copia in attesa nel tuo diario resta lì finché non la scarti o non scade.

windows.import.reviewaction = rivedi nel tuo diario

windows.import.reviewactiona11y = rivedi { $name } nel tuo diario

windows.import.reviewdetail = salvato nel tuo diario. apri l'anteprima e conferma per iniziare.

windows.import.reviewdetailbody = salvato nel tuo diario. rivedi entro un'ora, prima che il tuo diario rimuova la copia in attesa.

windows.import.reviewexpired = la copia in attesa nel tuo diario è scaduta. questo dispositivo tiene ancora il file.

windows.import.rowsending = invio al tuo diario in corso…

windows.import.sectionreview = in attesa della tua revisione

windows.import.sendagainaction = invia di nuovo per rivedere

windows.import.sendagainactiona11y = invia di nuovo { $name } per rivederlo

windows.import.statusattentionheadline = le importazioni richiedono la tua attenzione

windows.import.statusattentionsub = apri l'importazione per vedere il motivo.

windows.import.statusreviewheadline = { $count ->
    [one] { $display } importazione pronta da rivedere
    [many] { $display } di importazioni pronte da rivedere
   *[other] { $display } importazioni pronte da rivedere
}

windows.import.statusreviewsub = apri l'importazione per rivedere e iniziare.

windows.import.tilea11y = importazione, { $state }. { $sub }.

windows.import.tilereadycount = { $display } pronti nel tuo diario

windows.import.tilesendingcount = { $count ->
    [one] { $display } file
    [many] { $display } di file
   *[other] { $display } file
}

windows.import.tilewaitingjournal = in attesa del tuo diario

windows.logs.availablelogsareshownbelowcheckthe = qui sotto trovi i registri disponibili. controlla nelle note se manca qualcosa prima di salvare una copia.

windows.logs.copysaved = copia salvata.

windows.logs.couldntreadthelogfilestry = non è stato possibile leggere i file di registro. riprova.

windows.logs.nologfilesareavailableyettry = non ci sono ancora file di registro. riprova dopo aver usato l'app.

windows.logs.norecentlogsareavailableyettry = non ci sono ancora registri recenti. riprova dopo aver usato l'app.

windows.logs.readthelogsbelowthenchoosewhether = leggi i registri sotto, poi scegli se salvare una copia.

windows.logs.textcontent = leggi i registri recenti dell'app di solstone prima di salvare una copia per un rapporto di supporto. niente viene inviato da qui.

windows.logs.textcontent2 = leggi i registri recenti

windows.logs.textcontent3 = lettura dei registri in corso…

windows.logs.textcontent4 = non è stato possibile leggere i registri. riprova.

windows.logs.textcontent5 = non è stato possibile salvare la copia. prova a salvarla in un'altra cartella.

windows.notice.everythingsavedonthispcisgoing = tutto ciò che è salvato su questo PC sta arrivando nel tuo diario.

windows.notice.everythingyouturnedonisgoinginto = tutto ciò che hai attivato sta tornando ad arrivare nel tuo diario.

windows.notice.intakeisrunningagain = la ricezione è di nuovo in esecuzione

windows.notice.intakeranintoaproblem = la ricezione ha avuto un problema

windows.notice.itsgoingintoyourjournalagain = sta di nuovo andando nel tuo diario.

windows.notice.solstoneisstilloneverythingissaved = solstone è ancora attivo. tutto è salvato su questo PC e va nel tuo diario quando è di nuovo raggiungibile.

windows.notice.theisback = { $value }: di nuovo disponibile

windows.notice.theneedsyourpermission = { $value }: serve il tuo permesso

windows.notice.thesolstoneiconinthetaskbarsays = l'icona di solstone nella barra delle applicazioni ti indica che cosa non va.

windows.notice.windowsprivacysettingsareblockingitturn = le impostazioni di privacy di windows lo bloccano. attiva l'accesso per le app desktop ({ $value }), e va di nuovo nel tuo diario.

windows.notice.yourjournalisbackinreach = il tuo diario è di nuovo raggiungibile

windows.notice.yourjournalisoutofreach = il tuo diario non è raggiungibile

windows.obsidian.chooseobsidianvault = scegli il tuo vault di Obsidian

windows.obsidian.vault = vault

windows.obsidian.warning = il tuo diario ha già un vault chiamato { $vault } da un altro dispositivo. se continui, le modifiche di entrambi i dispositivi vanno nel tuo diario.

windows.obsidian.warningdate = il tuo diario ha già un vault chiamato { $vault } da un altro dispositivo, aggiornato l'ultima volta { $date }. se continui, le modifiche di entrambi i dispositivi vanno nel tuo diario.

windows.obsidian.warningdevice = il tuo diario ha già un vault chiamato { $vault } da { $device }. se continui, le modifiche di entrambi i dispositivi vanno nel tuo diario.

windows.obsidian.warningdevicedate = il tuo diario ha già un vault chiamato { $vault } da { $device }, aggiornato l'ultima volta { $date }. se continui, le modifiche di entrambi i dispositivi vanno nel tuo diario.

windows.pill.held = conferma la marca

windows.pill.offline = non in linea

windows.pill.refused = abbina di nuovo

windows.pill.syncpaused = sincronizzazione in pausa

windows.quantity.hours = { $count ->
    [one] { $display } ora
    [many] { $display } di ore
   *[other] { $display } ore
}

windows.quantity.items = { $count ->
    [one] { $display } elemento
    [many] { $display } di elementi
   *[other] { $display } elementi
}

windows.quantity.minutes = { $count ->
    [one] { $display } minuto
    [many] { $display } di minuti
   *[other] { $display } minuti
}

windows.quantity.notes = { $count ->
    [one] { $display } nota
    [many] { $display } di note
   *[other] { $display } note
}

windows.quantity.pages = { $count ->
    [one] { $display } pagina
    [many] { $display } di pagine
   *[other] { $display } pagine
}

windows.quantity.screenshots = { $count ->
    [one] { $display } screenshot
    [many] { $display } di screenshot
   *[other] { $display } screenshot
}

windows.screenshots.bringcount = { $count ->
    [one] importa { $display } screenshot
    [many] importa { $display } di screenshot
   *[other] importa { $display } screenshot
}

windows.screenshots.cantcount = { $count ->
    [one] non è possibile importare { $display } screenshot, che resta nella cartella.
    [many] non è possibile importare { $display } di screenshot, che restano nella cartella.
   *[other] non è possibile importare { $display } screenshot, che restano nella cartella.
}

windows.screenshots.unreadablecount = { $count ->
    [one] non è stato possibile leggere { $display } screenshot.
    [many] non è stato possibile leggere { $display } di screenshot.
   *[other] non è stato possibile leggere { $display } screenshot.
}

windows.sharedsources.also = anche su

windows.sharedsources.labelage = { $label } · { $relative }

windows.sharedsources.labelstate = { $label } · { $state }

windows.sharedsources.labelstateage = { $label } · { $state } · { $relative }

windows.sharedsources.many = da { $count } altri dispositivi

windows.sharedsources.one = da un altro dispositivo

windows.sharedsources.stateage = { $state } · { $relative }

windows.time.checkedday = { $count ->
    [one] controllato { $display } giorno fa
    [many] controllato { $display } di giorni fa
   *[other] controllato { $display } giorni fa
}

windows.time.checkedhour = { $count ->
    [one] controllato { $display } ora fa
    [many] controllato { $display } di ore fa
   *[other] controllato { $display } ore fa
}

windows.time.checkedminute = { $count ->
    [one] controllato { $display } minuto fa
    [many] controllato { $display } di minuti fa
   *[other] controllato { $display } minuti fa
}

windows.time.nextsave = tra { $minutes }:{ $seconds }

windows.time.takenhours = { $count ->
    [one] { $display } ora fa
    [many] { $display } di ore fa
   *[other] { $display } ore fa
}

windows.tray.checkforupdates = cerca aggiornamenti…

windows.tray.lessthanaminute = meno di un minuto

windows.tray.needsarestart = serve un riavvio

windows.tray.onbut = attivo, ma { $needs }

windows.tray.onconnectedtoyourjournal = attivo, connesso al tuo diario

windows.tray.onnotconnectedtoajournal = attivo, non connesso a un diario

windows.tray.onsavedonthispc = attivo, salvato su questo PC

windows.tray.solstonewaitingforyoutoconfirmyour = solstone · in attesa che tu confermi la marca del tuo diario

windows.tray.starting = avvio in corso…

windows.tray.storagefaultforowner = non è possibile salvare su questo PC

windows.tray.text = { $tooltip } { $notice }

windows.tray.theneedspermissioninwindowssettings = serve un permesso nelle impostazioni di windows: { $value }

windows.tray.thestoppedgoingintoyourjournal = { $value }: ha smesso di andare nel tuo diario

windows.tray.unknownjournalseenat = diario sconosciuto visto su { $name }

windows.tray.unknownjournalseenthroughtherelay = diario sconosciuto rilevato tramite il relay

windows.tray.updateavailable = aggiornamento disponibile

windows.tray.updatecheckfailed = non è stato possibile cercare aggiornamenti

windows.tray.updateready = aggiornamento pronto · si installa quando esci e riapri

windows.ui.accesswasdenied = l'accesso è stato negato.

windows.ui.accesswasdeniedcheckwindowspermissionsfor = l'accesso è stato negato. controlla i permessi di windows per questa fonte, poi riprova.

windows.ui.activex474d1b75 = attivo:

windows.ui.activex68f50a9b = { $leading }· attivo

windows.ui.activex96879611 = attivo

windows.ui.activity = attività

windows.ui.activityisstillon = l'attività è ancora attiva.

windows.ui.addappnameswindowtitlesandpage = aggiungi al tuo diario i nomi delle app, i titoli delle finestre e gli indirizzi delle pagine, insieme allo stato di attività, inattività o blocco di questo PC. questa opzione resta attiva insieme alla fonte schermo e va in pausa con essa. gli indirizzi delle pagine includono il sito e il percorso, senza niente dopo ? o #.

windows.ui.addmore = aggiungi altro

windows.ui.addspdfsaudioimagesandtextyouchoosehereordropont = scegli i file da portare nel tuo diario, oppure rilasciali su questa finestra.

windows.ui.addthesolstoneextension = aggiungi l'estensione di solstone.

windows.ui.addto = aggiungi a { $value }

windows.ui.aglobalshortcuttopauseandresume = una scorciatoia globale per mettere in pausa e riprendere la ricezione da qualsiasi punto.

windows.ui.allcaughtup = tutto in pari

windows.ui.allofit = tutto quanto

windows.ui.allsourceson = tutte le fonti attive

windows.ui.alouderinputforquietmicrophoneschanges = aumenta il volume in ingresso dei microfoni a basso volume. le modifiche si applicano subito. un guadagno maggiore può far entrare più rumore di fondo in una stanza silenziosa.

windows.ui.alreadyonhome = già nella schermata di inizio

windows.ui.anewlinkfromyourjournalcanbepastedhere = qui puoi incollare un nuovo link dal tuo diario.

windows.ui.anotherpairinglinkcouldnotbeadded = non è stato possibile aggiungere un altro link di abbinamento.

windows.ui.april = aprile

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

windows.ui.arg0minago = { $arg0 } min fa

windows.ui.arg0needsattention = { $arg0 } richiede attenzione

windows.ui.arg0ofarg1inyourjournal = { $arg0 } di { $arg1 } nel tuo diario

windows.ui.arg0tb = { $arg0 } TB

windows.ui.arg0x211b8ba1 = { $arg0 }%

windows.ui.ascreenshotalreadyinyourjournalstaysthereifyoude = uno screenshot già nel tuo diario resta lì se lo elimini dalla cartella.

windows.ui.ascreenshotthatsonlycopiedtotheclipboardisntsave = uno screenshot copiato solo negli appunti non viene salvato, quindi non viene importato.

windows.ui.asegmentisa5minutelocal = un segmento è un pacchetto locale di 5 minuti che resta qui finché il tuo diario non lo riceve.

windows.ui.attentionneeded = serve attenzione

windows.ui.audio = audio

windows.ui.august = agosto

windows.ui.automaticchecksareoff = i controlli automatici sono disattivati

windows.ui.automaticchecksareon = i controlli automatici sono attivi

windows.ui.awindowthatclosesormovescan = una finestra che si chiude o si sposta può comparire al massimo per un fotogramma prima che l'esclusione si applichi.

windows.ui.backgrounddatauserestricted = l'uso dei dati in secondo piano è limitato

windows.ui.browsers = browser

windows.ui.browserstateunavailable = lo stato del browser non è disponibile ora. riprova tra un momento.

windows.ui.change = cambia

windows.ui.checkedjustnow = controllato proprio ora

windows.ui.checkforupdates = cerca aggiornamenti

windows.ui.checking = controllo in corso…

windows.ui.checkingforupdates = ricerca di aggiornamenti in corso…

windows.ui.checkingword = controllo in corso…

windows.ui.checkingyourjournal = controllo del tuo diario in corso.

windows.ui.chooseafolder = scegli una cartella.

windows.ui.chooseafolderxdbec742d = scegli una cartella…

windows.ui.chooseanapptoexclude = scegli un'app da escludere

windows.ui.choosearunningapp = scegli un'app in esecuzione…

windows.ui.choosefiles = scegli i file…

windows.ui.choosefolder = scegli una cartella

windows.ui.choosehowfarbacktostartthenbringthemin = scegli da quando iniziare, poi importa gli screenshot.

windows.ui.choosethefolderyourscreenshotssaveto = scegli la cartella in cui si salvano i tuoi screenshot

windows.ui.choosewhatstaysoutofyourjournal = scegli che cosa resta fuori dal tuo diario. le modifiche hanno effetto subito.

windows.ui.claimednotverified = identità dichiarata, non verificata

windows.ui.clickthenpressyourshortcut = clicca, poi premi la tua scorciatoia

windows.ui.closenavigation = chiudi la navigazione

windows.ui.computersound = suono del computer

windows.ui.computersoundlevel = livello del suono del computer

windows.ui.confirmthemark = conferma la marca

windows.ui.confirmyourjournalsmarktoopen = conferma la marca del tuo diario per aprirlo

windows.ui.connectajournal = connetti un diario

windows.ui.connected = connesso

windows.ui.connectedto = connesso a { $value }

windows.ui.connecting = connessione in corso…

windows.ui.connectingx3d6df245 = connessione in corso

windows.ui.connection = connessione

windows.ui.connecttoyourjournal = connettiti al tuo diario

windows.ui.connectyourjournal = connetti il tuo diario

windows.ui.continuethisconnection = prosegui con questa connessione

windows.ui.copied = copiato

windows.ui.copythefulllinkfromyourchatandopenitagain = copia il link completo dalla tua chat e aprilo di nuovo.

windows.ui.couldnotpausetryagain = non è stato possibile mettere in pausa. riprova.

windows.ui.couldnotresumetryagain = non è stato possibile riprendere. riprova.

windows.ui.couldnotsavethischoiceitmay = non è stato possibile salvare questa scelta. può cambiare dopo un riavvio. riprova.

windows.ui.couldnotsavethisdismissaltryagain = non è stato possibile salvare la scelta di ignorare. riprova.

windows.ui.couldnotsaveturningthisoffitisoffnowbutmayturnon = non è stato possibile salvare la disattivazione. è disattivato ora, ma può attivarsi di nuovo dopo un riavvio. riprova.

windows.ui.couldnotsaveturningthisonitstaysofftryagain = non è stato possibile salvare l'attivazione. resta disattivato. riprova.

windows.ui.couldnotsaveyoursetupprogresstry = non è stato possibile salvare l'avanzamento della configurazione iniziale. riprova.

windows.ui.couldnotupdatestartatlogin = non è stato possibile aggiornare l'avvio all'accesso

windows.ui.couldntcheckforupdates = non è stato possibile cercare aggiornamenti

windows.ui.couldntcheckforupdatessolstonewas = non è stato possibile cercare aggiornamenti. solstone { $v } è stato trovato prima

windows.ui.couldntcountyourscreenshots = non è stato possibile contare i tuoi screenshot.

windows.ui.couldntdownloadsolstone = non è stato possibile scaricare solstone { $value }

windows.ui.couldntdownloadupdate = non è stato possibile scaricare l'aggiornamento

windows.ui.couldntfindascreenshotsfolderonthispcchoosethefo = non è stato possibile trovare una cartella Screenshot su questo PC. scegli la cartella in cui si salvano i tuoi screenshot.

windows.ui.couldntfinishdiscardingwhatsleft = non è stato possibile finire di scartare. ciò che resta è ancora su questo PC.

windows.ui.couldntinstallupdate = non è stato possibile installare l'aggiornamento

windows.ui.couldntloadthesolstoneapps = non è stato possibile caricare lo stato dell'app di solstone proprio ora.

windows.ui.couldntopenthestorepagein = non è stato possibile aprire la pagina dello store in { $value }. riprova tra un momento.

windows.ui.couldntopenyourjournal = non è stato possibile aprire il tuo diario.

windows.ui.couldntopenyourjournaltryagain = non è stato possibile aprire il tuo diario. riprova.

windows.ui.couldntreachyourjournaloveryour = non è stato possibile connettersi al tuo diario attraverso la tua rete privata. entra nella stessa wi-fi del tuo diario, poi riprova con un nuovo link di abbinamento dal tuo diario.

windows.ui.couldntreadimportsonthisdevicenothinghasbeenremo = non è stato possibile leggere le importazioni su questo PC. non è stato rimosso niente.

windows.ui.couldntreadyoursavedsourcechoices = non è stato possibile leggere la selezione delle fonti salvata. le fonti sono disattivate. selezionale di nuovo nelle impostazioni.

windows.ui.couldntregisterthatshortcut = non è stato possibile registrare quella scorciatoia

windows.ui.couldntremovethistryagain = non è stato possibile rimuoverlo. riprova.

windows.ui.couldntturntryagain = non è stato possibile attivarlo. riprova.

windows.ui.couldntverifyjournalsonothing = impossibile verificare il tuo diario. non è stata stabilita alcuna connessione. riprova o incolla un link di abbinamento.

windows.ui.dayago = { $count ->
    [one] { $count } giorno fa
    [many] { $count } di giorni fa
   *[other] { $count } giorni fa
}

windows.ui.december = dicembre

windows.ui.desktopactivity = attività sul desktop

windows.ui.devicechoice = scelta del dispositivo

windows.ui.devicepriority = priorità dei dispositivi

windows.ui.disable = disattiva

windows.ui.dontstartatlogin = non avviare all'accesso

windows.ui.downloaddeferredconnectionstatusunknown = download rinviato: stato della connessione sconosciuto

windows.ui.downloaddeferredmeteredconnection = download rinviato su una connessione a consumo

windows.ui.downloaddeferredwhileroaming = download rinviato durante il roaming

windows.ui.downloadingsolstone = download di solstone { $v } in corso

windows.ui.downloadthelatestfromsolstoneappdownloadwindows = scarica l'ultima versione da solstone.app/download/windows

windows.ui.edgeandfirefoxsettoenglish = Edge e Firefox impostati in inglese

windows.ui.enable = attiva

windows.ui.enablethepauseresumeshortcut = attiva la scorciatoia pausa / riprendi

windows.ui.errorword = errore

windows.ui.esctocancel = esc per annullare

windows.ui.everypicturesavedinarg0comesinnotonlyyourscreens = tutte le immagini salvate in { $arg0 } vanno nel tuo diario, non solo gli screenshot.

windows.ui.everythingisinyourjournal = è tutto nel tuo diario

windows.ui.exclude = escludi

windows.ui.exclusionactivity = attività di esclusione

windows.ui.failedtoacquiresetuplock = la configurazione iniziale non è disponibile ora. riavvia l'app di solstone e riprova.

windows.ui.february = febbraio

windows.ui.file = file

windows.ui.files = file

windows.ui.finishconnecting = finisci la connessione

windows.ui.finishconnectingtoyourjournal = finisci la connessione al tuo diario

windows.ui.finishthecurrentconnectionthentryagain = finisci la connessione attuale, poi riprova.

windows.ui.folder = cartella

windows.ui.foundjournalpc = trovato il tuo diario su questo PC

windows.ui.from = da { $value }

windows.ui.frombeforetoday = da prima di oggi

windows.ui.gettingready = preparazione in corso…

windows.ui.gettingreadyconnectingtoyourjournal = preparazione in corso. connessione in corso al tuo diario.

windows.ui.gettingthisdeviceready = preparazione di questo PC in corso

windows.ui.globalshortcut = scorciatoia globale

windows.ui.goesalongwithit = va di pari passo

windows.ui.goodafternoon = buon pomeriggio

windows.ui.goodevening = buonasera

windows.ui.goodmorning = buongiorno

windows.ui.holdoneormoreofctrlalt = tieni premuti uno o più tasti tra Ctrl, Alt, Maiusc e Win, poi premi un altro tasto.

windows.ui.home = inizio

windows.ui.homex4e7a5cec = ‹ inizio

windows.ui.hourago = { $count ->
    [one] { $count } ora fa
    [many] { $count } di ore fa
   *[other] { $count } ore fa
}

windows.ui.howoftentocheckforupdates = ogni quanto cercare aggiornamenti

windows.ui.idle = inattivo

windows.ui.ifyouhaventyetaddthe = se non l'hai ancora fatto, aggiungi l'estensione di solstone a un browser su questo PC. ciò che condividi va nel tuo diario.

windows.ui.import = importazione

windows.ui.importswaitonthisdeviceuntilyouconnectajournal = le importazioni restano in attesa su questo dispositivo finché non connetti un diario.

windows.ui.importswaituntilyouconfirmyourjournalsmark = le importazioni restano in attesa finché non confermi la marca del tuo diario.

windows.ui.importswaituntilyourjournalisupdated = le importazioni restano in attesa finché il tuo diario non è aggiornato.

windows.ui.inputgain = guadagno di ingresso

windows.ui.installing = installazione in corso…

windows.ui.installingsolstone = installazione di solstone { $v } in corso…

windows.ui.inyourjournal = arrivato nel tuo diario.

windows.ui.inyourjournalchoosepairadeviceandpastethelinkher = nel tuo diario, scegli "abbina un dispositivo" e incolla il link qui.

windows.ui.itinstallsthenexttimethesolstoneappstartsincludi = si installa la prossima volta che l'app di solstone si avvia, anche quando accedi a windows

windows.ui.itslargerthanyourjournaltakes = supera le dimensioni accettate dal tuo diario

windows.ui.january = gennaio

windows.ui.journaldetails = dettagli del diario

windows.ui.journallastreached = ultima connessione al diario

windows.ui.journalneedsupdatebeforecantake = il tuo diario deve essere aggiornato per poter ricevere queste note. sono in attesa su questo computer.

windows.ui.journalsync = sincronizzazione del diario

windows.ui.journalupdateneeded = aggiornamento del diario necessario

windows.ui.journalversion = versione del diario

windows.ui.july = luglio

windows.ui.june = giugno

windows.ui.keeponwhilepausedorscreenis = tieni attivo durante la pausa o quando lo schermo è disattivato

windows.ui.keepprivatewindowsoutofyourjournal = escludi dal tuo diario le finestre private di Edge e Firefox impostati in inglese

windows.ui.keptonthispc = tenuto su questo PC

windows.ui.keptonthispcnotreachingyour = resta su questo PC e al momento non arriva nel tuo diario

windows.ui.label = non abbinato. abbina per sincronizzare il tuo diario

windows.ui.lastchecked = ultimo controllo

windows.ui.lastreached = ultima connessione

windows.ui.lasttakenin = ultima ricezione

windows.ui.leftout = lasciato fuori

windows.ui.madebysolpbc = fatto da sol pbc.

windows.ui.march = marzo

windows.ui.mark = marca

windows.ui.markunavailable = marca·non disponibile

windows.ui.markunavailablex5acbd11e = marca · non disponibile

windows.ui.may = maggio

windows.ui.microphone = microfono

windows.ui.microphonelevel = livello del microfono

windows.ui.microphones = microfoni

windows.ui.minuteago = { $count ->
    [one] { $count } minuto fa
    [many] { $count } di minuti fa
   *[other] { $count } minuti fa
}

windows.ui.moreaboutthis = altre informazioni

windows.ui.moreimports = altre importazioni

windows.ui.movedown = sposta { $name } in basso

windows.ui.moveup = sposta { $name } in alto

windows.ui.n1passwordbitwardenandtheotherpasswordmanager = 1Password, Bitwarden e le altre app per gestire le password elencate nelle impostazioni restano fuori, ma un gestore di password nel tuo browser non resta fuori. puoi mettere in pausa in qualsiasi momento.

windows.ui.needsattentionword = richiede attenzione

windows.ui.needspermission = serve il permesso

windows.ui.next = avanti

windows.ui.nextsave = prossimo salvataggio

windows.ui.nobrowserconnectednow = nessun browser connesso ora

windows.ui.nocredentialaccess = questo PC non ha potuto leggere la connessione salvata. riavvia l'app di solstone e riprova.

windows.ui.noexclusionsactive = nessuna esclusione attiva

windows.ui.noidentitypresented = nessuna identità presentata

windows.ui.noinputdevice = nessun dispositivo di ingresso

windows.ui.nokeywordsyet = ancora nessuna parola chiave

windows.ui.nolocaljournaltoconnectto = non è stato trovato alcun diario su questo PC. apri il tuo diario o incolla un link di abbinamento.

windows.ui.nomicrophonefound = nessun microfono trovato.

windows.ui.nomicrophoneinputdevices = nessun dispositivo di ingresso del microfono

windows.ui.nomicrophoneisavailableconnectorenableoneinwindo = nessun microfono disponibile. collegane uno o attivalo nelle impostazioni audio di windows. l'app di solstone inizia a usarlo automaticamente.

windows.ui.nonedisplay = niente

windows.ui.nootherappsrunning = nessun'altra app in esecuzione

windows.ui.noroommorerightnownew = non c'è spazio per altro in questo momento. le nuove pagine vengono prese di nuovo quando c'è spazio.

windows.ui.noshortcutset = nessuna scorciatoia impostata

windows.ui.nosoundoutputfound = nessuna uscita audio trovata.

windows.ui.nosoundoutputisavailableconnectorenableoneinwind = nessuna uscita audio disponibile. collega un dispositivo di uscita o attivalo nelle impostazioni audio di windows. l'app di solstone inizia a usarlo automaticamente.

windows.ui.notpresented = non · presentato

windows.ui.notanswered = senza risposta

windows.ui.notavailable = non disponibile

windows.ui.notavailablerightnow = non disponibile in questo momento.

windows.ui.notcheckedforupdatesyet = aggiornamenti non ancora cercati

windows.ui.notgoingtoyourjournalrightnoweachonesayswhy = al momento questi elementi non vanno nel tuo diario. ognuno mostra il motivo.

windows.ui.nothingexcludedyet = ancora niente di escluso

windows.ui.nothingfrombeforetoday = niente di precedente a oggi

windows.ui.nothingwassavedonthisdevice = non è stato salvato niente su questo dispositivo.

windows.ui.nothingyet = ancora niente

windows.ui.nothingyetxec5a8da6 = ancora niente.

windows.ui.notonthiscomputer = non su questo computer

windows.ui.notreachingyourjournalrightnow = non si connette al tuo diario in questo momento

windows.ui.notreported = non segnalato

windows.ui.notyet = non ancora

windows.ui.nousagedataiseversentupdate = i controlli degli aggiornamenti scaricano i file di aggiornamento firmati da updates.solstone.app e lasciano normali registri del server, come visitare qualsiasi sito. non viene inviato alcun dato di utilizzo.

windows.ui.november = novembre

windows.ui.october = ottobre

windows.ui.offline = non in linea

windows.ui.onlywhatthesolstoneappcantellisascreenshotcomesi = arriva solo ciò che l'app di solstone riconosce come screenshot.

windows.ui.onthesitesyouallowthesolstoneextensiontakesinthe = sui siti che consenti, l'estensione di solstone prende il testo della pagina e la disposizione approssimativa, e tutto va nel tuo diario.

windows.ui.onthisdevice = su questo dispositivo

windows.ui.openfolder = apri la cartella

windows.ui.opennavigation = apri la navigazione

windows.ui.opensettings = apri le impostazioni

windows.ui.opensoundsettings = apri le impostazioni audio

windows.ui.openwindowssettings = apri le impostazioni di windows

windows.ui.otherfilesinarg0staywheretheyare = gli altri file in { $arg0 } restano dove sono.

windows.ui.pageaddresses = indirizzi delle pagine

windows.ui.pageaddressesedgeandchrome = indirizzi delle pagine (Edge e Chrome)

windows.ui.pairagain = abbina di nuovo

windows.ui.pairedwith = abbinato con { $value }

windows.ui.pairing = abbinamento

windows.ui.pairingcancellednothingthispchaskept = abbinamento annullato. incolla un link nuovo dal tuo diario quando vuoi.

windows.ui.pairingdidntgothroughgeta = l'abbinamento non è riuscito. ottieni un nuovo link di abbinamento dal tuo diario e riprova.

windows.ui.pairinglinkfromyourjournal = link di abbinamento dal tuo diario

windows.ui.pairthispctoyourjournalto = abbina questo PC al tuo diario per aprirlo

windows.ui.pairtodelivertoyourjournal = abbina per inviare al tuo diario

windows.ui.pairwithyourjournalfirst = abbina prima il tuo diario

windows.ui.partvaultcantberead = una parte di questo vault non si può leggere. controlla i permessi delle cartelle al suo interno. il resto del vault continua ad andare nel tuo diario.

windows.ui.pausedlessthanaminuteleft = in pausa, meno di un minuto rimasto

windows.ui.pauseduntilyouresume = in pausa finché non riprendi

windows.ui.pausedwiththerestofthesolstone = in pausa insieme al resto dell'app di solstone. la pausa non ferma ciò che è già entrato.

windows.ui.pausedword = in pausa

windows.ui.pausedxa7a9dc5b = in pausa

windows.ui.pauseresume = pausa / riprendi

windows.ui.pausesallsources = mette in pausa tutte le fonti.

windows.ui.placeholder = incolla un link di abbinamento dal tuo diario

windows.ui.placeholder2 = una parola chiave, es. banca

windows.ui.pressyourshortcut = premi la tua scorciatoia…

windows.ui.previewpaused = anteprima in pausa

windows.ui.privacy = privacy

windows.ui.privatewindows = finestre private

windows.ui.progresstext = passaggio { $stepnum } di { $totalsteps }

windows.ui.quitsolstone = esci da solstone

windows.ui.readytosetupword = pronta da configurare

windows.ui.recent = recenti

windows.ui.relaunchtoinstall = riapri per installare

windows.ui.remove = rimuovi { $value }

windows.ui.removearg0 = rimuovere { $arg0 }?

windows.ui.removex7e5608ab = rimuovi

windows.ui.restartintake = riavvia la ricezione

windows.ui.retrying = { $value } nuovo tentativo

windows.ui.saveacopyofrecentlogs = salva una copia dei registri recenti

windows.ui.savedonthisdevicearg0 = salvato su questo dispositivo: { $arg0 }

windows.ui.savingonthisdevicearg0ofarg1 = salvataggio in corso su questo dispositivo: { $arg0 } di { $arg1 }

windows.ui.screen = schermo

windows.ui.screenalsoaddstheappsyouuse = la fonte schermo aggiunge al tuo diario anche i nomi delle app che usi, i titoli delle finestre e gli indirizzi delle pagine. puoi disattivare questa opzione nelle impostazioni.

windows.ui.screenarg0computersoundarg1micarg2desktopactivit = schermo: { $arg0 } · suono del computer: { $arg1 } · microfono: { $arg2 } · attività sul desktop: { $arg3 }

windows.ui.screenpreview = anteprima dello schermo

windows.ui.screenshots = screenshot

windows.ui.screenshotsalreadyinyourjournalarentbroughtinaga = gli screenshot già nel tuo diario non vengono importati di nuovo.

windows.ui.screenshotsyoutakewhileitspauseddontcomein = gli screenshot che fai durante la pausa non arrivano nel tuo diario.

windows.ui.segmentsthathavenotreachedyourjournal = i segmenti che non hanno ancora raggiunto il tuo diario restano su questo PC finché il tuo diario non conferma la ricezione, o finché non scegli di eliminare un elemento trattenuto nei dettagli tecnici.

windows.ui.selecteddevice = dispositivo selezionato

windows.ui.sendingtoyourjournal = invio al tuo diario in corso.

windows.ui.sendingword = invio in corso

windows.ui.september = settembre

windows.ui.set = imposta

windows.ui.settingupword = configurazione in corso

windows.ui.setupconnectionchanged = la connessione è cambiata durante la configurazione iniziale. ricomincia dal tuo diario.

windows.ui.setupisbusytryagainina = la configurazione è già in corso. riprova tra poco.

windows.ui.setupprogresscouldnotbesaved = non è stato possibile salvare l'avanzamento della configurazione iniziale su questo PC. controlla lo spazio libero e riprova.

windows.ui.setupsequenceisunavailableinthisbuild = la configurazione guidata non è disponibile in questa versione dell'app di solstone. connettiti invece dal tuo diario.

windows.ui.setupunavailable = la configurazione iniziale non è disponibile ora. riavvia l'app di solstone e riprova.

windows.ui.sharesoundfromthiscomputer = condividi l'audio di questo PC

windows.ui.shareyourscreen = condividi il tuo schermo

windows.ui.shortcut = scorciatoia

windows.ui.shortcutsetbutturnedoff = scorciatoia impostata ma disattivata

windows.ui.skip = salta

windows.ui.sofar = finora

windows.ui.solstoneappcantreadvault = l'app di solstone non può leggere questo vault. controlla che la sua cartella ci sia e che l'unità su cui si trova sia connessa. finché il vault non è raggiungibile, niente cambia nel tuo diario.

windows.ui.solstoneappcouldntsaveits = l'app di solstone non ha potuto salvare il punto a cui era arrivata nel vault. controlla lo spazio libero su questo computer.

windows.ui.solstoneappdidntfindvault = l'app di solstone non ha trovato un vault su questo computer. scegli invece la sua cartella.

windows.ui.solstoneapptakesnotesonevault = l'app di solstone prende le note di un vault su questo computer. tutte vanno nel tuo diario, poi ognuna quando cambia. il tuo vault resta com'è.

windows.ui.solstonearg0installsthenexttimethesolstoneappsta = solstone { $arg0 } si installa la prossima volta che l'app di solstone si avvia, anche quando accedi a windows

windows.ui.solstoneisavailable = solstone { $v } è disponibile

windows.ui.solstoneisreadytoinstall = solstone { $v } è pronto per l'installazione

windows.ui.solstonereadyinstall = solstone è pronto per l'installazione

windows.ui.somenotescouldntgointo = alcune note non sono arrivate nel tuo diario. l'app di solstone riproverà al prossimo avvio.

windows.ui.somethingansweredpcatisnt = qualcosa ha risposto a questo PC all'indirizzo { $value }, e non è il diario con cui questo PC è abbinato. può essere un altro dispositivo che ora usa quell'indirizzo, oppure il tuo diario, se la sua identità è stata reimpostata. se la marca sotto "che cosa ha risposto" corrisponde a quella che il tuo diario mostra ora, abbina di nuovo questo PC.

windows.ui.somethingansweredpcthroughrelayisn = qualcosa ha risposto a questo PC tramite il relay, e non è il diario con cui questo PC è abbinato. qui la certezza è minore rispetto a una connessione diretta. se la marca sotto "che cosa ha risposto" corrisponde a quella che il tuo diario mostra ora, abbina di nuovo questo PC; altrimenti non abbinarlo.

windows.ui.somethingotherthanyourjournalansweredcompare = qualcosa ha risposto al posto del tuo diario

windows.ui.somethingyouwereaddingdidntfinishsavingadditagai = qualcosa che stavi aggiungendo non è stato salvato del tutto. aggiungilo di nuovo.

windows.ui.sourcesetupisunfinished = completa la configurazione iniziale delle tue fonti, poi riprova.

windows.ui.startfromtoday = inizia da oggi

windows.ui.state = stato

windows.ui.status = stato

windows.ui.storage = archiviazione

windows.ui.storagelocation = posizione di archiviazione

windows.ui.storeappsallappsfromthemicrosoft = app dello store (tutte). le app del Microsoft Store condividono un solo elemento, quindi escluderlo le esclude tutte

windows.ui.storedlocally = { $value } salvati in locale

windows.ui.storedonthispc = conservato su questo PC

windows.ui.sync = sincronizzazione

windows.ui.text = { $name }. { $value2 }

windows.ui.text3 = { $name }, { $name2 } · { $value3 } { $value4 }

windows.ui.text6 = { $status }: { $reason }

windows.ui.textcontent = è arrivato un altro link di abbinamento: usalo o ignoralo.

windows.ui.textcontent2 = abbinamento in corso…

windows.ui.textcontent4 = cancella la scorciatoia

windows.ui.textcontent5 = { $level }×

windows.ui.textfilestxt = file di testo (*.txt)

windows.ui.thatcomboisinusebyanother = quella combinazione è usata da un'altra app. scegline un'altra.

windows.ui.thatdidnotfinish = non è stato completato

windows.ui.thatfolderisntobsidianvault = quella cartella non è un vault di Obsidian, quindi non è stato inviato niente.

windows.ui.thatfoldersnamecant = il nome di quella cartella non può essere il nome di un vault nel tuo diario. rinomina la cartella e riprova.

windows.ui.thatpairinglinkisntonethe = l'app di solstone non riesce a leggere questo link di abbinamento. prendine uno nuovo dal tuo diario e riprova.

windows.ui.thearg0folderisntonthispcanymore = la cartella { $arg0 } non è più su questo PC.

windows.ui.thecopyisalreadygonesothisonlyclearsitfromhere = la copia non c'è più. questa azione la rimuove solo da qui.

windows.ui.thecopyonthisdeviceismissing = manca la copia su questo dispositivo

windows.ui.thedownloaddidnotfinish = { $leading }· il download non è stato completato

windows.ui.thelast30days = gli ultimi 30 giorni

windows.ui.thelast6months = gli ultimi 6 mesi

windows.ui.thelastcheckforupdatesfailed = { $leading }· l'ultima ricerca di aggiornamenti non è riuscita

windows.ui.thelastyear = l'ultimo anno

windows.ui.thepairingwindowclosedgetanew = la finestra di abbinamento si è chiusa. ottieni un nuovo link di abbinamento dal tuo diario, poi riprova.

windows.ui.thereisntenoughroomonthisdevice = non c'è abbastanza spazio su questo dispositivo

windows.ui.theserulesareactivenowbutcouldn = queste regole sono attive, ma non è stato possibile salvarle. dopo un riavvio potrebbero non esserci più.

windows.ui.thesolstoneappusesonemicrophoneat = l'app di solstone usa un microfono alla volta. scegli quale usare e quanto amplificarne il segnale.

windows.ui.thetopenabledmicrophoneisuseduse = si usa il primo microfono attivo nell'elenco. cambia l'ordine con ↑ ↓. se un microfono non è disponibile, l'app di solstone passa al successivo.

windows.ui.theupdatecouldntbeinstalled = { $leading }· non è stato possibile installare l'aggiornamento

windows.ui.thisbuildcantupdateitself = questa build non può aggiornarsi da sola

windows.ui.thisconnectioncouldnotbesavedtry = non è stato possibile salvare questa connessione. riprova, oppure incolla un link di abbinamento dal tuo diario.

windows.ui.thisconnectioncouldnotfinishtryagain = non è stato possibile completare la connessione. riprova oppure incolla un nuovo link di abbinamento dal tuo diario.

windows.ui.thisconnectioncouldnotfinishtryagain2 = non è stato possibile completare la connessione. riprova.

windows.ui.thiscouldntbereadadditagain = non è stato possibile leggerlo. aggiungilo di nuovo

windows.ui.thisdevicecantconvertthisphoto = questo dispositivo non può convertire questa foto

windows.ui.thisdevicecouldntopenitssaved = questo PC non ha potuto aprire la connessione salvata al tuo diario. tutto ciò che è in attesa di invio è ancora qui. abbina di nuovo per riconnetterti.

windows.ui.thisdeviceisnotpairedwithyourjournalimportswaith = questo dispositivo non è abbinato al tuo diario. le importazioni aspettano qui finché non connetti un diario.

windows.ui.thisdeviceisntonanetwork = questo PC non è connesso a una rete. per l'abbinamento serve una connessione diretta al tuo diario: collegati alla stessa rete wi-fi e riprova. tutto ciò che l'app di solstone ha preso è su questo PC e si sincronizza quando ti riconnetti.

windows.ui.thisjournallinkisntvalid = questo link del diario non è valido.

windows.ui.thislinkcouldnotbedismissedtry = non è stato possibile ignorare questo link. riprova.

windows.ui.thislinkcouldnotbeusedtry = non è stato possibile usare questo link. riprova.

windows.ui.thislistappliestoactivitytoo = questo elenco vale anche per l'attività

windows.ui.thisonlytakesamoment = questo richiede solo un momento

windows.ui.thispc = questo PC

windows.ui.thispccantconnecttoyour = questo PC non riesce a collegarsi al tuo diario con l'abbinamento salvato. prendi un nuovo link di abbinamento dal tuo diario e abbina di nuovo il PC.

windows.ui.thispccouldntworkoutyour = questo PC non ha potuto ricavare la marca del tuo diario, quindi non c'è niente da confrontare. continua solo se sai che il link viene dal tuo diario.

windows.ui.thisreadsthewindowtitleandmatches = questa opzione legge il titolo della finestra per riconoscere le finestre private di Edge e Firefox. il controllo è stato provato con Edge 153 e Firefox 156, entrambi in inglese. un aggiornamento del browser o un cambio di lingua può modificare il titolo. in quel caso una finestra privata può arrivare nel tuo diario. Chrome 153 e Brave 153 non indicano la modalità privata nel titolo. gli altri browser non vengono riconosciuti. quindi nel tuo diario arrivano le finestre private di Chrome, Brave e degli altri browser. per escludere tutte le finestre di un browser dal tuo diario, aggiungilo alle app escluse qui sotto.

windows.ui.thisremovesthecopyonthisdevicesoitwontreachyourj = questo rimuove la copia su questo dispositivo, quindi non arriverà nel tuo diario.

windows.ui.thisremovesthecopyonthisdeviceyourjournalmaystil = questa azione rimuove la copia su questo dispositivo. il tuo diario può ancora importare la copia che ha già.

windows.ui.thissetuplinkcouldnotbeused = non è stato possibile usare questo link di configurazione iniziale. torna al tuo diario per un nuovo link, oppure incolla qui un link di abbinamento.

windows.ui.thisstepcouldnotfinishtryagain = non è stato possibile completare questo passaggio. riprova.

windows.ui.thisstepcouldntfinishtryagain = non è stato possibile completare questo passaggio. riprova.

windows.ui.titlekeywords = parole chiave del titolo

windows.ui.titlekeywordtoexclude = parola chiave del titolo da escludere

windows.ui.toolargebring = troppo grande per l'importazione

windows.ui.trynow = prova ora

windows.ui.trynowarg0 = prova ora, { $arg0 }

windows.ui.tryopeningthelinkagain = prova ad aprire di nuovo il link.

windows.ui.turningoffstopsbringingchangeswhat = se lo disattivi, le modifiche non vengono più prese. ciò che è già nel tuo diario resta lì. ciò che è in attesa resta su questo computer finché non lo riattivi.

windows.ui.turnitonanytime = attivalo quando vuoi.

windows.ui.turnoff = disattiva

windows.ui.turnon = attiva { $accessiblename }

windows.ui.unavailable = non disponibile

windows.ui.unavailableword = non disponibile

windows.ui.unknown = sconosciuto

windows.ui.unknownjournals = diari sconosciuti

windows.ui.untiliresume = finché non riprendo

windows.ui.usethislink = usa questo link

windows.ui.usevault = usa questo vault

windows.ui.value15minutes = 15 minuti

windows.ui.value1hour = 1 ora

windows.ui.value30minutes = 30 minuti

windows.ui.vaults = vault

windows.ui.vaultscomputer = vault su questo computer

windows.ui.vaultwithnamealreadyjournal = un vault con questo nome è già nel tuo diario

windows.ui.viewdetails = vedi i dettagli

windows.ui.waiting = in attesa

windows.ui.waitingforajournalupdateyourscreenshotswaitonthi = in attesa di un aggiornamento del diario. i tuoi screenshot restano su questo PC.

windows.ui.waitingforyouranswer = in attesa della tua risposta

windows.ui.waitingforyoutoconfirmyourjournalsmark = in attesa che tu confermi la marca del tuo diario

windows.ui.waitingjournalupdate = in attesa di un aggiornamento del diario

windows.ui.waitingreachjournal = in attesa di connettersi al tuo diario

windows.ui.waitingtogotoyourjournal = in attesa di invio al tuo diario

windows.ui.waitingtogotoyourjournalx5d789db5 = in attesa di invio al tuo diario.

windows.ui.waitingtosync = in attesa di sincronizzazione

windows.ui.waitingword = in attesa

windows.ui.whatanswered = che cosa ha risposto

windows.ui.whatsalreadyinyourjournalstayswhenyoupauseorturn = ciò che è già nel tuo diario resta quando metti in pausa o disattivi questo.

windows.ui.whatyousharestaysonthispc = ciò che condividi resta su questo PC finché non va nel tuo diario sui tuoi dispositivi. il tuo diario è sempre privato, solo tuo.

windows.ui.whatyouturnongoesintoyour = ciò che attivi va nel tuo diario.

windows.ui.whilethisisonthesolstoneapptakesinsoundandallofi = mentre questo è attivo, l'app di solstone prende l'audio, e tutto va nel tuo diario.

windows.ui.whilethisisonthesolstoneapptakesinthescreenshots = mentre questa opzione è attiva, l'app di solstone prende gli screenshot che fai su questo PC. il tuo diario conserva ogni screenshot associandolo al minuto in cui l'hai fatto.

windows.ui.whilethisisonthesolstoneapptakesinwhatsonyourscr = mentre questo è attivo, l'app di solstone prende ciò che c'è sul tuo schermo, e tutto va nel tuo diario.

windows.ui.windowsfromtheseappsneverreachyour = le finestre di queste app non arrivano mai nel tuo diario.

windows.ui.windowswhosetitlecontainsawordyou = le finestre il cui titolo contiene una parola che scegli non arrivano mai nel tuo diario.

windows.ui.withactivity = con attività

windows.ui.withcomputersound = con audio del computer

windows.ui.yesterday = ieri

windows.ui.youcanturneachsourceonor = puoi attivare o disattivare ogni fonte in fonti.

windows.ui.youchoosewhichsourcesareon = scegli tu quali fonti sono attive.

windows.ui.youllseehowmanyscreenshotstherearebeforeanycomei = vedrai quanti screenshot ci sono prima che ne arrivi qualcuno.

windows.ui.yourjournal = tuo · diario

windows.ui.yourjournalcanttakethiskindoffile = il tuo diario non può accettare questo tipo di file

windows.ui.yourjournalcouldntacceptthis = il tuo diario non ha potuto accettare questo elemento. controlla il tuo diario, oppure rimuovilo e prova a importarlo di nuovo.

windows.ui.yourjournaldoesntsupportthismove = il tuo diario non supporta ancora questa operazione. tutto ciò che è in attesa di invio resta su questo PC. aggiorna il tuo diario, poi riprova.

windows.ui.yourjournalneedsanewlink = il tuo diario ha bisogno di un nuovo link

windows.ui.yourjournalnotsetupyet = il tuo diario, non ancora configurato

windows.ui.yourjournalopenedbutsetupprogresscould = il tuo diario si è aperto, ma non è stato possibile salvare l'avanzamento della configurazione iniziale. riprova.

windows.ui.yourjournalshowsthissamemarkbeside = il tuo diario mostra questa stessa marca accanto al link di abbinamento. deve corrispondere esattamente.

windows.ui.yourjournalsmarkunavailablerightnow = la marca del tuo diario, non disponibile in questo momento

windows.ui.yourjournalstoppedacceptingthisdeviceimportswait = il tuo diario ha smesso di accettare questo dispositivo. tutto ciò che è in attesa di invio resta qui finché non lo abbini di nuovo.

windows.ui.yourshortcut = la tua scorciatoia

windows.ui.yousaidthismarkdoesntmatch = hai detto che questa marca non corrisponde a quella che il tuo diario mostra, quindi questo PC non è abbinato. potresti aver incollato il link sbagliato, o qualcosa non va. incolla un link nuovo dal tuo diario, oppure scrivi a support@solstone.app e ti aiutiamo.

windows.import.tilesendingbytes = { $sent } su { $total }

windows.import.tilechecking = controllo del file

windows.import.rowprogress = { $sent } su { $total } ({ $percent }%)

windows.import.rowchecking = controllo del file completo

windows.import.rowpaused = in pausa a { $sent } su { $total }. riprenderà da qui appena possibile.

windows.import.cancelaction = annulla

windows.import.cancelactiona11y = annulla { $name }

windows.import.errornospace = non c'è spazio per questo file dove tieni il diario, oppure ci sono troppe importazioni incomplete in attesa. libera spazio o completa le altre importazioni, poi riprova.

windows.import.errorchecksum = il file non è arrivato integro. prova a inviarlo di nuovo.

windows.import.errorexpired = questa importazione incompleta non è più aperta nel tuo diario. riprova per ricominciare.

windows.import.errorunreadable = non è più possibile leggere la copia in attesa su questo PC. rimuovila e scegli di nuovo il file.

windows.export.savingfromjournal = salvataggio di una copia dal tuo diario in corso.

windows.folders.tiletitle = cartelle

windows.folders.addfolder = aggiungi una cartella

windows.folders.addfolderplus = + aggiungi una cartella

windows.folders.pickertitle = scegli una cartella

windows.folders.intro = mentre questa fonte è attiva, l'app di solstone prende le modifiche dalle cartelle che scegli e le aggiunge al tuo diario in segmenti di cinque minuti.

windows.folders.oneintro = mentre è attiva, l'app di solstone prende le modifiche da { $folder } e le aggiunge al tuo diario in segmenti di cinque minuti.

windows.folders.two = { $first }, { $second }

windows.folders.many = { $count } cartelle

windows.folders.unpaired = le modifiche restano in attesa su questo PC finché non connetti un diario.

windows.folders.journalupdate = in attesa di un aggiornamento del diario. le modifiche restano in attesa su questo PC.

windows.folders.finishsetup = completa la configurazione di { $folder }.

windows.folders.pausedfolder = hai messo in pausa la sincronizzazione di questa cartella. le modifiche restano in attesa su questo PC finché non riprendi.

windows.folders.pausedcomputer = le modifiche restano in attesa su questo PC.

windows.folders.off = questa cartella è disattivata. quello che è già nel tuo diario resta.

windows.folders.stays = quello che è già nel tuo diario resta se elimini un file dalla cartella, metti in pausa o disattivi questa fonte.

windows.folders.otheron = se attivi gli altri file, dei tipi disattivati e dei file oltre 64 MB arrivano solo nome e dettagli.

windows.folders.otheroff = arrivano solo i tipi che hai scelto. se il tuo diario non riesce a leggere uno di questi file, ne riceve comunque i dettagli.

windows.folders.needattentionmany = { $count } cartelle richiedono attenzione

windows.folders.alreadyadded = { $folder } è già tra le cartelle aggiunte.

windows.folders.openfolder = apri { $folder }

windows.folders.remove = rimuovi cartella

windows.folders.removeheading = vuoi rimuovere { $folder } dall'app di solstone?

windows.folders.removebody = da questa cartella non arriverà più niente nel tuo diario. quello che c'è già nel tuo diario resta e in { $folder } non cambia niente.

windows.folders.overlapbody = i file presenti in entrambe le cartelle potrebbero arrivare due volte nel tuo diario. scegli un'altra cartella o usa comunque questa.

windows.folders.overlapchoose = scegli un'altra cartella

windows.folders.overlapoverride = usa comunque questa cartella

windows.folders.whatcomesin = cosa arriva

windows.folders.kind.notes = note

windows.folders.kind.notes.desc = note markdown e di testo. le modifiche arrivano mentre le fai.

windows.folders.kind.documents = documenti

windows.folders.kind.documents.desc = file come PDF e documenti di testo più lunghi. le revisioni arrivano dopo un'ora senza modifiche al contenuto del documento.

windows.folders.kind.transcripts = trascrizioni

windows.folders.kind.transcripts.desc = sottotitoli e trascrizioni salvate.

windows.folders.kind.screenshots = screenshot

windows.folders.kind.screenshots.desc = screenshot salvati in questa cartella.

windows.folders.kind.photos = foto

windows.folders.kind.photos.desc = foto e altre immagini.

windows.folders.kind.other = altri file (solo nomi e dettagli)

windows.folders.kind.other.desc = programmi di installazione, audio, video e altri file. arrivano solo nomi, dimensioni e dettagli, mai il contenuto dei file.

windows.folders.chooseatleastone = scegli almeno un tipo da importare.

windows.folders.kindsgoingforward = le modifiche ai tipi valgono da ora in poi. quello che è già nel tuo diario resta.

windows.folders.facetheading = faccetta (facoltativa)

windows.folders.facetnone = nessuna

windows.folders.facethelpnone = scegli una faccetta da associare ai futuri segmenti di questa cartella.

windows.folders.facethelpsetup = i segmenti importati da questa cartella vanno in { $facet }.

windows.folders.facethelpactive = i nuovi segmenti di questa cartella vanno in { $facet }.

windows.folders.facetunpaired = connetti un diario per scegliere una faccetta.

windows.folders.facetjournalupdate = aggiorna il tuo diario per scegliere una faccetta.

windows.folders.facetoffline = impossibile caricare le faccette dal tuo diario.

windows.folders.preview = anteprima

windows.folders.checkingfolder = controllo della cartella…

windows.folders.previewspanone = 1 elemento · { $start } – { $end }

windows.folders.previewspan = { $count } elementi · { $start } – { $end }

windows.folders.previewcountone = 1 elemento

windows.folders.previewcount = { $count } elementi

windows.folders.previewzero = 0 elementi esistenti selezionati

windows.folders.previewboth = { $content } · { $meta }

windows.folders.previewcontentone = 1 file con contenuto ({ $size })

windows.folders.previewcontentonly = { $content } file con contenuto ({ $size })

windows.folders.previewmetaone = 1 altro file (solo dettagli)

windows.folders.previewmetaonly = { $meta } altri file (solo dettagli)

windows.folders.estheading = stima del lavoro nel tuo diario

windows.folders.estvalues = { $segments } · { $days } · { $thoughts }

windows.folders.estsegmentsone = ~1 segmento

windows.folders.estsegmentsmany = ~{ $count } segmenti

windows.folders.estdaysone = 1 giorno

windows.folders.estdaysmany = { $count } giorni

windows.folders.estthoughtsone = ~1 ragionamento

windows.folders.estthoughtsmany = ~{ $count } ragionamenti

windows.folders.estgloss = i file modificati entro 5 minuti condividono un segmento. i file di cui arrivano solo i dettagli non richiedono ragionamenti.

windows.folders.estunpaired = connetti un diario per vedere una stima. puoi comunque confermare e i file resteranno in attesa su questo PC.

windows.folders.estoffline = la stima non è disponibile mentre il tuo diario non è in linea. puoi comunque confermare e i file resteranno in attesa su questo PC.

windows.folders.scopenote = include le sottocartelle. i download in corso aspettano di finire e i file nascosti vengono ignorati.

windows.folders.nothinguntilconfirm = da questa cartella non arriva niente finché non confermi.

windows.folders.norepeat = gli elementi già nel tuo diario non vengono importati di nuovo.

windows.folders.bringinone = importa 1 elemento

windows.folders.bringinmany = importa { $count } elementi

windows.folders.startfromtoday = inizia da oggi

windows.folders.previewfailed = non è stato possibile leggere questa cartella per contare gli elementi.

windows.folders.bringinolder = importa i file meno recenti

windows.folders.backfillstatus = i giorni meno recenti vengono elaborati dopo quelli recenti. segui l'avanzamento nella pagina stato del tuo diario.

windows.folders.missing = { $folder } non è più su questo PC.

windows.folders.unreadable = impossibile leggere { $folder }.

windows.folders.cantreadone = impossibile leggere 1 file.

windows.folders.cantreadmany = impossibile leggere { $count } file.

windows.folders.fallbackone = impossibile aggiungere il contenuto di 1 file. sono arrivati solo i suoi dettagli.

windows.folders.fallbackmany = impossibile aggiungere il contenuto di { $count } file. sono arrivati solo i loro dettagli.

windows.folders.refused = l'app di solstone non può aprire questa cartella. scegline un'altra.

windows.folders.allfolders = tutte le cartelle

windows.folders.back = cartelle

windows.folders.pauselabel = metti in pausa la sincronizzazione

windows.folders.resumelabel = riprendi la sincronizzazione

windows.folders.folderlabel = cartella

windows.folders.spanthirty = gli ultimi 30 giorni

windows.folders.spansixmonths = gli ultimi 6 mesi

windows.folders.spanyear = l'ultimo anno

windows.folders.spanall = tutto

windows.folders.spannothing = niente da prima di oggi

windows.folders.frombefore = da prima di oggi

windows.folders.cloud.heading = file disponibili solo in linea

windows.folders.cloud.toggle = scarica i file disponibili solo in linea

windows.folders.cloud.previewoffone = 1 altro file è disponibile solo in linea ({ $size }) e non arriverà finché non lo apri su questo PC o consenti i download.

windows.folders.cloud.previewoffmany = altri { $count } file sono disponibili solo in linea ({ $size }) e non arriveranno finché non li apri su questo PC o consenti i download.

windows.folders.cloud.previewonone = prima se ne scarica 1 su questo PC ({ $size }).

windows.folders.cloud.previewonmany = prima se ne scaricano { $count } su questo PC ({ $size }).

windows.folders.cloud.waitingoffone = 1 file è disponibile solo in linea e non può ancora arrivare.

windows.folders.cloud.waitingoffmany = { $count } file sono disponibili solo in linea e non possono ancora arrivare.

windows.folders.cloud.downloadingone = 1 file disponibile solo in linea in attesa di essere scaricato.

windows.folders.cloud.downloadingmany = { $count } file disponibili solo in linea in attesa di essere scaricati.

windows.folders.cloud.pausedmeteredone = 1 file disponibile solo in linea è in attesa. i download sono in pausa su una connessione a consumo.

windows.folders.cloud.pausedmeteredmany = { $count } file disponibili solo in linea sono in attesa. i download sono in pausa su una connessione a consumo.

windows.folders.cloud.pausedbatteryone = 1 file disponibile solo in linea è in attesa. i download sono in pausa mentre è attivo il risparmio batteria.

windows.folders.cloud.pausedbatterymany = { $count } file disponibili solo in linea sono in attesa. i download sono in pausa mentre è attivo il risparmio batteria.

windows.folders.cloud.pausedofflineone = 1 file disponibile solo in linea attende che questo PC sia in linea e connesso al tuo diario.

windows.folders.cloud.pausedofflinemany = { $count } file disponibili solo in linea attendono che questo PC sia in linea e connesso al tuo diario.

windows.folders.cloud.offnote = i file disponibili solo in linea restano nel cloud finché non li apri su questo PC o attivi questa opzione. se per tipo o dimensione di un file arrivano solo i dettagli, questi arrivano comunque senza scaricarlo.

windows.folders.cloud.onnote = vengono scaricati solo i file il cui contenuto può arrivare. quando un file è nel tuo diario, l'app di solstone chiede a windows di liberare lo spazio della copia scaricata se è invariata. i download sono in pausa sulle connessioni a consumo e mentre è attivo il risparmio batteria.

windows.folders.cloud.confirmtitle = vuoi scaricare i file disponibili solo in linea?

windows.folders.cloud.confirmbody = attivando questa opzione, scarichi i file il cui contenuto può arrivare nel tuo diario. quando un file è nel diario, l'app di solstone chiede a windows di liberare lo spazio della copia scaricata se è invariata. i file che avevi già o che hai scelto di tenere su questo PC restano. i download sono in pausa sulle connessioni a consumo e mentre è attivo il risparmio batteria.

windows.folders.cloud.confirmsize = circa { $size } da scaricare.

windows.folders.cloud.confirmaction = scarica i file disponibili solo in linea

windows.addmore.browseall = sfoglia tutti gli importatori nel tuo diario

windows.addmore.browsealldesc = diari, blog, chat di IA, note e corpo

windows.addmore.choosefiles = scegli file su questo PC

windows.addmore.choosefilesdesc = PDF, audio, immagini o esportazione di un'app

windows.addmore.devicesunavailable = non è stato possibile caricare quali degli altri tuoi dispositivi usano queste fonti ora.

windows.addmore.empty = nulla corrisponde a "{ $query }".

windows.addmore.guide = guida

windows.addmore.includesfamily = include { $member }

windows.addmore.loadingnote = controllo del tuo diario in corso…

windows.addmore.localaudiodesc = microfono e suono del computer

windows.addmore.localbrowsersdesc = pagine sui siti che consenti nei tuoi browser

windows.addmore.localfoldersdesc = note, documenti e immagini dalle cartelle scelte

windows.addmore.localobsidiandesc = note markdown da un vault in locale

windows.addmore.localscreendesc = schermo e attività delle app

windows.addmore.localscreenshotsdesc = screenshot salvati su questo PC

windows.addmore.offlinenote = non è stato possibile connettersi al tuo diario ora. le fonti su questo PC e le importazioni di file funzionano ancora.

windows.addmore.openfailed = non è stato possibile aprire il tuo diario ora. riprova.

windows.addmore.openimports = apri importazioni nel tuo diario

windows.addmore.opensources = apri fonti nel tuo diario

windows.addmore.refusednote = il tuo diario ha smesso di accettare questo PC. abbina di nuovo questo PC per vedere le fonti che vi sono connesse, gli importatori di app e le fonti sugli altri tuoi dispositivi.

windows.addmore.searcharia = cerca fonti, app e importazioni

windows.addmore.searchclear = cancella ricerca

windows.addmore.searchplaceholder = cerca fonti, app o esportazioni

windows.addmore.sectionimports = importa da un'altra app

windows.addmore.sectionlocal = su questo PC

windows.addmore.sectionlocalactive = già su questo PC

windows.addmore.sectionotherdevices = disponibili sugli altri tuoi dispositivi

windows.addmore.sectionsyncs = connetti al tuo diario

windows.addmore.setup = configura

windows.addmore.unpairednote = connetti un diario per vedere le fonti che vi sono connesse, gli importatori di app e le fonti sugli altri tuoi dispositivi.

windows.addmore.unsupportednote = aggiorna il tuo diario per sfogliare qui le fonti e gli importatori del diario.

windows.addmore.usedon = usato su { $devices }

windows.dashboardlock.heading = blocco del pannello

windows.dashboardlock.locked = il pannello del tuo diario è bloccato

windows.dashboardlock.on = attivo per la finestra del diario nell'app di solstone su questo PC. le pagine aperte nel tuo browser si bloccano solo se imposti anche un PIN del diario.

windows.dashboardlock.options = apri le impostazioni del dispositivo

windows.dashboardlock.paused = il blocco del pannello è attivo, ma Windows Hello non è configurato ora, quindi questa app non può bloccare il pannello. il PIN del diario lo blocca comunque, se l'hai impostato. configura Windows Hello in Impostazioni, in Opzioni di accesso, o disattiva il blocco qui.

windows.dashboardlock.pausedunavailable = il blocco del pannello è attivo, ma lo sblocco del dispositivo non è disponibile su questo PC ora, quindi questa app non può bloccare il pannello. un PIN del diario sì: impostane uno nelle impostazioni del tuo diario se non l'hai ancora fatto, o disattiva il blocco qui.

windows.dashboardlock.pin = usa invece il PIN del diario

windows.dashboardlock.reason = sblocca il pannello del tuo diario

windows.dashboardlock.retry = sblocco non completato. riprova.

windows.dashboardlock.setup = configura Windows Hello nelle opzioni di accesso di windows per usare lo sblocco del dispositivo qui. puoi anche impostare un PIN del diario nelle impostazioni del tuo diario.

windows.dashboardlock.toggle = sblocca con Windows Hello

windows.dashboardlock.turnoff = disattiva il blocco del pannello

windows.dashboardlock.unavailable = Windows Hello non è disponibile su questo PC. per bloccare il pannello, imposta un PIN del diario nelle impostazioni del tuo diario.

windows.home.addmoresub = questo PC, diario, importazioni

windows.home.discoverynotnow = non ora

windows.home.discoveryobsidianheading = trovato su questo PC: Obsidian

windows.home.discoveryobsidianmany =
    { $count ->
         [one] trovato { $display } vault di Obsidian su questo PC.
         [many] trovati { $display } di vault di Obsidian su questo PC.
        *[other] trovati { $display } vault di Obsidian su questo PC.
        }

windows.home.discoveryobsidianone = attiva Obsidian per portare le note da { $vault } nel tuo diario.

windows.home.discoveryturnon = attiva

windows.import.stageddays =
    { $count ->
         [one] { $display } giorno pronto da rivedere nel tuo diario.
         [many] { $display } di giorni pronti da rivedere nel tuo diario.
        *[other] { $display } giorni pronti da rivedere nel tuo diario.
        }

windows.import.stagedfile = { $file } è da rivedere nel tuo diario.

windows.import.stagedthoughts =
    { $count ->
         [one] { $display } ragionamento pronto da rivedere nel tuo diario.
         [many] { $display } di ragionamenti pronti da rivedere nel tuo diario.
        *[other] { $display } ragionamenti pronti da rivedere nel tuo diario.
        }

windows.import.stagedthoughtsdays =
    { $thoughts ->
        [one] { $thoughtsDisplay } ragionamento in { $days ->
            [one] { $daysDisplay } giorno
            [many] { $daysDisplay } di giorni
           *[other] { $daysDisplay } giorni
        } pronto da rivedere nel tuo diario.
        [many] { $thoughtsDisplay } di ragionamenti in { $days ->
            [one] { $daysDisplay } giorno
            [many] { $daysDisplay } di giorni
           *[other] { $daysDisplay } giorni
        } pronti da rivedere nel tuo diario.
       *[other] { $thoughtsDisplay } ragionamenti in { $days ->
            [one] { $daysDisplay } giorno
            [many] { $daysDisplay } di giorni
           *[other] { $daysDisplay } giorni
        } pronti da rivedere nel tuo diario.
        }

windows.share.close = chiudi

windows.share.image = immagine condivisa

windows.share.many = portare questi elementi nel tuo diario?

windows.share.one = portare questo elemento nel tuo diario?

windows.share.text = testo condiviso

windows.share.uncertain = controlla l'importazione nell'app di solstone per vedere cosa è stato salvato prima di condividere di nuovo.

windows.share.unsupported = condividi testo, un'immagine o un file.

windows.socialjoin.checking = controllo in corso…

windows.socialjoin.discardinvite = scarta invito

windows.socialjoin.needsupdatebody = questo invito richiede una versione più recente del tuo diario che supporti la condivisione. l'invito resta salvato su questo dispositivo, così non dovrai fartelo inviare di nuovo. una volta aggiornato il tuo diario, riprova.

windows.socialjoin.needsupdatetitle = il tuo diario non può ancora aprire questo invito

windows.socialjoin.notreadybody = il tuo diario è ancora in fase di configurazione iniziale o ripristino. l'invito resta salvato su questo dispositivo, così non dovrai fartelo inviare di nuovo. completa l'operazione nel tuo diario, poi riprova.

windows.socialjoin.notreadytitle = il tuo diario non è ancora pronto

windows.socialjoin.openyourjournal = apri il tuo diario

windows.socialjoin.stillneedsupdate = controllato proprio ora. il tuo diario non può ancora aprire questo invito.

windows.socialjoin.stillnotready = controllato proprio ora. il tuo diario è ancora in fase di configurazione iniziale o ripristino.

windows.socialjoin.unreachable = non è stato possibile controllare il tuo diario ora. l'invito è ancora salvato su questo dispositivo. riprova tra poco.

windows.folders.photos.chooseinjournal = scegli cosa importare

windows.folders.photos.chooseolderinjournal = scegli foto meno recenti nel tuo diario

windows.folders.photos.exportgeneric = questa sembra un'esportazione di foto. apri il tuo diario per i dettagli.

windows.folders.photos.exporttakeout = questa sembra un'esportazione di Google Takeout. apri il tuo diario per i dettagli.

windows.folders.photos.futureonlynote = vale per le nuove foto aggiunte d'ora in poi. le foto meno recenti restano come sono, a meno che tu non le analizzi per sceglierle nel tuo diario.

windows.folders.photos.heading = foto in questa cartella

windows.folders.photos.interpretation = che tipo di cartella è

windows.folders.photos.interpretationnote = le raccolte personali di foto permettono al tuo diario di scegliere tra le foto con data in questa cartella. le cartelle miste escludono le foto a meno che non abbiano, oltre a una data, una valutazione positiva, una didascalia o parole chiave, oppure che tu le includa nel tuo diario.

windows.folders.photos.keeporiginals = conserva i file originali delle foto

windows.folders.photos.keeporiginalsnote = per impostazione predefinita entrano piccole copie delle foto scelte. attivando questa opzione vengono conservati i file originali (fino a 64 MB nei formati supportati) per le nuove foto scelte d'ora in poi. le foto già nel tuo diario restano come sono.

windows.folders.photos.mixed = cartella mista

windows.folders.photos.openjournal = apri nel tuo diario

windows.folders.photos.personal = raccolta personale di foto

windows.folders.photos.scanolder = analizza le foto meno recenti

windows.folders.photos.setupintro = l'app di solstone analizza prima i dettagli delle foto così il tuo diario può contare cosa c'è qui. le nuove foto idonee arrivano d'ora in poi, mentre quelle meno recenti restano come sono finché non scegli nel tuo diario fino a quando risalire.

windows.folders.photos.spanactivityonly = questo intervallo copre tutto il resto in questa cartella. le foto meno recenti restano come sono.

windows.folders.photos.status =
    { $count ->
        [one] { $inJournal } su { $selected } foto scelta nel tuo diario
        [many] { $inJournal } su { $selected } di foto scelte nel tuo diario
       *[other] { $inJournal } su { $selected } foto scelte nel tuo diario
    }

windows.folders.photos.statuschoose = scansione completata. apri il tuo diario per vedere i conteggi e scegliere cosa importare.

windows.folders.photos.statusinjournal =
    { $count ->
        [one] { $display } foto nel tuo diario
        [many] { $display } di foto nel tuo diario
       *[other] { $display } foto nel tuo diario
    }

windows.folders.photos.statusnewonlyolder = in attesa di nuove foto. apri il tuo diario per vedere i conteggi e scegliere le foto meno recenti.

windows.folders.photos.statusnone = ancora nessuna foto scelta.

windows.folders.photos.statusolderscanned = foto meno recenti analizzate. apri il tuo diario per vedere i conteggi e scegliere fino a quando risalire.

windows.folders.photos.statusoriginals =
    { $count ->
        [one] { $display } file originale scelto
        [many] { $display } di file originali scelti
       *[other] { $display } file originali scelti
    }

windows.folders.photos.statuspaused = la selezione delle foto è in pausa. non stanno arrivando foto.

windows.folders.photos.statusscanning = scansione dei dettagli delle foto in corso… nessuna foto arriva durante la scansione.

windows.folders.photos.statusscanpaused = scansione delle foto in pausa. riprendi per completare la scansione dei dettagli.

windows.folders.photos.statusundated =
    { $count ->
        [one] { $display } foto senza data di scatto. rivedila nel tuo diario.
        [many] { $display } di foto senza data di scatto. rivedile nel tuo diario.
       *[other] { $display } foto senza data di scatto. rivedile nel tuo diario.
    }

windows.folders.photos.statuswaitingnew = in attesa di nuove foto.

windows.folders.photos.unavailablecount =
    { $count ->
        [one] { $display } foto non disponibile
        [many] { $display } di foto non disponibili
       *[other] { $display } foto non disponibili
    }

windows.folders.photos.useselection = scegli le foto con il tuo diario

windows.folders.photos.useselectionoff = le foto esistenti restano come sono. attivare questa opzione vale solo per le nuove foto aggiunte d'ora in poi.

windows.folders.photos.useselectionon = l'app di solstone legge i dettagli delle foto così il tuo diario può scegliere quali foto importare prima che l'app legga i file completi.

windows.folders.photos.waitingdevice =
    { $count ->
        [one] { $display } foto in attesa su questo PC
        [many] { $display } di foto in attesa su questo PC
       *[other] { $display } foto in attesa su questo PC
    }

windows.import.discovery.a11ydismiss = ignora { $name }

windows.import.discovery.a11yimport = importa { $name }

windows.import.discovery.a11yrecover = mostra di nuovo { $name }

windows.import.discovery.a11yreveal = mostra { $name } in Esplora file

windows.import.discovery.actioncancel = annulla

windows.import.discovery.actioncheckagain = controlla di nuovo

windows.import.discovery.actioncheckanother = controlla un'altra cartella…

windows.import.discovery.actioncheckdefault = controlla { $folder }

windows.import.discovery.actionchecknow = controlla ora

windows.import.discovery.actionchooseanother = scegli un'altra cartella…

windows.import.discovery.actionchoosefolder = scegli una cartella…

windows.import.discovery.actionchooselocal = scegli una cartella locale…

windows.import.discovery.actionclose = chiudi risultati

windows.import.discovery.actiondismiss = ignora

windows.import.discovery.actionimport = importa…

windows.import.discovery.actionreveal = mostra in Esplora file

windows.import.discovery.actionshowagain = mostra di nuovo

windows.import.discovery.actionswitchrepeat = passa i controlli ripetuti a { $folder }

windows.import.discovery.actiontryagain = riprova

windows.import.discovery.actionturnoff = disattiva

windows.import.discovery.alldismissed = tutti i suggerimenti di questo controllo sono stati ignorati.

windows.import.discovery.cancelled = controllo annullato.

windows.import.discovery.checkedheader = controllata { $folder } · { $when }

windows.import.discovery.checkingdetail = lettura dei nomi dei file e degli elenchi nei file ZIP locali.

windows.import.discovery.checkingfolder = controllo di { $folder }…

windows.import.discovery.confirmbtnentire = importa intero file

windows.import.discovery.confirmbtnfile = importa file

windows.import.discovery.confirmbtnleave = lascia qui

windows.import.discovery.confirmdestination = destinazione

windows.import.discovery.confirmhealthsized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo tiene per un'ora così puoi vedere l'anteprima e confermare prima di aggiungere qualcosa, e rimuove automaticamente la copia caricata quando il processo termina.

windows.import.discovery.confirmhealthunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo tiene per un'ora così puoi vedere l'anteprima e confermare prima di aggiungere qualcosa, e rimuove automaticamente la copia caricata quando il processo termina.

windows.import.discovery.confirmmixedbloggersized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Blogger. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

windows.import.discovery.confirmmixedbloggerunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Blogger. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

windows.import.discovery.confirmmixedgeminisized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo l'attività Gemini. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione, salvo che "conserva gli originali" sia attivo per Gemini nel tuo diario.

windows.import.discovery.confirmmixedgeminiunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo l'attività Gemini. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione, salvo che "conserva gli originali" sia attivo per Gemini nel tuo diario.

windows.import.discovery.confirmmixedkeepbloggersized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Google Keep e Blogger. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

windows.import.discovery.confirmmixedkeepbloggerunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Google Keep e Blogger. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

windows.import.discovery.confirmmixedkeepsized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Google Keep. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

windows.import.discovery.confirmmixedkeepunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Google Keep. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

windows.import.discovery.confirmregularautoremovesized = questo file di { $size } va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

windows.import.discovery.confirmregularautoremoveunsized = questo file va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

windows.import.discovery.confirmregularkeepablesized = questo file di { $size } va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione, salvo che "conserva gli originali" sia attivo per questo formato nel tuo diario.

windows.import.discovery.confirmregularkeepableunsized = questo file va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione, salvo che "conserva gli originali" sia attivo per questo formato nel tuo diario.

windows.import.discovery.defermark = conferma la marca del tuo diario prima di cercare esportazioni. puoi comunque scegliere i file manualmente.

windows.import.discovery.deferoffline = il tuo diario non è raggiungibile ora, quindi questa app non può confermare quali formati di esportazione supporta. scegli i file manualmente o riprova quando la connessione è attiva.

windows.import.discovery.deferunpaired = connetti un diario per trovare esportazioni qui. il tuo diario indica a questa app quali formati supporta. puoi comunque scegliere i file manualmente.

windows.import.discovery.deferunsupported = aggiorna il tuo diario per trovare esportazioni supportate qui. puoi comunque scegliere i file manualmente.

windows.import.discovery.detailsb1 = guarda solo i file direttamente nella cartella scelta e gli elenchi di file nei file ZIP locali presenti.

windows.import.discovery.detailsb2 = non legge mai il contenuto degli elementi, non estrae archivi e non invia nomi di file, percorsi o corrispondenze fuori da questo computer.

windows.import.discovery.detailsb3 = salta i segnaposto solo cloud, i download attivi, i file nascosti, i collegamenti e gli archivi crittografati o illeggibili.

windows.import.discovery.detailsb4 = resta separato dalle cartelle in sincronizzazione; disattivare il controllo le lascia intatte.

windows.import.discovery.detailstoggle = che cosa guarda il controllo

windows.import.discovery.dismissedtoggle = ignorati ({ $count })

windows.import.discovery.emptyclean = nessuna esportazione supportata trovata in { $folder }.

windows.import.discovery.emptypartial = nessuna esportazione supportata trovata in { $folder }, ma non è stato possibile controllare alcuni elementi.

windows.import.discovery.heading = trova esportazioni

windows.import.discovery.issueaccess = l'app di solstone non è riuscita ad aprire questo elemento. controlla i permessi della cartella o scegli un'altra cartella.

windows.import.discovery.issuechanged = questo elemento è cambiato dall'ultimo controllo. rivedi i dettagli aggiornati e scegli di nuovo.

windows.import.discovery.issuefailed = non è stato possibile preparare questo elemento per l'importazione. controlla di nuovo e riprova.

windows.import.discovery.issuegone = quell'elemento non è più in { $folder }. controlla di nuovo per aggiornare l'elenco.

windows.import.discovery.issueunavailable = non è stato possibile confermare il tuo diario per questa importazione. controlla la connessione con il diario e riprova.

windows.import.discovery.kindblogger = possibile esportazione Blogger

windows.import.discovery.kindchat = possibile esportazione chat

windows.import.discovery.kindenex = possibile esportazione Evernote

windows.import.discovery.kindgemini = possibile esportazione di attività Gemini

windows.import.discovery.kindhealth = possibile esportazione Apple Health

windows.import.discovery.kindjournal = possibile esportazione Apple Journal

windows.import.discovery.kindkeep = possibile esportazione Google Keep

windows.import.discovery.kindkeepblogger = possibile esportazione Google Keep e Blogger

windows.import.discovery.metasized = { $folder } · { $size } · { $date }

windows.import.discovery.metaunsized = { $folder } · { $date }

windows.import.discovery.mixedcaveatgemini = ZIP misto · scegliendo questo l'intero file va al tuo diario per l'elaborazione dell'importazione; il tuo diario rimuove la copia caricata al termine, salvo che "conserva gli originali" sia attivo per Gemini.

windows.import.discovery.mixedcaveattakeout = ZIP misto · scegliendo questo l'intero file va al tuo diario per l'elaborazione dell'importazione; il tuo diario rimuove la copia caricata al termine.
windows.import.discovery.actionimportkeep = importa Google Keep…
windows.import.discovery.actionimportblogger = importa Blogger…
windows.import.discovery.actionimportkeepblogger = importa Google Keep e Blogger…
windows.import.discovery.a11yimportkeep = importa Google Keep da { $name }
windows.import.discovery.a11yimportblogger = importa Blogger da { $name }
windows.import.discovery.a11yimportkeepblogger = importa Google Keep e Blogger da { $name }
windows.import.discovery.reasonphotoskeep = l'elenco ZIP corrisponde a Google Foto e Google Keep.
windows.import.discovery.reasonphotosblogger = l'elenco ZIP corrisponde a Google Foto e Blogger.
windows.import.discovery.reasonphotoskeepblogger = l'elenco ZIP corrisponde a Google Foto, Google Keep e Blogger.
windows.import.discovery.mixedcaveatphotosdualkeep = la scansione delle foto avviene dove si trova il file, senza copiarlo per intero, e arrivano solo le foto memorabili. per importare Google Keep, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso, e arriva solo Google Keep.
windows.import.discovery.mixedcaveatphotosdualblogger = la scansione delle foto avviene dove si trova il file, senza copiarlo per intero, e arrivano solo le foto memorabili. per importare Blogger, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso, e arriva solo Blogger.
windows.import.discovery.mixedcaveatphotosdualkeepblogger = la scansione delle foto avviene dove si trova il file, senza copiarlo per intero, e arrivano solo le foto memorabili. per importare Google Keep e Blogger, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso, e arrivano solo Google Keep e Blogger.
windows.import.discovery.mixedcaveatphotosnoteskeep = ZIP misto · se scegli questo, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep, mai Google Foto, e il tuo diario rimuove la copia caricata al termine.
windows.import.discovery.mixedcaveatphotosnotesblogger = ZIP misto · se scegli questo, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Blogger, mai Google Foto, e il tuo diario rimuove la copia caricata al termine.
windows.import.discovery.mixedcaveatphotosnoteskeepblogger = ZIP misto · se scegli questo, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep e Blogger, mai Google Foto, e il tuo diario rimuove la copia caricata al termine.
windows.import.discovery.confirmwithphotoskeepsized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
windows.import.discovery.confirmwithphotoskeepunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
windows.import.discovery.confirmwithphotosbloggersized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Blogger, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
windows.import.discovery.confirmwithphotosbloggerunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Blogger, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
windows.import.discovery.confirmwithphotoskeepbloggersized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep e Blogger, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
windows.import.discovery.confirmwithphotoskeepbloggerunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep e Blogger, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
windows.import.discovery.confirmbtnsendentire = invia intero file

windows.import.discovery.onetimeaccess = l'app di solstone non è riuscita ad aprire { $folder }. controlla i permessi della cartella o scegli un'altra cartella.

windows.import.discovery.onetimecloudbody = prova un'altra cartella su questo computer o scegli manualmente il file di esportazione.

windows.import.discovery.onetimecloudheadline = l'app di solstone non può controllare { $folder }

windows.import.discovery.otherheader = controllo singolo · { $folder }

windows.import.discovery.othersubnote = i controlli ripetuti restano su { $repeatfolder }.

windows.import.discovery.overlaponetime = { $folder } è anche in sincronizzazione in cartelle. cercare esportazioni qui è separato e lascia intatta la sincronizzazione in cartelle.

windows.import.discovery.overlaprepeat = { $folder } è anche in sincronizzazione in cartelle. cercare esportazioni qui è separato; disattivarlo lascia la sincronizzazione attiva in cartelle.

windows.import.discovery.oversizechip = troppo grande

windows.import.discovery.oversizedetailsized = { $size } · questo file supera il limite di importazione di { $limit }. se il servizio offre esportazioni più piccole, richiedine una più piccola.

windows.import.discovery.oversizedetailunsized = questo file supera il limite di importazione di { $limit }. se il servizio offre esportazioni più piccole, richiedine una più piccola.

windows.import.discovery.pausedaccessbody = i suggerimenti precedenti sono stati nascosti. ripristina l'accesso o scegli un'altra cartella per riprendere i controlli.

windows.import.discovery.pausedaccessheadline = controllo in pausa · l'app di solstone non può accedere a { $folder }

windows.import.discovery.pausedcloudbody = prova un'altra cartella su questo computer o scegli manualmente il file di esportazione da { $folder }.

windows.import.discovery.pausedcloudheadline = controllo in pausa · l'app di solstone non può controllare { $folder }

windows.import.discovery.reasonblogger = l'elenco ZIP corrisponde a un'esportazione Blogger.

windows.import.discovery.reasonchat = l'elenco ZIP include conversations.json. il tuo diario capisce se è ChatGPT o Claude.

windows.import.discovery.reasonenex = file .enex.

windows.import.discovery.reasongemini = l'elenco ZIP corrisponde a un'esportazione di attività Gemini.

windows.import.discovery.reasonhealth = l'elenco ZIP corrisponde a un'esportazione Apple Health.

windows.import.discovery.reasonjournalfolder = la cartella corrisponde alla struttura di un'esportazione Apple Journal.

windows.import.discovery.reasonjournalzip = l'elenco ZIP corrisponde a un'esportazione Apple Journal.

windows.import.discovery.reasonkeep = l'elenco ZIP corrisponde a un'esportazione Google Keep.

windows.import.discovery.reasonkeepblogger = l'elenco ZIP corrisponde a Google Keep e Blogger.

windows.import.discovery.reasonmixedblogger = l'elenco ZIP corrisponde a Blogger insieme ad altri file.

windows.import.discovery.reasonmixedgemini = l'elenco ZIP corrisponde ad attività Gemini insieme ad altri file.

windows.import.discovery.reasonmixedkeep = l'elenco ZIP corrisponde a Google Keep insieme ad altri file.

windows.import.discovery.reasonmixedkeepblogger = l'elenco ZIP corrisponde a Google Keep e Blogger insieme ad altri file.

windows.import.discovery.repeatactiveidle = controllo automatico di { $folder }

windows.import.discovery.repeatmeta = ultimo controllo { $when }

windows.import.discovery.repeatmetapartial = ultimo controllo { $when } · alcuni elementi saltati

windows.import.discovery.repeatoptinempty = se hai richiesto un'esportazione che non è ancora arrivata, l'app di solstone può ricontrollare { $folder } al suo avvio, al risveglio di questo computer, quando apri importazione e circa ogni 15 minuti mentre l'app è in esecuzione. i controlli ripetuti leggono anche qui gli elenchi di file nei file ZIP locali e mostrano un conteggio su importazione quando arriva una nuova esportazione.

windows.import.discovery.repeatoptinenable = continua a controllare { $folder }

windows.import.discovery.repeatoptinheading = continuare a controllare { $folder }?

windows.import.discovery.repeatoptinmatches = l'app di solstone può ricontrollare { $folder } al suo avvio, al risveglio di questo computer, quando apri importazione e circa ogni 15 minuti mentre l'app è in esecuzione. i controlli ripetuti leggono anche qui gli elenchi di file nei file ZIP locali. i risultati di questo controllo restano così come sono; solo le nuove esportazioni che arrivano dopo mostrano un conteggio su importazione.

windows.import.discovery.repeatoptinnotnow = non ora

windows.import.discovery.scopedefault = controlla { $folder } per cercare esportazioni che il tuo diario può importare. il controllo legge i nomi dei file e gli elenchi di file nei file ZIP locali presenti, inclusi ZIP non correlati; il contenuto degli elementi resta chiuso e nulla va nel tuo diario finché non scegli un elemento.

windows.import.discovery.scopemanual = scegli una cartella locale in cui cercare esportazioni che il tuo diario può importare. il controllo legge i nomi dei file e gli elenchi di file nei file ZIP locali presenti, inclusi ZIP non correlati; il contenuto degli elementi resta chiuso e nulla va nel tuo diario finché non scegli un elemento.

windows.import.discovery.skippedbody = l'app di solstone salta i segnaposto cloud così nulla si scarica da solo, insieme a download attivi, collegamenti, elementi nascosti, file ZIP crittografati o illeggibili, archivi oltre il limite di elenco e gli elementi restanti se una cartella molto grande raggiunge il limite di controllo.

windows.import.discovery.skippedcounted = { $count ->
    [one] saltato { $count } elemento in { $folder } che non è stato possibile controllare.
    [many] saltati { $count } di elementi in { $folder } che non è stato possibile controllare.
   *[other] saltati { $count } elementi in { $folder } che non è stato possibile controllare.
}

windows.import.discovery.skippedlimit = non è stato possibile controllare alcuni elementi in { $folder }.

windows.import.discovery.skippedtoggle = perché alcuni elementi sono stati saltati

windows.import.discovery.splitgap = { $count ->
    [one] manca la parte { $missing } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
    [many] mancano le parti { $missing } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
   *[other] mancano le parti { $missing } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
}

windows.import.discovery.splitguidance = per importare in modo pulito, richiedi un'esportazione Google Takeout più piccola con il solo prodotto che vuoi.

windows.import.discovery.splitheading = { $count ->
    [one] possibile esportazione divisa · { $count } parte trovata
    [many] possibile esportazione divisa · { $count } di parti trovate
   *[other] possibile esportazione divisa · { $count } parti trovate
}

windows.import.discovery.splitunknown = { $count ->
    [one] è presente solo la parte { $parts } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
    [many] sono presenti solo le parti { $parts } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
   *[other] sono presenti solo le parti { $parts } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
}

windows.import.discovery.stopped = controllo di { $folder } interrotto; cancellati i suggerimenti salvati e l'elenco degli elementi ignorati. le importazioni già scelte non cambiano.

windows.import.discovery.switchbody = il controllo di { $oldfolder } si fermerà e gli elementi ignorati salvati verranno cancellati. le importazioni già scelte non cambiano.

windows.import.discovery.switchconfirm = cambia cartella

windows.import.discovery.switchheading = passare i controlli ripetuti a { $newfolder }?

windows.import.discovery.switchkeep = tieni { $oldfolder }

windows.import.discovery.xdghome = su questo computer non è impostata una cartella Download separata. l'app di solstone non controlla l'intera cartella personale; scegli invece una cartella specifica.

windows.import.tilediscovery = { $count ->
    [one] { $count } possibile esportazione
    [many] { $count } di possibili esportazioni
   *[other] { $count } possibili esportazioni
}

windows.import.tilediscoverya11y = { $count ->
    [one] importazione, { $count } possibile esportazione
    [many] importazione, { $count } di possibili esportazioni
   *[other] importazione, { $count } possibili esportazioni
}

windows.ui.takeoutphotos.action.addmissingparts = aggiungi le parti mancanti…
windows.ui.takeoutphotos.action.addmoreparts = aggiungi altre parti…
windows.ui.takeoutphotos.action.cancel = annulla
windows.ui.takeoutphotos.action.cancelimport = annulla l'importazione
windows.ui.takeoutphotos.action.cancelscan = annulla la scansione
windows.ui.takeoutphotos.action.chooseanotherfolder = scegli un'altra cartella…
windows.ui.takeoutphotos.action.choosearchives = scegli le parti dell'archivio compresso…
windows.ui.takeoutphotos.action.chooseexporttoresume = scegli l'esportazione per riprendere…
windows.ui.takeoutphotos.action.choosefolder = scegli una cartella decompressa…
windows.ui.takeoutphotos.action.close = chiudi
windows.ui.takeoutphotos.action.dismiss = ignora
windows.ui.takeoutphotos.action.done = fatto
windows.ui.takeoutphotos.action.locateexport = individua l'esportazione…
windows.ui.takeoutphotos.action.openreview = rivedi nel tuo diario
windows.ui.takeoutphotos.action.remove = rimuovi
windows.ui.takeoutphotos.action.removea11y = rimuovi { $name } dalla selezione
windows.ui.takeoutphotos.action.rescantoresume = riesegui la scansione per riprendere
windows.ui.takeoutphotos.action.scanagain = scansiona di nuovo
windows.ui.takeoutphotos.action.scanexport = scansiona l'esportazione
windows.ui.takeoutphotos.action.startfreshscan = avvia una nuova scansione
windows.ui.takeoutphotos.action.stophere = fermati qui
windows.ui.takeoutphotos.action.tryagain = riprova
windows.ui.takeoutphotos.action.viewinjournal = vedi nel tuo diario
windows.ui.takeoutphotos.availability.featuredisabled = la scansione delle foto di Google Takeout non è ancora pronta in questa build. la tua esportazione resta dov'è e non viene copiata.
windows.ui.takeoutphotos.availability.markunconfirmed = conferma la marca del tuo diario prima di scansionare un'esportazione di Google Takeout. nulla va nel tuo diario finché non lo fai.
windows.ui.takeoutphotos.availability.offline = in questo momento non ci si può connettere al tuo diario. l'app di solstone ha bisogno che il tuo diario scelga quali foto memorabili importare. riprova una volta stabilita la connessione.
windows.ui.takeoutphotos.availability.serviceunavailable = la scansione delle foto di Google Takeout non è disponibile in questo momento. la tua esportazione resta dov'è e non viene copiata.
windows.ui.takeoutphotos.availability.unpaired = connetti un diario per importare le foto di Google Takeout. il tuo diario sceglie quali foto memorabili importare.
windows.ui.takeoutphotos.cancelconfirm.heading = interrompere l'importazione delle foto?
windows.ui.takeoutphotos.cancelconfirm.keepgoing = continua
windows.ui.takeoutphotos.cancelconfirm.matched = { $count ->
    [one] 1 foto corrispondeva già a una foto nel tuo diario e resta collegata.
    [many] { $display } di foto corrispondevano già a foto nel tuo diario e restano collegate.
   *[other] { $display } foto corrispondevano già a foto nel tuo diario e restano collegate.
}
windows.ui.takeoutphotos.cancelconfirm.received = { $count ->
    [one] 1 foto è già arrivata nel tuo diario e resta lì; puoi rivedere questa importazione o eliminare singole foto nel tuo diario.
    [many] { $display } di foto sono già arrivate nel tuo diario e restano lì; puoi rivedere questa importazione o eliminare singole foto nel tuo diario.
   *[other] { $display } foto sono già arrivate nel tuo diario e restano lì; puoi rivedere questa importazione o eliminare singole foto nel tuo diario.
}
windows.ui.takeoutphotos.cancelconfirm.remaining = { $count ->
    [one] 1 foto rimanente non verrà importata.
    [many] { $display } di foto rimanenti non verranno importate.
   *[other] { $display } foto rimanenti non verranno importate.
}
windows.ui.takeoutphotos.cancelconfirm.stop = interrompi l'importazione delle foto
windows.ui.takeoutphotos.cancelconfirm.untouched = la tua esportazione resta intatta.
windows.ui.takeoutphotos.cancelled.bodynone = non è stato aggiunto nulla al tuo diario. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.cancelled.heading = importazione annullata
windows.ui.takeoutphotos.cancelled.nomore = non verranno importate altre foto. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.cancelled.received = { $count ->
    [one] 1 foto già arrivata resta nel tuo diario.
    [many] { $display } di foto già arrivate restano nel tuo diario.
   *[other] { $display } foto già arrivate restano nel tuo diario.
}
windows.ui.takeoutphotos.cancelled.stoppedheading = importazione interrotta
windows.ui.takeoutphotos.completed.availability = { $count ->
    [one] se il tuo diario la conserva, la foto compare nel giorno corrispondente appena il tuo diario la descrive.
    [many] le foto che il tuo diario conserva compaiono nei rispettivi giorni appena il tuo diario le descrive.
   *[other] le foto che il tuo diario conserva compaiono nei rispettivi giorni appena il tuo diario le descrive.
}
windows.ui.takeoutphotos.completed.localdups = { $count ->
    [one] 1 copia duplicata in questa esportazione è stata accorpata in locale.
    [many] { $display } di copie duplicate in questa esportazione sono state accorpate in locale.
   *[other] { $display } copie duplicate in questa esportazione sono state accorpate in locale.
}
windows.ui.takeoutphotos.completed.maincopyplain = la tua esportazione resta dov'è e rimane la tua copia principale.
windows.ui.takeoutphotos.completed.maincopyreceived = la tua esportazione resta dov'è e rimane la tua copia principale. puoi rivedere questa importazione o eliminare singole foto nel tuo diario.
windows.ui.takeoutphotos.completed.matched.allbody = { $count ->
    [one] l'unica foto scelta corrispondeva a una foto già nel tuo diario ed è stata collegata senza aggiungere un'altra copia.
    [many] tutte le { $display } foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
   *[other] tutte le { $display } foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
}
windows.ui.takeoutphotos.completed.matched.heading = corrispondenza trovata per le foto di Google Takeout
windows.ui.takeoutphotos.completed.matched.partialbody = { $count ->
    [one] 1 foto scelta corrispondeva a una foto già nel tuo diario ed è stata collegata senza aggiungere un'altra copia.
    [many] { $display } di foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
   *[other] { $display } foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
}
windows.ui.takeoutphotos.completed.otherleftout = { $count ->
    [one] 1 altra foto scelta era già stata esclusa nel tuo diario ed è rimasta esclusa.
    [many] { $display } di altre foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
   *[other] { $display } altre foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
}
windows.ui.takeoutphotos.completed.othermatched = { $count ->
    [one] 1 altra foto scelta corrispondeva a una foto già nel tuo diario ed è stata collegata senza aggiungere un'altra copia.
    [many] { $display } di altre foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
   *[other] { $display } altre foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
}
windows.ui.takeoutphotos.completed.othersuppressed = { $count ->
    [one] 1 altra foto scelta era già stata rimossa dal tuo diario ed è rimasta esclusa.
    [many] { $display } di altre foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
   *[other] { $display } altre foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
}
windows.ui.takeoutphotos.completed.received.heading = foto di Google Takeout ricevute
windows.ui.takeoutphotos.completed.received.plain = { $count ->
    [one] 1 foto è arrivata nel tuo diario.
    [many] { $display } di foto sono arrivate nel tuo diario.
   *[other] { $display } foto sono arrivate nel tuo diario.
}
windows.ui.takeoutphotos.completed.received.single = { $count ->
    [one] 1 foto è arrivata nel tuo diario ({ $date }).
    [many] { $display } di foto sono arrivate nel tuo diario ({ $date }).
   *[other] { $display } foto sono arrivate nel tuo diario ({ $date }).
}
windows.ui.takeoutphotos.completed.received.span = { $display } foto sono arrivate nel tuo diario ({ $earliest } – { $latest }).
windows.ui.takeoutphotos.completed.stayedout.allleftout = { $count ->
    [one] l'unica foto scelta era già stata esclusa nel tuo diario ed è rimasta esclusa.
    [many] tutte le { $display } foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
   *[other] tutte le { $display } foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
}
windows.ui.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
    [one] l'unica foto scelta era già stata rimossa dal tuo diario ed è rimasta esclusa.
    [many] tutte le { $display } foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
   *[other] tutte le { $display } foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
}
windows.ui.takeoutphotos.completed.stayedout.heading = nessuna nuova foto aggiunta
windows.ui.takeoutphotos.destination = destinazione
windows.ui.takeoutphotos.details.leftoutreceipt = { $count ->
    [one] 1 già esclusa nel tuo diario (rimasta esclusa)
    [many] { $display } già escluse nel tuo diario (rimaste escluse)
   *[other] { $display } già escluse nel tuo diario (rimaste escluse)
}
windows.ui.takeoutphotos.details.linked = { $count ->
    [one] 1 foto corrispondente a una già presente nel tuo diario (collegata)
    [many] { $display } di foto corrispondenti a foto già presenti nel tuo diario (collegate)
   *[other] { $display } foto corrispondenti a foto già presenti nel tuo diario (collegate)
}
windows.ui.takeoutphotos.details.localdups = { $count ->
    [one] 1 copia duplicata accorpata nell'esportazione
    [many] { $display } di copie duplicate accorpate nell'esportazione
   *[other] { $display } copie duplicate accorpate nell'esportazione
}
windows.ui.takeoutphotos.details.otherleftout = { $count ->
    [one] 1 altro elemento escluso
    [many] { $display } di altri elementi esclusi
   *[other] { $display } altri elementi esclusi
}
windows.ui.takeoutphotos.details.summary = dettagli dell'importazione
windows.ui.takeoutphotos.details.suppressed = { $count ->
    [one] 1 già rimossa dal tuo diario (rimasta esclusa)
    [many] { $display } già rimosse dal tuo diario (rimaste escluse)
   *[other] { $display } già rimosse dal tuo diario (rimaste escluse)
}
windows.ui.takeoutphotos.details.unreadable = { $count ->
    [one] 1 elemento illeggibile saltato
    [many] { $display } di elementi illeggibili saltati
   *[other] { $display } elementi illeggibili saltati
}
windows.ui.takeoutphotos.details.unsupported = { $count ->
    [one] 1 foto in un formato non supportato saltata
    [many] { $display } di foto in formati non supportati saltate
   *[other] { $display } foto in formati non supportati saltate
}
windows.ui.takeoutphotos.empty.noeligible.body = l'app di solstone non ha trovato foto JPEG o PNG idonee da controllare in questa esportazione. la tua esportazione resta intatta.
windows.ui.takeoutphotos.empty.noeligible.heading = nessuna foto idonea da controllare
windows.ui.takeoutphotos.empty.nomemorable.body = { $count ->
    [one] nessuna foto memorabile trovata su 1 foto controllata. la tua esportazione resta intatta.
    [many] nessuna foto memorabile trovata su { $display } di foto controllate. la tua esportazione resta intatta.
   *[other] nessuna foto memorabile trovata su { $display } foto controllate. la tua esportazione resta intatta.
}
windows.ui.takeoutphotos.empty.nomemorable.heading = nessuna foto memorabile da importare
windows.ui.takeoutphotos.empty.nophotos.body = l'app di solstone non ha trovato file di foto da controllare in questa esportazione. la tua esportazione resta intatta.
windows.ui.takeoutphotos.empty.nophotos.heading = nessuna foto trovata da controllare
windows.ui.takeoutphotos.failed.archive.body = una o più parti dell'archivio compresso sembrano danneggiate o incomplete. scarica di nuovo la parte interessata o richiedi una nuova esportazione da Google Takeout, poi riprova. non è stato copiato nulla.
windows.ui.takeoutphotos.failed.archive.bodypartial = una o più parti dell'archivio compresso sembrano danneggiate o incomplete. scarica di nuovo la parte interessata o richiedi una nuova esportazione da Google Takeout, poi riesegui la scansione per importare le foto rimanenti. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.failed.archive.heading = non è stato possibile leggere questo archivio compresso
windows.ui.takeoutphotos.failed.encrypted.body = l'app di solstone non può scansionare un archivio compresso protetto da password. decomprimilo prima e scegli invece la cartella. non è stato copiato nulla.
windows.ui.takeoutphotos.failed.encrypted.heading = non è stato possibile leggere l'archivio compresso cifrato
windows.ui.takeoutphotos.failed.folder.body = l'app di solstone non ha potuto finire di leggere questa cartella. controlla che contenga file locali leggibili e che non ci siano collegamenti, alias o segnaposto di file disponibili solo nel cloud, poi riprova. non è stato copiato nulla.
windows.ui.takeoutphotos.failed.folder.bodypartial = l'app di solstone non ha potuto finire di leggere questa cartella. controlla che contenga file locali leggibili e che non ci siano collegamenti, alias o segnaposto di file disponibili solo nel cloud, poi riesegui la scansione per importare le foto rimanenti. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.failed.folder.heading = non è stato possibile leggere questa cartella di esportazione
windows.ui.takeoutphotos.failed.generic.body = qualcosa è andato storto prima che l'importazione finisse. la tua esportazione resta dov'è e non viene copiata.
windows.ui.takeoutphotos.failed.generic.bodypartial = qualcosa è andato storto prima che l'importazione finisse. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.failed.generic.heading = non è stato possibile completare l'importazione delle foto di Google Takeout
windows.ui.takeoutphotos.failed.limit.body = questa esportazione contiene più file o dati di quanti ne possa gestire una singola importazione dalla posizione attuale. richiedi a Google Takeout un'esportazione completa con meno dati invece di escludere parti numerate. non è stato copiato nulla.
windows.ui.takeoutphotos.failed.limit.bodypartial = questa esportazione ha superato il limite per una singola importazione dalla posizione attuale. richiedi a Google Takeout un'esportazione completa con meno dati invece di escludere parti numerate. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.failed.limit.heading = l'esportazione è troppo grande per importarla tutta in una volta
windows.ui.takeoutphotos.failed.limittgz.body = questa esportazione TGZ ha superato il limite per un'importazione TGZ. decomprimila prima e scegli la cartella, oppure richiedi a Google Takeout un'esportazione ZIP o un'esportazione completa con meno dati. non è stato copiato nulla.
windows.ui.takeoutphotos.failed.limittgz.bodypartial = questa esportazione TGZ ha superato il limite per un'importazione TGZ. decomprimila prima e scegli la cartella, oppure richiedi a Google Takeout un'esportazione ZIP o un'esportazione completa con meno dati per importare le foto rimanenti. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.failed.limittgz.heading = l'esportazione è troppo grande per un'importazione TGZ
windows.ui.takeoutphotos.failed.space.body = libera spazio dove si trova il tuo diario, poi ricomincia. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.failed.space.bodypartial = libera spazio dove si trova il tuo diario, poi riesegui la scansione della tua esportazione invariata per importare il resto. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.failed.space.heading = spazio insufficiente per il tuo diario
windows.ui.takeoutphotos.heading = foto di Google Takeout
windows.ui.takeoutphotos.how.b1 = l'app di solstone legge in locale questi dati dalle parti ZIP o TGZ della tua esportazione o da una cartella di esportazione decompressa: le date e le posizioni delle foto, quali foto sono tra i preferiti e quali elementi sono screenshot, sono condivisi o si trovano nel cestino.
windows.ui.takeoutphotos.how.b2 = il tuo diario si basa solo su quei dettagli per scegliere quali foto memorabili associare alle tue giornate; i percorsi dei file, i nomi dei file, i nomi degli album e gli elenchi di persone restano su questo PC.
windows.ui.takeoutphotos.how.b3 = finché non confermi, il contenuto visivo delle foto non arriva nel tuo diario. dopo la conferma arrivano solo copie di piccole dimensioni delle foto scelte.
windows.ui.takeoutphotos.how.b4 = le foto condivise restano escluse a meno che tu non le abbia aggiunte ai preferiti.
windows.ui.takeoutphotos.how.b5 = questa versione legge le foto JPEG e PNG; i video vengono saltati e altri formati di foto come HEIC vengono saltati e conteggiati.
windows.ui.takeoutphotos.how.b6 = dopo la tua conferma, gli archivi compressi TGZ richiedono un secondo passaggio di lettura in locale per le foto scelte.
windows.ui.takeoutphotos.how.b7 = i segnaposto dei file disponibili solo nel cloud non vengono scaricati e questa funzione non accede mai a Google né continua a controllare da sola la tua esportazione.
windows.ui.takeoutphotos.how.trigger = come funziona la scansione
windows.ui.takeoutphotos.interrupted.changedheading = in pausa · esportazione modificata
windows.ui.takeoutphotos.interrupted.changedscanbody = poiché l'esportazione è cambiata durante la scansione, avvia una nuova scansione. non è entrato nulla nel tuo diario.
windows.ui.takeoutphotos.interrupted.changedtransferbody = poiché l'esportazione è cambiata dopo la scansione, avvia una nuova scansione per importare le foto rimanenti.
windows.ui.takeoutphotos.interrupted.errorbodyinplace = qualcosa ha interrotto questa importazione prima che finisse. riesegui la scansione della tua esportazione invariata e conferma di nuovo per importare le foto rimanenti.
windows.ui.takeoutphotos.interrupted.errorbodyrechoose = qualcosa ha interrotto questa importazione prima che finisse. scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione delle foto rimanenti.
windows.ui.takeoutphotos.interrupted.missingbody = riconnetti l'unità o individua l'esportazione invariata per rieseguire la scansione e finire di importare il resto.
windows.ui.takeoutphotos.interrupted.missingheading = non è stato possibile riprendere · esportazione non trovata
windows.ui.takeoutphotos.interrupted.offlineautobody = riprende automaticamente se il tuo diario si riconnette prima che questa esecuzione scada; altrimenti puoi rieseguire la scansione della tua esportazione invariata per finire.
windows.ui.takeoutphotos.interrupted.offlineautoheading = in pausa · in attesa del tuo diario
windows.ui.takeoutphotos.interrupted.offlinemanualheading = in pausa · diario non raggiungibile
windows.ui.takeoutphotos.interrupted.offlinemanualinplacebody = non ci si poteva connettere al tuo diario. quando si riconnette, riesegui la scansione della tua esportazione invariata e conferma di nuovo per importare le foto rimanenti.
windows.ui.takeoutphotos.interrupted.offlinemanualrechoosebody = non ci si poteva connettere al tuo diario. quando si riconnette, scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione delle foto rimanenti.
windows.ui.takeoutphotos.interrupted.restartbodyinplace = { $count ->
    [one] resta 1 foto da importare. riesegui la scansione della tua esportazione invariata e conferma di nuovo per importarla.
    [many] restano { $display } di foto da importare. riesegui la scansione della tua esportazione invariata e conferma di nuovo per importare il resto.
   *[other] restano { $display } foto da importare. riesegui la scansione della tua esportazione invariata e conferma di nuovo per importare il resto.
}
windows.ui.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
    [one] resta 1 foto da importare. scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione della foto.
    [many] restano { $display } di foto da importare. scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione del resto.
   *[other] restano { $display } foto da importare. scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione del resto.
}
windows.ui.takeoutphotos.interrupted.restartbodyunknown = la tua importazione precedente non è finita. scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione delle foto rimanenti.
windows.ui.takeoutphotos.interrupted.restartheadingcounts = { $count ->
    [one] importazione in pausa a { $doneDisplay } su 1 foto scelta
    [many] importazione in pausa a { $doneDisplay } su { $totalDisplay } di foto scelte
   *[other] importazione in pausa a { $doneDisplay } su { $totalDisplay } foto scelte
}
windows.ui.takeoutphotos.interrupted.restartheadingplain = importazione in pausa
windows.ui.takeoutphotos.interrupted.scanbody = non è entrato nulla nel tuo diario. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.interrupted.scanheading = la scansione non è finita
windows.ui.takeoutphotos.issue.cloud.body = per evitare di avviare download, l'app di solstone non apre i segnaposto dei file disponibili solo nel cloud. scarica prima l'intera esportazione in locale, poi sceglila di nuovo.
windows.ui.takeoutphotos.issue.cloud.heading = { $count ->
    [one] 1 file non scaricato su questo PC
    [many] { $display } di file non scaricati su questo PC
   *[other] { $display } file non scaricati su questo PC
}
windows.ui.takeoutphotos.issue.gap.bodyplural = Google Takeout può mettere una foto in una parte e il file che ne indica la data in un'altra. aggiungi le parti { $missing } prima della scansione, così si possono associare le foto ai file con le rispettive date anche se si trovano in parti diverse.
windows.ui.takeoutphotos.issue.gap.bodysingular = Google Takeout può mettere una foto in una parte e il file che ne indica la data in un'altra. aggiungi la parte { $missing } prima della scansione, così si possono associare le foto ai file con le rispettive date anche se si trovano in parti diverse.
windows.ui.takeoutphotos.issue.gap.headingplural = mancano le parti { $missing }
windows.ui.takeoutphotos.issue.gap.headingsingular = manca la parte { $missing }
windows.ui.takeoutphotos.issue.location.body = scegli file o una cartella su un'unità locale, non un collegamento, un alias o una cartella di rete. non è stato copiato nulla.
windows.ui.takeoutphotos.issue.location.heading = posizione dell'esportazione non supportata
windows.ui.takeoutphotos.issue.mixed.body = scegli parti ZIP o TGZ distinte e numerate da una singola esportazione di Google Takeout.
windows.ui.takeoutphotos.issue.mixed.heading = queste parti non possono essere scansionate insieme
windows.ui.takeoutphotos.issue.notphotos.body = l'app di solstone non ha trovato un'esportazione di Google Foto in ciò che hai scelto. i tuoi file restano intatti.
windows.ui.takeoutphotos.issue.notphotos.bodysuggested = sembra che si tratti di { $kind } e non di Google Foto. usa invece "scegli i file…".
windows.ui.takeoutphotos.issue.notphotos.heading = nessuna esportazione di Google Foto trovata qui
windows.ui.takeoutphotos.issue.pickerlimit.body = puoi scegliere fino a 128 parti dell'archivio compresso alla volta, quindi questa selezione è stata svuotata, incluse eventuali parti scelte prima. scegli di nuovo tutte le parti in gruppi di massimo 128, usando "aggiungi altre parti…" prima di avviare un'unica scansione. questo limite non significa che ti serva una nuova esportazione, e le importazioni precedenti e qualsiasi importazione in pausa restano intatte.
windows.ui.takeoutphotos.issue.pickerlimit.heading = troppe parti dell'archivio compresso scelte in una volta
windows.ui.takeoutphotos.issue.unreadable.body = l'app di solstone non ha potuto aprire questa esportazione locale. controlla che i file siano leggibili su un'unità locale e riprova. non è stato copiato nulla.
windows.ui.takeoutphotos.issue.unreadable.heading = non è stato possibile leggere ciò che hai scelto
windows.ui.takeoutphotos.picker.helper = seleziona tutte le parti ZIP o TGZ di una stessa esportazione, oppure scegli una cartella di Google Takeout decompressa.
windows.ui.takeoutphotos.preparing.archives = { $count ->
    [one] 1 parte di archivio compresso selezionata ({ $size })
    [many] { $display } di parti di archivio compresso selezionate ({ $size })
   *[other] { $display } parti di archivio compresso selezionate ({ $size })
}
windows.ui.takeoutphotos.preparing.folder = cartella di esportazione decompressa: { $folder }
windows.ui.takeoutphotos.preparing.tgznote = le parti TGZ vengono lette dall'inizio alla fine, quindi l'archivio compresso viene letto in locale una volta durante la scansione e una durante l'importazione delle foto scelte.
windows.ui.takeoutphotos.preparing.unknowntotal = { $count ->
    [one] la parte { $parts } è selezionata. Google Takeout non indica quante parti compongono un'esportazione, quindi aggiungi le eventuali parti rimanenti prima della scansione.
    [many] le parti { $parts } sono selezionate. Google Takeout non indica quante parti compongono un'esportazione, quindi aggiungi le eventuali parti rimanenti prima della scansione.
   *[other] le parti { $parts } sono selezionate. Google Takeout non indica quante parti compongono un'esportazione, quindi aggiungi le eventuali parti rimanenti prima della scansione.
}
windows.ui.takeoutphotos.prescan.disclosure = la tua esportazione resta esattamente dov'è e rimane la tua copia principale. l'app di solstone non copia mai l'intero archivio compresso. vengono importate solo copie di piccole dimensioni delle foto memorabili. leggere in locale un'esportazione di grandi dimensioni può richiedere un po' di tempo.
windows.ui.takeoutphotos.recap.leftout = { $count ->
    [one] 1 foto scelta era già stata esclusa nel tuo diario ed è rimasta esclusa.
    [many] { $display } di foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
   *[other] { $display } foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
}
windows.ui.takeoutphotos.recap.matched = { $count ->
    [one] 1 foto scelta corrispondeva a una foto già nel tuo diario e resta collegata.
    [many] { $display } di foto scelte corrispondevano a foto già nel tuo diario e restano collegate.
   *[other] { $display } foto scelte corrispondevano a foto già nel tuo diario e restano collegate.
}
windows.ui.takeoutphotos.recap.none = non è ancora arrivata nessuna nuova foto.
windows.ui.takeoutphotos.recap.received = { $count ->
    [one] 1 foto è già arrivata nel tuo diario e resta lì.
    [many] { $display } di foto sono già arrivate nel tuo diario e restano lì.
   *[other] { $display } foto sono già arrivate nel tuo diario e restano lì.
}
windows.ui.takeoutphotos.recap.suppressed = { $count ->
    [one] 1 foto scelta era già stata rimossa dal tuo diario ed è rimasta esclusa.
    [many] { $display } di foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
   *[other] { $display } foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
}
windows.ui.takeoutphotos.review.body = la scansione è finita. rivedi nel tuo diario le foto scelte, l'intervallo di date e i dettagli prima che venga importato qualcosa. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.review.bodyresuming = la nuova scansione della tua esportazione invariata è finita. conferma nel tuo diario per importare le foto rimanenti. la tua esportazione resta dov'è.
windows.ui.takeoutphotos.review.heading = da rivedere nel tuo diario
windows.ui.takeoutphotos.review.headingresuming = da confermare nel tuo diario
windows.ui.takeoutphotos.scan.localdetail = in locale sono in corso la lettura dei dettagli delle foto e l'associazione delle rispettive date. non è ancora stata importata nessuna foto.
windows.ui.takeoutphotos.scan.localheading = scansione in corso della tua esportazione nella sua posizione attuale…
windows.ui.takeoutphotos.scan.partcounter = parte { $done } di { $total }
windows.ui.takeoutphotos.scan.photoschecked = { $count ->
    [one] 1 foto controllata
    [many] { $display } di foto controllate
   *[other] { $display } foto controllate
}
windows.ui.takeoutphotos.scan.photosfound = { $count ->
    [one] 1 foto trovata
    [many] { $display } di foto trovate
   *[other] { $display } foto trovate
}
windows.ui.takeoutphotos.scan.selectingdetail = in base a quei dettagli, il tuo diario sta scegliendo quali foto associare alle tue giornate. non è ancora stata importata nessuna foto.
windows.ui.takeoutphotos.scan.selectingheading = scelta delle foto memorabili con il tuo diario in corso…
windows.ui.takeoutphotos.scan.unreadableskipped = { $count ->
    [one] 1 elemento illeggibile saltato
    [many] { $display } di elementi illeggibili saltati
   *[other] { $display } elementi illeggibili saltati
}
windows.ui.takeoutphotos.scan.unsupportedskipped = { $count ->
    [one] 1 foto in un formato non supportato saltata
    [many] { $display } di foto in formati non supportati saltate
   *[other] { $display } foto in formati non supportati saltate
}
windows.ui.takeoutphotos.tile.attention = foto di Google Takeout · apri "importazione" per vedere perché
windows.ui.takeoutphotos.tile.paused = foto di Google Takeout
windows.ui.takeoutphotos.tile.review = rivedi le foto di Google Takeout
windows.ui.takeoutphotos.tile.scanning = foto di Google Takeout
windows.ui.takeoutphotos.tile.scanningword = scansione in corso
windows.ui.takeoutphotos.tile.sending = { $count ->
    [one] { $doneDisplay } su 1 foto di Google Takeout
    [many] { $doneDisplay } su { $totalDisplay } di foto di Google Takeout
   *[other] { $doneDisplay } su { $totalDisplay } foto di Google Takeout
}
windows.ui.takeoutphotos.transfer.arrived = { $count ->
    [one] 1 foto è arrivata nel tuo diario.
    [many] { $display } di foto sono arrivate nel tuo diario.
   *[other] { $display } foto sono arrivate nel tuo diario.
}
windows.ui.takeoutphotos.transfer.availability = le foto che il tuo diario conserva compaiono nei rispettivi giorni appena il tuo diario le descrive.
windows.ui.takeoutphotos.transfer.heading = importazione delle foto scelte in corso…
windows.ui.takeoutphotos.transfer.linked = { $count ->
    [one] 1 foto corrispondeva a una foto già nel tuo diario ed è stata collegata senza aggiungere un'altra copia.
    [many] { $display } di foto corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
   *[other] { $display } foto corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
}
windows.ui.takeoutphotos.transfer.progressarrived = { $count ->
    [one] { $doneDisplay } su 1 foto arrivata nel tuo diario
    [many] { $doneDisplay } su { $totalDisplay } di foto arrivate nel tuo diario
   *[other] { $doneDisplay } su { $totalDisplay } foto arrivate nel tuo diario
}
windows.ui.takeoutphotos.transfer.progressfinished = { $count ->
    [one] operazione completata per { $doneDisplay } su 1 foto scelta
    [many] operazione completata per { $doneDisplay } su { $totalDisplay } di foto scelte
   *[other] operazione completata per { $doneDisplay } su { $totalDisplay } foto scelte
}
windows.ui.takeoutphotos.transfer.tgznote = è in corso la lettura in locale delle foto scelte dal tuo archivio compresso TGZ.
windows.ui.takeoutphotos.transfer.unreadableskipped = { $count ->
    [one] 1 elemento illeggibile è stato saltato durante la scansione.
    [many] { $display } di elementi illeggibili sono stati saltati durante la scansione.
   *[other] { $display } elementi illeggibili sono stati saltati durante la scansione.
}
windows.ui.takeoutphotos.transfer.unsupportedskipped = { $count ->
    [one] 1 foto in un formato non supportato è stata saltata durante la scansione.
    [many] { $display } di foto in formati non supportati sono state saltate durante la scansione.
   *[other] { $display } foto in formati non supportati sono state saltate durante la scansione.
}
windows.ui.takeoutphotos.unsupported.body = il tuo diario ha bisogno di un aggiornamento per scegliere le foto in base a una scansione dell'esportazione di Google Takeout nella sua posizione attuale. la tua esportazione resta dov'è e non viene copiata.
windows.ui.takeoutphotos.unsupported.heading = aggiorna il tuo diario per importare le foto di Google Takeout
windows.ui.takeoutphotos.discovery.kindphotos = possibile esportazione Google Foto
windows.ui.takeoutphotos.discovery.kindphotosmixedzip = possibile esportazione Google Foto · ZIP misto
windows.ui.takeoutphotos.discovery.kindphotosmixedexport = possibile esportazione Google Foto · esportazione mista
windows.ui.takeoutphotos.discovery.reasonphotos = l'elenco ZIP corrisponde a Google Foto.
windows.ui.takeoutphotos.discovery.reasonphotosgroup = { $count ->
    [one] l'elenco ZIP corrisponde a Google Foto in 1 parte.
    [many] gli elenchi ZIP corrispondono a Google Foto in { $display } di parti.
   *[other] gli elenchi ZIP corrispondono a Google Foto in { $display } parti.
}
windows.ui.takeoutphotos.discovery.guarantee = la scansione avviene dove si trova l'archivio compresso. non viene copiato per intero, arrivano solo le foto memorabili e la tua esportazione resta la copia principale.
windows.ui.takeoutphotos.discovery.mixedcaveat = gli altri prodotti Google Takeout in questa esportazione non vengono importati qui. per importare un altro prodotto Google Takeout supportato, richiedi un'esportazione separata senza Google Foto.
windows.ui.takeoutphotos.discovery.action.scanphotos = scansiona foto…
windows.ui.takeoutphotos.discovery.a11y.scanphotos = rivedi e scansiona le foto da { $name }
windows.import.recentarrivedplaina11y = { $name }, arrivato nel tuo diario, { $relative }.
windows.import.recentcomplete = importazione completata · { $relative }
windows.import.recentcompletea11y = { $name }, importazione completata, { $relative }. apri nel tuo diario.
windows.import.recentcompleteplaina11y = { $name }, importazione completata, { $relative }.
windows.import.recentfailed = importazione non riuscita · { $relative }
windows.import.recentfaileda11y = { $name }, importazione non riuscita, { $relative }. apri nel tuo diario.
windows.import.recentfailedplaina11y = { $name }, importazione non riuscita, { $relative }.

windows.pair.abandon = ricominciare l'abbinamento?

windows.pair.abandonbody = se ricominci, questo abbinamento incompleto verrà cancellato in locale. ti servirà un nuovo link dal tuo diario.

windows.pair.alreadypaired = questo PC è già abbinato. il tuo abbinamento attuale non è cambiato.

windows.pair.checking = controllo della connessione in corso…

windows.pair.compare = confronta entrambe le immagini, i loro colori e angoli, ed entrambe le parole con la marca nella vista rete del tuo diario.

windows.pair.details = marca completa

windows.pair.disconnect = disconnetti questo PC

windows.pair.disconnectbody = ciò che è già arrivato nel tuo diario resta lì. da questo PC non arriva più nulla nel tuo diario e ciò che è ancora in attesa va al prossimo diario che abbini. questo PC potrebbe restare nell'elenco del tuo diario finché non lo rimuovi da lì.

windows.pair.disconnectconfirm = disconnettere questo PC?

windows.pair.disconnectfailed = non è stato possibile completare la disconnessione di questo PC. riprova.

windows.pair.disconnectfirst = questo PC è già abbinato. disconnetti prima questo PC per abbinare un nuovo diario. il tuo abbinamento attuale non è cambiato.

windows.pair.ended = questo abbinamento è terminato

windows.pair.endedbody = questo dispositivo ha bisogno di un nuovo abbinamento per connettersi al tuo diario.

windows.pair.full = { $color1 } { $picture1 } { $angle1 }° · { $color2 } { $picture2 } { $angle2 }° · { $word1 } · { $word2 }

windows.pair.insecure = questo link usa un indirizzo relay senza HTTPS. ottieni un nuovo link di abbinamento dal tuo diario.

windows.pair.interrupted = l'abbinamento si è interrotto prima che tu potessi controllare la marca. apri un nuovo link dal tuo diario.

windows.pair.invalid = questo link di abbinamento non funzionerà. ottienine uno nuovo dal tuo diario.

windows.pair.keep = mantieni questo tentativo

windows.pair.keeppaired = mantieni l'abbinamento

windows.pair.link = usa un nuovo link

windows.pair.local = effettuare l'abbinamento con il diario su questo computer?

windows.pair.localcheck = controlla la marca nella vista rete del tuo diario prima dell'abbinamento.

windows.pair.localfail = non è stato possibile verificare il diario su questo computer. apri il tuo diario con lo stesso account di accesso al computer e riprova.

windows.pair.localmismatch = il diario su questo computer non corrisponde al link di abbinamento. ricomincia dal tuo diario.

windows.pair.mismatch = le marche non corrispondono. ottieni un nuovo link di abbinamento dal tuo diario.

windows.pair.pending = i tuoi progressi sono su questo dispositivo. riprova per completare l'abbinamento.

windows.pair.restart = ricomincia l'abbinamento

windows.pair.retained = il tuo abbinamento è ancora su questo dispositivo. controlla che il tuo diario sia in esecuzione e riprova.

windows.pair.storagebody = non è stato possibile leggere o salvare i dettagli dell'abbinamento su questo PC.

windows.pair.unfinished = l'abbinamento non è confermato

windows.pair.unknown = non è stato possibile verificare la connessione

windows.pair.unreadable = non è stato possibile mostrare la marca del tuo diario. riprova prima dell'abbinamento.
windows.addmore.localclaudecodedesc = ciò che hai scritto in Claude Code, la risposta precedente e l'ultima risposta di ogni sessione
windows.addmore.localcodexdesc = ciò che hai scritto in Codex, la risposta precedente e l'ultima risposta di ogni sessione
windows.agents.automationwarning = usalo solo per le sessioni in cui scrivi di persona. evitalo se qui un altro strumento controlla o incapsula { $agent }, perché l'input automatizzato sembra uguale al tuo.
windows.agents.checking = controllo delle sessioni in corso…
windows.agents.checkingdetail = controllo delle tue sessioni di { $agent } in corso…
windows.agents.choicehelper = con "tieni attivo", la tua cronologia esistente entra nel tuo diario e la fonte resta attiva per le nuove sessioni. con "importa una volta", importi la cronologia esistente una sola volta e la fonte resta disattivata.
windows.agents.claudecodebreath = l'app di solstone prende ciò che hai scritto in Claude Code insieme alla risposta precedente, e l'ultima risposta di ogni sessione dopo 30 minuti di inattività. tutto va nel tuo diario. l'output degli strumenti e le sessioni non interattive o SDK restano fuori. i prompt più vecchi delle trascrizioni conservate da Claude Code arrivano senza risposte.
windows.agents.codexbreath = l'app di solstone prende ciò che hai scritto in Codex insieme alla risposta precedente, e l'ultima risposta di ogni sessione dopo 30 minuti di inattività. tutto va nel tuo diario. l'output degli strumenti e le sessioni non interattive o SDK restano fuori.
windows.agents.importing = importazione della cronologia in corso…
windows.agents.importingdetail = importazione della tua cronologia di { $agent } in corso…
windows.agents.importonce = importa una volta
windows.agents.keepon = tieni attivo
windows.agents.paused = in pausa mentre l'app di solstone è in pausa.
windows.agents.staysinjournal = ciò che è già nel tuo diario resta se lo disattivi.
windows.agents.trouble = problema con le tue sessioni di { $agent }. controlla che i registri delle sessioni di { $agent } siano leggibili e che il tuo diario sia raggiungibile e aggiornato, poi riprova.
windows.agents.troublesub = non è stato possibile finire
windows.agents.turnoff = disattiva
windows.agents.waiting = { $count ->
    [one] 1 in attesa di sincronizzazione
    [many] { $display } in attesa di sincronizzazione
   *[other] { $display } in attesa di sincronizzazione
}
windows.audio.enablemics = riattiva i microfoni
windows.audio.micfaultdetail = la ricezione dal microfono si è interrotta dopo i nuovi tentativi. controlla la connessione del microfono, poi riavvia la ricezione.
windows.audio.micfaulttile = la ricezione dal microfono si è interrotta.
windows.audio.micsdisabled = tutti i microfoni sono disattivati.
windows.audio.soundfaultdetail = la ricezione dell'audio del computer si è interrotta dopo i nuovi tentativi. controlla l'uscita audio, poi riavvia la ricezione.
windows.audio.soundfaulttile = la ricezione dell'audio del computer si è interrotta.
windows.browser.storagefailed = non è stato possibile leggere le pagine del browser su questo PC. non è stato rimosso niente.
windows.glow.close.a11y = chiudi glow
windows.glow.editor.placeholder.a11y = pensiero scritto
windows.glow.guide.desktop.body = in modalità voce, il microfono è attivo e ciò che condividi va direttamente nel tuo diario. i glow insegnano anche al tuo diario la tua voce.
windows.glow.guide.desktop.cta = ho capito
windows.glow.guide.desktop.title = come funziona glow
windows.glow.guide.footer.desktop = scrivere disattiva il microfono. anche cambiare finestra, ridurre a icona o bloccare lo schermo termina il glow.
windows.glow.guide.footer.shortcuts.desktop = puoi anche impostare una scorciatoia da tastiera nelle impostazioni di glow per aprire un glow da qualsiasi punto.
windows.glow.guide.motion.pause.a11y = metti in pausa le animazioni
windows.glow.guide.motion.play.a11y = riproduci le animazioni
windows.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W o passa sopra la × in alto a destra
windows.glow.guide.tile.finish.title = concludi
windows.glow.guide.tile.open.caption.windows = Ctrl+G nell'app · area di notifica
windows.glow.guide.tile.open.title = apri un glow
windows.glow.guide.tile.type.caption.desktop = fai clic al centro o inizia a scrivere
windows.glow.guide.tile.type.title = scrivi invece
windows.glow.guide.tile.voice.caption.winlinux = fai clic sul bordo o Ctrl+Shift+M
windows.glow.guide.tile.voice.title = torna alla voce
windows.glow.menu.item = apri glow
windows.glow.mode.type.a11y = passa alla scrittura
windows.glow.mode.voice.a11y = passa alla voce
windows.glow.name = glow
windows.glow.settings.guide.button = mostra come funziona glow
windows.glow.settings.inputs.heading = ingressi
windows.glow.settings.mic.default = predefinito di sistema
windows.glow.settings.mic.denied = l'accesso al microfono è disattivato
windows.glow.settings.mic.label = microfono
windows.glow.settings.mic.listfailed = non è stato possibile elencare i microfoni
windows.glow.settings.mic.none = nessun microfono trovato
windows.glow.settings.mic.selectedmissing = { $name } non è connesso
windows.glow.settings.openossettings = apri impostazioni
windows.glow.settings.savefailed = non è stato possibile salvare le impostazioni di glow. riprova tra un momento.
windows.glow.settings.scene.garden = giardino
windows.glow.settings.scene.heading = scena
windows.glow.settings.scene.stars = stelle
windows.glow.settings.sensitivity.heading = sensibilità della voce
windows.glow.settings.sensitivity.help = quanto intensamente la scena risponde a una voce bassa.
windows.glow.settings.sensitivity.reset = reimposta a 3x
windows.glow.settings.shortcut.heading = scorciatoia da tastiera
windows.glow.settings.shortcut.help = apri un glow da qualsiasi punto su questo computer.
windows.glow.settings.title = glow
windows.glow.state.micdenied.desktop = microfono disattivato · solo scrittura
windows.glow.state.miclost = microfono disconnesso · passaggio alla scrittura
windows.glow.state.micmissing = nessun microfono trovato · solo scrittura
windows.glow.state.micselectedmissing = microfono selezionato non connesso · solo scrittura
windows.glow.state.micunavailable = microfono non disponibile · solo scrittura
windows.glow.state.notready = glow non è ancora pronto su questo dispositivo. deve ancora completare la configurazione iniziale dal tuo diario.
windows.glow.state.notready.retry = riprova
windows.glow.state.openfailed = non è stato possibile aprire glow in questo momento. riprova tra un momento.
windows.glow.state.savefailed.generic = non è stato possibile salvare un glow su questo dispositivo. riprova tra un momento.
windows.glow.state.savefailed.storagefull = non è stato possibile salvare un glow perché lo spazio di archiviazione è pieno. libera spazio su questo dispositivo e riprova.
windows.glow.state.sendconflict = non è stato possibile aggiungere un glow al tuo diario ed è rimasto su questo dispositivo.
windows.home.tile.a11y.hint = apre questo riquadro
windows.home.tile.a11y.kind = riquadro
windows.home.tile.a11y.moved = spostato in posizione { $position } su { $count }
windows.home.tile.menu.earlier = sposta prima
windows.home.tile.menu.later = sposta dopo
windows.home.tile.menu.unpin = rimuovi dalla schermata di inizio
windows.home.tile.offline = si apre quando è connesso
windows.home.tile.origin.agent = creato da { $agent }
windows.home.tile.origin.file = aggiunto da un file
windows.home.tile.origin.record = da @{ $handle }
windows.home.tile.origin.record.nohandle = un riquadro pubblico
windows.local.confirm = quando confermi, i ricordi in attesa andranno in questo diario.
windows.local.create = crea il tuo diario
windows.local.demodevices = dispositivi
windows.local.demonetwork = rete
windows.local.demopair = abbina un dispositivo
windows.local.demowhere = mostrami dove
windows.local.dependency = connetti il tuo diario per configurare questo. nel frattempo puoi continuare a salvare ricordi su questo dispositivo.
windows.local.existing = ho già un diario
windows.local.failed = questo computer non ha potuto aprire la pagina di configurazione iniziale. puoi copiare il link qui sotto.
windows.local.help = apri il pannello del tuo diario sul computer su cui è in esecuzione o su qualsiasi dispositivo già abbinato. su uno schermo stretto, inizia da "altro". nella vista rete, scorri fino a "dispositivi" e scegli "abbina un dispositivo".
windows.local.history = connetti prima il tuo diario, così dovrai scegliere una sola volta quanto andare indietro nel tempo.
windows.local.incomplete = i ricordi audio e dello schermo potrebbero mancare da questo conteggio finché non ti connetti.
windows.local.intro = puoi iniziare subito. i tuoi ricordi restano in attesa su questo dispositivo finché non connetti il tuo diario.
windows.local.legendbook = nel tuo diario
windows.local.legenddevice = su questo dispositivo
windows.local.legendplay = riproduci di nuovo l'animazione
windows.local.link = connetti il tuo diario per aprire questo link.
windows.local.save = questo dispositivo non ha potuto salvare la tua scelta. riprova.
windows.local.start = iniziamo a ricordare
windows.local.wait = i tuoi ricordi restano in attesa su questo dispositivo finché non connetti il tuo diario.
windows.local.waiting = { $count ->
    [one] { $display } ricordo in attesa
    [many] { $display } di ricordi in attesa
   *[other] { $display } ricordi in attesa
}
windows.local.welcome = ti diamo il benvenuto in solstone.
windows.notices.apionly = la cronologia delle notifiche non è ancora pronta nel tuo diario. aggiorna il tuo diario per aprirla qui.
windows.notices.body = apri le notifiche nel tuo diario.
windows.notices.denied = le notifiche di windows sono disattivate per solstone. apri Impostazioni > Sistema > Notifiche per attivarle.
windows.notices.deniedcta = apri le impostazioni di windows
windows.notices.device.offline.body = tutto ciò che è salvato resta su questo PC mentre il tuo diario non è raggiungibile.
windows.notices.device.offline.recovered = questo PC si è riconnesso non appena il tuo diario è tornato raggiungibile.
windows.notices.device.offline.title = questo PC non ha potuto connettersi al tuo diario
windows.notices.device.permission.body = windows ha bloccato l'accesso a una fonte. controlla le tue fonti e le impostazioni sulla privacy di windows.
windows.notices.device.permission.recovered = l'avviso sui permessi è scomparso. controlla le tue fonti per vedere cosa è attivo.
windows.notices.device.permission.title = una fonte su questo PC ha richiesto un permesso
windows.notices.device.resolved = risolto
windows.notices.device.stopped.body = la ricezione ha avuto un problema. controlla l'icona di solstone nella barra delle applicazioni se non si è risolto.
windows.notices.device.stopped.recovered = il problema si è risolto e la ricezione è ripresa.
windows.notices.device.stopped.title = la ricezione ha avuto un problema su questo PC
windows.notices.history = cronologia delle notifiche
windows.notices.locked = il tuo diario è bloccato. aprilo per sbloccarlo e leggere le notifiche.
windows.notices.off = disattivate. puoi comunque aprire la cronologia delle notifiche quando vuoi.
windows.notices.offline = non è possibile connettersi al tuo diario in questo momento.
windows.notices.older = aggiorna il tuo diario per leggere la cronologia delle notifiche.
windows.notices.on = attivo. le nuove notifiche compaiono su windows e scompaiono alla sincronizzazione successiva dopo che le leggi altrove.
windows.notices.open = apri la cronologia delle notifiche
windows.notices.recovery = non è stato possibile aprire quella notifica. apri la cronologia delle notifiche per vederla.
windows.notices.section = notifiche
windows.notices.toggle = notifiche su questo PC
windows.notices.unpaired = abbina prima un diario per leggere la cronologia delle notifiche.
windows.pill.syncinglinger = sincronizzazione in corso
windows.screen.activitydegradeddetail = la ricezione dell'attività si è interrotta su questo PC. disattiva l'attività se non ti serve ora.
windows.screen.activityfaultdetail = la ricezione dell'attività si è interrotta dopo i nuovi tentativi. riavvia la ricezione per riprovare.
windows.screen.activityfaulttile = la ricezione dell'attività si è interrotta.
windows.screen.faultdetail = la ricezione dello schermo si è interrotta dopo i nuovi tentativi. riavvia la ricezione per riprovare.
windows.screen.faulttile = la ricezione dello schermo si è interrotta.
windows.screen.policyfaultdetail = la ricezione dello schermo e i dettagli di app, finestre e pagine si fermano finché non è possibile leggere il tuo elenco degli esclusi. reimpostalo sull'elenco predefinito.
windows.screen.policyfaulttile = non è stato possibile leggere il tuo elenco degli esclusi.
windows.screen.resetexclusions = reimposta elenco degli esclusi
windows.screen.resetexclusionsfailed = non è stato possibile salvare il tuo elenco degli esclusi. controlla lo spazio libero su questo PC, poi riprova.
windows.screen.turnoffactivity = disattiva attività
windows.screenshots.unreadable = non è possibile leggere { $folder }.
windows.technical.listfailed = non è stato possibile leggere gli elementi trattenuti in questo momento.
windows.technical.onthisdevice = su questo PC
windows.technical.quarantinenote = elementi che non hanno potuto terminare il salvataggio o entrare nel tuo diario. restano qui a meno che tu non li elimini.
windows.technical.remove = elimina
windows.technical.removeconfirm = eliminare da questo PC?
windows.technical.removefailed = non è stato possibile eliminare questo elemento in questo momento.
windows.tile.menu.manage = gestisci in riquadri
windows.tile.menu.moreoptions = altre opzioni
windows.tile.menu.reload = ricarica
windows.tile.menu.reloadtile = ricarica riquadro
windows.tile.notice.busy = troppi riquadri sono aperti nel tuo diario. chiudine uno che non usi oppure riprova più tardi.
windows.tile.notice.caption = riquadri
windows.tile.notice.closed = questo riquadro si è chiuso. riaprilo dalla schermata di inizio se è ancora lì.
windows.tile.notice.gate = i riquadri richiedono una versione più recente di Microsoft Edge WebView2 per aprirsi.
windows.tile.notice.offline = non è possibile connettersi al tuo diario in questo momento. riconnettiti per aprire questo riquadro.
windows.tile.notice.unpaired = connetti il tuo diario per aprire questo riquadro.
windows.tile.window.title = { $name } · { $origin }
windows.tray.connectedallcaughtup = connesso · tutto in pari
windows.ui.syncingtoyourjournal = sincronizzazione con il tuo diario in corso…
windows.ui.takeoutphotos.interrupted.journalerror.title = l'importazione richiede attenzione
windows.ui.whatiswaiting = cos'è in attesa

windows.addmore.needsjournal = serve un diario
windows.local.connectsubmit = connetti
windows.local.doorcreate = configura un diario
windows.local.doorhaveone = ne ho già uno
windows.local.doorhaveonesub = incolla un link di abbinamento dal tuo diario
windows.local.pairinglink = link di abbinamento
windows.local.pasteplaceholder = incolla il link di abbinamento
windows.ui.amountsince = { $total }, dal giorno { $date }

windows.exclusions.redactedcount = { $count ->
    [one] { $display } in più è arrivato nel tuo diario con una finestra esclusa oscurata
    [many] { $display } in più sono arrivati nel tuo diario con una finestra esclusa oscurata
   *[other] { $display } in più sono arrivati nel tuo diario con una finestra esclusa oscurata
    }

windows.folders.oncount = { $count ->
    [one] { $count } attiva
    [many] { $count } attive
   *[other] { $count } attive
    }

windows.folders.pageprogresscount = { $count ->
    [one] { $done } su { $total } elemento nel tuo diario
    [many] { $done } su { $total } di elementi nel tuo diario
   *[other] { $done } su { $total } elementi nel tuo diario
    }

windows.folders.pausedcount = { $count ->
    [one] { $count } in pausa
    [many] { $count } in pausa
   *[other] { $count } in pausa
    }

windows.folders.tileprogresscount = { $count ->
    [one] { $folder } · { $done } su { $total } nel tuo diario
    [many] { $folder } · { $done } su { $total } nel tuo diario
   *[other] { $folder } · { $done } su { $total } nel tuo diario
    }

windows.folders.waitingcount = { $count ->
    [one] { $display } in attesa di sincronizzazione
    [many] { $display } in attesa di sincronizzazione
   *[other] { $display } in attesa di sincronizzazione
    }

windows.home.allpausedcount = { $count ->
    [one] in pausa ({ $display })
    [many] in pausa ({ $display })
   *[other] in pausa ({ $display })
    }

windows.home.allrunningcount = { $count ->
    [one] in esecuzione in silenzio ({ $display })
    [many] in esecuzione in silenzio ({ $display })
   *[other] in esecuzione in silenzio ({ $display })
    }

windows.home.pausedcount = { $count ->
    [one] { $display } in pausa
    [many] { $display } in pausa
   *[other] { $display } in pausa
    }

windows.home.runningcount = { $count ->
    [one] { $display } in esecuzione in silenzio
    [many] { $display } in esecuzione in silenzio
   *[other] { $display } in esecuzione in silenzio
    }

windows.home.runningpausedpair = { $running }, { $paused }

windows.import.tilesendingqueued = { $count ->
    [one] { $sent } su { $total } · { $count } altro in attesa
    [many] { $sent } su { $total } · altri { $count } in attesa
   *[other] { $sent } su { $total } · altri { $count } in attesa
    }

windows.import.waitingcount = { $count ->
    [one] { $count } in attesa
    [many] { $count } in attesa
   *[other] { $count } in attesa
    }

windows.pill.heldwaitingcount = { $count ->
    [one] conferma la marca · { $count } in attesa
    [many] conferma la marca · { $count } in attesa
   *[other] conferma la marca · { $count } in attesa
    }

windows.pill.offlinewaitingcount = { $count ->
    [one] non in linea · { $count } in attesa
    [many] non in linea · { $count } in attesa
   *[other] non in linea · { $count } in attesa
    }

windows.pill.readytoreviewcount = { $count ->
    [one] { $count } pronta da rivedere
    [many] { $count } pronte da rivedere
   *[other] { $count } pronte da rivedere
    }

windows.pill.refusedwaitingcount = { $count ->
    [one] abbina di nuovo · { $count } in attesa
    [many] abbina di nuovo · { $count } in attesa
   *[other] abbina di nuovo · { $count } in attesa
    }

windows.pill.syncingcount = { $count ->
    [one] { $count } in sincronizzazione
    [many] { $count } in sincronizzazione
   *[other] { $count } in sincronizzazione
    }

windows.pill.syncpausedwaitingcount = { $count ->
    [one] sincronizzazione in pausa · { $count } in attesa
    [many] sincronizzazione in pausa · { $count } in attesa
   *[other] sincronizzazione in pausa · { $count } in attesa
    }

windows.pill.waitingcount = { $count ->
    [one] { $count } in attesa
    [many] { $count } in attesa
   *[other] { $count } in attesa
    }

windows.technical.refusedcount = { $count ->
    [one] { $count } in attesa più a lungo prima di riprovare.
    [many] { $count } in attesa più a lungo prima di riprovare.
   *[other] { $count } in attesa più a lungo prima di riprovare.
    }

windows.tray.connectedwaitingcount = { $count ->
    [one] connesso · { $count } in attesa
    [many] connesso · { $count } in attesa
   *[other] connesso · { $count } in attesa
    }

windows.ui.deliveredcount = { $count ->
    [one] { $count } consegnato
    [many] { $count } consegnati
   *[other] { $count } consegnati
    }

windows.ui.hourscount = { $count ->
    [one] { $count } h
    [many] { $count } h
   *[other] { $count } h
    }

windows.ui.minutescount = { $count ->
    [one] { $count } min
    [many] { $count } min
   *[other] { $count } min
    }

windows.ui.notesinjournal = { $count ->
    [one] { $sent } su { $found } nota nel tuo diario
    [many] { $sent } su { $found } di note nel tuo diario
   *[other] { $sent } su { $found } note nel tuo diario
    }

windows.ui.pausedhoursleft = { $count ->
    [one] in pausa, { $count } h rimasta
    [many] in pausa, { $count } h rimaste
   *[other] in pausa, { $count } h rimaste
    }

windows.ui.pausedhoursminutesleft = in pausa, { $hours } { $minutes } rimasti

windows.ui.pausedminutesleft = { $count ->
    [one] in pausa, { $count } min rimasto
    [many] in pausa, { $count } min rimasti
   *[other] in pausa, { $count } min rimasti
    }

windows.ui.pendingcount = { $count ->
    [one] { $count } in attesa
    [many] { $count } in attesa
   *[other] { $count } in attesa
    }

windows.ui.screenshotsinjournal = { $count ->
    [one] { $done } su { $total } screenshot nel tuo diario
    [many] { $done } su { $total } di screenshot nel tuo diario
   *[other] { $done } su { $total } screenshot nel tuo diario
    }

windows.ui.waitingsynccount = { $count ->
    [one] { $count } in attesa di sincronizzazione
    [many] { $count } in attesa di sincronizzazione
   *[other] { $count } in attesa di sincronizzazione
    }

windows.folders.overlapfact.folder = si sovrappone alla cartella { $name }.

windows.folders.overlapfact.obsidian = si sovrappone al tuo vault di Obsidian ({ $name }).

windows.folders.overlapfact.screenshots = si sovrappone alla cartella degli screenshot ({ $name }).

windows.folders.overlapheading.folder = questa cartella si sovrappone alla cartella { $name }.

windows.folders.overlapheading.obsidian = questa cartella si sovrappone al tuo vault di Obsidian ({ $name }).

windows.folders.overlapheading.screenshots = questa cartella si sovrappone alla cartella degli screenshot ({ $name }).

windows.folders.previewfrom = dal giorno { $date }

windows.ui.key.alt = Alt

windows.ui.key.ctrl = Ctrl

windows.ui.key.shift = Maiusc

windows.ui.key.space = Spazio

windows.ui.key.win = Win

windows.window.exitfullscreen = esci da schermo intero

windows.ui.goodlateafternoon = buon pomeriggio

windows.browser.reopenfailed = nuovo tentativo effettuato, ma non è stato comunque possibile leggere le pagine del browser su questo PC.

windows.local.saveretrying = questo dispositivo non è ancora riuscito a salvare la tua scelta. la tua scelta resta in vigore qui, e l'app di solstone continua a provare a salvarla.

windows.updates.lastcheckedunknown = orario dell'ultimo controllo sconosciuto

windows.folders.software.confirmaction = importali

windows.folders.software.confirmbody = tutto ciò che contengono e che corrisponde ai tipi e all'intervallo che hai scelto andrà nel tuo diario. possono essere migliaia di file e resteranno lì se in seguito disattivi questa opzione.

windows.folders.software.confirmtitle = importare i pacchetti software?

windows.folders.software.heading = pacchetti software

windows.folders.software.leftout = pacchetti software esclusi

windows.folders.software.offnote = toolkit, librerie di codice e output di compilazione di solito non sono un tuo lavoro, quindi restano esclusi a meno che tu non attivi questa opzione.

windows.folders.software.onnote = arrivano anche toolkit, librerie di codice e output di compilazione, ma solo ciò che corrisponde ai tipi e all'intervallo che hai scelto.

windows.folders.software.showall = mostra tutti ({ $count })

windows.folders.software.staysnote = quello che è già nel tuo diario resta.

windows.folders.software.toggle = importa pacchetti software

windows.local.home = dai una casa ai tuoi ricordi

windows.local.homeconnected = il tuo diario è connesso

windows.local.homefilling = i tuoi ricordi stanno entrando

windows.local.homeinvite = attiva una fonte quando vuoi. ciò che arriva resta in attesa su questo dispositivo finché non connetti il tuo diario.

windows.local.homeleft = { $count ->
        [one] { $display } deve ancora entrare
        [many] { $display } devono ancora entrare
       *[other] { $display } devono ancora entrare
    }

windows.local.homewaiting = { $count ->
        [one] { $display } ricordo è in attesa del tuo diario
        [many] { $display } di ricordi sono in attesa del tuo diario
       *[other] { $display } ricordi sono in attesa del tuo diario
    }

windows.local.homewaitingline = una volta connesso il tuo diario, ciò che è in attesa entra.

windows.reopen.again = riprova a riaprire questa pagina.

windows.reopen.check = controlla che il tuo diario sia in esecuzione. se è su un altro computer, controlla che entrambi i computer siano in linea.

windows.reopen.closed = la pagina si è chiusa di nuovo prima che potesse riaprirsi.

windows.reopen.hide = nascondi i dettagli

windows.reopen.page = non è stato possibile aprire questa pagina

windows.reopen.preview = windows non ha potuto mostrare una nuova anteprima della pagina.

windows.reopen.timeout = la pagina non ha risposto in tempo.

windows.reopen.unverified = la pagina non ha potuto confermare di essere pronta da mostrare.

windows.ui.nothingwaitingtosync = niente in attesa di sincronizzazione

windows.glow.guide.desktop.body.micdenied = l'accesso al microfono è disattivato, quindi un glow si apre in modalità scrittura. ciò che scrivi va direttamente nel tuo diario.
