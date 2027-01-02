windows.about.app = app windows

windows.about.dayago = { $count ->
    [one] há { $count } dia
    [many] há { $count } de dias
   *[other] há { $count } dias
}

windows.about.hourago = { $count ->
    [one] há { $count } hora
    [many] há { $count } de horas
   *[other] há { $count } horas
}

windows.about.journal = journal

windows.about.justnow = agora há pouco

windows.about.lastseen = { $line } · visto pela última vez { $age }

windows.about.line0 = { $label } { $version }

windows.about.line1 = { $label } { $version } ({ $build })

windows.about.line2 = { $label } { $version } · { $platform }

windows.about.line3 = { $label } { $version } ({ $build }) · { $platform }

windows.about.line4 = { $label } { $version } · { $arch }

windows.about.line5 = { $label } { $version } ({ $build }) · { $arch }

windows.about.line6 = { $label } { $version } · { $platform } · { $arch }

windows.about.line7 = { $label } { $version } ({ $build }) · { $platform } · { $arch }

windows.about.minuteago = { $count ->
    [one] há { $count } minuto
    [many] há { $count } de minutos
   *[other] há { $count } minutos
}

windows.about.unknown = versão do diário desconhecida

windows.addmore.browseall = ver todos os importadores no seu diário

windows.addmore.browsealldesc = diários, blogs, conversas com IA, notas e corpo

windows.addmore.choosefiles = escolher arquivos neste PC

windows.addmore.choosefilesdesc = PDFs, áudio, imagens ou uma exportação de app

windows.addmore.devicesunavailable = não foi possível carregar quais dos seus outros dispositivos usam estas fontes agora.

windows.addmore.empty = nada corresponde a "{ $query }".

windows.addmore.guide = guia

windows.addmore.includesfamily = inclui { $member }

windows.addmore.loadingnote = verificando o seu diário…

windows.addmore.localaudiodesc = microfone e som do computador

windows.addmore.localbrowsersdesc = páginas em sites que você permite nos seus navegadores

windows.addmore.localclaudecodedesc = o que você digitou no Claude Code, a resposta anterior e a última resposta de cada sessão

windows.addmore.localcodexdesc = o que você digitou no Codex, a resposta anterior e a última resposta de cada sessão

windows.addmore.localfoldersdesc = notas, documentos e imagens de pastas escolhidas

windows.addmore.localobsidiandesc = notas em markdown de um cofre local

windows.addmore.localscreendesc = atividade na tela e nos apps

windows.addmore.localscreenshotsdesc = capturas de tela salvas neste PC

windows.addmore.needsjournal = precisa de um diário

windows.addmore.offlinenote = não foi possível conectar ao seu diário agora. as fontes neste PC e as importações de arquivos continuam funcionando.

windows.addmore.openfailed = não foi possível abrir o seu diário agora. tente novamente.

windows.addmore.openimports = abrir as importações no seu diário

windows.addmore.opensources = abrir as fontes no seu diário

windows.addmore.refusednote = o seu diário parou de aceitar este PC. pareie de novo para ver as fontes conectadas a ele, os importadores de apps e as fontes nos seus outros dispositivos.

windows.addmore.searcharia = buscar fontes, apps e importações

windows.addmore.searchclear = limpar a busca

windows.addmore.searchplaceholder = buscar fontes, apps ou exportações

windows.addmore.sectionimports = importar de outro app

windows.addmore.sectionlocal = neste PC

windows.addmore.sectionlocalactive = já neste PC

windows.addmore.sectionotherdevices = disponíveis nos seus outros dispositivos

windows.addmore.sectionsyncs = conectar ao seu diário

windows.addmore.setup = configurar

windows.addmore.unpairednote = conecte um diário para ver as fontes conectadas a ele, os importadores de apps e as fontes nos seus outros dispositivos.

windows.addmore.unsupportednote = atualize o seu diário para ver aqui as fontes e os importadores do diário.

windows.addmore.usedon = em uso em { $devices }

windows.agents.automationwarning = use isto só para sessões em que quem digita é você. evite se outra ferramenta conduz ou encapsula { $agent } aqui, porque uma entrada automática parece igual à sua.

windows.agents.checking = verificando as sessões…

windows.agents.checkingdetail = verificando as sessões do { $agent }…

windows.agents.choicehelper = com "manter ativado", o histórico que você já tem vai para o seu diário e a fonte continua ativada para as sessões novas. com "importar uma vez", você importa o histórico que já tem uma vez e a fonte continua desativada.

windows.agents.claudecodebreath = o app solstone recebe o que você digitou no Claude Code, junto com a resposta anterior, e a última resposta de cada sessão quando a sessão fica 30 minutos sem atividade. tudo vai para o seu diário. a saída das ferramentas e as sessões não interativas ou de SDK ficam de fora. prompts mais antigos do que as transcrições guardadas pelo Claude Code chegam sem as respostas.

windows.agents.codexbreath = o app solstone recebe o que você digitou no Codex, junto com a resposta anterior, e a última resposta de cada sessão quando a sessão fica 30 minutos sem atividade. tudo vai para o seu diário. a saída das ferramentas e as sessões não interativas ou de SDK ficam de fora.

windows.agents.importing = importando o histórico…

windows.agents.importingdetail = importando o histórico do { $agent }…

windows.agents.importonce = importar uma vez

windows.agents.keepon = manter ativado

windows.agents.paused = em pausa enquanto o app solstone está em pausa.

windows.agents.staysinjournal = o que já está no seu diário continua lá se você desativar isto.

windows.agents.trouble = problema com as sessões do { $agent }. verifique se os registros de sessão do { $agent } podem ser lidos e se o seu diário está acessível e atualizado, e tente novamente.

windows.agents.troublesub = não foi possível concluir

windows.agents.turnoff = desativar

windows.agents.waiting = { $count ->
    [one] { $display } aguardando sincronizar
    [many] { $display } aguardando sincronizar
   *[other] { $display } aguardando sincronizar
}

windows.audio.enablemics = ativar os microfones de novo

windows.audio.micfaultdetail = a recepção do microfone parou depois de tentar de novo. verifique a conexão do microfone e reinicie a recepção.

windows.audio.micfaulttile = a recepção do microfone parou.

windows.audio.micsdisabled = todos os microfones estão desativados.

windows.audio.soundfaultdetail = a recepção do som do computador parou depois de tentar de novo. verifique a saída de som e reinicie a recepção.

windows.audio.soundfaulttile = a recepção do som do computador parou.

windows.browser.discarded = descartadas

windows.browser.storagefailed = não foi possível ler as páginas do navegador neste PC. nada foi removido.

windows.dashboardlock.heading = bloqueio do painel

windows.dashboardlock.locked = o painel do seu diário está bloqueado

windows.dashboardlock.on = ativado para a janela do diário no app solstone neste PC. as páginas abertas no seu navegador só são bloqueadas se você também definir um PIN do diário.

windows.dashboardlock.options = abrir as configurações do dispositivo

windows.dashboardlock.paused = o bloqueio do painel está ativado, mas o Windows Hello não está configurado agora, então este app não consegue bloquear o seu painel. o PIN do diário ainda bloqueia, se você definir um. configure o Windows Hello em Configurações, em Opções de entrada, ou desative o bloqueio do painel aqui.

windows.dashboardlock.pausedunavailable = o bloqueio do painel está ativado, mas o desbloqueio do dispositivo não está disponível neste PC agora, então este app não consegue bloquear o seu painel. um PIN do diário ainda bloqueia. defina um nas configurações do seu diário, se ainda não definiu, ou desative o bloqueio do painel aqui.

windows.dashboardlock.pin = usar o PIN do diário

windows.dashboardlock.reason = desbloquear o painel do seu diário

windows.dashboardlock.retry = o desbloqueio não terminou. tente novamente.

windows.dashboardlock.setup = configure o Windows Hello nas Opções de entrada do windows para usar o desbloqueio do dispositivo aqui. você também pode definir um PIN do diário nas configurações do seu diário.

windows.dashboardlock.toggle = desbloquear com o Windows Hello

windows.dashboardlock.turnoff = desativar o bloqueio do painel

windows.dashboardlock.unavailable = o Windows Hello não está disponível neste PC. para bloquear o seu painel, defina um PIN do diário nas configurações do seu diário.

windows.desktop.shared.about.journalunknown = versão do diário desconhecida

windows.desktop.shared.about.opensourcelocalfirst = open source, local primeiro.

windows.desktop.shared.about.pendingsettingstab = diário

windows.desktop.shared.about.setupwelcomebody1 = o app solstone recebe o que você compartilha com ele, e tudo vai para o seu diário.

windows.desktop.shared.about.textcontent = copiar

windows.desktop.shared.about.textcontent2 = não foi possível copiar. selecione o texto e copie.

windows.desktop.shared.app.aboutsolstone = sobre o solstone

windows.desktop.shared.app.emptytext = nada ainda

windows.desktop.shared.app.frontendorigin = configurações

windows.desktop.shared.app.justnow = agora há pouco

windows.desktop.shared.app.microphonemodeoff = desativado

windows.desktop.shared.app.notpaired = não pareado

windows.desktop.shared.app.offlinetitle = não foi possível conectar ao seu diário

windows.desktop.shared.app.settingsdiagnosticson = ativado

windows.desktop.shared.app.sourcestitle = fontes

windows.desktop.shared.copy.audiosourcesystem = áudio do sistema

windows.desktop.shared.copy.checkagain = verificar de novo

windows.desktop.shared.copy.choosedevice = escolher um dispositivo

windows.desktop.shared.copy.decidingtitle = salvando sua escolha

windows.desktop.shared.copy.decisionrefusedbody = o seu diário não conseguiu aplicar esta escolha. a sua conexão atual continua funcionando.

windows.desktop.shared.copy.decisionrefusedtitle = a escolha precisa de atenção

windows.desktop.shared.copy.decisionunknownbody = o seu diário ainda não confirmou o resultado.

windows.desktop.shared.copy.decisionunknowntitle = verificando sua escolha

windows.desktop.shared.copy.deferchoice = agora não

windows.desktop.shared.copy.journalmarkconfirmbutton = sim, este é o meu diário

windows.desktop.shared.copy.journalmarkconfirmquestion = corresponde ao seu diário?

windows.desktop.shared.copy.journalmarkmismatchbutton = não corresponde

windows.desktop.shared.copy.journalmarkunverifiedcancelbutton = cancelar o pareamento

windows.desktop.shared.copy.journalmarkunverifiedcontinuebutton = continuar mesmo assim

windows.desktop.shared.copy.journalmarkunverifiedtitle = não foi possível verificar

windows.desktop.shared.copy.keepboth = manter os dois

windows.desktop.shared.copy.listunavailablebody = não foi possível carregar os dispositivos do seu diário. tente novamente quando for possível conectar ao seu diário.

windows.desktop.shared.copy.listunavailabletitle = dispositivos indisponíveis

windows.desktop.shared.copy.offlinebody = o que aguarda envio continua neste PC. tente novamente quando for possível conectar ao seu diário.

windows.desktop.shared.copy.pickerempty = nenhum outro dispositivo pareado

windows.desktop.shared.copy.replaceconfirmbody = este PC assume o nome e o histórico do dispositivo selecionado no seu diário. o dispositivo selecionado perde o acesso ao seu diário.

windows.desktop.shared.copy.replaceconfirmtitle = substituir "{ $selecteddevicelabel }"?

windows.desktop.shared.copy.replaceconfirmtitlefallback = substituir o dispositivo selecionado?

windows.desktop.shared.copy.replacedevice = substituir o dispositivo

windows.desktop.shared.copy.replaceofferbody = você pode manter os dois ou escolher um dispositivo para este substituir.

windows.desktop.shared.copy.replaceoffertitle = este substitui um dos seus dispositivos?

windows.desktop.shared.copy.settingsjournalopen = abrir o diário

windows.desktop.shared.copy.settingslogexportsave = salvar uma cópia…

windows.desktop.shared.copy.settingslogexporttitle = registros recentes

windows.desktop.shared.copy.settingstabattentiona11y = precisa de atenção

windows.desktop.shared.copy.settingstabupdatesdonea11y = o solstone está atualizado

windows.desktop.shared.copy.setupapplabel = o app solstone

windows.desktop.shared.copy.setupback = voltar

windows.desktop.shared.copy.setupconnectedtoyourjournal = conectado ao seu diário

windows.desktop.shared.copy.setupcontinue = continuar

windows.desktop.shared.copy.setupjournalcardheading = seu diário

windows.desktop.shared.copy.setupmicrophoneheadline = compartilhar suas conversas

windows.desktop.shared.copy.setupopenyourjournal = abrir o seu diário

windows.desktop.shared.copy.setupscreenframecaption = sua tela, há um momento

windows.desktop.shared.copy.setupwelcomebody2 = seu diário continua sempre privado, e só seu.

windows.desktop.shared.copy.setupwindowtitle = configurar o solstone

windows.desktop.shared.copy.sourcesbrowserconnectednow = ativado

windows.desktop.shared.copy.sourcesbrowserdiscard = descartar páginas que não vão entrar no seu diário

windows.desktop.shared.copy.sourcesbrowserdiscardcommit = descartar páginas

windows.desktop.shared.copy.sourcesbrowserdiscardconfirm = as páginas do navegador que não vão entrar no seu diário, mesmo quando ele está conectado, serão excluídas deste PC.

windows.desktop.shared.copy.sourcesbrowserheld = páginas novas do navegador não estão sendo recebidas agora.

windows.desktop.shared.copy.sourcesbrowserpages = páginas do navegador

windows.desktop.shared.copy.storageunavailablebody = não foi possível ler a conexão salva deste PC. o que aguarda envio não foi removido.

windows.desktop.shared.copy.storageunavailabletitle = conexão salva indisponível

windows.desktop.shared.copy.targetmissingbody = esse dispositivo não está mais na lista do seu diário. escolha outro dispositivo ou mantenha os dois.

windows.desktop.shared.copy.targetmissingtitle = dispositivo não está mais disponível

windows.desktop.shared.copy.technicaldetails = detalhes técnicos

windows.desktop.shared.copy.text = { $value } · { $value2 }

windows.desktop.shared.copy.tryagain = tentar novamente

windows.desktop.shared.settings.add = adicionar

windows.desktop.shared.settings.excludedapps = apps que ficam de fora

windows.desktop.shared.settings.gethelp = obter ajuda

windows.desktop.shared.settings.help = ajuda

windows.desktop.shared.settings.reportaproblem = relatar um problema

windows.desktop.shared.settings.textcontent = tentar novamente

windows.desktop.shared.settings.updates = atualizações

windows.desktop.shared.settings.windowtitles = títulos das janelas

windows.desktop.shared.setup.cancel = cancelar

windows.desktop.shared.setup.pair = parear

windows.desktop.shared.setup.startatlogin = abrir ao entrar

windows.desktop.shared.setup.wizardpausefailure = pausar

windows.desktop.shared.setup.wizardpausefailure2 = retomar

windows.desktop.shared.updates.automaticupdates = atualizações automáticas

windows.desktop.shared.updates.checkforupdatesautomatically = buscar atualizações automaticamente

windows.desktop.shared.updates.checknow = verificar agora

windows.desktop.shared.updates.dismiss = dispensar

windows.desktop.shared.updates.download = baixar

windows.desktop.shared.updates.downloadupdatesinthebackground = baixar atualizações em segundo plano

windows.desktop.shared.updates.everyday = todo dia

windows.desktop.shared.updates.everymonth = todo mês

windows.desktop.shared.updates.everyweek = toda semana

windows.desktop.shared.updates.howoften = com que frequência

windows.desktop.shared.updates.nevercheckedforupdates = nunca buscou atualizações

windows.desktop.shared.updates.textcontent = ler as notas completas online

windows.desktop.shared.updates.whatsnew = novidades

windows.exclusions.activity = { $count ->
    [one] { $display } imagem da tela ficou de fora do seu diário nesta sessão
    [many] { $display } de imagens da tela ficaram de fora do seu diário nesta sessão
   *[other] { $display } imagens da tela ficaram de fora do seu diário nesta sessão
}

windows.export.savingfromjournal = salvando uma cópia do seu diário.

windows.folders.addfolder = adicionar uma pasta

windows.folders.addfolderplus = + adicionar uma pasta

windows.folders.allfolders = todas as pastas

windows.folders.alreadyadded = { $folder } já foi adicionada.

windows.folders.back = pastas

windows.folders.backfillstatus = os dias mais antigos são processados depois dos recentes. acompanhe o progresso no estado, no seu diário.

windows.folders.bringinmany = importar { $count } itens

windows.folders.bringinolder = importar arquivos mais antigos

windows.folders.bringinone = importar 1 item

windows.folders.cantreadmany = não foi possível ler { $count } arquivos.

windows.folders.cantreadone = não foi possível ler 1 arquivo.

windows.folders.checkingfolder = verificando esta pasta…

windows.folders.chooseatleastone = escolha pelo menos um tipo para importar.

windows.folders.cloud.confirmaction = baixar arquivos somente online

windows.folders.cloud.confirmbody = ativar isto baixa os arquivos cujo conteúdo pode chegar, para irem ao seu diário. quando o seu diário já tem um arquivo, o app solstone pede ao windows que libere a cópia baixada, se ela não mudou. os arquivos que você já tinha ou escolheu manter neste PC continuam aqui, e os downloads ficam em pausa em conexões limitadas e enquanto a Economia de bateria está ativada.

windows.folders.cloud.confirmsize = cerca de { $size } para baixar.

windows.folders.cloud.confirmtitle = baixar arquivos somente online?

windows.folders.cloud.downloadingmany = { $count } arquivos somente online aguardando baixar.

windows.folders.cloud.downloadingone = 1 arquivo somente online aguardando baixar.

windows.folders.cloud.heading = arquivos somente online

windows.folders.cloud.offnote = os arquivos somente online continuam na nuvem até você abri-los neste PC ou ativar isto. os arquivos que chegam só com os detalhes, pelo tipo ou pelo tamanho, ainda chegam sem serem baixados.

windows.folders.cloud.onnote = só são baixados os arquivos cujo conteúdo pode chegar. quando o seu diário já tem um arquivo, o app solstone pede ao windows que libere a cópia baixada, se ela não mudou. os downloads ficam em pausa em conexões limitadas e enquanto a Economia de bateria está ativada.

windows.folders.cloud.pausedbatterymany = { $count } arquivos somente online estão aguardando. os downloads ficam em pausa enquanto a Economia de bateria está ativada.

windows.folders.cloud.pausedbatteryone = 1 arquivo somente online está aguardando. os downloads ficam em pausa enquanto a Economia de bateria está ativada.

windows.folders.cloud.pausedmeteredmany = { $count } arquivos somente online estão aguardando. os downloads ficam em pausa em uma conexão limitada.

windows.folders.cloud.pausedmeteredone = 1 arquivo somente online está aguardando. os downloads ficam em pausa em uma conexão limitada.

windows.folders.cloud.pausedofflinemany = { $count } arquivos somente online aguardam até este PC estar online e conectado ao seu diário.

windows.folders.cloud.pausedofflineone = 1 arquivo somente online aguarda até este PC estar online e conectado ao seu diário.

windows.folders.cloud.previewoffmany = { $count } arquivos a mais são somente online ({ $size }) e não chegam, a menos que você os abra neste PC ou permita os downloads.

windows.folders.cloud.previewoffone = mais 1 arquivo é somente online ({ $size }) e não chega, a menos que você o abra neste PC ou permita os downloads.

windows.folders.cloud.previewonmany = { $count } destes são baixados neste PC primeiro ({ $size }).

windows.folders.cloud.previewonone = 1 destes é baixado neste PC primeiro ({ $size }).

windows.folders.cloud.toggle = baixar arquivos somente online

windows.folders.cloud.waitingoffmany = { $count } arquivos são somente online, então ainda não podem chegar.

windows.folders.cloud.waitingoffone = 1 arquivo é somente online, então ainda não pode chegar.

windows.folders.estdaysmany = { $count } dias

windows.folders.estdaysone = 1 dia

windows.folders.estgloss = arquivos alterados em até 5 minutos compartilham um segmento. arquivos só de detalhes não consomem pensamentos.

windows.folders.estheading = trabalho estimado no seu diário

windows.folders.estoffline = a estimativa do diário fica indisponível enquanto o seu diário está offline. você ainda pode confirmar, e os arquivos aguardam neste PC.

windows.folders.estsegmentsmany = ~{ $count } segmentos

windows.folders.estsegmentsone = ~1 segmento

windows.folders.estthoughtsmany = ~{ $count } pensamentos

windows.folders.estthoughtsone = ~1 pensamento

windows.folders.estunpaired = conecte um diário para ver uma estimativa. você ainda pode confirmar, e os arquivos aguardam neste PC.

windows.folders.estvalues = { $segments } · { $days } · { $thoughts }

windows.folders.facetheading = faceta (opcional)

windows.folders.facethelpactive = os segmentos novos desta pasta vão para { $facet }.

windows.folders.facethelpnone = escolha uma faceta para adicioná-la aos segmentos desta pasta daqui para a frente.

windows.folders.facethelpsetup = os segmentos importados desta pasta vão para { $facet }.

windows.folders.facetjournalupdate = atualize o seu diário para escolher uma faceta.

windows.folders.facetnone = nenhuma

windows.folders.facetoffline = não foi possível carregar as facetas do seu diário.

windows.folders.facetunpaired = conecte um diário para escolher uma faceta.

windows.folders.fallbackmany = não foi possível adicionar o conteúdo de { $count } arquivos, então só os detalhes chegaram.

windows.folders.fallbackone = não foi possível adicionar o conteúdo de 1 arquivo, então só os detalhes chegaram.

windows.folders.finishsetup = conclua a configuração de { $folder }.

windows.folders.folderlabel = pasta

windows.folders.frombefore = de antes de hoje

windows.folders.intro = enquanto isto está ativado, o app solstone recebe as alterações das pastas que você escolhe e as adiciona ao seu diário em segmentos de cinco minutos.

windows.folders.journalupdate = aguardando uma atualização do diário. as alterações aguardam neste PC.

windows.folders.kind.documents = documentos

windows.folders.kind.documents.desc = arquivos como PDFs e documentos de texto mais longos. as revisões chegam depois de uma hora sem alterações no conteúdo do documento.

windows.folders.kind.notes = notas

windows.folders.kind.notes.desc = notas em markdown e texto. as alterações chegam enquanto você as edita.

windows.folders.kind.other = outros arquivos (só nomes e detalhes)

windows.folders.kind.other.desc = instaladores, áudio, vídeo e outros arquivos. só chegam os nomes, os tamanhos e os detalhes do arquivo, nunca o conteúdo.

windows.folders.kind.photos = fotos

windows.folders.kind.photos.desc = fotos e outras imagens.

windows.folders.kind.screenshots = capturas de tela

windows.folders.kind.screenshots.desc = capturas de tela salvas nesta pasta.

windows.folders.kind.transcripts = transcrições

windows.folders.kind.transcripts.desc = legendas e transcrições salvas.

windows.folders.kindsgoingforward = as alterações nestes tipos valem daqui para a frente. o que já está no seu diário continua lá.

windows.folders.many = { $count } pastas

windows.folders.missing = { $folder } não está mais neste PC.

windows.folders.needattentionmany = { $count } pastas precisam de atenção

windows.folders.norepeat = itens que já estão no seu diário não são importados de novo.

windows.folders.nothinguntilconfirm = nada desta pasta chega até você confirmar.

windows.folders.off = esta pasta está desativada. o que já está no seu diário continua lá.

windows.folders.oneintro = enquanto isto está ativado, o app solstone recebe as alterações de { $folder } e as adiciona ao seu diário em segmentos de cinco minutos.

windows.folders.openfolder = abrir { $folder }

windows.folders.otheroff = só chegam os tipos que você escolheu. se o seu diário não conseguir ler um desses arquivos, ele ainda recebe os detalhes do arquivo.

windows.folders.otheron = com outros arquivos ativados, os tipos que você desativou e os arquivos acima de 64 MB chegam só como nomes e detalhes.

windows.folders.overlapbody = arquivos que estão nos dois lugares podem chegar ao seu diário duas vezes. você pode escolher outra pasta ou usar esta mesmo assim.

windows.folders.overlapchoose = escolher outra pasta

windows.folders.overlapoverride = usar esta pasta mesmo assim

windows.folders.pausedcomputer = as alterações aguardam neste PC.

windows.folders.pausedfolder = você pausou a sincronização desta pasta. as alterações aguardam neste PC até você retomar.

windows.folders.pauselabel = pausar a sincronização

windows.folders.photos.chooseinjournal = escolher o que chega

windows.folders.photos.chooseolderinjournal = escolher fotos mais antigas no seu diário

windows.folders.photos.exportgeneric = isto parece uma exportação de fotos. abra o seu diário para ver os detalhes.

windows.folders.photos.exporttakeout = isto parece uma exportação do Google Takeout. abra o seu diário para ver os detalhes.

windows.folders.photos.futureonlynote = vale para fotos novas adicionadas daqui para a frente. as fotos mais antigas continuam como estão, a menos que você as analise para escolher no seu diário.

windows.folders.photos.heading = fotos nesta pasta

windows.folders.photos.interpretation = que tipo de pasta é esta

windows.folders.photos.interpretationnote = coleções pessoais de fotos deixam o seu diário escolher entre as fotos com data nesta pasta. pastas mistas deixam fotos de fora, a menos que tenham data e uma avaliação positiva, legenda ou palavras-chave, ou que você as inclua no seu diário.

windows.folders.photos.keeporiginals = manter os arquivos originais das fotos

windows.folders.photos.keeporiginalsnote = cópias pequenas das fotos escolhidas entram por padrão. ativar isto mantém os arquivos originais (até 64 MB, em formatos aceitos) daqui para a frente, para fotos escolhidas a partir de agora. as fotos que já estão no seu diário continuam como estão.

windows.folders.photos.mixed = pasta mista

windows.folders.photos.openjournal = abrir no seu diário

windows.folders.photos.personal = coleção pessoal de fotos

windows.folders.photos.scanolder = analisar fotos mais antigas

windows.folders.photos.setupintro = o app solstone analisa primeiro os detalhes das fotos para o seu diário contar o que há aqui. fotos novas correspondentes chegam daqui para a frente, e as fotos mais antigas continuam como estão até você escolher até onde voltar no seu diário.

windows.folders.photos.spanactivityonly = este intervalo cobre todo o resto desta pasta. as fotos mais antigas continuam como estão.

windows.folders.photos.status = { $count ->
    [one] { $inJournal } de { $selected } foto escolhida no seu diário
    [many] { $inJournal } de { $selected } de fotos escolhidas no seu diário
   *[other] { $inJournal } de { $selected } fotos escolhidas no seu diário
}

windows.folders.photos.statuschoose = análise concluída. abra o seu diário para ver as contagens e escolher o que entra.

windows.folders.photos.statusinjournal = { $count ->
    [one] { $display } foto no seu diário
    [many] { $display } de fotos no seu diário
   *[other] { $display } fotos no seu diário
}

windows.folders.photos.statusnewonlyolder = aguardando fotos novas. abra o seu diário para ver as contagens e escolher fotos mais antigas.

windows.folders.photos.statusnone = nenhuma foto escolhida ainda.

windows.folders.photos.statusolderscanned = fotos mais antigas analisadas. abra o seu diário para ver as contagens e escolher até onde voltar.

windows.folders.photos.statusoriginals = { $count ->
    [one] { $display } arquivo original escolhido
    [many] { $display } de arquivos originais escolhidos
   *[other] { $display } arquivos originais escolhidos
}

windows.folders.photos.statuspaused = a seleção de fotos está em pausa. nenhuma foto está chegando.

windows.folders.photos.statusscanning = analisando os detalhes das fotos… nenhuma foto chega durante a análise.

windows.folders.photos.statusscanpaused = análise das fotos em pausa. retome para concluir a análise dos detalhes.

windows.folders.photos.statusundated = { $count ->
    [one] { $display } foto sem a data em que foi tirada. revise no seu diário.
    [many] { $display } de fotos sem a data em que foram tiradas. revise no seu diário.
   *[other] { $display } fotos sem a data em que foram tiradas. revise no seu diário.
}

windows.folders.photos.statuswaitingnew = aguardando fotos novas.

windows.folders.photos.unavailablecount = { $count ->
    [one] { $display } foto indisponível
    [many] { $display } de fotos indisponíveis
   *[other] { $display } fotos indisponíveis
}

windows.folders.photos.useselection = escolher fotos com o seu diário

windows.folders.photos.useselectionoff = as fotos que já existem continuam como estão. ativar isto vale só para fotos novas adicionadas daqui para a frente.

windows.folders.photos.useselectionon = o app solstone lê os detalhes das fotos para o seu diário escolher quais fotos importar antes de o app ler os arquivos completos.

windows.folders.photos.waitingdevice = { $count ->
    [one] { $display } foto aguardando neste PC
    [many] { $display } de fotos aguardando neste PC
   *[other] { $display } fotos aguardando neste PC
}

windows.folders.pickertitle = escolher uma pasta

windows.folders.preview = prévia

windows.folders.previewboth = { $content } · { $meta }

windows.folders.previewcontentone = 1 arquivo com conteúdo ({ $size })

windows.folders.previewcontentonly = { $content } arquivos com conteúdo ({ $size })

windows.folders.previewcount = { $count } itens

windows.folders.previewcountone = 1 item

windows.folders.previewfailed = não foi possível ler esta pasta para contar o que há dentro.

windows.folders.previewmetaone = 1 outro arquivo (só detalhes)

windows.folders.previewmetaonly = { $meta } outros arquivos (só detalhes)

windows.folders.previewspan = { $count } itens · { $start } a { $end }

windows.folders.previewspanone = 1 item · { $start } a { $end }

windows.folders.previewzero = 0 itens existentes selecionados

windows.folders.refused = o app solstone não consegue abrir esta pasta. escolha outra pasta.

windows.folders.remove = remover a pasta

windows.folders.removebody = nada mais desta pasta vai entrar no seu diário. o que já está no seu diário continua lá, e nada em { $folder } muda.

windows.folders.removeheading = remover { $folder } do app solstone?

windows.folders.resumelabel = retomar a sincronização

windows.folders.scopenote = inclui subpastas. downloads incompletos aguardam até terminarem. arquivos ocultos são ignorados.

windows.folders.spanall = tudo

windows.folders.spannothing = nada de antes de hoje

windows.folders.spansixmonths = os últimos 6 meses

windows.folders.spanthirty = os últimos 30 dias

windows.folders.spanyear = o último ano

windows.folders.startfromtoday = começar a partir de hoje

windows.folders.stays = o que já está no seu diário continua lá se você excluir um arquivo da pasta, pausar ou desativar isto.

windows.folders.tiletitle = pastas

windows.folders.two = { $first }, { $second }

windows.folders.unpaired = as alterações aguardam neste PC até você conectar um diário.

windows.folders.unreadable = não foi possível ler { $folder }.

windows.folders.whatcomesin = o que chega

windows.glow.close.a11y = fechar o glow

windows.glow.editor.placeholder.a11y = pensamento digitado

windows.glow.guide.desktop.body = no modo de voz, o seu microfone está ativado, e o que você compartilha vai direto para o seu diário. os glows também ensinam o seu diário a reconhecer a sua própria voz.

windows.glow.guide.desktop.cta = entendi

windows.glow.guide.desktop.title = como o glow funciona

windows.glow.guide.footer.desktop = digitar silencia o microfone. trocar de janela, minimizar ou bloquear a tela também encerra o glow.

windows.glow.guide.footer.shortcuts.desktop = você também pode definir um atalho de teclado nas configurações do glow para abrir um glow de qualquer lugar.

windows.glow.guide.motion.pause.a11y = pausar animações

windows.glow.guide.motion.play.a11y = reproduzir animações

windows.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W ou passe o cursor no × do canto superior direito

windows.glow.guide.tile.finish.title = concluir

windows.glow.guide.tile.open.caption.windows = Ctrl+G no app · área de notificação

windows.glow.guide.tile.open.title = abrir um glow

windows.glow.guide.tile.type.caption.desktop = clique no meio ou comece a digitar

windows.glow.guide.tile.type.title = digitar em vez disso

windows.glow.guide.tile.voice.caption.winlinux = clique na borda ou Ctrl+Shift+M

windows.glow.guide.tile.voice.title = voltar à voz

windows.glow.menu.item = abrir o glow

windows.glow.mode.type.a11y = mudar para digitação

windows.glow.mode.voice.a11y = mudar para voz

windows.glow.name = glow

windows.glow.settings.guide.button = mostrar como o glow funciona

windows.glow.settings.inputs.heading = entradas

windows.glow.settings.mic.default = padrão do sistema

windows.glow.settings.mic.denied = o acesso ao microfone está desativado

windows.glow.settings.mic.label = microfone

windows.glow.settings.mic.listfailed = não foi possível listar os microfones

windows.glow.settings.mic.none = nenhum microfone encontrado

windows.glow.settings.mic.selectedmissing = { $name } não está conectado

windows.glow.settings.openossettings = abrir as Configurações

windows.glow.settings.savefailed = não foi possível salvar as configurações do glow. tente novamente daqui a pouco.

windows.glow.settings.scene.garden = jardim

windows.glow.settings.scene.heading = cena

windows.glow.settings.scene.stars = estrelas

windows.glow.settings.sensitivity.heading = sensibilidade à voz

windows.glow.settings.sensitivity.help = o quanto a cena responde a uma voz baixa.

windows.glow.settings.sensitivity.reset = redefinir para 3x

windows.glow.settings.shortcut.heading = atalho de teclado

windows.glow.settings.shortcut.help = abrir um glow de qualquer lugar neste computador.

windows.glow.settings.title = glow

windows.glow.state.micdenied.desktop = microfone desativado · só digitação

windows.glow.state.miclost = microfone desconectado · mudou para digitação

windows.glow.state.micmissing = nenhum microfone encontrado · só digitação

windows.glow.state.micselectedmissing = o microfone selecionado não está conectado · só digitação

windows.glow.state.micunavailable = o microfone não está disponível · só digitação

windows.glow.state.notready = o glow ainda não está pronto neste dispositivo. ele ainda precisa concluir a configuração a partir do seu diário.

windows.glow.state.notready.retry = tentar novamente

windows.glow.state.openfailed = não foi possível abrir o glow agora. tente novamente daqui a pouco.

windows.glow.state.savefailed.generic = não foi possível salvar um glow neste dispositivo. tente novamente daqui a pouco.

windows.glow.state.savefailed.storagefull = não foi possível salvar um glow porque o armazenamento está cheio. libere espaço neste dispositivo e tente novamente.

windows.glow.state.sendconflict = não foi possível adicionar um glow ao seu diário, e ele ficou neste dispositivo.

windows.home.addmoresub = este PC, diário, importações

windows.home.discoverynotnow = agora não

windows.home.discoveryobsidianheading = encontrado neste PC: Obsidian

windows.home.discoveryobsidianmany = { $count ->
    [one] encontrado { $display } cofre do Obsidian neste PC.
    [many] encontrados { $display } de cofres do Obsidian neste PC.
   *[other] encontrados { $display } cofres do Obsidian neste PC.
}

windows.home.discoveryobsidianone = ative o Obsidian para trazer as notas de { $vault } para o seu diário.

windows.home.discoveryturnon = ativar

windows.home.tile.a11y.hint = abre este tile

windows.home.tile.a11y.kind = tile

windows.home.tile.a11y.moved = movido para a posição { $position } de { $count }

windows.home.tile.menu.earlier = mover para antes

windows.home.tile.menu.later = mover para depois

windows.home.tile.menu.unpin = remover do início

windows.home.tile.offline = abre quando houver conexão

windows.home.tile.origin.agent = feito por { $agent }

windows.home.tile.origin.file = adicionado de um arquivo

windows.home.tile.origin.record = de @{ $handle }

windows.home.tile.origin.record.nohandle = um tile público

windows.import.allhistory = todo o histórico de importação no seu diário

windows.import.cancelaction = cancelar

windows.import.cancelactiona11y = cancelar { $name }

windows.import.discovery.a11ydismiss = dispensar { $name }

windows.import.discovery.a11yimport = importar { $name }

windows.import.discovery.a11yimportblogger = importar o Blogger de { $name }

windows.import.discovery.a11yimportkeep = importar o Google Keep de { $name }

windows.import.discovery.a11yimportkeepblogger = importar o Google Keep e o Blogger de { $name }

windows.import.discovery.a11yrecover = mostrar { $name } de novo

windows.import.discovery.a11yreveal = mostrar { $name } no Explorador de Arquivos

windows.import.discovery.actioncancel = cancelar

windows.import.discovery.actioncheckagain = verificar de novo

windows.import.discovery.actioncheckanother = verificar outra pasta…

windows.import.discovery.actioncheckdefault = verificar { $folder }

windows.import.discovery.actionchecknow = verificar agora

windows.import.discovery.actionchooseanother = escolher outra pasta…

windows.import.discovery.actionchoosefolder = escolher uma pasta…

windows.import.discovery.actionchooselocal = escolher uma pasta local…

windows.import.discovery.actionclose = fechar os resultados

windows.import.discovery.actiondismiss = dispensar

windows.import.discovery.actionimport = importar…

windows.import.discovery.actionimportblogger = importar o Blogger…

windows.import.discovery.actionimportkeep = importar o Google Keep…

windows.import.discovery.actionimportkeepblogger = importar o Google Keep e o Blogger…

windows.import.discovery.actionreveal = mostrar no Explorador de Arquivos

windows.import.discovery.actionshowagain = mostrar de novo

windows.import.discovery.actionswitchrepeat = passar as verificações repetidas para { $folder }

windows.import.discovery.actiontryagain = tentar novamente

windows.import.discovery.actionturnoff = desativar

windows.import.discovery.alldismissed = todas as sugestões desta verificação foram dispensadas.

windows.import.discovery.cancelled = verificação cancelada.

windows.import.discovery.checkedheader = pasta { $folder } verificada · { $when }

windows.import.discovery.checkingdetail = lendo nomes de arquivo e listas de arquivos dentro de ZIP locais.

windows.import.discovery.checkingfolder = verificando { $folder }…

windows.import.discovery.confirmbtnentire = importar o arquivo inteiro

windows.import.discovery.confirmbtnfile = importar o arquivo

windows.import.discovery.confirmbtnleave = deixar aqui

windows.import.discovery.confirmbtnsendentire = enviar o arquivo inteiro

windows.import.discovery.confirmdestination = destino

windows.import.discovery.confirmhealthsized = o arquivo inteiro de { $size } vai para o seu diário para o processamento da importação. o seu diário o guarda por uma hora para você ver a prévia e confirmar antes de adicionar qualquer coisa, e remove a cópia enviada automaticamente quando a execução termina.

windows.import.discovery.confirmhealthunsized = o arquivo inteiro vai para o seu diário para o processamento da importação. o seu diário o guarda por uma hora para você ver a prévia e confirmar antes de adicionar qualquer coisa, e remove a cópia enviada automaticamente quando a execução termina.

windows.import.discovery.confirmmixedbloggersized = o arquivo inteiro de { $size } vai para o seu diário para o processamento da importação, embora esta importação só importe o Blogger. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmmixedbloggerunsized = o arquivo inteiro vai para o seu diário para o processamento da importação, embora esta importação só importe o Blogger. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmmixedgeminisized = o arquivo inteiro de { $size } vai para o seu diário para o processamento da importação, embora esta importação só importe a atividade do Gemini. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina, a menos que manter os originais esteja ativado para o Gemini no seu diário.

windows.import.discovery.confirmmixedgeminiunsized = o arquivo inteiro vai para o seu diário para o processamento da importação, embora esta importação só importe a atividade do Gemini. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina, a menos que manter os originais esteja ativado para o Gemini no seu diário.

windows.import.discovery.confirmmixedkeepbloggersized = o arquivo inteiro de { $size } vai para o seu diário para o processamento da importação, embora esta importação só importe o Google Keep e o Blogger. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmmixedkeepbloggerunsized = o arquivo inteiro vai para o seu diário para o processamento da importação, embora esta importação só importe o Google Keep e o Blogger. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmmixedkeepsized = o arquivo inteiro de { $size } vai para o seu diário para o processamento da importação, embora esta importação só importe o Google Keep. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmmixedkeepunsized = o arquivo inteiro vai para o seu diário para o processamento da importação, embora esta importação só importe o Google Keep. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmregularautoremovesized = este arquivo de { $size } vai para o seu diário para o processamento da importação. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmregularautoremoveunsized = este arquivo vai para o seu diário para o processamento da importação. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmregularkeepablesized = este arquivo de { $size } vai para o seu diário para o processamento da importação. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina, a menos que manter os originais esteja ativado para este formato no seu diário.

windows.import.discovery.confirmregularkeepableunsized = este arquivo vai para o seu diário para o processamento da importação. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina, a menos que manter os originais esteja ativado para este formato no seu diário.

windows.import.discovery.confirmwithphotosbloggersized = o arquivo inteiro de { $size } vai para o seu diário para o processamento da importação, com o Google Fotos incluído. esta importação só importa o Blogger, nunca o Google Fotos. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmwithphotosbloggerunsized = o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído. esta importação só importa o Blogger, nunca o Google Fotos. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmwithphotoskeepbloggersized = o arquivo inteiro de { $size } vai para o seu diário para o processamento da importação, com o Google Fotos incluído. esta importação só importa o Google Keep e o Blogger, nunca o Google Fotos. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmwithphotoskeepbloggerunsized = o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído. esta importação só importa o Google Keep e o Blogger, nunca o Google Fotos. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmwithphotoskeepsized = o arquivo inteiro de { $size } vai para o seu diário para o processamento da importação, com o Google Fotos incluído. esta importação só importa o Google Keep, nunca o Google Fotos. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.confirmwithphotoskeepunsized = o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído. esta importação só importa o Google Keep, nunca o Google Fotos. o seu diário o verifica e remove a cópia enviada automaticamente quando a importação termina.

windows.import.discovery.defermark = confirme a marca do seu diário antes de verificar exportações. você ainda pode escolher arquivos manualmente.

windows.import.discovery.deferoffline = seu diário não está acessível agora, então este app não consegue confirmar quais formatos de exportação ele aceita. escolha arquivos manualmente ou tente novamente quando houver conexão.

windows.import.discovery.deferunpaired = conecte um diário para encontrar exportações aqui. o seu diário informa a este app quais formatos ele aceita. você ainda pode escolher arquivos manualmente.

windows.import.discovery.deferunsupported = atualize o seu diário para encontrar aqui as exportações aceitas. você ainda pode escolher arquivos manualmente.

windows.import.discovery.detailsb1 = olha só os arquivos diretamente dentro da pasta que você escolhe e as listas de arquivos dentro dos ZIPs locais ali.

windows.import.discovery.detailsb2 = nunca lê o conteúdo das entradas, extrai arquivos compactados, nem envia nomes de arquivos, caminhos ou correspondências para fora deste computador.

windows.import.discovery.detailsb3 = ignora espaços reservados somente na nuvem, downloads em andamento, arquivos ocultos, links e arquivos compactados criptografados ou ilegíveis.

windows.import.discovery.detailsb4 = fica separado das suas pastas em sincronização. desativar a verificação não altera essas pastas.

windows.import.discovery.detailstoggle = o que a verificação olha

windows.import.discovery.dismissedtoggle = dispensadas ({ $count })

windows.import.discovery.emptyclean = nenhuma exportação aceita encontrada em { $folder }.

windows.import.discovery.emptypartial = nenhuma exportação aceita encontrada em { $folder }, embora alguns itens não tenham podido ser verificados.

windows.import.discovery.heading = encontrar exportações

windows.import.discovery.issueaccess = o app solstone não conseguiu abrir este item. verifique as permissões da pasta ou escolha outra pasta.

windows.import.discovery.issuechanged = este item mudou desde a última verificação. revise os detalhes atualizados e escolha de novo.

windows.import.discovery.issuefailed = não foi possível preparar este item para importação. verifique de novo e tente mais uma vez.

windows.import.discovery.issuegone = esse item não está mais em { $folder }. verifique de novo para atualizar a lista.

windows.import.discovery.issueunavailable = não foi possível confirmar o seu diário para esta importação. verifique a conexão com o seu diário e tente novamente.

windows.import.discovery.kindblogger = possível exportação do Blogger

windows.import.discovery.kindchat = possível exportação de chat

windows.import.discovery.kindenex = possível exportação do Evernote

windows.import.discovery.kindgemini = possível exportação de atividade do Gemini

windows.import.discovery.kindhealth = possível exportação do app Saúde

windows.import.discovery.kindjournal = possível exportação do Diário da Apple

windows.import.discovery.kindkeep = possível exportação do Google Keep

windows.import.discovery.kindkeepblogger = possível exportação do Google Keep e do Blogger

windows.import.discovery.metasized = { $folder } · { $size } · { $date }

windows.import.discovery.metaunsized = { $folder } · { $date }

windows.import.discovery.mixedcaveatgemini = ZIP misto · escolher isto leva o arquivo inteiro ao seu diário para o processamento da importação. o seu diário remove a cópia enviada quando termina, a menos que manter os originais esteja ativado para o Gemini.

windows.import.discovery.mixedcaveatphotosdualblogger = a análise das fotos é feita no próprio lugar, sem copiar o arquivo inteiro, e só entram as fotos memoráveis. para importar o Blogger, o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído, e só o Blogger entra.

windows.import.discovery.mixedcaveatphotosdualkeep = a análise das fotos é feita no próprio lugar, sem copiar o arquivo inteiro, e só entram as fotos memoráveis. para importar o Google Keep, o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído, e só o Google Keep entra.

windows.import.discovery.mixedcaveatphotosdualkeepblogger = a análise das fotos é feita no próprio lugar, sem copiar o arquivo inteiro, e só entram as fotos memoráveis. para importar o Google Keep e o Blogger, o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído, e só o Google Keep e o Blogger entram.

windows.import.discovery.mixedcaveatphotosnotesblogger = ZIP misto · se você escolher isto, o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído. esta importação só importa o Blogger, nunca o Google Fotos, e o seu diário remove a cópia enviada quando termina.

windows.import.discovery.mixedcaveatphotosnoteskeep = ZIP misto · se você escolher isto, o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído. esta importação só importa o Google Keep, nunca o Google Fotos, e o seu diário remove a cópia enviada quando termina.

windows.import.discovery.mixedcaveatphotosnoteskeepblogger = ZIP misto · se você escolher isto, o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído. esta importação só importa o Google Keep e o Blogger, nunca o Google Fotos, e o seu diário remove a cópia enviada quando termina.

windows.import.discovery.mixedcaveattakeout = ZIP misto · escolher isto leva o arquivo inteiro ao seu diário para o processamento da importação. o seu diário remove a cópia enviada quando termina.

windows.import.discovery.onetimeaccess = o app solstone não conseguiu abrir { $folder }. verifique as permissões da pasta ou escolha outra pasta.

windows.import.discovery.onetimecloudbody = tente outra pasta neste computador ou escolha manualmente o arquivo de exportação.

windows.import.discovery.onetimecloudheadline = o app solstone não consegue verificar { $folder }

windows.import.discovery.otherheader = verificação única · { $folder }

windows.import.discovery.othersubnote = as verificações repetidas continuam em { $repeatfolder }.

windows.import.discovery.overlaponetime = { $folder } também está sincronizando em pastas. procurar exportações aqui é separado e não altera a sincronização em pastas.

windows.import.discovery.overlaprepeat = { $folder } também está sincronizando em pastas. procurar exportações aqui é separado. desativar isto deixa a sincronização em pastas como está.

windows.import.discovery.oversizechip = grande demais

windows.import.discovery.oversizedetailsized = { $size } · este arquivo passa do limite de importação de { $limit }. se o serviço oferecer exportações menores, peça uma delas.

windows.import.discovery.oversizedetailunsized = este arquivo passa do limite de importação de { $limit }. se o serviço oferecer exportações menores, peça uma delas.

windows.import.discovery.pausedaccessbody = as sugestões anteriores foram ocultadas. restaure o acesso ou escolha outra pasta para retomar a verificação.

windows.import.discovery.pausedaccessheadline = verificação em pausa · o app solstone não consegue acessar { $folder }

windows.import.discovery.pausedcloudbody = tente outra pasta neste computador ou escolha manualmente o arquivo de exportação de { $folder }.

windows.import.discovery.pausedcloudheadline = verificação em pausa · o app solstone não consegue verificar { $folder }

windows.import.discovery.reasonblogger = a lista do ZIP corresponde a uma exportação do Blogger.

windows.import.discovery.reasonchat = a lista do ZIP inclui conversations.json. o seu diário descobre se é ChatGPT ou Claude.

windows.import.discovery.reasonenex = arquivo .enex.

windows.import.discovery.reasongemini = a lista do ZIP corresponde a uma exportação de atividade do Gemini.

windows.import.discovery.reasonhealth = a lista do ZIP corresponde a uma exportação do app Saúde.

windows.import.discovery.reasonjournalfolder = a pasta corresponde à estrutura de uma exportação do Diário da Apple.

windows.import.discovery.reasonjournalzip = a lista do ZIP corresponde a uma exportação do Diário da Apple.

windows.import.discovery.reasonkeep = a lista do ZIP corresponde a uma exportação do Google Keep.

windows.import.discovery.reasonkeepblogger = a lista do ZIP corresponde ao Google Keep e ao Blogger.

windows.import.discovery.reasonmixedblogger = a lista do ZIP corresponde ao Blogger junto com outros arquivos.

windows.import.discovery.reasonmixedgemini = a lista do ZIP corresponde à atividade do Gemini junto com outros arquivos.

windows.import.discovery.reasonmixedkeep = a lista do ZIP corresponde ao Google Keep junto com outros arquivos.

windows.import.discovery.reasonmixedkeepblogger = a lista do ZIP corresponde ao Google Keep e ao Blogger junto com outros arquivos.

windows.import.discovery.reasonphotosblogger = a lista do ZIP corresponde ao Google Fotos e ao Blogger.

windows.import.discovery.reasonphotoskeep = a lista do ZIP corresponde ao Google Fotos e ao Google Keep.

windows.import.discovery.reasonphotoskeepblogger = a lista do ZIP corresponde ao Google Fotos, ao Google Keep e ao Blogger.

windows.import.discovery.repeatactiveidle = verificando { $folder } automaticamente

windows.import.discovery.repeatmeta = última verificação { $when }

windows.import.discovery.repeatmetapartial = última verificação { $when } · alguns itens ignorados

windows.import.discovery.repeatoptinempty = se você pediu uma exportação que ainda não chegou, o app solstone pode verificar { $folder } de novo quando iniciar, quando este computador despertar, quando você abrir a importação e aproximadamente a cada 15 minutos enquanto o app estiver em execução. as verificações repetidas também inspecionam as listas de arquivos dentro dos arquivos ZIP locais aqui, e mostram uma contagem na importação quando uma nova exportação chega.

windows.import.discovery.repeatoptinenable = continuar verificando { $folder }

windows.import.discovery.repeatoptinheading = continuar verificando { $folder }?

windows.import.discovery.repeatoptinmatches = o app solstone pode verificar { $folder } de novo quando iniciar, quando este computador despertar, quando você abrir a importação e aproximadamente a cada 15 minutos enquanto o app estiver em execução. as verificações repetidas também inspecionam as listas de arquivos dentro dos arquivos ZIP locais aqui. os resultados desta verificação permanecem como estão; só exportações novas que chegarem depois mostram uma contagem na importação.

windows.import.discovery.repeatoptinnotnow = agora não

windows.import.discovery.scopedefault = verifique { $folder } em busca de exportações que o seu diário pode importar. a verificação lê nomes de arquivos e as listas de arquivos dentro dos ZIPs locais ali, inclusive ZIPs sem relação. o conteúdo das entradas continua fechado, e nada vai para o seu diário até você escolher um item.

windows.import.discovery.scopemanual = escolha uma pasta local para procurar exportações que o seu diário pode importar. a verificação lê nomes de arquivo e as listas de arquivos dentro dos arquivos ZIP locais ali, inclusive arquivos ZIP sem relação; o conteúdo das entradas permanece fechado, e nada vai para o seu diário até você escolher um item.

windows.import.discovery.skippedbody = o app solstone ignora espaços reservados na nuvem para que nada seja baixado por conta própria, além de downloads em andamento, links, itens ocultos, arquivos ZIP criptografados ou ilegíveis, arquivos compactados além do limite de listagem, e os itens restantes se uma pasta muito grande atingir o limite da verificação.

windows.import.discovery.skippedcounted = { $count ->
    [one] { $count } item em { $folder } não pôde ser verificado e foi ignorado.
    [many] { $count } de itens em { $folder } não puderam ser verificados e foram ignorados.
   *[other] { $count } itens em { $folder } não puderam ser verificados e foram ignorados.
}

windows.import.discovery.skippedlimit = alguns itens em { $folder } não puderam ser verificados.

windows.import.discovery.skippedtoggle = por que alguns itens foram ignorados

windows.import.discovery.splitgap = { $count ->
    [one] a parte { $missing } não está aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
    [many] as partes { $missing } não estão aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
   *[other] as partes { $missing } não estão aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
}

windows.import.discovery.splitguidance = para importar sem problemas, peça uma exportação menor do Google Takeout só com o produto que você quer.

windows.import.discovery.splitheading = { $count ->
    [one] possível exportação dividida · { $count } parte encontrada
    [many] possível exportação dividida · { $count } de partes encontradas
   *[other] possível exportação dividida · { $count } partes encontradas
}

windows.import.discovery.splitunknown = { $count ->
    [one] só a parte { $parts } está aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
    [many] só as partes { $parts } estão aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
   *[other] só as partes { $parts } estão aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
}

windows.import.discovery.stopped = parou de verificar { $folder } e limpou as sugestões e as dispensas salvas. as importações que você já escolheu não são afetadas.

windows.import.discovery.switchbody = a verificação de { $oldfolder } vai parar, e as dispensas salvas vão ser limpas. as importações que você já escolheu não são afetadas.

windows.import.discovery.switchconfirm = trocar de pasta

windows.import.discovery.switchheading = passar as verificações repetidas para { $newfolder }?

windows.import.discovery.switchkeep = manter { $oldfolder }

windows.import.discovery.xdghome = não há uma pasta Downloads separada neste computador. o app solstone não vai verificar a pasta pessoal inteira. escolha uma pasta específica.

windows.import.errorchecksum = o arquivo não chegou intacto. tente enviar de novo.

windows.import.errorexpired = esta importação incompleta não está mais aberta no seu diário. tente novamente para começar de novo.

windows.import.errornospace = não há espaço suficiente para este arquivo onde o seu diário fica, ou há importações incompletas demais aguardando lá. libere espaço ou conclua outras importações e tente novamente.

windows.import.errorunreadable = não foi mais possível ler a cópia que aguardava neste PC. remova-a e escolha o arquivo de novo.

windows.import.expiredword = expirada

windows.import.holdoffline = aguardando o seu diário reconectar.

windows.import.intro = adiciona qualquer arquivo que você escolher aqui ou soltar nesta janela. o seu diário descobre o que é.

windows.import.morehelper = guias, opções e histórico de importação no seu diário

windows.import.readytoreviewword = pronta para revisar

windows.import.recenta11y = { $name }, chegou ao seu diário, { $relative }. abra no seu diário.

windows.import.recentarrivedplaina11y = { $name }, chegou ao seu diário, { $relative }.

windows.import.recentcomplete = importação concluída · { $relative }

windows.import.recentcompletea11y = { $name }, importação concluída, { $relative }. abra no seu diário.

windows.import.recentcompleteplaina11y = { $name }, importação concluída, { $relative }.

windows.import.recentfailed = falha na importação · { $relative }

windows.import.recentfaileda11y = { $name }, falha na importação, { $relative }. abra no seu diário.

windows.import.recentfailedplaina11y = { $name }, falha na importação, { $relative }.

windows.import.recentmeta = chegou ao seu diário · { $relative }

windows.import.removereadybody = isto remove a cópia neste dispositivo. a cópia que aguarda no seu diário continua lá até você descartá-la ou ela expirar.

windows.import.reviewaction = revisar no seu diário

windows.import.reviewactiona11y = revisar { $name } no seu diário

windows.import.reviewdetail = salva no seu diário. veja a prévia e confirme para começar.

windows.import.reviewdetailbody = salva no seu diário. revise em até uma hora, antes que o seu diário remova a cópia que aguarda.

windows.import.reviewexpired = a cópia que aguardava no seu diário expirou. este dispositivo ainda tem o arquivo.

windows.import.rowchecking = verificando o arquivo completo

windows.import.rowpaused = em pausa em { $sent } de { $total }. continua daqui quando puder.

windows.import.rowprogress = { $sent } de { $total } ({ $percent }%)

windows.import.rowsending = enviando para o seu diário…

windows.import.sectionreview = aguardando sua revisão

windows.import.sendagainaction = enviar de novo para revisão

windows.import.sendagainactiona11y = enviar { $name } de novo para revisão

windows.import.stageddays = { $count ->
    [one] { $display } dia pronto para revisar no seu diário.
    [many] { $display } de dias prontos para revisar no seu diário.
   *[other] { $display } dias prontos para revisar no seu diário.
}

windows.import.stagedfile = { $file } está pronto para revisar no seu diário.

windows.import.stagedthoughts = { $count ->
    [one] { $display } pensamento pronto para revisar no seu diário.
    [many] { $display } de pensamentos prontos para revisar no seu diário.
   *[other] { $display } pensamentos prontos para revisar no seu diário.
}

windows.import.stagedthoughtsdays = { $thoughts ->
    [one] { $thoughtsDisplay } pensamento ao longo de { $days ->
        [one] { $daysDisplay } dia
        [many] { $daysDisplay } de dias
       *[other] { $daysDisplay } dias
    }, pronto para revisar no seu diário.
    [many] { $thoughtsDisplay } de pensamentos ao longo de { $days ->
        [one] { $daysDisplay } dia
        [many] { $daysDisplay } de dias
       *[other] { $daysDisplay } dias
    }, prontos para revisar no seu diário.
   *[other] { $thoughtsDisplay } pensamentos ao longo de { $days ->
        [one] { $daysDisplay } dia
        [many] { $daysDisplay } de dias
       *[other] { $daysDisplay } dias
    }, prontos para revisar no seu diário.
}

windows.import.statusattentionheadline = as importações precisam de você

windows.import.statusattentionsub = abra a importação para ver o motivo.

windows.import.statusreviewheadline = { $count ->
    [one] { $display } importação pronta para revisar
    [many] { $display } de importações prontas para revisar
   *[other] { $display } importações prontas para revisar
}

windows.import.statusreviewsub = abra a importação para revisar e começar.

windows.import.tilea11y = importação, { $state }. { $sub }.

windows.import.tilechecking = verificando o arquivo

windows.import.tilediscovery = { $count ->
    [one] { $count } possível exportação
    [many] { $count } de possíveis exportações
   *[other] { $count } possíveis exportações
}

windows.import.tilediscoverya11y = { $count ->
    [one] importação, { $count } possível exportação
    [many] importação, { $count } de possíveis exportações
   *[other] importação, { $count } possíveis exportações
}

windows.import.tilereadycount = { $display } prontas no seu diário

windows.import.tilesendingbytes = { $sent } de { $total }

windows.import.tilesendingcount = { $count ->
    [one] { $display } arquivo
    [many] { $display } de arquivos
   *[other] { $display } arquivos
}

windows.import.tilewaitingjournal = aguardando o seu diário

windows.local.confirm = quando você confirmar, as lembranças que aguardam vão para este diário.

windows.local.connectsubmit = conectar

windows.local.create = criar o seu diário

windows.local.demodevices = dispositivos

windows.local.demonetwork = rede

windows.local.demopair = parear um dispositivo

windows.local.demowhere = mostrar onde

windows.local.dependency = conecte o seu diário para configurar isto. enquanto isso, você pode continuar reunindo lembranças neste dispositivo.

windows.local.doorcreate = configurar um diário

windows.local.doorhaveone = já tenho um

windows.local.doorhaveonesub = cole um link de pareamento do seu diário

windows.local.existing = já tenho um diário

windows.local.failed = não foi possível abrir a página de configuração neste computador. você pode copiar o link abaixo.

windows.local.help = abra o painel do seu diário no computador em que ele roda, ou em qualquer dispositivo já pareado com ele. numa tela estreita, comece por "mais". na página de rede, role até dispositivos e escolha parear um dispositivo.

windows.local.history = conecte o seu diário primeiro, para você escolher só uma vez até onde voltar.

windows.local.incomplete = lembranças de áudio e de tela podem estar faltando nesta contagem até você conectar.

windows.local.intro = você pode começar agora. as suas lembranças aguardam neste dispositivo até você conectar o seu diário.

windows.local.legendbook = no seu diário

windows.local.legenddevice = neste dispositivo

windows.local.legendplay = reproduzir a animação

windows.local.link = conecte o seu diário para abrir este link.

windows.local.pairinglink = link de pareamento

windows.local.pasteplaceholder = cole o link de pareamento

windows.local.save = não foi possível salvar a sua escolha neste dispositivo. tente novamente.

windows.local.start = vamos começar a lembrar

windows.local.wait = as suas lembranças aguardam neste dispositivo até você conectar o seu diário.

windows.local.waiting = { $count ->
    [one] { $display } lembrança aguardando
    [many] { $display } de lembranças aguardando
   *[other] { $display } lembranças aguardando
}

windows.local.welcome = boas-vindas ao solstone.

windows.logs.availablelogsareshownbelowcheckthe = os registros disponíveis aparecem abaixo. confira as notas em busca de lacunas antes de salvar uma cópia.

windows.logs.copysaved = cópia salva.

windows.logs.couldntreadthelogfilestry = não foi possível ler os arquivos de registro. tente novamente.

windows.logs.nologfilesareavailableyettry = ainda não há arquivos de registro. tente novamente depois de usar o app.

windows.logs.norecentlogsareavailableyettry = ainda não há registros recentes. tente novamente depois de usar o app.

windows.logs.readthelogsbelowthenchoosewhether = leia os registros abaixo e escolha se quer salvar uma cópia.

windows.logs.textcontent = leia os registros recentes do app solstone antes de salvar uma cópia para um relato de suporte. nada é enviado daqui.

windows.logs.textcontent2 = ler registros recentes

windows.logs.textcontent3 = lendo os registros…

windows.logs.textcontent4 = não foi possível ler os registros. tente novamente.

windows.logs.textcontent5 = não foi possível salvar a cópia. tente salvar em outra pasta.

windows.notice.everythingsavedonthispcisgoing = tudo o que está salvo neste PC está indo para o seu diário agora.

windows.notice.everythingyouturnedonisgoinginto = tudo o que você ativou está indo para o seu diário de novo.

windows.notice.intakeisrunningagain = a recepção voltou a funcionar

windows.notice.intakeranintoaproblem = a recepção encontrou um problema

windows.notice.itsgoingintoyourjournalagain = está indo para o seu diário de novo.

windows.notice.solstoneisstilloneverythingissaved = o solstone continua ativado. tudo fica salvo neste PC e vai para o seu diário quando for possível conectar de novo.

windows.notice.theisback = { $value } voltou

windows.notice.theneedsyourpermission = { $value } precisa da sua permissão

windows.notice.thesolstoneiconinthetaskbarsays = o ícone do solstone na barra de tarefas diz o que há de errado.

windows.notice.windowsprivacysettingsareblockingitturn = as configurações de privacidade do windows estão bloqueando. ative o acesso de { $value } para apps da área de trabalho, e isso volta a ir para o seu diário.

windows.notice.yourjournalisbackinreach = já é possível conectar ao seu diário

windows.notice.yourjournalisoutofreach = não foi possível conectar ao seu diário

windows.notices.apionly = o histórico de notificações ainda não está pronto no seu diário. atualize o seu diário para abri-lo aqui.

windows.notices.body = abra as notificações no seu diário.

windows.notices.denied = as notificações do windows estão desativadas para o solstone. abra Configurações > Sistema > Notificações para ativá-las.

windows.notices.deniedcta = abrir as configurações do windows

windows.notices.device.offline.body = tudo o que está salvo continua neste PC enquanto não for possível conectar ao seu diário.

windows.notices.device.offline.recovered = este PC reconectou quando o seu diário voltou a ficar acessível.

windows.notices.device.offline.title = não foi possível conectar este PC ao seu diário

windows.notices.device.permission.body = o windows bloqueou o acesso a uma fonte. verifique as suas fontes e as configurações de privacidade do windows.

windows.notices.device.permission.recovered = o aviso de permissão sumiu. verifique as suas fontes para ver o que está ativado.

windows.notices.device.permission.title = uma fonte neste PC precisou de permissão

windows.notices.device.resolved = resolvido

windows.notices.device.stopped.body = a recepção encontrou um problema. olhe o ícone do solstone na barra de tarefas se o problema ainda não sumiu.

windows.notices.device.stopped.recovered = o problema sumiu e a recepção foi retomada.

windows.notices.device.stopped.title = a recepção encontrou um problema neste PC

windows.notices.history = histórico de notificações

windows.notices.locked = o seu diário está bloqueado. abra-o para desbloquear e ler as notificações.

windows.notices.off = desativadas. você ainda pode abrir o histórico de notificações quando quiser.

windows.notices.offline = não foi possível conectar ao seu diário agora.

windows.notices.older = atualize o seu diário para ler o histórico de notificações.

windows.notices.on = ativadas. notificações novas aparecem no windows e somem na próxima sincronização, depois que você as lê em outro lugar.

windows.notices.open = abrir o histórico de notificações

windows.notices.recovery = não foi possível abrir essa notificação. abra o histórico de notificações para vê-la.

windows.notices.section = notificações

windows.notices.toggle = notificações neste PC

windows.notices.unpaired = pareie um diário primeiro para ler o histórico de notificações.

windows.obsidian.chooseobsidianvault = escolher o seu cofre do Obsidian

windows.obsidian.vault = cofre

windows.obsidian.warning = o seu diário já tem um cofre chamado { $vault } de outro dispositivo. se você continuar, as alterações dos dois dispositivos vão para o seu diário.

windows.obsidian.warningdate = o seu diário já tem um cofre chamado { $vault } de outro dispositivo, atualizado pela última vez em { $date }. se você continuar, as alterações dos dois dispositivos vão para o seu diário.

windows.obsidian.warningdevice = o seu diário já tem um cofre chamado { $vault } de { $device }. se você continuar, as alterações dos dois dispositivos vão para o seu diário.

windows.obsidian.warningdevicedate = o seu diário já tem um cofre chamado { $vault } de { $device }, atualizado pela última vez em { $date }. se você continuar, as alterações dos dois dispositivos vão para o seu diário.

windows.pair.abandon = começar o pareamento de novo?

windows.pair.abandonbody = começar de novo limpa este pareamento incompleto aqui. você vai precisar de um novo link do seu diário.

windows.pair.alreadypaired = este PC já está pareado. o pareamento atual não mudou.

windows.pair.checking = verificando a conexão…

windows.pair.compare = compare as duas imagens, as cores e os ângulos, e as duas palavras com a marca na página de rede do seu diário.

windows.pair.details = marca completa

windows.pair.disconnect = desconectar este PC

windows.pair.disconnectbody = o que já chegou ao seu diário continua lá. mais nada deste PC vai para o seu diário, e o que ainda aguarda vai para o diário que você parear em seguida. o seu diário pode continuar listando este PC até você removê-lo lá.

windows.pair.disconnectconfirm = desconectar este PC?

windows.pair.disconnectfailed = não foi possível concluir a desconexão deste PC. tente novamente.

windows.pair.disconnectfirst = este PC já está pareado. desconecte este PC primeiro para parear um diário novo. o pareamento atual não mudou.

windows.pair.ended = este pareamento terminou

windows.pair.endedbody = este dispositivo precisa de um pareamento novo para conectar ao seu diário.

windows.pair.full = { $color1 } { $picture1 } { $angle1 }° · { $color2 } { $picture2 } { $angle2 }° · { $word1 } · { $word2 }

windows.pair.insecure = este link usa um endereço de retransmissor sem HTTPS. obtenha um novo link de pareamento no seu diário.

windows.pair.interrupted = o pareamento parou antes de você conferir a marca. abra um novo link do seu diário.

windows.pair.invalid = este link de pareamento não vai funcionar. pegue um novo no seu diário.

windows.pair.keep = manter esta tentativa

windows.pair.keeppaired = continuar pareado

windows.pair.link = usar um link novo

windows.pair.local = parear com o diário neste computador?

windows.pair.localcheck = confira a marca na página de rede do seu diário antes de parear.

windows.pair.localfail = não foi possível verificar o diário neste computador. abra o seu diário no mesmo login deste computador e tente novamente.

windows.pair.localmismatch = o diário neste computador não corresponde ao link de pareamento. comece de novo a partir do seu diário.

windows.pair.mismatch = as marcas não correspondem. pegue um novo link de pareamento no seu diário.

windows.pair.pending = o seu progresso está neste dispositivo. tente novamente para concluir o pareamento.

windows.pair.restart = começar o pareamento de novo

windows.pair.retained = o seu pareamento ainda está neste dispositivo. verifique se o seu diário está em execução e tente novamente.

windows.pair.storagebody = não foi possível ler ou salvar os detalhes do pareamento neste PC.

windows.pair.unfinished = o pareamento não está confirmado

windows.pair.unknown = não foi possível verificar a conexão

windows.pair.unreadable = não foi possível mostrar a marca do seu diário. tente novamente antes de parear.

windows.pill.held = confirmar a marca

windows.pill.offline = offline

windows.pill.refused = parear de novo

windows.pill.syncinglinger = sincronizando

windows.pill.syncpaused = sincronização em pausa

windows.quantity.hours = { $count ->
    [one] { $display } hora
    [many] { $display } de horas
   *[other] { $display } horas
}

windows.quantity.items = { $count ->
    [one] { $display } item
    [many] { $display } de itens
   *[other] { $display } itens
}

windows.quantity.minutes = { $count ->
    [one] { $display } minuto
    [many] { $display } de minutos
   *[other] { $display } minutos
}

windows.quantity.notes = { $count ->
    [one] { $display } nota
    [many] { $display } de notas
   *[other] { $display } notas
}

windows.quantity.pages = { $count ->
    [one] { $display } página
    [many] { $display } de páginas
   *[other] { $display } páginas
}

windows.quantity.screenshots = { $count ->
    [one] { $display } captura de tela
    [many] { $display } de capturas de tela
   *[other] { $display } capturas de tela
}

windows.screen.activitydegradeddetail = a recepção da atividade na tela parou neste PC. desative a atividade na tela se você não precisa dela agora.

windows.screen.activityfaultdetail = a recepção da atividade na tela parou depois de tentar de novo. reinicie a recepção para tentar novamente.

windows.screen.activityfaulttile = a recepção da atividade na tela parou.

windows.screen.faultdetail = a recepção da tela parou depois de tentar de novo. reinicie a recepção para tentar novamente.

windows.screen.faulttile = a recepção da tela parou.

windows.screen.policyfaultdetail = a recepção da tela e os detalhes de apps, janelas e páginas param enquanto a sua lista do que ficou de fora não pode ser lida. redefina para a lista padrão.

windows.screen.policyfaulttile = não foi possível ler a sua lista do que ficou de fora.

windows.screen.resetexclusions = redefinir a lista do que ficou de fora

windows.screen.resetexclusionsfailed = não foi possível salvar a sua lista do que ficou de fora. verifique o espaço livre neste PC e tente novamente.

windows.screen.turnoffactivity = desativar a atividade na tela

windows.screenshots.bringcount = { $count ->
    [one] importar { $display } captura de tela
    [many] importar { $display } de capturas de tela
   *[other] importar { $display } capturas de tela
}

windows.screenshots.cantcount = { $count ->
    [one] { $display } captura de tela não pode chegar, então continua na pasta.
    [many] { $display } de capturas de tela não podem chegar, então continuam na pasta.
   *[other] { $display } capturas de tela não podem chegar, então continuam na pasta.
}

windows.screenshots.unreadable = não foi possível ler { $folder }.

windows.screenshots.unreadablecount = { $count ->
    [one] não foi possível ler { $display } captura de tela.
    [many] não foi possível ler { $display } de capturas de tela.
   *[other] não foi possível ler { $display } capturas de tela.
}

windows.share.close = fechar

windows.share.image = imagem compartilhada

windows.share.many = importar estes para o seu diário?

windows.share.one = importar isto para o seu diário?

windows.share.text = texto compartilhado

windows.share.uncertain = confira a importação no app solstone para ver o que foi salvo antes de compartilhar de novo.

windows.share.unsupported = compartilhe texto, uma imagem ou um arquivo.

windows.sharedsources.also = também em

windows.sharedsources.labelage = { $label } · { $relative }

windows.sharedsources.labelstate = { $label } · { $state }

windows.sharedsources.labelstateage = { $label } · { $state } · { $relative }

windows.sharedsources.many = de { $count } outros dispositivos

windows.sharedsources.one = de outro dispositivo

windows.sharedsources.stateage = { $state } · { $relative }

windows.socialjoin.checking = verificando…

windows.socialjoin.discardinvite = descartar o convite

windows.socialjoin.needsupdatebody = este convite precisa de uma versão mais nova do seu diário, que aceite compartilhar. o convite continua salvo neste dispositivo, então não precisa ser enviado de novo. quando o seu diário estiver atualizado, tente novamente.

windows.socialjoin.needsupdatetitle = o seu diário ainda não pode abrir este convite

windows.socialjoin.notreadybody = o seu diário ainda está em configuração ou restauração. o convite continua salvo neste dispositivo, então não precisa ser enviado de novo. conclua no seu diário e tente novamente.

windows.socialjoin.notreadytitle = o seu diário ainda não está pronto

windows.socialjoin.openyourjournal = abrir o seu diário

windows.socialjoin.stillneedsupdate = verificado agora há pouco. o seu diário ainda não pode abrir este convite.

windows.socialjoin.stillnotready = verificado agora há pouco. o seu diário ainda está em configuração ou restauração.

windows.socialjoin.unreachable = não foi possível verificar o seu diário agora. o convite continua salvo neste dispositivo. tente novamente daqui a pouco.

windows.technical.listfailed = não foi possível ler os itens retidos agora.

windows.technical.onthisdevice = neste PC

windows.technical.quarantinenote = itens que não puderam terminar de ser salvos ou ir para o seu diário. eles continuam aqui, a menos que você os exclua.

windows.technical.remove = excluir

windows.technical.removeconfirm = excluir deste PC?

windows.technical.removefailed = não foi possível excluir este item agora.

windows.tile.menu.manage = gerenciar nos tiles

windows.tile.menu.moreoptions = mais opções

windows.tile.menu.reload = recarregar

windows.tile.menu.reloadtile = recarregar o tile

windows.tile.notice.busy = há tiles demais abertos no seu diário. feche um que você não esteja usando, ou tente novamente mais tarde.

windows.tile.notice.caption = tiles

windows.tile.notice.closed = este tile fechou. abra de novo no início, se ainda estiver lá.

windows.tile.notice.gate = os tiles precisam de uma versão mais nova do Microsoft Edge WebView2 para abrir.

windows.tile.notice.offline = seu diário não está acessível agora. reconecte para abrir este tile.

windows.tile.notice.unpaired = conecte o seu diário para abrir este tile.

windows.tile.window.title = { $name } · { $origin }

windows.time.checkedday = { $count ->
    [one] verificado há { $display } dia
    [many] verificado há { $display } de dias
   *[other] verificado há { $display } dias
}

windows.time.checkedhour = { $count ->
    [one] verificado há { $display } hora
    [many] verificado há { $display } de horas
   *[other] verificado há { $display } horas
}

windows.time.checkedminute = { $count ->
    [one] verificado há { $display } minuto
    [many] verificado há { $display } de minutos
   *[other] verificado há { $display } minutos
}

windows.time.nextsave = em { $minutes }:{ $seconds }

windows.time.takenhours = { $count ->
    [one] há { $display } hora
    [many] há { $display } de horas
   *[other] há { $display } horas
}

windows.tray.checkforupdates = buscar atualizações…

windows.tray.connectedallcaughtup = conectado · tudo em dia

windows.tray.lessthanaminute = menos de um minuto

windows.tray.needsarestart = precisa reiniciar

windows.tray.onbut = ativado, mas { $needs }

windows.tray.onconnectedtoyourjournal = ativado, conectado ao seu diário

windows.tray.onnotconnectedtoajournal = ativado, sem conexão com um diário

windows.tray.onsavedonthispc = ativado, salvo neste PC

windows.tray.solstonewaitingforyoutoconfirmyour = solstone · aguardando você confirmar a marca do seu diário

windows.tray.starting = iniciando…

windows.tray.storagefaultforowner = não é possível salvar neste PC

windows.tray.text = { $tooltip } { $notice }

windows.tray.theneedspermissioninwindowssettings = { $value } precisa de permissão nas configurações do windows

windows.tray.thestoppedgoingintoyourjournal = { $value } parou de ir para o seu diário

windows.tray.unknownjournalseenat = diário desconhecido visto em { $name }

windows.tray.unknownjournalseenthroughtherelay = diário desconhecido visto por meio do retransmissor

windows.tray.updateavailable = atualização disponível

windows.tray.updatecheckfailed = falha ao buscar atualizações

windows.tray.updateready = atualização pronta · instala ao encerrar e reabrir

windows.ui.accesswasdenied = o acesso foi negado.

windows.ui.accesswasdeniedcheckwindowspermissionsfor = o acesso foi negado. verifique as permissões do windows para esta fonte e tente novamente.

windows.ui.activex474d1b75 = ativo:

windows.ui.activex68f50a9b = { $leading }· ativo

windows.ui.activex96879611 = ativo

windows.ui.activity = atividade na tela

windows.ui.activityisstillon = a atividade na tela continua ativada.

windows.ui.addappnameswindowtitlesandpage = adiciona nomes de apps, títulos de janelas e endereços de páginas, e se há atividade ou ociosidade, ou se este PC está bloqueado, ao seu diário. fica ativada enquanto a tela está ativada, e pausa junto. os endereços de página incluem o site e o caminho, sem nada depois de ? ou #.

windows.ui.addmore = adicionar mais

windows.ui.addspdfsaudioimagesandtextyouchoosehereordropont = escolha arquivos para importar para o seu diário, ou solte-os nesta janela.

windows.ui.addthesolstoneextension = adicione a extensão solstone.

windows.ui.addto = adicionar a { $value }

windows.ui.aglobalshortcuttopauseandresume = um atalho global para pausar e retomar a recepção de qualquer lugar.

windows.ui.allcaughtup = tudo em dia

windows.ui.allofit = tudo

windows.ui.allsourceson = todas as fontes ativadas

windows.ui.alouderinputforquietmicrophoneschanges = uma entrada mais alta para microfones baixos. as alterações valem na hora. um reforço maior pode pegar mais ruído de fundo numa sala silenciosa.

windows.ui.alreadyonhome = já no início

windows.ui.amountsince = { $total }, desde { $date }

windows.ui.anewlinkfromyourjournalcanbepastedhere = um link novo do seu diário pode ser colado aqui.

windows.ui.anotherpairinglinkcouldnotbeadded = não foi possível adicionar outro link de pareamento.

windows.ui.april = abril

windows.ui.arg0 = { $leading }· { $arg0 }

windows.ui.arg0arg1 = { $arg0 }
        { $arg1 }

windows.ui.arg0arg1arg2 = { $arg0 } { $arg1 }, { $arg2 }

windows.ui.arg0bytes = { $arg0 } bytes

windows.ui.arg0gb = { $arg0 } GB

windows.ui.arg0kb = { $arg0 } KB

windows.ui.arg0kbx75b11ba1 = { $arg0 } KB

windows.ui.arg0mb = { $arg0 } MB

windows.ui.arg0mbxff882f00 = { $arg0 } MB

windows.ui.arg0minago = há { $arg0 } min

windows.ui.arg0needsattention = { $arg0 } precisa de atenção

windows.ui.arg0ofarg1inyourjournal = { $arg0 } de { $arg1 } no seu diário

windows.ui.arg0tb = { $arg0 } TB

windows.ui.arg0x211b8ba1 = { $arg0 }%

windows.ui.ascreenshotalreadyinyourjournalstaysthereifyoude = uma captura de tela que já está no seu diário permanece lá se você a excluir da pasta.

windows.ui.ascreenshotthatsonlycopiedtotheclipboardisntsave = uma captura de tela que só foi copiada para a área de transferência não é salva, então não chega.

windows.ui.asegmentisa5minutelocal = um segmento é um pacote local de 5 minutos que fica aqui até o seu diário recebê-lo.

windows.ui.attentionneeded = precisa de atenção

windows.ui.audio = áudio

windows.ui.august = agosto

windows.ui.automaticchecksareoff = verificações automáticas desativadas

windows.ui.automaticchecksareon = verificações automáticas ativadas

windows.ui.awindowthatclosesormovescan = uma janela que fecha ou se move pode aparecer por até uma imagem da tela antes da exclusão valer.

windows.ui.backgrounddatauserestricted = o uso de dados em segundo plano está restrito

windows.ui.browsers = navegadores

windows.ui.browserstateunavailable = o estado do navegador não está disponível agora. tente novamente daqui a pouco.

windows.ui.change = alterar

windows.ui.checkedjustnow = verificado agora há pouco

windows.ui.checkforupdates = buscar atualizações

windows.ui.checking = verificando…

windows.ui.checkingforupdates = buscando atualizações…

windows.ui.checkingword = verificando…

windows.ui.checkingyourjournal = verificando o seu diário.

windows.ui.chooseafolder = escolha uma pasta.

windows.ui.chooseafolderxdbec742d = escolher uma pasta…

windows.ui.chooseanapptoexclude = escolher um app para deixar de fora

windows.ui.choosearunningapp = escolher um app em execução…

windows.ui.choosefiles = escolher arquivos…

windows.ui.choosefolder = escolher uma pasta

windows.ui.choosehowfarbacktostartthenbringthemin = escolha até onde voltar e depois importe-as.

windows.ui.choosethefolderyourscreenshotssaveto = escolha a pasta em que as suas capturas de tela são salvas

windows.ui.choosewhatstaysoutofyourjournal = escolha o que fica de fora do seu diário. as alterações valem na hora.

windows.ui.claimednotverified = declarada, não verificada

windows.ui.clickthenpressyourshortcut = clique e depois pressione o seu atalho

windows.ui.closenavigation = fechar a navegação

windows.ui.computersound = som do computador

windows.ui.computersoundlevel = nível do som do computador

windows.ui.confirmthemark = confirmar a marca

windows.ui.confirmyourjournalsmarktoopen = confirme a marca do seu diário para abri-lo

windows.ui.connectajournal = conectar um diário

windows.ui.connected = conectado

windows.ui.connectedto = conectado a { $value }

windows.ui.connecting = conectando…

windows.ui.connectingx3d6df245 = conectando

windows.ui.connection = conexão

windows.ui.connecttoyourjournal = conectar ao seu diário

windows.ui.connectyourjournal = conectar o seu diário

windows.ui.continuethisconnection = continuar esta conexão

windows.ui.copied = copiado

windows.ui.copythefulllinkfromyourchatandopenitagain = copie o link completo da sua conversa e abra de novo.

windows.ui.couldnotpausetryagain = não foi possível pausar. tente novamente.

windows.ui.couldnotresumetryagain = não foi possível retomar. tente novamente.

windows.ui.couldnotsavethischoiceitmay = não foi possível salvar esta escolha. ela pode mudar depois de reiniciar. tente novamente.

windows.ui.couldnotsavethisdismissaltryagain = não foi possível salvar esta dispensa. tente novamente.

windows.ui.couldnotsaveturningthisoffitisoffnowbutmayturnon = não foi possível salvar a desativação. está desativado agora, mas pode voltar a ficar ativado depois de reiniciar. tente novamente.

windows.ui.couldnotsaveturningthisonitstaysofftryagain = não foi possível salvar a ativação. continua desativado. tente novamente.

windows.ui.couldnotsaveyoursetupprogresstry = não foi possível salvar o progresso da configuração. tente novamente.

windows.ui.couldnotupdatestartatlogin = não foi possível atualizar a opção de abrir ao entrar

windows.ui.couldntcheckforupdates = não foi possível buscar atualizações

windows.ui.couldntcheckforupdatessolstonewas = não foi possível buscar atualizações. o solstone { $v } foi encontrado antes

windows.ui.couldntcountyourscreenshots = não foi possível contar as suas capturas de tela.

windows.ui.couldntdownloadsolstone = não foi possível baixar o solstone { $value }

windows.ui.couldntdownloadupdate = não foi possível baixar a atualização

windows.ui.couldntfindascreenshotsfolderonthispcchoosethefo = não foi possível encontrar uma pasta Capturas de Tela neste PC. escolha a pasta em que as suas capturas de tela são salvas.

windows.ui.couldntfinishdiscardingwhatsleft = não foi possível concluir o descarte. o que restou continua neste PC.

windows.ui.couldntinstallupdate = não foi possível instalar a atualização

windows.ui.couldntloadthesolstoneapps = não foi possível carregar o estado do app solstone agora há pouco.

windows.ui.couldntopenthestorepagein = não foi possível abrir a página da loja em { $value }. tente novamente em breve.

windows.ui.couldntopenyourjournal = não foi possível abrir o seu diário.

windows.ui.couldntopenyourjournaltryagain = não foi possível abrir o seu diário. tente novamente.

windows.ui.couldntreachyourjournaloveryour = não foi possível conectar ao seu diário pela sua rede privada. entre no mesmo wi-fi do seu diário e tente novamente com um novo link de pareamento do seu diário.

windows.ui.couldntreadimportsonthisdevicenothinghasbeenremo = não foi possível ler as importações neste PC. nada foi removido.

windows.ui.couldntreadyoursavedsourcechoices = não foi possível ler as escolhas de fontes salvas. as fontes estão desativadas. escolha as suas fontes de novo nas configurações.

windows.ui.couldntregisterthatshortcut = não foi possível registrar esse atalho

windows.ui.couldntremovethistryagain = não foi possível remover isto. tente novamente.

windows.ui.couldntturntryagain = não foi possível ativar isto. tente novamente.

windows.ui.couldntverifyjournalsonothing = não foi possível verificar o seu diário, então nada foi conectado. tente novamente ou cole um link de pareamento.

windows.ui.dayago = { $count ->
    [one] há { $count } dia
    [many] há { $count } de dias
   *[other] há { $count } dias
}

windows.ui.december = dezembro

windows.ui.desktopactivity = atividade da área de trabalho

windows.ui.devicechoice = escolha do dispositivo

windows.ui.devicepriority = prioridade do dispositivo

windows.ui.disable = desativar

windows.ui.dontstartatlogin = não abrir ao entrar

windows.ui.downloaddeferredconnectionstatusunknown = download adiado: estado da conexão desconhecido

windows.ui.downloaddeferredmeteredconnection = download adiado em uma conexão limitada

windows.ui.downloaddeferredwhileroaming = download adiado em roaming

windows.ui.downloadingsolstone = baixando o solstone { $v }

windows.ui.downloadthelatestfromsolstoneappdownloadwindows = baixe a versão mais recente em solstone.app/download/windows

windows.ui.edgeandfirefoxsettoenglish = Edge e Firefox em inglês

windows.ui.enable = ativar

windows.ui.enablethepauseresumeshortcut = ativar o atalho de pausar / retomar

windows.ui.errorword = erro

windows.ui.esctocancel = esc para cancelar

windows.ui.everypicturesavedinarg0comesinnotonlyyourscreens = toda imagem salva em { $arg0 } chega, não só as suas capturas de tela.

windows.ui.everythingisinyourjournal = tudo está no seu diário

windows.ui.exclude = deixar de fora

windows.ui.exclusionactivity = atividade do que ficou de fora

windows.ui.failedtoacquiresetuplock = a configuração inicial não está disponível agora. reinicie o app solstone e tente novamente.

windows.ui.february = fevereiro

windows.ui.file = arquivo

windows.ui.files = arquivos

windows.ui.finishconnecting = concluir a conexão

windows.ui.finishconnectingtoyourjournal = concluir a conexão com o seu diário

windows.ui.finishthecurrentconnectionthentryagain = conclua a conexão atual e tente novamente.

windows.ui.folder = pasta

windows.ui.foundjournalpc = o seu diário foi encontrado neste PC

windows.ui.from = de { $value }

windows.ui.frombeforetoday = de antes de hoje

windows.ui.gettingready = preparando…

windows.ui.gettingreadyconnectingtoyourjournal = preparando. conectando ao seu diário.

windows.ui.gettingthisdeviceready = preparando este PC

windows.ui.globalshortcut = atalho global

windows.ui.goesalongwithit = vai junto

windows.ui.goodafternoon = boa tarde

windows.ui.goodevening = boa noite

windows.ui.goodmorning = bom dia

windows.ui.holdoneormoreofctrlalt = segure uma ou mais dentre Ctrl, Alt, Shift ou Win e pressione uma tecla.

windows.ui.home = início

windows.ui.homex4e7a5cec = ‹ início

windows.ui.hourago = { $count ->
    [one] há { $count } hora
    [many] há { $count } de horas
   *[other] há { $count } horas
}

windows.ui.howoftentocheckforupdates = com que frequência buscar atualizações

windows.ui.idle = inativo

windows.ui.ifyouhaventyetaddthe = se ainda não fez, adicione a extensão solstone a um navegador neste PC. o que você compartilha vai para o seu diário.

windows.ui.import = importar

windows.ui.importswaitonthisdeviceuntilyouconnectajournal = as importações aguardam neste dispositivo até você conectar um diário.

windows.ui.importswaituntilyouconfirmyourjournalsmark = as importações aguardam até você confirmar a marca do seu diário.

windows.ui.importswaituntilyourjournalisupdated = as importações aguardam até o seu diário ser atualizado.

windows.ui.inputgain = ganho de entrada

windows.ui.installing = instalando…

windows.ui.installingsolstone = instalando o solstone { $v }…

windows.ui.inyourjournal = chegou ao seu diário.

windows.ui.inyourjournalchoosepairadeviceandpastethelinkher = no seu diário, escolha "parear um dispositivo" e cole o link aqui.

windows.ui.itinstallsthenexttimethesolstoneappstartsincludi = a instalação ocorre na próxima vez que o app solstone inicia, inclusive quando você entra no windows

windows.ui.itslargerthanyourjournaltakes = é maior do que o seu diário aceita

windows.ui.january = janeiro

windows.ui.journaldetails = detalhes do diário

windows.ui.journallastreached = último contato com o diário

windows.ui.journalneedsupdatebeforecantake = o seu diário precisa de uma atualização antes de poder receber estas notas. elas aguardam neste computador.

windows.ui.journalsync = sincronização do diário

windows.ui.journalupdateneeded = o diário precisa de atualização

windows.ui.journalversion = versão do diário

windows.ui.july = julho

windows.ui.june = junho

windows.ui.keeponwhilepausedorscreenis = manter ativada em pausa ou com a tela desativada

windows.ui.keepprivatewindowsoutofyourjournal = manter janelas privadas fora do seu diário: Edge e Firefox em inglês

windows.ui.keptonthispc = mantido neste PC

windows.ui.keptonthispcnotreachingyour = mantido neste PC, sem conectar ao seu diário agora

windows.ui.label = não pareado. pareie para sincronizar o seu diário

windows.ui.lastchecked = última verificação

windows.ui.lastreached = último contato

windows.ui.lasttakenin = última recepção

windows.ui.leftout = de fora

windows.ui.madebysolpbc = feito por sol pbc.

windows.ui.march = março

windows.ui.mark = marca

windows.ui.markunavailable = marca·indisponível

windows.ui.markunavailablex5acbd11e = marca · indisponível

windows.ui.may = maio

windows.ui.microphone = microfone

windows.ui.microphonelevel = nível do microfone

windows.ui.microphones = microfones

windows.ui.minuteago = { $count ->
    [one] há { $count } minuto
    [many] há { $count } de minutos
   *[other] há { $count } minutos
}

windows.ui.moreaboutthis = mais sobre isto

windows.ui.moreimports = mais importações

windows.ui.movedown = mover { $name } para baixo

windows.ui.moveup = mover { $name } para cima

windows.ui.n1passwordbitwardenandtheotherpasswordmanager = 1Password, Bitwarden e os outros apps de gerenciador de senhas listados nas configurações ficam de fora, mas um gerenciador de senhas dentro do seu navegador não fica. você pode pausar quando quiser.

windows.ui.needsattentionword = precisa de atenção

windows.ui.needspermission = precisa de permissão

windows.ui.next = avançar

windows.ui.nextsave = próximo salvamento

windows.ui.nobrowserconnectednow = nenhum navegador conectado agora

windows.ui.nocredentialaccess = este PC não conseguiu ler a conexão salva. reinicie o app solstone e tente novamente.

windows.ui.noexclusionsactive = nenhuma exclusão ativa

windows.ui.noidentitypresented = nenhuma identidade apresentada

windows.ui.noinputdevice = nenhum dispositivo de entrada

windows.ui.nokeywordsyet = nenhuma palavra-chave ainda

windows.ui.nolocaljournaltoconnectto = nenhum diário foi encontrado neste PC. abra o seu diário ou cole um link de pareamento.

windows.ui.nomicrophonefound = nenhum microfone encontrado.

windows.ui.nomicrophoneinputdevices = nenhum dispositivo de entrada de microfone

windows.ui.nomicrophoneisavailableconnectorenableoneinwindo = nenhum microfone está disponível. conecte ou ative um nas configurações de som do windows. o app solstone passa a usá-lo por conta própria.

windows.ui.nonedisplay = nenhum

windows.ui.nootherappsrunning = nenhum outro app em execução

windows.ui.noroommorerightnownew = não há espaço para mais agora. páginas novas voltam a ser recebidas quando houver espaço.

windows.ui.noshortcutset = nenhum atalho definido

windows.ui.nosoundoutputfound = nenhuma saída de som encontrada.

windows.ui.nosoundoutputisavailableconnectorenableoneinwind = nenhuma saída de som está disponível. conecte ou ative uma nas configurações de som do windows. o app solstone passa a usá-la por conta própria.

windows.ui.notpresented = não · apresentada

windows.ui.notanswered = sem resposta

windows.ui.notavailable = indisponível

windows.ui.notavailablerightnow = indisponível agora.

windows.ui.notcheckedforupdatesyet = atualizações ainda não buscadas

windows.ui.notgoingtoyourjournalrightnoweachonesayswhy = não vai para o seu diário agora. cada um diz o motivo.

windows.ui.nothingexcludedyet = nada deixado de fora ainda

windows.ui.nothingfrombeforetoday = nada de antes de hoje

windows.ui.nothingwassavedonthisdevice = nada foi salvo neste dispositivo.

windows.ui.nothingyet = nada ainda

windows.ui.nothingyetxec5a8da6 = nada ainda.

windows.ui.notonthiscomputer = não está neste computador

windows.ui.notreachingyourjournalrightnow = sem conectar ao seu diário agora

windows.ui.notreported = não informado

windows.ui.notyet = ainda não

windows.ui.nousagedataiseversentupdate = as buscas de atualização baixam arquivos de atualização assinados de updates.solstone.app e deixam registros comuns de servidor, como uma visita a qualquer site. nenhum dado de uso é enviado.

windows.ui.november = novembro

windows.ui.october = outubro

windows.ui.offline = offline

windows.ui.onlywhatthesolstoneappcantellisascreenshotcomesi = só entra o que o app solstone consegue reconhecer como captura de tela.

windows.ui.onthesitesyouallowthesolstoneextensiontakesinthe = nos sites que você permite, a extensão solstone recebe o texto da página e o layout aproximado, e tudo entra no seu diário.

windows.ui.onthisdevice = neste dispositivo

windows.ui.openfolder = abrir pasta

windows.ui.opennavigation = abrir navegação

windows.ui.opensettings = abrir configurações

windows.ui.opensoundsettings = abrir as configurações de som

windows.ui.openwindowssettings = abrir as configurações do windows

windows.ui.otherfilesinarg0staywheretheyare = os outros arquivos em { $arg0 } continuam onde estão.

windows.ui.pageaddresses = endereços de página

windows.ui.pageaddressesedgeandchrome = endereços de página (Edge e Chrome)

windows.ui.pairagain = parear de novo

windows.ui.pairedwith = pareado com { $value }

windows.ui.pairing = pareamento

windows.ui.pairingcancellednothingthispchaskept = pareamento cancelado. cole um link novo do seu diário quando quiser.

windows.ui.pairingdidntgothroughgeta = o pareamento não foi concluído. pegue um link de pareamento novo no seu diário e tente novamente.

windows.ui.pairinglinkfromyourjournal = link de pareamento do seu diário

windows.ui.pairthispctoyourjournalto = pareie este PC com o seu diário para abri-lo

windows.ui.pairtodelivertoyourjournal = pareie para entregar ao seu diário

windows.ui.pairwithyourjournalfirst = pareie primeiro com o seu diário

windows.ui.partvaultcantberead = não foi possível ler parte deste cofre. verifique as permissões das pastas dentro dele. o resto do cofre continua indo para o seu diário.

windows.ui.pausedlessthanaminuteleft = em pausa, falta menos de um minuto

windows.ui.pauseduntilyouresume = em pausa até você retomar

windows.ui.pausedwiththerestofthesolstone = em pausa com o resto do app solstone. pausar não retém o que já foi recebido.

windows.ui.pausedword = em pausa

windows.ui.pausedxa7a9dc5b = em pausa

windows.ui.pauseresume = pausar / retomar

windows.ui.pausesallsources = pausa todas as fontes.

windows.ui.placeholder = cole um link de pareamento do seu diário

windows.ui.placeholder2 = uma palavra-chave, ex.: banco

windows.ui.pressyourshortcut = pressione o seu atalho…

windows.ui.previewpaused = prévia em pausa

windows.ui.privacy = privacidade

windows.ui.privatewindows = janelas privadas

windows.ui.progresstext = passo { $stepnum } de { $totalsteps }

windows.ui.quitsolstone = encerrar o solstone

windows.ui.readytosetupword = pronto para configurar

windows.ui.recent = recentes

windows.ui.relaunchtoinstall = reabrir para instalar

windows.ui.remove = remover { $value }

windows.ui.removearg0 = remover { $arg0 }?

windows.ui.removex7e5608ab = remover

windows.ui.restartintake = reiniciar a recepção

windows.ui.retrying = { $value } tentando de novo

windows.ui.saveacopyofrecentlogs = salvar uma cópia dos registros recentes

windows.ui.savedonthisdevicearg0 = salvo neste dispositivo: { $arg0 }

windows.ui.savingonthisdevicearg0ofarg1 = salvando neste dispositivo: { $arg0 } de { $arg1 }

windows.ui.screen = tela

windows.ui.screenalsoaddstheappsyouuse = a tela também adiciona ao seu diário os apps que você usa, com títulos de janela e endereços de página. você pode desativar isso nas configurações.

windows.ui.screenarg0computersoundarg1micarg2desktopactivit = tela: { $arg0 } · som do computador: { $arg1 } · microfone: { $arg2 } · atividade da área de trabalho: { $arg3 }

windows.ui.screenpreview = prévia da tela

windows.ui.screenshots = capturas de tela

windows.ui.screenshotsalreadyinyourjournalarentbroughtinaga = capturas de tela que já estão no seu diário não são importadas de novo.

windows.ui.screenshotsyoutakewhileitspauseddontcomein = capturas de tela que você tira enquanto isto está em pausa não entram.

windows.ui.segmentsthathavenotreachedyourjournal = os segmentos que ainda não chegaram ao seu diário ficam neste PC até o seu diário confirmar o recebimento, ou até você escolher excluir um item retido nos detalhes técnicos.

windows.ui.selecteddevice = dispositivo selecionado

windows.ui.sendingtoyourjournal = enviando para o seu diário.

windows.ui.sendingword = enviando

windows.ui.september = setembro

windows.ui.set = definir

windows.ui.settingupword = configurando

windows.ui.setupconnectionchanged = a conexão mudou durante a configuração. comece de novo a partir do seu diário.

windows.ui.setupisbusytryagainina = a configuração inicial está ocupada. tente novamente daqui a pouco.

windows.ui.setupprogresscouldnotbesaved = não foi possível salvar o andamento da configuração inicial neste PC. verifique o espaço livre e tente novamente.

windows.ui.setupsequenceisunavailableinthisbuild = a configuração inicial guiada não está disponível nesta versão do app solstone. conecte a partir do seu diário.

windows.ui.setupunavailable = a configuração inicial não está disponível agora. reinicie o app solstone e tente novamente.

windows.ui.sharesoundfromthiscomputer = compartilhar o som deste PC

windows.ui.shareyourscreen = compartilhar a sua tela

windows.ui.shortcut = atalho

windows.ui.shortcutsetbutturnedoff = atalho definido, mas desativado

windows.ui.skip = pular

windows.ui.sofar = até agora

windows.ui.solstoneappcantreadvault = o app solstone não consegue ler este cofre. verifique se a pasta dele está lá e se a unidade em que ela fica está conectada. nada muda no seu diário enquanto ele está fora de alcance.

windows.ui.solstoneappcouldntsaveits = o app solstone não conseguiu salvar o ponto em que parou neste cofre. verifique se este computador tem espaço livre.

windows.ui.solstoneappdidntfindvault = o app solstone não encontrou um cofre neste computador. escolha a pasta dele.

windows.ui.solstoneapptakesnotesonevault = o app solstone recebe as notas de um cofre neste computador. todas vão para o seu diário, e depois cada uma quando muda. o seu cofre continua como está.

windows.ui.solstonearg0installsthenexttimethesolstoneappsta = o solstone { $arg0 } é instalado na próxima vez que o app solstone inicia, inclusive quando você entra no windows

windows.ui.solstoneisavailable = o solstone { $v } está disponível

windows.ui.solstoneisreadytoinstall = o solstone { $v } está pronto para instalar

windows.ui.solstonereadyinstall = o solstone está pronto para instalar

windows.ui.somenotescouldntgointo = algumas notas não puderam ir para o seu diário. o app solstone tenta de novo na próxima vez que iniciar.

windows.ui.somethingansweredpcatisnt = algo respondeu a este PC em { $value }, e não é o diário com o qual este PC está pareado. pode ser outro dispositivo usando esse endereço agora, ou o seu diário, se a identidade dele foi redefinida. se a marca em "o que respondeu" for a mesma que o seu diário mostra agora, pareie este PC de novo.

windows.ui.somethingansweredpcthroughrelayisn = algo respondeu a este PC pelo retransmissor, e não é o diário com o qual este PC está pareado. isto é menos certo do que uma conexão direta. se a marca em "o que respondeu" for a mesma que o seu diário mostra agora, pareie este PC de novo; se não for, não pareie com ele.

windows.ui.somethingotherthanyourjournalansweredcompare = algo respondeu no lugar do seu diário

windows.ui.somethingyouwereaddingdidntfinishsavingadditagai = algo que você estava adicionando não terminou de salvar. adicione de novo.

windows.ui.sourcesetupisunfinished = termine de configurar as suas fontes e tente novamente.

windows.ui.startfromtoday = começar a partir de hoje

windows.ui.state = estado

windows.ui.status = estado

windows.ui.storage = armazenamento

windows.ui.storagelocation = local de armazenamento

windows.ui.storeappsallappsfromthemicrosoft = apps da loja (todos). os apps da Microsoft Store compartilham uma entrada, então, ao deixar essa entrada de fora, todos eles ficam de fora

windows.ui.storedlocally = salvo neste dispositivo: { $value }

windows.ui.storedonthispc = armazenado neste PC

windows.ui.sync = sincronização

windows.ui.syncingtoyourjournal = sincronizando com o seu diário…

windows.ui.takeoutphotos.action.addmissingparts = adicionar as partes que faltam…

windows.ui.takeoutphotos.action.addmoreparts = adicionar mais partes…

windows.ui.takeoutphotos.action.cancel = cancelar

windows.ui.takeoutphotos.action.cancelimport = cancelar a importação

windows.ui.takeoutphotos.action.cancelscan = cancelar a análise

windows.ui.takeoutphotos.action.chooseanotherfolder = escolher outra pasta…

windows.ui.takeoutphotos.action.choosearchives = escolher as partes do arquivo compactado…

windows.ui.takeoutphotos.action.chooseexporttoresume = escolher a exportação para retomar…

windows.ui.takeoutphotos.action.choosefolder = escolher a pasta descompactada…

windows.ui.takeoutphotos.action.close = fechar

windows.ui.takeoutphotos.action.dismiss = dispensar

windows.ui.takeoutphotos.action.done = concluído

windows.ui.takeoutphotos.action.locateexport = localizar a exportação…

windows.ui.takeoutphotos.action.openreview = revisar no seu diário

windows.ui.takeoutphotos.action.remove = remover

windows.ui.takeoutphotos.action.removea11y = remover { $name } da seleção

windows.ui.takeoutphotos.action.rescantoresume = analisar de novo para retomar

windows.ui.takeoutphotos.action.scanagain = analisar de novo

windows.ui.takeoutphotos.action.scanexport = analisar a exportação

windows.ui.takeoutphotos.action.startfreshscan = começar uma análise nova

windows.ui.takeoutphotos.action.stophere = parar aqui

windows.ui.takeoutphotos.action.tryagain = tentar novamente

windows.ui.takeoutphotos.action.viewinjournal = ver no seu diário

windows.ui.takeoutphotos.availability.featuredisabled = a análise de fotos do Google Takeout ainda não está pronta nesta versão. a sua exportação continua onde está e não é copiada.

windows.ui.takeoutphotos.availability.markunconfirmed = confirme a marca do seu diário antes de analisar uma exportação do Google Takeout. nada vai para o seu diário até você confirmar.

windows.ui.takeoutphotos.availability.offline = seu diário não está acessível agora. o app solstone precisa do seu diário para escolher quais fotos memoráveis importar. tente novamente quando houver conexão.

windows.ui.takeoutphotos.availability.serviceunavailable = a análise de fotos do Google Takeout não está disponível agora. a sua exportação continua onde está e não é copiada.

windows.ui.takeoutphotos.availability.unpaired = conecte um diário para importar fotos do Google Takeout. o seu diário escolhe quais fotos memoráveis vão entrar.

windows.ui.takeoutphotos.cancelconfirm.heading = parar de importar as fotos?

windows.ui.takeoutphotos.cancelconfirm.keepgoing = continuar

windows.ui.takeoutphotos.cancelconfirm.matched = { $count ->
    [one] { $display } foto já correspondeu a uma foto no seu diário e continua ligada.
    [many] { $display } de fotos já corresponderam a fotos no seu diário e continuam ligadas.
   *[other] { $display } fotos já corresponderam a fotos no seu diário e continuam ligadas.
}

windows.ui.takeoutphotos.cancelconfirm.received = { $count ->
    [one] { $display } foto já chegou ao seu diário e permanece lá; você pode revisar esta importação ou excluir fotos individuais no seu diário.
    [many] { $display } de fotos já chegaram ao seu diário e permanecem lá; você pode revisar esta importação ou excluir fotos individuais no seu diário.
   *[other] { $display } fotos já chegaram ao seu diário e permanecem lá; você pode revisar esta importação ou excluir fotos individuais no seu diário.
}

windows.ui.takeoutphotos.cancelconfirm.remaining = { $count ->
    [one] { $display } foto restante não será importada.
    [many] { $display } de fotos restantes não serão importadas.
   *[other] { $display } fotos restantes não serão importadas.
}

windows.ui.takeoutphotos.cancelconfirm.stop = parar de importar as fotos

windows.ui.takeoutphotos.cancelconfirm.untouched = a sua exportação continua intacta.

windows.ui.takeoutphotos.cancelled.bodynone = nada foi adicionado ao seu diário. a sua exportação continua onde está.

windows.ui.takeoutphotos.cancelled.heading = importação cancelada

windows.ui.takeoutphotos.cancelled.nomore = não vão entrar mais fotos. a sua exportação continua onde está.

windows.ui.takeoutphotos.cancelled.received = { $count ->
    [one] { $display } foto que já chegou continua no seu diário.
    [many] { $display } de fotos que já chegaram continuam no seu diário.
   *[other] { $display } fotos que já chegaram continuam no seu diário.
}

windows.ui.takeoutphotos.cancelled.stoppedheading = importação interrompida

windows.ui.takeoutphotos.completed.availability = { $count ->
    [one] se o seu diário a guardar, ela aparece no dia dela depois que o seu diário a descrever.
    [many] as fotos que o seu diário guardar aparecem nos dias delas depois que o seu diário as descrever.
   *[other] as fotos que o seu diário guardar aparecem nos dias delas depois que o seu diário as descrever.
}

windows.ui.takeoutphotos.completed.localdups = { $count ->
    [one] { $display } cópia duplicada dentro desta exportação foi consolidada neste computador.
    [many] { $display } de cópias duplicadas dentro desta exportação foram consolidadas neste computador.
   *[other] { $display } cópias duplicadas dentro desta exportação foram consolidadas neste computador.
}

windows.ui.takeoutphotos.completed.maincopyplain = a sua exportação continua onde está, como a sua cópia principal.

windows.ui.takeoutphotos.completed.maincopyreceived = a sua exportação continua onde está, como a sua cópia principal. você pode revisar esta importação ou excluir fotos individuais no seu diário.

windows.ui.takeoutphotos.completed.matched.allbody = { $count ->
    [one] a { $display } foto escolhida correspondeu a uma foto que já está no seu diário e foi ligada sem adicionar outra cópia.
    [many] todas as { $display } de fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
   *[other] todas as { $display } fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
}

windows.ui.takeoutphotos.completed.matched.heading = fotos do Google Takeout com correspondência

windows.ui.takeoutphotos.completed.matched.partialbody = { $count ->
    [one] { $display } foto escolhida correspondeu a uma foto que já está no seu diário e foi ligada sem adicionar outra cópia.
    [many] { $display } de fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
   *[other] { $display } fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
}

windows.ui.takeoutphotos.completed.otherleftout = { $count ->
    [one] { $display } outra foto escolhida já tinha ficado de fora no seu diário e continuou de fora.
    [many] { $display } de outras fotos escolhidas já tinham ficado de fora no seu diário e continuaram de fora.
   *[other] { $display } outras fotos escolhidas já tinham ficado de fora no seu diário e continuaram de fora.
}

windows.ui.takeoutphotos.completed.othermatched = { $count ->
    [one] { $display } outra foto escolhida correspondeu a uma foto que já está no seu diário e foi ligada sem adicionar outra cópia.
    [many] { $display } de outras fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
   *[other] { $display } outras fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
}

windows.ui.takeoutphotos.completed.othersuppressed = { $count ->
    [one] { $display } outra foto escolhida já tinha sido removida do seu diário e continuou de fora.
    [many] { $display } de outras fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
   *[other] { $display } outras fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
}

windows.ui.takeoutphotos.completed.received.heading = fotos do Google Takeout recebidas

windows.ui.takeoutphotos.completed.received.plain = { $count ->
    [one] { $display } foto chegou ao seu diário.
    [many] { $display } de fotos chegaram ao seu diário.
   *[other] { $display } fotos chegaram ao seu diário.
}

windows.ui.takeoutphotos.completed.received.single = { $count ->
    [one] { $display } foto chegou ao seu diário ({ $date }).
    [many] { $display } de fotos chegaram ao seu diário ({ $date }).
   *[other] { $display } fotos chegaram ao seu diário ({ $date }).
}

windows.ui.takeoutphotos.completed.received.span = { $display } fotos chegaram ao seu diário ({ $earliest } a { $latest }).

windows.ui.takeoutphotos.completed.stayedout.allleftout = { $count ->
    [one] a { $display } foto escolhida já tinha ficado de fora no seu diário e continuou de fora.
    [many] todas as { $display } de fotos escolhidas já tinham ficado de fora no seu diário e continuaram de fora.
   *[other] todas as { $display } fotos escolhidas já tinham ficado de fora no seu diário e continuaram de fora.
}

windows.ui.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
    [one] a { $display } foto escolhida já tinha sido removida do seu diário e continuou de fora.
    [many] todas as { $display } de fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
   *[other] todas as { $display } fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
}

windows.ui.takeoutphotos.completed.stayedout.heading = nenhuma foto nova adicionada

windows.ui.takeoutphotos.destination = destino

windows.ui.takeoutphotos.details.leftoutreceipt = { $count ->
    [one] { $display } já tinha ficado de fora no seu diário (continuou de fora)
    [many] { $display } já tinham ficado de fora no seu diário (continuaram de fora)
   *[other] { $display } já tinham ficado de fora no seu diário (continuaram de fora)
}

windows.ui.takeoutphotos.details.linked = { $count ->
    [one] { $display } já tinha correspondência no seu diário (ligada)
    [many] { $display } já tinham correspondência no seu diário (ligadas)
   *[other] { $display } já tinham correspondência no seu diário (ligadas)
}

windows.ui.takeoutphotos.details.localdups = { $count ->
    [one] { $display } cópia duplicada consolidada na exportação
    [many] { $display } de cópias duplicadas consolidadas na exportação
   *[other] { $display } cópias duplicadas consolidadas na exportação
}

windows.ui.takeoutphotos.details.otherleftout = { $count ->
    [one] { $display } outro item que ficou de fora
    [many] { $display } de outros itens que ficaram de fora
   *[other] { $display } outros itens que ficaram de fora
}

windows.ui.takeoutphotos.details.summary = detalhes da importação

windows.ui.takeoutphotos.details.suppressed = { $count ->
    [one] { $display } já tinha sido removida do seu diário (continuou de fora)
    [many] { $display } já tinham sido removidas do seu diário (continuaram de fora)
   *[other] { $display } já tinham sido removidas do seu diário (continuaram de fora)
}

windows.ui.takeoutphotos.details.unreadable = { $count ->
    [one] { $display } item ilegível ignorado
    [many] { $display } de itens ilegíveis ignorados
   *[other] { $display } itens ilegíveis ignorados
}

windows.ui.takeoutphotos.details.unsupported = { $count ->
    [one] { $display } foto em formato não aceito ignorada
    [many] { $display } de fotos em formatos não aceitos ignoradas
   *[other] { $display } fotos em formatos não aceitos ignoradas
}

windows.ui.takeoutphotos.discovery.a11y.scanphotos = revisar e analisar fotos de { $name }

windows.ui.takeoutphotos.discovery.action.scanphotos = analisar fotos…

windows.ui.takeoutphotos.discovery.guarantee = a análise é feita no próprio lugar. o arquivo compactado inteiro não é copiado, só entram as fotos memoráveis, e a sua exportação continua sendo a cópia principal.

windows.ui.takeoutphotos.discovery.kindphotos = possível exportação do Google Fotos

windows.ui.takeoutphotos.discovery.kindphotosmixedexport = possível exportação do Google Fotos · exportação mista

windows.ui.takeoutphotos.discovery.kindphotosmixedzip = possível exportação do Google Fotos · ZIP misto

windows.ui.takeoutphotos.discovery.mixedcaveat = os outros produtos do Google Takeout nesta exportação não são importados aqui. para importar outro produto aceito do Google Takeout, peça uma exportação separada sem o Google Fotos.

windows.ui.takeoutphotos.discovery.reasonphotos = a lista do ZIP corresponde ao Google Fotos.

windows.ui.takeoutphotos.discovery.reasonphotosgroup = { $count ->
    [one] a lista do ZIP corresponde ao Google Fotos em { $display } parte.
    [many] as listas dos ZIPs correspondem ao Google Fotos em { $display } de partes.
   *[other] as listas dos ZIPs correspondem ao Google Fotos em { $display } partes.
}

windows.ui.takeoutphotos.empty.noeligible.body = o app solstone não encontrou fotos JPEG ou PNG elegíveis para verificar nesta exportação. a sua exportação continua intacta.

windows.ui.takeoutphotos.empty.noeligible.heading = nenhuma foto elegível para verificar

windows.ui.takeoutphotos.empty.nomemorable.body = { $count ->
    [one] nenhuma foto memorável saiu da { $display } foto verificada. a sua exportação continua intacta.
    [many] nenhuma foto memorável saiu das { $display } de fotos verificadas. a sua exportação continua intacta.
   *[other] nenhuma foto memorável saiu das { $display } fotos verificadas. a sua exportação continua intacta.
}

windows.ui.takeoutphotos.empty.nomemorable.heading = nenhuma foto memorável para importar

windows.ui.takeoutphotos.empty.nophotos.body = o app solstone não encontrou arquivos de foto para verificar nesta exportação. a sua exportação continua intacta.

windows.ui.takeoutphotos.empty.nophotos.heading = nenhuma foto encontrada para verificar

windows.ui.takeoutphotos.failed.archive.body = uma ou mais partes do arquivo compactado parecem danificadas ou incompletas. baixe de novo a parte afetada ou peça uma exportação nova do Google Takeout e tente novamente. nada foi copiado.

windows.ui.takeoutphotos.failed.archive.bodypartial = uma ou mais partes do arquivo compactado parecem danificadas ou incompletas. baixe de novo a parte afetada ou peça ao Google Takeout uma exportação nova e analise de novo para importar as fotos restantes. a sua exportação continua onde está.

windows.ui.takeoutphotos.failed.archive.heading = não foi possível ler este arquivo compactado

windows.ui.takeoutphotos.failed.encrypted.body = o app solstone não consegue analisar um arquivo compactado protegido por senha. descompacte primeiro e escolha a pasta. nada foi copiado.

windows.ui.takeoutphotos.failed.encrypted.heading = não foi possível ler o arquivo compactado criptografado

windows.ui.takeoutphotos.failed.folder.body = o app solstone não conseguiu terminar de ler esta pasta. verifique se ela tem arquivos locais legíveis, sem atalhos, aliases ou espaços reservados somente na nuvem, e tente novamente. nada foi copiado.

windows.ui.takeoutphotos.failed.folder.bodypartial = o app solstone não conseguiu terminar de ler esta pasta. verifique se ela contém arquivos locais legíveis, sem atalhos, aliases ou espaços reservados somente na nuvem, e analise de novo para importar as fotos restantes. a sua exportação continua onde está.

windows.ui.takeoutphotos.failed.folder.heading = não foi possível ler esta pasta de exportação

windows.ui.takeoutphotos.failed.generic.body = algo deu errado antes de a importação terminar. a sua exportação continua onde está e não é copiada.

windows.ui.takeoutphotos.failed.generic.bodypartial = algo deu errado antes de a importação terminar. a sua exportação continua onde está.

windows.ui.takeoutphotos.failed.generic.heading = não foi possível concluir a importação de fotos do Google Takeout

windows.ui.takeoutphotos.failed.limit.body = esta exportação tem mais arquivos ou dados do que uma única importação no próprio lugar consegue conter. peça ao Google Takeout uma exportação completa mais específica, em vez de deixar de fora as partes numeradas. nada foi copiado.

windows.ui.takeoutphotos.failed.limit.bodypartial = esta exportação passou do limite de uma única importação no próprio lugar. peça ao Google Takeout uma exportação completa mais específica, em vez de deixar de fora as partes numeradas. a sua exportação continua onde está.

windows.ui.takeoutphotos.failed.limit.heading = exportação grande demais para importar de uma vez

windows.ui.takeoutphotos.failed.limittgz.body = esta exportação TGZ passou do limite de uma importação de TGZ. descompacte-a primeiro e escolha a pasta, ou peça ao Google Takeout um ZIP ou uma exportação completa mais específica. nada foi copiado.

windows.ui.takeoutphotos.failed.limittgz.bodypartial = esta exportação TGZ passou do limite de uma importação de TGZ. descompacte-a primeiro e escolha a pasta, ou peça ao Google Takeout um ZIP ou uma exportação completa mais específica para importar as fotos restantes. a sua exportação continua onde está.

windows.ui.takeoutphotos.failed.limittgz.heading = exportação grande demais para uma importação TGZ

windows.ui.takeoutphotos.failed.space.body = libere espaço onde o seu diário fica e comece de novo. a sua exportação continua onde está.

windows.ui.takeoutphotos.failed.space.bodypartial = libere espaço onde o seu diário fica e analise de novo a sua exportação sem alterações para importar o restante. a sua exportação continua onde está.

windows.ui.takeoutphotos.failed.space.heading = não há espaço suficiente para o seu diário

windows.ui.takeoutphotos.heading = fotos do Google Takeout

windows.ui.takeoutphotos.how.b1 = o app solstone lê localmente as datas das fotos, os lugares, os favoritos e se um item é uma captura de tela, é compartilhado ou está na lixeira, a partir das suas partes ZIP ou TGZ ou de uma pasta de exportação descompactada.

windows.ui.takeoutphotos.how.b2 = o seu diário escolhe quais fotos memoráveis pertencem aos seus dias só a partir desses detalhes; caminhos de arquivo, nomes de arquivo, nomes de álbuns e listas de pessoas ficam neste PC.

windows.ui.takeoutphotos.how.b3 = nenhuma imagem de foto vai para o seu diário até você confirmar, e então só entram cópias pequenas das fotos escolhidas.

windows.ui.takeoutphotos.how.b4 = fotos compartilhadas ficam de fora, a menos que você as tenha marcado como favoritas.

windows.ui.takeoutphotos.how.b5 = esta versão lê fotos JPEG e PNG; os vídeos são ignorados, e outros formatos de foto, como HEIC, são ignorados e contados.

windows.ui.takeoutphotos.how.b6 = arquivos compactados TGZ precisam de uma segunda leitura local das fotos escolhidas depois que você confirma.

windows.ui.takeoutphotos.how.b7 = espaços reservados somente na nuvem não são baixados, e isto nunca entra numa conta do Google nem continua verificando a sua exportação por conta própria.

windows.ui.takeoutphotos.how.trigger = como a análise funciona

windows.ui.takeoutphotos.interrupted.changedheading = em pausa · a exportação mudou

windows.ui.takeoutphotos.interrupted.changedscanbody = como a exportação mudou durante a análise, comece uma análise nova. nada foi para o seu diário.

windows.ui.takeoutphotos.interrupted.changedtransferbody = como a exportação mudou desde a análise, comece uma análise nova para importar as fotos restantes.

windows.ui.takeoutphotos.interrupted.errorbodyinplace = algo interrompeu esta importação antes de ela terminar. analise de novo a sua exportação sem alterações e confirme de novo para importar as fotos restantes.

windows.ui.takeoutphotos.interrupted.errorbodyrechoose = algo interrompeu esta importação antes de ela terminar. escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação das fotos restantes.

windows.ui.takeoutphotos.interrupted.journalerror.title = a importação precisa de atenção

windows.ui.takeoutphotos.interrupted.missingbody = reconecte a unidade ou localize a exportação sem alterações para analisar de novo e terminar de importar o restante.

windows.ui.takeoutphotos.interrupted.missingheading = não foi possível retomar · exportação não encontrada

windows.ui.takeoutphotos.interrupted.offlineautobody = retoma automaticamente se o seu diário reconectar antes de esta execução expirar; caso contrário, você pode analisar de novo a sua exportação sem alterações para terminar.

windows.ui.takeoutphotos.interrupted.offlineautoheading = em pausa · aguardando o seu diário

windows.ui.takeoutphotos.interrupted.offlinemanualheading = em pausa · diário inacessível

windows.ui.takeoutphotos.interrupted.offlinemanualinplacebody = não foi possível conectar ao seu diário. quando ele reconectar, analise de novo a sua exportação sem alterações e confirme de novo para importar as fotos restantes.

windows.ui.takeoutphotos.interrupted.offlinemanualrechoosebody = não foi possível conectar ao seu diário. quando ele reconectar, escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação das fotos restantes.

windows.ui.takeoutphotos.interrupted.restartbodyinplace = { $count ->
    [one] ainda falta importar { $display } foto. analise de novo a sua exportação sem alterações e confirme de novo para importá-la.
    [many] ainda falta importar { $display } de fotos. analise de novo a sua exportação sem alterações e confirme de novo para importar o restante.
   *[other] ainda falta importar { $display } fotos. analise de novo a sua exportação sem alterações e confirme de novo para importar o restante.
}

windows.ui.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
    [one] ainda falta importar { $display } foto. escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação dela.
    [many] ainda falta importar { $display } de fotos. escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação do restante.
   *[other] ainda falta importar { $display } fotos. escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação do restante.
}

windows.ui.takeoutphotos.interrupted.restartbodyunknown = a sua importação anterior não terminou. escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação das fotos restantes.

windows.ui.takeoutphotos.interrupted.restartheadingcounts = { $count ->
    [one] importação em pausa em { $doneDisplay } de { $totalDisplay } foto escolhida
    [many] importação em pausa em { $doneDisplay } de { $totalDisplay } de fotos escolhidas
   *[other] importação em pausa em { $doneDisplay } de { $totalDisplay } fotos escolhidas
}

windows.ui.takeoutphotos.interrupted.restartheadingplain = importação em pausa

windows.ui.takeoutphotos.interrupted.scanbody = nada foi para o seu diário. a sua exportação continua onde está.

windows.ui.takeoutphotos.interrupted.scanheading = a análise não terminou

windows.ui.takeoutphotos.issue.cloud.body = o app solstone não abre espaços reservados somente na nuvem, para não disparar downloads. baixe a exportação completa localmente primeiro e escolha de novo.

windows.ui.takeoutphotos.issue.cloud.heading = { $count ->
    [one] { $display } arquivo não está baixado neste PC
    [many] { $display } de arquivos não estão baixados neste PC
   *[other] { $display } arquivos não estão baixados neste PC
}

windows.ui.takeoutphotos.issue.gap.bodyplural = o Google Takeout pode pôr uma foto numa parte e o arquivo de data dela em outra. adicione as partes { $missing } antes da análise, para as fotos corresponderem aos arquivos de data entre as partes.

windows.ui.takeoutphotos.issue.gap.bodysingular = o Google Takeout pode pôr uma foto numa parte e o arquivo de data dela em outra. adicione a parte { $missing } antes da análise, para as fotos corresponderem aos arquivos de data entre as partes.

windows.ui.takeoutphotos.issue.gap.headingplural = faltam as partes { $missing }

windows.ui.takeoutphotos.issue.gap.headingsingular = falta a parte { $missing }

windows.ui.takeoutphotos.issue.location.body = escolha arquivos ou uma pasta numa unidade local, não um atalho, um alias ou uma pasta de rede. nada foi copiado.

windows.ui.takeoutphotos.issue.location.heading = local de exportação não aceito

windows.ui.takeoutphotos.issue.mixed.body = escolha partes ZIP ou TGZ distintas e numeradas de uma única exportação do Google Takeout.

windows.ui.takeoutphotos.issue.mixed.heading = estas partes não podem ser analisadas juntas

windows.ui.takeoutphotos.issue.notphotos.body = o app solstone não encontrou uma exportação do Google Fotos no que você escolheu. os seus arquivos continuam intactos.

windows.ui.takeoutphotos.issue.notphotos.bodysuggested = isto parece { $kind }, e não o Google Fotos. escolha isto com "escolher arquivos…".

windows.ui.takeoutphotos.issue.notphotos.heading = nenhuma exportação do Google Fotos encontrada aqui

windows.ui.takeoutphotos.issue.pickerlimit.body = você pode escolher até 128 partes do arquivo compactado por vez, então esta seleção foi limpa, inclusive as partes escolhidas antes. escolha todas as partes de novo, em lotes de até 128, usando "adicionar mais partes…" antes de começar uma única análise. este limite não significa que você precise de uma exportação nova, e as importações anteriores e qualquer importação em pausa permanecem intactas.

windows.ui.takeoutphotos.issue.pickerlimit.heading = partes demais do arquivo compactado escolhidas de uma vez

windows.ui.takeoutphotos.issue.unreadable.body = o app solstone não conseguiu abrir esta exportação local. verifique se os arquivos estão legíveis numa unidade local e tente novamente. nada foi copiado.

windows.ui.takeoutphotos.issue.unreadable.heading = não foi possível ler o que você escolheu

windows.ui.takeoutphotos.picker.helper = selecione todas as partes ZIP ou TGZ de uma exportação, ou escolha uma pasta descompactada do Google Takeout.

windows.ui.takeoutphotos.preparing.archives = { $count ->
    [one] { $display } parte do arquivo compactado selecionada ({ $size })
    [many] { $display } de partes do arquivo compactado selecionadas ({ $size })
   *[other] { $display } partes do arquivo compactado selecionadas ({ $size })
}

windows.ui.takeoutphotos.preparing.folder = pasta de exportação descompactada: { $folder }

windows.ui.takeoutphotos.preparing.tgznote = as partes TGZ são lidas de uma vez, então a análise e a importação das fotos escolhidas leem o arquivo compactado uma vez cada, localmente.

windows.ui.takeoutphotos.preparing.unknowntotal = { $count ->
    [one] a parte { $parts } está selecionada. o Google Takeout não diz quantas partes há numa exportação, então adicione as partes restantes antes de analisar.
    [many] as partes { $parts } estão selecionadas. o Google Takeout não diz quantas partes há numa exportação, então adicione as partes restantes antes de analisar.
   *[other] as partes { $parts } estão selecionadas. o Google Takeout não diz quantas partes há numa exportação, então adicione as partes restantes antes de analisar.
}

windows.ui.takeoutphotos.prescan.disclosure = a sua exportação continua exatamente onde está e segue como a sua cópia principal. o app solstone nunca copia o arquivo compactado inteiro, e só as fotos memoráveis entram, como cópias pequenas. uma exportação grande pode demorar para ser lida localmente.

windows.ui.takeoutphotos.recap.leftout = { $count ->
    [one] { $display } foto escolhida já tinha ficado de fora no seu diário e continuou de fora.
    [many] { $display } de fotos escolhidas já tinham ficado de fora no seu diário e continuaram de fora.
   *[other] { $display } fotos escolhidas já tinham ficado de fora no seu diário e continuaram de fora.
}

windows.ui.takeoutphotos.recap.matched = { $count ->
    [one] { $display } foto escolhida correspondeu a uma foto que já está no seu diário e continua ligada.
    [many] { $display } de fotos escolhidas corresponderam a fotos que já estão no seu diário e continuam ligadas.
   *[other] { $display } fotos escolhidas corresponderam a fotos que já estão no seu diário e continuam ligadas.
}

windows.ui.takeoutphotos.recap.none = nenhuma foto nova chegou ainda.

windows.ui.takeoutphotos.recap.received = { $count ->
    [one] { $display } foto já chegou ao seu diário e continua lá.
    [many] { $display } de fotos já chegaram ao seu diário e continuam lá.
   *[other] { $display } fotos já chegaram ao seu diário e continuam lá.
}

windows.ui.takeoutphotos.recap.suppressed = { $count ->
    [one] { $display } foto escolhida já tinha sido removida do seu diário e continuou de fora.
    [many] { $display } de fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
   *[other] { $display } fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
}

windows.ui.takeoutphotos.review.body = a análise terminou. revise as fotos escolhidas, o intervalo de datas e os detalhes no seu diário antes de qualquer coisa entrar. a sua exportação continua onde está.

windows.ui.takeoutphotos.review.bodyresuming = a nova análise da sua exportação sem alterações terminou. confirme no seu diário para importar as fotos restantes. a sua exportação continua onde está.

windows.ui.takeoutphotos.review.heading = pronto para revisar no seu diário

windows.ui.takeoutphotos.review.headingresuming = pronto para confirmar no seu diário

windows.ui.takeoutphotos.scan.localdetail = lendo os detalhes das fotos e comparando as datas localmente. nenhuma foto importada ainda.

windows.ui.takeoutphotos.scan.localheading = analisando a sua exportação no próprio lugar…

windows.ui.takeoutphotos.scan.partcounter = parte { $done } de { $total }

windows.ui.takeoutphotos.scan.photoschecked = { $count ->
    [one] { $display } foto verificada
    [many] { $display } de fotos verificadas
   *[other] { $display } fotos verificadas
}

windows.ui.takeoutphotos.scan.photosfound = { $count ->
    [one] { $display } foto encontrada
    [many] { $display } de fotos encontradas
   *[other] { $display } fotos encontradas
}

windows.ui.takeoutphotos.scan.selectingdetail = o seu diário está escolhendo quais fotos pertencem aos seus dias a partir desses detalhes. nenhuma foto importada ainda.

windows.ui.takeoutphotos.scan.selectingheading = escolhendo fotos memoráveis com o seu diário…

windows.ui.takeoutphotos.scan.unreadableskipped = { $count ->
    [one] { $display } item ilegível ignorado
    [many] { $display } de itens ilegíveis ignorados
   *[other] { $display } itens ilegíveis ignorados
}

windows.ui.takeoutphotos.scan.unsupportedskipped = { $count ->
    [one] { $display } foto em formato não aceito ignorada
    [many] { $display } de fotos em formatos não aceitos ignoradas
   *[other] { $display } fotos em formatos não aceitos ignoradas
}

windows.ui.takeoutphotos.tile.attention = fotos do Google Takeout · abra importar para ver o motivo

windows.ui.takeoutphotos.tile.paused = fotos do Google Takeout

windows.ui.takeoutphotos.tile.review = revisar fotos do Google Takeout

windows.ui.takeoutphotos.tile.scanning = fotos do Google Takeout

windows.ui.takeoutphotos.tile.scanningword = analisando

windows.ui.takeoutphotos.tile.sending = { $count ->
    [one] { $doneDisplay } de { $totalDisplay } foto do Google Takeout
    [many] { $doneDisplay } de { $totalDisplay } de fotos do Google Takeout
   *[other] { $doneDisplay } de { $totalDisplay } fotos do Google Takeout
}

windows.ui.takeoutphotos.transfer.arrived = { $count ->
    [one] { $display } foto chegou ao seu diário.
    [many] { $display } de fotos chegaram ao seu diário.
   *[other] { $display } fotos chegaram ao seu diário.
}

windows.ui.takeoutphotos.transfer.availability = as fotos que o seu diário guardar aparecem nos dias delas depois que o seu diário as descrever.

windows.ui.takeoutphotos.transfer.heading = importando as fotos escolhidas…

windows.ui.takeoutphotos.transfer.linked = { $count ->
    [one] { $display } foto correspondeu a uma foto que já está no seu diário e foi ligada sem adicionar outra cópia.
    [many] { $display } de fotos corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
   *[other] { $display } fotos corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
}

windows.ui.takeoutphotos.transfer.progressarrived = { $count ->
    [one] { $doneDisplay } de { $totalDisplay } foto chegou ao seu diário
    [many] { $doneDisplay } de { $totalDisplay } de fotos chegaram ao seu diário
   *[other] { $doneDisplay } de { $totalDisplay } fotos chegaram ao seu diário
}

windows.ui.takeoutphotos.transfer.progressfinished = { $count ->
    [one] { $doneDisplay } de { $totalDisplay } foto escolhida concluída
    [many] { $doneDisplay } de { $totalDisplay } de fotos escolhidas concluídas
   *[other] { $doneDisplay } de { $totalDisplay } fotos escolhidas concluídas
}

windows.ui.takeoutphotos.transfer.tgznote = lendo localmente as fotos escolhidas do seu arquivo compactado TGZ.

windows.ui.takeoutphotos.transfer.unreadableskipped = { $count ->
    [one] { $display } item ilegível foi ignorado durante a análise.
    [many] { $display } de itens ilegíveis foram ignorados durante a análise.
   *[other] { $display } itens ilegíveis foram ignorados durante a análise.
}

windows.ui.takeoutphotos.transfer.unsupportedskipped = { $count ->
    [one] { $display } foto em formato não aceito foi ignorada durante a análise.
    [many] { $display } de fotos em formatos não aceitos foram ignoradas durante a análise.
   *[other] { $display } fotos em formatos não aceitos foram ignoradas durante a análise.
}

windows.ui.takeoutphotos.unsupported.body = o seu diário precisa de uma atualização para escolher fotos de uma análise do Google Takeout no próprio lugar. a sua exportação continua onde está e não é copiada.

windows.ui.takeoutphotos.unsupported.heading = atualize o seu diário para importar fotos do Google Takeout

windows.ui.text = { $name }. { $value2 }

windows.ui.text3 = { $name }, { $name2 } · { $value3 } { $value4 }

windows.ui.text6 = { $status }: { $reason }

windows.ui.textcontent = chegou outro link de pareamento: use ou dispense.

windows.ui.textcontent2 = pareando…

windows.ui.textcontent4 = limpar atalho

windows.ui.textcontent5 = { $level }×

windows.ui.textfilestxt = arquivos de texto (*.txt)

windows.ui.thatcomboisinusebyanother = essa combinação está em uso por outro app. escolha outra.

windows.ui.thatdidnotfinish = isso não terminou

windows.ui.thatfolderisntobsidianvault = essa pasta não é um cofre do Obsidian, então nada foi enviado.

windows.ui.thatfoldersnamecant = o nome dessa pasta não pode ser o nome de um cofre no seu diário. renomeie a pasta e tente novamente.

windows.ui.thatpairinglinkisntonethe = esse link de pareamento não é um que o app solstone consiga ler. pegue um link de pareamento novo no seu diário e tente novamente.

windows.ui.thearg0folderisntonthispcanymore = a pasta { $arg0 } não está mais neste PC.

windows.ui.thecopyisalreadygonesothisonlyclearsitfromhere = a cópia já não está aqui, então isto só a tira daqui.

windows.ui.thecopyonthisdeviceismissing = a cópia neste dispositivo não foi encontrada

windows.ui.thedownloaddidnotfinish = { $leading }· o download não terminou

windows.ui.thelast30days = os últimos 30 dias

windows.ui.thelast6months = os últimos 6 meses

windows.ui.thelastcheckforupdatesfailed = { $leading }· a última busca de atualizações falhou

windows.ui.thelastyear = o último ano

windows.ui.thepairingwindowclosedgetanew = o tempo para parear acabou. pegue um link de pareamento novo no seu diário e tente novamente.

windows.ui.thereisntenoughroomonthisdevice = não há espaço suficiente neste dispositivo

windows.ui.theserulesareactivenowbutcouldn = estas regras estão ativas agora, mas não foi possível salvá-las, então podem não permanecer depois de reiniciar.

windows.ui.thesolstoneappusesonemicrophoneat = o app solstone usa um microfone por vez. defina qual, e o quanto aumentar.

windows.ui.thetopenabledmicrophoneisuseduse = vale o microfone ativado do topo. use ↑ ↓ para definir a ordem; o app solstone passa para o próximo se um estiver indisponível.

windows.ui.theupdatecouldntbeinstalled = { $leading }· não foi possível instalar a atualização

windows.ui.thisbuildcantupdateitself = esta versão não consegue se atualizar

windows.ui.thisconnectioncouldnotbesavedtry = não foi possível salvar esta conexão. tente novamente ou cole um link de pareamento do seu diário.

windows.ui.thisconnectioncouldnotfinishtryagain = esta conexão não terminou. tente novamente ou cole um link de pareamento novo do seu diário.

windows.ui.thisconnectioncouldnotfinishtryagain2 = esta conexão não terminou. tente novamente.

windows.ui.thiscouldntbereadadditagain = não foi possível ler isto. adicione de novo

windows.ui.thisdevicecantconvertthisphoto = este dispositivo não consegue converter esta foto

windows.ui.thisdevicecouldntopenitssaved = este PC não conseguiu abrir a conexão salva com o seu diário. o que aguarda envio continua aqui. pareie de novo para reconectar.

windows.ui.thisdeviceisnotpairedwithyourjournalimportswaith = este dispositivo não está pareado com o seu diário. as importações aguardam aqui até você conectar um diário.

windows.ui.thisdeviceisntonanetwork = este PC não está numa rede. o pareamento precisa conectar ao seu diário diretamente, então entre na mesma rede wi-fi do seu diário e tente novamente. tudo o que o app solstone recebeu está neste PC e sincroniza quando você reconectar.

windows.ui.thisjournallinkisntvalid = este link de diário não é válido.

windows.ui.thislinkcouldnotbedismissedtry = não foi possível dispensar este link. tente novamente.

windows.ui.thislinkcouldnotbeusedtry = não foi possível usar este link. tente novamente.

windows.ui.thislistappliestoactivitytoo = esta lista também vale para a atividade na tela

windows.ui.thisonlytakesamoment = isto leva só um instante

windows.ui.thispc = este PC

windows.ui.thispccantconnecttoyour = este PC não consegue conectar ao seu diário com o pareamento salvo. pegue um link de pareamento novo no seu diário e pareie de novo.

windows.ui.thispccouldntworkoutyour = este PC não conseguiu obter a marca do seu diário, então não há o que comparar. continue só se tiver certeza de que o link veio do seu diário.

windows.ui.thisreadsthewindowtitleandmatches = isto lê o título da janela e reconhece janelas privadas no Edge e no Firefox. isso foi verificado no Edge 153 e no Firefox 156, cada um em inglês; uma atualização do navegador ou outro idioma pode mudar um título, e então uma janela privada ali pode chegar ao seu diário. o Chrome 153 e o Brave 153 não mostram o modo privado no título, e os outros navegadores não são reconhecidos, então as janelas privadas deles chegam ao seu diário. para manter todas as janelas de um navegador fora do seu diário, adicione esse navegador à lista de apps que ficam de fora, abaixo.

windows.ui.thisremovesthecopyonthisdevicesoitwontreachyourj = isto remove a cópia neste dispositivo, então ela não chega ao seu diário.

windows.ui.thisremovesthecopyonthisdeviceyourjournalmaystil = isto remove a cópia neste dispositivo. o seu diário ainda pode importar a cópia que já tem.

windows.ui.thissetuplinkcouldnotbeused = não foi possível usar este link de configuração. volte ao seu diário para obter um link novo, ou cole um link de pareamento aqui.

windows.ui.thisstepcouldnotfinishtryagain = este passo não terminou. tente novamente.

windows.ui.thisstepcouldntfinishtryagain = este passo não terminou. tente novamente.

windows.ui.titlekeywords = palavras-chave do título

windows.ui.titlekeywordtoexclude = palavra-chave do título para deixar de fora

windows.ui.toolargebring = grande demais para importar

windows.ui.trynow = tentar agora

windows.ui.trynowarg0 = tentar agora, { $arg0 }

windows.ui.tryopeningthelinkagain = tente abrir o link de novo.

windows.ui.turningoffstopsbringingchangeswhat = desativar isto interrompe a importação de alterações. o que já está no seu diário continua lá, e o que aguarda continua neste computador até você ativar de novo.

windows.ui.turnitonanytime = ative quando quiser.

windows.ui.turnoff = desativar

windows.ui.turnon = ativar { $accessiblename }

windows.ui.unavailable = indisponível

windows.ui.unavailableword = indisponível

windows.ui.unknown = desconhecido

windows.ui.unknownjournals = diários desconhecidos

windows.ui.untiliresume = até eu retomar

windows.ui.usethislink = usar este link

windows.ui.usevault = usar este cofre

windows.ui.value15minutes = 15 minutos

windows.ui.value1hour = 1 hora

windows.ui.value30minutes = 30 minutos

windows.ui.vaults = cofres

windows.ui.vaultscomputer = cofres neste computador

windows.ui.vaultwithnamealreadyjournal = já há um cofre com este nome no seu diário

windows.ui.viewdetails = ver detalhes

windows.ui.waiting = aguardando

windows.ui.waitingforajournalupdateyourscreenshotswaitonthi = aguardando uma atualização do diário. as suas capturas de tela aguardam neste PC.

windows.ui.waitingforyouranswer = aguardando a sua resposta

windows.ui.waitingforyoutoconfirmyourjournalsmark = aguardando você confirmar a marca do seu diário

windows.ui.waitingjournalupdate = aguardando uma atualização do diário

windows.ui.waitingreachjournal = aguardando conectar ao seu diário

windows.ui.waitingtogotoyourjournal = aguardando envio ao seu diário

windows.ui.waitingtogotoyourjournalx5d789db5 = aguardando envio ao seu diário.

windows.ui.waitingtosync = aguardando sincronizar

windows.ui.waitingword = aguardando

windows.ui.whatanswered = o que respondeu

windows.ui.whatiswaiting = o que aguarda

windows.ui.whatsalreadyinyourjournalstayswhenyoupauseorturn = o que já está no seu diário continua lá quando você pausa ou desativa isto.

windows.ui.whatyousharestaysonthispc = o que você compartilha fica neste PC até ir para o seu diário, nos seus próprios dispositivos. o seu diário é sempre privado, só seu.

windows.ui.whatyouturnongoesintoyour = o que você ativa vai para o seu diário.

windows.ui.whilethisisonthesolstoneapptakesinsoundandallofi = enquanto isto está ativado, o app solstone recebe o som, e tudo isso vai para o seu diário.

windows.ui.whilethisisonthesolstoneapptakesinthescreenshots = enquanto isto está ativado, o app solstone recebe as capturas de tela que você faz neste PC, e o seu diário guarda cada uma no minuto em que você a fez.

windows.ui.whilethisisonthesolstoneapptakesinwhatsonyourscr = enquanto isto está ativado, o app solstone recebe o que está na sua tela, e tudo isso vai para o seu diário.

windows.ui.windowsfromtheseappsneverreachyour = janelas destes apps nunca chegam ao seu diário.

windows.ui.windowswhosetitlecontainsawordyou = janelas cujo título contém uma palavra que você escolhe nunca chegam ao seu diário.

windows.ui.withactivity = com atividade na tela

windows.ui.withcomputersound = com som do computador

windows.ui.yesterday = ontem

windows.ui.youcanturneachsourceonor = você pode ativar ou desativar cada fonte em fontes.

windows.ui.youchoosewhichsourcesareon = você escolhe quais fontes estão ativadas.

windows.ui.youllseehowmanyscreenshotstherearebeforeanycomei = você vê quantas capturas de tela há antes de qualquer uma entrar.

windows.ui.yourjournal = seu · diário

windows.ui.yourjournalcanttakethiskindoffile = o seu diário não aceita este tipo de arquivo

windows.ui.yourjournalcouldntacceptthis = o seu diário não conseguiu aceitar este item. verifique o seu diário, ou remova e tente importar de novo.

windows.ui.yourjournaldoesntsupportthismove = o seu diário ainda não aceita esta transferência. o que aguarda envio fica neste PC. atualize o seu diário e tente novamente.

windows.ui.yourjournalneedsanewlink = o seu diário precisa de um link novo

windows.ui.yourjournalnotsetupyet = o seu diário, ainda sem configurar

windows.ui.yourjournalopenedbutsetupprogresscould = o seu diário abriu, mas não foi possível salvar o andamento da configuração. tente novamente.

windows.ui.yourjournalshowsthissamemarkbeside = o seu diário mostra esta mesma marca ao lado do link de pareamento. ela deve corresponder, exatamente.

windows.ui.yourjournalsmarkunavailablerightnow = a marca do seu diário, indisponível agora

windows.ui.yourjournalstoppedacceptingthisdeviceimportswait = o seu diário parou de aceitar este dispositivo. tudo o que aguarda envio fica aqui até você parear de novo.

windows.ui.yourshortcut = o seu atalho

windows.ui.yousaidthismarkdoesntmatch = você disse que esta marca não corresponde à que o seu diário mostra, então este PC não está pareado. você pode ter colado o link errado, ou algo não está certo. cole um link novo do seu diário, ou escreva para support@solstone.app e a gente ajuda.

windows.exclusions.redactedcount = { $count ->
    [one] mais { $display } chegou ao seu diário com uma janela deixada de fora tarjada
    [many] mais { $display } chegaram ao seu diário com uma janela deixada de fora tarjada
   *[other] mais { $display } chegaram ao seu diário com uma janela deixada de fora tarjada
    }

windows.folders.oncount = { $count ->
    [one] { $count } ativada
    [many] { $count } ativadas
   *[other] { $count } ativadas
    }

windows.folders.pageprogresscount = { $count ->
    [one] { $done } de { $total } item no seu diário
    [many] { $done } de { $total } de itens no seu diário
   *[other] { $done } de { $total } itens no seu diário
    }

windows.folders.pausedcount = { $count ->
    [one] { $count } em pausa
    [many] { $count } em pausa
   *[other] { $count } em pausa
    }

windows.folders.tileprogresscount = { $count ->
    [one] { $folder } · { $done } de { $total } no seu diário
    [many] { $folder } · { $done } de { $total } no seu diário
   *[other] { $folder } · { $done } de { $total } no seu diário
    }

windows.folders.waitingcount = { $count ->
    [one] { $display } aguardando sincronizar
    [many] { $display } aguardando sincronizar
   *[other] { $display } aguardando sincronizar
    }

windows.home.allpausedcount = { $count ->
    [one] em pausa ({ $display })
    [many] em pausa ({ $display })
   *[other] em pausa ({ $display })
    }

windows.home.allrunningcount = { $count ->
    [one] em execução silenciosa ({ $display })
    [many] em execução silenciosa ({ $display })
   *[other] em execução silenciosa ({ $display })
    }

windows.home.pausedcount = { $count ->
    [one] { $display } em pausa
    [many] { $display } em pausa
   *[other] { $display } em pausa
    }

windows.home.runningcount = { $count ->
    [one] { $display } em execução silenciosa
    [many] { $display } em execução silenciosa
   *[other] { $display } em execução silenciosa
    }

windows.home.runningpausedpair = { $running }, { $paused }

windows.import.tilesendingqueued = { $count ->
    [one] { $sent } de { $total } · mais { $count } aguardando
    [many] { $sent } de { $total } · mais { $count } aguardando
   *[other] { $sent } de { $total } · mais { $count } aguardando
    }

windows.import.waitingcount = { $count ->
    [one] { $count } aguardando
    [many] { $count } aguardando
   *[other] { $count } aguardando
    }

windows.pill.heldwaitingcount = { $count ->
    [one] confirmar a marca · { $count } aguardando
    [many] confirmar a marca · { $count } aguardando
   *[other] confirmar a marca · { $count } aguardando
    }

windows.pill.offlinewaitingcount = { $count ->
    [one] offline · { $count } aguardando
    [many] offline · { $count } aguardando
   *[other] offline · { $count } aguardando
    }

windows.pill.readytoreviewcount = { $count ->
    [one] { $count } pronta para revisar
    [many] { $count } prontas para revisar
   *[other] { $count } prontas para revisar
    }

windows.pill.refusedwaitingcount = { $count ->
    [one] parear de novo · { $count } aguardando
    [many] parear de novo · { $count } aguardando
   *[other] parear de novo · { $count } aguardando
    }

windows.pill.syncingcount = { $count ->
    [one] { $count } sincronizando
    [many] { $count } sincronizando
   *[other] { $count } sincronizando
    }

windows.pill.syncpausedwaitingcount = { $count ->
    [one] sincronização em pausa · { $count } aguardando
    [many] sincronização em pausa · { $count } aguardando
   *[other] sincronização em pausa · { $count } aguardando
    }

windows.pill.waitingcount = { $count ->
    [one] { $count } aguardando
    [many] { $count } aguardando
   *[other] { $count } aguardando
    }

windows.technical.refusedcount = { $count ->
    [one] { $count } aguardando mais tempo antes de tentar novamente.
    [many] { $count } aguardando mais tempo antes de tentar novamente.
   *[other] { $count } aguardando mais tempo antes de tentar novamente.
    }

windows.tray.connectedwaitingcount = { $count ->
    [one] conectado · { $count } aguardando
    [many] conectado · { $count } aguardando
   *[other] conectado · { $count } aguardando
    }

windows.ui.deliveredcount = { $count ->
    [one] { $count } entregue
    [many] { $count } entregues
   *[other] { $count } entregues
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
    [one] { $sent } de { $found } nota no seu diário
    [many] { $sent } de { $found } de notas no seu diário
   *[other] { $sent } de { $found } notas no seu diário
    }

windows.ui.pausedhoursleft = { $count ->
    [one] em pausa, { $count } h restante
    [many] em pausa, { $count } h restantes
   *[other] em pausa, { $count } h restantes
    }

windows.ui.pausedhoursminutesleft = em pausa, { $hours } { $minutes } restantes

windows.ui.pausedminutesleft = { $count ->
    [one] em pausa, { $count } min restante
    [many] em pausa, { $count } min restantes
   *[other] em pausa, { $count } min restantes
    }

windows.ui.pendingcount = { $count ->
    [one] { $count } pendente
    [many] { $count } pendentes
   *[other] { $count } pendentes
    }

windows.ui.screenshotsinjournal = { $count ->
    [one] { $done } de { $total } captura de tela no seu diário
    [many] { $done } de { $total } de capturas de tela no seu diário
   *[other] { $done } de { $total } capturas de tela no seu diário
    }

windows.ui.waitingsynccount = { $count ->
    [one] { $count } aguardando sincronizar
    [many] { $count } aguardando sincronizar
   *[other] { $count } aguardando sincronizar
    }

windows.folders.overlapfact.folder = se sobrepõe à sua pasta { $name }.

windows.folders.overlapfact.obsidian = se sobrepõe ao seu cofre do Obsidian ({ $name }).

windows.folders.overlapfact.screenshots = se sobrepõe à sua pasta de capturas de tela ({ $name }).

windows.folders.overlapheading.folder = esta pasta se sobrepõe à sua pasta { $name }.

windows.folders.overlapheading.obsidian = esta pasta se sobrepõe ao seu cofre do Obsidian ({ $name }).

windows.folders.overlapheading.screenshots = esta pasta se sobrepõe à sua pasta de capturas de tela ({ $name }).

windows.folders.previewfrom = desde { $date }

windows.ui.key.alt = Alt

windows.ui.key.ctrl = Ctrl

windows.ui.key.shift = Shift

windows.ui.key.space = Espaço

windows.ui.key.win = Win

windows.window.exitfullscreen = sair da tela inteira

windows.ui.goodlateafternoon = boa tarde

windows.browser.reopenfailed = depois de tentar novamente, ainda não foi possível ler as páginas do navegador neste PC.

windows.local.saveretrying = este dispositivo não conseguiu salvar sua escolha ainda. ela continua valendo aqui, e o app solstone continua tentando salvá-la.

windows.updates.lastcheckedunknown = horário da última verificação desconhecido

windows.folders.software.confirmaction = importá-los

windows.folders.software.confirmbody = tudo o que estiver dentro deles e corresponder aos tipos e ao intervalo que você escolheu vai para o seu diário. podem ser milhares de arquivos, e eles continuam lá se você desativar isto depois.

windows.folders.software.confirmtitle = importar pacotes de software?

windows.folders.software.heading = pacotes de software

windows.folders.software.leftout = pacotes de software deixados de fora

windows.folders.software.offnote = kits de ferramentas, bibliotecas de código e saída de compilação geralmente não são trabalho seu, então ficam de fora, a menos que você ative isto.

windows.folders.software.onnote = kits de ferramentas, bibliotecas de código e saída de compilação também chegam, mas só o que corresponde aos tipos e ao intervalo que você escolheu.

windows.folders.software.showall = mostrar todos os { $count }

windows.folders.software.staysnote = o que já está no seu diário continua lá.

windows.folders.software.toggle = importar pacotes de software

windows.local.home = dê um lar para as suas lembranças

windows.local.homeconnected = seu diário está conectado

windows.local.homefilling = suas lembranças estão entrando

windows.local.homeinvite = ative uma fonte quando quiser. o que entrar fica aguardando neste dispositivo até você conectar seu diário.

windows.local.homeleft = { $count ->
    [one] ainda falta { $display } para entrar
    [many] ainda faltam { $display } para entrar
   *[other] ainda faltam { $display } para entrar
}

windows.local.homewaiting = { $count ->
    [one] { $display } lembrança está aguardando o seu diário
    [many] { $display } de lembranças estão aguardando o seu diário
   *[other] { $display } lembranças estão aguardando o seu diário
}

windows.local.homewaitingline = assim que seu diário estiver conectado, o que está aguardando entra.

windows.reopen.again = tente novamente para reabrir esta página.

windows.reopen.check = verifique se seu diário está em execução. se ele estiver em outro computador, verifique se os dois computadores estão online.

windows.reopen.closed = a página fechou de novo antes de poder reabrir.

windows.reopen.hide = ocultar detalhes

windows.reopen.page = não foi possível abrir esta página

windows.reopen.preview = o windows não conseguiu mostrar uma nova prévia da página.

windows.reopen.timeout = a página não respondeu a tempo.

windows.reopen.unverified = a página não conseguiu confirmar que estava pronta para ser exibida.

windows.ui.nothingwaitingtosync = nada aguardando sincronizar

windows.glow.guide.desktop.body.micdenied = o acesso ao microfone está desativado, então um glow abre no modo de digitação. o que você digita vai direto para o seu diário.
