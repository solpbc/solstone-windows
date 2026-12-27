// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// FlaUI/UIA3 smoke driver for the installed observer.
//
// The acceptance oracle is the health dump, NOT the webview DOM:
//   Tier 0  poll the health endpoint (loopback /healthz) against the contract's
//           token vocabulary until observing, or strict fresh all-off readiness.
//   Tier 1  drive the native tray icon + menu by AutomationId (Tauri exposes
//           these on the Win32/UIA surface) and confirm the Settings window.
//   Tier 2  webview data-automation-id is best-effort; the green path must NOT
//           depend on Chromium UIA resolving.
//
// AutomationIds + the observing token come from the committed
// automation-contract.json (the single source of truth) — never hardcoded:
//   - element ids live under "automation_ids"
//   - the observing token is the matching value in "state_tokens.app_phase",
//     compared against the "app_state" field of the health dump (the field and
//     the token group have different names on purpose).
//
// Modes:
//   (default)        await observing (Tier 0), do the Tier-1 interaction, exit 0.
//   --fresh-state    require ready/all-off and the initial setup step.
//   --fail-inject    await active system audio and render, then its loss.
//   --stop-audio PID with --fail-inject, interrupt Windows Audio for this test.
//   --skip-tier1     run only the deterministic health/render gate.
//   --tier1-only     run only the bounded advisory FlaUI/UIA native-chrome pass.
//   --open-journal-only
//                    invoke tray -> Open Journal for the live journal-window harness.
//                    This is only a trigger; the PowerShell/mock transcript decides.
//   --selftest       run the pure decision logic (contract parse, token match,
//                    fail-inject decision) with no live target -> exit 0/non-0.

using System;
using System.Diagnostics;
using System.ServiceProcess;
using Map = System.Collections.Generic.Dictionary<string, object>;
using System.IO;
using System.IO.Pipes;
using System.Linq;
using System.Net;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using FlaUI.Core;
using FlaUI.Core.AutomationElements;
using FlaUI.UIA3;

namespace Solstone.Harness
{
    internal static class Program
    {
        // Distinct, documented exit codes.
        private const int Ok = 0;
        private const int TimeoutNotObserving = 2;
        private const int Tier1WindowNotFound = 3;
        private const int InjectionSkipped = 3;
        private const int NoAudioDrop = 4;
        private const int ContractIdMissing = 5;
        private const int SelftestFailed = 6;
        private const int UsageError = 7;
        private const int Exception = 10;
        private const int ViewNotRendered = 11;

        private static string LastState = "(none)";

        private static int Main(string[] args)
        {
            try
            {
                var opts = Options.Parse(args);
                if (opts == null) return UsageError;

                if (opts.Selftest) return Selftest();

                var contract = Contract.Load(opts.ContractPath);
                HealthEndpoint? endpoint;
                if (!string.IsNullOrEmpty(opts.HealthPipe))
                {
                    var path = contract.HealthPath() ?? "/healthz";
                    endpoint = HealthEndpoint.ForPipe(opts.HealthPipe, path);
                }
                else if (!string.IsNullOrEmpty(opts.HealthUrl))
                {
                    endpoint = HealthEndpoint.ForTcp(opts.HealthUrl);
                }
                else
                {
                    endpoint = contract.ResolveHealthEndpoint();
                    if (endpoint == null)
                    {
                        Console.Error.WriteLine("[driver] contract has no valid health endpoint; pass --health-pipe or --health-url");
                        return UsageError;
                    }
                }
                opts.ResolvedEndpoint = endpoint;
                var observing = contract.ObservingToken(); // from state_tokens.app_phase
                Log($"observing token = '{observing}'; health endpoint = {endpoint.Describe()}; timeout = {opts.TimeoutSecs}s");

                if (opts.OpenJournalOnly)
                {
                    if (OpenJournalTrigger(contract))
                    {
                        Log("OK (trigger only): tray -> Open Journal invoked");
                    }
                    else
                    {
                        Log("WARN (trigger only): tray -> Open Journal was not reachable; transcript gate will decide");
                    }
                    return Ok;
                }

                if (opts.Tier1Only)
                {
                    var tier1 = Tier1InteractionAdvisory(contract, opts.Tier1TimeoutSecs);
                    if (tier1 == Ok)
                    {
                        Log("OK (Tier 1 advisory): tray -> Open Settings -> Settings window resolved by AutomationId");
                    }
                    else
                    {
                        Log("WARN (Tier 1 advisory): native-chrome interaction did not complete");
                    }
                    // UIA can leave COM helper threads behind after an advisory
                    // timeout; tier1-only is a wrapper mode, so terminate hard.
                    Environment.Exit(Ok);
                    return Ok;
                }

                if (opts.FailInject)
                {
                    if (!endpoint.IsNamedPipe)
                    {
                        Log("FAIL: injection requires a named pipe to verify the health process");
                        return UsageError;
                    }
                    endpoint.ServerPid = opts.StopAudioPid;
                    return CheckAudioDrop(
                        predicate => PollUntil(opts, predicate), observing,
                        opts.RenderView, contract.RenderedToken(),
                        opts.StopAudioPid == 0 ? null : InterruptAudio);
                }

                // Fresh proof requires ready, all-off state; capture checks still
                // require observing after deliberate owner opt-in.
                if (!PollUntil(opts, dump => opts.FreshState
                    ? Health.FreshState(dump)
                    : Health.AppState(dump) == observing))
                {
                    Log($"FAIL: expected {(opts.FreshState ? "fresh all-off readiness" : observing)} within {opts.TimeoutSecs}s (last = '{LastState}')");
                    return TimeoutNotObserving;
                }
                Log(opts.FreshState ? "OK (Tier 0): fresh all-off readiness" : "OK (Tier 0): health dump reports observing");

                // Tier R render gate (LOAD-BEARING): the view opened via --open-view
                // must report it rendered OUR UI -- the per-view beacon
                // (`views.<label>` == rendered) on /healthz, which only our own
                // renderer can fire and only after stamping the contract window root.
                // A webview that loads the dev-server error page or a blank window
                // never fires it, so this catches the 0.2.0 custom-protocol class that
                // the old "window resolved" Tier-1 missed. Launch the app with
                // `--open-view <view>` so the view actually opens.
                var rendered = contract.RenderedToken();
                if (!PollUntil(opts, dump => Health.ViewState(dump, opts.RenderView) == rendered
                    && (!opts.FreshState || Health.FreshState(dump))))
                {
                    Log($"FAIL (Tier R): view '{opts.RenderView}' never reached '{rendered}' within {opts.TimeoutSecs}s -- the webview did not load our UI (is the app launched with --open-view {opts.RenderView}? is --features custom-protocol set?)");
                    return ViewNotRendered;
                }
                Log($"OK (Tier R): view '{opts.RenderView}' rendered our UI ('{rendered}')");

                // Tier 1 native-chrome (ADVISORY): --open-view already opened the view
                // deterministically, so a tray-menu miss here is informational, never
                // fatal. The gate is Tier 0 (selected readiness) + Tier R (our UI rendered).
                if (opts.SkipTier1)
                {
                    Log("SKIP (Tier 1 advisory): native-chrome interaction is separate from the gate");
                }
                else if (Tier1InteractionAdvisory(contract, opts.Tier1TimeoutSecs) == Ok)
                {
                    Log("OK (Tier 1): tray -> Open Settings -> Settings window resolved by AutomationId");
                }
                else
                {
                    Log("WARN (Tier 1, advisory): native-chrome interaction did not complete; Tier-0 + Tier-R are the gate");
                }
                return Ok;
            }
            catch (Exception ex)
            {
                Log("EXCEPTION");
                Log(ex.ToString());
                return Exception;
            }
        }

        private static int CheckAudioDrop(Func<Func<string, bool>, bool> poll,
            string observing, string view, string rendered, Func<Func<int>, int>? interrupt)
        {
            if (!poll(dump => Health.AudioState(dump, observing, false)
                && Health.ViewState(dump, view) == rendered))
            {
                Log("FAIL: expected active system audio and a rendered view. Enable system audio alone for this check.");
                return TimeoutNotObserving;
            }

            Log("System audio active and view rendered. Waiting for audio interruption.");
            int CheckDrop()
            {
                if (poll(dump => Health.AudioState(dump, observing, true))) return Ok;
                Log($"FAIL: no confirmed system audio drop (last state '{LastState}'). Another active source can keep the app observing.");
                return NoAudioDrop;
            }
            return interrupt == null ? CheckDrop() : interrupt(CheckDrop);
        }

        private static int InterruptAudio(Func<int> check)
        {
            using var audio = new ServiceController("Audiosrv");
            var limit = TimeSpan.FromSeconds(20);
            var attempted = false;
            try
            {
                try
                {
                    if (audio.Status != ServiceControllerStatus.Running || !audio.CanStop ||
                        audio.DependentServices.Any(s => s.Status != ServiceControllerStatus.Stopped))
                    {
                        Log("SKIPPED: Windows Audio cannot be stopped independently");
                        return InjectionSkipped;
                    }
                    attempted = true;
                    audio.Stop();
                    audio.WaitForStatus(ServiceControllerStatus.Stopped, limit);
                }
                catch (Exception ex) when (ex is InvalidOperationException || ex is System.ComponentModel.Win32Exception)
                {
                    Log("SKIPPED: could not stop Windows Audio: " + ex.Message);
                    return InjectionSkipped;
                }
                var result = check();
                audio.Refresh();
                if (audio.Status != ServiceControllerStatus.Stopped)
                    throw new InvalidOperationException("Windows Audio restarted during the check");
                return result;
            }
            finally
            {
                if (attempted)
                {
                    audio.Refresh();
                    if (audio.Status == ServiceControllerStatus.StopPending)
                        audio.WaitForStatus(ServiceControllerStatus.Stopped, limit);
                    if (audio.Status == ServiceControllerStatus.Stopped) audio.Start();
                    audio.WaitForStatus(ServiceControllerStatus.Running, limit);
                }
            }
        }

        private static int Tier1InteractionAdvisory(Contract contract, int timeoutSecs)
        {
            var boundedTimeout = Math.Max(5, timeoutSecs);
            var task = Task.Run(() => Tier1Interaction(contract));
            try
            {
                if (!task.Wait(TimeSpan.FromSeconds(boundedTimeout)))
                {
                    Log($"Tier 1: timed out after {boundedTimeout}s");
                    return Tier1WindowNotFound;
                }
                return task.Result;
            }
            catch (AggregateException ex)
            {
                Log("Tier 1: exception during UIA interaction");
                Log(ex.GetBaseException().ToString());
                return Tier1WindowNotFound;
            }
        }

        private static bool PollUntil(Options opts, Func<string, bool> predicate)
        {
            var deadline = DateTime.UtcNow.AddSeconds(opts.TimeoutSecs);
            while (DateTime.UtcNow < deadline)
            {
                var dump = Health.Fetch(opts.ResolvedEndpoint!);
                if (dump != null)
                {
                    LastState = Health.AppState(dump) ?? "(none)";
                    if (predicate(dump)) return true;
                }
                Thread.Sleep(1000);
            }
            return false;
        }

        // ---- Tier 1: native chrome via FlaUI/UIA3 -------------------------------

        private static int Tier1Interaction(Contract contract)
        {
            var settingsRootId = contract.AutomationId("settings.window.root");
            if (settingsRootId == null) return ContractIdMissing;

            using (var automation = new UIA3Automation())
            {
                var desktop = automation.GetDesktop();

                if (!InvokeTrayMenuItem(contract, desktop, "tray.menu.openSettings", "Open Settings"))
                {
                    return Tier1WindowNotFound;
                }

                var window = FindByAutomationId(desktop, settingsRootId, TimeSpan.FromSeconds(5));
                if (window == null)
                {
                    Log($"Tier 1: Settings window '{settingsRootId}' did not appear after Open Settings");
                    return Tier1WindowNotFound;
                }
                return Ok;
            }
        }

        private static bool OpenJournalTrigger(Contract contract)
        {
            using (var automation = new UIA3Automation())
            {
                return InvokeTrayMenuItem(
                    contract,
                    automation.GetDesktop(),
                    "tray.menu.openJournal",
                    "Open Journal");
            }
        }

        private static bool InvokeTrayMenuItem(Contract contract, AutomationElement desktop, string contractKey, string label)
        {
            var id = contract.AutomationId(contractKey);
            if (id == null)
            {
                Log($"Tier 1: contract key '{contractKey}' is missing");
                return false;
            }

            // The tray context menu, once open, is a top-level popup; find the
            // menu item by AutomationId. Tray automation varies by Windows build -
            // if the item isn't reachable headlessly the caller reports honestly.
            var item = FindByAutomationId(desktop, id, TimeSpan.FromSeconds(3));
            if (item == null)
            {
                Log($"Tier 1: '{id}' not on the UIA surface (tray menu may need interactive opening on this build)");
                return false;
            }

            try { item.AsMenuItem()?.Invoke(); return true; }
            catch { try { item.Click(); return true; } catch { Log($"Tier 1: could not invoke '{label}'"); return false; } }
        }

        private static AutomationElement? FindByAutomationId(AutomationElement root, string id, TimeSpan timeout)
        {
            var deadline = DateTime.UtcNow.Add(timeout);
            while (DateTime.UtcNow < deadline)
            {
                var found = root.FindFirstDescendant(cf => cf.ByAutomationId(id));
                if (found != null) return found;
                Thread.Sleep(250);
            }
            return null;
        }

        // ---- Selftest: pure decision logic, no live target ---------------------

        private static int Selftest()
        {
            int failures = 0;

            var c = Contract.Parse(SampleContractJson());
            failures += Expect("observing token", c.ObservingToken() == "observing");
            failures += Expect("automation id lookup", c.AutomationId("settings.window.root") == "settings.window.root");
            failures += Expect("journal tray id lookup", c.AutomationId("tray.menu.openJournal") == "tray.menu.openJournal");
            failures += Expect("missing id -> null", c.AutomationId("does.not.exist") == null);

            var observingDump = "{\"app_state\":\"observing\",\"sources\":[]}";
            var startingDump = "{\"app_state\":\"starting\",\"sources\":[]}";
            failures += Expect("app_state extract (observing)", Health.AppState(observingDump) == "observing");
            failures += Expect("app_state extract (starting)", Health.AppState(startingDump) == "starting");

            var fresh = "{\"app_state\":\"idle\",\"engine_ready\":true,\"segment_dir\":null,"
                + "\"pump_degraded\":false,\"storage\":null,\"pause\":null,\"listener_faults\":{\"health\":null,\"control\":null},"
                + "\"setup\":{\"mic\":false,\"system_audio\":false,\"screen\":false,\"desktop_activity\":false,\"start_at_login\":false,\"wizard\":\"mic\",\"failed_sources\":[],\"wizard_save_failed\":false,\"pending_wizard\":null,\"notice_save_failed\":false,\"login_apply_failed\":false},"
                + "\"sources\":[{\"kind\":\"mic\",\"status\":\"inactive\"},{\"kind\":\"system_audio\",\"status\":\"inactive\"},{\"kind\":\"screen\",\"status\":\"inactive\"},{\"kind\":\"desktop_activity\",\"status\":\"inactive\"}]}";
            failures += Expect("fresh: ready all-off", Health.FreshState(fresh));
            failures += Expect("fresh: missing body rejected", !Health.FreshState(null));
            failures += Expect("fresh: malformed rejected", !Health.FreshState("{"));
            failures += Expect("fresh: idle alone rejected", !Health.FreshState("{\"app_state\":\"idle\"}"));
            failures += Expect("fresh: engine not ready rejected", !Health.FreshState(fresh.Replace("\"engine_ready\":true", "\"engine_ready\":false")));
            failures += Expect("fresh: observing rejected", !Health.FreshState(fresh.Replace("\"idle\"", "\"observing\"")));
            failures += Expect("fresh: segment rejected", !Health.FreshState(fresh.Replace("\"segment_dir\":null", "\"segment_dir\":\"media\"")));
            foreach (var key in new[] { "storage", "pause", "health", "control", "pending_wizard" })
            {
                failures += Expect("fresh: fault " + key + " rejected", !Health.FreshState(fresh.Replace("\"" + key + "\":null", "\"" + key + "\":{}")));
                failures += Expect("fresh: missing " + key + " rejected", !Health.FreshState(fresh.Replace("\"" + key + "\":null", "\"missing_" + key + "\":null")));
            }
            foreach (var key in new[] { "pump_degraded", "login_apply_failed", "wizard_save_failed", "notice_save_failed" })
            {
                failures += Expect("fresh: fault " + key + " rejected", !Health.FreshState(fresh.Replace("\"" + key + "\":false", "\"" + key + "\":true")));
                failures += Expect("fresh: missing " + key + " rejected", !Health.FreshState(fresh.Replace("\"" + key + "\":false", "\"missing_" + key + "\":false")));
            }
            foreach (var invalid in new[] { "null", "{}", "[{}]", "false" })
                failures += Expect("fresh: invalid failed_sources " + invalid + " rejected", !Health.FreshState(fresh.Replace("\"failed_sources\":[]", "\"failed_sources\":" + invalid)));
            failures += Expect("fresh: missing failed_sources rejected", !Health.FreshState(fresh.Replace("\"failed_sources\":[],", "")));
            foreach (var key in new[] { "mic", "system_audio", "screen", "desktop_activity", "start_at_login" })
            {
                failures += Expect("fresh: enabled " + key + " rejected", !Health.FreshState(fresh.Replace("\"" + key + "\":false", "\"" + key + "\":true")));
                failures += Expect("fresh: missing " + key + " rejected", !Health.FreshState(fresh.Replace("\"" + key + "\":false,", "")));
            }
            failures += Expect("fresh: wizard bypass rejected", !Health.FreshState(fresh.Replace("\"wizard\":\"mic\"", "\"wizard\":\"done\"")));
            failures += Expect("fresh: active source rejected", !Health.FreshState(fresh.Replace("\"inactive\"", "\"active\"")));
            failures += Expect("fresh: active desktop_activity rejected", !Health.FreshState(fresh.Replace("{\"kind\":\"desktop_activity\",\"status\":\"inactive\"}", "{\"kind\":\"desktop_activity\",\"status\":\"active\"}")));
            failures += Expect("fresh: duplicate source rejected", !Health.FreshState(fresh.Replace("\"kind\":\"screen\"", "\"kind\":\"mic\"")));
            failures += Expect("fresh: absent source rejected", !Health.FreshState(fresh.Replace(",{\"kind\":\"screen\",\"status\":\"inactive\"}", "")));

            // Tier-R render-gate logic: the rendered token + views extraction.
            failures += Expect("rendered token", c.RenderedToken() == "rendered");
            var renderedDump = "{\"app_state\":\"observing\",\"views\":{\"settings\":\"rendered\"}}";
            var pendingDump = "{\"app_state\":\"observing\",\"views\":{\"settings\":\"pending\"}}";
            var noViewsDump = "{\"app_state\":\"observing\"}";
            failures += Expect("view state (rendered)", Health.ViewState(renderedDump, "settings") == "rendered");
            failures += Expect("view state (pending)", Health.ViewState(pendingDump, "settings") == "pending");
            failures += Expect("view state (no views map -> null)", Health.ViewState(noViewsDump, "settings") == null);
            failures += Expect("view state (absent key -> null)", Health.ViewState(renderedDump, "about") == null);

            var active = fresh.Replace("\"idle\"", "\"observing\"")
                .Replace("\"system_audio\":false", "\"system_audio\":true")
                .Replace("\"system_audio\",\"status\":\"inactive\"", "\"system_audio\",\"status\":\"active\"")
                .Replace("\"app_state\":", "\"views\":{\"settings\":\"rendered\"},\"app_state\":");
            var lost = active.Replace("\"active\"", "\"no_input_device\"").Replace("\"observing\"", "\"idle\"");
            var retry = active.Replace("\"active\"", "\"inactive\"").Replace("\"observing\"", "\"starting\"");
            var fault = active.Replace("\"active\"", "\"faulted\",\"reason\":\"unknown\",\"detail\":\"audio\"")
                .Replace("\"observing\"", "\"error\"");
            int Run(string before, params string[] after)
            {
                bool stopped = false;
                return CheckAudioDrop(test => stopped ? after.Any(test) : test(before),
                    c.ObservingToken(), "settings", c.RenderedToken(), check =>
                    {
                        if (stopped) throw new InvalidOperationException("duplicate interruption");
                        stopped = true;
                        return check();
                    });
            }
            failures += Expect("audio: immediate loss", Run(active, lost) == Ok);
            failures += Expect("audio: delayed retry", Run(active, active, retry) == Ok);
            failures += Expect("audio: fault", Run(active, fault) == Ok);
            string WithScreen(string dump) => dump.Replace("\"screen\":false", "\"screen\":true");
            string Recording(string dump) => WithScreen(dump)
                .Replace("\"screen\",\"status\":\"inactive\"", "\"screen\",\"status\":\"active\"");
            failures += Expect("audio: fault while screen active", Run(Recording(active), Recording(fault)) == Ok);
            failures += Expect("audio: screen starting", Run(WithScreen(active), WithScreen(lost).Replace("idle", "starting")) == Ok);
            failures += Expect("audio: standalone needs both states",
                CheckAudioDrop(test => test(lost), "observing", "settings", "rendered", null) == TimeoutNotObserving);
            foreach (var before in new[] { fresh, lost, active.Replace("rendered", "pending"),
                active.Replace("\"active\"", "\"inactive\""), active.Replace("\"system_audio\":true", "\"system_audio\":false") })
                failures += Expect("audio: invalid precondition", Run(before, lost) == TimeoutNotObserving);
            foreach (var after in new[] { active, "", "{", "{}", "null", lost.Replace("app_state", "other"),
                lost.Replace("\"idle\"", "null"), lost.Replace("\"idle\"", "42"), lost.Replace("idle", "paused"),
                lost.Replace("idle", "unknown"), lost.Replace("\"system_audio\":true", "\"system_audio\":false"),
                lost.Replace("\"mic\"", "\"system_audio\""), retry.Replace("\"starting\"", "\"error\""),
                fault.Replace("\"storage\":null", "\"storage\":{}"), fault.Replace("unknown", "write_failed"),
                WithScreen(lost), Recording(retry), Recording(lost), Recording(lost.Replace("idle", "observing")) })
                failures += Expect("audio: unproved drop", Run(active, after) == NoAudioDrop);
            foreach (var mode in new[] { "--selftest", "--tier1-only", "--open-journal-only", "--fresh-state" })
                failures += Expect("audio: reject " + mode,
                    Options.Parse(new[] { "--contract", "c.json", "--fail-inject", mode }) == null);

            failures += Expect("sample contract has no compiled health endpoint", c.ResolveHealthEndpoint() == null);
            var tcpContract = Contract.Parse(
                "{\"_generated\":\"x\",\"automation_ids\":{\"settings.window.root\":\"settings.window.root\"},"
                + "\"state_tokens\":{\"app_phase\":[\"observing\"],\"view_render_state\":[\"rendered\"]},"
                + "\"endpoints\":{\"health\":{\"host\":\"127.0.0.1\",\"port\":9,\"path\":\"/healthz\"}}}");
            failures += Expect(
                "health url from legacy tcp endpoints",
                tcpContract.HealthUrl() == "http://127.0.0.1:9/healthz");
            var pipeContract = Contract.Parse(
                "{\"_generated\":\"x\",\"automation_ids\":{\"settings.window.root\":\"settings.window.root\"},"
                + "\"state_tokens\":{\"app_phase\":[\"observing\"],\"view_render_state\":[\"rendered\"]},"
                + "\"endpoints\":{\"health\":{\"path\":\"/healthz\",\"pipe_prefix\":\"\\\\\\\\.\\\\pipe\\\\solstone-windows-health-\",\"scope\":\"user_session\",\"transport\":\"named_pipe\"}}}");
            var pipeEp = pipeContract.ResolveHealthEndpoint("S-1-5-21-1-2-3-1001", 1);
            failures += Expect(
                "health pipe resolved from named_pipe contract",
                pipeEp != null && pipeEp.IsNamedPipe
                    && pipeEp.PipeName == "\\\\.\\pipe\\solstone-windows-health-S-1-5-21-1-2-3-1001-1"
                    && pipeEp.Path == "/healthz");
            var badPrefixContract = Contract.Parse(
                "{\"_generated\":\"x\",\"automation_ids\":{\"settings.window.root\":\"settings.window.root\"},"
                + "\"state_tokens\":{\"app_phase\":[\"observing\"],\"view_render_state\":[\"rendered\"]},"
                + "\"endpoints\":{\"health\":{\"path\":\"/healthz\",\"pipe_prefix\":\"not-a-pipe-\",\"scope\":\"user_session\",\"transport\":\"named_pipe\"}}}");
            failures += Expect("malformed pipe_prefix rejected", badPrefixContract.ResolveHealthEndpoint("S-1-5-1", 1) == null);
            var badScopeContract = Contract.Parse(
                "{\"_generated\":\"x\",\"automation_ids\":{\"settings.window.root\":\"settings.window.root\"},"
                + "\"state_tokens\":{\"app_phase\":[\"observing\"],\"view_render_state\":[\"rendered\"]},"
                + "\"endpoints\":{\"health\":{\"path\":\"/healthz\",\"pipe_prefix\":\"\\\\\\\\.\\\\pipe\\\\solstone-windows-health-\",\"scope\":\"machine\",\"transport\":\"named_pipe\"}}}");
            failures += Expect("unexpected pipe scope rejected", badScopeContract.ResolveHealthEndpoint("S-1-5-1", 1) == null);
            var badPathContract = Contract.Parse(
                "{\"_generated\":\"x\",\"automation_ids\":{\"settings.window.root\":\"settings.window.root\"},"
                + "\"state_tokens\":{\"app_phase\":[\"observing\"],\"view_render_state\":[\"rendered\"]},"
                + "\"endpoints\":{\"health\":{\"path\":\"/other\",\"pipe_prefix\":\"\\\\\\\\.\\\\pipe\\\\solstone-windows-health-\",\"scope\":\"user_session\",\"transport\":\"named_pipe\"}}}");
            failures += Expect("unexpected pipe path rejected", badPathContract.ResolveHealthEndpoint("S-1-5-1", 1) == null);
            var bothFlags = Options.Parse(new[] { "--contract", "c.json", "--health-url", "http://127.0.0.1:9/healthz", "--health-pipe", "\\\\.\\pipe\\p" });
            failures += Expect("--health-url and --health-pipe mutually exclusive", bothFlags == null);
            var pipeFlagOnly = Options.Parse(new[] { "--contract", "c.json", "--health-pipe", "\\\\.\\pipe\\p" });
            failures += Expect("--health-pipe accepted alone", pipeFlagOnly != null && pipeFlagOnly.HealthPipe == "\\\\.\\pipe\\p");
            var utf8Body = Encoding.UTF8.GetBytes("{\"user\":\"caf\u00e9-\u65e5\u672c\"}");
            var utf8Head = Encoding.ASCII.GetBytes("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: " + utf8Body.Length + "\r\n\r\n");
            var utf8Raw = new byte[utf8Head.Length + utf8Body.Length];
            Buffer.BlockCopy(utf8Head, 0, utf8Raw, 0, utf8Head.Length);
            Buffer.BlockCopy(utf8Body, 0, utf8Raw, utf8Head.Length, utf8Body.Length);
            failures += Expect("raw byte Content-Length decodes non-ASCII UTF-8", Health.ParseHttpBodyBytes(utf8Raw) == "{\"user\":\"caf\u00e9-\u65e5\u672c\"}");
            var truncRaw = new byte[utf8Raw.Length - 1];
            Buffer.BlockCopy(utf8Raw, 0, truncRaw, 0, truncRaw.Length);
            failures += Expect("truncated Content-Length rejected", Health.ParseHttpBodyBytes(truncRaw) == null);

            if (failures == 0) { Log("SELFTEST OK"); return Ok; }
            Log($"SELFTEST FAILED ({failures} checks)");
            return SelftestFailed;
        }

        private static int Expect(string name, bool cond)
        {
            Log((cond ? "ok   " : "FAIL ") + name);
            return cond ? 0 : 1;
        }

        private static string SampleContractJson()
        {
            return "{\"_generated\":\"x\",\"automation_ids\":{\"settings.window.root\":\"settings.window.root\","
                 + "\"tray.menu.openJournal\":\"tray.menu.openJournal\"},"
                 + "\"state_tokens\":{\"app_phase\":[\"error\",\"idle\",\"observing\",\"paused\",\"starting\"],"
                 + "\"view_render_state\":[\"pending\",\"rendered\"]}}";
        }

        private static void Log(string line) => Console.WriteLine("[driver] " + line);
    }

    internal sealed class Options
    {
        public string ContractPath = "";
        public string HealthUrl = "";
        public string HealthPipe = "";
        public HealthEndpoint? ResolvedEndpoint;
        public int TimeoutSecs = 60;
        public bool FailInject;
        public uint StopAudioPid;
        public bool FreshState;
        public bool Selftest;
        public bool SkipTier1;
        public bool Tier1Only;
        public bool OpenJournalOnly;
        public int Tier1TimeoutSecs = 15;
        public string RenderView = "settings";

        public static Options? Parse(string[] args)
        {
            var o = new Options();
            for (int i = 0; i < args.Length; i++)
            {
                switch (args[i])
                {
                    case "--contract": o.ContractPath = Next(args, ref i); break;
                    case "--health-url": o.HealthUrl = Next(args, ref i); break;
                    case "--health-pipe": o.HealthPipe = Next(args, ref i); break;
                    case "--timeout-secs": o.TimeoutSecs = int.Parse(Next(args, ref i)); break;
                    case "--fail-inject": o.FailInject = true; break;
                    case "--stop-audio":
                        if (!uint.TryParse(Next(args, ref i), out o.StopAudioPid) || o.StopAudioPid == 0)
                            return null;
                        break;
                    case "--fresh-state": o.FreshState = true; break;
                    case "--selftest": o.Selftest = true; break;
                    case "--skip-tier1": o.SkipTier1 = true; break;
                    case "--tier1-only": o.Tier1Only = true; break;
                    case "--open-journal-only": o.OpenJournalOnly = true; break;
                    case "--tier1-timeout-secs": o.Tier1TimeoutSecs = int.Parse(Next(args, ref i)); break;
                    case "--render-view": o.RenderView = Next(args, ref i); break;
                    default:
                        Console.Error.WriteLine($"[driver] unknown arg '{args[i]}'");
                        Console.Error.WriteLine("usage: solstone-driver --contract <path> [--health-pipe <pipe> | --health-url <url>] [--timeout-secs N] [--render-view settings|about] [--skip-tier1] [--tier1-only] [--open-journal-only] [--tier1-timeout-secs N] [--fail-inject [--stop-audio PID] | --fresh-state] | --selftest");
                        return null;
                }
            }
            if (!string.IsNullOrEmpty(o.HealthUrl) && !string.IsNullOrEmpty(o.HealthPipe))
            {
                Console.Error.WriteLine("[driver] --health-url and --health-pipe cannot be used together");
                return null;
            }
            if ((o.FailInject && (o.FreshState || o.Selftest || o.Tier1Only || o.OpenJournalOnly)) ||
                (o.StopAudioPid != 0 && !o.FailInject))
            {
                Console.Error.WriteLine("[driver] audio interruption requires --fail-inject without another test mode");
                return null;
            }
            if (!o.Selftest && string.IsNullOrEmpty(o.ContractPath))
            {
                Console.Error.WriteLine("[driver] --contract <path-to-automation-contract.json> is required (or use --selftest)");
                return null;
            }
            return o;
        }

        private static string Next(string[] args, ref int i)
        {
            if (i + 1 >= args.Length || args[i + 1].StartsWith("--", StringComparison.Ordinal))
                throw new ArgumentException("missing value for " + args[i]);
            return args[++i];
        }
    }

    internal sealed class HealthEndpoint
    {
        public bool IsNamedPipe { get; }
        public uint ServerPid;
        public string PipeName { get; }
        public string Path { get; }
        public string Url { get; }

        private HealthEndpoint(bool isNamedPipe, string pipeName, string path, string url)
        {
            IsNamedPipe = isNamedPipe;
            PipeName = pipeName;
            Path = path;
            Url = url;
        }

        public static HealthEndpoint ForPipe(string pipeName, string path)
            => new HealthEndpoint(true, pipeName, string.IsNullOrEmpty(path) ? "/healthz" : path, "");

        public static HealthEndpoint ForTcp(string url)
            => new HealthEndpoint(false, "", "", url);

        public string Describe() => IsNamedPipe ? PipeName + " " + Path : Url;
    }

    internal sealed class Contract
    {
        private const string PipeDevicePrefix = "\\\\.\\pipe\\";
        private readonly System.Collections.Generic.Dictionary<string, object> _ids;
        private readonly object[] _appPhase;
        private readonly object[] _viewRenderState;
        private readonly string _healthUrl;
        private readonly string _healthPipePrefix;
        private readonly string _healthPath;

        private Contract(
            System.Collections.Generic.Dictionary<string, object> ids,
            object[] appPhase,
            object[] viewRenderState,
            string healthUrl,
            string healthPipePrefix,
            string healthPath)
        {
            _ids = ids;
            _appPhase = appPhase;
            _viewRenderState = viewRenderState;
            _healthUrl = healthUrl;
            _healthPipePrefix = healthPipePrefix;
            _healthPath = healthPath;
        }

        public string? HealthUrl()
        {
            return string.IsNullOrEmpty(_healthUrl) ? null : _healthUrl;
        }

        public string? HealthPath()
        {
            return string.IsNullOrEmpty(_healthPath) ? null : _healthPath;
        }

        public HealthEndpoint? ResolveHealthEndpoint()
        {
            if (!string.IsNullOrEmpty(_healthPipePrefix))
            {
                var sid = WindowsIdentity.GetCurrent().User?.Value;
                if (string.IsNullOrEmpty(sid)) return null;
                var sessionId = Process.GetCurrentProcess().SessionId;
                return ResolveHealthEndpoint(sid!, sessionId);
            }
            return string.IsNullOrEmpty(_healthUrl) ? null : HealthEndpoint.ForTcp(_healthUrl);
        }

        public HealthEndpoint? ResolveHealthEndpoint(string userSid, int sessionId)
        {
            if (!string.IsNullOrEmpty(_healthPipePrefix))
            {
                if (string.IsNullOrEmpty(userSid) || sessionId < 0) return null;
                return HealthEndpoint.ForPipe(_healthPipePrefix + userSid + "-" + sessionId.ToString(System.Globalization.CultureInfo.InvariantCulture), _healthPath);
            }
            return string.IsNullOrEmpty(_healthUrl) ? null : HealthEndpoint.ForTcp(_healthUrl);
        }

        public static Contract Load(string path)
        {
            if (!File.Exists(path)) throw new FileNotFoundException("automation-contract.json not found", path);
            return Parse(File.ReadAllText(path));
        }

        public static Contract Parse(string json)
        {
            var root = (System.Collections.Generic.Dictionary<string, object>)new JavaScriptSerializer().DeserializeObject(json);
            var ids = (System.Collections.Generic.Dictionary<string, object>)root["automation_ids"];
            var tokens = (System.Collections.Generic.Dictionary<string, object>)root["state_tokens"];
            var appPhase = (object[])tokens["app_phase"];
            var viewRenderState = (object[])tokens["view_render_state"];
            var healthUrl = "";
            var healthPipePrefix = "";
            var healthPath = "";
            if (root.TryGetValue("endpoints", out var endpointsObj)
                && endpointsObj is System.Collections.Generic.Dictionary<string, object> endpoints
                && endpoints.TryGetValue("health", out var healthObj)
                && healthObj is System.Collections.Generic.Dictionary<string, object> health)
            {
                if (health.TryGetValue("transport", out var transportObj)
                    && Equals(transportObj?.ToString(), "named_pipe"))
                {
                    var prefix = health.TryGetValue("pipe_prefix", out var pfxObj) ? pfxObj?.ToString() : null;
                    var scope = health.TryGetValue("scope", out var scopeObj) ? scopeObj?.ToString() : null;
                    var path = health.TryGetValue("path", out var pathObj) ? pathObj?.ToString() : null;
                    if (!string.IsNullOrEmpty(prefix)
                        && prefix!.StartsWith(PipeDevicePrefix, StringComparison.OrdinalIgnoreCase)
                        && prefix.Length > PipeDevicePrefix.Length
                        && scope == "user_session"
                        && path == "/healthz")
                    {
                        healthPipePrefix = prefix;
                        healthPath = path!;
                    }
                }
                else if (health.TryGetValue("host", out var hostObj)
                    && health.TryGetValue("port", out var portObj)
                    && health.TryGetValue("path", out var pathObj)
                    && hostObj != null
                    && portObj != null
                    && pathObj != null)
                {
                    var port = Convert.ToInt32(portObj, System.Globalization.CultureInfo.InvariantCulture);
                    healthPath = pathObj.ToString();
                    healthUrl = "http://" + hostObj
                        + ":"
                        + port.ToString(System.Globalization.CultureInfo.InvariantCulture)
                        + healthPath;
                }
            }
            return new Contract(ids, appPhase, viewRenderState, healthUrl, healthPipePrefix, healthPath);
        }

        // The observing token, read from the model-derived app_phase vocabulary.
        public string ObservingToken()
        {
            var match = _appPhase.Select(o => o.ToString()).FirstOrDefault(t => t == "observing");
            if (match == null) throw new InvalidDataException("contract state_tokens.app_phase has no 'observing' token");
            return match;
        }

        // The "rendered" token, read from the model-derived view_render_state vocabulary.
        public string RenderedToken()
        {
            var match = _viewRenderState.Select(o => o.ToString()).FirstOrDefault(t => t == "rendered");
            if (match == null) throw new InvalidDataException("contract state_tokens.view_render_state has no 'rendered' token");
            return match;
        }

        // AutomationId by contract key; null when absent.
        public string? AutomationId(string key)
        {
            return _ids.TryGetValue(key, out var v) ? v?.ToString() : null;
        }
    }

    internal static class Health
    {
        private const int MaxResponseBytes = 4 * 1024 * 1024;
        private const int DefaultTimeoutMs = 2000;
        private const uint ProcessQueryLimitedInformation = 0x1000;
        private const uint TokenQuery = 0x0008;
        private const int TokenUserClass = 1;
        private const string PipeDevicePrefix = "\\\\.\\pipe\\";

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool GetNamedPipeServerProcessId(SafeHandle pipe, out uint serverProcessId);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool GetNamedPipeServerSessionId(SafeHandle pipe, out uint serverSessionId);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern IntPtr OpenProcess(uint desiredAccess, bool inheritHandle, uint processId);

        [DllImport("advapi32.dll", SetLastError = true)]
        private static extern bool OpenProcessToken(IntPtr processHandle, uint desiredAccess, out IntPtr tokenHandle);

        [DllImport("advapi32.dll", SetLastError = true)]
        private static extern bool GetTokenInformation(IntPtr tokenHandle, int tokenInformationClass, IntPtr tokenInformation, uint tokenInformationLength, out uint returnLength);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool CloseHandle(IntPtr handle);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool CancelIoEx(SafeHandle handle, IntPtr lpOverlapped);

        // GET the health endpoint (named pipe or legacy loopback TCP); null on
        // any connection/verification/parse failure (treated as "not yet up").
        public static string? Fetch(HealthEndpoint endpoint)
        {
            return endpoint.IsNamedPipe
                ? FetchPipe(endpoint, DefaultTimeoutMs)
                : FetchTcp(endpoint.Url);
        }

        public static string? FetchTcp(string url)
        {
            try
            {
                var req = (HttpWebRequest)WebRequest.Create(url);
                req.Timeout = DefaultTimeoutMs;
                req.ReadWriteTimeout = DefaultTimeoutMs;
                using (var resp = (HttpWebResponse)req.GetResponse())
                using (var stream = resp.GetResponseStream())
                using (var reader = new StreamReader(stream))
                {
                    return reader.ReadToEnd();
                }
            }
            catch
            {
                return null;
            }
        }

        private static string? FetchPipe(HealthEndpoint endpoint, int timeoutMs)
        {
            var fullPipeName = endpoint.PipeName;
            var path = endpoint.Path;
            try
            {
                if (string.IsNullOrEmpty(fullPipeName)
                    || !fullPipeName.StartsWith(PipeDevicePrefix, StringComparison.OrdinalIgnoreCase))
                {
                    return null;
                }
                var shortName = fullPipeName.Substring(PipeDevicePrefix.Length);
                if (string.IsNullOrEmpty(shortName) || shortName.IndexOf('\0') >= 0) return null;
                var expectedSid = WindowsIdentity.GetCurrent().User;
                if (expectedSid == null) return null;
                var expectedSession = (uint)Process.GetCurrentProcess().SessionId;

                var sw = Stopwatch.StartNew();
                using (var client = new NamedPipeClientStream(
                    ".",
                    shortName,
                    PipeDirection.InOut,
                    PipeOptions.Asynchronous,
                    TokenImpersonationLevel.Identification))
                {
                    client.Connect(Math.Max(1, timeoutMs));
                    if (!VerifyServer(client.SafePipeHandle, expectedSid, expectedSession, endpoint))
                    {
                        return null;
                    }
                    var reqBytes = Encoding.ASCII.GetBytes(
                        "GET " + path + " HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
                    WaitBounded(client.WriteAsync(reqBytes, 0, reqBytes.Length), client, sw, timeoutMs);

                    var raw = new MemoryStream();
                    var buf = new byte[8192];
                    int headerEnd = -1;
                    int contentLength = -1;
                    while (true)
                    {
                        var readTask = client.ReadAsync(buf, 0, buf.Length);
                        WaitBounded(readTask, client, sw, timeoutMs);
                        var n = readTask.Result;
                        if (n == 0) break;
                        if (raw.Length + n > MaxResponseBytes) return null;
                        raw.Write(buf, 0, n);
                        if (headerEnd < 0)
                        {
                            var snap = raw.GetBuffer();
                            var len = (int)raw.Length;
                            headerEnd = FindHeaderEnd(snap, len);
                            if (headerEnd >= 0)
                            {
                                contentLength = ParseContentLength(snap, headerEnd);
                            }
                        }
                        if (headerEnd >= 0 && contentLength >= 0 && raw.Length >= headerEnd + 4 + contentLength)
                        {
                            break;
                        }
                    }
                    return ParseHttpBodyBytes(raw.ToArray());
                }
            }
            catch
            {
                return null;
            }
        }

        private static void WaitBounded(Task ioTask, NamedPipeClientStream client, Stopwatch sw, int timeoutMs)
        {
            var remaining = timeoutMs - (int)sw.ElapsedMilliseconds;
            if (remaining <= 0 || Task.WhenAny(ioTask, Task.Delay(remaining)).GetAwaiter().GetResult() != ioTask)
            {
                try { CancelIoEx(client.SafePipeHandle, IntPtr.Zero); } catch { }
                try { client.Dispose(); } catch { }
                ioTask.ContinueWith(t => { var _ = t.Exception; }, TaskContinuationOptions.OnlyOnFaulted);
                throw new System.TimeoutException("named pipe health I/O timed out");
            }
            ioTask.GetAwaiter().GetResult();
        }

        private static bool VerifyServer(SafeHandle pipeHandle, SecurityIdentifier expectedSid, uint expectedSession, HealthEndpoint endpoint)
        {
            if (!GetNamedPipeServerSessionId(pipeHandle, out uint serverSession) || serverSession != expectedSession)
            {
                return false;
            }
            if (!GetNamedPipeServerProcessId(pipeHandle, out uint pid) || pid == 0 || pid == 4)
            {
                return false;
            }
            var proc = OpenProcess(ProcessQueryLimitedInformation, false, pid);
            if (proc == IntPtr.Zero) return false;
            IntPtr token = IntPtr.Zero;
            IntPtr buf = IntPtr.Zero;
            try
            {
                if (!OpenProcessToken(proc, TokenQuery, out token) || token == IntPtr.Zero)
                {
                    return false;
                }
                GetTokenInformation(token, TokenUserClass, IntPtr.Zero, 0, out uint needed);
                if (needed == 0) return false;
                buf = Marshal.AllocHGlobal((int)needed);
                if (!GetTokenInformation(token, TokenUserClass, buf, needed, out needed))
                {
                    return false;
                }
                var sidPtr = Marshal.ReadIntPtr(buf);
                if (sidPtr == IntPtr.Zero) return false;
                if (!new SecurityIdentifier(sidPtr).Equals(expectedSid)) return false;
                if (endpoint.ServerPid == 0) endpoint.ServerPid = pid;
                return endpoint.ServerPid == pid;
            }
            finally
            {
                if (buf != IntPtr.Zero) Marshal.FreeHGlobal(buf);
                if (token != IntPtr.Zero) CloseHandle(token);
                CloseHandle(proc);
            }
        }

        private static int FindHeaderEnd(byte[] bytes, int len)
        {
            for (int i = 0; i <= len - 4; i++)
            {
                if (bytes[i] == '\r' && bytes[i + 1] == '\n' && bytes[i + 2] == '\r' && bytes[i + 3] == '\n')
                {
                    return i;
                }
            }
            return -1;
        }

        private static int ParseContentLength(byte[] bytes, int headerEnd)
        {
            var head = Encoding.ASCII.GetString(bytes, 0, headerEnd);
            var lines = head.Split(new[] { "\r\n" }, StringSplitOptions.None);
            for (int i = 1; i < lines.Length; i++)
            {
                var sep = lines[i].IndexOf(':');
                if (sep <= 0) continue;
                var key = lines[i].Substring(0, sep).Trim();
                if (key.Equals("Content-Length", StringComparison.OrdinalIgnoreCase))
                {
                    if (int.TryParse(lines[i].Substring(sep + 1).Trim(), System.Globalization.NumberStyles.None, System.Globalization.CultureInfo.InvariantCulture, out int n))
                    {
                        return n;
                    }
                    return -2;
                }
            }
            return -1;
        }

        internal static string? ParseHttpBodyBytes(byte[] raw)
        {
            if (raw.Length == 0 || raw.Length > MaxResponseBytes) return null;
            var headerEnd = FindHeaderEnd(raw, raw.Length);
            if (headerEnd < 0) return null;
            var head = Encoding.ASCII.GetString(raw, 0, headerEnd);
            var nl = head.IndexOf("\r\n", StringComparison.Ordinal);
            var statusLine = nl >= 0 ? head.Substring(0, nl) : head;
            var parts = statusLine.Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries);
            if (parts.Length < 2) return null;
            if (parts[0] != "HTTP/1.1" && parts[0] != "HTTP/1.0") return null;
            if (parts[1] != "200") return null;

            var contentLength = ParseContentLength(raw, headerEnd);
            if (contentLength == -2) return null;
            var bodyOffset = headerEnd + 4;
            var available = raw.Length - bodyOffset;
            if (contentLength >= 0)
            {
                if (available < contentLength) return null;
                return Encoding.UTF8.GetString(raw, bodyOffset, contentLength);
            }
            return Encoding.UTF8.GetString(raw, bodyOffset, available);
        }

        // Extract the app_state field from a health-dump JSON body.
        public static string? AppState(string? dumpJson)
        {
            if (string.IsNullOrEmpty(dumpJson)) return null;
            try
            {
                var root = (System.Collections.Generic.Dictionary<string, object>)
                    new JavaScriptSerializer().DeserializeObject(dumpJson);
                return root.TryGetValue("app_state", out var v) ? v as string : null;
            }
            catch
            {
                return null;
            }
        }

        // Match the loopback source and the phase it can produce. A pause,
        // a storage failure or another source turning off is not audio loss.
        public static bool AudioState(string dump, string observing, bool dropped)
        {
            Map? root;
            try { root = new JavaScriptSerializer().DeserializeObject(dump) as Map; }
            catch (ArgumentException) { return false; }
            catch (InvalidOperationException) { return false; }
            if (root == null || !root.TryGetValue("app_state", out var phase) ||
                !root.TryGetValue("engine_ready", out var ready) || !Equals(ready, true) ||
                !root.TryGetValue("pause", out var pause) || pause != null ||
                !root.TryGetValue("storage", out var storage) || storage != null ||
                !root.TryGetValue("setup", out var config) || !(config is Map setup) ||
                !setup.TryGetValue("system_audio", out var on) || !Equals(on, true) ||
                !root.TryGetValue("sources", out var rows) || !(rows is object[] sources)) return false;

            var remaining = new System.Collections.Generic.HashSet<string>(
                new[] { "mic", "system_audio", "screen", "desktop_activity" });
            bool otherActive = false, otherPending = false;
            Map? audio = null;
            foreach (var row in sources)
            {
                if (!(row is Map source) || !source.TryGetValue("kind", out var key) ||
                    !(key is string kind) || !remaining.Remove(kind) ||
                    !source.TryGetValue("status", out var status) ||
                    !setup.TryGetValue(kind, out var value) || !(value is bool enabled)) return false;
                if (kind == "system_audio") audio = source;
                else if (Equals(status, "inactive")) otherPending |= enabled;
                else if (enabled && Equals(status, "active")) otherActive = true;
                else if (!Equals(status, "no_input_device")) return false;
            }
            if (remaining.Count != 0 || audio == null) return false;
            if (!dropped) return Equals(phase, observing) && Equals(audio["status"], "active");
            switch (audio["status"])
            {
                case "inactive": return !otherActive && Equals(phase, "starting");
                case "no_input_device": return !otherActive && Equals(phase, otherPending ? "starting" : "idle");
                case "faulted": return Equals(phase, "error") &&
                    audio.TryGetValue("reason", out var reason) && Equals(reason, "unknown") &&
                    audio.TryGetValue("detail", out var detail) && detail is string;
                default: return false;
            }
        }

        // Strict fresh-owner predicate. Missing, malformed, or merely idle is
        // not proof: the live engine and every source must agree with consent.
        public static bool FreshState(string? dumpJson)
        {
            if (string.IsNullOrEmpty(dumpJson)) return false;
            try
            {
                var root = (System.Collections.Generic.Dictionary<string, object>)
                    new JavaScriptSerializer().DeserializeObject(dumpJson);
                bool IsFalse(System.Collections.Generic.Dictionary<string, object> obj, string key)
                    => obj.TryGetValue(key, out var value) && value is bool b && !b;
                bool IsNull(System.Collections.Generic.Dictionary<string, object> obj, string key)
                    => obj.TryGetValue(key, out var value) && value == null;
                if (!root.TryGetValue("engine_ready", out var ready) || !(ready is bool r) || !r ||
                    !root.TryGetValue("app_state", out var phase) || !Equals(phase, "idle") ||
                    !root.TryGetValue("segment_dir", out var segment) || segment != null ||
                    !IsFalse(root, "pump_degraded") || !IsNull(root, "storage") || !IsNull(root, "pause") ||
                    !root.TryGetValue("listener_faults", out var rawFaults) ||
                    !(rawFaults is System.Collections.Generic.Dictionary<string, object> faults) ||
                    !IsNull(faults, "health") || !IsNull(faults, "control") ||
                    !root.TryGetValue("setup", out var rawSetup) ||
                    !(rawSetup is System.Collections.Generic.Dictionary<string, object> setup) ||
                    !IsFalse(setup, "mic") || !IsFalse(setup, "system_audio") ||
                    !IsFalse(setup, "screen") || !IsFalse(setup, "desktop_activity") ||
                    !IsFalse(setup, "start_at_login") ||
                    !IsFalse(setup, "login_apply_failed") || !IsFalse(setup, "wizard_save_failed") ||
                    !IsFalse(setup, "notice_save_failed") || !IsNull(setup, "pending_wizard") ||
                    !setup.TryGetValue("failed_sources", out var rawFailedSources) ||
                    !(rawFailedSources is object[] failedSources) || failedSources.Length != 0 ||
                    !setup.TryGetValue("wizard", out var wizard) || !Equals(wizard, "mic") ||
                    !root.TryGetValue("sources", out var rawSources) || !(rawSources is object[] sources) ||
                    sources.Length != 4) return false;
                var remaining = new System.Collections.Generic.HashSet<string>(new[] { "mic", "system_audio", "screen", "desktop_activity" });
                foreach (var raw in sources)
                {
                    if (!(raw is System.Collections.Generic.Dictionary<string, object> source) ||
                        !source.TryGetValue("kind", out var kind) || !(kind is string name) ||
                        !remaining.Remove(name) || !source.TryGetValue("status", out var status) ||
                        !Equals(status, "inactive")) return false;
                }
                return remaining.Count == 0;
            }
            catch { return false; }
        }

        // Extract the views.<view> render-state token from a health-dump JSON body
        // (null when absent/unparseable -> the poller treats it as "not yet rendered").
        public static string? ViewState(string? dumpJson, string view)
        {
            if (string.IsNullOrEmpty(dumpJson)) return null;
            try
            {
                var root = (System.Collections.Generic.Dictionary<string, object>)
                    new JavaScriptSerializer().DeserializeObject(dumpJson);
                if (!root.TryGetValue("views", out var v) ||
                    !(v is System.Collections.Generic.Dictionary<string, object> views))
                    return null;
                return views.TryGetValue(view, out var s) ? s?.ToString() : null;
            }
            catch
            {
                return null;
            }
        }
    }
}
