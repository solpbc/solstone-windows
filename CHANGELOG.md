# Changelog

All notable changes to `solstone-windows` are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- creating a journal from the app and pressing "continue this connection" left home on the page for connecting, as if you weren't done. home now follows your memories as they go in, then says "your journal is connected", with "open your journal" right there.
- when another window was in front, your first click on a button in this app could do nothing. so could a click that landed just as the page changed. now the first click works.
- if a journal was already on this PC, home still asked you to create one. it now offers to connect to it, and still shows how many memories are waiting.
- the link behind "continue this connection" works for a few minutes. after that the button still looked ready, and pressing it said to try again. it now turns off when the link runs out and says to get a new one from your journal.

## [2.0.92] - 2027-01-02

### Changed

- settings no longer offers to discard browser pages that are waiting to go into your journal. once they're in your journal, you can delete them there. if some pages won't go in, settings offers to discard only those, and the pages waiting after them can then go in.
- in languages other than English, the new wording for discarding browser pages in settings shows in English for now. so does the glow guide's new line for when microphone access is off, except in Japanese and Korean.

### Fixed

- when you deleted browser pages in your journal, this PC could keep trying to send them until the deletion finished. that held up the pages waiting after them, and the deleted ones could go in again. this PC now skips any your journal is still deleting, and sends the rest.
- the glow guide said and showed that your microphone was on even when microphone access was off. now it says and shows that a glow opens in typing mode.
- status and the tray menu could say "all caught up" while a folder, or screenshots you'd turned back on, still needed setting up again, or while online-only files you'd chosen to download were still waiting. they now say "connected" until that's done.
- status and the tray menu could say "all caught up" when your journal wouldn't take an item from this PC. they now say "connected" instead. for a file from one of your folders that your journal turned away before this update, they may still say "all caught up".
- status could show "nothing waiting to sync" in English when windows was set to another language. it now shows in your windows language.

## [2.0.91] - 2027-01-01

### Changed

- while you set up your first journal, home now shows what's waiting for it, then how many memories are still to go in. until you have one, you can also create your journal from the solstone tray menu.

### Fixed

- status and the tray menu said "all caught up" on a newly connected journal before anything from this PC had gone into it. status now says "connected" and "nothing waiting to sync", and the tray menu says "connected", until something goes in. if your journal was connected before this update, you may see this new wording until your next memory goes in.
- status and the tray menu no longer say "all caught up" while this PC is holding screenshots, notes or folder changes that can't go in yet, such as when your journal needs an update. they say "connected".
- status on home could break "yesterday" and "screenshots" across two lines. now neither word breaks.
- on home in a narrow window, "i already have a journal" was hard to read against the sky. now it's easy to read at any hour.
- if your journal won't open, the page that says what to check was mostly in English. it now shows in your windows language.

## [2.0.90] - 2026-12-31

### Fixed

- after a file reached your journal, sync could still say "0 delivered". it now shows the same status as home. in import, recent files appear above the export tools.
- if your journal won't open, you can see what to check and open the error details before trying again.
- with large text in a narrow window, source totals on home now fit below the source names.
- when you pair this PC, your journal's mark and the buttons to say whether it matches now come before the dashboard lock settings.

## [2.0.89] - 2026-12-30

### Added

- if your windows language is Vietnamese, the solstone app now shows in Vietnamese.
- if your windows language is Marathi, the solstone app now shows in Marathi.

### Fixed

- while saving browser pages for your journal or while they're waiting to sync, the solstone app does less disk work. loading your source totals in the settings window also uses less memory.
- when your PC reconnects to your journal with a backlog waiting to send, the solstone app does less disk work as it catches up.
- when screen or computer sound is on, the solstone app does less repeated work checking excluded windows and audio devices.
- for folders you've added, the solstone app no longer writes to disk every few seconds while nothing in them has changed. setting up a large folder also does less work, cloud-backed folders make fewer disk checks, and preparing photos for your journal from a large folder uses less memory.
- in tile names and page titles, some letters in Vietnamese names and words, like the "Đ" in "Đặng", could show in a different typeface from the rest of the word. now the whole word matches.
- in tile names, accents on capital letters in the first line, like the "É" in "École", could be cut off. now they show in full.
- the solstone logo at the top of the setup window was hard to read at night in light mode. now it's easy to read at any hour.

## [2.0.88] - 2026-12-29

### Changed

- folders you add or already have now leave out software packages (toolkits, code libraries and build output) by default. the setup preview and folder page list what's left out, with a switch to bring them in. files from them that are already in your journal stay there.

### Fixed

- in Burmese, dates and file sizes in the app could show Myanmar digits instead of the 0-9 digits used in the surrounding text. they now use 0-9 digits.
- in Hindi, Telugu and Burmese, when something answered instead of your journal and didn't show a mark, the label under "what answered" could read awkwardly. it now reads naturally.
- when you copied an old file into a folder you'd already turned on, it could show up years back in your journal.
- in a narrow window, the button that opens windows settings for your microphone could run past the edge, and so could the choices for starting the solstone app when you sign in to windows.
- in setup, when a heading took two lines in Telugu or Burmese, its letters could touch the line above or below. the lines now have more room.

## [2.0.87] - 2026-12-28

### Fixed

- after you visited many pages with the solstone extension, new pages could stop reaching your journal even when none were waiting to be sent.
- if you changed a file twice and your journal couldn't read one version, the solstone app could retry both versions with just the file details, even though your journal already had one.
- if you paused a download just as you started or resumed it, the app could keep downloading your journal even though it said it was paused.
- a floating window from an app you excluded could still appear in your journal. the solstone app could also miss an excluded word when a window title changed, couldn't be read or used a capital letter like É.
- if this PC couldn't save your pause, intake could start again when you reopened the solstone app. the app now warns you and keeps trying to save your choice while it's open.
- after an interruption, a recording could lose your microphone audio and keep only computer sound.
- if the app couldn't finish saving your screen video, your audio and desktop activity could be delayed until you restarted the app.
- a browser page could reach your journal twice after a retry. pages you chose to discard could also come back after a restart.
- if the app closed while removing an import, your other imports could stop working.

## [2.0.86] - 2026-12-27

### Added

- if your windows language is Japanese or Korean, the solstone app now shows in Japanese or Korean.
- if your windows language is Indonesian, the solstone app now shows in Indonesian.

### Fixed

- if this PC couldn't save the change when you turned audio off and you chose "retry", home could say audio was off while your microphone and computer sound were still on, and that audio still went into your journal. now both turn off as soon as the change is saved, and computer sound stays off when you turn audio back on, if you had it off.
- if turning audio off didn't save, a warning could say your microphone or computer sound was off while it was still on.
- if the app couldn't save your choice when you turned off a folder, your screenshots or Obsidian, it could come back on the next time the app started. now the app tells you it couldn't save, and keeps trying while it's open.
- if you turned off a folder while the app was still looking through it, then quit or shut down, the app could forget you turned it off. now it saves your choice before it closes.
- if a folder was paused or turned off while you were confirming older files to bring in, confirming could resume it or turn it back on. now it stays paused or off.
- if you edited a chat export in a folder you've added, an earlier copy could go into your journal as a note even with transcripts off. the app now checks each copy against your folder settings. if another app had the file open, your journal could also miss an edit. the app now tries again when it can read the file.
- with "choose photos with your journal" on for a folder, a photo could still go into your journal whole if it was already waiting when you turned that on, or if the solstone app started while your journal was offline. now only its details go, unless your journal asks for the photo.
- if part of a folder couldn't be reached when you turned on "choose photos with your journal", such as a drive that wasn't connected, older photos there could later come into your journal as if they were new. if you turn it on now, your journal doesn't choose from them until you scan older photos.
- with "choose photos with your journal" on, a photo the app couldn't open when you set up a folder could later go into your journal as a new photo. if you set up a folder now, your journal can only choose such a photo if you scan older photos and the app can open it.
- when the installer runs over an existing install, which is also what `winget upgrade` does, it can fail to put everything back. before, things still waiting to go into your journal, like audio, screen, imports, browser pages and notes, could then be deleted when the app started again later. starting the app no longer deletes them.
- if you scrolled down to check your journal's sync status, the page could jump back to the top when the app refreshed.
- choosing "check for updates…" or the folders alert from the tray could open home on the wrong page.
- the tray could say "all caught up" while an import was waiting for you to update your journal.
- if the app couldn't read its list of your folders when it started, it could start with an empty list, and you'd have to add your folders again. now your folders come back once the app can read the list. if the list is damaged, you still have to add them again.
- if the app couldn't read browser pages on this PC, the option to try again could be missing from sources. if the store page for the solstone extension didn't open, you could get no warning.
- the dots in the menu could fall behind while you had import or add more open.
- after you checked Google Takeout photos, your screen reader could announce a different result from the one on screen.
- on a small screen, home and your journal could open with part of the window off the screen, including the close button on home.
- after you moved your journal window and closed it, it could reopen in its old position.
- a tile you removed from home could come back while the app was loading its picture. other tiles could disappear until the next refresh.
- after a failed check for updates, choosing "dismiss" could make the app say it was up to date. dismissing an update could make it look like the check failed. reopening the app before downloading the update could make it look like the install failed.
- if the app couldn't reach your journal right away when you chose "import once" for Claude Code or Codex, the last reply in a session could be missing.
- a file with accented letters, a long dash, or characters from a language like Japanese, Korean or Hindi in its name could stop all your folders from syncing, even after you reopened the app. a picture with a name like that could stop your screenshots the same way.
- a WebP picture that was cut short could stop your screenshots from syncing too.
- when you undid an edit to a note in a folder you've added, put back an older copy, put back a note you had deleted, or edited a note around the time you renamed it, your journal could miss the change. it now gets the text that's in the file. if any of these already happened to a note, your next edit to it brings your journal up to date.
- in a folder you've added, if you edited a picture before it had gone into your journal, or cut a long note short, that file and others saved around the same time could get stuck waiting. now they go into your journal as usual.
- if the app closed while syncing an online-only photo, the copy it downloaded could keep taking up space on your computer.
- after you paired again, the waiting count could leave out files that were already waiting to sync. the count now includes them while you finish setting up the folder.
- if you took out a drive mounted inside a folder you've added, your journal could be told the files on it were deleted or renamed. now the app leaves them as they were.
- after you reopened the app, it could say it was up to date based on an earlier check. now it shows when it last checked, until it checks again.

## [2.0.85] - 2026-12-26

### Added

- your journal can fill the screen, with a close button always in view. press F11 to start and Esc to go back to a window.
- new keys, in home and your journal window: Ctrl+W closes the window, and Ctrl+0 brings home to the front. with journal 2.0.122 or later, Ctrl+1 to Ctrl+9 open your journal's views in the order of its menu.

### Changed

- with journal 2.0.120 or later, you can close the journal window and come back to the same page, even to words you were typing. quitting the solstone app clears the page. your PC can also clear it to free up memory.
- the title bar is gone from home and from your journal window. the background runs to the top edge, and you move a window by the empty strip beside its buttons.
- your journal window opens at the size and place you left it, and you can make it much narrower.
- your journal window no longer goes back a page or reloads when you press a browser key such as F5.

### Fixed

- this is a security fix. if you paired this PC again with your journal window open, another program on the PC could briefly have received a request meant for your journal. your journal can't tell whether that happened. the solstone app now closes the old window before giving up its local address.
- if you remove this PC from your journal, home now tells you how to pair again. before, it just said "not paired".
- in a narrow window with larger text, you can now see your journal's whole mark during setup without scrolling sideways.
- if the page in your journal window stops running, the app now tries to reopen it where you were. words you hadn't sent can be lost.
- in a narrow window, the menu button now opens the menu. before, nothing appeared, so you couldn't get to the "your journal", "this PC", "updates" and "help" pages from it.
- in a narrow window, long labels, buttons and folder paths now move to a new line instead of being cut off or squeezed.
- file sizes now use your language's decimal mark, such as 86,9 MB in German.
- if you close your journal window while it's still loading, no error comes up later, and you can open it again right away. before, the app could say that it couldn't open your journal, and opening it again could take up to 45 seconds.
- after you search a page in your journal window with Ctrl+F and close the search, the keyboard now works in the page right away. before, it did nothing until you clicked the page.

## [2.0.84] - 2026-12-24

### Added

- if your windows language is Portuguese, the solstone app now shows in Brazilian Portuguese.

### Changed

- in Spanish, French, German and Italian, wording across the solstone app is corrected and reads more naturally. some wording in Simplified Chinese, Hindi, Burmese, Telugu and Thai is corrected too.

### Fixed

- when a folder, your screenshots or your Obsidian vault has just one thing to bring in, its progress line now says "item", "screenshot" or "note" instead of "items", "screenshots" or "notes".
- in languages other than English, the note that a folder overlaps with another folder, your Obsidian vault or your screenshots folder now reads right.

## [2.0.83] - 2026-12-23

### Changed

- on the import page, the text about checking a folder again for new exports now says the solstone app can do that checking. before, it read like something you had to do.
- some wording in Simplified Chinese, Telugu and Burmese is corrected, mostly on import, sync and status screens.

### Fixed

- when you pair, the line asking you to check your journal's mark now appears in your language. before, it appeared in English in every language.
- opening settings while its window is minimized now brings the window back.
- the solstone app does less background work, and uses less CPU while audio or screen is on.

## [2.0.82] - 2026-12-22

### Changed

- the solstone icon on your taskbar, in the start menu, in notifications and in the share window now has a see-through center instead of a cream one, and its sun is slightly larger.
- when you pair, the line asking you to check your journal's mark now names your journal's network view (previously called the network app). for now, that line appears in English in every language.

### Fixed

- if you use the solstone app in a language other than English, text that 2.0.81 showed in English, including on the connect screen and in several error messages, now appears in your language.

## [2.0.81] - 2026-12-21

### Changed

- the welcome screen now uses a plain background, and "i already have a journal" now opens a dedicated connect screen with a back button.
- before you connect a journal, wide home windows now open to options to create or connect your journal until memories are waiting, screenshots lives under "add more", and turned-off sources show what each source takes in for your journal.

### Fixed

- the update check now says it leaves ordinary server logs, like visiting any website.
- before you connect a journal, home now shows how many memories are waiting on this PC and how much space they take. before, it could say "nothing yet" after your screen or audio was saved, and the count left them out.
- the welcome screen now fits narrow and small windows cleanly, narrow home windows no longer show duplicate journal buttons, and the "so far" and "last taken in" headers in status now line up.
- the connect button is now easier to read in light mode, and the "show me where" preview now adapts to dark mode.
- before you connect a journal, glow stays hidden and disabled folder details no longer appear on the screenshots screen.
- the update progress bar now fills accurately in every language, narrow home windows wrap the status pill instead of overlapping the greeting, and status rows give ready-to-review imports room to read cleanly.
- bringing in older screenshots now counts only screenshots that are in your journal, notifications no longer drop when text contains certain invisible characters, and the tray menu shows when your journal has stopped accepting this PC or when this PC can't save.
- error messages now give clearer next steps.

## [2.0.80] - 2026-12-20

### Changed

- you can start using the solstone app before you connect a journal.

## [2.0.79] - 2026-12-19

### Changed

- the solstone app now also takes in each session's last reply from Claude Code and Codex, once the session has been quiet for 30 minutes. before, a reply went into your journal only with the next thing you typed, so the answer that ended a session was left out. a last reply you cut short by stopping it yourself, or from work an agent started on its own, stays out. this needs an updated journal. once your journal is updated, earlier sessions still in Claude Code's or Codex's own logs get their last replies too.
- the glow guide now shows four short animated scenes (open, type, return to voice, finish) instead of a list of steps, both the first time you open a glow and when you choose the guide button in glow settings. a pause button stops the motion.

### Fixed

- when a deleted Obsidian note is missing on two checks in a row before a five-minute segment closes, the solstone app now drops all waiting changes for it from any still-open segment (before, changes waiting in an earlier open one could still go into your journal). a note not yet in a closed segment stays out of your journal; for one already in a closed segment, only a removal notice for its last included name and folder goes into your journal instead, and earlier memories stay. segments already closed and waiting to sync are unchanged.
- a tile you removed from your journal or updated while it was open now closes within about half a minute, instead of staying open until it next reads your journal.

## [2.0.78] - 2026-12-18

### Added

- once your journal is updated, you can pair with it on a newer connection, confirming your journal's mark before pairing finishes. existing pairings keep working without changes.
- on the newer connection, you can disconnect this PC from your journal even while your journal is offline, then pair again. anything still waiting goes to the journal you pair next.

### Changed

- longer glows now reach your journal in five-minute segments.

## [2.0.77] - 2026-12-16

### Added

- when Claude Code or Codex session logs are in their usual windows folders (outside WSL), the solstone app for windows now offers each as its own source under "add more". you can import your existing history once, or keep the source on for both existing and new sessions. only what you typed and the reply before it go into your journal (Claude Code prompts older than its kept transcripts arrive without replies), while tool output and non-interactive or SDK sessions stay out.

### Fixed

- when everything is off or idle, the solstone app does less background work.
- if an update kept failing to install because the solstone app closed while getting it ready, it now installs.
- the "your journal" page in the solstone app for windows now offers to connect when it finds your journal on this PC and you aren't connected yet, the same as the connect step in setup does.

## [2.0.76] - 2026-12-15

### Added

- once your journal supports it, choose "open glow" from the solstone tray menu to speak or type a thought into your journal.
- the windows installer now shows in Telugu and Burmese too, and follows your windows preferred languages list even when your display language stays in English.

### Fixed

- recent imports now show when a file reached your journal and only mark it complete or failed once your journal confirms the outcome, instead of marking every file as already in your journal.
- browsers no longer show an error while browser pages are still waiting to reach your journal, or while your journal is unreachable. if the app can't open its local browser storage on this PC, it tells you and lets you try reopening it from the browsers pane.
- Obsidian now keeps its switch on and lets you choose another folder or try again when your vault can't be read. it waits until part of a vault can't be read across repeated checks before flagging it, no longer shows an error for individual notes that couldn't come in, and can be turned off even while local storage needs attention.
- audio and screen no longer show an error during brief blips, when your PC is locked, or during pauses. they tell you plainly when audio or screen stops repeatedly with a restart button in the pane, and let you open sound settings when computer sound access is blocked or reset your left-out list if it can't be read. when computer sound is off, turning audio on with no microphone enabled in windows now tells you right away, and turning all microphones off in the app shows a note and a button to turn them back on in the audio pane.
- screenshots now tells you when your screenshots folder can't be read across repeated checks and lets you try again or choose another folder.
- temporary network hiccups, a busy journal, and expired uploads now retry instead of failing an import right away. if the app can't open its local import storage, it shows one notice with a button to try reopening it.
- status on home and when opened now shows pulsing "syncing" only while data is moving to your journal, and steady "waiting" when items are queued between transfers; the tray shows the same "syncing" and "waiting" status. the waiting count in status and the tray includes only items ready to go to your journal, and an item from more than one source lists only its main source under "what is waiting".
- delivery errors from your sources that you can't fix on your own no longer stay counted as waiting in status or show "needs attention" on home or source pages. items that can recover retry on their own, and technical details lists audio and screen items that couldn't finish saving or go into your journal so you can remove them.
- Google Takeout photos no longer show "needs attention" when an export has no photos or your journal needs an update. the tray dot now shows when a source or Google Takeout photos need attention, and clears once everything is resolved.
- in folders you share, the solstone app no longer re-reads unchanged files on every check, cutting background disk and CPU activity.

## [2.0.75] - 2026-12-13

### Added

- in import, you can check Downloads or another local folder for exports your journal supports. the app reads file lists inside ZIP files on this computer. you can check once or turn on repeat checks. you choose what to send.
- you can now bring Google Takeout photos into your journal from import in the solstone app on windows, once your journal is updated. the solstone app scans ZIP or TGZ parts or an unpacked export in place without copying the whole archive, and only small copies of the memorable photos your journal chooses come in. your export stays where it is as your main copy.

### Fixed

- if you replaced a local screenshot while it was waiting to go into your journal, the new image could appear in your journal with the old screenshot's time. that's fixed.
- in folders you share, the solstone app for windows now uses your transcripts setting for recognized Whisper, Fireflies and Telegram exports, even when the file type also appears under documents.

## [2.0.74] - 2026-12-10

### Changed

- the photo settings for a folder now show in your windows language in each of the nine additional languages, instead of in English.

## [2.0.73] - 2026-12-09

### Fixed

- opening a link from your browser to return to the solstone app on windows now brings up your journal (keeping your current page if its window is already open) instead of opening settings when your journal is already connected.

## [2.0.72] - 2026-12-08

### Added

- the solstone app on windows now follows your windows language across nine additional languages: Latin American Spanish, German, Italian, French, Thai, Hindi, Telugu, Burmese, and Simplified Chinese. anything not yet translated stays in English.

### Fixed

- when Windows Hello is cancelled or fails while your journal window is locked, you can now click the unlock button to try again. before, only the keyboard could reach it.

## [2.0.71] - 2026-12-07

### Changed

- from this version on, the solstone app's own updates also check a post-quantum signature alongside sol pbc's existing signature before installing, and only ever move forward to a newer version.

### Fixed

- uploading files over 8 MB in your journal window no longer fails as too large, up to your journal's limit.
- audio and video recordings in your journal window now stream as they play or download instead of loading into memory all at once.

## [2.0.70] - 2026-12-06

### Changed

- at the end of setup, your journal now opens inside the solstone app instead of in your browser.
- your journal window now keeps its own cookies, cache, and saved page data across restarts, and clears them whenever you unpair, pair again, or switch journals.
- while your journal window is locked with Windows Hello, its title now shows "your journal" instead of your journal's mark.

### Fixed

- after you sign in to an outside service from your journal, or cancel, the browser tab now directs you back to your journal to see the result. it used to say you had signed in even when you cancelled.

## [2.0.69] - 2026-12-05

### Added

- "add more" now opens a searchable pane for turning on sources on this PC and choosing files to import. once your journal supports it, the same search also covers sources connected to your journal and imports from other apps, and shows sources for your other devices and which devices use them.
- the home page now offers to turn on Obsidian when it finds a vault on this PC and no other device brings your Obsidian notes into your journal yet. you can dismiss it.
- once your journal supports it, imports waiting for review in your journal also show up in the import pane and tile, with a button to open them in your journal.

### Changed

- the home page now keeps browsers, Obsidian, screenshots, and folders inside "add more" when they're off or not yet set up. once you have several sources active, those four tuck under an expandable list of what's running quietly or paused. any of them that needs attention moves back onto the home page on its own.

## [2.0.68] - 2026-12-04

### Changed

- the solstone app adds protection against future quantum computers when checking for or downloading app updates, and when connecting to your journal once your journal supports it. older journals still work.

### Fixed

- opening the journal window when your journal is up to date no longer freezes the solstone app, its tray icon, or its settings on windows.

## [2.0.67] - 2026-12-03

### Added

- once your journal supports it, on windows 11 you can use Windows Hello to unlock the journal window on this PC. turn on "unlock with Windows Hello" under dashboard lock in the solstone app's settings.

- choose solstone in the share window on windows to bring files, selected text, or links into your journal. when you share a link, its address goes into your journal. when you share a supported note export with its drawings, the drawings stay in place. if your journal is offline, your selection waits on this PC.

## [2.0.66] - 2026-12-02

### Changed

- internal stability improvements.

## [2.0.65] - 2026-12-01

### Added

- on a cloud-backed folder such as OneDrive, you can now turn on "download online-only files" to bring files whose contents aren't on this PC into your journal. it starts off by default and only downloads file types whose contents can come in, for the dates you chose, within the size limit. once your journal has a file, the solstone app asks windows to free up the local copy it downloaded if unchanged, without changing files you already had or chose to keep on this PC. downloads pause while a folder or this PC is paused, on a metered connection, with battery saver on, while this PC or your journal is offline, or during sleep.

### Fixed

- files in a cloud-backed folder like OneDrive are no longer reported to your journal as removed from the folder when their local copy is freed up on this PC, and subfolders whose file list hasn't loaded from the cloud yet are no longer skipped.
- already-downloaded files inside a cloud-backed folder like OneDrive can now go into your journal instead of being left out.
- online-only files that come in as names and details only, because of their type or size, now reach your journal without downloading their contents.
- when a pairing link lists several addresses, pairing now starts trying the next address much sooner if an earlier one doesn't answer, and gives up much sooner if none of them answer.

## [2.0.64] - 2026-11-30

### Fixed

- when the solstone app starts, desktop activity no longer briefly shows as needing attention, and the tray no longer flashes an error, while the app finishes getting ready.
- while a folder's files are going into your journal, its progress updates as each group of files arrives, and pausing the folder takes effect after the files already on their way, instead of after everything waiting has gone in.
- pairing directly with your journal after the pairing window has closed now tells you the window closed, instead of saying this PC isn't on a network or that pairing didn't go through.

## [2.0.63] - 2026-11-29

### Fixed

- when your journal is too old for folders, choosing a facet for a folder now asks you to update your journal first, instead of saying it couldn't load facets from your journal.

## [2.0.62] - 2026-11-28

### Added

- you can choose a folder on this PC, preview file counts and dates, and, once your journal supports folders, pick a facet. after you confirm the folder, changes come into your journal in five-minute segments when your journal supports folders and nothing is paused. saved note changes go into those segments. document revisions come in after an hour without changes to the document's contents. the solstone app converts copies of screenshots and photos on this PC when needed.
- when you confirm your journal's mark while pairing, folder changes waiting to sync go into that journal once it supports folders and neither the folder nor this PC is paused. when you set up the folder for this journal, you choose how much older history to add.

## [2.0.61] - 2026-11-27

### Added

- once your journal supports it, exporting a copy of your journal in the journal window now lets you pick where to save it first. the solstone app then streams it straight to disk, asks windows not to put your PC to sleep on its own, and checks the saved copy before finishing. if your connection drops, your PC goes to sleep, or you pause the save, you can resume where it left off. when it's done, you can show the saved copy in File Explorer.

### Changed

- on older journals, exporting your journal from the journal window now streams the download as it arrives instead of holding the whole file in memory.

### Fixed

- on a slow connection, a large import could keep sending the same piece again and again without moving forward. the solstone app now checks what your journal received and, if nothing arrived, sends a smaller piece.

## [2.0.60] - 2026-11-26

### Added

- when you import large files once your journal supports it, they now go into your journal in pieces with live progress on the import tile on the home page, the import page and your journal's import page. if your connection drops, your PC goes to sleep or the app closes mid-transfer, the transfer pauses and picks up from the last piece your journal confirmed without repeating finished pieces. you can cancel an unfinished transfer while it's sending or paused.

### Fixed

- on some PCs, screen video could turn blocky or blurry when what's on screen changed; on others it grew much larger than needed when the screen was still. the solstone app now keeps video quality steady and lets file size follow what's changing on screen, so text stays readable and still screens stay small.
- "open journal" no longer goes unavailable when screen and audio are off or you pause from the tray menu, as long as this PC is unlocked and your journal is reachable. before this PC reaches your journal, the home page now shows "connecting…" instead of "connected" or "waiting to sync", and if the app needs a restart, screen and audio no longer stay listed as "on" in your journal.
- on a paired PC where you haven't added the solstone extension yet, the browsers tile on the home page now says "ready to set up", with buttons on its page to add it, and switches to "on" once the extension connects. once browser pages have come in, browsers stays "on" or "paused" on the home page and in your journal even when your browser windows are closed, and still shows "needs attention" while paused if there's no room for more browser pages or waiting pages can't reach your journal.

## [2.0.59] - 2026-11-25

### Fixed

- while an import was on its way to your journal, your PC could fall asleep from sitting idle and cut the transfer off. the solstone app now asks windows to stay awake while an import is going to your journal. if you put your PC to sleep, the transfer stops and starts again when your PC wakes.

## [2.0.58] - 2026-11-24

### Changed

- in settings, the size under "stored on this PC" now reads in capital units, like "2.4 GB". a few messages that used a dash now read as whole sentences.

### Fixed

- when audio stops before any sound is saved, the solstone app now discards that piece instead of creating an empty audio file, so none goes into your journal.

## [2.0.57] - 2026-11-23

### Added

- when your journal needs you to look over an import before it starts, the file now waits on this PC under "waiting for your review", and the solstone app stops trying it again and again. once your journal supports it, "review in your journal" opens it in the journal window, and if your journal's waiting copy expires, you can try once more with "send again to review".
- under "recent", the import page now lists up to five files that reached your journal in the last day, and each one opens in your journal.

### Changed

- the import tile on the home page now shows what your files are doing: "waiting", "sending", "ready to review" or "needs attention", with the file's name or how many there are. it stays quiet when there's nothing to import.
- when an import is ready to review, the status pill now says so instead of showing a green "connected", and it never shows green while an import needs you.
- "more imports" now shows only while this PC is paired with your journal. "choose files…" still works before then, and your files wait on this PC.

### Fixed

- after you closed the journal window, or your journal was out of reach for a moment, files waiting on this PC could stay waiting until you opened the journal window again or restarted the app. they now go to your journal on their own.
- with a screen reader, your place on the import page no longer resets each time the list updates.

## [2.0.56] - 2026-11-22

### Added

- once your journal's import page supports it, files you choose there wait on this PC until your journal has them, even if you close the journal window; the same goes for files you drop on the journal window.
- on the import tile's page, "more imports" opens your journal's import page in the journal window.

### Changed

- the solstone app no longer turns a file away because of its kind. a file you choose or drop waits on this PC for your journal, and your journal says whether it can take it.

## [2.0.55] - 2026-11-21

### Added

- if you share an Obsidian vault with your journal from another device, the solstone app for windows now shows which device. you can still add a vault on this PC.

## [2.0.54] - 2026-11-20

### Added

- importing a HEIC or HEIF photo through the solstone app on windows now converts it to JPEG on your PC while keeping the date it was taken and its orientation, so your journal can accept it. if your PC can't convert a photo, the app says so and doesn't add it to your journal.

### Fixed

- right after you connected to your journal on this PC with every source off, the last setup step said "paired with". it now says "connected to".

## [2.0.53] - 2026-11-19

### Fixed

- on the last setup step, the heading now says "connected to" your journal only while your journal is answering. otherwise it says "paired with" it.
- if you chose a custom folder during setup and the solstone app couldn't find your journal on this PC, it now can.
- when you pause, the minutes left now read the same in the tray icon's hover text, the tray menu and the settings window.
- section titles on the "your journal", "this PC" and "updates" pages are now lowercase, like the rest of the app.
- on the "technical details" page, every row now lines up.

## [2.0.52] - 2026-11-18

### Changed

- nothing you'll notice changes in this release.

## [2.0.51] - 2026-11-17

### Added

- the tray menu now has an update line: "update ready · installs when you quit and reopen" once an update is downloaded, "update available" before that, or "update check failed". each opens the updates page. with nothing to report, the menu has "check for updates…".
- while an update line shows, the tray icon has an orange dot.

### Fixed

- while the sidebar is tucked away in a narrow window, its button shows a dot when something in it needs attention.

## [2.0.50] - 2026-11-16

### Changed

- if this PC's language isn't English, the right-click menu in the app's text boxes is now in English too, like the rest of the app.

### Fixed

- if your journal stops accepting this PC while a file is importing, the app now always notices and stops, and your files wait on this PC. before, it could miss it and keep trying.

## [2.0.49] - 2026-11-15

### Added

- journal links from your agent open what they point to in your journal window.

### Fixed

- while audio or screen is on, the solstone app writes far less to this PC's disk, and it does less in the background when nothing has changed.
- from this update on, the audio total under status counts all the audio taken in for your journal. before, it counted only part of it.

## [2.0.48] - 2026-11-13

### Added

- screenshots, a new source, adds the screenshots you take on this PC to your journal, and your journal keeps each one at the minute you took it. every picture saved in your Screenshots folder comes in. if you choose another folder, only what the solstone app can tell is a screenshot comes in, and the other files stay where they are. when you turn it on, you choose how far back to start, and you see how many screenshots there are before any come in. a screenshot you take while the solstone app is paused doesn't come in when you resume. when you pair a new journal, or your journal again, you choose how far back again, and the screenshots from that far back go into it, including ones your old journal already has.
- import, a new tile beside your sources, adds PDFs, audio, images and text to your journal. choose files on its page, or drop them on the settings window. each one waits on this PC until your journal has it, and the import page lists the ones still waiting. if your journal needs an update before it can take them, they wait for that, and the import page says so. a journal on a windows PC takes them once it's up to date. until then, each file shows what your journal said and stays on this PC.

### Changed

- settings now opens on your sources. each one has a tile with its state, and audio, screen, screenshots and Obsidian have their switch right on the tile. beside the tiles, status shows how much each source has taken in for your journal since it started counting, and when it last took something in. a tile opens that source's page in place of status. on the left are home, your journal, this PC, updates and help.
- what you set under privacy is now on screen's page, under "left out", and shortcut and storage are under this PC.
- the tray icon's menu is now shorter. it names a source only when that source needs attention, and each source's state is on its tile in settings.

### Fixed

- when you pair a new journal, or your journal again, your Obsidian notes go into it, as when you first turned Obsidian on. before, only notes you changed afterwards reached it.

## [2.0.47] - 2026-11-10

### Changed

- the solstone app now checks for updates daily and downloads them in the background when your network is unmetered. a downloaded update installs the next time the solstone app starts, including when you sign in to windows. this update resets your automatic update settings once, even if you'd changed them. you can change them in settings, where you can also check now or download on demand.

### Fixed

- when there's no room for more browser pages, the tray and sources page say so, and the solstone extension stops asking you to turn browser pages back on.
- on a PC where only Obsidian notes go into your journal, "journal last reached" on the home pane now shows when this PC last reached your journal, instead of "not yet".

## [2.0.46] - 2026-11-08

### Added

- Obsidian is now a source. in the solstone app's settings, pick a vault or choose its folder, and every note in that vault goes into your journal, then each one as it changes. your vault stays as it is.

### Changed

- settings no longer asks you to choose sites after you add the solstone extension. you choose them in your browser.

## [2.0.45] - 2026-11-06

### Changed

- the "your · journal" mark shown before your journal is set up is now easy to see on any background.

### Fixed

- this is a security fix. another account on this PC can no longer read the app's status, which named your audio devices, your folders and your journal's mark, or make the app open its windows.

## [2.0.44] - 2026-11-05

### Added

- when your journal is running on this PC and the app isn't paired, the connect step and the journal pane now say they found it, with its mark and one button. press it and the app connects and checks the mark for you, with no link to paste and nothing to compare. it works whichever you installed first, without restarting either. nothing connects until you press, and pasting a pairing link still works.

## [2.0.43] - 2026-11-04

### Fixed

- running the installer over an existing install, which is also what `winget upgrade` does, no longer resets the app or deletes anything not yet sent to your journal. your pairing and your setup stay in place. this applies when the installer you run is this version or newer.
- the tray icon now says connected only when this PC has recently reached your journal. when there's nothing to send, the app checks in with your journal, less often on battery. one failed try, or your journal turning down an upload, no longer switches the icon to offline. when this PC has no network at all, the icon shows offline instead of connecting. after a restart, or when your PC wakes up, it shows connected as soon as it reaches your journal. in settings, "journal last reached" now shows when this PC last reached your journal, and "waiting to sync" shows only while your journal is out of reach.
- after `winget upgrade`, or the installer run with `--silent`, the app now starts again in the tray if it was running before the update. if you had quit it, it doesn't start. from an administrator terminal it stays stopped. updating to this version with `winget upgrade` or `--silent` still leaves it stopped until you open it; this works from the next update on.

## [2.0.42] - 2026-11-03

### Fixed

- this is a security fix. someone who got you to use a pairing link they had swapped could pair this PC with something that isn't your journal, while showing you your own journal's mark, so the check would have looked right. what you shared with the solstone app, like your screen and audio, would then have gone to them instead of your journal. the solstone app now refuses a link when what answers claims to be a different journal from the one the link points to, before it asks you anything or saves anything. a swapped link that doesn't make that claim still reaches the mark question, showing its own mark. if it doesn't match your journal's, choose "that doesn't match". once you've installed this update, if you paired before it, compare the mark on the app's journal page with the one in your journal's network app. if they don't match, this PC isn't paired with your journal, and what you share keeps going to whatever this PC is paired with until you paste a new pairing link from your journal into that page, which replaces the old pairing. if the app asks you about your journal's mark again, compare it the same way, then answer there. if it says it couldn't verify, choose "cancel pairing", then pair again with a new pairing link from your journal.
- your journal's mark now has the same colors and layout in this app as in your journal's network app, and its words stay readable in dark mode.
- when something other than your journal answers, the app now explains what that can mean.

## [2.0.41] - 2026-10-31

### Changed

- when the microphone is off and a call reaches your journal only through system audio, the app now tells your journal so.

## [2.0.40] - 2026-10-28

### Changed

- nothing you'll notice changes in this release.

## [2.0.39] - 2026-10-27

### Fixed

- an update could be found but then fail to download if the connection to the update server dropped just before the update began downloading. updates said "couldn't check for updates", and the app didn't try again on its own until its next scheduled check. this release fixes that.

## [2.0.38] - 2026-10-26

### Fixed

- if your setup choices went missing, the app could turn on screen, system audio, the microphone and start at login without asking. it now opens setup with all four off and keeps your journal connection. if you're updating from a version before 2.0.30, setup opens this way once.

## [2.0.37] - 2026-10-25

### Changed

- desktop activity now starts and pauses with screen, and adds window titles and page addresses to your journal unless you turn them off. in settings you can turn it off, or keep it on while paused or with screen off. if you set up before this version, desktop activity, window titles and page addresses are now on whenever screen is on, even if you'd turned them off. you can turn any of them off in settings.

## [2.0.36] - 2026-10-24

### Added

- the setup screen's night background now has gold stars, meteor trails and an aurora.

## [2.0.35] - 2026-10-22

### Fixed

- security fix: someone impersonating the update server could have supplied altered software as an update. updates now install only if they carry a valid sol pbc signature.

## [2.0.33] - 2026-10-21

### Added

- 1Password, Bitwarden, KeePass, KeePassXC, Keeper, LastPass and Proton Pass are now among the apps whose windows are kept out of your journal by default. if you set up before this version, they're added to your excluded apps once, and you can remove any of them in settings. a password manager you use inside your browser is part of the browser, so it isn't kept out.
- settings now counts down to the next save on this PC, and shows when your journal was last reached.
- a notification now tells you when your journal has been out of reach for half an hour, when intake runs into a problem, or when windows is blocking the microphone, and again once it's fixed. a short drop that fixes itself doesn't notify you.

### Changed

- the screen step in setup now says where what you share stays, and which apps are left out.
- setup now has the sun behind it, moving with the time of day, as it does on mac.

### Fixed

- security fix: when it checks for updates or connects through the relay, the solstone app no longer accepts certificates issued through emSign certificate authorities whose private keys are now public. before, someone between your computer and the update server or the relay could have posed as either one: as the update server, they could have offered an update that didn't come from sol pbc. as the relay, they could have seen the credential your computer uses with the relay, but not what goes to your journal, which travels inside a second encrypted connection that ends at your journal.
- desktop activity has been adding to your journal whether you're active or idle, or this PC is locked, beside the apps you use. its setting now says so.
- when windows privacy settings block the microphone, the tray and settings now say it needs permission, with a button to the windows setting. before, the microphone could show as on while windows was blocking it. everything else keeps going into your journal, and the microphone comes back on as soon as you allow it.
- when the app couldn't tell whether this PC was locked, that time no longer goes into your journal as locked.
- notifications now show the solstone icon beside the name, instead of a generic windows one.
- when a source runs into a problem, settings and setup now show its state without the technical message behind it.

## [2.0.32] - 2026-10-20

### Added

- you can now turn on desktop activity in settings to share the apps you use with your journal, and choose whether window titles and page addresses go too, with screen and audio off if you prefer.
- when the app can verify your journal on this PC, it connects without asking you to compare marks. other pairings keep the comparison.
- once you turn a source on during setup, pause and resume sit beside its switch. pause applies to every source you've turned on.

### Changed

- the setup steps now share the journal window's look, with progress dots, a step count, a larger level meter and a larger view of your screen.

### Fixed

- setup no longer numbers two steps "5" when it continues from your journal on this PC.
- if the app can't read your saved source choices, sources stay off and your start at login setting stays as it was. you can choose them again in settings.
- after you pair, the pairing field is empty again instead of keeping the link you just used.
- the first time you pair, setup's connect step now tells you where to find a pairing link in your journal.
- a pairing link you open while the solstone app isn't paired and settings is on the home pane now opens the journal pane, where the link is waiting, instead of leaving you on home.
- a journal window opened just as the solstone app starts now shows your journal's mark in its title, instead of "your journal".

## [2.0.31] - 2026-10-19

### Fixed

- a pairing link you open while the solstone app is already running now fills in the pairing field right away, instead of after you move to another screen.
- with settings open, "open journal" now opens your journal in its own window, instead of saying "couldn't open your journal." settings also opens now while your journal's window is open.
- a pairing link that starts the solstone app while it isn't paired now opens the journal pane, where the link is waiting, instead of the home pane.

## [2.0.30] - 2026-10-19

### Added

- you choose which sources are on. a new install starts with screen, system audio, and the microphone off, and it does not start at login until you turn that on. if you're updating, screen, system audio, and the microphone stay on, and so do your microphone settings, a pause you've set, your journal connection, and start at login. settings shows you the new switches.

### Fixed

- updated the ZIP library used by the app's updater to address security advisories.

## [2.0.28] - 2026-10-17

### Added

- you can read recent logs in settings → help and save a copy for a support report.

## [2.0.27] - 2026-10-14

### Fixed

- on a computer without Chrome, the "add to Chrome" button now opens the store page in your default browser without showing a windows error first.

## [2.0.26] - 2026-10-12

- no release notes for this version.

## [2.0.25] - 2026-10-10

- no release notes for this version.

## [2.0.24] - 2026-10-10

### Fixed

- an old wifi address no longer prevents the solstone app from refreshing your journal's current addresses through the private network.

## [2.0.23] - 2026-10-09

### Fixed

- when your journal's address changes, the solstone app now switches to the new address without pairing again, as long as it can still reach your journal another way after the change. this needs your journal to be updated too.

## [2.0.22] - 2026-10-08

### Fixed

- the question about replacing a device is now skipped when your journal lists no other paired device. it still appears when another device is listed.

## [2.0.21] - 2026-10-07

### Added

- when you pair a computer that wasn't already paired and confirm your journal's mark, the solstone app's pairing settings ask "is this replacing one of your devices?" if you choose the device it replaces, this computer continues that device's name and history, and the device you chose can no longer reach your journal. you can also keep both.

### Fixed

- if windows won't unlock this computer's saved connection to your journal, for example after your windows profile is copied to another computer, the solstone app now lets you pair again, and anything waiting to send stays on this computer. before, it stopped connecting to your journal.

## [2.0.20] - 2026-10-06

### Fixed

- a pause now lasts until you resume it, or until the time you picked runs out, even if the solstone app quits or your computer restarts. before, a restart, unlocking your computer or waking it from sleep ended the pause.

## [2.0.19] - 2026-10-05

### Fixed

- browser pages still waiting on this PC now stay here when you unpair. after you pair with a journal and confirm its mark, they go to that journal.
- a segment a journal turns away is now held back from that journal only. once you pair with a different journal and confirm its mark, the segment goes to the new journal.

## [2.0.18] - 2026-10-04

### Changed

- the solstone app no longer calls your journal "solstone". once paired, status names your journal by the two words of its mark, or says its mark is unavailable if the app can't read it. before you pair, the mark row says "your journal".

### Fixed

- when pairing doesn't go through, the solstone app now asks for a new pairing link from your journal instead of a pairing code. when it asks you to confirm your journal's mark, it now says your journal shows that mark beside the pairing link.

## [2.0.17] - 2026-10-03

### Added

- the about window now shows the system each one runs on beside the app's and your journal's versions (your journal's once it's updated too), and a copy button puts both lines on your clipboard. "report a problem" now includes those same two lines.

### Changed

- if you installed solstone with Scoop, the command that starts the app is now `solstone-app`. `solstone` is the name of the journal's command line. the start menu shortcut is still called solstone.

### Fixed

- a failed attempt to pair with another journal no longer makes the app show "not paired" while it is still connected to your existing journal.
- applying a staged update from the command line now leaves the app running after it restarts.
- links in your journal window that go to another website now open in your web browser. links within your journal stay in the journal window.

## [2.0.16] - 2026-10-02

### Fixed

- when you pair through your journal's private network and choose "that doesn't match", the app now uses that connection to remove this PC from your journal. before, removal could time out, leaving the PC listed.
- on a PC that runs Hyper-V, WSL or Docker, windows can set aside the ports the app uses to talk to itself. when that happened, opening solstone again while it was already running quietly did nothing. the app now uses ports below the range windows usually sets aside.

## [2.0.15] - 2026-10-01

### Fixed

- this is a security fix: after you pair, the app now asks you to confirm your journal's mark, and nothing waiting on this PC goes to the journal until you confirm it's your journal. before, what was waiting could start going to the journal as soon as pairing finished, before you could check the mark, even to a journal that wasn't yours. if you paired before this update, you won't be asked.

## [2.0.14] - 2026-09-30

### Changed

- segments from this PC now reach your journal with this PC's time zone attached.

## [2.0.13] - 2026-09-28

### Fixed

- security fix: when you paired this PC while your journal's private network was on, even over your own wifi, the solstone app sent your pairing link's one-time secret through the relay before checking it had reached your journal, so someone who could sit where the relay sits could have read the secret and used it to pair their own device. it now checks first that it's talking to your journal. please install this update before you pair again. if you paired this way, open your journal's network app and remove any device you don't recognize, including under "nothing added yet".

## [2.0.12] - 2026-09-26

### Fixed

- pressing pair to connect this PC to your journal no longer closes the solstone app.

## [2.0.11] - 2026-09-25

### Changed

- the solstone app now always removes a segment from this PC once your journal confirms it has it, or that you removed it from your journal, so the "keep segments" choice in local storage is gone. anything an earlier version kept goes on the first sync after this update, once your journal has confirmed it.
- the need-attention count now includes every segment set aside on this PC, not only ones since the app last started.

### Fixed

- a segment the app set aside as needing your attention is no longer removed when a later one is set aside under the same name.
- if the solstone app restarted partway through a segment, a file it saved after the restart could be dropped when an earlier one had the same name. it's now kept, and counted with the segments that need your attention.

## [2.0.10] - 2026-09-24

### Fixed

- the solstone app now removes a segment from this PC only after checking your journal's reply against this PC's copy of every file in it. before, if you set local storage to keep segments for a number of days, a segment past that many days was removed without that check, so a file added to it later could be removed before it reached your journal.
- if you set up the solstone app with its installer or winget, a portable copy from this release on (the zip download, or Scoop) no longer switches which copy starts when you sign in to windows. if an older portable copy switched it, quit the solstone app from its tray menu, update that copy (download the new zip, or run `scoop update solstone`), then open the copy you set up with the installer or winget to switch it back.

## [2.0.9] - 2026-09-23

### Changed

- a pairing link can now point at a public IPv4 address you can reach your journal at, not only one on your local network. pairing over the internet works the same way as pairing at home: the link still carries your journal's fingerprint, and this PC still checks it before trusting anything.

## [2.0.8] - 2026-09-20

### Changed

- the private-browsing setting now names only the two browsers whose private windows showed private mode in the title: Edge 153 and Firefox 156, set to English. Chrome 153 and Brave 153 don't show private mode in their titles, and other browsers are not matched, so private windows in those reach your journal. the match uses English wording, so a browser set to another language may not match. private windows you opened in Chrome, Brave or another browser before this update may already be in your journal. to keep every window of a browser out of your journal, add that browser to the excluded apps in privacy settings.

### Fixed

- the private-browsing setting no longer keeps an ordinary window out of your journal just because its page title contains "private browsing" in Firefox or the letters "tor" in Brave, as in history, inventory, storage or tutorial. those windows were kept out even though they were not private.

## [2.0.7] - 2026-09-19

### Changed

- the private-browsing setting now names the four browsers it knows, Chrome, Edge, Brave and Firefox, and says plainly that it can get the match wrong in either direction: it can miss a private window, which then reaches your journal, and it can keep out an ordinary one. to be certain about a whole app either way, add it to the excluded apps in privacy settings.
- the solstone app on windows no longer calls itself sol. settings, the about window, the window titles and the update messages all use the current name now, and the global pause shortcut is described as pausing intake rather than the app.

### Fixed

- the exclusion activity line under privacy settings now counts the right thing. it reported the frames where an excluded window was blacked out as frames kept out of your journal; those frames do reach your journal, with the window blacked out. it now leads with the frames that were kept out whole, and counts the blacked-out ones separately.
- the welcome on the settings home now shows once and then goes away. it used to stay for good on a PC you never paired with a journal.

## [2.0.6] - 2026-09-18

### Added

- pairing now shows your journal's mark when it succeeds, so you can check that this PC connected to the journal you meant.

### Fixed

- the mark comparison is now read as one clear description by screen readers.
- when something other than your journal answers where it is expected, the tray now tells you what happened instead of leaving the mismatch hidden.

## [2.0.5] - 2026-09-16

### Added

- if something other than your journal answers where it's expected, the solstone app now tells you right away, with a way to see what answered and compare its mark against your journal's own.

### Fixed

- when this PC's saved pairing stops working, the solstone app now asks you to pair again instead of staying on "waiting to sync". when your journal just can't be reached, the app still shows "waiting to sync" and keeps trying. restarting the app tries the saved pairing again.

## [2.0.4] - 2026-09-16

### Changed

- internal stability improvements.

## [2.0.3] - 2026-09-15

### Changed

- internal stability improvements.

## [2.0.2] - 2026-09-13

### Changed

- the tray now uses the held-dash mark while intake is paused.

### Fixed

- a retrying backlog now reads "waiting to sync" instead of "needs attention." the attention state is reserved for material that has been set aside.
- when pairing cannot reach your journal over your private network, the app now asks you to join the same wi-fi and try a fresh pairing code instead of showing a generic failure.

## [2.0.1] - 2026-09-11

### changed

- pairing errors now explain what went wrong and what to try next.
- the recovery action in settings and the tray menu is now called "restart intake".
- you can open a support report from the tray menu with app version and status details filled in.

## [2.0.0] - 2026-09-08

### changed

- the solstone app on windows has moved to the 2.x version line.
- what you share from windows now lands through the journal's current
  linked-device connection.

## [0.2.11] - 2026-07-16

### Fixed

- sol no longer re-sends segments your journal has already finished processing. earlier versions kept re-sending them indefinitely, spending bandwidth and CPU on work that was already done. sol removes a local copy only after your journal confirms it holds the segment; without that confirmation, the copy stays on your machine.
- sol no longer stalls waiting on large replies from your journal. anything over about a megabyte previously hung until a timeout instead of arriving.
- the private link sol uses to reach your journal now rejects malformed or oversized data cleanly instead of letting it disrupt the connection.

## [0.2.10] - 2026-07-08

### Fixed

- sol's Windows taskbar and title bar icon now keeps a cream center behind the
  mark, so the word stays readable on light, dark, and busy desktop backgrounds.
- when something needs attention, sol now gives you a restart action in the tray
  and on the home pane instead of leaving recovery to a relaunch.
- privacy exclusions now show the state sol actually saved. changes wait for the
  confirmed setting, failed saves roll back visibly, and Microsoft Store apps are
  labeled as one shared entry.

## [0.2.9] - 2026-07-04

### Fixed

- pausing and resuming observing no longer risks stopping capture permanently.
  the same applies to disk hiccups (a full disk, an antivirus briefly holding a
  file): sol now retries in the background and recovers on its own instead of
  needing a relaunch.
- what sol saves now lands on the right day and time in your journal. segments
  were previously filed under UTC, which shifted evening hours onto the next day
  for anyone west of it.
- one problematic segment can no longer hold up everything behind it. a segment
  your journal repeatedly declines is set aside and counted in health while the
  rest keep uploading.
- pairing with a different journal now cleanly stops the previous connection, so
  nothing keeps uploading to the journal you left.
- sol now reliably notices sleep, wake, and display changes. these system
  notifications previously never reached it.
- system audio keeps flowing when you switch where sound plays — headphones, a
  dock, or bluetooth.
- the video timeline inside each segment now matches the wall clock, so what you
  saw lines up with what you heard.
- if your exclusion rules ever fail to load, sol now drops those frames entirely
  rather than falling back to default rules. privacy fails closed.

### Changed

- the app now calls itself sol: sol is the app, your journal is the memory, and
  solstone is the platform it all comes from.
- a friendlier first-run introduction when sol isn't paired with a journal yet.
- audio is now stored as a single compact file per segment (about 100x smaller),
  and your pairing credentials are encrypted at rest with Windows' built-in
  protection.
- removed the start menu item from the tray that could never be enabled.

## [0.2.8] - 2026-07-02

### Fixed

- the observer now works on displays with unusual screen resolutions. some virtual
  machines and monitor modes use sizes that previously showed a "screen" source error;
  solstone now handles them automatically.
- the observer no longer flickers its status when your screen is still. a static
  screen — reading, watching, or stepped away — now stays "observing" instead of
  flipping to "starting."

### Changed

- setup now installs Microsoft's WebView2 runtime for you when it is missing, so
  solstone opens on a clean or minimal windows install without a manual step. most
  machines already have it and see no change.

## [0.2.7] - 2026-07-02

### Fixed

- the observer now starts on a clean windows machine that has never had the visual c++ runtime installed.

## [0.2.6] - 2026-07-01

### Added

- open your journal right from solstone: a new "Open Journal" entry point in the
  tray and in settings opens your paired journal in its own window, already
  signed in over your existing connection. no browser, no separate sign-in.

### Changed

- pairing your journal over the private network now uses a one-time pairing link
  your journal opens for you. there is no shared code to copy or time. pair once
  and solstone connects to your journal from anywhere: over the encrypted relay
  when you are away, and directly when you are home.
- app icon refreshed to the current sol mark.

### Fixed

- the pending count on the home pane no longer freezes partway through an
  upload; it now counts down as each item finishes.
- settings no longer flickers every second; it now only redraws when something
  on the screen actually changes.

## [0.2.5] - 2026-06-28

### Added

- reach your journal from anywhere. when your journal has private network access
  turned on, solstone now connects to it over the encrypted relay while you're
  away from home, not only on the same wi-fi. it keeps using a direct connection
  when you're home and switches to the relay when you're not, with nothing to set
  up beyond pairing. the relay only carries sealed traffic between your device and
  your journal; it never sees what's inside.

## [0.2.4] - 2026-06-25

### Added

- a home section in settings: a status overview (what solstone is doing, your
  journal, your sources) plus quick actions in one place: pause or resume, pair
  your journal, open your local folder, and check for updates.

### Changed

- settings now has a section menu down the left side, like Windows Settings,
  instead of one long scroll. pick a section to jump straight to it, and the
  window reflows as you resize it, collapsing the menu to a button when narrow.
- settings feels more at home on Windows 11: native scrollbars, keyboard focus
  rings, your accent color, and rounded controls.
- the status view is clearer and more honest: it shows "stored on this pc" with
  an open-folder button instead of an internal path, tells you when you are not
  yet paired instead of a confusing "0 delivered", shows each source's state as a
  simple label, and lists apps by their friendly names when you exclude them.

### Fixed

- drop-down menus stay open long enough to pick an option. they could close
  before your click landed.
- you can now select and copy your local storage path.

## [0.2.3] - 2026-06-24

### Changed

- Settings and About now feel native to Windows 11: they use the Windows system
  font, follow your light or dark mode, sit over a soft translucent backdrop, and
  use native scrollbars.
- these windows no longer act like web pages: right-click menus, rubber-band
  scroll, pinch zoom, and keyboard zoom stay out of your way.

## [0.2.2] - 2026-06-24

### Added

- the tray icon now shows whether your data is reaching your journal: a full sun
  when you're observing and connected, a half sun when you're observing but not
  connected to a journal yet (so "observing" never overstates what's happening).

### Changed

- the app is now named "solstone" (lowercase) everywhere you see it — taskbar,
  Start menu, installer — to match the brand.
- a new rounded app icon, built for Windows (rounded tile, sharp at every size).
- crisper tray icon at small sizes.
- opening solstone now brings up the Settings window so you can see it's running,
  instead of quietly going to the tray. (launching at login still stays quiet in
  the tray.)

## [0.2.1] - 2026-06-24

### Fixed

- Settings and About now open correctly. in 0.2.0 these windows could come up
  blank; they now show as intended, so you can pair to your journal and manage
  observing from Settings.

### Changed

- the update check is now a bare request for the version manifest — it carries
  nothing about the version you have or your install. it was already private; this
  trims the last detail off the wire.

### Added

- a local diagnostic log under your Solstone app data, to make support easier. it
  stays on your machine — nothing is ever sent anywhere — and it records only
  events and errors, never the contents of what's observed.

## [0.2.0] - 2026-06-23

### Added

- solstone now runs on Windows. it lives in your tray, pairs to your journal from a
  pairing link, and observes your screen and audio alongside you, sending what it
  observes to your journal over a private, signed connection.
- the installer is signed by sol pbc, so Windows can verify it came from us. it
  installs just for you, with no admin prompt.
- sensitive apps and private-browsing windows are left out of what's observed by
  default. you decide what's included from Settings.
- you're in control of observing from the tray and Settings: pause for a set time or
  until you resume (with a global hotkey), stop entirely, pick which microphone is
  used or turn the mic off, and set how long already-delivered data stays cached on
  your machine before it's cleared.
- solstone keeps itself up to date over a signed, private channel. the update check
  carries no identifier about you or your machine and reaches only solstone's own
  update service. an Updates section in Settings lets you check now, set how often to
  check, download in the background, and see when it last checked.
